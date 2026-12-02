//! `pump_exercise`: runs a pump that has stood idle for a while, so that it
//! doesn't seize: after `idle_h` hours without running, for `run_s` seconds.
//!
//! The countdown to the next exercise is kept in a persistent point, so a
//! reboot doesn't restart it.

#![cfg_attr(not(test), no_std)]

/// The logic, free of the SDK's types.
pub mod logic {
    use micrortu_sdk::control::steps_for;

    /// What the exercise is doing. `left` counts the steps of the phase
    /// still to come, this one included.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Phase {
        /// Exercising is switched off.
        Disabled,
        /// Waiting for the pump to have been idle long enough.
        Waiting { left: u32 },
        /// Running the pump.
        Exercising { left: u32 },
    }

    pub struct Inputs {
        /// exercising is switched on
        pub enabled: bool,
        /// the pump runs anyway, for the process
        pub running: bool,
        /// idle time before an exercise, s
        pub idle_s: f32,
        /// length of an exercise, s
        pub run_s: f32,
    }

    #[derive(Debug, PartialEq)]
    pub struct Outputs {
        /// run the pump
        pub pump: bool,
        /// time to the next exercise, s
        pub wait_s: u32,
    }

    pub struct Exercise {
        period_s: f32,
        phase: Phase,
    }

    impl Exercise {
        /// Steps of `period_s`, `wait_s` to the first exercise (restored
        /// from the last run), or a full idle time if `None`.
        pub fn new(period_s: f32, wait_s: Option<u32>) -> Self {
            let phase = match wait_s {
                Some(s) => Phase::Waiting {
                    left: steps_for(s as f32, period_s),
                },
                None => Phase::Disabled,
            };
            Self { period_s, phase }
        }

        pub fn phase(&self) -> Phase {
            self.phase
        }

        pub fn step(&mut self, i: &Inputs) -> Outputs {
            let idle = steps_for(i.idle_s, self.period_s);
            let run = steps_for(i.run_s, self.period_s);
            self.phase = match self.phase {
                _ if !i.enabled => Phase::Disabled,
                // running for the process is as good as an exercise
                _ if i.running => Phase::Waiting { left: idle },
                Phase::Disabled => Phase::Waiting { left: idle },
                // `min`: an operator may have shortened the idle time
                Phase::Waiting { left } if left.min(idle) > 1 => Phase::Waiting {
                    left: left.min(idle) - 1,
                },
                // idle long enough: exercise, unless its length is 0
                Phase::Waiting { .. } if run > 0 => Phase::Exercising { left: run },
                Phase::Waiting { .. } => Phase::Waiting { left: idle },
                Phase::Exercising { left } if left > 1 => Phase::Exercising { left: left - 1 },
                Phase::Exercising { .. } => Phase::Waiting { left: idle },
            };
            let pump = matches!(self.phase, Phase::Exercising { .. });
            let wait = match self.phase {
                Phase::Waiting { left } => left,
                Phase::Disabled | Phase::Exercising { .. } => idle,
            };
            Outputs {
                pump,
                wait_s: (wait as f32 * self.period_s) as u32,
            }
        }
    }
}

mod pump_exercise {
    use crate::logic::{Exercise, Inputs, Phase};
    use micrortu_sdk::control::Changed;
    use micrortu_sdk::ie_base::TI45;
    use micrortu_sdk::{FactoryInput, Shared, StepResult, params, ports, register_block};

    pub struct PumpExercise {
        period_s: f32,
        exercise: Exercise,
        /// to log the phase when it changes, not in every step
        logged: Changed<u8>,
    }

    ports! {
        #[block_names(pump_exercise)]
        pub struct Ports {
            /// exercising switched on
            enable: TI45 In 1 1,
            /// the pump runs for the process; restarts the idle time
            running: TI1 In 1 1 ?,
            /// run the pump: combine with the process's own run command
            pump: TI45 Out 1 1,
            /// exercising now, for the display
            exercising: TI1 Out 1 1,
            /// time to the next exercise, s; bound to a persistent point
            wait_s: TI136 InOut 1 1,
        }
    }

    params! {
        #[block_names(pump_exercise)]
        pub struct Params {
            /// idle time before an exercise, h
            idle_h: TI112 In 1 1,
            /// length of an exercise, s
            run_s: TI112 In 1 1,
        }
    }

    pub fn factory(f: &FactoryInput) -> Option<&'static mut PumpExercise> {
        Some(micrortu_sdk::alloc(PumpExercise {
            period_s: f.period_s(),
            exercise: Exercise::new(f.period_s(), None),
            logged: Changed::new(),
        }))
    }

    /// Picks up the countdown restored at boot.
    pub fn init(shared: &mut Shared, b: &mut PumpExercise) -> StepResult {
        let ports = shared.ports::<Ports>();
        let wait_s = ports.wait_s.valid().filter(|&s| s > 0);
        b.exercise = Exercise::new(b.period_s, wait_s);
        0
    }

    pub fn step(shared: &mut Shared, b: &mut PumpExercise) -> StepResult {
        let (ports, params) = shared.bindings::<Ports, Params>();
        let out = b.exercise.step(&Inputs {
            enabled: ports.enable.value.scs(),
            running: ports.running.is_some_and(|r| r.good() == Some(true)),
            idle_s: params.idle_h.value * 3600.0,
            run_s: params.run_s.value,
        });

        *ports.pump = TI45::from(out.pump);
        *ports.exercising = out.pump.into();
        *ports.wait_s = Some(out.wait_s).into();

        let phase = b.exercise.phase();
        let code = match phase {
            Phase::Disabled => 0,
            Phase::Waiting { .. } => 1,
            Phase::Exercising { .. } => 2,
        };
        if b.logged.step(code) {
            match phase {
                Phase::Disabled => micrortu_sdk::info!("pump_exercise: off"),
                Phase::Waiting { .. } => {
                    micrortu_sdk::info!("pump_exercise: next in {} s", out.wait_s);
                }
                Phase::Exercising { .. } => micrortu_sdk::info!("pump_exercise: exercising"),
            }
        }
        0
    }

    register_block!(PumpExercise, pump_exercise, factory, init, step);
}

micrortu_sdk::app!(blocks = [pump_exercise]);

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::logic::{Exercise, Inputs, Outputs, Phase};

    /// 1 s steps; exercise for 3 s after 10 s idle
    fn inputs(enabled: bool, running: bool) -> Inputs {
        Inputs {
            enabled,
            running,
            idle_s: 10.0,
            run_s: 3.0,
        }
    }

    /// Steps `n` times; the pump in each step.
    fn run(e: &mut Exercise, i: &Inputs, n: usize) -> Vec<bool> {
        (0..n).map(|_| e.step(i).pump).collect()
    }

    #[test]
    fn exercises_after_the_idle_time() {
        let mut e = Exercise::new(1.0, None);
        let pump = run(&mut e, &inputs(true, false), 24);
        let on: Vec<usize> = (0..24).filter(|&k| pump[k]).collect();
        assert_eq!(
            on,
            [10, 11, 12, 23],
            "10 s idle, 3 s running, 10 s idle again"
        );
    }

    #[test]
    fn running_restarts_the_idle_time() {
        let mut e = Exercise::new(1.0, None);
        run(&mut e, &inputs(true, false), 8);
        assert_eq!(
            e.step(&inputs(true, true)),
            Outputs {
                pump: false,
                wait_s: 10
            },
            "restarted"
        );
        let pump = run(&mut e, &inputs(true, false), 10);
        assert_eq!(
            pump.iter().position(|&p| p),
            Some(9),
            "10 s after the pump stopped"
        );
    }

    #[test]
    fn zero_times() {
        let mut e = Exercise::new(1.0, None);
        let zero_run = Inputs {
            enabled: true,
            running: false,
            idle_s: 2.0,
            run_s: 0.0,
        };
        assert!(
            !run(&mut e, &zero_run, 10).contains(&true),
            "an exercise of 0 s: none"
        );
        let zero_idle = Inputs {
            enabled: true,
            running: false,
            idle_s: 0.0,
            run_s: 2.0,
        };
        assert!(
            run(&mut e, &zero_idle, 10).contains(&true),
            "no idle time: no panic"
        );
    }

    #[test]
    fn disabled_does_nothing() {
        let mut e = Exercise::new(1.0, None);
        assert!(
            !run(&mut e, &inputs(false, false), 100).contains(&true),
            "never"
        );
        assert_eq!(e.phase(), Phase::Disabled, "disabled");
    }

    #[test]
    fn the_countdown_survives_a_reboot() {
        let mut e = Exercise::new(1.0, Some(3));
        // published "3 s" in the step before the reboot: the exercise starts
        // in the third step after it
        let pump = run(&mut e, &inputs(true, false), 5);
        assert_eq!(
            pump,
            [false, false, true, true, true],
            "3 s left from before the reboot"
        );
    }

    #[test]
    fn the_block() {
        use super::pump_exercise::{Params, Ports, factory, init, step};
        use micrortu_sdk::ie_base::{Kpa, TI1, TI45, TI112, TI136};
        use micrortu_sdk::testing::BlockTest;

        let mut t = BlockTest::new(factory, step)
            .with_init(init)
            .with_ports::<Ports>()
            .with_params::<Params>()
            .period_ms(1000);
        t.set_param("idle_h", TI112::new(1.0, Kpa::UNUSED));
        t.set_param("run_s", TI112::new(5.0, Kpa::UNUSED));
        t.set_port("enable", TI45::from(true));
        // 2 s left, restored at boot
        t.set_port("wait_s", TI136::from(Some(2)));
        t.unbind("running");
        for _ in 0..3 {
            t.step();
        }
        assert!(t.port::<TI45>("pump").value.scs(), "exercising");
        assert_eq!(t.port::<TI1>("exercising").valid(), Some(true), "readback");
        assert_eq!(
            t.port::<TI136>("wait_s").valid(),
            Some(3600),
            "next one in an hour"
        );
    }
}
