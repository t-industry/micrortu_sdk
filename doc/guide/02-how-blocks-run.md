# How blocks run

## Processes and periods

Every base control period (`base_control_period_milliseconds`, 10 ms to
100 s) the device:

1. reads its local inputs;
2. runs the logic processes due in this period: a process runs every
   `control_period_multiplier` base periods, the processes in the order of
   `process_list`, the blocks of a process in the order of its
   `block_instances`;
3. writes its local outputs.

The period of a block's process, base period × multiplier, is what its
factory gets as [`FactoryInput::control_period_ms`](crate::FactoryInput::control_period_ms).

What a block reads of points that other blocks write depends on the process's
`execution`:

- `"latched"` (the default): the values at the start of the base period. A
  value passed from block to block arrives one process period later: a control
  loop through two blocks has one period of dead time, and the order of the
  blocks doesn't matter.
- `"immediate"`: the values as they are when the block runs, written already
  by the blocks before it. A chain of blocks in order acts within one period.

```json5
{ "name": "control", "control_period_multiplier": 10, "execution": "immediate",
  "block_instances": [ /* ... */ ] },
```

Operators (IEC 104, the web, the display) write points between the steps,
never during one.

## The life of a block

When the application starts, the device loads the wasm blob once, in one wasm
instance, and calls:

1. the module's `init` export (from [`app!`](crate::app));
2. for every block instance in the project, in order, the block's **factory**
   with the instance's [`FactoryInput`](crate::FactoryInput): its process
   period and configuration. The factory creates the instance's state;
3. for every instance, its **init**, with the ports and params latched (and
   [`Shared::cycle_counter`](crate::Shared::cycle_counter) 0): the place to
   pick up values restored from persistent points;
4. then, every period of the instance's process, its **step**.

All instances of all blocks share the one wasm instance. A block type used
twice in the project has its factory called twice: each call must return its
own state, so allocate it with [`alloc`](crate::alloc), never from a single
`static`.

```rust
# use micrortu_sdk::{FactoryInput, StepResult, Shared};
pub struct Delay {
    steps: u32,
    left: u32,
}

pub fn factory(f: &FactoryInput) -> Option<&'static mut Delay> {
    let steps = f.steps(5.0); // 5 s in steps of this instance's process
    Some(micrortu_sdk::alloc(Delay { steps, left: steps }))
}
# fn main() { assert_eq!(factory(&FactoryInput::new(100)).unwrap().steps, 50); }
```

A factory that returns `None` stops the application from loading
(`FailedToCreateBlock`).

## Errors

`init` and `step` return a [`StepResult`](crate::StepResult): 0 for success.
Any other value is an error, and so is a trap: a panic, an out-of-bounds index,
`unwrap` on `None`, a division of an integer by zero. On an error the device:

- logs it, with the block's name and the code;
- drops whatever the block wrote in that call;
- marks the points bound to the block's `Out` and `InOut` ports invalid, so
  the rest of the application sees the values are stale.

The block keeps being stepped; the next successful step writes valid values
again. A trap doesn't unwind: the state is left as it was at the trap, so keep
it consistent, or avoid trapping. A panic message is never printed (the panic
handler of [`app!`](crate::app) traps without formatting it); log what you
need before.

## Memory

The wasm instance has one 64 KiB page of memory and a 4 KiB stack, and can't
grow it. Static data, the stack and the blocks' state share it;
[`alloc`](crate::alloc) hands out the part after the static data and the
stack. A few KiB of state is plenty; large arrays in a block's state, or on
the stack, are not.

Next: [ports and params](crate::guide::ports_and_params).
