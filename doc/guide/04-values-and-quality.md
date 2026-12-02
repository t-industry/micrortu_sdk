# Values and quality

Ports and params hold IEC 60870-5 information elements (IEs), the types in
[`ie_base`](crate::ie_base). Name them by their `TIxx` aliases, as `ports!`
and the project file do: `TI13`, not `M_ME_NE_1`.

## The types

| Type | What | Read | Write |
|---|---|---|---|
| `TI1` | single point | `x.value.spi()`, `x.valid()` → `Option<bool>` | `TI1::from(true)`, `TI1::from(None)` |
| `TI3` | double point | `x.value.dpi()` → [`DPI`](crate::ie_base::DPI) | `TI3::from(Some(DPI::On))` |
| `TI11` | measured value, scaled | `x.value: i16`, `x.valid()` | `TI11::from(Some(-5))` |
| `TI13` | measured value, float | `x.value: f32`, `x.valid()` | `TI13::from(21.5)`, `x.into()` |
| `TI15` | counter (integrated total) | `x.value: i32`, `x.seq` | `ports.n.value += 1` |
| `TI45` | single command | `x.value.scs()` | `TI45::from(true)`, `x.value.set_scs(false)` |
| `TI46` | double command | `x.dco.dcs()` → [`DCS`](crate::ie_base::DCS) | `x.dco.set_dcs(DCS::On)` |
| `TI49` | setpoint, scaled | `x.value: i16` | `TI49::from(5.0)` |
| `TI50` | setpoint, float | `x.value: f32` | `TI50::from(5.0)` |
| `TI111` | parameter, scaled | `x.value: i16` | `TI111::new(5, Kpa::THRESHOLD_VALUE)` |
| `TI112` | parameter, float | `x.value: f32` | `TI112::new(5.0, Kpa::THRESHOLD_VALUE)` |
| `TI136`, `TI137` | measured value, `u32` / `i32` | `x.value`, `x.valid()` | `TI136::from(Some(5))` |
| `TI138`, `TI139` | measured value, `u64` / `i64` | `x.value`, `x.valid()` | `TI138::from(Some(5))` |
| `TI200` .. `TI203` | setpoint, `u32` / `i32` / `u64` / `i64` | `x.value` | `TI200 { value: 5, ..Default::default() }` |

Measured values (`TI1` to `TI15`, `TI136` to `TI139`) carry a quality;
commands, setpoints and parameters don't.

`From<f32>` exists for every type with a numeric value: `*ports.y =
x.into()` writes a value with a good quality (and saturates `as` an integer
type would). `From<bool>` exists for `TI1` and `TI45`.

## Packed structs

The IE structs are `#[repr(C, packed)]`, laid out byte for byte as the device
stores them. Reading and writing a field is fine; taking a reference to a
numeric field is not, and the compiler says so:

```rust
# use micrortu_sdk::ie_base::TI13;
let x = TI13::from(1.5);
let v = x.value;                // a copy: fine
assert_eq!({ x.value }, 1.5);   // a block `{ }` copies it too
assert_eq!(x.valid(), Some(1.5));
// assert_eq!(x.value, 1.5);    // error[E0793]: reference to packed field
```

`assert_eq!`, `println!` and method calls taking `&self` on `x.value` borrow
it: copy it first. The quality fields (`qds`, `seq`) are single bytes and can
be borrowed.

## Quality

A measured value's quality descriptor has these flags:

- `IV`, invalid: there is no usable value;
- `NT`, not topical: the value is old, not updated as it should be;
- `SB`, substituted: set by an operator, not measured;
- `BL`, blocked;
- `OV`, overflow: outside the point's range.

Every type with quality has the same helpers:

```rust
use micrortu_sdk::ie_base::{TI1, TI13};

let x = TI13::from(20.0);
assert_eq!(x.valid(), Some(20.0)); // the value unless IV
assert_eq!(x.good(), Some(20.0));  // the value unless any flag

let mut y = TI13::from(None);      // no value: INVALID, IV set
assert_eq!(y, TI13::INVALID);

y = Some(3.0).into();              // a good value
y.get_qds_mut().set_nt(true);      // not topical
assert_eq!(y.valid(), Some(3.0));
assert_eq!(y.good(), None);
assert!(y.get_qds().nt());

let lamp = TI1::from(Some(false)); // off, and valid
assert_eq!(lamp.good(), Some(false));
```

Propagate quality: an output computed from an invalid input is invalid.
`Option` makes that a chain:

```rust
# use micrortu_sdk::ie_base::TI13;
# let (x, k) = (TI13::from(2.0), 3.0);
let y: TI13 = x.valid().map(|x| x * k).into();
# assert_eq!(y.valid(), Some(6.0));
```

The display and the web show an `IV` or `NT` point in the warning colour,
whatever the value. Publish `INVALID` when there is no value, not when a
signal is merely inactive: a fault lamp in manual mode is `TI1::from(false)`,
valid, not invalid.

A failed step marks the block's `Out` and `InOut` points invalid; see
[how blocks run](crate::guide::how_blocks_run#errors).

## Counters

A `TI15` counter carries flags of its own: `CA` (the counter was adjusted,
e.g. preset by an operator), `CY` (carry: it overflowed) and `IV`. A block
that keeps a counter writes only its value, to leave the flags as they are:

```rust
# use micrortu_sdk::ie_base::TI15;
# let mut n = TI15::from(Some(0));
n.value = n.value.saturating_add(1);
```

## Parameters

`TI111` and `TI112` carry a kind of parameter (KPA), set when the value is
created: `TI112::new(value, Kpa::THRESHOLD_VALUE)`. Blocks mostly read them;
`value` is all they need.

Next: [state and time](crate::guide::state_and_time).
