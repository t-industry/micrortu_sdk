//! The smallest application: one block, `counter`, that adds 1 to a point in
//! every step.

// The blob is `no_std`: smaller, and `app!` provides the panic handler. Host
// tests have `std`.
#![cfg_attr(not(test), no_std)]

mod counter {
    use micrortu_sdk::{FactoryInput, Shared, StepResult, ports, register_block};

    /// The state of one instance: here, nothing.
    pub struct Counter;

    ports! {
        #[block_names(counter)]
        pub struct Ports {
            /// the count, kept in the point: read, incremented, written back
            count: TI13 InOut 1 1,
        }
    }

    /// Called once for every instance of the block in the project.
    pub fn factory(_: &FactoryInput) -> Option<&'static mut Counter> {
        Some(micrortu_sdk::alloc(Counter))
    }

    /// Called every period of the block's process.
    pub fn step(shared: &mut Shared, _: &mut Counter) -> StepResult {
        let ports = shared.ports::<Ports>();
        ports.count.value += 1.0;
        0
    }

    register_block!(Counter, counter, factory, step);
}

/// Runs once when the application starts.
fn start() {
    micrortu_sdk::info!("counter application started");
}

micrortu_sdk::app!(init = start, blocks = [counter]);

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::counter::{Ports, factory, step};
    use micrortu_sdk::ie_base::TI13;
    use micrortu_sdk::testing::BlockTest;

    #[test]
    fn counts_from_the_point_value() {
        let mut t = BlockTest::new(factory, step).with_ports::<Ports>();
        t.set_port("count", TI13::from(10.0));
        for _ in 0..3 {
            assert_eq!(t.step(), 0, "step succeeds");
        }
        assert_eq!(t.port::<TI13>("count").valid(), Some(13.0), "three steps");
    }

    #[test]
    fn instances_are_independent() {
        let mut a = BlockTest::new(factory, step).with_ports::<Ports>();
        let mut b = BlockTest::new(factory, step).with_ports::<Ports>();
        a.step();
        a.step();
        b.step();
        assert_eq!(a.port::<TI13>("count").valid(), Some(2.0), "a");
        assert_eq!(b.port::<TI13>("count").valid(), Some(1.0), "b");
    }
}
