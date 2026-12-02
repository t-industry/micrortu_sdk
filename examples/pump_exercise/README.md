# pump_exercise

Runs a pump that has stood idle for a while, so that it doesn't seize: after
`idle_h` hours without running, for `run_s` seconds. Running for the process
restarts the idle time.

It shows:

- **a state machine** as a Rust `enum` with the countdown in its variants,
  in a module free of the SDK's types and tested on its own;
- **a countdown that survives a reboot**: the time to the next exercise is an
  `InOut` port bound to a `persist` point, picked up in `init`;
- **a readback** for the display (`exercising`) next to the command (`pump`);
- **an optional input** (`running`);
- **logging on transitions** with `control::Changed`;
- params an operator can change while the block runs: a shorter idle time
  shortens the running countdown.

```sh
cargo build --release -p pump_exercise
cargo test-host -p pump_exercise
micrortu_tool config --project-file pump_exercise/project.json5 \
    --blob target/wasm32-unknown-unknown/release/pump_exercise.wasm --output pump_exercise.bin.deflate
```

Guide: [state and time](https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/state_and_time/index.html).
