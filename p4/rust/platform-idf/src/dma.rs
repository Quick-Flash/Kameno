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
    PENDING.fetch_sub(1, Ordering::AcqRel);
    DONE.signal(());
    false
}

/// An AXI-GDMA copy engine.
pub struct DmaCopier {
    handle: Handle,
}

// SAFETY: the driver handle is used by one owner at a time.
unsafe impl Send for DmaCopier {}

/// Transactions the driver may queue.
const BACKLOG: u32 = 8;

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

    /// Copy `n` bytes and wait for all submitted transactions to complete.
    /// Buffers must be DMA-capable and stay untouched during the copy.
    ///
    /// # Safety
    ///
    /// `dst` and `src` must be valid for `n` bytes. The future must run to completion.
    pub async unsafe fn copy(&mut self, dst: *mut u8, src: *const u8, n: usize) -> Result<(), EspError> {
        // The driver allocates each transfer's descriptor list as one block
        // of internal DMA memory (~one descriptor per 4 KB); a whole frame
        // in one transfer needs a block that is often not free. Split into
        // 128 KB transfers (a multiple of the cache line, so alignment holds).
        const PIECE: usize = 128 * 1024;
        const IN_FLIGHT: u32 = 4;
        let mut offset = 0usize;
        while offset < n {
            self.wait_below(IN_FLIGHT).await;
            let len = PIECE.min(n - offset);
            // SAFETY: per the caller's contract, both ranges are valid.
            if let Err(err) = unsafe { self.queue_one(dst.add(offset), src.add(offset), len) } {
                self.wait_below(1).await;
                return Err(err);
            }
            offset += len;
        }
        self.wait_below(1).await;
        Ok(())
    }

    unsafe fn queue_one(&mut self, dst: *mut u8, src: *const u8, n: usize) -> Result<(), EspError> {
        PENDING.fetch_add(1, Ordering::AcqRel);
        // SAFETY: per the caller's contract.
        let err = unsafe { esp_async_memcpy(self.handle, dst, src, n, on_done, core::ptr::null_mut()) };
        if err == 0 {
            Ok(())
        } else {
            PENDING.fetch_sub(1, Ordering::AcqRel);
            Err(EspError(err))
        }
    }

    async fn wait_below(&mut self, limit: u32) {
        while PENDING.load(Ordering::Acquire) >= limit {
            DONE.wait().await;
        }
    }
}

/// ESP-IDF 6.1's private, same-format 2D copy ABI. Keep it in this
/// backend so the viewer can use a native Rust driver later.
#[repr(C)]
struct RectConfig {
    backlog: u32,
    dma_burst_size: usize,
    intr_priority: u32,
}

#[repr(C)]
struct RectTransfer {
    src: *const u16,
    src_stride: u32,
    src_height: u32,
    src_x: u32,
    src_y: u32,
    dst: *mut u16,
    dst_stride: u32,
    dst_height: u32,
    dst_x: u32,
    dst_y: u32,
    width: u32,
    height: u32,
    format: u32,
}

unsafe extern "C" {
    fn esp_async_memcpy_install_dma2d(config: *const RectConfig, handle: *mut Handle) -> i32;
    fn esp_async_memcpy_uninstall_dma2d(handle: Handle) -> i32;
    fn esp_async_memcpy_dma2d(handle: Handle, transfer: *const RectTransfer, cb: IsrCb, arg: *mut core::ffi::c_void) -> i32;
}

static RECT_DONE: Signal<CriticalSectionRawMutex, ()> = Signal::new();

extern "C" fn on_rect_done(_h: Handle, _e: *mut core::ffi::c_void, _arg: *mut core::ffi::c_void) -> bool {
    RECT_DONE.signal(());
    false
}

pub struct RectCopier {
    handle: Handle,
}

// SAFETY: the renderer owns the handle and submits one operation at a time.
unsafe impl Send for RectCopier {}

impl RectCopier {
    /// Install the renderer's single rectangular copy engine.
    ///
    /// # Safety
    /// Only one instance may be installed because it owns RECT_DONE.
    pub unsafe fn new() -> Result<Self, EspError> {
        let config = RectConfig { backlog: 2, dma_burst_size: 128, intr_priority: 0 };
        let mut handle = core::ptr::null_mut();
        // SAFETY: valid config and out-pointer.
        let err = unsafe { esp_async_memcpy_install_dma2d(&config, &mut handle) };
        if err == 0 { Ok(Self { handle }) } else { Err(EspError(err)) }
    }

    /// Copy columns across all rows of equal-sized RGB565 pictures.
    ///
    /// # Safety
    /// The column ranges must fit within their rows. The distinct DMA-capable
    /// pictures must remain valid and untouched until the future completes.
    pub async unsafe fn copy_columns(
        &mut self, dst: *mut u16, src: *const u16, size: (u32, u32), dst_x: u32, src_x: u32, width: u32,
    ) -> Result<(), EspError> {
        let (stride, height) = size;
        let transfer = RectTransfer {
            src,
            src_stride: stride,
            src_height: height,
            src_x,
            src_y: 0,
            dst,
            dst_stride: stride,
            dst_height: height,
            dst_x,
            dst_y: 0,
            width,
            height,
            format: u32::from_le_bytes(*b"RGBL"),
        };
        // SAFETY: the input descriptor is consumed during submission.
        let err = unsafe { esp_async_memcpy_dma2d(self.handle, &transfer, on_rect_done, core::ptr::null_mut()) };
        if err != 0 {
            return Err(EspError(err));
        }
        RECT_DONE.wait().await;
        Ok(())
    }
}

impl Drop for RectCopier {
    fn drop(&mut self) {
        // SAFETY: the renderer completes a copy before it releases the handle.
        let _ = unsafe { esp_async_memcpy_uninstall_dma2d(self.handle) };
    }
}
