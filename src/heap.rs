//! Memory for the state of blocks.
//!
//! A block's factory is called once for every instance of the block in the
//! project, all of them in one wasm instance. Give each its own state with
//! [`alloc`]:
//!
//! ```
//! # use micrortu_sdk::FactoryInput;
//! pub struct Blinker {
//!     half_period: u32,
//!     left: u32,
//! }
//!
//! pub fn factory(f: &FactoryInput) -> Option<&'static mut Blinker> {
//!     let half_period = f.steps(0.5);
//!     Some(micrortu_sdk::alloc(Blinker { half_period, left: half_period }))
//! }
//! # assert!(factory(&FactoryInput::new(100)).is_some());
//! ```
//!
//! A `static` (or a `StaticCell`) holds one value only: a second instance of
//! the block would trap or share the first one's state.
//!
//! On the device the memory comes from the free part of the module's linear
//! memory, after its static data and stack (`__heap_base` up to the end of the
//! 64 KiB page), and is never freed: blocks are created once, when the
//! application starts. In host builds (unit tests) the value is leaked from
//! the global allocator.

/// Moves `value` to memory that lives as long as the application and returns
/// it, for the state of a block instance. Traps if the memory is exhausted
/// (panics on the host); see [`try_alloc`].
#[must_use]
pub fn alloc<T>(value: T) -> &'static mut T {
    match imp::try_alloc(value) {
        Some(value) => value,
        None => imp::exhausted(),
    }
}

/// Like [`alloc`], but `None` if the memory is exhausted. A factory that
/// returns `None` makes the device refuse the application with
/// `FailedToCreateBlock`.
#[must_use]
pub fn try_alloc<T>(value: T) -> Option<&'static mut T> {
    imp::try_alloc(value)
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use crate::BumpAllocator;
    use core::sync::atomic::{AtomicBool, Ordering};

    const PAGE: usize = 64 * 1024;

    static HEAP: BumpAllocator = BumpAllocator::new();
    static READY: AtomicBool = AtomicBool::new(false);

    unsafe extern "C" {
        /// The end of the static data and the stack, defined by wasm-ld.
        static __heap_base: u8;
    }

    pub fn try_alloc<T>(value: T) -> Option<&'static mut T> {
        if !READY.swap(true, Ordering::Relaxed) {
            let start = core::ptr::addr_of!(__heap_base) as usize;
            let end = core::arch::wasm32::memory_size(0) * PAGE;
            let len = end.saturating_sub(start);
            // SAFETY: nothing else uses the memory after `__heap_base`: the
            // device grows no memory and writes only to `SHARED`, and this
            // runs once.
            let free = unsafe { core::slice::from_raw_parts_mut(start as *mut u8, len) };
            HEAP.replace_buffer(free);
        }
        let allocated = HEAP.try_alloc(value).ok();
        if allocated.is_none() {
            crate::error!("micrortu_sdk::alloc: out of memory");
        }
        allocated
    }

    pub fn exhausted() -> ! {
        core::arch::wasm32::unreachable()
    }
}

#[cfg(not(any(target_arch = "wasm32", target_os = "none")))]
mod imp {
    use std::boxed::Box;

    #[allow(clippy::unnecessary_wraps)]
    pub fn try_alloc<T>(value: T) -> Option<&'static mut T> {
        Some(Box::leak(Box::new(value)))
    }

    pub fn exhausted() -> ! {
        unreachable!("the host allocator aborts on exhaustion")
    }
}
