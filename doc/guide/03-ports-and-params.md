# Ports and params

A block's inputs and outputs are its **ports** and **params**, declared with
[`ports!`](crate::ports) and [`params!`](crate::params) and bound to the
device's points in the project file. Ports carry the signals a block works on;
params are its settings: setpoints, gains, times. Both work the same way; a
block without params needs no `params!`.

```rust
use micrortu_sdk::{params, ports, register_block, FactoryInput, Shared, StepResult};

pub struct Scale;

ports! {
    #[block_names(scale)]
    pub struct Ports {
        /// the inputs: 1 to 4 points
        x: TI13 In 1 4,
        /// the outputs, one per input
        y: TI13 Out 1 4,
        /// when bound and off, the outputs are invalid
        enable: TI1 In 1 1 ?,
    }
}

params! {
    #[block_names(scale)]
    pub struct Params {
        /// gain
        k: TI112 In 1 1,
        /// offset
        q: TI112 In 1 1 ?,
    }
}

pub fn factory(_: &FactoryInput) -> Option<&'static mut Scale> {
    Some(micrortu_sdk::alloc(Scale))
}

pub fn step(shared: &mut Shared, _: &mut Scale) -> StepResult {
    let (ports, params) = shared.bindings::<Ports, Params>();
    let enabled = ports.enable.map_or(true, |en| en.good() == Some(true));
    let (k, q) = (params.k.value, params.q.map_or(0.0, |q| q.value));
    for (x, y) in ports.x.iter().zip(ports.y.iter_mut()) {
        *y = x.valid().filter(|_| enabled).map(|x| k * x + q).into();
    }
    0
}

register_block!(Scale, scale, factory, step);
# fn main() {}
```

## Declaring a port

Each line is `name: TYPE DIRECTION MIN [MAX] [?]`:

- **`TYPE`**: the IE type of the port's values, `TI1` ... `TI203`; see
  [values and quality](crate::guide::values_and_quality).
- **`DIRECTION`**:
  - `In`: the block reads it.
  - `Out`: the block writes it. It arrives **zeroed in every step**: write it
    in every step, or the point gets the zero.
  - `InOut`: the block reads and writes it. It arrives with the point's value,
    which is what the block wrote last unless someone else wrote the point
    since: a counter the block keeps, a command it clears after acting on it,
    a value that survives a reboot.
- **`MIN`, `MAX`**: how many points the port is bound to. `1 1` is one point;
  `1 4` one to four; `2` alone two or more.
- **`?`**: optional; the project may leave it unbound.

The `///` comment of a port is its description: the tools show it.

## What the block gets

| Port | `In` | `Out`, `InOut` |
|---|---|---|
| `1 1` | `&T` | `&mut T` |
| other bounds | `&[T]` | `&mut [T]` |
| `1 1 ?` | `Option<&T>` | `Option<&mut T>` |
| other bounds, `?` | `Option<&[T]>` | `Option<&mut [T]>` |

Parse the latched values in `init` or `step` with
[`Shared::bindings`](crate::Shared::bindings) (ports and params),
[`Shared::ports`](crate::Shared::ports) or
[`Shared::params`](crate::Shared::params). They borrow the whole
[`Shared`](crate::Shared): read `shared.cycle_counter` before.

A slice has as many elements as the project binds points: **iterate it, don't
index it**. `ports.x[1]` traps when only one point is bound.

Values are written whole (`*ports.y = value.into()`) or field by field
(`ports.n.value += 1`); see [values and quality](crate::guide::values_and_quality).

## Binding in the project file

A block instance binds each port in `port_binding` and each param in
`param_binding`, to a list of points:

```json5
{
    "name": "scale1",
    "type_id": "scale",
    "is_wasm": true,
    "port_binding": {
        "x": [{ "name": "t_supply" }, { "name": "t_return" }],
        "y": [{ "name": "t_supply_f" }, { "name": "t_return_f" }],
        "enable": [{ "name": "A5" }],
    },
    "param_binding": {
        "k": [{ "name": "k_scale" }],
    },
}
```

- A point is named by its `name` in `address_space`, or by `"ca"` and `"ioa"`.
- The device's own points have fixed names: inputs `A1`, `U1`, `X1`,
  derived values like `A1.avg` or `X1.count`, outputs `Y1`, `Y5.pwm.duty`.
  `micrortu_tool resources --points --target <board>` lists them.
- The point's type must be the port's. Otherwise convert it with `"cast":
  [point_type, port_type]`, e.g. `{ "name": "k_live", "cast": [13, 112] }`
  binds a TI13 measured value to a TI112 param.
- Unbound optional ports are left out; `micrortu_tool config` reports
  missing and extra bindings, wrong types and counts.

## Ports or params?

The device treats them alike; the split is for the reader of the project.
Params are the values an operator sets and the block only reads: limits,
times, gains, modes. Ports are the signals: measurements in, commands out,
values the block keeps. A setting the device should check when it is written
(a range, a kind of parameter) is a TI112/TI111 point; one fixed when the
application is built can be [configuration](crate::guide::configuration).

## Readbacks

An operator setpoint is often a command point (TI50, TI45) the block reads,
while the display shows a measured point (TI13, TI1) the block writes back:

```rust
# use micrortu_sdk::{ports, Shared};
ports! {
    #[block_names(heater)]
    pub struct Ports {
        /// setpoint, written by the operator
        t_set: TI50 In 1 1,
        /// the setpoint the block uses, for the display
        t_set_rb: TI13 Out 1 1,
    }
}
# fn step(shared: &mut Shared) {
let ports = shared.ports::<Ports>();
*ports.t_set_rb = ports.t_set.value.into();
# }
# fn main() {}
```

Next: [values and quality](crate::guide::values_and_quality).
