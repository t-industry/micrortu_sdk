//! `level_alarm`: high and low alarms on a measured value, with a hysteresis
//! band and a delay set by the instance's configuration, and the limits by
//! params.

#![cfg_attr(not(test), no_std)]

/// The alarm logic, free of the SDK's types.
pub mod logic {
    use micrortu_sdk::control::{Hysteresis, OnDelay};

    /// The alarms of one signal.
    pub struct Alarms {
        above: Hysteresis,
        below: Hysteresis,
        high: OnDelay,
        low: OnDelay,
    }

    /// What the alarms say: `None` when the signal is invalid.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct State {
        pub high: Option<bool>,
        pub low: Option<bool>,
    }

    impl Alarms {
        /// Alarms in a process with steps of `period_s`.
        pub fn new(period_s: f32) -> Self {
            Self {
                above: Hysteresis::new(false),
                // starts "above the low limit": no low alarm at start
                below: Hysteresis::new(true),
                high: OnDelay::new(period_s),
                low: OnDelay::new(period_s),
            }
        }

        /// A high alarm once `x` stays above `high` for `delay_s`, cleared
        /// below `high - band`; a low alarm likewise below `low`, cleared
        /// above `low + band`.
        pub fn step(
            &mut self,
            x: Option<f32>,
            high: f32,
            low: f32,
            band: f32,
            delay_s: f32,
        ) -> State {
            let Some(x) = x else {
                // no value, no alarm state: restart the delays
                self.high.reset();
                self.low.reset();
                return State {
                    high: None,
                    low: None,
                };
            };
            let above = self.above.step(x, high - band, high);
            let below = !self.below.step(x, low, low + band);
            State {
                high: Some(self.high.step(above, delay_s)),
                low: Some(self.low.step(below, delay_s)),
            }
        }
    }
}

mod level_alarm {
    use crate::logic::{Alarms, State};
    use micrortu_sdk::control::Changed;
    use micrortu_sdk::{Config, FactoryInput, Shared, StepResult, params, ports, register_block};
    use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout};

    /// The configuration of an instance, in the project file:
    /// `"configuration": { "band": 0.1, "delay_s": 30 }`.
    #[repr(C)]
    #[derive(Config, IntoBytes, FromBytes, Immutable, KnownLayout)]
    #[block_names(level_alarm)]
    #[required = false]
    pub struct Conf {
        /// hysteresis band, in the unit of `x`
        pub band: f32,
        /// how long a limit must be crossed before the alarm, s
        pub delay_s: f32,
    }

    /// Without a configuration.
    const DEFAULT: Conf = Conf {
        band: 0.0,
        delay_s: 0.0,
    };

    pub struct LevelAlarm {
        conf: Conf,
        alarms: Alarms,
        logged: Changed<State>,
    }

    ports! {
        #[block_names(level_alarm)]
        pub struct Ports {
            /// the measured value
            x: TI13 In 1 1,
            /// high alarm
            high_alarm: TI1 Out 1 1,
            /// low alarm
            low_alarm: TI1 Out 1 1,
        }
    }

    params! {
        #[block_names(level_alarm)]
        pub struct Params {
            /// the high limit
            high: TI112 In 1 1,
            /// the low limit
            low: TI112 In 1 1,
        }
    }

    pub fn factory(f: &FactoryInput) -> Option<&'static mut LevelAlarm> {
        let conf = f.config::<Conf>().unwrap_or(DEFAULT);
        Some(micrortu_sdk::alloc(LevelAlarm {
            conf,
            alarms: Alarms::new(f.period_s()),
            logged: Changed::new(),
        }))
    }

    pub fn step(shared: &mut Shared, b: &mut LevelAlarm) -> StepResult {
        let (ports, params) = shared.bindings::<Ports, Params>();
        let state = b.alarms.step(
            ports.x.valid(),
            params.high.value,
            params.low.value,
            b.conf.band,
            b.conf.delay_s,
        );
        // invalid when there is no value; a valid `false` when there is no alarm
        *ports.high_alarm = state.high.into();
        *ports.low_alarm = state.low.into();

        // log on changes only, not every step
        if b.logged.step(state) {
            match state {
                State { high: None, .. } => micrortu_sdk::warn!("level_alarm: no value"),
                State {
                    high: Some(high),
                    low: Some(low),
                } => {
                    micrortu_sdk::info!("level_alarm: high {}, low {}", high, low);
                }
                State { .. } => {}
            }
        }
        0
    }

    register_block!(LevelAlarm, level_alarm, factory, step);
}

micrortu_sdk::app!(blocks = [level_alarm]);

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::level_alarm::{Conf, Params, Ports, factory, step};
    use super::logic::{Alarms, State};
    use micrortu_sdk::ie_base::{Kpa, TI1, TI13, TI112};
    use micrortu_sdk::testing::BlockTest;

    fn alarm(high: Option<bool>, low: Option<bool>) -> State {
        State { high, low }
    }

    #[test]
    fn high_alarm_with_delay_and_band() {
        // 1 s steps, limits 2..8, band 0.5, delay 2 s
        let mut a = Alarms::new(1.0);
        let mut step = |x| a.step(Some(x), 8.0, 2.0, 0.5, 2.0);
        assert_eq!(
            step(9.0),
            alarm(Some(false), Some(false)),
            "above: delay starts"
        );
        assert_eq!(step(9.0), alarm(Some(false), Some(false)), "1 s");
        assert_eq!(step(9.0), alarm(Some(true), Some(false)), "2 s: alarm");
        assert_eq!(
            step(7.8),
            alarm(Some(true), Some(false)),
            "in the band: stays"
        );
        assert_eq!(
            step(7.4),
            alarm(Some(false), Some(false)),
            "below the band: clears"
        );
    }

    #[test]
    fn low_alarm() {
        let mut a = Alarms::new(1.0);
        let mut step = |x| a.step(Some(x), 8.0, 2.0, 0.5, 0.0);
        assert_eq!(step(5.0), alarm(Some(false), Some(false)), "normal");
        assert_eq!(
            step(1.0),
            alarm(Some(false), Some(true)),
            "below: alarm, no delay"
        );
        assert_eq!(
            step(2.2),
            alarm(Some(false), Some(true)),
            "in the band: stays"
        );
        assert_eq!(
            step(2.6),
            alarm(Some(false), Some(false)),
            "above the band: clears"
        );
    }

    #[test]
    fn no_value_no_alarm_state() {
        let mut a = Alarms::new(1.0);
        a.step(Some(9.0), 8.0, 2.0, 0.0, 1.0);
        assert_eq!(
            a.step(None, 8.0, 2.0, 0.0, 1.0),
            alarm(None, None),
            "invalid"
        );
        assert_eq!(
            a.step(Some(9.0), 8.0, 2.0, 0.0, 1.0),
            alarm(Some(false), Some(false)),
            "delay restarted"
        );
    }

    #[test]
    fn the_block_with_a_configuration() {
        let mut t = BlockTest::new(factory, step)
            .with_ports::<Ports>()
            .with_params::<Params>()
            .period_ms(1000)
            .config(&Conf {
                band: 0.5,
                delay_s: 1.0,
            });
        t.set_param("high", TI112::new(8.0, Kpa::UNUSED));
        t.set_param("low", TI112::new(2.0, Kpa::UNUSED));
        t.set_port("x", TI13::from(9.0));
        t.step();
        assert_eq!(t.port::<TI1>("high_alarm").valid(), Some(false), "delayed");
        t.step();
        assert_eq!(t.port::<TI1>("high_alarm").valid(), Some(true), "after 1 s");
        t.set_port("x", TI13::INVALID);
        t.step();
        assert_eq!(t.port::<TI1>("high_alarm"), TI1::INVALID, "no value");
    }

    #[test]
    fn the_block_without_a_configuration() {
        let mut t = BlockTest::new(factory, step)
            .with_ports::<Ports>()
            .with_params::<Params>();
        t.set_param("high", TI112::new(8.0, Kpa::UNUSED));
        t.set_port("x", TI13::from(8.1));
        t.step();
        assert_eq!(
            t.port::<TI1>("high_alarm").valid(),
            Some(true),
            "no delay, no band"
        );
    }
}
