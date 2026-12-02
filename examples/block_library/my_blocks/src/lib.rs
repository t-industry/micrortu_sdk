//! A library of blocks for several applications. Each block is behind its own
//! cargo feature: `register_block!` exports a block's functions from this
//! crate, so whatever is compiled in lands in the application's blob.

#![cfg_attr(not(test), no_std)]

/// `limit`: clamps a signal to `lo..=hi`.
#[cfg(feature = "limit")]
pub mod limit {
    use micrortu_sdk::{FactoryInput, Shared, StepResult, params, ports, register_block};

    pub struct Limit;

    ports! {
        #[block_names(limit)]
        pub struct Ports {
            /// the signal
            x: TI13 In 1 1,
            /// the signal, within `lo..=hi`
            y: TI13 Out 1 1,
        }
    }

    params! {
        #[block_names(limit)]
        pub struct Params {
            /// low limit
            lo: TI112 In 1 1,
            /// high limit
            hi: TI112 In 1 1,
        }
    }

    pub fn factory(_: &FactoryInput) -> Option<&'static mut Limit> {
        Some(micrortu_sdk::alloc(Limit))
    }

    pub fn step(shared: &mut Shared, _: &mut Limit) -> StepResult {
        let (ports, params) = shared.bindings::<Ports, Params>();
        let (lo, hi) = (params.lo.value, params.hi.value);
        // `clamp` panics when lo > hi: max then min doesn't
        *ports.y = ports.x.valid().map(|x| x.max(lo).min(hi)).into();
        0
    }

    register_block!(Limit, limit, factory, step);
}

/// `toggle`: each rising edge of a command flips a state.
#[cfg(feature = "toggle")]
pub mod toggle {
    use micrortu_sdk::control::RisingEdge;
    use micrortu_sdk::{FactoryInput, Shared, StepResult, ports, register_block};

    pub struct Toggle {
        edge: RisingEdge,
    }

    ports! {
        #[block_names(toggle)]
        pub struct Ports {
            /// a press
            press: TI45 In 1 1,
            /// the state, kept in the point
            state: TI1 InOut 1 1,
        }
    }

    pub fn factory(_: &FactoryInput) -> Option<&'static mut Toggle> {
        Some(micrortu_sdk::alloc(Toggle {
            edge: RisingEdge::new(),
        }))
    }

    pub fn step(shared: &mut Shared, b: &mut Toggle) -> StepResult {
        let ports = shared.ports::<Ports>();
        if b.edge.step(ports.press.value.scs()) {
            let on = ports.state.valid().unwrap_or(false);
            *ports.state = (!on).into();
        }
        0
    }

    register_block!(Toggle, toggle, factory, step);
}

// export_blocks! fails without a block, so it needs at least one feature
#[cfg(any(feature = "limit", feature = "toggle"))]
micrortu_sdk::export_blocks!();

#[cfg(all(test, not(target_arch = "wasm32"), feature = "limit"))]
mod tests {
    use super::limit::{Params, Ports, factory, step};
    use micrortu_sdk::ie_base::{Kpa, TI13, TI112};
    use micrortu_sdk::testing::BlockTest;

    #[test]
    fn limits() {
        let mut t = BlockTest::new(factory, step)
            .with_ports::<Ports>()
            .with_params::<Params>();
        t.set_param("lo", TI112::new(0.0, Kpa::UNUSED));
        t.set_param("hi", TI112::new(10.0, Kpa::UNUSED));
        for (x, y) in [(-5.0, 0.0), (5.0, 5.0), (50.0, 10.0)] {
            t.set_port("x", TI13::from(x));
            t.step();
            assert_eq!(t.port::<TI13>("y").valid(), Some(y), "{x}");
        }
    }
}
