# Logging

The [`error!`](crate::error), [`warn!`](crate::warn), [`info!`](crate::info),
[`debug!`](crate::debug) and [`trace!`](crate::trace) macros write to the
device log, prefixed `WASM:`. In host tests they print to stderr.

```rust
micrortu_sdk::info!("pump {} started after {} s", 2_u8, 15_u32);
```

## Formatting

The macros format with [`ufmt`](crate::ufmt), a small `core::fmt`: much less
code in the package, but:

- `{}` takes integers, `bool`, `str` and `char`; `{:?}` takes types that
  derive `uDebug`;
- there are no width, precision or other format options;
- **floats are not supported**: log a scaled integer, or use the `ufmt_float`
  crate.

```rust
use micrortu_sdk::ufmt;

#[derive(Clone, Copy, PartialEq, ufmt::derive::uDebug)]
enum Mode {
    Manual,
    Auto,
}

let (mode, t) = (Mode::Auto, 21.37_f32);
micrortu_sdk::info!("mode {:?}, t = {} x0.01", mode, (t * 100.0) as i32);
```

## Log on change

Every block step is a chance to flood the log: a message in `step` runs 10
times a second at a 100 ms period. Log on transitions, with
[`Changed`](crate::control::Changed) or your own state machine:

```rust
use micrortu_sdk::control::Changed;

struct Block {
    fault: Changed<bool>,
}

impl Block {
    fn step(&mut self, fault: bool) {
        if self.fault.step(fault) {
            if fault {
                micrortu_sdk::warn!("fault");
            } else {
                micrortu_sdk::info!("fault cleared");
            }
        }
    }
}
# fn main() { Block { fault: Changed::new() }.step(true); }
```

## Size

Each log call adds code to the package: format strings, argument formatting.
Leave out what you don't need in production with a feature of the SDK, which
compiles the calls above a level to nothing:

```toml
[dependencies]
micrortu_sdk = { version = "0.5", features = ["log_max_level_warn"] }
```

The features are `log_max_level_off`, `_error`, `_warn`, `_info` and
`_debug`; without one, everything up to `trace!` is compiled in.

Next: [testing](crate::guide::testing).
