//! `pulse_rate`: the rate of pulses counted by the device's counter inputs.
//!
//! Every window, each rate `y` becomes the pulses counted `a` divided by the
//! window's length, and the counter is reset to 0 for the next window.

#![cfg_attr(not(test), no_std)]

mod pulse_rate {
    use micrortu_sdk::control::steps_for;
    use micrortu_sdk::{FactoryInput, Shared, StepResult, params, ports, register_block};

    pub struct PulseRate {
        period_s: f32,
    }

    ports! {
        #[block_names(pulse_rate)]
        pub struct Ports {
            /// pulse counters, reset by the block every window
            a: TI15 InOut 1 4,
            /// the rates, pulses per second, one per counter; `InOut` so they
            /// keep their value between windows
            y: TI13 InOut 1 4,
        }
    }

    params! {
        #[block_names(pulse_rate)]
        pub struct Params {
            /// window, s
            window: TI112 In 1 1,
        }
    }

    pub fn factory(f: &FactoryInput) -> Option<&'static mut PulseRate> {
        Some(micrortu_sdk::alloc(PulseRate {
            period_s: f.period_s(),
        }))
    }

    pub fn step(shared: &mut Shared, b: &mut PulseRate) -> StepResult {
        // read before `bindings`, which borrows all of `shared`
        let cycle = shared.cycle_counter;
        let (ports, params) = shared.bindings::<Ports, Params>();

        // the window can change while the block runs: at least one step
        let steps = steps_for(params.window.value, b.period_s).max(1);
        // at the end of each window: after `steps` steps, not in the first
        if !(cycle + 1).is_multiple_of(u64::from(steps)) {
            // `y` is InOut: left alone, it keeps the last rate
            return 0;
        }
        let window_s = steps as f32 * b.period_s;
        for (a, y) in ports.a.iter_mut().zip(ports.y.iter_mut()) {
            *y = a.valid().map(|n| n as f32 / window_s).into();
            // the counter's flags stay as they are
            a.value = 0;
        }
        0
    }

    register_block!(PulseRate, pulse_rate, factory, step);
}

micrortu_sdk::app!(blocks = [pulse_rate]);

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::pulse_rate::{Params, Ports, PulseRate, factory, step};
    use micrortu_sdk::ie_base::{Kpa, TI13, TI15, TI112};
    use micrortu_sdk::testing::BlockTest;

    /// 100 ms steps, a 1 s window
    fn block() -> BlockTest<PulseRate> {
        let mut t = BlockTest::new(factory, step)
            .with_ports::<Ports>()
            .with_params::<Params>()
            .period_ms(100);
        t.set_param("window", TI112::new(1.0, Kpa::UNUSED));
        t
    }

    /// Counts `pulses` more on the counter, as the device's input does.
    fn count(t: &mut BlockTest<PulseRate>, pulses: i32) {
        let mut a = t.port::<TI15>("a");
        a.value += pulses;
        t.set_port("a", a);
    }

    #[test]
    fn rate_over_the_window() {
        let mut t = block();
        for _ in 0..10 {
            count(&mut t, 3);
            t.step();
        }
        assert_eq!(t.port::<TI13>("y").valid(), Some(30.0), "30 pulses in 1 s");
        assert_eq!(t.port::<TI15>("a").valid(), Some(0), "counter reset");
        for _ in 0..5 {
            count(&mut t, 1);
            t.step();
        }
        assert_eq!(
            t.port::<TI13>("y").valid(),
            Some(30.0),
            "kept within the window"
        );
    }

    #[test]
    fn an_invalid_counter_gives_an_invalid_rate() {
        let mut t = block();
        t.set_port("a", TI15::INVALID);
        for _ in 0..10 {
            t.step();
        }
        assert_eq!(t.port::<TI13>("y"), TI13::INVALID, "invalid");
    }
}
