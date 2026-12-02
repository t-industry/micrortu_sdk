//! # The MicroRTU SDK guide
//!
//! How to write MicroRTU applications in Rust: blocks of control logic that
//! the device runs alongside its native blocks, built into one wasm blob and
//! packaged with the project file.
//!
//! Read it in order the first time:
//!
//! 1. [Getting started](getting_started): tools, the template, building,
//!    packaging and uploading an application.
//! 2. [How blocks run](how_blocks_run): processes, the lifecycle of a block,
//!    errors and memory.
//! 3. [Ports and params](ports_and_params): a block's inputs and outputs, and
//!    binding them in the project file.
//! 4. [Values and quality](values_and_quality): the IE types, reading and
//!    writing them, and their quality.
//! 5. [State and time](state_and_time): block state, timers, counting steps
//!    and persistence.
//! 6. [Configuration](configuration): settings fixed when the application is
//!    built.
//! 7. [Logging](logging).
//! 8. [Testing](testing): running blocks in host unit tests.
//! 9. [Libraries](libraries): sharing blocks between applications.
//! 10. [Size and limits](size_and_limits): the package budget and the
//!     device's limits.
//! 11. [Troubleshooting](troubleshooting): symptoms, causes and fixes.
//! 12. [ABI](abi): the binary interface, for blocks not written with this SDK.
//!
//! The `examples` directory of the [repository] has complete applications,
//! each with its project file and tests.
//!
//! [repository]: https://github.com/t-industry/micrortu_sdk/tree/main/examples

#[doc = include_str!("../doc/guide/01-getting-started.md")]
pub mod getting_started {}

#[doc = include_str!("../doc/guide/02-how-blocks-run.md")]
pub mod how_blocks_run {}

#[doc = include_str!("../doc/guide/03-ports-and-params.md")]
pub mod ports_and_params {}

#[doc = include_str!("../doc/guide/04-values-and-quality.md")]
pub mod values_and_quality {}

#[doc = include_str!("../doc/guide/05-state-and-time.md")]
pub mod state_and_time {}

#[doc = include_str!("../doc/guide/06-configuration.md")]
pub mod configuration {}

#[doc = include_str!("../doc/guide/07-logging.md")]
pub mod logging {}

#[doc = include_str!("../doc/guide/08-testing.md")]
pub mod testing {}

#[doc = include_str!("../doc/guide/09-libraries.md")]
pub mod libraries {}

#[doc = include_str!("../doc/guide/10-size-and-limits.md")]
pub mod size_and_limits {}

#[doc = include_str!("../doc/guide/11-troubleshooting.md")]
pub mod troubleshooting {}

#[doc = include_str!("../doc/guide/12-abi.md")]
pub mod abi {}
