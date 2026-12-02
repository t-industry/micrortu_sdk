# Libraries

Blocks can live in ordinary library crates and be used by several
applications. A library defines blocks as usual and closes with
[`export_blocks!`](crate::export_blocks) instead of [`app!`](crate::app); the
application registers the ones it uses with
[`import_blocks!`](crate::import_blocks):

```rust,ignore
// my_blocks/src/lib.rs
#![cfg_attr(not(test), no_std)]

pub mod pump_exercise;
pub mod run_time_counter;

micrortu_sdk::export_blocks!(pump_exercise, run_time_counter);
```

```rust,ignore
// my_app/src/lib.rs
#![cfg_attr(not(test), no_std)]

// make sure the library is linked: its blocks' functions are exported from it
use my_blocks as _;

micrortu_sdk::import_blocks!(my_blocks::run_time_counter);

micrortu_sdk::app!(blocks = [run_time_counter]);
```

A library is a `lib` crate (no `crate-type = ["cdylib"]`, no `.cargo` wasm
target of its own needed), and has no `app!`: the application provides the
panic handler and the `init` export.

## Only the blocks you use

Whatever a library compiles in lands in the blob, imported or not:
`register_block!` exports the block's functions from the library. Put each
block behind a cargo feature, and enable the ones the application uses:

```toml
# my_blocks/Cargo.toml
[features]
pump_exercise = []
run_time_counter = []
```

```rust,ignore
// my_blocks/src/lib.rs
#[cfg(feature = "pump_exercise")]
pub mod pump_exercise;
#[cfg(feature = "run_time_counter")]
pub mod run_time_counter;

// export_blocks! fails without a block
#[cfg(any(feature = "pump_exercise", feature = "run_time_counter"))]
micrortu_sdk::export_blocks!();
```

```toml
# my_app/Cargo.toml
[dependencies]
my_blocks = { path = "../my_blocks", features = ["run_time_counter"] }
```

Cargo unifies the features of the crates it builds together: in a workspace
with several applications, `cargo build --workspace` compiles the library once
with the blocks of all of them, and every blob carries their code. Build each
application on its own, `cargo build --release -p my_app`.

## Pitfalls

- The blob lacks the library's `factory_*` exports, and `micrortu_tool` says
  the blocks are missing: the library wasn't linked. `use my_blocks as _;`
  makes sure it is.
- Keep application glue out of libraries: `app!`, `#[panic_handler]` and the
  `init` export belong to the application.

The `block_library` example has a library and an application.

Next: [size and limits](crate::guide::size_and_limits).
