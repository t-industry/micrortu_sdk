//! Logging from blocks.
//!
//! Use the [`error!`](crate::error), [`warn!`](crate::warn),
//! [`info!`](crate::info), [`debug!`](crate::debug) and
//! [`trace!`](crate::trace) macros. They format with [`ufmt`], not
//! `core::fmt`: `{}` needs `ufmt::uDisplay`, `{:?}` needs `ufmt::uDebug`
//! (derive it with `ufmt::derive::uDebug`), and floats are not supported out
//! of the box; print them with the `ufmt_float` crate or as scaled integers.
//!
//! ```
//! # let (state, temperature_x10) = (3_u8, 215_i32);
//! micrortu_sdk::info!("state {} -> {}, t = {} x0.1 C", state, state + 1, temperature_x10);
//! ```
//!
//! On the device a record goes to the device log. In a host build (unit
//! tests) it is printed to stderr as `[INFO] ...`.
//!
//! Every call site costs package size. Log on transitions, not on every step
//! (see [`control::Changed`](crate::control::Changed)), and leave out the levels
//! you don't need with one of the features `log_max_level_off`,
//! `log_max_level_error`, `log_max_level_warn`, `log_max_level_info` or
//! `log_max_level_debug`: calls above the level compile to nothing.

/// The most verbose level that is compiled in, set by the `log_max_level_*`
/// features: 0 off, 1 error, 2 warn, 3 info, 4 debug, 5 trace (the default).
/// With several of the features the most restrictive wins.
pub const MAX_LEVEL: i64 = if cfg!(feature = "log_max_level_off") {
    0
} else if cfg!(feature = "log_max_level_error") {
    1
} else if cfg!(feature = "log_max_level_warn") {
    2
} else if cfg!(feature = "log_max_level_info") {
    3
} else if cfg!(feature = "log_max_level_debug") {
    4
} else {
    5
};

#[cfg(not(feature = "micrortu_sdk_internal"))]
use {core::convert::Infallible, ufmt::uWrite};

/// The writer the logging macros format into; a record ends with
/// [`log_emit`].
#[cfg(not(feature = "micrortu_sdk_internal"))]
pub struct LogWriter;

#[rustfmt::skip]
#[cfg(all(target_arch = "wasm32", not(feature = "micrortu_sdk_internal")))]
#[allow(clippy::too_many_arguments)]
fn log_append(len: u64, b1: u64, b2: u64, b3: u64, b4: u64, b5: u64,
    b6: u64, b7: u64, b8: u64, b9: u64, b10: u64, b11: u64,
    b12: u64, b13: u64, b14: u64, b15: u64) {
    unsafe extern "C" {
        fn log_append(len: u64, b1: u64, b2: u64, b3: u64, b4: u64, b5: u64,
            b6: u64, b7: u64, b8: u64, b9: u64, b10: u64, b11: u64,
            b12: u64, b13: u64, b14: u64, b15: u64);
    }
    unsafe {
        log_append(len, b1, b2, b3, b4, b5, b6, b7, b8, b9, b10, b11, b12, b13, b14, b15)
    }
}

/// Ends the record written to [`LogWriter`] and logs it at `level`
/// (1 error ... 5 trace).
#[cfg(all(target_arch = "wasm32", not(feature = "micrortu_sdk_internal")))]
pub fn log_emit(level: i64) {
    unsafe extern "C" {
        fn log_emit(level: i64);
    }
    unsafe { log_emit(level) }
}

#[cfg(all(target_arch = "wasm32", not(feature = "micrortu_sdk_internal")))]
impl uWrite for LogWriter {
    type Error = Infallible;

    fn write_str(&mut self, s: &str) -> Result<(), Self::Error> {
        let mut bytes = s.as_bytes();

        while !bytes.is_empty() {
            let len = bytes.len().min(120) as u64;
            let (payload, rest) = bytes.split_at(len as usize);
            bytes = rest;
            let mut bytes = [0; 120];
            bytes[..payload.len()].copy_from_slice(payload);

            fn b(bytes: &[u8; 120], idx: usize) -> u64 {
                let mut buf = [0; 8];
                buf.copy_from_slice(&bytes[idx * 8..][..8]);
                u64::from_le_bytes(buf)
            }

            macro_rules! b {
                ($b:expr) => {
                    b(&bytes, $b)
                };
            }

            #[rustfmt::skip]
            log_append(
                len,
                b!(0), b!(1), b!(2), b!(3), b!(4), b!(5), b!(6), b!(7),
                b!(8), b!(9), b!(10), b!(11), b!(12), b!(13), b!(14),
            );
        }

        Ok(())
    }
}

#[cfg(all(
    not(any(target_arch = "wasm32", target_os = "none")),
    not(feature = "micrortu_sdk_internal")
))]
std::thread_local! {
    static RECORD: core::cell::RefCell<std::string::String> =
        const { core::cell::RefCell::new(std::string::String::new()) };
}

/// Ends the record written to [`LogWriter`] and prints it to stderr.
#[cfg(all(
    not(any(target_arch = "wasm32", target_os = "none")),
    not(feature = "micrortu_sdk_internal")
))]
pub fn log_emit(level: i64) {
    let record = RECORD.with(|r| core::mem::take(&mut *r.borrow_mut()));
    let level = match level {
        1 => "ERROR",
        2 => "WARN",
        3 => "INFO",
        4 => "DEBUG",
        _ => "TRACE",
    };
    std::eprintln!("[{level}] {record}");
}

#[cfg(all(
    not(any(target_arch = "wasm32", target_os = "none")),
    not(feature = "micrortu_sdk_internal")
))]
impl uWrite for LogWriter {
    type Error = Infallible;

    fn write_str(&mut self, s: &str) -> Result<(), Self::Error> {
        RECORD.with(|r| r.borrow_mut().push_str(s));
        Ok(())
    }
}

/// Bare metal without the firmware's logger: records are dropped.
#[cfg(all(target_os = "none", not(feature = "micrortu_sdk_internal")))]
pub fn log_emit(_level: i64) {}

#[cfg(all(target_os = "none", not(feature = "micrortu_sdk_internal")))]
impl uWrite for LogWriter {
    type Error = Infallible;

    fn write_str(&mut self, _s: &str) -> Result<(), Self::Error> {
        Ok(())
    }
}

/// Logs a record at `level`: 1 error, 2 warn, 3 info, 4 debug, 5 trace.
/// Prefer the level macros, [`info!`](crate::info) and friends.
#[cfg(not(feature = "micrortu_sdk_internal"))]
#[macro_export]
macro_rules! log {
    ($level:expr, $($arg:tt)*) => {{
        let level: i64 = $level;
        if level <= $crate::log::MAX_LEVEL {
            use $crate::ufmt;
            _ = ufmt::uwrite!($crate::log::LogWriter, $($arg)*);
            $crate::log::log_emit(level);
        }
    }}
}

/// Logs a record at `level` through the `log` crate (firmware builds).
#[cfg(feature = "micrortu_sdk_internal")]
#[macro_export]
macro_rules! log {
    ($level:expr, $($arg:tt)*) => {{
        match $level {
            1 => log::error!($($arg)*),
            2 => log::warn!($($arg)*),
            3 => log::info!($($arg)*),
            4 => log::debug!($($arg)*),
            5 => log::trace!($($arg)*),
            _ => unreachable!(),
        }
    }}
}

/// Logs an error. Formats with `ufmt`; see the [`log`](mod@crate::log) module.
#[macro_export]
macro_rules! error {
    ($($arg:tt)*) => {
        $crate::log!(1, $($arg)*)
    }
}
/// Logs a warning. Formats with `ufmt`; see the [`log`](mod@crate::log) module.
#[macro_export]
macro_rules! warn {
    ($($arg:tt)*) => {
        $crate::log!(2, $($arg)*)
    }
}
/// Logs information. Formats with `ufmt`; see the [`log`](mod@crate::log) module.
#[macro_export]
macro_rules! info {
    ($($arg:tt)*) => {
        $crate::log!(3, $($arg)*)
    }
}
/// Logs a debug record. Formats with `ufmt`; see the [`log`](mod@crate::log) module.
#[macro_export]
macro_rules! debug {
    ($($arg:tt)*) => {
        $crate::log!(4, $($arg)*)
    }
}
/// Logs a trace record. Formats with `ufmt`; see the [`log`](mod@crate::log) module.
#[macro_export]
macro_rules! trace {
    ($($arg:tt)*) => {
        $crate::log!(5, $($arg)*)
    }
}
