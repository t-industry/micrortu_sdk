# MicroRTU SDK

[![crates.io](https://img.shields.io/crates/v/micrortu_sdk.svg)](https://crates.io/crates/micrortu_sdk)
[![Documentation](https://docs.rs/micrortu_sdk/badge.svg)](https://docs.rs/micrortu_sdk)

Write your own blocks of control logic for MicroRTU devices, in Rust. The
blocks compile to one wasm blob, which `micrortu_tool` packages with the
project file; the device runs them alongside its native blocks.

## Quick start

```sh
rustup target add wasm32-unknown-unknown
micrortu_tool new --kind rust --name my_app --firmware 0.20.1 --target URTU_V_0_2 --dest .
cd my_app
cargo build --release
cargo test-host
micrortu_tool config --project-file project.json5 \
    --blob target/wasm32-unknown-unknown/release/my_app.wasm --output app.bin.deflate
```

or start from the template with [cargo-generate]:
`cargo generate --git https://github.com/t-industry/micrortu_sdk template`.

## A block

```rust
#![cfg_attr(not(test), no_std)]

mod counter {
    use micrortu_sdk::{ports, register_block, FactoryInput, Shared, StepResult};

    pub struct Counter;

    ports! {
        #[block_names(counter)]
        pub struct Ports {
            /// counts the steps
            count: TI13 InOut 1 1,
        }
    }

    pub fn factory(_: &FactoryInput) -> Option<&'static mut Counter> {
        Some(micrortu_sdk::alloc(Counter))
    }

    pub fn step(shared: &mut Shared, _: &mut Counter) -> StepResult {
        let ports = shared.ports::<Ports>();
        ports.count.value += 1.0;
        0
    }

    register_block!(Counter, counter, factory, step);
}

micrortu_sdk::app!(blocks = [counter]);
# fn main() {}
```

In the project file, the block is used like a native one:

```json5
{ "name": "counter1", "type_id": "counter", "is_wasm": true,
  "port_binding": { "count": [{ "name": "count" }] } }
```

## Learn more

The [guide] walks through everything, in order:

1. [Getting started][guide-getting-started]
2. [How blocks run][guide-how-blocks-run]
3. [Ports and params][guide-ports-and-params]
4. [Values and quality][guide-values-and-quality]
5. [State and time][guide-state-and-time]
6. [Configuration][guide-configuration]
7. [Logging][guide-logging]
8. [Testing][guide-testing]
9. [Libraries][guide-libraries]
10. [Size and limits][guide-size-and-limits]
11. [Troubleshooting][guide-troubleshooting]
12. [ABI][guide-abi], for blocks not written in Rust

The [examples] are complete applications, each with its project file and
tests, from a minimal counter to a state machine and a block library. The
[template] is what `micrortu_tool new` starts from.

## Compatibility

SDK 0.5.32 needs Rust 1.88 or newer, and is tested with firmware 0.20.1 and
`micrortu_tool` 0.5.1. Applications may use any Rust edition.
[`Shared::cycle_counter`][cycle-counter]
needs firmware 0.19.0 or newer.

## Features

- `log_max_level_off`, `log_max_level_error`, `log_max_level_warn`,
  `log_max_level_info`, `log_max_level_debug`: compile out the log calls above
  a level, to save package size.
- `std`, `micrortu_sdk_internal`: for the firmware and `micrortu_tool`.

## License

MIT or Apache-2.0, at your option.

[cargo-generate]: https://github.com/cargo-generate/cargo-generate
[guide]: https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/index.html
[guide-getting-started]: https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/getting_started/index.html
[guide-how-blocks-run]: https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/how_blocks_run/index.html
[guide-ports-and-params]: https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/ports_and_params/index.html
[guide-values-and-quality]: https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/values_and_quality/index.html
[guide-state-and-time]: https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/state_and_time/index.html
[guide-configuration]: https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/configuration/index.html
[guide-logging]: https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/logging/index.html
[guide-testing]: https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/testing/index.html
[guide-libraries]: https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/libraries/index.html
[guide-size-and-limits]: https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/size_and_limits/index.html
[guide-troubleshooting]: https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/troubleshooting/index.html
[guide-abi]: https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/abi/index.html
[cycle-counter]: https://docs.rs/micrortu_sdk/latest/micrortu_sdk/struct.Shared.html#structfield.cycle_counter
[examples]: https://github.com/t-industry/micrortu_sdk/tree/main/examples
[template]: https://github.com/t-industry/micrortu_sdk/tree/main/template
