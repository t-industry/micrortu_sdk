// The README links to docs.rs, for GitHub and crates.io. These definitions of
// its link labels come first, and the first definition of a label wins: docs
// built with `cargo doc` link to themselves.
//! [guide]: crate::guide
//! [guide-getting-started]: crate::guide::getting_started
//! [guide-how-blocks-run]: crate::guide::how_blocks_run
//! [guide-ports-and-params]: crate::guide::ports_and_params
//! [guide-values-and-quality]: crate::guide::values_and_quality
//! [guide-state-and-time]: crate::guide::state_and_time
//! [guide-configuration]: crate::guide::configuration
//! [guide-logging]: crate::guide::logging
//! [guide-testing]: crate::guide::testing
//! [guide-libraries]: crate::guide::libraries
//! [guide-size-and-limits]: crate::guide::size_and_limits
//! [guide-troubleshooting]: crate::guide::troubleshooting
//! [guide-abi]: crate::guide::abi
//! [cycle-counter]: crate::Shared::cycle_counter
#![doc = include_str!("../README.md")]
#![cfg_attr(not(test), no_std)]
#![warn(missing_docs)]

// Host builds (unit tests of blocks, tools) get std: logging to stderr,
// `alloc` through the global allocator and the `testing` module. So do the
// docs of the wasm32 target, which `cargo doc` builds by default, to show
// `testing`; real wasm builds stay `no_std`.
#[cfg(all(not(target_os = "none"), any(doc, not(target_arch = "wasm32"))))]
extern crate std;

#[allow(dead_code)]
union Exported {
    shared: ManuallyDrop<Shared>,
    factory: ManuallyDrop<FactoryInput>,
}

/// The buffer the device passes values through: [`FactoryInput`] to
/// factories, [`Shared`] to `init` and `step`.
#[unsafe(no_mangle)]
static mut SHARED: MaybeUninit<Exported> = MaybeUninit::zeroed();

pub mod bump_allocator;
pub mod control;
mod getters_setters;
#[cfg(any(doc, doctest))]
pub mod guide;
#[cfg(not(target_os = "none"))]
pub mod heap;
pub mod log;
#[cfg(all(not(target_os = "none"), any(doc, not(target_arch = "wasm32"))))]
pub mod testing;
pub mod trap_err;

use core::mem::{ManuallyDrop, MaybeUninit};

#[doc(hidden)]
pub use getters_setters::*;
/// Information element types: the values of ports and params.
pub use ie_base;
#[doc(hidden)]
pub use ie_representation_derive::__replay_meta;
pub use ie_representation_derive::{
    app, export_blocks, finalize, import_blocks, params, ports, register_block, Config,
};
/// The types shared with the device.
pub use wasm_global_shared_data;

pub use bump_allocator::{AllocError, BumpAllocator};
#[cfg(not(target_os = "none"))]
pub use heap::{alloc, try_alloc};
pub use ie_base::IEBuf;
pub use wasm_global_shared_data::{
    BindingDefinition, BlockPorts, Direction, FactoryInput, NativeBindingDefinition, ParseError,
    Shared, StepResult, BINDINGS_BYTES_CAP, REQUIRED,
};
// these re-exports are used by `ie_representation_derive::register_block! macro`
pub use wasm_global_shared_data::{IN, IN_OUT, OUT};

/// The formatting crate of the logging macros: derive `ufmt::derive::uDebug`
/// on your types to log them with `{:?}`. See the [`log`](mod@log) module.
pub use ufmt;
// used by macro expansions so consumers need no direct dependency on it
#[doc(hidden)]
pub use zerocopy;

/// Does nothing: logging needs no setup. Kept for blocks that call it.
pub fn init_logger() {}

#[doc(hidden)]
pub fn wasm_unwrap<T>(v: Option<T>) -> T {
    match v {
        Some(v) => v,
        #[cfg(target_arch = "wasm32")]
        None => ::core::arch::wasm32::unreachable(),
        #[cfg(not(target_arch = "wasm32"))]
        None => unreachable!(),
    }
}

/// A block's configuration, derived with [`derive@Config`]: the
/// `configuration` of a block instance in the project file, read in the
/// factory with [`FactoryInput::config`].
pub trait Config: zerocopy::FromBytes + zerocopy::IntoBytes {
    /// The configuration's fields, for the tools.
    #[cfg(feature = "std")]
    fn config_schema() -> micrortu_build_utils::BlockConf;
}

/// Build errors the macros must report, each next to the same code that
/// builds.
///
/// A block name of 24 characters builds:
///
/// ```
/// use micrortu_sdk::{ports, register_block, FactoryInput, Shared, StepResult};
/// pub struct B;
/// ports! { #[block_names(block_name_of_24_chars_x)] pub struct Ports { x: TI13 In 1 1, } }
/// pub fn factory(_: &FactoryInput) -> Option<&'static mut B> { Some(micrortu_sdk::alloc(B)) }
/// pub fn step(_: &mut Shared, _: &mut B) -> StepResult { 0 }
/// register_block!(B, block_name_of_24_chars_x, factory, step);
/// micrortu_sdk::app!();
/// # fn main() {}
/// ```
///
/// one of 25 doesn't: the device couldn't find `factory_<name>`.
///
/// ```compile_fail
/// use micrortu_sdk::{ports, register_block, FactoryInput, Shared, StepResult};
/// pub struct B;
/// ports! { #[block_names(block_name_of_25_chars_xy)] pub struct Ports { x: TI13 In 1 1, } }
/// pub fn factory(_: &FactoryInput) -> Option<&'static mut B> { Some(micrortu_sdk::alloc(B)) }
/// pub fn step(_: &mut Shared, _: &mut B) -> StepResult { 0 }
/// register_block!(B, block_name_of_25_chars_xy, factory, step);
/// micrortu_sdk::app!();
/// # fn main() {}
/// ```
///
/// A block without `params!` builds:
///
/// ```
/// use micrortu_sdk::{ports, register_block, FactoryInput, Shared, StepResult};
/// pub struct B;
/// ports! { #[block_names(gain)] pub struct Ports { x: TI13 In 1 1, } }
/// pub fn factory(_: &FactoryInput) -> Option<&'static mut B> { Some(micrortu_sdk::alloc(B)) }
/// pub fn step(_: &mut Shared, _: &mut B) -> StepResult { 0 }
/// register_block!(B, gain, factory, step);
/// micrortu_sdk::app!(blocks = [gain]);
/// # fn main() {}
/// ```
///
/// unless a `params!` names a block that isn't registered, likely by mistake:
///
/// ```compile_fail
/// use micrortu_sdk::{params, ports, register_block, FactoryInput, Shared, StepResult};
/// pub struct B;
/// ports! { #[block_names(gain)] pub struct Ports { x: TI13 In 1 1, } }
/// params! { #[block_names(gian)] pub struct Params { k: TI112 In 1 1, } }
/// pub fn factory(_: &FactoryInput) -> Option<&'static mut B> { Some(micrortu_sdk::alloc(B)) }
/// pub fn step(_: &mut Shared, _: &mut B) -> StepResult { 0 }
/// register_block!(B, gain, factory, step);
/// micrortu_sdk::app!(blocks = [gain]);
/// # fn main() {}
/// ```
#[cfg(doctest)]
pub struct MacroErrors;
