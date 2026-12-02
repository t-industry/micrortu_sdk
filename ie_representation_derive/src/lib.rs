#![allow(clippy::redundant_closure_for_method_calls)]

use proc_macro::TokenStream;

mod app;
mod bindings;
mod config;
mod finalize;
mod import;
mod register_block;
mod state;

/// Closes the final crate of a wasm application: put it last in `lib.rs`.
///
/// It emits what every application needs:
///
/// - a `#[panic_handler]` that traps (wasm32, not in tests), so no panic
///   message formatting ends up in the package; the crate must be
///   `#![cfg_attr(not(test), no_std)]`;
/// - the module's exported `init` function, which the device calls once
///   before the blocks' factories;
/// - [`finalize!`], which embeds the blocks' metadata.
///
/// Options, all optional, comma-separated:
///
/// - `init = path`: a `fn()` the exported `init` calls;
/// - `blocks = [a, b]`: the complete list of blocks, checked like
///   `finalize!(a, b)`;
/// - `panic_handler = false`: leave out the panic handler, to define your own.
///
/// ```ignore
/// #![cfg_attr(not(test), no_std)]
///
/// mod counter;
///
/// micrortu_sdk::app!(blocks = [counter]);
/// ```
///
/// See the [getting started](../micrortu_sdk/guide/getting_started/index.html) chapter of the guide.
#[proc_macro]
pub fn app(input: TokenStream) -> TokenStream {
    app::app(input)
}

/// Embeds the metadata of the registered blocks: the closing macro of a
/// final crate. Prefer [`app!`], which calls it and adds the rest of the
/// application glue.
///
/// Put it last, after all block macros (`register_block!`, `ports!`,
/// `params!`, `import_blocks!`) of the crate. It emits:
///
/// - the custom section `metadata` with the blocks' definitions, which
///   `micrortu_tool` reads;
/// - the exported `COLLECTED_STRINGS`, `PORTS_<block>` and `PARAMS_<block>`
///   statics the device reads;
/// - the hidden macros that let other crates [`import_blocks!`] these blocks.
///
/// It optionally takes the complete list of blocks and fails the build unless
/// the registered blocks match it, which catches a block registered after it
/// or left out by a cargo feature.
///
/// ```ignore
/// micrortu_sdk::finalize!();
/// // or, checking the block list:
/// micrortu_sdk::finalize!(counter, gauge);
/// ```
#[proc_macro]
pub fn finalize(input: TokenStream) -> TokenStream {
    finalize::finalize(input)
}

/// Registers a block: its state type, its name and its functions.
///
/// ```ignore
/// register_block!(Counter, counter, factory, step);
/// register_block!(Counter, counter, factory, init, step);
/// ```
///
/// - `Counter`: the type of the block's state.
/// - `counter`: the block's name, its `type_id` in the project file:
///   lowercase, 2 to 24 characters, not starting with `_`. Its `ports!`,
///   `params!` and `Config` name it in `#[block_names(...)]`.
/// - `factory`: `fn(&FactoryInput) -> Option<&'static mut Counter>`, called
///   once for every instance of the block when the application starts. Give
///   each instance its own state with `micrortu_sdk::alloc`.
/// - `init` (optional): `fn(&mut Shared, &mut Counter) -> StepResult`, called
///   once per instance after its factory, with the ports and params latched:
///   restore state from `InOut` ports here. Without it, `init` returns 0.
/// - `step`: `fn(&mut Shared, &mut Counter) -> StepResult`, called every
///   period of the block's process.
///
/// A non-zero result or a trap is logged, and the device drops what the
/// block wrote in that call and marks its `Out` and `InOut` points invalid.
///
/// On wasm32 it exports `factory_<name>`, `init_<name>` and `step_<name>`;
/// elsewhere it only records the block.
///
/// See the [ports and params](../micrortu_sdk/guide/ports_and_params/index.html) chapter of the guide.
#[proc_macro]
pub fn register_block(input: TokenStream) -> TokenStream {
    register_block::register_block(input)
}

/// Exports the blocks of a library crate, so final crates can use them with
/// [`import_blocks!`]. The closing macro of a library crate, instead of
/// [`finalize!`] or [`app!`]: it checks the blocks the same way, and emits no
/// symbols. It optionally takes the complete block list, like `finalize!`.
///
/// ```ignore
/// micrortu_sdk::export_blocks!(pid, twv_ctrl);
/// ```
///
/// It fails on a crate with no blocks: put it behind the same cargo features
/// as the blocks.
#[proc_macro]
pub fn export_blocks(input: TokenStream) -> TokenStream {
    finalize::export_blocks(input)
}

/// Registers blocks exported by other crates with [`export_blocks!`], so this
/// crate's [`finalize!`] or [`app!`] includes them. Each path names the
/// exporting crate and the block; the block's code comes from that crate.
///
/// ```ignore
/// micrortu_sdk::import_blocks!(lib_a::pid, lib_b::twv_ctrl);
/// ```
///
/// If the blob lacks the imported blocks' `factory_*` exports, the library
/// wasn't linked: `use lib_a as _;` makes sure it is.
#[proc_macro]
pub fn import_blocks(input: TokenStream) -> TokenStream {
    import::import_blocks(input)
}

/// Entry point for the replay macros exported by `export_blocks!` and
/// `finalize!`. Not for direct use.
#[doc(hidden)]
#[proc_macro]
pub fn __replay_meta(input: TokenStream) -> TokenStream {
    import::replay_meta(input)
}

/// Derives `micrortu_sdk::Config` for a block's configuration: the
/// `configuration` object of a block instance in the project file, fixed
/// when the application is built.
///
/// The struct must be `#[repr(C)]` with named fields of `u8`..`u64`,
/// `i8`..`i64`, `f32` or `f64`, without padding, and derive zerocopy's
/// `IntoBytes`, `FromBytes`, `Immutable` and `KnownLayout` (add
/// `zerocopy = { version = "0.8", features = ["derive"] }`). `micrortu_tool`
/// writes the fields in declaration order; read them in the factory with
/// `FactoryInput::config`.
///
/// ```ignore
/// #[repr(C)]
/// #[derive(Config, IntoBytes, FromBytes, Immutable, KnownLayout)]
/// #[block_names(level_alarm)]
/// #[required = false]
/// pub struct Conf {
///     pub band: f32,
///     pub delay_s: f32,
/// }
///
/// pub fn factory(f: &FactoryInput) -> Option<&'static mut LevelAlarm> {
///     let conf = f.config::<Conf>().unwrap_or(Conf { band: 0.5, delay_s: 10.0 });
///     Some(micrortu_sdk::alloc(LevelAlarm::new(f, conf)))
/// }
/// ```
///
/// ## Attributes
///
/// - `#[block_names(a, b)]`: the blocks with this configuration.
/// - `#[required = false]`: an instance may leave the configuration out (it
///   is required by default).
///
/// See the [configuration](../micrortu_sdk/guide/configuration/index.html) chapter of the guide.
#[proc_macro_derive(Config, attributes(block_names, required))]
pub fn derive_config(input: TokenStream) -> TokenStream {
    config::derive_config(input)
}

/// Defines the ports of blocks: a struct with a field per port, parsed from
/// the values the device latches before every step.
///
/// ```ignore
/// ports! {
///     #[block_names(scale)]
///     pub struct Ports {
///         /// the inputs, 1 to 4 points
///         x: TI13 In 1 4,
///         /// enables the block when bound
///         enable: TI1 In 1 1 ?,
///         /// the outputs, one per input
///         y: TI13 Out 1 4,
///         /// a counter the block keeps
///         n: TI15 InOut 1 1,
///     }
/// }
///
/// pub fn step(shared: &mut Shared, _: &mut Scale) -> StepResult {
///     let ports = shared.ports::<Ports>();
///     // ...
///     0
/// }
/// ```
///
/// Each port is `name: TYPE DIRECTION MIN [MAX] [?]`, with a `///` doc
/// comment that becomes its description in the block's metadata:
///
/// - `TYPE`: the IE type, one of `TI1`, `TI3`, `TI11`, `TI13`, `TI15`,
///   `TI45`, `TI46`, `TI49`, `TI50`, `TI111`, `TI112`, `TI136`..`TI139`,
///   `TI200`..`TI203` (the `micrortu_sdk::ie_base::TI*` types).
/// - `DIRECTION`: `In` (the block reads it), `Out` (the block writes it; it
///   arrives zeroed in every step, so write it in every step) or `InOut`
///   (the block reads and writes it, like a counter it keeps).
/// - `MIN`, `MAX`: how many points the port is bound to, at least 1; without
///   `MAX` there is no upper limit.
/// - `?`: the port is optional; an unbound one is `None`.
///
/// The field's type follows:
///
/// | Port | `In` | `Out`, `InOut` |
/// |---|---|---|
/// | `1 1` | `&T` | `&mut T` |
/// | any other bounds | `&[T]` | `&mut [T]` |
/// | `1 1 ?` | `Option<&T>` | `Option<&mut T>` |
/// | other bounds, `?` | `Option<&[T]>` | `Option<&mut [T]>` |
///
/// A slice has as many elements as points are bound: iterate it, don't index
/// it.
///
/// `#[block_names(a, b)]` names the blocks with these ports. The struct
/// implements `micrortu_sdk::BlockPorts`; parse it with `Shared::ports` or
/// `Shared::bindings`.
///
/// See the [ports and params](../micrortu_sdk/guide/ports_and_params/index.html) chapter of the guide.
#[proc_macro]
pub fn ports(input: TokenStream) -> TokenStream {
    bindings::bindings(input, true)
}

/// Defines the params of blocks: the same as [`ports!`], parsed from the
/// latched params.
///
/// Params are a block's settings, bound in the project file's
/// `param_binding`: setpoints, gains, times. A block that has none needs no
/// `params!`.
///
/// ```ignore
/// params! {
///     #[block_names(scale)]
///     pub struct Params {
///         /// gain
///         k: TI112 In 1 1,
///         /// offset, 0 when unbound
///         q: TI112 In 1 1 ?,
///     }
/// }
///
/// pub fn step(shared: &mut Shared, _: &mut Scale) -> StepResult {
///     let (ports, params) = shared.bindings::<Ports, Params>();
///     // ...
///     0
/// }
/// ```
///
/// See the [ports and params](../micrortu_sdk/guide/ports_and_params/index.html) chapter of the guide.
#[proc_macro]
pub fn params(input: TokenStream) -> TokenStream {
    bindings::bindings(input, false)
}
