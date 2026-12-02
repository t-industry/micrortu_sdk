# Getting started

A MicroRTU application is a project file (`project.json5`) that lists the
device's points, the logic processes and the blocks that run in them. The
firmware has native blocks (`pid`, `poly_xform_13`, `or_1_1`, ...); with this
SDK you add your own, written in Rust and compiled to one wasm blob that
`micrortu_tool` packages with the project file.

## Tools

Rust 1.88 or newer, with the wasm target:

```sh
rustup target add wasm32-unknown-unknown
cargo install cargo-generate   # or use `micrortu_tool new`
```

and `micrortu_tool`, the MicroRTU project tool: it creates projects, checks
them, builds the package for the device and runs the language server your
editor uses for `project.json5`.

## A new project

```sh
micrortu_tool new --kind rust --name my_app --firmware 0.20.1 --target URTU_V_0_2 --dest .
# or
cargo generate --git https://github.com/t-industry/micrortu_sdk template
```

You get:

```text
my_app/
├── .cargo/config.toml   wasm32 target, linker flags, the `test-host` alias
├── Cargo.toml           cdylib, a release profile tuned for size
├── project.json5        the application: points, processes, blocks
└── src/lib.rs           the blocks
```

## The crate

`src/lib.rs` of the final crate: a `no_std` library with the blocks, closed by
[`app!`](crate::app).

```rust
#![cfg_attr(not(test), no_std)]

mod counter {
    use micrortu_sdk::{ports, register_block, FactoryInput, Shared, StepResult};

    /// The state of one instance of the block.
    pub struct Counter;

    ports! {
        #[block_names(counter)]
        pub struct Ports {
            /// counts the steps
            count: TI13 InOut 1 1,
        }
    }

    /// Called once for every instance of the block in the project.
    pub fn factory(_: &FactoryInput) -> Option<&'static mut Counter> {
        Some(micrortu_sdk::alloc(Counter))
    }

    /// Called every period of the block's process.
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

- `no_std` keeps the blob small (the panic machinery of `std` alone would
  take a good part of the package); host unit tests still get `std`.
- A block is a state type, its ports (and params), a factory, an optional
  `init`, a step function and [`register_block!`](crate::register_block).
- [`app!`](crate::app) adds a panic handler that traps, the module's `init`
  export and the blocks' metadata. It must come after all blocks.

## The project file

A wasm block is used like a native one, with `"is_wasm": true` and its
`register_block!` name as `type_id`; its ports are bound to points by name:

```json5
{
    "firmware_version": "0.20.1",
    "target": "URTU_V_0_2",
    "version": [0, 0, 1],
    "base_control_period_milliseconds": 100,
    "address_space": [
        { "name": "count", "ca": [1, 1], "ioa": [0, 0, 1], "ti": 13, "initial_value": 0.0 },
    ],
    "process_list": [
        {
            "name": "p1",
            "control_period_multiplier": 1,
            "block_instances": [
                {
                    "name": "counter1",
                    "type_id": "counter",
                    "is_wasm": true,
                    "port_binding": { "count": [{ "name": "count" }] },
                },
            ],
        },
    ],
}
```

## Build, package, upload

```sh
cargo build --release
micrortu_tool config --project-file project.json5 \
    --blob target/wasm32-unknown-unknown/release/my_app.wasm \
    --output app.bin.deflate
```

`micrortu_tool config` checks the project against the blocks in the blob (the
names, types and sizes of the bindings, the configuration), optimises the
wasm and reports how much of the device's package capacity the application
uses. Upload `app.bin.deflate` to the device; it applies after a reboot.

## Tests

Blocks run in host unit tests, with `std`:

```sh
cargo test-host        # the alias for `cargo test --target x86_64-unknown-linux-gnu`
```

See [testing](crate::guide::testing).

## Editor

`micrortu_tool lsp --project-file project.json5 --blob target/wasm32-unknown-unknown/release/my_app.wasm`
is a language server for the project file: it knows the blob's blocks, so it
completes and checks their bindings. `micrortu_tool schema` prints the JSON
schema of the project file.

rust-analyzer checks the crate for `wasm32-unknown-unknown`, the target in
`.cargo/config.toml`. The test modules are therefore host-only:
`#[cfg(all(test, not(target_arch = "wasm32")))]`.

Next: [how blocks run](crate::guide::how_blocks_run).
