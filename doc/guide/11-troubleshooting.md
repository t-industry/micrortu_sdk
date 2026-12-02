# Troubleshooting

## Building

| Symptom | Cause | Fix |
|---|---|---|
| `found duplicate lang item panic_impl` | The crate uses `std` and [`app!`](crate::app) adds a panic handler | `#![cfg_attr(not(test), no_std)]` at the top of `lib.rs`, or `app!(panic_handler = false)` |
| `` `#[panic_handler]` function required, but not found `` | A `no_std` crate without [`app!`](crate::app) | Close the final crate with `app!` |
| `app! found no registered blocks` | `app!` comes before the blocks, or they are in a module that isn't compiled | Put `app!` last in `lib.rs` |
| `block ... has no ports!` | `ports!` doesn't name the block in `#[block_names(...)]`, or comes after `app!` | Fix the name; put `app!` last |
| `block ... has no params!, while the params! at ... names ...` | A typo in `#[block_names(...)]` of `params!` | Name the registered block |
| `Block name must be at most 24 characters long` | The device looks blocks up by `factory_<name>` in 32 bytes | A shorter name |
| `no method named round found for f32` | `round` and friends are `std` | See [size and limits](crate::guide::size_and_limits#math-without-std) |
| `error[E0793]: reference to packed field is unaligned` | `assert_eq!(x.value, ..)` or `&x.value` on an IE | Copy it: `{ x.value }`, or `x.valid()`; see [values and quality](crate::guide::values_and_quality#packed-structs) |
| `could not find testing in micrortu_sdk` in the editor | rust-analyzer checks the wasm target, where `testing` doesn't exist | `#[cfg(all(test, not(target_arch = "wasm32")))]` on the test module |

## Packaging (`micrortu_tool config`)

| Symptom | Cause | Fix |
|---|---|---|
| The block type is unknown | The project names a `type_id` the blob doesn't have, or the blob is old | Rebuild; check `"is_wasm": true` and the name |
| A binding's type doesn't match | The point's `ti` isn't the port's type | Bind a point of the port's type, or add `"cast": [point_ti, port_ti]` |
| Too many or too few points | The binding's count is outside the port's `MIN`..`MAX` | Fix the binding or the bounds |
| A library's blocks are missing from the blob | The library isn't linked, or its blocks' features are off | `use my_blocks as _;` in the application; enable the features |
| `Used archive capacity` over 100 % | The package is too big | See [size and limits](crate::guide::size_and_limits) |

## On the device

The device logs why it refused an application or a block failed.

| Log | Cause | Fix |
|---|---|---|
| `Failed to create block ...` | The factory returned `None`, e.g. [`try_alloc`](crate::try_alloc) out of memory | Less state; check the factory |
| `WASM block ... trapped` | The factory trapped, e.g. a second `StaticCell::init`, an `unwrap` | Allocate with [`alloc`](crate::alloc) |
| `Failed to step wasm block ... with code: N` | `step` returned `N` | Your error code |
| `Failed to step wasm block ...: ... unreachable` | `step` trapped: a panic, an index out of bounds, an `unwrap` | Log before the trap; iterate slices instead of indexing |
| `Got N elements, expected at least M`, `Failed to parse bindings` | The latched values don't match the block's `ports!` or `params!` | Rebuild the blob and the package together; report it if it persists |
| `Unexpected export ...` | A `#[no_mangle]` item of your own | Remove it; see [size and limits](crate::guide::size_and_limits#exports) |
| `Type ID is too long` | A block name over 24 characters, built with an old SDK | Rename it |
| `WASM blob does not import its linear memory` | The linker flags of `.cargo/config.toml` are missing | Copy the template's `.cargo/config.toml` |
| `... requires at least N KiB of linear memory` | Too large a stack or static data | Smaller statics; keep `-z stack-size=4096` |

## Values

| Symptom | Cause | Fix |
|---|---|---|
| An output is 0 | `Out` ports arrive zeroed; the block didn't write it in that step | Write every `Out` port in every step |
| An output is invalid | A failed step, or an invalid input propagated | Read the log; check the inputs' quality |
| A display cell shows the warning colour | The point is `IV` or `NT` | Publish valid values for inactive signals; see [values and quality](crate::guide::values_and_quality#quality) |
| A value is lost on reboot | Its point isn't `"persist": true` | Persist the point bound to the `InOut` port, with a `deadband` |
| A value written by an operator is overwritten | The block writes the port from its own state every step | Take over a value other than the one written last; see [state and time](crate::guide::state_and_time#persistence) |
| A block reacts a period late | The process is `latched` | `"execution": "immediate"`; see [how blocks run](crate::guide::how_blocks_run) |
| Something happens every step instead of every n | A step counter that is never incremented | Use [`Shared::cycle_counter`](crate::Shared::cycle_counter) |

Next: [ABI](crate::guide::abi).
