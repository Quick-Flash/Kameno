/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// Pixels of [`ROWS`]: 8 rows of a 640-pixel picture.
const ROWS_PIXELS: usize = 5120;

#[repr(C, align(128))]
struct Rows([u16; ROWS_PIXELS]);

/// Rows of an integer scale, widened by the CPU and copied out by the DMA.
/// Only touched while holding the engine's [`Lease`]. In the RAM the boot
/// loader ran from (left after `session`'s region): internal, so the CPU
/// widens without reading PSRAM, and needs no zeroing.
#[unsafe(link_section = ".dram2_uninit")]
static mut ROWS: core::mem::MaybeUninit<Rows> = core::mem::MaybeUninit::uninit();

/// Enlarges rows twice into `out` as they are drawn, each pixel an exact
/// square, from RGB555 to RGB565. The CPU widens a few rows in internal RAM and the DMA writes them
/// out while the caller draws the next ones. Without the DMA (busy, as when
/// two of these run at once), the CPU writes them.
pub struct Doubler<'a> {
    // Before `out`: dropping it stops the DMA.
    lease: Option<Lease>,
    out: &'a mut [u16],
    /// Nothing of `out` is in the cache.
    is_clean: bool,
}

impl<'a> Doubler<'a> {
    /// `out` takes the enlarged rows in order.
    pub fn new(out: &'a mut [u16]) -> Self {
        let lease = if dma_range(out.as_ptr() as usize, out.len() * 2) { Lease::try_acquire() } else { None };
        // All at once, as each time takes long. Rows that are not whole cache lines do it themselves.
        let is_clean = (out.as_ptr() as usize | out.len() * 2).is_multiple_of(LINE);
        if lease.is_some() && is_clean {
            // SAFETY: the range is whole cache lines, and all of it is about to be overwritten, but for rows left
            // out, which `finish` said were not only in the cache.
            unsafe { DmaAlignedRef::new_unchecked(&*out) }.invalidate();
        }
        Self { lease, out, is_clean }
    }

    /// Convert and enlarge the next rows (see [`double_line`]), `width` pixels
    /// each and `stride` apart: at most [`ROWS_PIXELS`] once enlarged, or the
    /// CPU writes them.
    pub fn push(&mut self, src: &[Pixels], width: usize, stride: usize) {
        let size = if stride == 0 { 0 } else { src.len() * 8 / stride * width * 4 };
        self.write(size, |out| double(out, src, width, stride));
    }

    /// The same for rows that are as wide as those of `out` already: each is only written twice. All rows of `src` have
    /// `width` pixels.
    pub fn push_wide(&mut self, src: &[u16], width: usize) {
        self.write(src.len() * 2, |out| {
            for (row, rows) in src.chunks_exact(width.max(1)).zip(out.chunks_exact_mut(width.max(1) * 2)) {
                let (first, second) = rows.split_at_mut(width);
                let pairs = first.as_chunks_mut().0.iter_mut().zip(second.as_chunks_mut().0);
                for ((first, second), &pixels) in pairs.zip(row.as_chunks().0) {
                    let pixels = two_in_565(pixels);
                    (*first, *second) = (pixels, pixels);
                }
            }
        });
    }

    fn write(&mut self, size: usize, make: impl Fn(&mut [u16])) {
        self.wait();
        if size == 0 || self.out.len() < size {
            return;
        }
        let (out, rest) = core::mem::take(&mut self.out).split_at_mut(size);
        self.out = rest;
        if size <= ROWS_PIXELS && let Some(lease) = self.lease.as_mut() {
            // SAFETY: the lease is held and its last batch is done, so
            // nothing else uses `ROWS`; any bit pattern is a valid pixel.
            let rows = unsafe { core::slice::from_raw_parts_mut((&raw mut ROWS).cast::<u16>(), size) };
            make(rows);
            let (to, from) = (out.as_mut_ptr().cast::<u8>(), rows.as_ptr().cast::<u8>());
            let queued = if self.is_clean && (to as usize | size * 2).is_multiple_of(LINE) {
                lease.add(to, Some(from), size * 2)
            } else {
                // SAFETY: `out` stays borrowed by `self`'s lifetime, and is not
                // touched again; `rows` holds as many bytes, elsewhere.
                unsafe { copy::queue_copy(lease, to, from, size * 2) }
            };
            if queued && lease.start() {
                return;
            }
            self.lease = None;
        }
        make(out);
    }

    /// Leaves out this many of the enlarged pixels, which stay as they are.
    pub fn skip(&mut self, size: usize) {
        self.out = core::mem::take(&mut self.out).get_mut(size..).unwrap_or(&mut []);
    }

    /// Ends it. Whether the DMA wrote all rows, so that none are only in the cache.
    pub fn finish(mut self) -> bool {
        self.wait();
        self.lease.is_some()
    }

    /// Until the DMA has written the rows pushed last.
    fn wait(&mut self) {
        let Some(lease) = self.lease.as_mut() else { return };
        let start = crate::now_us();
        while !lease.done() && crate::now_us().wrapping_sub(start) < TIMEOUT_US {
            core::hint::spin_loop();
        }
        let ok = lease.done();
        lease.finish();
        if !ok {
            count(DMA_FAIL);
            self.lease = None;
        }
    }
}

impl Drop for Doubler<'_> {
    fn drop(&mut self) {
        self.wait();
    }
}

/// Two pixels from RGB555 to RGB565.
fn two_in_565([left, right]: [u16; 2]) -> [u16; 2] {
    let two = u32::from(left) | u32::from(right) << 16;
    let out = (two & 0x001F_001F) << 11 | (two & 0x03E0_03E0) << 1 | two >> 4 & 0x0020_0020 | two >> 10 & 0x001F_001F;
    [out as u16, (out >> 16) as u16]
}

/// `src`'s rows of `width` pixels (a multiple of 8), converted and enlarged
/// into `out`, which is 16-byte aligned.
#[esp_hal::ram]
fn double(out: &mut [u16], src: &[Pixels], width: usize, stride: usize) {
    // SAFETY: eight pixels are a valid `Pixels`.
    let (_, out, _) = unsafe { out.align_to_mut::<Pixels>() };
    for (line, rows) in src.chunks_exact(stride / 8).zip(out.chunks_exact_mut(width / 2)) {
        double_line(rows, &line[..width / 8]);
    }
}

/// Scale the `width x height` RGB565 picture at `src` (`src_stride` pixels
/// per row) by a whole `factor` into the picture at `dst` (`dst_stride`
/// pixels per row) with its top-left at `x, y`: each pixel an exact square.
/// The CPU widens rows into internal RAM and the DMA writes each one out
/// `factor` times, so the PSRAM destination is written once and never read
/// (a CPU store into PSRAM first reads the cache line). False if the DMA
/// was busy or failed; then any part may have been drawn.
///
/// # Safety
///
/// Both pictures are valid, the scaled picture lies inside `dst`, nothing
/// else touches `dst`'s rectangle until the future completes, and `src`
/// stays unchanged until then.
#[allow(clippy::too_many_arguments)]
pub(crate) async unsafe fn integer_scale(
    dst: *mut u16, dst_stride: usize, x: usize, y: usize, src: &[u16], src_stride: usize, width: usize, height: usize,
    factor: usize,
) -> bool {
    let row = width * factor;
    if factor == 0 || row == 0 || row > ROWS_PIXELS || !dma_range(dst as usize, dst_stride * 2 * (y + height * factor)) {
        return false;
    }
    let Some(mut lease) = Lease::acquire() else { return false };
    // SAFETY: the lease is held, so no other call uses `ROWS`; any bit
    // pattern is a valid `Rows`.
    let rows = unsafe { (*(&raw mut ROWS)).assume_init_mut() };
    let per_batch = ROWS_PIXELS / row;
    let mut sy = 0;
    while sy < height {
        let batch = per_batch.min(height - sy);
        for (i, out) in rows.0.chunks_exact_mut(row).take(batch).enumerate() {
            let first = (sy + i) * src_stride;
            let Some(line) = src.get(first..first + width) else { return false };
            for (block, &pixel) in out.chunks_exact_mut(factor).zip(line) {
                block.fill(pixel);
            }
        }
        for i in 0..batch {
            let from = rows.0.as_ptr().wrapping_add(i * row).cast::<u8>();
            for copy in 0..factor {
                let dy = y + (sy + i) * factor + copy;
                // SAFETY: inside `dst` (caller); `ROWS` and `dst` are distinct.
                let to = unsafe { dst.add(dy * dst_stride + x) }.cast::<u8>();
                // SAFETY: as above; a full batch runs and frees the queue.
                while !unsafe { copy::queue_copy(&mut lease, to, from, row * 2) } {
                    if !lease.run().await {
                        return false;
                    }
                }
            }
        }
        if !lease.run().await {
            return false;
        }
        sy += batch;
    }
    true
}
