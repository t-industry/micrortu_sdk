//! {{project-name}}: MicroRTU blocks.
//!
//! The guide: <https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/index.html>.
//! Build with `cargo build --release`, test with `cargo {% if library %}test{% else %}test-host{% endif %}`.

// The blob is `no_std`: smaller, and the panic handler comes from `app!`.
// Tests run on the host, with `std`.
#![cfg_attr(not(test), no_std)]

{% if library %}pub {% endif %}mod counter {
    use micrortu_sdk::{FactoryInput, Shared, StepResult, ports, register_block};

    /// The state of one instance of the block.
    pub struct Counter;

    ports! {
        #[block_names(counter)]
        pub struct Ports {
            /// counts the steps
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
{% if library %}
micrortu_sdk::export_blocks!(counter);
{% else %}
// Last: the panic handler, the module's `init` and the blocks' metadata.
micrortu_sdk::app!(blocks = [counter]);
{% endif %}
// Host-only: the device's wasm target can't run tests.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use crate::counter::{Ports, factory, step};
    use micrortu_sdk::ie_base::TI13;
    use micrortu_sdk::testing::BlockTest;

    #[test]
    fn counts() {
        let mut t = BlockTest::new(factory, step).with_ports::<Ports>();
        t.set_port("count", TI13::from(1.0));
        assert_eq!(t.step(), 0, "step succeeds");
        assert_eq!(t.port::<TI13>("count").valid(), Some(2.0), "counted");
    }
}
