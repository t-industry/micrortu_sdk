# Size and limits

## The package

The device stores the application as one package: the wasm blob, the address
space, the point names and the display's views, 48 KB (49,152 bytes) before
compression from firmware 0.20.0, 32 KB before. `micrortu_tool config` prints
how much of it the application uses, and the wasm's share:

```text
Used archive capacity: 23%
  of which wasm: 4%
  of which point names: 5%
```

`micrortu_tool` strips the blob's custom sections and runs `wasm-opt` on it;
what remains is your code. To keep it small:

- the release profile of the template: `opt-level = "z"`, `lto = true`,
  `codegen-units = 1`, `panic = "abort"`, `strip = true`;
- `#![no_std]` and the panic handler of [`app!`](crate::app), which never
  formats a panic message: the formatting machinery of `std` and `core::fmt`
  is the largest thing you can pull in by accident. `format!`, `{:?}` of
  `core::fmt` and `.unwrap()` on a `Result` with a `Debug` error bring it back;
- few log calls, and the `log_max_level_*` features (see
  [logging](crate::guide::logging));
- no large tables in static data.

## Math without `std`

`f32::round`, `floor`, `ceil`, `sqrt`, `powf`, `exp`, `sin` ... are `std`
functions. In a `no_std` block use the `libm` crate, or `num-traits` with its
`libm` feature, which provides them as methods:

```toml
[dependencies]
num-traits = { version = "0.2", default-features = false, features = ["libm"] }
```

```rust,ignore
#[allow(unused_imports)] // in host tests, std has these methods already
use num_traits::Float;

let rounded = 2.6_f32.round();
```

Simple cases need nothing: `abs`, `min`, `max`, `clamp`, `signum` and
`copysign` are in `core` (Rust 1.85 or newer); `x as i32` truncates toward
zero and saturates (NaN gives 0); `(x + 0.5) as u32` rounds a positive `x`.

## The device's limits

| | URTU_V_0_1, URTU_V_0_2, URTU_V_0_3 |
|---|---|
| Package, before compression | 48 KB from firmware 0.20.0, 32 KB before |
| Points (IOBs), the device's and the project's | 4096 |
| Blocks, of all processes | 500 |
| Wasm block types the blocks use | 100 |
| Base control period | 10 ms to 100 s |
| Wasm memory | one 64 KiB page, not growable |
| Wasm stack | 4 KiB (`-z stack-size=4096`) |
| Ports and params of a block | 512 bytes each, a 2-byte header per binding included |
| Points bound to one port | as many as fit in 255 bytes |
| Block name | 2 to 24 characters, lowercase |

`micrortu_tool resources --target URTU_V_0_2` prints the limits of a board and
firmware.

## Exports

The device accepts a blob whose exports are only `init`, `SHARED`,
`COLLECTED_STRINGS`, the blocks' `factory_*`, `init_*`, `step_*`, `PORTS_*`
and `PARAMS_*`, and names starting with `__`. Don't add `#[no_mangle]`
functions or statics of your own.

Next: [troubleshooting](crate::guide::troubleshooting).
