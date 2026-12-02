# totalizer

A running total in whole units from a rate: the volume pumped from a flow,
kept in a persistent counter.

It shows:

- **logic apart from the SDK glue**: `Totalizer` is plain Rust, tested
  thoroughly on its own (a year of flow, saturation, invalid rates); the block
  only turns ports into arguments and back;
- the block tested too, with `BlockTest`;
- **a counter (`TI15`) as `InOut`**: the block adds to the value it reads, so
  an operator's reset or preset is counted on from; it writes only the value,
  keeping the counter's flags;
- **persistence**: the total survives a reboot in a `persist` point, picked
  up like an operator's preset;
- **a multi-binding param**: the factors bound to `k` are multiplied, so a
  unit conversion is a constant point, not another block.

```sh
cargo build --release -p totalizer
cargo test-host -p totalizer
micrortu_tool config --project-file totalizer/project.json5 \
    --blob target/wasm32-unknown-unknown/release/totalizer.wasm --output totalizer.bin.deflate
```

Guide: [testing](https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/testing/index.html),
[state and time](https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/state_and_time/index.html#persistence).
