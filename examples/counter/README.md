# counter

The smallest application: one block that adds 1 to a point in every step of
its process, once a second (`control_period_multiplier` 10 of a 100 ms base
period).

It shows:

- the crate: `no_std`, one block, closed by `micrortu_sdk::app!`, with an
  `init` hook that logs once when the application starts;
- a block: its state type, `ports!`, a factory allocating the state with
  `micrortu_sdk::alloc`, `step`, and `register_block!` without an `init`;
- an `InOut` port: the block reads the point, adds 1 and writes it back;
- host tests with `micrortu_sdk::testing::BlockTest`, including two
  instances of the block.

```sh
cargo build --release -p counter
cargo test-host -p counter
micrortu_tool config --project-file counter/project.json5 \
    --blob target/wasm32-unknown-unknown/release/counter.wasm --output counter.bin.deflate
```

Guide: [getting started](https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/getting_started/index.html).
