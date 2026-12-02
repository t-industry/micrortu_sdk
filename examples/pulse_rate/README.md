# pulse_rate

The rate of pulses counted by the device's counter inputs (`X1.count`): every
window, each rate becomes the pulses counted divided by the window's length,
and the counter is reset for the next window.

It shows:

- **`Shared::cycle_counter`**: the block acts once per window of steps. Read
  it before `bindings()`, which borrows all of `Shared`;
- **`TI15` counters** as `InOut` ports: the block reads the count and resets
  it, writing only the value so that the counter's flags stay;
- **`InOut` to hold an output**: `y` is written once per window; as an `Out`
  port it would arrive zeroed in the other steps;
- a param read in every step (`window`), so an operator can change it while
  the block runs.

```sh
cargo build --release -p pulse_rate
cargo test-host -p pulse_rate
micrortu_tool config --project-file pulse_rate/project.json5 \
    --blob target/wasm32-unknown-unknown/release/pulse_rate.wasm --output pulse_rate.bin.deflate
```

Guide: [state and time](https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/state_and_time/index.html),
[values and quality](https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/values_and_quality/index.html#counters).
