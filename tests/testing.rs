//! `micrortu_sdk::testing` against blocks defined with the SDK's macros.

// host-only, like `micrortu_sdk::testing`
#![cfg(not(target_arch = "wasm32"))]

use micrortu_sdk::ie_base::{Kpa, TI1, TI13, TI15, TI45, TI112};
use micrortu_sdk::testing::BlockTest;
use micrortu_sdk::{Config, FactoryInput, Shared, StepResult, params, ports, register_block};
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout};

/// Sums `x` into each `y`, counts steps in `n`, mirrors `k` and `cycle`.
mod everything {
    use super::*;

    pub struct Everything {
        pub inits: u32,
        pub offset: f32,
    }

    ports! {
        #[block_names(everything)]
        pub struct Ports {
            /// inputs, 1 to 4
            x: TI13 In 1 4,
            /// optional enable
            en: TI1 In 1 1 ?,
            /// a sum per binding
            y: TI13 Out 1 4,
            /// steps, kept by the block
            n: TI15 InOut 1 1,
            /// a self-clearing command
            cmd: TI45 InOut 1 1,
            /// cycle counter seen
            cycle: TI13 Out 1 1,
        }
    }

    params! {
        #[block_names(everything)]
        pub struct Params {
            k: TI112 In 1 1,
        }
    }

    #[repr(C)]
    #[derive(Config, IntoBytes, FromBytes, Immutable, KnownLayout)]
    #[block_names(everything)]
    pub struct Conf {
        pub offset: f32,
    }

    pub fn factory(f: &FactoryInput) -> Option<&'static mut Everything> {
        let offset = f.config::<Conf>().map_or(0.0, |c| c.offset);
        Some(micrortu_sdk::alloc(Everything { inits: 0, offset }))
    }

    pub fn init(_: &mut Shared, b: &mut Everything) -> StepResult {
        b.inits += 1;
        0
    }

    pub fn step(shared: &mut Shared, b: &mut Everything) -> StepResult {
        let cycle = shared.cycle_counter;
        let (ports, params) = shared.bindings::<Ports, Params>();
        if ports.en.is_some_and(|en| en.valid() == Some(false)) {
            return 1;
        }
        let sum: f32 = ports.x.iter().filter_map(|x| x.valid()).sum();
        for y in ports.y.iter_mut() {
            *y = (sum * params.k.value + b.offset).into();
        }
        ports.n.value += 1;
        if ports.cmd.value.scs() {
            ports.cmd.value.set_scs(false);
        }
        *ports.cycle = (cycle as f32).into();
        0
    }

    register_block!(Everything, everything, factory, init, step);
}

use everything::{Conf, Params, Ports};

fn test() -> BlockTest<everything::Everything> {
    BlockTest::new(everything::factory, everything::step)
        .with_init(everything::init)
        .with_ports::<Ports>()
        .with_params::<Params>()
}

#[test]
fn defaults_and_steps() {
    let mut t = test();
    t.set_port_slice("x", &[TI13::from(1.0), TI13::from(2.0)]);
    t.set_param("k", TI112::new(10.0, Kpa::UNUSED));
    assert_eq!(t.step(), 0, "first step");
    assert_eq!(t.block().inits, 1, "init ran once, before the first step");
    assert_eq!(t.port::<TI13>("y").valid(), Some(30.0), "one y by default");
    assert_eq!(t.port::<TI15>("n").valid(), Some(1), "InOut written");
    assert_eq!(
        t.port::<TI13>("cycle").valid(),
        Some(0.0),
        "cycle 0 in the first step"
    );
    t.step();
    t.step();
    assert_eq!(t.port::<TI15>("n").valid(), Some(3), "InOut carried over");
    assert_eq!(
        t.port::<TI13>("cycle").valid(),
        Some(2.0),
        "cycle counts steps"
    );
    assert_eq!(t.block().inits, 1, "init ran once");
}

#[test]
fn multiple_outputs_and_invalid_inputs() {
    let mut t = test();
    t.set_port_slice("x", &[TI13::from(1.0), TI13::INVALID, TI13::from(4.0)]);
    t.set_param("k", TI112::new(1.0, Kpa::UNUSED));
    t.bind("y", 3);
    t.step();
    let y: Vec<_> = t
        .port_slice::<TI13>("y")
        .iter()
        .map(|y| y.valid())
        .collect();
    assert_eq!(y, [Some(5.0); 3], "every y, the invalid x skipped");
}

#[test]
fn optional_port() {
    let mut t = test();
    t.set_param("k", TI112::new(1.0, Kpa::UNUSED));
    t.set_port("en", TI1::from(false));
    assert_eq!(t.step(), 1, "disabled: error");
    assert_eq!(
        t.port::<TI15>("n").valid(),
        Some(0),
        "outputs of a failed step dropped"
    );
    t.unbind("en");
    assert_eq!(t.step(), 0, "unbound: runs");
    assert_eq!(t.port::<TI15>("n").valid(), Some(1), "counted");
}

#[test]
fn self_clearing_command() {
    let mut t = test();
    t.set_port("cmd", TI45::from(true));
    t.step();
    assert!(!t.port::<TI45>("cmd").value.scs(), "cleared by the block");
}

#[test]
fn config_and_period() {
    let mut t = test().config(&Conf { offset: 0.5 }).period_ms(250);
    t.set_param("k", TI112::new(1.0, Kpa::UNUSED));
    t.step();
    assert_eq!(
        t.port::<TI13>("y").valid(),
        Some(0.5),
        "offset from the configuration"
    );
}

#[test]
#[should_panic(expected = "`x` is TI13, not TI1")]
fn wrong_type() {
    test().set_port("x", TI1::from(true));
}

#[test]
#[should_panic(expected = "`y` is an Out binding")]
fn write_to_out() {
    test().set_port("y", TI13::from(1.0));
}

#[test]
#[should_panic(expected = "no port `z`; the ports are")]
fn unknown_name() {
    test().set_port("z", TI13::from(1.0));
}

#[test]
#[should_panic(expected = "`x` takes at most 4 points, got 5")]
fn too_many_points() {
    test().set_port_slice("x", &[TI13::from(0.0); 5]);
}

#[test]
fn factory_input_helpers() {
    let f = FactoryInput::new(100);
    assert_eq!(f.period_s(), 0.1, "period");
    assert_eq!(f.steps(1.0), 10, "a second");
    assert_eq!(f.steps(f32::NAN), 1, "NaN");
    assert_eq!(f.steps(-3.0), 1, "negative");
    assert_eq!(
        f.config::<Conf>().map(|c| c.offset),
        None,
        "no configuration"
    );
    let f = f.with_config(&Conf { offset: 2.0 });
    assert_eq!(
        f.config::<Conf>().map(|c| c.offset),
        Some(2.0),
        "configuration"
    );
}

#[test]
fn port_descriptions_reported() {
    use micrortu_sdk::BlockPorts;
    let names: Vec<_> = Ports::report().iter().map(|p| p.name).collect();
    assert_eq!(
        names,
        ["x", "en", "y", "n", "cmd", "cycle"],
        "declaration order"
    );
}
