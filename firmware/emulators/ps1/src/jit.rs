// SPDX-License-Identifier: GPL-3.0-or-later

//! What the recompiler (`rv32rec/`) asks of its platform: executable memory.

use alloc::alloc::{Layout, alloc, dealloc};
use core::ffi::{c_int, c_void};
use core::sync::atomic::{AtomicUsize, Ordering};

/// Publication works on whole cache lines.
const ALIGN: usize = 256;
/// The code cache: one block for as long as a machine exists, as the core frees
/// and asks for it again while it starts, and 8 MB in one piece does not come
/// back easily.
#[unsafe(link_section = ".data.ps1_host")]
static BLOCK: AtomicUsize = AtomicUsize::new(0);
#[unsafe(link_section = ".data.ps1_host")]
static SIZE: AtomicUsize = AtomicUsize::new(0);
/// Set by the host: makes written code visible to instruction fetch. Initialized
/// data: it is set before the machine starts, which zeroes this crate's `.bss`.
#[unsafe(link_section = ".data.ps1_host")]
static PUBLISH: AtomicUsize = AtomicUsize::new(0);

pub fn set_publish(publish: fn(*const u8, usize)) {
    PUBLISH.store(publish as usize, Ordering::Release);
}

#[unsafe(no_mangle)]
extern "C" fn rv32rec_exec_alloc(size: usize) -> *mut c_void {
    if BLOCK.load(Ordering::Relaxed) != 0 && SIZE.load(Ordering::Relaxed) == size {
        return BLOCK.load(Ordering::Relaxed) as *mut c_void;
    }
    release();
    let Ok(layout) = Layout::from_size_align(size, ALIGN) else {
        return core::ptr::null_mut();
    };
    if size == 0 {
        return core::ptr::null_mut();
    }
    // SAFETY: the size is not zero. PSRAM runs code in machine mode.
    let code = unsafe { alloc(layout) };
    BLOCK.store(code as usize, Ordering::Relaxed);
    SIZE.store(size, Ordering::Relaxed);
    log::info!(
        "ps1: code cache of {} KiB {}",
        size / 1024,
        if code.is_null() {
            "not allocated"
        } else {
            "allocated"
        }
    );
    code.cast()
}

/// Kept until [`release`].
#[unsafe(no_mangle)]
extern "C" fn rv32rec_exec_free(_code: *mut c_void) {}

/// Give the code cache back; no machine runs.
pub fn release() {
    let block = BLOCK.swap(0, Ordering::Relaxed);
    if block != 0 {
        // SAFETY: the one allocation of `rv32rec_exec_alloc`, of that size.
        unsafe {
            dealloc(
                block as *mut u8,
                Layout::from_size_align_unchecked(SIZE.load(Ordering::Relaxed), ALIGN),
            )
        };
    }
}

#[unsafe(no_mangle)]
extern "C" fn rv32rec_exec_publish(code: *const u8, size: usize) -> c_int {
    let publish = PUBLISH.load(Ordering::Acquire);
    if publish == 0 {
        return 0;
    }
    // SAFETY: only `set_publish` stores here.
    let publish = unsafe { core::mem::transmute::<usize, fn(*const u8, usize)>(publish) };
    publish(code, size);
    1
}

/// For the recompiler's statistics, which are off.
#[unsafe(no_mangle)]
extern "C" fn rv32rec_now_us() -> i64 {
    0
}
