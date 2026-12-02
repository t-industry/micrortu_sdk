//! Building blocks of control logic: edges, timers, hysteresis, a rate
//! limiter and change detection. Use them inside your block state, created in
//! the factory and stepped once per block step.
//!
//! Timers count whole steps of the block's process. They take the period at
//! construction ([`FactoryInput::period_s`](crate::FactoryInput::period_s)) and
//! the time on every step, because times usually come from params that an
//! operator can change while the block runs. A time is rounded to the nearest
//! whole number of steps.
//!
//! ```
//! use micrortu_sdk::control::{Hysteresis, OnDelay};
//! use micrortu_sdk::FactoryInput;
//!
//! /// High level alarm: on when the level stays above `high` for `delay_s`,
//! /// off when it falls below `high - band`.
//! pub struct LevelAlarm {
//!     above: Hysteresis,
//!     delay: OnDelay,
//! }
//!
//! impl LevelAlarm {
//!     pub fn new(f: &FactoryInput) -> Self {
//!         Self { above: Hysteresis::new(false), delay: OnDelay::new(f.period_s()) }
//!     }
//!
//!     pub fn step(&mut self, level: f32, high: f32, band: f32, delay_s: f32) -> bool {
//!         let above = self.above.step(level, high - band, high);
//!         self.delay.step(above, delay_s)
//!     }
//! }
//!
//! let mut alarm = LevelAlarm::new(&FactoryInput::new(1000)); // 1 s steps
//! assert!(!alarm.step(9.0, 8.0, 0.5, 2.0), "above: delay starts");
//! assert!(!alarm.step(9.0, 8.0, 0.5, 2.0), "1 s above");
//! assert!(alarm.step(9.0, 8.0, 0.5, 2.0), "2 s above: alarm");
//! assert!(alarm.step(7.8, 8.0, 0.5, 2.0), "inside the band: stays on");
//! assert!(!alarm.step(7.0, 8.0, 0.5, 2.0), "below the band: off");
//! ```

/// The number of steps of `period_s` closest to `seconds`: 0 for NaN, zero
/// or negative times, saturating at `u32::MAX`.
#[must_use]
pub fn steps_for(seconds: f32, period_s: f32) -> u32 {
    // `as` saturates, and NaN becomes 0
    (seconds / period_s + 0.5) as u32
}

/// True in the step the input turns true (IEC 61131-3 `R_TRIG`). An input
/// that is true in the first step counts as a rising edge.
#[derive(Debug, Clone, Default)]
pub struct RisingEdge {
    last: bool,
}

impl RisingEdge {
    /// A detector whose input was false.
    #[must_use]
    pub const fn new() -> Self {
        Self { last: false }
    }

    /// True if `input` is true and was false in the previous step.
    pub fn step(&mut self, input: bool) -> bool {
        let edge = input && !self.last;
        self.last = input;
        edge
    }
}

/// True in the step the input turns false (IEC 61131-3 `F_TRIG`).
#[derive(Debug, Clone, Default)]
pub struct FallingEdge {
    last: bool,
}

impl FallingEdge {
    /// A detector whose input was false.
    #[must_use]
    pub const fn new() -> Self {
        Self { last: false }
    }

    /// True if `input` is false and was true in the previous step.
    pub fn step(&mut self, input: bool) -> bool {
        let edge = !input && self.last;
        self.last = input;
        edge
    }
}

/// On-delay timer (IEC 61131-3 `TON`): the output turns true once the input
/// has been true for the delay, and false with the input.
///
/// ```
/// # use micrortu_sdk::control::OnDelay;
/// let mut t = OnDelay::new(0.5);
/// let out: Vec<bool> = [true, true, true, false, true]
///     .into_iter()
///     .map(|input| t.step(input, 1.0))
///     .collect();
/// assert_eq!(out, [false, false, true, false, false]);
/// ```
#[derive(Debug, Clone)]
pub struct OnDelay {
    period_s: f32,
    /// Steps the input has been true before this one; `None` while false.
    on_for: Option<u32>,
}

impl OnDelay {
    /// A timer in a process with steps of `period_s` seconds.
    #[must_use]
    pub const fn new(period_s: f32) -> Self {
        Self {
            period_s,
            on_for: None,
        }
    }

    /// Steps the timer. A delay of 0 passes the input through.
    pub fn step(&mut self, input: bool, delay_s: f32) -> bool {
        if !input {
            self.on_for = None;
            return false;
        }
        let on_for = self.on_for.map_or(0, |n| n.saturating_add(1));
        self.on_for = Some(on_for);
        on_for >= steps_for(delay_s, self.period_s)
    }

    /// How long the input has been true, in seconds: 0 in its first step
    /// and while it is false.
    #[must_use]
    pub fn elapsed_s(&self) -> f32 {
        self.on_for.map_or(0.0, |n| n as f32 * self.period_s)
    }

    /// Restarts the timer as if the input were false.
    pub fn reset(&mut self) {
        self.on_for = None;
    }
}

/// Off-delay timer (IEC 61131-3 `TOF`): the output follows the input when it
/// turns true and stays true for the delay after it turns false.
///
/// ```
/// # use micrortu_sdk::control::OffDelay;
/// let mut t = OffDelay::new(1.0);
/// let out: Vec<bool> = [true, false, false, false, false]
///     .into_iter()
///     .map(|input| t.step(input, 2.0))
///     .collect();
/// assert_eq!(out, [true, true, true, false, false]);
/// ```
#[derive(Debug, Clone)]
pub struct OffDelay {
    period_s: f32,
    out: bool,
    /// Steps since the input turned false.
    off_for: u32,
}

impl OffDelay {
    /// A timer in a process with steps of `period_s` seconds.
    #[must_use]
    pub const fn new(period_s: f32) -> Self {
        Self {
            period_s,
            out: false,
            off_for: 0,
        }
    }

    /// Steps the timer. A delay of 0 passes the input through.
    pub fn step(&mut self, input: bool, delay_s: f32) -> bool {
        if input {
            self.out = true;
            self.off_for = 0;
        } else if self.out {
            self.off_for = self.off_for.saturating_add(1);
            self.out = self.off_for <= steps_for(delay_s, self.period_s);
        }
        self.out
    }
}

/// Pulse timer (IEC 61131-3 `TP`): a rising edge of the trigger starts a
/// pulse of the given width; edges during the pulse are ignored.
///
/// ```
/// # use micrortu_sdk::control::Pulse;
/// let mut t = Pulse::new(1.0);
/// let out: Vec<bool> = [true, false, true, false, false]
///     .into_iter()
///     .map(|trigger| t.step(trigger, 3.0))
///     .collect();
/// assert_eq!(out, [true, true, true, false, false]);
/// ```
#[derive(Debug, Clone)]
pub struct Pulse {
    period_s: f32,
    edge: RisingEdge,
    left: u32,
}

impl Pulse {
    /// A timer in a process with steps of `period_s` seconds.
    #[must_use]
    pub const fn new(period_s: f32) -> Self {
        Self {
            period_s,
            edge: RisingEdge::new(),
            left: 0,
        }
    }

    /// Steps the timer. The width is read when the pulse starts; a width of
    /// 0 gives no pulse.
    pub fn step(&mut self, trigger: bool, width_s: f32) -> bool {
        if self.edge.step(trigger) && self.left == 0 {
            self.left = steps_for(width_s, self.period_s);
        }
        if self.left > 0 {
            self.left -= 1;
            true
        } else {
            false
        }
    }
}

/// A comparator with hysteresis: true once the input rises above `high`,
/// false once it falls below `low`, unchanged in between and for NaN.
///
/// For a low alarm, invert it: `!h.step(x, low, low + band)` is true below
/// `low` until the input rises above `low + band`.
#[derive(Debug, Clone)]
pub struct Hysteresis {
    state: bool,
}

impl Hysteresis {
    /// A comparator starting in `state`.
    #[must_use]
    pub const fn new(state: bool) -> Self {
        Self { state }
    }

    /// Compares `x` with the band `low..=high`.
    pub fn step(&mut self, x: f32, low: f32, high: f32) -> bool {
        if x > high {
            self.state = true;
        } else if x < low {
            self.state = false;
        }
        self.state
    }

    /// The state after the last step.
    #[must_use]
    pub const fn state(&self) -> bool {
        self.state
    }
}

/// Limits how fast a value changes: the output follows the target, by at
/// most `rise_per_s` up and `fall_per_s` down per second. It starts at the
/// first target.
///
/// ```
/// # use micrortu_sdk::control::RateLimiter;
/// let mut r = RateLimiter::new(1.0);
/// assert_eq!(r.step(0.0, 2.0, 5.0), 0.0);
/// assert_eq!(r.step(10.0, 2.0, 5.0), 2.0);
/// assert_eq!(r.step(10.0, 2.0, 5.0), 4.0);
/// assert_eq!(r.step(0.0, 2.0, 5.0), 0.0);
/// ```
#[derive(Debug, Clone)]
pub struct RateLimiter {
    period_s: f32,
    y: Option<f32>,
}

impl RateLimiter {
    /// A limiter in a process with steps of `period_s` seconds.
    #[must_use]
    pub const fn new(period_s: f32) -> Self {
        Self { period_s, y: None }
    }

    /// Steps the limiter. A NaN target keeps the output.
    pub fn step(&mut self, target: f32, rise_per_s: f32, fall_per_s: f32) -> f32 {
        let y = match self.y {
            _ if target.is_nan() => return self.y.unwrap_or(target),
            None => target,
            Some(y) => {
                let up = y + rise_per_s * self.period_s;
                let down = y - fall_per_s * self.period_s;
                if target > up {
                    up
                } else if target < down {
                    down
                } else {
                    target
                }
            }
        };
        self.y = Some(y);
        y
    }

    /// The output after the last step, `None` before the first.
    #[must_use]
    pub const fn output(&self) -> Option<f32> {
        self.y
    }

    /// Sets the output, or with `None` makes the next step start at its
    /// target.
    pub fn reset(&mut self, y: Option<f32>) {
        self.y = y;
    }
}

/// True when a value differs from the one in the previous step, and in the
/// first step: to log a state on change rather than in every step.
///
/// ```
/// # use micrortu_sdk::control::Changed;
/// let mut changed = Changed::new();
/// let log: Vec<bool> = [1, 1, 2, 2, 1].into_iter().map(|s| changed.step(s)).collect();
/// assert_eq!(log, [true, false, true, false, true]);
/// ```
#[derive(Debug, Clone, Default)]
pub struct Changed<T> {
    last: Option<T>,
}

impl<T: PartialEq + Copy> Changed<T> {
    /// A detector that hasn't seen a value yet.
    #[must_use]
    pub const fn new() -> Self {
        Self { last: None }
    }

    /// True if `value` differs from the previous one or is the first.
    pub fn step(&mut self, value: T) -> bool {
        let changed = self.last != Some(value);
        self.last = Some(value);
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run<T>(inputs: &[T], mut f: impl FnMut(T) -> bool) -> std::vec::Vec<bool>
    where
        T: Copy,
    {
        inputs.iter().map(|&x| f(x)).collect()
    }

    #[test]
    fn steps_rounding() {
        assert_eq!(steps_for(0.7, 0.1), 7, "0.7 / 0.1 is 6.9999");
        assert_eq!(steps_for(0.24, 0.1), 2, "rounds down");
        assert_eq!(steps_for(0.25, 0.1), 3, "rounds half up");
        assert_eq!(steps_for(f32::NAN, 0.1), 0, "NaN");
        assert_eq!(steps_for(-1.0, 0.1), 0, "negative");
        assert_eq!(steps_for(1e30, 0.1), u32::MAX, "saturates");
    }

    #[test]
    fn edges() {
        let mut r = RisingEdge::new();
        assert_eq!(
            run(&[true, true, false, true], |x| r.step(x)),
            [true, false, false, true],
            "rising"
        );
        let mut f = FallingEdge::new();
        assert_eq!(
            run(&[false, true, false, false], |x| f.step(x)),
            [false, false, true, false],
            "falling"
        );
    }

    #[test]
    fn on_delay() {
        let mut t = OnDelay::new(0.1);
        assert_eq!(
            run(&[true, false, true], |x| t.step(x, 0.0)),
            [true, false, true],
            "0 delay"
        );
        let mut t = OnDelay::new(0.1);
        let out = run(&[true; 4], |x| t.step(x, 0.3));
        assert_eq!(out, [false, false, false, true], "0.3 s at 0.1 s");
        assert!((t.elapsed_s() - 0.3).abs() < 1e-6, "elapsed");
        t.reset();
        assert!(!t.step(true, 0.3), "reset restarts");
        assert!(t.step(true, f32::NAN), "a NaN delay is 0 steps");
    }

    #[test]
    fn off_delay() {
        let mut t = OffDelay::new(0.1);
        assert_eq!(
            run(&[true, false, false], |x| t.step(x, 0.0)),
            [true, false, false],
            "0 delay"
        );
        let mut t = OffDelay::new(0.1);
        let out = run(&[false, true, false, true, false, false, false], |x| {
            t.step(x, 0.2)
        });
        assert_eq!(
            out,
            [false, true, true, true, true, true, false],
            "retriggered"
        );
    }

    #[test]
    fn pulse() {
        let mut t = Pulse::new(0.1);
        assert_eq!(
            run(&[true, true, true], |x| t.step(x, 0.0)),
            [false, false, false],
            "0 width"
        );
        let mut t = Pulse::new(0.1);
        let out = run(&[true, true, false, false, true, false], |x| t.step(x, 0.2));
        assert_eq!(out, [true, true, false, false, true, true], "two pulses");
    }

    #[test]
    fn hysteresis() {
        let mut h = Hysteresis::new(false);
        let out = run(&[5.0, 11.0, 9.0, f32::NAN, 4.0, 9.0], |x| {
            h.step(x, 5.0, 10.0)
        });
        assert_eq!(out, [false, true, true, true, false, false], "band 5..10");
    }

    #[test]
    fn rate_limiter() {
        let mut r = RateLimiter::new(0.5);
        assert!(
            r.step(f32::NAN, 1.0, 1.0).is_nan(),
            "NaN before the first value"
        );
        assert_eq!(r.step(1.0, 1.0, 1.0), 1.0, "starts at the target");
        assert_eq!(r.step(3.0, 1.0, 1.0), 1.5, "rises 0.5 per step");
        assert_eq!(r.step(f32::NAN, 1.0, 1.0), 1.5, "NaN keeps");
        r.reset(None);
        assert_eq!(r.step(-4.0, 1.0, 1.0), -4.0, "reset: starts at the target");
    }
}
