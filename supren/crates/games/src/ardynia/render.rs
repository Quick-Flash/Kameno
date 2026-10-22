/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Ardynia 128×64 monochrome framebuffer and rendering primitives —
//! verbatim port of `src/drawBitmap.cpp`, `src/renderer.cpp`,
//! `src/renderer.h`, plus `blit_to_rows` for output to the display.
//!
//! The Arduboy display is 128×64 monochrome, page-addressed (8 vertical
//! pixels per byte, LSB = top pixel). This framebuffer mirrors that
//! layout exactly. All drawing goes through `Renderer`, which tracks a
//! `translate_x`/`translate_y` offset applied to every call (for room
//! transitions and HUD placement).
//!
//! The core workhorse is `draw_bitmap` — a faithful port of the
//! original's combined Sprites/Ardbitmap rendering function with support
//! for plus-mask (interlaced image+mask), separate external mask, invert
//! and xor draw modes, and horizontal/vertical mirroring.
//!
//! ardynia:src/drawBitmap.cpp ardynia:src/renderer.cpp

use super::entity::{MIRROR_HORIZONTAL, MIRROR_VERTICAL, MirrorMode};
use super::strings::{FONT_TILES, FONT_TILES_LOWER_MASK, FONT_TILES_UPPER_MASK};
use supren_no_panic::no_panic;

// ── Constants ────────────────────────────────────────────────────────

/// Native Arduboy display dimensions.
pub const FB_W: usize = 128;
pub const FB_H: usize = 64;
const FB_PAGES: usize = FB_H / 8;
pub const FB_SIZE: usize = FB_W * FB_PAGES;

// ── DrawMode ─────────────────────────────────────────────────────────

/// ardynia:src/drawBitmap.h:7 enum DrawMode
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum DrawMode {
    Normal = 0,
    Invert = 1,
    Xor = 2,
}

// ── Framebuffer ──────────────────────────────────────────────────────

/// 128×64 monochrome framebuffer in Arduboy page-addressed format.
/// `buf[x + page * 128]`, page = y / 8, LSB = top pixel of the page.
pub struct Framebuffer {
    pub buf: [u8; FB_SIZE],
}

impl Default for Framebuffer {
    #[no_panic]
    fn default() -> Self {
        Self { buf: [0; FB_SIZE] }
    }
}

impl Framebuffer {
    #[no_panic]
    pub fn clear(&mut self) {
        self.buf.fill(0);
    }

    /// Fill entire buffer with a color (0 = black, 1 = white).
    #[no_panic]
    pub fn fill(&mut self, color: u8) {
        self.buf.fill(if color != 0 { 0xFF } else { 0x00 });
    }

    /// Set a single pixel.
    #[inline]
    #[no_panic]
    pub fn set_pixel(&mut self, x: i16, y: i16, color: u8) {
        if x < 0 || x >= FB_W as i16 || y < 0 || y >= FB_H as i16 {
            return;
        }
        let xu = x as usize;
        let yu = y as usize;
        let page = yu / 8;
        let bit = yu % 8;
        let idx = xu + page * FB_W;
        if color != 0 {
            self.buf[idx] |= 1 << bit;
        } else {
            self.buf[idx] &= !(1 << bit);
        }
    }

    /// Get a single pixel. Returns 0 or 1.
    #[inline]
    #[no_panic]
    pub fn get_pixel(&self, x: i16, y: i16) -> u8 {
        if x < 0 || x >= FB_W as i16 || y < 0 || y >= FB_H as i16 {
            return 0;
        }
        let xu = x as usize;
        let yu = y as usize;
        let page = yu / 8;
        let bit = yu % 8;
        let idx = xu + page * FB_W;
        (self.buf[idx] >> bit) & 1
    }

    /// ardynia:src/renderer.cpp:4 Renderer::fillRect
    /// Arduboy's fillRect — sets all pixels in the given rect.
    #[no_panic]
    pub fn fill_rect(&mut self, x: i16, y: i16, w: u8, h: u8, color: u8) {
        // Clip to the screen, then touch each page once with a row mask
        // instead of setting `w * h` pixels one at a time.
        let (x, y) = (i32::from(x), i32::from(y));
        let x0 = x.max(0);
        let x1 = (x + i32::from(w)).min(FB_W as i32);
        let y0 = y.max(0);
        let y1 = (y + i32::from(h)).min(FB_H as i32);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let (pages, _) = self.buf.as_chunks_mut::<FB_W>();
        for (page, column) in pages.iter_mut().enumerate() {
            let top = page as i32 * 8;
            let (lo, hi) = (y0.max(top) - top, y1.min(top + 8) - top);
            if lo >= hi {
                continue;
            }
            // Bits `lo..hi` of the page byte.
            let mask = ((0xFFu16 >> (8 - (hi - lo))) << lo) as u8;
            let Some(cells) = column.get_mut(x0 as usize..x1 as usize) else {
                continue;
            };
            if color != 0 {
                cells.iter_mut().for_each(|c| *c |= mask);
            } else {
                cells.iter_mut().for_each(|c| *c &= !mask);
            }
        }
    }

    /// ardynia:src/renderer.cpp:8 Renderer::drawRect
    /// Arduboy's drawRect — draws the outline of a rect.
    #[no_panic]
    pub fn draw_rect(&mut self, x: i16, y: i16, w: u8, h: u8, color: u8) {
        let w = w as i16;
        let h = h as i16;
        for dx in 0..w {
            self.set_pixel(x + dx, y, color);
            self.set_pixel(x + dx, y + h - 1, color);
        }
        for dy in 0..h {
            self.set_pixel(x, y + dy, color);
            self.set_pixel(x + w - 1, y + dy, color);
        }
    }

    /// The core bitmap drawing function — a faithful port of
    /// `drawBitmap.cpp`'s `drawBitmap()`.
    ///
    /// Supports:
    /// - **Overwrite** (mask=None): every pixel is set
    /// - **External mask** (mask=Some(ptr)): mask bytes control transparency
    /// - **Plus mask** (plus_mask=true): mask is interleaved after image data
    /// - **Invert** draw mode: `data = ~data & mask`
    /// - **Xor** draw mode: XOR onto existing buffer contents
    /// - **Horizontal** and **vertical** mirroring
    ///
    /// ardynia:src/drawBitmap.cpp:16 drawBitmap
    #[allow(clippy::too_many_arguments)]
    #[no_panic]
    pub fn draw_bitmap(
        &mut self,
        x: i16,
        y: i8,
        bitmap: &[u8],
        mask: Option<&[u8]>,
        plus_mask: bool,
        frame: u8,
        mirror: MirrorMode,
        draw_mode: DrawMode,
        mask_frame: u8,
    ) {
        if bitmap.is_empty() {
            return;
        }

        let w = bitmap.first().copied().unwrap_or(0) as usize;
        let h = bitmap.get(1).copied().unwrap_or(0) as usize;
        let bitmap = bitmap.get(2..).unwrap_or_default(); // skip header

        // Off-screen early-out.
        let xi = x as i32;
        let yi = y as i32;
        if xi + w as i32 <= 0
            || xi > (FB_W as i32 - 1)
            || yi + h as i32 <= 0
            || yi > (FB_H as i32 - 1)
        {
            return;
        }

        let mask_frame_resolved = if mask_frame == 255 { frame } else { 0 };

        let frame_offset = w * h.div_ceil(8);

        // Compute mask data pointer offset into bitmap (for plus_mask) or
        // into the separate mask array.
        let (bmp_data, mask_data): (&[u8], Option<&[u8]>) = if plus_mask {
            // Plus-mask: frame, mask, frame, mask interleaved.
            // Each frame takes frame_offset bytes for image + frame_offset for mask.
            let pair_offset = frame_offset * 2;
            let bmp_start = frame as usize * pair_offset;
            let mask_start = bmp_start + frame_offset;
            // Bail if the frame index exceeds the sprite data (the
            // original silently reads neighbouring PROGMEM here).
            if mask_start + frame_offset > bitmap.len() {
                return;
            }
            (
                bitmap.get(bmp_start..).unwrap_or_default(),
                bitmap.get(mask_start..),
            )
        } else {
            let bmp_start = frame as usize * frame_offset;
            if bmp_start + frame_offset > bitmap.len() {
                return;
            }
            // Mirrors the plus_mask branch's bail-out above: every current
            // caller passes mask_frame: 0 (making mask_frame_resolved
            // always 0, always in range), but the slice start isn't
            // actually bounds-checked against the mask's real length — an
            // out-of-range start here would panic and crash the whole
            // device under panic = "immediate-abort". `.get()` degrades to
            // "no mask" instead of panicking if that ever changes.
            let mask_data = mask.and_then(|m| m.get(mask_frame_resolved as usize * frame_offset..));
            (bitmap.get(bmp_start..).unwrap_or_default(), mask_data)
        };

        // y offset within the page.
        let y_abs = (y as i32).unsigned_abs() as usize;
        let mut y_offset = y_abs % 8;
        let mut s_row = y as i32 / 8;

        if y < 0 && y_offset > 0 {
            s_row -= 1;
            y_offset = 8 - y_offset;
        }

        // x clipping.
        let x_offset: usize = if x < 0 { (-x) as usize } else { 0 };
        let rendered_width: usize = if x as i32 + w as i32 > FB_W as i32 - 1 {
            (FB_W as i32 - x as i32) as usize - x_offset
        } else {
            w - x_offset
        };

        // y clipping (top).
        let start_h: usize = if s_row < -1 {
            ((-s_row) - 1) as usize
        } else {
            0
        };

        let mut loop_h = h.div_ceil(8);

        if s_row + loop_h as i32 > (FB_H / 8) as i32 {
            loop_h = ((FB_H / 8) as i32 - s_row) as usize;
        }

        loop_h -= start_h;
        s_row += start_h as i32;

        let mut ofs = (s_row * FB_W as i32 + x as i32 + x_offset as i32) as usize;

        let mut bofs: isize = (start_h * w + x_offset) as isize;
        let mut mask_ofs: isize = bofs;

        // Horizontal mirror: start from the right side.
        if mirror & MIRROR_HORIZONTAL != 0 {
            bofs += rendered_width as isize - 1;
            mask_ofs += rendered_width as isize - 1;
            if x < 0 {
                bofs -= (w - rendered_width) as isize;
                mask_ofs -= (w - rendered_width) as isize;
            } else {
                bofs += (w - rendered_width) as isize;
                mask_ofs += (w - rendered_width) as isize;
            }
        }

        // Vertical mirror: start from the bottom page.
        if mirror & MIRROR_VERTICAL != 0 {
            bofs += (loop_h as isize - 1) * w as isize;
            mask_ofs += (loop_h as isize - 1) * w as isize;
            if y < 0 {
                bofs -= start_h as isize * w as isize;
                mask_ofs -= start_h as isize * w as isize;
            }
        }

        let mul_amt: u16 = 1 << y_offset;

        for _a in 0..loop_h {
            for _i_col in 0..rendered_width {
                let mut data = bmp_data.get(bofs as usize).copied().unwrap_or(0);
                let mut mdata: u16 = match mask_data {
                    Some(mask) => mask.get(mask_ofs as usize).copied().unwrap_or(0) as u16,
                    None => 0xFF,
                };

                if draw_mode != DrawMode::Normal {
                    data = !data & mdata as u8;
                }

                // Vertical mirror: reverse bits.
                if mirror & MIRROR_VERTICAL != 0 {
                    data = reverse_bits(data);
                    mdata = reverse_bits(mdata as u8) as u16;
                }

                let bitmap_data: u16 = data as u16 * mul_amt;
                let mask_data_shifted: u16 = !(mdata * mul_amt);

                if draw_mode == DrawMode::Xor {
                    if s_row >= 0 && ofs < FB_SIZE {
                        self.buf[ofs] ^= bitmap_data as u8;
                    }
                    if y_offset != 0 && s_row < 7 {
                        let next = ofs + FB_W;
                        if next < FB_SIZE {
                            self.buf[next] ^= (bitmap_data >> 8) as u8;
                        }
                    }
                } else {
                    if s_row >= 0 && ofs < FB_SIZE {
                        self.buf[ofs] &= mask_data_shifted as u8;
                        self.buf[ofs] |= bitmap_data as u8;
                    }
                    if y_offset != 0 && s_row < 7 {
                        let next = ofs + FB_W;
                        if next < FB_SIZE {
                            self.buf[next] &= (mask_data_shifted >> 8) as u8;
                            self.buf[next] |= (bitmap_data >> 8) as u8;
                        }
                    }
                }

                ofs += 1;

                if mirror & MIRROR_HORIZONTAL != 0 {
                    bofs -= 1;
                    mask_ofs -= 1;
                } else {
                    bofs += 1;
                    mask_ofs += 1;
                }
            }

            s_row += 1;

            if mirror & MIRROR_HORIZONTAL != 0 {
                bofs += (w + rendered_width) as isize;
                mask_ofs += (w + rendered_width) as isize;
            } else {
                bofs += (w - rendered_width) as isize;
                mask_ofs += (w - rendered_width) as isize;
            }

            if mirror & MIRROR_VERTICAL != 0 {
                bofs -= 2 * w as isize;
                mask_ofs -= 2 * w as isize;
            }

            ofs += FB_W - rendered_width;
        }
    }

    /// ardynia:src/renderer.cpp:20 Renderer::drawString
    /// Custom font drawing — each byte in the string selects a glyph via
    /// `ch >> 1` as the frame index, with `ch & 1` choosing upper/lower
    /// mask (half-height glyphs, 4px offset). Terminated by 0xFF.
    #[no_panic]
    pub fn draw_string(&mut self, mut x: i16, y: i16, str_data: &[u8]) {
        for &ch in str_data {
            if ch == 0xFF {
                break;
            }
            let frame = ch >> 1;
            let offset: i8 = if ch & 1 != 0 { -4 } else { 0 };
            let mask: &[u8] = if offset != 0 {
                &FONT_TILES_LOWER_MASK
            } else {
                &FONT_TILES_UPPER_MASK
            };

            self.draw_bitmap(
                x,
                (y as i8).wrapping_add(offset),
                &FONT_TILES,
                Some(mask),
                false,
                frame,
                0,
                DrawMode::Invert,
                0,
            );

            x += 5;
        }
    }
}

/// Reverse the bits of a byte (for vertical mirroring).
/// ardynia:src/drawBitmap.cpp:144-151
#[inline]
#[no_panic]
fn reverse_bits(mut b: u8) -> u8 {
    b = (b & 0xF0) >> 4 | (b & 0x0F) << 4;
    b = (b & 0xCC) >> 2 | (b & 0x33) << 2;
    b = (b & 0xAA) >> 1 | (b & 0x55) << 1;
    b
}

// ── Renderer (with translate) ────────────────────────────────────────

/// Thin wrapper around `Framebuffer` that adds `translate_x`/`translate_y`
/// offset, matching the original's `Renderer` class.
///
/// ardynia:src/renderer.h ardynia:src/renderer.cpp
#[derive(Default)]
pub struct Renderer {
    pub fb: Framebuffer,
    pub translate_x: i16,
    pub translate_y: i8,
}

impl Renderer {
    #[no_panic]
    pub fn clear(&mut self) {
        self.fb.clear();
        self.translate_x = 0;
        self.translate_y = 0;
    }

    /// ardynia:src/renderer.cpp:4
    #[no_panic]
    pub fn fill_rect(&mut self, x: i16, y: i16, w: u8, h: u8, color: u8) {
        self.fb.fill_rect(
            x + self.translate_x,
            y + self.translate_y as i16,
            w,
            h,
            color,
        );
    }

    /// ardynia:src/renderer.cpp:8
    #[no_panic]
    pub fn draw_rect(&mut self, x: i16, y: i16, w: u8, h: u8, color: u8) {
        self.fb.draw_rect(
            x + self.translate_x,
            y + self.translate_y as i16,
            w,
            h,
            color,
        );
    }

    /// ardynia:src/renderer.cpp:12 drawOverwrite
    #[no_panic]
    pub fn draw_overwrite(
        &mut self,
        x: i16,
        y: i16,
        bitmap: &[u8],
        frame: u8,
        mirror: MirrorMode,
        draw_mode: DrawMode,
    ) {
        self.fb.draw_bitmap(
            x + self.translate_x,
            (y + self.translate_y as i16) as i8,
            bitmap,
            None,
            false,
            frame,
            mirror,
            draw_mode,
            255,
        );
    }

    /// ardynia:src/renderer.cpp:16 drawPlusMask
    #[no_panic]
    pub fn draw_plus_mask(
        &mut self,
        x: i16,
        y: i16,
        bitmap: &[u8],
        frame: u8,
        mirror: MirrorMode,
        draw_mode: DrawMode,
    ) {
        self.fb.draw_bitmap(
            x + self.translate_x,
            (y + self.translate_y as i16) as i8,
            bitmap,
            None,
            true,
            frame,
            mirror,
            draw_mode,
            255,
        );
    }

    /// ardynia:src/renderer.cpp:20 drawString
    #[no_panic]
    pub fn draw_string(&mut self, x: i16, y: i16, str_data: &[u8]) {
        self.fb
            .draw_string(x + self.translate_x, y + self.translate_y as i16, str_data);
    }

    /// Blit the monochrome framebuffer into `rows` at a given scale and
    /// origin, suitable for `GamesHost::draw_raw`.
    ///
    /// `fg`/`bg` are big-endian RGB444 pixel values for on/off.
    #[no_panic]
    pub fn blit_to_rows(
        &self,
        rows: &mut [supren_render::PixelRow],
        origin_x: i32,
        origin_y: i32,
        scale: i32,
        fg: [u8; 2],
        bg: [u8; 2],
    ) {
        crate::plugin::blit_mono_rows(rows, &self.fb.buf, FB_W, origin_x, origin_y, scale, fg, bg);
    }
}

/// Resolved geometry for fitting the 128×64 canvas into the display.
#[derive(Clone, Copy)]
pub struct FitGeometry {
    pub origin_x: i32,
    pub origin_y: i32,
    pub blit_origin_x: i32,
    pub scale: i32,
    pub scaled_w: i32,
    pub scaled_h: i32,
}

/// Compute the geometry for fitting 128×64 into the given display size.
/// Uses 2× scale (256×128), cropping horizontally if needed.
#[no_panic]
pub fn fit_geometry(display_w: i32, display_h: i32) -> FitGeometry {
    let native_w = FB_W as i32;
    let native_h = FB_H as i32;
    let fit_scale: i32 = 2;

    let crop_x = ((native_w * fit_scale - display_w) / (2 * fit_scale)).max(0);
    let scaled_w = (native_w - 2 * crop_x) * fit_scale;
    let scaled_h = native_h * fit_scale;
    let origin_x = (display_w - scaled_w) / 2;
    let origin_y = (display_h - scaled_h) / 2;

    FitGeometry {
        origin_x,
        origin_y,
        blit_origin_x: origin_x - crop_x * fit_scale,
        scale: fit_scale,
        scaled_w,
        scaled_h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framebuffer_clear_is_all_zero() {
        let fb = Framebuffer::default();
        assert!(fb.buf.iter().all(|&b| b == 0));
    }

    #[test]
    fn set_get_pixel_round_trips() {
        let mut fb = Framebuffer::default();
        fb.set_pixel(10, 20, 1);
        assert_eq!(fb.get_pixel(10, 20), 1);
        assert_eq!(fb.get_pixel(11, 20), 0);
        fb.set_pixel(10, 20, 0);
        assert_eq!(fb.get_pixel(10, 20), 0);
    }

    #[test]
    fn pixel_oob_is_safe() {
        let mut fb = Framebuffer::default();
        fb.set_pixel(-1, 0, 1);
        fb.set_pixel(0, -1, 1);
        fb.set_pixel(FB_W as i16, 0, 1);
        fb.set_pixel(0, FB_H as i16, 1);
        assert_eq!(fb.get_pixel(-1, 0), 0);
        assert_eq!(fb.get_pixel(FB_W as i16, 0), 0);
    }

    #[test]
    fn fill_rect_matches_the_per_pixel_fill() {
        let mut seed = 99_u32;
        let mut next = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed >> 8
        };
        for _ in 0..3000 {
            let (x, y) = ((next() % 200) as i16 - 40, (next() % 120) as i16 - 30);
            let (w, h, color) = ((next() % 60) as u8, (next() % 50) as u8, (next() % 2) as u8);
            let mut want = Framebuffer::default();
            want.buf.iter_mut().for_each(|b| *b = next() as u8);
            let mut got = Framebuffer { buf: want.buf };
            for dy in 0..i16::from(h) {
                for dx in 0..i16::from(w) {
                    want.set_pixel(x + dx, y + dy, color);
                }
            }
            got.fill_rect(x, y, w, h, color);
            assert!(
                got.buf == want.buf,
                "rect {w}x{h} at ({x}, {y}) color {color}"
            );
        }
    }

    #[test]
    fn fill_rect_sets_pixels() {
        let mut fb = Framebuffer::default();
        fb.fill_rect(5, 5, 3, 2, 1);
        assert_eq!(fb.get_pixel(5, 5), 1);
        assert_eq!(fb.get_pixel(6, 5), 1);
        assert_eq!(fb.get_pixel(7, 5), 1);
        assert_eq!(fb.get_pixel(5, 6), 1);
        assert_eq!(fb.get_pixel(8, 5), 0); // past width
        assert_eq!(fb.get_pixel(5, 7), 0); // past height
    }

    #[test]
    fn draw_rect_outline() {
        let mut fb = Framebuffer::default();
        fb.draw_rect(10, 10, 4, 3, 1);
        // Top edge
        assert_eq!(fb.get_pixel(10, 10), 1);
        assert_eq!(fb.get_pixel(13, 10), 1);
        // Bottom edge
        assert_eq!(fb.get_pixel(10, 12), 1);
        assert_eq!(fb.get_pixel(13, 12), 1);
        // Interior should be empty
        assert_eq!(fb.get_pixel(11, 11), 0);
        assert_eq!(fb.get_pixel(12, 11), 0);
    }

    #[test]
    fn draw_bitmap_overwrite_basic() {
        let mut fb = Framebuffer::default();
        // 2×2 pixel bitmap: 0b11 in column 0, 0b10 in column 1.
        let bmp: [u8; 4] = [2, 2, 0b11, 0b10];
        fb.draw_bitmap(0, 0, &bmp, None, false, 0, 0, DrawMode::Normal, 255);
        assert_eq!(fb.get_pixel(0, 0), 1);
        assert_eq!(fb.get_pixel(0, 1), 1);
        assert_eq!(fb.get_pixel(1, 0), 0);
        assert_eq!(fb.get_pixel(1, 1), 1);
    }

    #[test]
    fn draw_bitmap_horizontal_mirror() {
        let mut fb = Framebuffer::default();
        // 2×2 bitmap: col0 = 0b01, col1 = 0b10
        let bmp: [u8; 4] = [2, 2, 0b01, 0b10];
        fb.draw_bitmap(
            0,
            0,
            &bmp,
            None,
            false,
            0,
            MIRROR_HORIZONTAL,
            DrawMode::Normal,
            255,
        );
        // Columns should be swapped.
        assert_eq!(fb.get_pixel(0, 0), 0); // was col1 = 0b10
        assert_eq!(fb.get_pixel(0, 1), 1);
        assert_eq!(fb.get_pixel(1, 0), 1); // was col0 = 0b01
        assert_eq!(fb.get_pixel(1, 1), 0);
    }

    #[test]
    fn draw_bitmap_invert_mode() {
        let mut fb = Framebuffer::default();
        fb.fill(1); // all white
        // 2×8 bitmap, all 0xFF (white), no mask → invert turns it to
        // ~0xFF & 0xFF = 0.
        let bmp: [u8; 4] = [2, 8, 0xFF, 0xFF];
        fb.draw_bitmap(0, 0, &bmp, None, false, 0, 0, DrawMode::Invert, 255);
        assert_eq!(fb.get_pixel(0, 0), 0);
        assert_eq!(fb.get_pixel(1, 0), 0);
    }

    #[test]
    fn renderer_translate_applies() {
        let mut r = Renderer::default();
        r.translate_x = 10;
        r.translate_y = 5;
        r.fill_rect(0, 0, 1, 1, 1);
        assert_eq!(r.fb.get_pixel(10, 5), 1);
        assert_eq!(r.fb.get_pixel(0, 0), 0);
    }

    #[test]
    fn fit_geometry_240x320() {
        let geo = fit_geometry(240, 320);
        // 128×2 = 256 > 240, so crop_x = (256-240)/(2*2) = 4
        // scaled_w = (128-8)*2 = 240
        assert_eq!(geo.scaled_w, 240);
        assert_eq!(geo.scaled_h, 128);
        assert_eq!(geo.origin_x, 0);
        assert_eq!(geo.origin_y, (320 - 128) / 2);
    }

    #[test]
    fn reverse_bits_known_values() {
        assert_eq!(reverse_bits(0b10000000), 0b00000001);
        assert_eq!(reverse_bits(0b11110000), 0b00001111);
        assert_eq!(reverse_bits(0xFF), 0xFF);
        assert_eq!(reverse_bits(0x00), 0x00);
    }

    #[test]
    fn blit_to_rows_basic() {
        let mut r = Renderer::default();
        r.fb.set_pixel(0, 0, 1);
        let mut rows = [[[0x12u8; 3]; (supren_render::STRIP_WIDTH) / 2]; 4];
        let fg = [0x0F, 0xFF];
        let bg = [0x00, 0x00];
        r.blit_to_rows(&mut rows, 0, 0, 1, fg, bg);
        assert_eq!(supren_render::raw_pixels::read_color_bytes(&rows[0], 0), fg);
        assert_eq!(supren_render::raw_pixels::read_color_bytes(&rows[0], 1), bg);
        assert_eq!(supren_render::raw_pixels::read_color_bytes(&rows[1], 0), bg);
        // Right of the 128-wide image stays untouched.
        assert_eq!(rows[0][64], [0x12; 3]);
    }
}
