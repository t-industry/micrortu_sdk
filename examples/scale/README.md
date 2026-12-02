# scale

`y = k·x + q` on up to four signals: here, a correction of two temperature
inputs of the device, `A5` and `A6`.

It shows:

- **ports and params**: the signals are ports, the gain and offset params;
- **multi-bindings**: `x: TI13 In 1 4` takes one to four points; the block
  iterates `x` and `y` together and never indexes them;
- **optional bindings**: `enable` and `q` may be left unbound (`?`), and are
  then `None`;
- **quality**: an invalid input gives an invalid output, through
  `valid()` and `From<Option<f32>>`;
- **`Out` ports**: `y` arrives zeroed in every step, so the block writes all of
  it every time;
- binding the device's own points (`A5`, `A6`) and configuring them in
  `local_io`.

```sh
cargo build --release -p scale
cargo test-host -p scale
micrortu_tool config --project-file scale/project.json5 \
    --blob target/wasm32-unknown-unknown/release/scale.wasm --output scale.bin.deflate
```

Guide: [ports and params](https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/ports_and_params/index.html),
[values and quality](https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/values_and_quality/index.html).
