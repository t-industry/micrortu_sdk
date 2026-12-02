# run_time_counter

The operating hours of a piece of equipment: counted while its run signal is
on and good, kept across reboots, reset by a command.

It shows:

- **persistence**: `hours` is an `InOut` port bound to a `persist` point with
  a `deadband`; the device restores it at boot, the block picks it up in
  `init`;
- **`init`**: the 5-argument `register_block!`;
- **a self-clearing command**: `clear` is a `TI45` `InOut` port the block
  writes back as off once it has acted on it;
- **an operator's write**: a value other than the one the block wrote last is
  taken over;
- **quality of an input**: only a good run signal counts;
- logging on events (start, clear), not every step.

```sh
cargo build --release -p run_time_counter
cargo test-host -p run_time_counter
micrortu_tool config --project-file run_time_counter/project.json5 \
    --blob target/wasm32-unknown-unknown/release/run_time_counter.wasm --output run_time_counter.bin.deflate
```

Guide: [state and time](https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/state_and_time/index.html#persistence).
