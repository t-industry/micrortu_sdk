# State and time

## Block state

A block's state is a plain Rust type. The factory creates one per instance with
[`alloc`](crate::alloc), which takes memory that lives as long as the
application:

```rust
# use micrortu_sdk::FactoryInput;
pub struct Pump {
    period_s: f32,
    running_for_s: f32,
}

pub fn factory(f: &FactoryInput) -> Option<&'static mut Pump> {
    Some(micrortu_sdk::alloc(Pump { period_s: f.period_s(), running_for_s: 0.0 }))
}
# fn main() { factory(&FactoryInput::new(100)).unwrap(); }
```

Don't keep a block's state in a `static` or a `StaticCell`: there is one for
the whole application, and a second instance of the block would trap on
`StaticCell::init` or share the first one's state.

Keep the logic in methods of the state type, free of the SDK's types, and let
`step` only translate ports to arguments and results to ports. The logic is
then easy to test; see [testing](crate::guide::testing).

## Time

Blocks have no clock: time is steps of the block's process.
[`FactoryInput`](crate::FactoryInput) gives the period:

- [`period_s`](crate::FactoryInput::period_s): the period in seconds;
- [`steps`](crate::FactoryInput::steps): the whole number of steps closest
  to a time, at least 1.

[`Shared::cycle_counter`](crate::Shared::cycle_counter) counts the process's
steps: 0 in `init` and in the first step, then 1, 2, 3, ... Use it for work
every n steps:

```rust
# use micrortu_sdk::{FactoryInput, Shared};
# let f = FactoryInput::new(100);
# let shared = Shared::new();
let every = u64::from(f.steps(60.0)); // once a minute
if shared.cycle_counter.is_multiple_of(every) {
    // ...
}
```

## Timers

[`control`](crate::control) has the usual building blocks, step-based and
created with the period:

- [`OnDelay`](crate::control::OnDelay), [`OffDelay`](crate::control::OffDelay)
  and [`Pulse`](crate::control::Pulse): the IEC 61131-3 `TON`, `TOF` and `TP`;
- [`RisingEdge`](crate::control::RisingEdge) and
  [`FallingEdge`](crate::control::FallingEdge);
- [`Hysteresis`](crate::control::Hysteresis): a two-threshold comparator;
- [`RateLimiter`](crate::control::RateLimiter): a ramp;
- [`Changed`](crate::control::Changed): true when a value changes, to log on
  transitions.

```rust
use micrortu_sdk::control::{OnDelay, RisingEdge};
use micrortu_sdk::FactoryInput;

pub struct Starter {
    start: RisingEdge,
    confirm: OnDelay,
}

impl Starter {
    pub fn new(f: &FactoryInput) -> Self {
        Self { start: RisingEdge::new(), confirm: OnDelay::new(f.period_s()) }
    }

    /// True once the feedback has been on for `delay_s` after a start.
    pub fn step(&mut self, start: bool, feedback: bool, delay_s: f32) -> (bool, bool) {
        let started = self.start.step(start);
        let confirmed = self.confirm.step(feedback, delay_s);
        (started, confirmed)
    }
}
# fn main() { Starter::new(&FactoryInput::new(100)).step(true, true, 0.0); }
```

Times are passed on every step because they usually come from params an
operator can change.

## State machines

A Rust `enum` is a good state machine; keep what each state needs in its
variant:

```rust
enum Phase {
    Idle,
    Running { left: u32 },
    Pause { left: u32 },
}

impl Phase {
    fn step(self, enabled: bool, run_steps: u32, pause_steps: u32) -> Self {
        match self {
            _ if !enabled => Self::Idle,
            Self::Idle => Self::Running { left: run_steps },
            Self::Running { left: 0 } => Self::Pause { left: pause_steps },
            Self::Running { left } => Self::Running { left: left - 1 },
            Self::Pause { left: 0 } => Self::Running { left: run_steps },
            Self::Pause { left } => Self::Pause { left: left - 1 },
        }
    }
}
# fn main() { let _ = Phase::Idle.step(true, 2, 2); }
```

## Persistence

The block's state is lost on a reboot. Points are not, if the project says so:
a point with `"persist": true` is saved in flash (at most once a second, when
it moved by more than its `deadband`) and restored at boot, before the blocks'
`init`.

To keep a value across reboots, bind an `InOut` port to a persistent point,
read it in `init` and write it back:

```json5
{ "name": "run_hours", "ca": [1, 1], "ioa": [0, 1, 1], "ti": 13,
  "initial_value": 0.0, "persist": true, "deadband": 0.1 },
```

```rust
use micrortu_sdk::{ports, register_block, FactoryInput, Shared, StepResult};

pub struct RunHours {
    hours: f32,
    /// what the block wrote last
    written: f32,
    hours_per_step: f32,
}

ports! {
    #[block_names(run_hours)]
    pub struct Ports {
        /// running
        run: TI1 In 1 1,
        /// the hours, persistent
        hours: TI13 InOut 1 1,
    }
}

pub fn factory(f: &FactoryInput) -> Option<&'static mut RunHours> {
    let hours_per_step = f.period_s() / 3600.0;
    Some(micrortu_sdk::alloc(RunHours { hours: 0.0, written: 0.0, hours_per_step }))
}

/// Picks up the restored value.
pub fn init(shared: &mut Shared, b: &mut RunHours) -> StepResult {
    let ports = shared.ports::<Ports>();
    b.hours = ports.hours.valid().unwrap_or(0.0);
    b.written = b.hours;
    0
}

pub fn step(shared: &mut Shared, b: &mut RunHours) -> StepResult {
    let ports = shared.ports::<Ports>();
    // not what the block wrote: an operator set it, take it over
    if let Some(set) = ports.hours.valid().filter(|&h| h != b.written) {
        b.hours = set;
    }
    if ports.run.good() == Some(true) {
        b.hours += b.hours_per_step;
    }
    *ports.hours = b.hours.into();
    b.written = b.hours;
    0
}

register_block!(RunHours, run_hours, factory, init, step);
# fn main() {}
```

The block keeps the exact value in its state and writes it every step; the
`deadband` decides how often the flash is written. A non-discrete persistent
point needs a deadband.

An operator can write the point too, to reset the hours, say. The write lands
between steps, so the block sees an `InOut` value other than the one it wrote
last, and takes it over. The `run_time_counter` example resets with a command
instead.

Next: [configuration](crate::guide::configuration).
