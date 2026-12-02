//! `scale`: y = k·x + q on up to four signals.
//!
//! Ports carry the signals, params the settings. Each output is invalid when
//! its input is, or when the optional `enable` is bound and not on.

#![cfg_attr(not(test), no_std)]

mod scale {
    use micrortu_sdk::{FactoryInput, Shared, StepResult, params, ports, register_block};

    pub struct Scale;

    ports! {
        #[block_names(scale)]
        pub struct Ports {
            /// the inputs, 1 to 4 points
            x: TI13 In 1 4,
            /// the outputs, as many as inputs
            y: TI13 Out 1 4,
            /// when bound, the outputs are valid only while it is on
            enable: TI1 In 1 1 ?,
        }
    }

    params! {
        #[block_names(scale)]
        pub struct Params {
            /// gain
            k: TI112 In 1 1,
            /// offset, 0 when unbound
            q: TI112 In 1 1 ?,
        }
    }

    pub fn factory(_: &FactoryInput) -> Option<&'static mut Scale> {
        Some(micrortu_sdk::alloc(Scale))
    }

    pub fn step(shared: &mut Shared, _: &mut Scale) -> StepResult {
        let (ports, params) = shared.bindings::<Ports, Params>();

        // an unbound optional port is `None`
        let enabled = ports.enable.is_none_or(|en| en.good() == Some(true));
        let k = params.k.value;
        let q = params.q.map_or(0.0, |q| q.value);

        // `x` and `y` are bound to 1 to 4 points: iterate, never index.
        // `y` is zeroed in every step, so every element is written.
        for (x, y) in ports.x.iter().zip(ports.y.iter_mut()) {
            *y = x.valid().filter(|_| enabled).map(|x| k * x + q).into();
        }
        0
    }

    register_block!(Scale, scale, factory, step);
}

micrortu_sdk::app!(blocks = [scale]);

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::scale::{Params, Ports, factory, step};
    use micrortu_sdk::ie_base::{Kpa, TI1, TI13, TI112};
    use micrortu_sdk::testing::BlockTest;

    fn scale(k: f32) -> BlockTest<super::scale::Scale> {
        let mut t = BlockTest::new(factory, step)
            .with_ports::<Ports>()
            .with_params::<Params>();
        t.set_param("k", TI112::new(k, Kpa::UNUSED));
        t
    }

    fn y(t: &BlockTest<super::scale::Scale>) -> Vec<Option<f32>> {
        t.port_slice::<TI13>("y").iter().map(TI13::valid).collect()
    }

    #[test]
    fn scales_each_input() {
        let mut t = scale(2.0);
        t.set_port_slice("x", &[TI13::from(1.0), TI13::from(-3.0)]);
        t.bind("y", 2);
        t.step();
        assert_eq!(y(&t), [Some(2.0), Some(-6.0)], "k·x");
        t.set_param("q", TI112::new(0.5, Kpa::UNUSED));
        t.step();
        assert_eq!(y(&t), [Some(2.5), Some(-5.5)], "k·x + q");
    }

    #[test]
    fn an_invalid_input_gives_an_invalid_output() {
        let mut t = scale(1.0);
        t.set_port_slice("x", &[TI13::INVALID, TI13::from(4.0)]);
        t.bind("y", 2);
        t.step();
        assert_eq!(y(&t), [None, Some(4.0)], "only the invalid one");
    }

    #[test]
    fn enable() {
        let mut t = scale(1.0);
        t.set_port("x", TI13::from(4.0));
        t.set_port("enable", TI1::from(false));
        t.step();
        assert_eq!(y(&t), [None], "off");
        t.set_port("enable", TI1::from(true));
        t.step();
        assert_eq!(y(&t), [Some(4.0)], "on");
        t.unbind("enable");
        t.step();
        assert_eq!(y(&t), [Some(4.0)], "unbound: always enabled");
    }
}
