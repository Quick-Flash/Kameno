/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Pictures, scaling and JPEG decoding with `platform-idf` (ESP-IDF build, branch crowpanel-idf)'s `gfx`
//! interface. Scaling runs on the PPA (`dma::srm_scale`) when it can and in
//! software otherwise; there is no JPEG engine yet.
//!
//! Differences from the ESP-IDF build:
//! - Software scaling is nearest neighbour (the PPA interpolates), in 1/16
//!   steps.
//! - JPEG decoding is `zune-jpeg` on the CPU: much slower than the hardware
//!   decoder, but it also reads progressive files.
//! - Blits clip to the destination instead of rejecting a picture that
//!   overhangs it.

use alloc::alloc::{Layout, alloc_zeroed, dealloc};

use zune_core::bytestream::ZCursor;
use zune_jpeg::JpegDecoder;

/// Allocation alignment: a PSRAM cache line, so DMA-style users stay happy.
const ALIGN: usize = 128;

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

/// Half-and-half mix of two RGB565 pixels.
#[inline]
fn half(a: u16, b: u16) -> u16 {
    ((a >> 1) & 0x7BEF) + ((b >> 1) & 0x7BEF)
}

/// Blend a foreground block at half opacity over the block at `x, y` of a
/// picture, in place, on the CPU. Black foreground pixels leave the picture
/// as it is.
///
/// # Safety
///
/// `pixels` must be the whole picture of `pic_w * pic_h` pixels and `fg`
/// describe live pixels, with no other access to either block during the
/// call.
pub unsafe fn blend_half_keyed_raw(pixels: *mut u16, pic_w: u32, pic_h: u32, x: u32, y: u32, fg: Foreground) -> bool {
    if x + fg.w > pic_w || y + fg.h > pic_h || fg.x + fg.w > fg.pic_w {
        return false;
    }
    if fg.w == 0 || fg.h == 0 {
        return true;
    }
    let fg_len = ((fg.h - 1) * fg.pic_w + fg.x + fg.w) as usize;
    // SAFETY: per the caller's contract the picture and the foreground
    // (rows `0..h` of `pic_w` pixels from `fg.pixels`) are live and distinct.
    let (dst, src) = unsafe {
        (
            core::slice::from_raw_parts_mut(pixels, (pic_w * pic_h) as usize),
            core::slice::from_raw_parts(fg.pixels, fg_len),
        )
    };
    for row in 0..fg.h {
        let d0 = ((y + row) * pic_w + x) as usize;
        let s0 = (row * fg.pic_w + fg.x) as usize;
        let (Some(d), Some(s)) = (dst.get_mut(d0..d0 + fg.w as usize), src.get(s0..s0 + fg.w as usize)) else {
            return false;
        };
        // Two pixels per word; a black foreground pixel keeps its half.
        let (mut d_pairs, mut s_pairs) = (d.chunks_exact_mut(2), s.chunks_exact(2));
        for (d, s) in (&mut d_pairs).zip(&mut s_pairs) {
            let fg = u32::from(s[0]) | u32::from(s[1]) << 16;
            if fg == 0 {
                continue;
            }
            let bg = u32::from(d[0]) | u32::from(d[1]) << 16;
            let keep = if s[0] == 0 { 0xffff } else { 0 } | if s[1] == 0 { 0xffff_0000 } else { 0 };
            let mixed = (((bg >> 1) & 0x7bef_7bef) + ((fg >> 1) & 0x7bef_7bef)) & !keep | bg & keep;
            d[0] = mixed as u16;
            d[1] = (mixed >> 16) as u16;
        }
        for (d, &s) in d_pairs.into_remainder().iter_mut().zip(s_pairs.remainder()) {
            if s != 0 {
                *d = half(*d, s);
            }
        }
    }
    true
}

/// Microseconds in cache write-back and in PPA operations since the last
/// call. Both are always zero here: there is no PPA, and the CPU draws
/// through the cache (esp-hal writes back at `commit`).
pub fn take_times() -> (u32, u32) {
    (0, 0)
}

/// Nothing to register in software; always ready.
pub fn init() -> bool {
    true
}

/// An owned, aligned PSRAM byte buffer.
pub struct PsramBuf {
    ptr: *mut u8,
    len: usize,
}

// SAFETY: uniquely owned heap memory.
unsafe impl Send for PsramBuf {}

impl PsramBuf {
    fn layout(len: usize) -> Option<Layout> {
        Layout::from_size_align(len.max(1), ALIGN).ok()
    }

    /// Plain PSRAM buffer, zeroed.
    pub fn new(len: usize) -> Option<Self> {
        let layout = Self::layout(len)?;
        // SAFETY: the layout has a non-zero size.
        let ptr = unsafe { alloc_zeroed(layout) };
        if ptr.is_null() { None } else { Some(Self { ptr, len }) }
    }

    /// Buffer for compressed JPEG data (same as `new` here).
    pub fn for_jpeg_input(len: usize) -> Option<Self> {
        Self::new(len)
    }

    /// Keep the buffer for the rest of the program.
    pub fn leak(self) -> &'static mut [u8] {
        let me = core::mem::ManuallyDrop::new(self);
        // SAFETY: never freed, uniquely owned from here on.
        unsafe { core::slice::from_raw_parts_mut(me.ptr, me.len) }
    }

    /// Aligned buffer for pictures that blits and copies read or write.
    pub fn for_dma(len: usize) -> Option<Self> {
        Self::new(len)
    }

    pub fn as_slice(&self) -> &[u8] {
        // SAFETY: owned allocation of `len` zero-initialized bytes.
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
        if let Some(layout) = Self::layout(self.len) {
            // SAFETY: allocated in `new` with this layout.
            unsafe { dealloc(self.ptr, layout) };
        }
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
    /// A blank `width x height` RGB565 picture.
    pub fn blank(width: u32, height: u32) -> Option<Self> {
        let buf = PsramBuf::for_dma((width as usize).checked_mul(height as usize)?.checked_mul(2)?)?;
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

    pub(crate) fn pixels(&self) -> &[u16] {
        // SAFETY: the buffer holds `pic_w * pic_h` aligned pixels.
        unsafe { core::slice::from_raw_parts(self.pixels_ptr(), (self.pic_w * self.pic_h) as usize) }
    }

    /// Draw `src` enlarged `factor` times, each pixel an exact square, as
    /// this picture, which must be exactly that size. By DMA; false if the
    /// DMA was busy or failed.
    pub async fn upscale_from(&mut self, src: &Image, factor: u32) -> bool {
        let (w, h, f) = (src.width as usize, src.height as usize, factor as usize);
        if f == 0 || self.pic_w as usize != w * f || self.pic_h as usize != h * f {
            return false;
        }
        let stride = self.pic_w as usize;
        let dst = self.pixels_mut().as_mut_ptr();
        // SAFETY: `self` is exclusively borrowed and exactly the enlarged
        // size; `src` is borrowed, so unchanged, until this returns.
        unsafe { crate::dma::integer_scale(dst, stride, 0, 0, src.pixels(), src.pic_w as usize, w, h, f) }.await
    }
}

/// Why a JPEG could not be shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JpegError {
    /// Not a JPEG `zune-jpeg` understands.
    Header(i32),
    /// Decoded picture would not fit in PSRAM.
    TooLarge { width: u32, height: u32 },
    Decode(i32),
}

/// Largest decoded picture accepted (~12 MP in RGB565).
const JPEG_MAX_PIXELS: u32 = 12_600_000;

/// Decode the first `len` bytes of a JPEG input buffer to RGB565: on the
/// JPEG engine when it takes the picture, else on the CPU.
pub fn decode_jpeg(input: &PsramBuf, len: usize) -> Result<Image, JpegError> {
    let data = input.as_slice().get(..len).ok_or(JpegError::Header(-1))?;
    match decode_jpeg_hardware(data) {
        Ok(image) => return Ok(image),
        // No memory for the picture, or over the size limit: the CPU needs
        // that memory and more, and has the same limit, so it would fail
        // too (after its decoder took the main stack to its limit).
        // No memory for the picture, or over the size limit: decode it
        // smaller, straight from the scan.
        Err(crate::jpeg::Error::Buffer | crate::jpeg::Error::Unsupported("too large")) => return decode_jpeg_scaled(data),
        Err(e) => log::info!("jpeg: decoding on the CPU ({e:?})"),
    }
    decode_jpeg_software(data)
}

/// The scaled decoder's tables, allocated once (about 7 KB, in PSRAM).
static SCALED: critical_section::Mutex<core::cell::Cell<Option<&'static mut scaled_jpeg::Decoder>>> =
    critical_section::Mutex::new(core::cell::Cell::new(None));

/// [`decode_jpeg`] for a picture too large to decode whole, on the CPU:
/// at the smallest size of 1/2, 1/4 or 1/8 that still covers the screen
/// (1024x600, either way up), or else that fits [`JPEG_MAX_PIXELS`].
/// Baseline JPEGs only (not progressive).
pub fn decode_jpeg_scaled(data: &[u8]) -> Result<Image, JpegError> {
    let info = scaled_jpeg::info(data).map_err(|_| JpegError::Header(-4))?;
    let too_large = JpegError::TooLarge { width: info.width, height: info.height };
    let pad = |v: u32| (v + 15) & !15;
    let fits = |s: u32| {
        let (w, h) = info.scaled(s);
        pad(w).saturating_mul(pad(h)) <= JPEG_MAX_PIXELS
    };
    let covers = |s: u32| {
        let (w, h) = info.scaled(s);
        w.max(h) >= 1024 && w.min(h) >= 600
    };
    let scale = [8, 4, 2]
        .into_iter()
        .find(|&s| fits(s) && covers(s))
        .or_else(|| [2, 4, 8].into_iter().find(|&s| fits(s)))
        .ok_or(too_large)?;
    let (w, h) = info.scaled(scale);
    let mut image = Image::blank(pad(w), pad(h)).ok_or(too_large)?;
    let decoder = critical_section::with(|cs| SCALED.borrow(cs).take()).unwrap_or_else(new_scaled_decoder);
    let start = crate::now_us();
    let stride = image.pic_w as usize;
    let result = decoder.decode(data, scale, image.pixels_mut(), stride);
    critical_section::with(|cs| SCALED.borrow(cs).set(Some(decoder)));
    match result {
        Ok(_) => {
            log::info!("jpeg: {}x{} decoded at 1/{} in {} ms", info.width, info.height, scale, (crate::now_us() - start) / 1000);
            image.width = w;
            image.height = h;
            Ok(image)
        }
        Err(scaled_jpeg::Error::Unsupported(why)) => {
            log::info!("jpeg: {}x{} not decoded smaller: {}", info.width, info.height, why);
            Err(too_large)
        }
        Err(_) => Err(JpegError::Decode(-3)),
    }
}

#[inline(never)]
fn new_scaled_decoder() -> &'static mut scaled_jpeg::Decoder {
    // SAFETY: all zeros is a valid `Decoder` (its docs); built in place, not on the stack.
    alloc::boxed::Box::leak(unsafe { alloc::boxed::Box::<scaled_jpeg::Decoder>::new_zeroed().assume_init() })
}

/// [`decode_jpeg`] on the JPEG engine.
pub fn decode_jpeg_hardware(data: &[u8]) -> Result<Image, crate::jpeg::Error> {
    let header = crate::jpeg::parse(data)?;
    let info = header.info();
    if info.padded_width.saturating_mul(info.padded_height) > JPEG_MAX_PIXELS {
        return Err(crate::jpeg::Error::Unsupported("too large"));
    }
    let mut image = Image::blank(info.padded_width, info.padded_height).ok_or(crate::jpeg::Error::Buffer)?;
    crate::jpeg::decode(data, &header, image.pixels_mut())?;
    image.width = info.width;
    image.height = info.height;
    Ok(image)
}

/// [`decode_jpeg`] on the CPU.
pub fn decode_jpeg_software(data: &[u8]) -> Result<Image, JpegError> {
    const MAX_PIXELS: u32 = JPEG_MAX_PIXELS;
    let mut decoder = JpegDecoder::new(ZCursor::new(data));
    decoder.decode_headers().map_err(|_| JpegError::Header(-1))?;
    let info = decoder.info().ok_or(JpegError::Header(-2))?;
    let (w, h) = (u32::from(info.width), u32::from(info.height));
    let (pic_w, pic_h) = ((w + 15) & !15, (h + 15) & !15);
    if w == 0 || h == 0 {
        return Err(JpegError::TooLarge { width: w, height: h });
    }
    if pic_w.saturating_mul(pic_h) > MAX_PIXELS {
        return decode_jpeg_scaled(data);
    }
    let too_large = JpegError::TooLarge { width: w, height: h };
    let mut image = Image::blank(pic_w, pic_h).ok_or(too_large)?;
    let rgb_len = decoder.output_buffer_size().ok_or(JpegError::Header(-3))?;
    if rgb_len != (w * h * 3) as usize {
        return Err(JpegError::Decode(-1));
    }
    let mut rgb = alloc::vec::Vec::new();
    rgb.try_reserve_exact(rgb_len).map_err(|_| too_large)?;
    rgb.resize(rgb_len, 0u8);
    decoder.decode_into(&mut rgb).map_err(|_| JpegError::Decode(-2))?;
    for (src, dst) in rgb.chunks_exact(w as usize * 3).zip(image.pixels_mut().chunks_exact_mut(pic_w as usize)) {
        for (px, out) in src.chunks_exact(3).zip(dst.iter_mut()) {
            if let [r, g, b] = *px {
                *out = (u16::from(r & 0xF8) << 8) | (u16::from(g & 0xFC) << 3) | u16::from(b >> 3);
            }
        }
    }
    Ok(image)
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
    pub(crate) fn clipped(self, image: &Image) -> Self {
        let x = self.x.min(image.width);
        let y = self.y.min(image.height);
        Region { x, y, width: self.width.min(image.width - x), height: self.height.min(image.height - y) }
    }
}

/// Scale `region` of `src` (turned `turns_cw` quarter turns clockwise, then
/// mirrored left-right if `mirror`) by `scale16 / 16` into the `dst_w x
/// dst_h` picture `dst`, top-left at `x, y`, clipped to it. Nearest
/// neighbour. False if nothing would be drawn.
#[allow(clippy::too_many_arguments)]
fn scale_into(
    src: &Image,
    region: Region,
    dst: &mut [u16],
    dst_w: u32,
    dst_h: u32,
    x: u32,
    y: u32,
    scale16: u32,
    turns_cw: u8,
    mirror: bool,
) -> bool {
    let region = region.clipped(src);
    let (rw, rh) = (region.width, region.height);
    let sideways = turns_cw % 2 == 1;
    let (uw, uh) = if sideways { (rh, rw) } else { (rw, rh) };
    let scale16 = scale16.max(1);
    let (ow, oh) = (uw * scale16 / 16, uh * scale16 / 16);
    if ow == 0 || oh == 0 || x >= dst_w || y >= dst_h {
        return false;
    }
    // The PPA reads the region's columns of each source row (a 2D block).
    {
        let first = (region.y * src.pic_w) as usize;
        let rows = &src.pixels()[first..first + (rh * src.pic_w) as usize];
        if crate::dma::srm_scale(rows, (src.pic_w, rh), (region.x, rw), dst, (dst_w, dst_h), x, y, scale16, turns_cw, mirror) {
            return true;
        }
    }
    scale_cpu(src, region, dst, dst_w, dst_h, x, y, scale16, turns_cw, mirror)
}

/// [`scale_into`], yielding to other tasks while the PPA runs.
#[allow(clippy::too_many_arguments)]
async fn scale_into_async(
    src: &Image,
    region: Region,
    dst: &mut [u16],
    dst_w: u32,
    dst_h: u32,
    x: u32,
    y: u32,
    scale16: u32,
    turns_cw: u8,
    mirror: bool,
) -> bool {
    let region = region.clipped(src);
    let (rw, rh) = (region.width, region.height);
    let sideways = turns_cw % 2 == 1;
    let (uw, uh) = if sideways { (rh, rw) } else { (rw, rh) };
    let scale16 = scale16.max(1);
    let (ow, oh) = (uw * scale16 / 16, uh * scale16 / 16);
    if ow == 0 || oh == 0 || x >= dst_w || y >= dst_h {
        return false;
    }
    // The PPA reads the region's columns of each source row (a 2D block).
    {
        let first = (region.y * src.pic_w) as usize;
        let rows = &src.pixels()[first..first + (rh * src.pic_w) as usize];
        if crate::dma::srm_scale_async(rows, (src.pic_w, rh), (region.x, rw), dst, (dst_w, dst_h), x, y, scale16, turns_cw, mirror).await {
            return true;
        }
    }
    scale_cpu(src, region, dst, dst_w, dst_h, x, y, scale16, turns_cw, mirror)
}

/// The software part of [`scale_into`]; `region` is clipped and `scale16` is
/// at least 1.
#[allow(clippy::too_many_arguments)]
fn scale_cpu(
    src: &Image,
    region: Region,
    dst: &mut [u16],
    dst_w: u32,
    dst_h: u32,
    x: u32,
    y: u32,
    scale16: u32,
    turns_cw: u8,
    mirror: bool,
) -> bool {
    let (rw, rh) = (region.width, region.height);
    let sideways = turns_cw % 2 == 1;
    let (uw, uh) = if sideways { (rh, rw) } else { (rw, rh) };
    let (ow, oh) = (uw * scale16 / 16, uh * scale16 / 16);
    let cols = ow.min(dst_w - x) as usize;
    let rows = oh.min(dst_h - y);
    // Source step per output pixel, 16.16 fixed point.
    let step = (16u32 << 16) / scale16;
    let pixels = src.pixels();
    let pic_w = src.pic_w as usize;
    let plain = turns_cw % 4 == 0 && !mirror;
    for oy in 0..rows {
        let v = ((oy.wrapping_mul(step)) >> 16).min(uh - 1);
        let d0 = ((y + oy) * dst_w + x) as usize;
        let Some(out) = dst.get_mut(d0..d0 + cols) else { return false };
        if plain {
            let s0 = (region.y + v) as usize * pic_w + region.x as usize;
            let Some(row) = pixels.get(s0..s0 + rw as usize) else { return false };
            if scale16 == 16 {
                if let Some(row) = row.get(..cols) {
                    out.copy_from_slice(row);
                }
            } else {
                for (ox, px) in out.iter_mut().enumerate() {
                    let u = ((ox as u32).wrapping_mul(step) >> 16).min(uw - 1);
                    *px = row.get(u as usize).copied().unwrap_or(0);
                }
            }
            continue;
        }
        for (ox, px) in out.iter_mut().enumerate() {
            let mut u = ((ox as u32).wrapping_mul(step) >> 16).min(uw - 1);
            if mirror {
                u = uw - 1 - u;
            }
            // Upright (u, v) back to the region's own (sx, sy).
            let (sx, sy) = match turns_cw % 4 {
                0 => (u, v),
                1 => (v, rh - 1 - u),
                2 => (rw - 1 - u, rh - 1 - v),
                _ => (rw - 1 - v, u),
            };
            let i = (region.y + sy) as usize * pic_w + (region.x + sx) as usize;
            *px = pixels.get(i).copied().unwrap_or(0);
        }
    }
    true
}

/// Scale `region` of `src` (clipped to its used area) by `scale` (rounded to
/// 1/16) into a `dst_w x dst_h` RGB565 picture at `dst`, turned `turns_cw`
/// quarter turns clockwise, top-left at `x, y`. Returns false if nothing
/// would be drawn.
///
/// # Safety
///
/// `dst` must point to a `dst_w * dst_h` RGB565 picture that nothing else
/// accesses during the call.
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
    turns_cw: u8,
) -> bool {
    // SAFETY: per the caller's contract.
    let dst = unsafe { core::slice::from_raw_parts_mut(dst, (dst_w * dst_h) as usize) };
    scale_into(src, region, dst, dst_w, dst_h, x, y, scale_16ths(scale), turns_cw, false)
}

/// [`blit_region_scaled_raw`], yielding to other tasks while the PPA runs.
///
/// # Safety
///
/// As [`blit_region_scaled_raw`], until the future completes or is dropped.
#[allow(clippy::too_many_arguments)]
pub(crate) async unsafe fn blit_region_scaled_raw_async(
    src: &Image,
    region: Region,
    dst: *mut u16,
    dst_w: u32,
    dst_h: u32,
    x: u32,
    y: u32,
    scale: f32,
    turns_cw: u8,
) -> bool {
    // SAFETY: per the caller's contract.
    let dst = unsafe { core::slice::from_raw_parts_mut(dst, (dst_w * dst_h) as usize) };
    scale_into_async(src, region, dst, dst_w, dst_h, x, y, scale_16ths(scale), turns_cw, false).await
}

pub(crate) fn scale_16ths(scale: f32) -> u32 {
    (scale * 16.0 + 0.5) as u32
}

/// Scale `src` to fit inside the `dst_w x dst_h` picture at `dst`, centered.
///
/// # Safety
///
/// As [`blit_region_scaled_raw`].
pub unsafe fn blit_fit_raw(src: &Image, dst: *mut u16, dst_w: u32, dst_h: u32) -> bool {
    // SAFETY: per the caller's contract.
    unsafe { blit_fit_turned_raw(src, dst, dst_w, dst_h, 0, false) }
}

/// [`blit_fit_raw`], turned `turns_cw` quarter turns clockwise and then
/// mirrored if `mirror` (a photo's EXIF orientation).
///
/// # Safety
///
/// As [`blit_region_scaled_raw`].
pub(crate) unsafe fn blit_fit_turned_raw(src: &Image, dst: *mut u16, dst_w: u32, dst_h: u32, turns_cw: u8, mirror: bool) -> bool {
    let sideways = turns_cw % 2 == 1;
    let (w, h) = if sideways { (src.height, src.width) } else { (src.width, src.height) };
    if w == 0 || h == 0 {
        return false;
    }
    let fit = (dst_w as f32 / w as f32).min(dst_h as f32 / h as f32);
    // Scale factors step in 1/16ths (as on the PPA); round down so the
    // result never overruns the destination.
    let scale16 = ((fit * 16.0) as u32).max(1);
    let (ow, oh) = (w * scale16 / 16, h * scale16 / 16);
    // SAFETY: per the caller's contract.
    let dst = unsafe { core::slice::from_raw_parts_mut(dst, (dst_w * dst_h) as usize) };
    scale_into(
        src,
        Region::whole(src),
        dst,
        dst_w,
        dst_h,
        dst_w.saturating_sub(ow) / 2,
        dst_h.saturating_sub(oh) / 2,
        scale16,
        turns_cw % 4,
        mirror,
    )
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
        let mut out = Image::blank(width, height)?;
        // SAFETY: `out` is a fresh `width x height` picture nothing else
        // touches.
        if !unsafe { blit_fit_turned_raw(self, out.pixels_mut().as_mut_ptr(), width, height, turns_cw, mirror) } {
            return None;
        }
        Some(out)
    }
}
