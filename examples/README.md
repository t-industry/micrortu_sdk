# Examples

Complete MicroRTU applications, each with its project file, a README on what
it shows, and tests. Read them in this order:

| Example | What it shows |
|---|---|
| [counter](counter) | The smallest application: a block, `app!`, an `InOut` port, a test |
| [scale](scale) | Ports and params, multi-bindings, optional bindings, quality, the device's inputs |
| [level_alarm](level_alarm) | A configuration, `control::Hysteresis` and `OnDelay`, alarms with quality |
| [pulse_rate](pulse_rate) | Counters, `cycle_counter`, `InOut` to hold an output |
| [totalizer](totalizer) | Logic apart from the glue, thorough tests, a persistent counter |
| [run_time_counter](run_time_counter) | Persistence and `init`, a self-clearing command, operator writes |
| [pump_exercise](pump_exercise) | A state machine, a countdown that survives reboots, logging on transitions |
| [block_library](block_library) | Blocks in a library, a feature per block, an application importing them |

They build against the SDK in this repository. In your own project, depend on
the published crate instead: `micrortu_sdk = "0.5"`.

```sh
cargo build --release           # all the blobs, in target/wasm32-unknown-unknown/release
cargo test-host                 # all the tests, on the host
cargo build --release -p scale  # one application
micrortu_tool config --project-file scale/project.json5 \
    --blob target/wasm32-unknown-unknown/release/scale.wasm --output scale.bin.deflate
```

The guide: <https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/index.html>.
