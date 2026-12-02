# Testing

Blocks are tested on the host, with `std`: the device's wasm target can't run
tests. The template's `.cargo/config.toml` has an alias for it:

```toml
[alias]
test-host = "test --target x86_64-unknown-linux-gnu"
```

```sh
cargo test-host
```

(Use your host's target triple on another system: `rustc -vV` prints it.)

Test modules are host-only, so that `cargo check` and rust-analyzer, which
check the wasm target, skip them:

```rust
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    // ...
}
```

## Test the logic

Keep a block's logic in plain Rust, free of the SDK's types, and test it like
any Rust code. A closed loop against a simulated plant tells more than single
steps:

```rust
/// A first-order lag: the plant.
struct Tank {
    level: f32,
}

impl Tank {
    fn step(&mut self, inflow: bool, dt: f32) {
        let flow = if inflow { 1.0 } else { 0.0 };
        self.level += (flow - 0.4) * dt;
    }
}

/// The logic under test: a two-point level controller.
struct Filler {
    filling: bool,
}

impl Filler {
    fn step(&mut self, level: f32, low: f32, high: f32) -> bool {
        if level < low {
            self.filling = true;
        } else if level > high {
            self.filling = false;
        }
        self.filling
    }
}

let (mut tank, mut ctl) = (Tank { level: 0.0 }, Filler { filling: false });
for _ in 0..1000 {
    let inflow = ctl.step(tank.level, 4.0, 6.0);
    tank.step(inflow, 0.1);
    assert!(tank.level < 6.5, "never overflows");
}
assert!(tank.level > 3.5, "kept filled");
```

## Test the block

[`testing::BlockTest`](crate::testing::BlockTest) runs the real block: its
factory, `init` and `step`, with the ports and params latched as the device
does it. Set and read values by port name:

```rust
use micrortu_sdk::ie_base::{Kpa, TI112, TI13};
use micrortu_sdk::testing::BlockTest;
use micrortu_sdk::{params, ports, register_block, FactoryInput, Shared, StepResult};

pub struct Gain;

ports! {
    #[block_names(gain)]
    pub struct Ports {
        x: TI13 In 1 4,
        y: TI13 Out 1 4,
    }
}

params! {
    #[block_names(gain)]
    pub struct Params {
        k: TI112 In 1 1,
    }
}

pub fn factory(_: &FactoryInput) -> Option<&'static mut Gain> {
    Some(micrortu_sdk::alloc(Gain))
}

pub fn step(shared: &mut Shared, _: &mut Gain) -> StepResult {
    let (ports, params) = shared.bindings::<Ports, Params>();
    for (x, y) in ports.x.iter().zip(ports.y.iter_mut()) {
        *y = x.valid().map(|x| x * params.k.value).into();
    }
    0
}

register_block!(Gain, gain, factory, step);

# fn main() {
let mut t = BlockTest::new(factory, step)
    .with_ports::<Ports>()
    .with_params::<Params>()
    .period_ms(100);

t.set_param("k", TI112::new(2.0, Kpa::UNUSED));
t.set_port_slice("x", &[TI13::from(1.0), TI13::INVALID]);
t.bind("y", 2);
assert_eq!(t.step(), 0);

let y = t.port_slice::<TI13>("y");
assert_eq!(y[0].valid(), Some(2.0));
assert_eq!(y[1], TI13::INVALID);
# }
```

What [`BlockTest`](crate::testing::BlockTest) does like the device:

- required bindings are bound to their minimum number of points, of value 0,
  until set; optional ones are unbound. [`bind`](crate::testing::BlockTest::bind)
  and [`unbind`](crate::testing::BlockTest::unbind) change that;
- `Out` bindings arrive zeroed in every step; `InOut` ones carry what the block
  wrote, unless the test set them since;
- `init` runs before the first step; `cycle_counter` is 0 in `init` and the
  first step, then 1, 2, ...;
- a non-zero result drops what the block wrote in that step.

It panics on a port name the block doesn't have, a value of the wrong type, a
write to an `Out` port or a number of points outside the port's bounds.

A block with an `init` gets it with
[`with_init`](crate::testing::BlockTest::with_init), a configuration with
[`config`](crate::testing::BlockTest::config); the block's state is
[`block`](crate::testing::BlockTest::block).

## On a device

`micrortu_tool config` checks the application against the blob, but not what
the blocks do: try the application on a board before it goes to a site, and
watch the log.

Next: [libraries](crate::guide::libraries).
