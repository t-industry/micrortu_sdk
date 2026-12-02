//! `totalizer`: a running total in whole units, kept in a counter (TI15),
//! from a rate: the volume pumped from a flow, the energy from a power.
//!
//! Each step adds x·k·T: `x` the rate, k the product of the factors bound to
//! `k` (a unit conversion needs no block of its own), T the period of the
//! block's process. The total is an integer and the block keeps only what is
//! not counted yet, below one unit: a float total would lose small increments
//! once it is large (an f32's step is 0.008 at 65 536).
//!
//! The block reads the total every step and adds to it, so a reset or preset
//! by an operator, which lands between steps, is counted on from. A total
//! other than the one the block wrote last is such a write, or the value
//! restored at boot: the part not yet counted is dropped then. The block
//! writes the value only, so the counter's flags (CA after a preset, CY, IV)
//! stay as they are. A negative or invalid rate adds nothing; the total
//! saturates at `i32::MAX`.

#![cfg_attr(not(test), no_std)]

/// The total's part not yet counted, free of the SDK's types.
#[derive(Debug)]
pub struct Totalizer {
    /// Period, s
    t: f32,
    /// Added but not counted yet, units: 0 ≤ rest < 1
    rest: f32,
    /// The total this block wrote last; `None` before its first step
    last: Option<i32>,
}

impl Totalizer {
    pub fn new(t: f32) -> Self {
        Totalizer {
            t,
            rest: 0.0,
            last: None,
        }
    }

    /// The new total from the `total` read, after a period at the rate `x`
    /// (`None` if invalid) times `scale`.
    pub fn step(&mut self, total: i32, x: Option<f32>, scale: f32) -> i32 {
        // written by an operator, or restored at boot
        if self.last != Some(total) {
            self.rest = 0.0;
        }
        let add = x.map_or(0.0, |x| x * scale * self.t);
        // a negative or NaN increment fails the comparison: nothing
        let acc = self.rest + if add > 0.0 { add } else { 0.0 };
        // acc ≥ 0, so the cast is the floor (`floor` needs std); it saturates
        let whole = acc as i32;
        let total = total.saturating_add(whole);
        self.rest = (acc - whole as f32).clamp(0.0, 1.0);
        self.last = Some(total);
        total
    }
}

/// The block: the SDK's ports and params around [`Totalizer`].
mod block {
    use super::Totalizer;
    use micrortu_sdk::{FactoryInput, Shared, StepResult, params, ports, register_block};

    ports! {
        #[block_names(totalizer)]
        pub struct Ports {
            /// rate: units of `y` per second, over the product of `k`
            x: TI13 In 1 1,
            /// the total, whole units; reset or preset by an operator
            y: TI15 InOut 1 1,
        }
    }

    params! {
        #[block_names(totalizer)]
        pub struct Params {
            /// factors of the scale, multiplied: `y` gains x·k per second
            k: TI112 In 1 4,
        }
    }

    pub fn factory(f: &FactoryInput) -> Option<&'static mut Totalizer> {
        Some(micrortu_sdk::alloc(Totalizer::new(f.period_s())))
    }

    pub fn step(shared: &mut Shared, blk: &mut Totalizer) -> StepResult {
        let (ports, params) = shared.bindings::<Ports, Params>();
        // `k` has 1 to 4 bindings: iterate, never index
        let scale = params.k.iter().map(|k| k.value).product();
        ports.y.value = blk.step(ports.y.value, ports.x.valid(), scale);
        0
    }

    register_block!(Totalizer, totalizer, factory, step);
}

micrortu_sdk::app!(blocks = [totalizer]);

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    /// Runs `n` steps at the rate `x` times `scale` from `total`, writing
    /// back what the block returns, as the device does; the total.
    fn run(tot: &mut Totalizer, mut total: i32, x: Option<f32>, scale: f32, n: usize) -> i32 {
        for _ in 0..n {
            total = tot.step(total, x, scale);
        }
        total
    }

    #[test]
    fn whole_units_are_counted_and_the_rest_carried() {
        // 0.25 l/s over 2 s: 0.5 l a step
        let mut tot = Totalizer::new(2.0);
        assert_eq!(tot.step(0, Some(0.25), 1.0), 0, "half a unit");
        assert_eq!(tot.rest, 0.5, "carried");
        assert_eq!(tot.step(0, Some(0.25), 1.0), 1, "a whole unit");
        assert_eq!(tot.rest, 0.0, "nothing left");
        assert_eq!(run(&mut tot, 1, Some(0.25), 1.0, 7), 4, "3.5 more");
        assert_eq!(tot.rest, 0.5, "the half");
        // the scale: 0.25 × 4 × 2 s = 2 a step
        assert_eq!(run(&mut tot, 4, Some(0.25), 4.0, 3), 10, "scaled");
    }

    #[test]
    fn a_reset_or_preset_is_counted_on_from() {
        let mut tot = Totalizer::new(2.0);
        let total = run(&mut tot, 0, Some(0.25), 1.0, 201);
        assert_eq!((total, tot.rest), (100, 0.5), "before");
        // the operator resets: the rest goes with it
        assert_eq!(tot.step(0, Some(0.25), 1.0), 0, "reset");
        assert_eq!(tot.rest, 0.5, "counted from the reset");
        assert_eq!(tot.step(0, Some(0.25), 1.0), 1, "on from the reset");
        // a preset
        assert_eq!(run(&mut tot, 5000, Some(0.25), 1.0, 4), 5002, "preset");
        // the value restored at boot: a new block's first step
        let mut tot = Totalizer::new(2.0);
        assert_eq!(run(&mut tot, 777, Some(0.25), 1.0, 2), 778, "restored");
    }

    #[test]
    fn a_negative_or_invalid_rate_adds_nothing() {
        let mut tot = Totalizer::new(2.0);
        let total = run(&mut tot, 10, Some(0.25), 1.0, 1);
        for x in [Some(-3.0), Some(f32::NAN), None, Some(0.0)] {
            assert_eq!(run(&mut tot, total, x, 1.0, 5), 10, "{x:?}");
            assert_eq!(tot.rest, 0.5, "{x:?}");
        }
        // nor a negative or NaN scale
        for scale in [-1.0, f32::NAN] {
            assert_eq!(run(&mut tot, total, Some(0.25), scale, 5), 10, "{scale}");
        }
    }

    #[test]
    fn the_total_saturates() {
        let mut tot = Totalizer::new(1.0);
        assert_eq!(
            run(&mut tot, i32::MAX - 2, Some(1.0), 1.0, 5),
            i32::MAX,
            "saturated"
        );
        assert_eq!(
            tot.step(i32::MAX, Some(f32::INFINITY), 1.0),
            i32::MAX,
            "infinite rate"
        );
        assert!((0.0..=1.0).contains(&tot.rest), "{}", tot.rest);
    }

    #[test]
    fn a_year_of_flow_is_counted_exactly() {
        // 10 l/min in 2 s steps: 1/3 l a step, 15 768 000 steps; an f32
        // total would stall far below
        let mut tot = Totalizer::new(2.0);
        let total = run(&mut tot, 0, Some(10.0 / 60.0), 1.0, 365 * 24 * 1800);
        let expected = 5_256_000.0;
        let err = (total as f32 - expected).abs() / expected;
        assert!(err < 1e-4, "{total}");
    }

    /// The block itself, with the SDK's test harness.
    #[test]
    fn the_block() {
        use micrortu_sdk::ie_base::{Kpa, TI13, TI15, TI112};
        use micrortu_sdk::testing::BlockTest;

        let mut t = BlockTest::new(block::factory, block::step)
            .with_ports::<block::Ports>()
            .with_params::<block::Params>()
            .period_ms(1000);
        // l/min to l/s: two factors, multiplied
        t.set_param_slice(
            "k",
            &[
                TI112::new(1.0 / 60.0, Kpa::UNUSED),
                TI112::new(1.0, Kpa::UNUSED),
            ],
        );
        t.set_port("x", TI13::from(30.0)); // 30 l/min
        let mut y = TI15::from(Some(100));
        y.seq.set_ca(true); // preset by an operator
        t.set_port("y", y);
        for _ in 0..4 {
            t.step();
        }
        let y = t.port::<TI15>("y");
        assert_eq!(y.valid(), Some(102), "0.5 l/s for 4 s");
        assert!(y.seq.ca(), "flags kept");
    }
}
