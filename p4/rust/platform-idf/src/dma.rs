/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Memory-to-memory copies on the P4's AXI GDMA (`esp_async_memcpy`),
//! called directly from Rust. Copies run in the background; `copy` awaits
//! completion through an interrupt callback.

use core::sync::atomic::{AtomicU32, Ordering};

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;

use crate::board::EspError;

#[repr(C)]
struct Config {
    backlog: u32,
    weight: u32,
    dma_burst_size: usize,
    flags: u32,
}

type Handle = *mut core::ffi::c_void;
type IsrCb = extern "C" fn(Handle, *mut core::ffi::c_void, *mut core::ffi::c_void) -> bool;

unsafe extern "C" {
    fn esp_async_memcpy_install_gdma_axi(config: *const Config, handle: *mut Handle) -> i32;
    fn esp_async_memcpy(handle: Handle, dst: *mut u8, src: *const u8, n: usize, cb: IsrCb, arg: *mut core::ffi::c_void) -> i32;
}

/// Copies still in flight.
static PENDING: AtomicU32 = AtomicU32::new(0);
static DONE: Signal<CriticalSectionRawMutex, ()> = Signal::new();

extern "C" fn on_done(_h: Handle, _e: *mut core::ffi::c_void, _arg: *mut core::ffi::c_void) -> bool {
    if PENDING.fetch_sub(1, Ordering::AcqRel) == 1 {
        DONE.signal(());
    }
    false
}

/// An AXI-GDMA copy engine.
pub struct DmaCopier {
    handle: Handle,
}

// SAFETY: the driver handle is used by one owner at a time.
unsafe impl Send for DmaCopier {}

/// Transactions the driver may queue.
const BACKLOG: u32 = 32;

impl DmaCopier {
    pub fn new() -> Result<Self, EspError> {
        Self::with_burst(64)
    }

    /// As `new`, with an explicit DMA burst size in bytes.
    pub fn with_burst(burst: usize) -> Result<Self, EspError> {
        // Same as ASYNC_MEMCPY_DEFAULT_CONFIG(), with a deeper queue and
        // longer bursts for PSRAM throughput.
        let config = Config { backlog: BACKLOG, weight: 0, dma_burst_size: burst, flags: 0 };
        let mut handle: Handle = core::ptr::null_mut();
        // SAFETY: valid config and out-pointer.
        let err = unsafe { esp_async_memcpy_install_gdma_axi(&config, &mut handle) };
        if err == 0 { Ok(Self { handle }) } else { Err(EspError(err)) }
    }

    /// Queue a copy of `n` bytes. Buffers must be DMA-capable and
    /// cache-line aligned, and stay untouched until [`Self::wait`] returns.
    ///
    /// # Safety
    ///
    /// `dst` and `src` must be valid for `n` bytes until the copy finishes.
    pub unsafe fn queue(&mut self, dst: *mut u8, src: *const u8, n: usize) -> Result<(), EspError> {
        // The driver allocates each transfer's descriptor list as one block
        // of internal DMA memory (~one descriptor per 4 KB); a whole frame
        // in one transfer needs a block that is often not free. Split into
        // 64 KB transfers (a multiple of the cache line, so alignment holds).
        const PIECE: usize = 64 * 1024;
        let mut done = 0usize;
        while done < n {
            let len = PIECE.min(n - done);
            // SAFETY: per the caller's contract, both ranges are valid.
            unsafe { self.queue_one(dst.add(done), src.add(done), len)? };
            done += len;
        }
        Ok(())
    }

    unsafe fn queue_one(&mut self, dst: *mut u8, src: *const u8, n: usize) -> Result<(), EspError> {
        PENDING.fetch_add(1, Ordering::AcqRel);
        loop {
            // SAFETY: per the caller's contract.
            let err = unsafe { esp_async_memcpy(self.handle, dst, src, n, on_done, core::ptr::null_mut()) };
            if err == 0 {
                return Ok(());
            }
            // Queue full: let some transactions drain.
            if PENDING.load(Ordering::Acquire) <= 1 {
                PENDING.fetch_sub(1, Ordering::AcqRel);
                return Err(EspError(err));
            }
            core::hint::spin_loop();
        }
    }

    /// Wait for every queued copy.
    pub async fn wait(&mut self) {
        while PENDING.load(Ordering::Acquire) != 0 {
            DONE.wait().await;
        }
        DONE.reset();
    }
}
