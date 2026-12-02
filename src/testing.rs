//! Running blocks in host unit tests.
//!
//! Only in host builds: test modules that use it are
//! `#[cfg(all(test, not(target_arch = "wasm32")))]`.
//!
//! [`BlockTest`] drives a block the way the device does: it calls the
//! factory with a [`FactoryInput`], latches the values of the ports and
//! params into [`Shared`] before `init` and every `step`, and reads back what
//! the block wrote. Values are set and read by port name, type-checked
//! against the `ports!` / `params!` definitions.
//!
//! ```
//! use micrortu_sdk::{ports, register_block, FactoryInput, Shared, StepResult};
//! use micrortu_sdk::ie_base::TI13;
//! use micrortu_sdk::testing::BlockTest;
//!
//! pub struct Double;
//!
//! ports! {
//!     #[block_names(double)]
//!     pub struct Ports {
//!         x: TI13 In 1 1,
//!         y: TI13 Out 1 1,
//!     }
//! }
//!
//! pub fn factory(_: &FactoryInput) -> Option<&'static mut Double> {
//!     Some(micrortu_sdk::alloc(Double))
//! }
//!
//! pub fn step(shared: &mut Shared, _: &mut Double) -> StepResult {
//!     let ports = shared.ports::<Ports>();
//!     *ports.y = ports.x.valid().map(|x| 2.0 * x).into();
//!     0
//! }
//!
//! register_block!(Double, double, factory, step);
//!
//! let mut t = BlockTest::new(factory, step).with_ports::<Ports>();
//! t.set_port("x", TI13::from(1.5));
//! assert_eq!(t.step(), 0);
//! assert_eq!(t.port::<TI13>("y").valid(), Some(3.0));
//!
//! t.set_port("x", TI13::INVALID);
//! t.step();
//! assert_eq!(t.port::<TI13>("y"), TI13::INVALID);
//! ```
//!
//! What the test does like the device:
//!
//! - every port and param is bound: required ones to `min` points of
//!   value 0 until set, optional ones not at all (the block sees `None`);
//!   [`BlockTest::bind`] and [`BlockTest::unbind`] change that;
//! - `Out` bindings arrive zeroed in every step; `InOut` ones carry what the
//!   block wrote last, unless the test set them since;
//! - `cycle_counter` is 0 in `init` and the first step, then 1, 2, ...;
//! - `init` runs before the first `step`, if the test didn't run it;
//! - a non-zero result drops what the block wrote in that call.
//!
//! The test panics on a name the definitions don't have, a value of the wrong
//! IE type, a write to an `Out` binding or a count outside its `min..=max`.

use std::{boxed::Box, format, string::String, vec, vec::Vec};

use crate::{
    BINDINGS_BYTES_CAP, BlockPorts, Direction, FactoryInput, NativeBindingDefinition, Shared,
    StepResult,
    ie_base::{IeType, SmallIE, generic_ie::IEMeta},
};

type Factory<T> = fn(&FactoryInput) -> Option<&'static mut T>;
type Call<T> = fn(&mut Shared, &mut T) -> StepResult;

/// A port or param and the value of the points bound to it.
#[derive(Debug, Clone)]
struct Binding {
    def: NativeBindingDefinition<'static>,
    /// Size of one element.
    size: usize,
    /// The bound points' values, `count * size` bytes; zero for `Out`
    /// bindings when latched.
    bytes: Vec<u8>,
}

impl Binding {
    fn new(def: NativeBindingDefinition<'static>) -> Self {
        let Ok(typ) = IeType::new(def.typ) else {
            panic!("binding `{}` has an unknown IE type {}", def.name, def.typ)
        };
        let size = SmallIE::size_for_type(typ);
        let count = if def.flags & crate::REQUIRED == 0 {
            0
        } else {
            usize::from(def.min_size)
        };
        Self {
            def,
            size,
            bytes: vec![0; count * size],
        }
    }

    #[cfg(test)]
    fn count(&self) -> usize {
        self.bytes.len() / self.size
    }

    #[track_caller]
    fn check_count(&self, count: usize) {
        let def = &self.def;
        let optional = def.flags & crate::REQUIRED == 0;
        if count == 0 && optional {
            return;
        }
        assert!(
            count >= usize::from(def.min_size),
            "`{}` takes at least {} points, got {count}",
            def.name,
            def.min_size
        );
        if let Some(max) = def.max_size {
            assert!(
                count <= usize::from(max.get()),
                "`{}` takes at most {max} points, got {count}",
                def.name
            );
        }
    }

    #[track_caller]
    fn check_type<V: IEMeta>(&self) {
        assert!(
            V::TYPECODE == self.def.typ,
            "`{}` is TI{}, not TI{}",
            self.def.name,
            self.def.typ,
            V::TYPECODE
        );
    }
}

/// A block under test: see the [module](self) documentation.
pub struct BlockTest<T: 'static> {
    factory: Factory<T>,
    init: Option<Call<T>>,
    step: Call<T>,
    input: FactoryInput,
    block: Option<&'static mut T>,
    shared: Box<Shared>,
    ports: Vec<Binding>,
    params: Vec<Binding>,
    initialized: bool,
    steps: u64,
}

impl<T: 'static> BlockTest<T> {
    /// A test of the block made by `factory` and stepped by `step`, the
    /// functions given to `register_block!`, in a process with a 100 ms
    /// period. Declare its bindings with [`Self::with_ports`] and
    /// [`Self::with_params`].
    #[must_use]
    pub fn new(factory: Factory<T>, step: Call<T>) -> Self {
        Self {
            factory,
            init: None,
            step,
            input: FactoryInput::new(100),
            block: None,
            shared: Box::new(Shared::new()),
            ports: Vec::new(),
            params: Vec::new(),
            initialized: false,
            steps: 0,
        }
    }

    /// The block's `init` function, if it has one.
    #[must_use]
    pub fn with_init(mut self, init: Call<T>) -> Self {
        self.init = Some(init);
        self
    }

    /// The block's ports, the struct its `ports!` defines.
    #[must_use]
    pub fn with_ports<P: BlockPorts<'static>>(mut self) -> Self {
        self.ports = P::report().iter().copied().map(Binding::new).collect();
        self
    }

    /// The block's params, the struct its `params!` defines.
    #[must_use]
    pub fn with_params<Q: BlockPorts<'static>>(mut self) -> Self {
        self.params = Q::report().iter().copied().map(Binding::new).collect();
        self
    }

    /// The period of the block's process, 100 ms by default.
    #[must_use]
    pub fn period_ms(mut self, period_ms: u32) -> Self {
        self.input.control_period_ms = period_ms;
        self
    }

    /// The block instance's configuration, a `Config` struct.
    #[must_use]
    pub fn config<C: zerocopy::IntoBytes + zerocopy::Immutable>(mut self, config: &C) -> Self {
        self.input = self.input.with_config(config);
        self
    }

    /// Sets a port bound to one point to `value`.
    #[track_caller]
    pub fn set_port<V: IEMeta>(&mut self, name: &str, value: V) {
        self.set_port_slice(name, &[value]);
    }

    /// Sets a port to the values of the points bound to it.
    #[track_caller]
    pub fn set_port_slice<V: IEMeta>(&mut self, name: &str, values: &[V]) {
        set(find(&mut self.ports, "port", name), values);
    }

    /// Sets a param bound to one point to `value`.
    #[track_caller]
    pub fn set_param<V: IEMeta>(&mut self, name: &str, value: V) {
        self.set_param_slice(name, &[value]);
    }

    /// Sets a param to the values of the points bound to it.
    #[track_caller]
    pub fn set_param_slice<V: IEMeta>(&mut self, name: &str, values: &[V]) {
        set(find(&mut self.params, "param", name), values);
    }

    /// Binds `count` points to a port or param, of value 0: the number of
    /// elements an `Out` binding gets, for example.
    #[track_caller]
    pub fn bind(&mut self, name: &str, count: usize) {
        let binding = find_any(&mut self.ports, &mut self.params, name);
        binding.check_count(count);
        binding.bytes = vec![0; count * binding.size];
    }

    /// Leaves an optional port or param unbound: the block sees `None`.
    #[track_caller]
    pub fn unbind(&mut self, name: &str) {
        let binding = find_any(&mut self.ports, &mut self.params, name);
        assert!(
            binding.def.flags & crate::REQUIRED == 0,
            "`{name}` is required, it can't be unbound"
        );
        binding.bytes.clear();
    }

    /// The value of the first point bound to a port: what the block wrote
    /// last, for `Out` and `InOut` ports.
    #[track_caller]
    #[must_use]
    pub fn port<V: IEMeta>(&self, name: &str) -> V {
        first(self.port_slice(name), name)
    }

    /// The values of the points bound to a port.
    #[track_caller]
    #[must_use]
    pub fn port_slice<V: IEMeta>(&self, name: &str) -> Vec<V> {
        get(find_ref(&self.ports, "port", name))
    }

    /// The value of the first point bound to a param.
    #[track_caller]
    #[must_use]
    pub fn param<V: IEMeta>(&self, name: &str) -> V {
        first(self.param_slice(name), name)
    }

    /// The values of the points bound to a param.
    #[track_caller]
    #[must_use]
    pub fn param_slice<V: IEMeta>(&self, name: &str) -> Vec<V> {
        get(find_ref(&self.params, "param", name))
    }

    /// The block's state, created by the factory on first use.
    #[track_caller]
    pub fn block(&mut self) -> &mut T {
        self.block
            .get_or_insert_with(|| (self.factory)(&self.input).expect("the factory returned None"))
    }

    /// The number of steps run so far.
    #[must_use]
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// Runs the block's `init` (0 if it has none), creating the block first.
    /// [`Self::step`] runs it if the test doesn't.
    #[track_caller]
    pub fn init(&mut self) -> StepResult {
        self.initialized = true;
        match self.init {
            Some(init) => self.call(init, 0),
            None => {
                self.block();
                0
            }
        }
    }

    /// Runs one step of the block, after its `init` if that hasn't run.
    #[track_caller]
    pub fn step(&mut self) -> StepResult {
        if !self.initialized {
            let result = self.init();
            assert!(result == 0, "init returned {result}");
        }
        let result = self.call(self.step, self.steps);
        self.steps += 1;
        result
    }

    #[track_caller]
    fn call(&mut self, f: Call<T>, cycle_counter: u64) -> StepResult {
        self.block();
        latch(&self.ports, &mut self.shared.latched_ports, "ports");
        latch(&self.params, &mut self.shared.latched_params, "params");
        self.shared.cycle_counter = cycle_counter;
        let block = self.block.as_deref_mut().expect("created above");
        let result = f(&mut self.shared, block);
        if result == 0 {
            unlatch(&mut self.ports, &self.shared.latched_ports);
            unlatch(&mut self.params, &self.shared.latched_params);
        }
        result
    }
}

#[track_caller]
fn find<'a>(bindings: &'a mut [Binding], kind: &str, name: &str) -> &'a mut Binding {
    match bindings.iter().position(|b| b.def.name == name) {
        Some(i) => &mut bindings[i],
        None => panic!("{}", unknown(bindings, kind, name)),
    }
}

#[track_caller]
fn find_ref<'a>(bindings: &'a [Binding], kind: &str, name: &str) -> &'a Binding {
    match bindings.iter().find(|b| b.def.name == name) {
        Some(binding) => binding,
        None => panic!("{}", unknown(bindings, kind, name)),
    }
}

#[track_caller]
fn find_any<'a>(
    ports: &'a mut [Binding],
    params: &'a mut [Binding],
    name: &str,
) -> &'a mut Binding {
    if ports.iter().any(|b| b.def.name == name) {
        find(ports, "port", name)
    } else {
        find(params, "param", name)
    }
}

fn unknown(bindings: &[Binding], kind: &str, name: &str) -> String {
    let names: Vec<&str> = bindings.iter().map(|b| b.def.name).collect();
    if names.is_empty() {
        format!("no {kind} `{name}`: the test has no {kind}s, call with_{kind}s::<..>()")
    } else {
        format!("no {kind} `{name}`; the {kind}s are {names:?}")
    }
}

#[track_caller]
fn set<V: IEMeta>(binding: &mut Binding, values: &[V]) {
    binding.check_type::<V>();
    assert!(
        binding.def.direction != Direction::OUT,
        "`{}` is an Out binding: the block writes it",
        binding.def.name
    );
    binding.check_count(values.len());
    binding.bytes = values.iter().flat_map(|v| v.as_bytes().to_vec()).collect();
}

#[track_caller]
fn get<V: IEMeta>(binding: &Binding) -> Vec<V> {
    binding.check_type::<V>();
    binding
        .bytes
        .chunks_exact(binding.size)
        .map(|bytes| V::read_from_bytes(bytes).expect("sized by the type"))
        .collect()
}

#[track_caller]
fn first<V>(values: Vec<V>, name: &str) -> V {
    match values.into_iter().next() {
        Some(value) => value,
        None => panic!("`{name}` is not bound"),
    }
}

/// Writes the bindings as the device latches them: a `[pad, len]` header per
/// binding, then each binding's elements, zeroed for `Out`.
#[track_caller]
fn latch(bindings: &[Binding], dst: &mut [u8; BINDINGS_BYTES_CAP], kind: &str) {
    dst.fill(0);
    let (header, data) = dst.split_at_mut(bindings.len() * 2);
    let mut offset = 0;
    for (i, binding) in bindings.iter().enumerate() {
        let len = binding.bytes.len();
        let Ok(len_u8) = u8::try_from(len) else {
            panic!("`{}` is over 255 bytes", binding.def.name)
        };
        header[i * 2] = 0; // every IE type has alignment 1
        header[i * 2 + 1] = len_u8;
        let Some(dst) = data.get_mut(offset..offset + len) else {
            panic!("the {kind} are over {BINDINGS_BYTES_CAP} bytes")
        };
        if binding.def.direction != Direction::OUT {
            dst.copy_from_slice(&binding.bytes);
        }
        offset += len;
    }
}

/// Reads back what the block wrote to its `Out` and `InOut` bindings.
fn unlatch(bindings: &mut [Binding], src: &[u8; BINDINGS_BYTES_CAP]) {
    let mut offset = bindings.len() * 2;
    for binding in bindings {
        let len = binding.bytes.len();
        if binding.def.direction != Direction::IN {
            binding.bytes.copy_from_slice(&src[offset..offset + len]);
        }
        offset += len;
    }
}

#[cfg(test)]
mod tests {
    use super::Binding;
    use crate::{Direction, NativeBindingDefinition, REQUIRED};
    use core::num::NonZeroU8;

    fn def(flags: u8, min: u8, max: u8) -> NativeBindingDefinition<'static> {
        NativeBindingDefinition {
            name: "x",
            flags,
            typ: 13,
            min_size: min,
            max_size: NonZeroU8::new(max),
            direction: Direction::IN,
        }
    }

    #[test]
    fn defaults() {
        assert_eq!(
            Binding::new(def(REQUIRED, 2, 4)).count(),
            2,
            "required: min points"
        );
        assert_eq!(Binding::new(def(0, 1, 1)).count(), 0, "optional: unbound");
        assert_eq!(Binding::new(def(REQUIRED, 1, 1)).size, 5, "TI13 is 5 bytes");
    }

    #[test]
    #[should_panic(expected = "takes at most 4 points")]
    fn too_many() {
        Binding::new(def(REQUIRED, 1, 4)).check_count(5);
    }
}
