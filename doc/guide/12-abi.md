# ABI

The binary interface between the device and a wasm blob, for blocks written
without this SDK (or to know what the SDK does). All integers are little
endian; pointers are `i32` offsets into the linear memory.

## Imports

| Import | Type | |
|---|---|---|
| `env.memory` | memory, 1 page of 64 KiB | The linear memory, provided by the device and not growable. Link with `--import-memory`. |
| `env.log_append` | `(len: i64, b1: i64, ..., b15: i64)` | Appends `len` (≤ 120) bytes of a log record, packed little endian into `b1`..`b15`. |
| `env.log_emit` | `(level: i64)` | Logs the record appended so far at `level`: 1 error, 2 warn, 3 info, 4 debug, 5 trace. |

## Exports

| Export | Type | |
|---|---|---|
| `init` | func `() -> ()` | Called once when the application starts, before any factory. |
| `SHARED` | global `i32` | The address of a buffer, aligned to 8 bytes, of at least 1032 bytes: the device writes a `FactoryInput` there before a factory call and a `Shared` before `init_*` and `step_*`. |
| `COLLECTED_STRINGS` | global `i32` | The address of the names of all ports and params, concatenated in UTF-8. |
| `factory_<block>` | func `(i32) -> i32` | Called once per block instance with the address of the `FactoryInput`; returns the address of the instance's state, 0 for failure. |
| `init_<block>` | func `(i32, i32) -> i32` | Called once per instance with the addresses of the `Shared` and of the state; returns 0 for success. |
| `step_<block>` | func `(i32, i32) -> i32` | Called every period of the instance's process, like `init_<block>`. |
| `PORTS_<block>`, `PARAMS_<block>` | global `i32` | The address of a `(ptr: i32, len: i32)` pair: an array of `len` binding definitions. |

Any other export is refused, except names starting with `__`. `<block>` is
the block's `type_id`, 2 to 24 characters.

In Rust, the factory, init and step functions have these signatures:

```rust,ignore
extern "C" fn factory_counter(input: &FactoryInput) -> Option<&'static mut Counter>;
extern "C" fn init_counter(shared: &mut Shared, block: &mut Counter) -> StepResult;
extern "C" fn step_counter(shared: &mut Shared, block: &mut Counter) -> StepResult;
```

## Structures

[`FactoryInput`](crate::FactoryInput), 512 bytes:

| Offset | Field | |
|---|---|---|
| 0 | `control_period_ms: u32` | The period of the instance's process. |
| 4 | `config_len: u32` | The length of the configuration. |
| 8 | `config: [u8; 504]` | The configuration's fields in declaration order. |

[`Shared`](crate::Shared), 1032 bytes:

| Offset | Field | |
|---|---|---|
| 0 | `latched_params: [u8; 512]` | The params' values. |
| 512 | `latched_ports: [u8; 512]` | The ports' values. |
| 1024 | `cycle_counter: u64` | The process's steps before this one. |

[`BindingDefinition`](crate::BindingDefinition), 8 bytes, one per port or
param, in the order the block parses them:

| Offset | Field | |
|---|---|---|
| 0 | `name_offset: u16` | The name's offset in `COLLECTED_STRINGS`. |
| 2 | `flags: u8` | 1: required. |
| 3 | `typ: u8` | The IE type: 1, 3, 11, 13, 15, 45, 46, 49, 50, 111, 112, 136..139, 200..203. |
| 4 | `min_size: u8` | The least number of points, at least 1. |
| 5 | `max_size: u8` | The most, 0 for no limit. |
| 6 | `direction: u8` | 0 in, 1 out, 2 in-out. |
| 7 | `name_len: u8` | The name's length. |

## Latched values

`latched_ports` and `latched_params` hold the bindings in the order of their
definitions: first a 2-byte header per binding, `[pad, len]`, then per binding
`pad` bytes of padding and `len` bytes of values, `len / size` IEs of the
binding's type packed back to back (every IE type has alignment 1, so `pad`
is 0 in practice). An unbound optional binding has `len` 0. An `out` binding
arrives zeroed. After `init_*` or `step_*` returns 0, the device reads back the
values of the `out` and `in-out` bindings.

The IE types are the `#[repr(C, packed)]` structs of
[`ie_base`](crate::ie_base): for example `TI13` is 5 bytes, an `f32` value and
a quality byte.

## Metadata

The custom section `metadata` holds a JSON description of the blocks (their
names, ports, params and configuration fields) for `micrortu_tool`, which
checks the project against it and strips it from the package.
