/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ESP32-P4 PPA (pixel-processing accelerator) helpers
//! (`components/supren_shim/supren_gfx.c`).

use core::sync::atomic::{AtomicBool, Ordering};

unsafe extern "C" {
    fn supren_gfx_init() -> i32;
    fn supren_gfx_fill_rgb565(
        buf: *mut u16,
        buf_bytes: u32,
        pic_w: u32,
        pic_h: u32,
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        color: u16,
    ) -> i32;
    fn supren_gfx_blend_half_keyed_rgb565(
        buf: *mut u16,
        buf_bytes: u32,
        pic_w: u32,
        pic_h: u32,
        x: u32,
        y: u32,
        fg: *const u16,
        fg_pic_w: u32,
        fg_x: u32,
        fg_w: u32,
        fg_h: u32,
    ) -> i32;
}

/// Where a foreground block comes from: a `pic_w`-wide RGB565 picture
/// (black transparent), its `w x h` block at column `x`.
#[derive(Clone, Copy)]
pub struct Foreground {
    pub pixels: *const u16,
    pub pic_w: u32,
    pub x: u32,
    pub w: u32,
    pub h: u32,
}

/// Blend a foreground block at half opacity over the block at `x, y` of a
/// picture, in place, on the PPA.
///
/// # Safety
///
/// `pixels` must be the whole cache-line-aligned picture of `pic_w * pic_h`
/// pixels and `fg` describe live pixels, with no other access to either
/// block during the call.
pub unsafe fn blend_half_keyed_raw(pixels: *mut u16, pic_w: u32, pic_h: u32, x: u32, y: u32, fg: Foreground) -> bool {
    if !READY.load(Ordering::Acquire) || x + fg.w > pic_w || y + fg.h > pic_h || fg.x + fg.w > fg.pic_w {
        return false;
    }
    // SAFETY: per the caller's contract; the shim blocks until done.
    unsafe {
        supren_gfx_blend_half_keyed_rgb565(pixels, pic_w * pic_h * 2, pic_w, pic_h, x, y, fg.pixels, fg.pic_w, fg.x, fg.w, fg.h) == 0
    }
}

static READY: AtomicBool = AtomicBool::new(false);

unsafe extern "C" {
    fn supren_gfx_take_times(sync_us: *mut u32, ppa_us: *mut u32);
}

/// Microseconds in cache write-back and in PPA operations since the last
/// call (both reset).
pub fn take_times() -> (u32, u32) {
    let (mut sync, mut ppa) = (0, 0);
    // SAFETY: two valid out-pointers.
    unsafe { supren_gfx_take_times(&mut sync, &mut ppa) };
    (sync, ppa)
}

/// Register the PPA clients. Without it, fills fall back to the CPU.
pub fn init() -> bool {
    // SAFETY: plain driver call.
    let ok = unsafe { supren_gfx_init() } == 0;
    READY.store(ok, Ordering::Release);
    ok
}

/// Hardware-fill a block of an RGB565 picture. Returns false (and does
/// nothing) if the PPA is unavailable or rejected the request.
///
/// # Safety
///
/// `pixels` must be the whole cache-line-aligned picture of `pic_w * pic_h`
/// pixels, with no other reference into it during the call.
pub(crate) unsafe fn fill(
    pixels: &mut [u16],
    pic_w: u32,
    pic_h: u32,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    color: u16,
) -> bool {
    if !READY.load(Ordering::Acquire) {
        return false;
    }
    let bytes = (pixels.len() * 2) as u32;
    // SAFETY: per the caller's contract; the shim blocks until done.
    unsafe { supren_gfx_fill_rgb565(pixels.as_mut_ptr(), bytes, pic_w, pic_h, x, y, w, h, color) == 0 }
}

#[repr(C)]
pub(crate) struct Blit {
    pub src: *const u16,
    pub src_pic_w: u32,
    pub src_pic_h: u32,
    pub src_x: u32,
    pub src_y: u32,
    pub src_w: u32,
    pub src_h: u32,
    pub dst: *mut u16,
    pub dst_bytes: u32,
    pub dst_pic_w: u32,
    pub dst_pic_h: u32,
    pub dst_x: u32,
    pub dst_y: u32,
    pub scale_x: f32,
    pub scale_y: f32,
    /// Quarter turns counter-clockwise, then mirror left-right (non-zero).
    pub turns_ccw: u32,
    pub mirror_x: u32,
}

unsafe extern "C" {
    pub(crate) fn supren_gfx_blit_scaled_rgb565(blit: *const Blit) -> i32;
    fn supren_psram_alloc(size: u32, align: u32) -> *mut u8;
    fn supren_psram_free(ptr: *mut u8);
    fn supren_jpeg_alloc(size: u32, output: u32, allocated: *mut u32) -> *mut u8;
    fn supren_jpeg_info(data: *const u8, len: u32, width: *mut u32, height: *mut u32) -> i32;
    fn supren_jpeg_decode_rgb565(data: *const u8, len: u32, out: *mut u16, out_bytes: u32, written: *mut u32)
    -> i32;
}

/// An owned, cache-line-aligned PSRAM byte buffer.
pub struct PsramBuf {
    ptr: *mut u8,
    len: usize,
}

// SAFETY: uniquely owned heap memory.
unsafe impl Send for PsramBuf {}

impl PsramBuf {
    /// Plain PSRAM buffer, zeroed.
    pub fn new(len: usize) -> Option<Self> {
        // SAFETY: plain allocator call.
        let ptr = unsafe { supren_psram_alloc(len as u32, 128) };
        if ptr.is_null() {
            return None;
        }
        // SAFETY: freshly allocated, `len` bytes.
        unsafe { core::ptr::write_bytes(ptr, 0, len) };
        Some(Self { ptr, len })
    }

    /// Buffer the JPEG engine can read compressed data from.
    pub fn for_jpeg_input(len: usize) -> Option<Self> {
        Self::jpeg(len, false)
    }

    fn jpeg(len: usize, output: bool) -> Option<Self> {
        let mut got = 0u32;
        // SAFETY: valid out-pointer.
        let ptr = unsafe { supren_jpeg_alloc(len as u32, u32::from(output), &mut got) };
        if ptr.is_null() || (got as usize) < len {
            if !ptr.is_null() {
                // SAFETY: allocated above.
                unsafe { supren_psram_free(ptr) };
            }
            return None;
        }
        Some(Self { ptr, len: got as usize })
    }

    /// Keep the buffer for the rest of the program.
    pub fn leak(self) -> &'static mut [u8] {
        let me = core::mem::ManuallyDrop::new(self);
        // SAFETY: never freed, uniquely owned from here on.
        unsafe { core::slice::from_raw_parts_mut(me.ptr, me.len) }
    }

    /// DMA-capable PSRAM buffer the PPA can read or write.
    pub fn for_dma(len: usize) -> Option<Self> {
        Self::jpeg(len, true)
    }

    pub fn as_slice(&self) -> &[u8] {
        // SAFETY: owned allocation of `len` initialized-or-zeroed bytes
        // (JPEG buffers are only read after being written).
        unsafe { core::slice::from_raw_parts(self.ptr, self.len) }
    }

    /// The buffer as little-endian 32-bit words; a final partial word is
    /// left out.
    #[inline]
    pub fn as_words(&self) -> &[u32] {
        // SAFETY: the allocation is 128-byte aligned (see `new`), u32 has no
        // invalid bit patterns, and the view stays within `len` bytes.
        unsafe { core::slice::from_raw_parts(self.ptr.cast::<u32>(), self.len / 4) }
    }

    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        // SAFETY: as above, uniquely borrowed.
        unsafe { core::slice::from_raw_parts_mut(self.ptr, self.len) }
    }
}

impl Drop for PsramBuf {
    fn drop(&mut self) {
        // SAFETY: allocated by this module's allocators.
        unsafe { supren_psram_free(self.ptr) };
    }
}

/// A decoded RGB565 picture in PSRAM. The buffer is `pic_w x pic_h`
/// (rounded up to the JPEG block size); the picture is the top-left
/// `width x height`.
pub struct Image {
    buf: PsramBuf,
    pub pic_w: u32,
    pub pic_h: u32,
    pub width: u32,
    pub height: u32,
}

impl Image {
    /// A blank `width x height` RGB565 picture (DMA-capable PSRAM).
    pub fn blank(width: u32, height: u32) -> Option<Self> {
        let buf = PsramBuf::for_dma((width * height * 2) as usize)?;
        Some(Image { buf, pic_w: width, pic_h: height, width, height })
    }

    /// The picture's pixels, row-major `pic_w` per row.
    pub fn pixels_mut(&mut self) -> &mut [u16] {
        let len = (self.pic_w * self.pic_h) as usize;
        // SAFETY: the buffer holds at least `pic_w * pic_h` pixels and is
        // 128-byte aligned.
        unsafe { core::slice::from_raw_parts_mut(self.buf.ptr.cast::<u16>(), len) }
    }

    /// The pixels as words, two pixels each (the left one in the low half).
    pub fn pixel_pairs_mut(&mut self) -> &mut [u32] {
        let len = (self.pic_w * self.pic_h / 2) as usize;
        // SAFETY: as for `pixels_mut`; the buffer is 128-byte aligned, so
        // word aligned, and u32 has no invalid bit patterns.
        unsafe { core::slice::from_raw_parts_mut(self.buf.ptr.cast::<u32>(), len) }
    }

    /// Raw pixels (`pic_w * pic_h`), for copies that outlive a borrow; the
    /// caller must keep the image alive and unmodified meanwhile.
    pub fn pixels_ptr_raw(&self) -> *const u16 {
        self.pixels_ptr()
    }

    pub(crate) fn pixels_ptr(&self) -> *const u16 {
        self.buf.ptr.cast()
    }
}

/// Why a JPEG could not be shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JpegError {
    /// Not a baseline JPEG the hardware understands (progressive JPEGs are
    /// not supported by the P4 decoder).
    Header(i32),
    /// Decoded picture would not fit in PSRAM.
    TooLarge { width: u32, height: u32 },
    Decode(i32),
}

/// Decode `data` (the first `len` bytes of a JPEG input buffer) with the
/// hardware decoder.
pub fn decode_jpeg(input: &PsramBuf, len: usize) -> Result<Image, JpegError> {
    /// Largest decoded picture accepted (~12 MP in RGB565).
    const MAX_PIXELS: u32 = 12_600_000;
    let data = input.as_slice().get(..len).ok_or(JpegError::Header(-1))?;
    let (mut w, mut h) = (0u32, 0u32);
    // SAFETY: valid buffers and out-pointers.
    let err = unsafe { supren_jpeg_info(data.as_ptr(), data.len() as u32, &mut w, &mut h) };
    if err != 0 {
        return Err(JpegError::Header(err));
    }
    let (pic_w, pic_h) = ((w + 15) & !15, (h + 15) & !15);
    if w == 0 || h == 0 || pic_w.saturating_mul(pic_h) > MAX_PIXELS {
        return Err(JpegError::TooLarge { width: w, height: h });
    }
    let mut out = PsramBuf::jpeg((pic_w * pic_h * 2) as usize, true).ok_or(JpegError::TooLarge { width: w, height: h })?;
    let mut written = 0u32;
    // SAFETY: input and output buffers are valid for the given lengths.
    let err = unsafe {
        supren_jpeg_decode_rgb565(
            data.as_ptr(),
            data.len() as u32,
            out.as_mut_slice().as_mut_ptr().cast(),
            out.len as u32,
            &mut written,
        )
    };
    if err != 0 {
        return Err(JpegError::Decode(err));
    }
    Ok(Image { buf: out, pic_w, pic_h, width: w, height: h })
}

/// A rectangle of an [`Image`]'s used area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Region {
    pub fn whole(image: &Image) -> Self {
        Region { x: 0, y: 0, width: image.width, height: image.height }
    }

    /// This region clipped to `image`'s used area.
    fn clipped(self, image: &Image) -> Self {
        let x = self.x.min(image.width);
        let y = self.y.min(image.height);
        Region { x, y, width: self.width.min(image.width - x), height: self.height.min(image.height - y) }
    }
}

/// Scale `region` of `src` (clipped to its used area) by `scale` into a
/// `dst_w x dst_h` RGB565 picture at `dst`, top-left at `x, y`. Returns false
/// if the PPA rejected it.
///
/// # Safety
///
/// `dst` must point to a cache-line-aligned `dst_w * dst_h` RGB565 picture
/// that nothing else accesses during the call.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn blit_region_scaled_raw(
    src: &Image,
    region: Region,
    dst: *mut u16,
    dst_w: u32,
    dst_h: u32,
    x: u32,
    y: u32,
    scale: f32,
) -> bool {
    let region = region.clipped(src);
    let blit = Blit {
        src: src.pixels_ptr(),
        src_pic_w: src.pic_w,
        src_pic_h: src.pic_h,
        src_x: region.x,
        src_y: region.y,
        src_w: region.width,
        src_h: region.height,
        dst,
        dst_bytes: dst_w * dst_h * 2,
        dst_pic_w: dst_w,
        dst_pic_h: dst_h,
        dst_x: x,
        dst_y: y,
        scale_x: scale,
        scale_y: scale,
        turns_ccw: 0,
        mirror_x: 0,
    };
    // SAFETY: per the caller's contract; `src` is a valid picture.
    unsafe { supren_gfx_blit_scaled_rgb565(&blit) == 0 }
}

pub(crate) unsafe fn blit_fit_raw(src: &Image, dst: *mut u16, dst_w: u32, dst_h: u32) -> bool {
    // SAFETY: per the caller's contract.
    unsafe { blit_fit_turned_raw(src, dst, dst_w, dst_h, 0, false) }
}

/// [`blit_fit_raw`], turned `turns_cw` quarter turns clockwise and then
/// mirrored if `mirror` (a photo's EXIF orientation).
///
/// # Safety
///
/// As [`blit_fit_raw`].
pub(crate) unsafe fn blit_fit_turned_raw(src: &Image, dst: *mut u16, dst_w: u32, dst_h: u32, turns_cw: u8, mirror: bool) -> bool {
    let sideways = turns_cw % 2 == 1;
    let (w, h) = if sideways { (src.height, src.width) } else { (src.width, src.height) };
    let fit = (dst_w as f32 / w as f32).min(dst_h as f32 / h as f32);
    // The PPA steps scale factors in 1/16ths; round down so the result never
    // overruns the destination.
    let scale = ((fit * 16.0) as u32).max(1) as f32 / 16.0;
    let (ow, oh) = ((w as f32 * scale) as u32, (h as f32 * scale) as u32);
    let blit = Blit {
        src: src.pixels_ptr(),
        src_pic_w: src.pic_w,
        src_pic_h: src.pic_h,
        src_x: 0,
        src_y: 0,
        src_w: src.width,
        src_h: src.height,
        dst,
        dst_bytes: dst_w * dst_h * 2,
        dst_pic_w: dst_w,
        dst_pic_h: dst_h,
        dst_x: dst_w.saturating_sub(ow) / 2,
        dst_y: dst_h.saturating_sub(oh) / 2,
        scale_x: scale,
        scale_y: scale,
        // Clockwise quarter turns are counter-clockwise ones the other way.
        turns_ccw: u32::from((4 - turns_cw % 4) % 4),
        mirror_x: u32::from(mirror),
    };
    // SAFETY: per the caller's contract; `src` is a valid picture.
    unsafe { supren_gfx_blit_scaled_rgb565(&blit) == 0 }
}

impl Image {
    /// A new `width x height` picture scaled to fit from `self` on black,
    /// e.g. a photo pre-scaled once to screen size so each frame is a 1:1
    /// copy instead of a full resample.
    pub fn fitted(&self, width: u32, height: u32) -> Option<Image> {
        self.fitted_turned(width, height, 0, false)
    }

    /// [`Image::fitted`] turned upright: `turns_cw` quarter turns clockwise,
    /// then mirrored if `mirror` (a photo's EXIF orientation).
    pub fn fitted_turned(&self, width: u32, height: u32, turns_cw: u8, mirror: bool) -> Option<Image> {
        // DMA-capable, as the PPA writes it.
        let mut buf = PsramBuf::jpeg((width * height * 2) as usize, true)?;
        buf.as_mut_slice().fill(0);
        let dst = buf.ptr.cast::<u16>();
        // SAFETY: `buf` is a fresh aligned DMA-capable picture of that
        // size; the black fill is written back by the blit's cache sync.
        if !unsafe { blit_fit_turned_raw(self, dst, width, height, turns_cw, mirror) } {
            return None;
        }
        Some(Image { buf, pic_w: width, pic_h: height, width, height })
    }
}
