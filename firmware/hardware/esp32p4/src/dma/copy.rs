/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// Queue the 128-aligned interior of a copy and copy the head and tail with
/// the CPU. `false` means the batch is full: run it and call again.
///
/// # Safety
///
/// `dst` and `src` are valid for `n` bytes and do not overlap.
pub(super) unsafe fn queue_copy(lease: &mut Lease, dst: *mut u8, src: *const u8, n: usize) -> bool {
    let head = (dst as usize).wrapping_neg() & (LINE - 1);
    let head = head.min(n);
    let mid = (n - head) & !(LINE - 1);
    if mid == 0 {
        // SAFETY: per the caller's contract.
        unsafe { core::ptr::copy_nonoverlapping(src, dst, n) };
        return true;
    }
    // SAFETY: `head + mid <= n`.
    let (mid_dst, mid_src) = unsafe { (dst.add(head), src.add(head)) };
    if !lease.push(mid_dst, Some(mid_src), mid) {
        return false;
    }
    let tail = n - head - mid;
    // SAFETY: the head and tail lie inside the ranges and outside the
    // interior the DMA owns (different cache lines).
    unsafe {
        core::ptr::copy_nonoverlapping(src, dst, head);
        core::ptr::copy_nonoverlapping(src.add(head + mid), dst.add(head + mid), tail);
    }
    true
}

/// A copy engine.
pub struct DmaCopier(());

impl DmaCopier {
    pub fn new() -> Result<Self, EspError> {
        Ok(Self(()))
    }

    /// As `new`; the engine always uses 128-byte bursts (the burst esp-hal
    /// is told to use for PSRAM and internal RAM), so the argument is not
    /// used.
    pub fn with_burst(_burst: usize) -> Result<Self, EspError> {
        Ok(Self(()))
    }

    /// Copy `n` bytes. Buffers must stay untouched during the copy. Large
    /// copies use the DMA; the rest, and any the DMA cannot do, the CPU.
    ///
    /// # Safety
    ///
    /// `dst` and `src` must be valid for `n` bytes and must not overlap. The
    /// future must run to completion.
    pub async unsafe fn copy(&mut self, dst: *mut u8, src: *const u8, n: usize) -> Result<(), EspError> {
        if n >= MIN_DMA_BYTES && dma_range(dst as usize, n) && dma_range(src as usize, n) {
            if let Some(mut lease) = Lease::acquire() {
                let mut done = 0;
                let mut ok = true;
                while done < n && ok {
                    // SAFETY: `done < n`; the sub-ranges are inside the caller's.
                    let (d, s) = unsafe { (dst.add(done), src.add(done)) };
                    let len = (n - done).min(MAX_DESC * CHUNK);
                    // SAFETY: per the caller's contract.
                    if unsafe { queue_copy(&mut lease, d, s, len) } {
                        ok = lease.run().await;
                        done += len;
                    } else {
                        ok = false;
                    }
                }
                if ok {
                    return Ok(());
                }
            }
        }
        // SAFETY: per the caller's contract (a failed DMA left `dst` in an
        // unspecified state, which this overwrites).
        unsafe { core::ptr::copy_nonoverlapping(src, dst, n) };
        Ok(())
    }

    /// Write each `row`-byte row of the `n` bytes at `src`, `times` times in
    /// a row, to `dst`: zoom a picture whose rows are zoomed already.
    ///
    /// # Safety
    ///
    /// `src` must be valid for `n` bytes, whole rows, and `dst` for `times`
    /// as many; they must not overlap, and stay untouched until the future
    /// completes, which it must.
    pub async unsafe fn repeat_rows(&mut self, dst: *mut u8, src: *const u8, n: usize, row: usize, times: usize) {
        if dma_range(dst as usize, n * times)
            && dma_range(src as usize, n)
            && let Some(mut lease) = Lease::acquire()
            // SAFETY: per the caller's contract.
            && unsafe { lease.push_repeated(dst, src, n, row, times) }
            && lease.run().await
        {
            return;
        }
        for i in 0..n / row * times {
            // SAFETY: per the caller's contract.
            unsafe { core::ptr::copy_nonoverlapping(src.add(i / times * row), dst.add(i * row), row) };
        }
    }
}

pub struct RectCopier(());

impl RectCopier {
    /// The renderer's single rectangular copy engine.
    ///
    /// # Safety
    /// Only one instance may exist.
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
        let row_bytes = stride as usize * 2;
        let bytes = width as usize * 2 * height as usize;
        if bytes >= MIN_DMA_BYTES
            && dma_range(dst as usize, row_bytes * height as usize)
            && dma_range(src as usize, row_bytes * height as usize)
        {
            if let Some(mut lease) = Lease::acquire() {
                // SAFETY: per the caller's contract.
                if unsafe { rect_batches(&mut lease, dst, src, size, dst_x, src_x, width) }.await {
                    return Ok(());
                }
            }
        }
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

/// The rows of a column copy, one span each (the whole picture as one span
/// when the columns are the full width), run in batches. False on failure.
///
/// # Safety
///
/// As [`RectCopier::copy_columns`].
async unsafe fn rect_batches(
    lease: &mut Lease, dst: *mut u16, src: *const u16, size: (u32, u32), dst_x: u32, src_x: u32, width: u32,
) -> bool {
    let (stride, height) = size;
    let (dst, src) = (dst.cast::<u8>(), src.cast::<u8>());
    let (span, spans, step) = if width == stride {
        (width as usize * 2 * height as usize, 1, 0)
    } else {
        (width as usize * 2, height as usize, stride as usize * 2)
    };
    let (dst_off, src_off) = (dst_x as usize * 2, src_x as usize * 2);
    for i in 0..spans {
        // SAFETY: row `i` of both pictures, per the caller's contract.
        let (d, s) = unsafe { (dst.add(i * step + dst_off), src.add(i * step + src_off)) };
        let mut done = 0;
        while done < span {
            let len = (span - done).min(MAX_DESC * CHUNK);
            // SAFETY: inside the span.
            let (d, s) = unsafe { (d.add(done), s.add(done)) };
            // SAFETY: per the caller's contract.
            while !unsafe { queue_copy(lease, d, s, len) } {
                if !lease.run().await {
                    return false;
                }
            }
            done += len;
        }
    }
    lease.run().await
}

/// Fill the `x0..x1`, `y0..y1` rectangle of an RGB565 picture (`stride`
/// pixels per row) with `color`, the aligned middle of each row by DMA and
/// the ragged ends by CPU. Runs to completion before returning. False if the
/// DMA could not be used (nothing, or only part, was drawn: draw it again).
///
/// # Safety
///
/// The rectangle lies inside the picture at `base`, which nothing else
/// accesses during the call.
pub unsafe fn fill_rows(base: *mut u16, stride: usize, x0: usize, x1: usize, y0: usize, y1: usize, color: u16) -> bool {
    let Some(mut lease) = Lease::acquire() else { return false };
    if FILL_COLOR.load(Ordering::Relaxed) != u32::from(color) {
        let pair = u32::from(color) | (u32::from(color) << 16);
        // SAFETY: the block is a private static; this runs only while the
        // lease (the sole user of the engine) is held.
        let block = unsafe { &mut *(&raw mut FILL_BLOCK) };
        for word in block.0.chunks_exact_mut(4) {
            word.copy_from_slice(&pair.to_le_bytes());
        }
        // SAFETY: the block is 128-byte aligned and sized, in internal RAM.
        unsafe { DmaAlignedMut::new_unchecked(&mut block.0[..]) }.writeback();
        FILL_COLOR.store(u32::from(color), Ordering::Relaxed);
    }
    // The span of aligned bytes not yet queued: (start, length).
    let mut pending: Option<(*mut u8, usize)> = None;
    for y in y0..y1 {
        // SAFETY: inside the rectangle, per the caller's contract.
        let row = unsafe { base.add(y * stride + x0) };
        let start = row as usize;
        let end = start + (x1 - x0) * 2;
        let a = start.next_multiple_of(LINE);
        let b = end & !(LINE - 1);
        let (cpu_a, cpu_b) = if a < b { (a, b) } else { (end, end) };
        for (from, to) in [(start, cpu_a.min(end)), (cpu_b, end)] {
            // SAFETY: inside the row; these lines are not part of any span
            // the DMA owns.
            unsafe { core::slice::from_raw_parts_mut(from as *mut u16, (to - from) / 2) }.fill(color);
        }
        if a >= b {
            continue;
        }
        let (ptr, len) = (a as *mut u8, b - a);
        pending = match pending {
            // SAFETY: stays inside the picture.
            Some((p, n)) if unsafe { p.add(n) } == ptr => Some((p, n + len)),
            Some((p, n)) => {
                if !push_fill(&mut lease, p, n) {
                    return false;
                }
                Some((ptr, len))
            }
            None => Some((ptr, len)),
        };
    }
    if let Some((p, n)) = pending {
        if !push_fill(&mut lease, p, n) {
            return false;
        }
    }
    lease.run_blocking()
}

/// Queue a fill span, running full batches as needed.
fn push_fill(lease: &mut Lease, ptr: *mut u8, n: usize) -> bool {
    let mut done = 0;
    while done < n {
        let len = (n - done).min(MAX_DESC * CHUNK);
        // SAFETY: inside the span.
        let at = unsafe { ptr.add(done) };
        while !lease.push(at, None, len) {
            if !lease.run_blocking() {
                return false;
            }
        }
        done += len;
    }
    true
}
