# level_alarm

High and low alarms on a measured value: an alarm once the value stays beyond
a limit for a delay, cleared once it is back inside the limit by a hysteresis
band.

It shows:

- **configuration**: the band and the delay are fixed per instance in the
  project file (`"configuration"`), read in the factory with
  `FactoryInput::config`; the instance may leave it out (`#[required = false]`);
- **params** for what the operator sets: the limits, persistent points;
- **`micrortu_sdk::control`**: `Hysteresis` and `OnDelay` build the alarm;
- **quality**: with no valid value the alarms are invalid, otherwise a valid
  `true` or `false`: an inactive alarm is not an invalid one;
- **logging on change** with `control::Changed`;
- the logic in a module free of the SDK's types, tested on its own, and the
  block tested with `BlockTest`.

```sh
cargo build --release -p level_alarm
cargo test-host -p level_alarm
micrortu_tool config --project-file level_alarm/project.json5 \
    --blob target/wasm32-unknown-unknown/release/level_alarm.wasm --output level_alarm.bin.deflate
```

Guide: [configuration](https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/configuration/index.html),
[state and time](https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/state_and_time/index.html).
