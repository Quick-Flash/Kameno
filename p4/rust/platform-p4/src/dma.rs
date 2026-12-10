/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Memory-to-memory copies with `platform-idf`'s `dma` interface, done by
//! the CPU for now (the AXI GDMA driver comes later). Each future finishes
//! on its first poll, so a copy holds up the calling core while it runs.

use crate::board::EspError;

/// A copy engine.
pub struct DmaCopier(());

impl DmaCopier {
    pub fn new() -> Result<Self, EspError> {
        Ok(Self(()))
    }

    /// As `new`; the burst size means nothing to a CPU copy.
    pub fn with_burst(_burst: usize) -> Result<Self, EspError> {
        Ok(Self(()))
    }

    /// Copy `n` bytes. Buffers must stay untouched during the copy.
    ///
    /// # Safety
    ///
    /// `dst` and `src` must be valid for `n` bytes and must not overlap. The
    /// future must run to completion.
    pub async unsafe fn copy(&mut self, dst: *mut u8, src: *const u8, n: usize) -> Result<(), EspError> {
        // SAFETY: per the caller's contract.
        unsafe { core::ptr::copy_nonoverlapping(src, dst, n) };
        Ok(())
    }
}

pub struct RectCopier(());

impl RectCopier {
    /// The renderer's single rectangular copy engine.
    ///
    /// # Safety
    /// Only one instance may exist (as on `platform-idf`, where it owns a
    /// completion signal).
    pub unsafe fn new() -> Result<Self, EspError> {
        Ok(Self(()))
    }

    /// Copy columns across all rows of equal-sized RGB565 pictures.
    ///
    /// # Safety
    /// The column ranges must fit within their rows. The distinct pictures
    /// must remain valid and untouched until the future completes.
    pub async unsafe fn copy_columns(
        &mut self, dst: *mut u16, src: *const u16, size: (u32, u32), dst_x: u32, src_x: u32, width: u32,
    ) -> Result<(), EspError> {
        let (stride, height) = size;
        for row in 0..height as usize {
            let offset = row * stride as usize;
            // SAFETY: per the caller's contract, both column ranges lie in
            // row `row` of their pictures, which do not overlap.
            unsafe {
                core::ptr::copy_nonoverlapping(
                    src.add(offset + src_x as usize),
                    dst.add(offset + dst_x as usize),
                    width as usize,
                );
            }
        }
        Ok(())
    }
}
