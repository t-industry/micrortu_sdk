//! `run_time_counter`: the operating hours of a piece of equipment, counted
//! while its run signal is on, kept across reboots and reset by a command.

#![cfg_attr(not(test), no_std)]

mod run_time_counter {
    use micrortu_sdk::{FactoryInput, Shared, StepResult, ports, register_block};

    pub struct RunTimeCounter {
        /// the hours, exactly; the point gets them every step
        hours: f32,
        /// what the block wrote to the point last
        written: f32,
        hours_per_step: f32,
    }

    ports! {
        #[block_names(run_time_counter)]
        pub struct Ports {
            /// the equipment runs
            run: TI1 In 1 1,
            /// reset command, cleared by the block once done
            clear: TI45 InOut 1 1,
            /// operating hours, bound to a persistent point
            hours: TI13 InOut 1 1,
        }
    }

    pub fn factory(f: &FactoryInput) -> Option<&'static mut RunTimeCounter> {
        Some(micrortu_sdk::alloc(RunTimeCounter {
            hours: 0.0,
            written: 0.0,
            hours_per_step: f.period_s() / 3600.0,
        }))
    }

    /// Picks up the hours restored from flash at boot.
    pub fn init(shared: &mut Shared, b: &mut RunTimeCounter) -> StepResult {
        let ports = shared.ports::<Ports>();
        b.hours = ports.hours.valid().unwrap_or(0.0);
        b.written = b.hours;
        micrortu_sdk::info!("run_time_counter: {} h", b.hours as u32);
        0
    }

    pub fn step(shared: &mut Shared, b: &mut RunTimeCounter) -> StepResult {
        let ports = shared.ports::<Ports>();

        if ports.clear.value.scs() {
            b.hours = 0.0;
            // a command the block clears: `InOut`, written back as off
            ports.clear.value.set_scs(false);
            micrortu_sdk::info!("run_time_counter: cleared");
        } else if let Some(set) = ports.hours.valid().filter(|&h| h != b.written) {
            // not what the block wrote: an operator set the hours
            b.hours = set;
        }

        // only a good run signal counts
        if ports.run.good() == Some(true) {
            b.hours += b.hours_per_step;
        }
        *ports.hours = b.hours.into();
        b.written = b.hours;
        0
    }

    register_block!(RunTimeCounter, run_time_counter, factory, init, step);
}

micrortu_sdk::app!(blocks = [run_time_counter]);

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::run_time_counter::{Ports, RunTimeCounter, factory, init, step};
    use micrortu_sdk::ie_base::{TI1, TI13, TI45};
    use micrortu_sdk::testing::BlockTest;

    /// 1 s steps
    fn block() -> BlockTest<RunTimeCounter> {
        BlockTest::new(factory, step)
            .with_init(init)
            .with_ports::<Ports>()
            .period_ms(1000)
    }

    fn hours(t: &BlockTest<RunTimeCounter>) -> f32 {
        t.port::<TI13>("hours").valid().expect("valid")
    }

    #[test]
    fn counts_while_running() {
        let mut t = block();
        t.set_port("run", TI1::from(true));
        for _ in 0..1800 {
            t.step();
        }
        assert!(
            (hours(&t) - 0.5).abs() < 1e-4,
            "half an hour: {}",
            hours(&t)
        );
        t.set_port("run", TI1::from(false));
        t.step();
        assert!((hours(&t) - 0.5).abs() < 1e-4, "stopped");
    }

    #[test]
    fn an_invalid_run_signal_does_not_count() {
        let mut t = block();
        t.set_port("run", TI1::INVALID);
        t.step();
        assert_eq!(hours(&t), 0.0, "not counted");
    }

    #[test]
    fn restored_at_boot() {
        let mut t = block();
        t.set_port("hours", TI13::from(1234.0));
        t.init();
        t.step();
        assert_eq!(hours(&t), 1234.0, "picked up in init");
    }

    #[test]
    fn the_clear_command_clears_and_resets_itself() {
        let mut t = block();
        t.set_port("hours", TI13::from(10.0));
        t.set_port("clear", TI45::from(true));
        t.step();
        assert_eq!(hours(&t), 0.0, "cleared");
        assert!(!t.port::<TI45>("clear").value.scs(), "command off again");
    }

    #[test]
    fn an_operator_sets_the_hours() {
        let mut t = block();
        t.step();
        t.set_port("hours", TI13::from(500.0));
        t.step();
        assert_eq!(hours(&t), 500.0, "taken over");
    }
}
