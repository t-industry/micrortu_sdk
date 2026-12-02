# Configuration

A block instance can have a **configuration**: numbers fixed in the project
file, which its factory reads once. Use it for what shapes the instance and
never changes while it runs: a mode, a number of stages, a filter length.
Values an operator tunes belong in [params](crate::guide::ports_and_params).

## Declaring it

Derive [`Config`](derive@crate::Config) on a `#[repr(C)]` struct with named
fields of `u8` .. `u64`, `i8` .. `i64`, `f32` or `f64`, laid out without
padding, which also derives zerocopy's traits. Add zerocopy to the crate:

```toml
[dependencies]
zerocopy = { version = "0.8", features = ["derive"] }
```

```rust
use micrortu_sdk::{Config, FactoryInput};
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout};

#[repr(C)]
#[derive(Config, IntoBytes, FromBytes, Immutable, KnownLayout)]
#[block_names(level_alarm)]
#[required = false]
pub struct Conf {
    /// hysteresis band
    pub band: f32,
    /// alarm delay, seconds
    pub delay_s: f32,
}

pub struct LevelAlarm {
    band: f32,
    delay_s: f32,
}

pub fn factory(f: &FactoryInput) -> Option<&'static mut LevelAlarm> {
    let conf = f.config::<Conf>().unwrap_or(Conf { band: 0.5, delay_s: 10.0 });
    Some(micrortu_sdk::alloc(LevelAlarm { band: conf.band, delay_s: conf.delay_s }))
}
# fn main() {
#     let f = FactoryInput::new(100).with_config(&Conf { band: 1.0, delay_s: 2.0 });
#     assert_eq!(factory(&f).unwrap().band, 1.0);
#     assert_eq!(factory(&FactoryInput::new(100)).unwrap().band, 0.5);
# }
```

- `#[block_names(...)]`: the blocks with this configuration.
- `#[required = false]`: instances may leave it out; then
  [`FactoryInput::config`](crate::FactoryInput::config) returns `None`. By
  default it is required, and `micrortu_tool` rejects an instance without it.

## Setting it

```json5
{
    "name": "tank_high",
    "type_id": "level_alarm",
    "is_wasm": true,
    "configuration": { "band": 0.2, "delay_s": 30 },
    "port_binding": { /* ... */ },
}
```

`micrortu_tool` checks the names against the struct, that every field is
given, and that integers are whole and in range. It writes the fields in their
declaration order.

## Testing

[`FactoryInput::with_config`](crate::FactoryInput::with_config) and
[`BlockTest::config`](crate::testing::BlockTest::config) pass a configuration
to a factory in tests.

Next: [logging](crate::guide::logging).
