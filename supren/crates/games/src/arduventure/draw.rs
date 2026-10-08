/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Monochrome 128×64 framebuffer and Arduboy-compatible sprite drawing.
//!
//! The Arduboy stores its framebuffer as 128 columns × 8 "pages" (rows of 8
//! pixels), where each byte is a vertical column of 8 pixels with LSB at top.
//! All sprite data uses this same column-major 1bpp format.
//!
//! Drawing modes (matching Arduboy2/Sprites library):
//! - **Overwrite**: sprite=1 → pixel on, sprite=0 → pixel off
//! - **SelfMasked**: sprite=1 → pixel on, sprite=0 → unchanged (sprite is its own mask)
//! - **PlusMask**: interleaved sprite+mask bytes; mask=1 means "write this pixel"
//! - **Erase**: sprite=1 → pixel off, sprite=0 → unchanged (cuts holes)

/// Framebuffer width in pixels. Unchanged from the original Arduboy —
/// only height was extended (see FB_H).
use supren_no_panic::no_panic;
pub const FB_W: usize = 128;
/// Framebuffer height in pixels. Real Arduboy hardware was 64; extended
/// here to show more of the world above/below the player during
/// gameplay. Must stay a multiple of 8 (page-addressed format — see the
/// module doc comment). Non-gameplay screens (menus, battle, etc.) still
/// only draw into the original top 64 rows; the rest stays blank there.
pub const FB_H: usize = 96;
/// Number of vertical pages (8 pixels each).
const FB_PAGES: usize = FB_H / 8;
/// Total framebuffer size in bytes.
pub const FB_SIZE: usize = FB_W * FB_PAGES;

/// A 128×64 monochrome framebuffer matching the Arduboy's memory layout.
///
/// Layout: `buf[x + page * 128]` where `page = y / 8`. Each byte holds 8
/// vertical pixels in a column, LSB = top pixel of that 8-row page.
pub struct Framebuffer {
    pub buf: [u8; FB_SIZE],
}

impl Framebuffer {
    #[no_panic]
    pub const fn new() -> Self {
        Self { buf: [0; FB_SIZE] }
    }

    /// Fill entire screen: 0 = black (all off), 1 = white (all on).
    #[no_panic]
    pub fn fill(&mut self, color: u8) {
        let val = if color != 0 { 0xFF } else { 0x00 };
        self.buf.fill(val);
    }

    /// Set a single pixel. `color`: 0 = off, nonzero = on.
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

    /// Draw a sprite using "overwrite" mode.
    ///
    /// Sprite data: `[width, height, frame0_col0_page0, frame0_col0_page1, ...]`
    /// where width and height are the first 2 bytes, followed by column-major
    /// page data for each frame.
    ///
    /// For tile data (like `tileSheet`) that has no width/height header, use
    /// [`draw_overwrite_wh`] instead.
    #[no_panic]
    pub fn draw_overwrite(&mut self, x: i16, y: i16, sprite_data: &[u8], frame: u8) {
        let w = sprite_data[0] as usize;
        let h = sprite_data[1] as usize;
        let pages = h.div_ceil(8);
        let frame_size = w * pages;
        let offset = 2 + frame as usize * frame_size;
        self.blit_overwrite(
            x,
            y,
            w,
            h,
            sprite_data
                .get(offset..offset + frame_size)
                .unwrap_or_default(),
        );
    }

    /// Draw with explicit width/height (for headerless data like tile sheets).
    #[no_panic]
    pub fn draw_overwrite_wh(&mut self, x: i16, y: i16, w: usize, h: usize, frame_data: &[u8]) {
        self.blit_overwrite(x, y, w, h, frame_data);
    }

    /// Draw a sprite using "self-masked" mode: sprite=1 → pixel on,
    /// sprite=0 → unchanged.
    #[no_panic]
    pub fn draw_self_masked(&mut self, x: i16, y: i16, sprite_data: &[u8], frame: u8) {
        let w = sprite_data[0] as usize;
        let h = sprite_data[1] as usize;
        let pages = h.div_ceil(8);
        let frame_size = w * pages;
        let offset = 2 + frame as usize * frame_size;
        self.blit_self_masked(
            x,
            y,
            w,
            h,
            sprite_data
                .get(offset..offset + frame_size)
                .unwrap_or_default(),
        );
    }

    /// Draw self-masked with explicit width/height (for headerless data like font).
    #[no_panic]
    pub fn draw_self_masked_wh(&mut self, x: i16, y: i16, w: usize, h: usize, frame_data: &[u8]) {
        self.blit_self_masked(x, y, w, h, frame_data);
    }

    /// Draw erase with explicit width/height (for headerless data like font).
    #[no_panic]
    pub fn draw_erase_wh(&mut self, x: i16, y: i16, w: usize, h: usize, frame_data: &[u8]) {
        self.blit_erase(x, y, w, h, frame_data);
    }

    /// Draw a 5×8 font glyph from the FONT array.
    /// `color`: true = white (self-masked), false = erase.
    #[no_panic]
    pub fn draw_font_glyph(&mut self, x: i16, y: i16, font: &[u8], glyph: u8, color: bool) {
        let offset = glyph as usize * 5;
        if offset + 5 > font.len() {
            return;
        }
        let data = &font[offset..offset + 5];
        if color {
            self.blit_self_masked(x, y, 5, 8, data);
        } else {
            self.blit_erase(x, y, 5, 8, data);
        }
    }

    /// Draw a sprite using "plus_mask" mode: interleaved sprite+mask bytes.
    ///
    /// Data layout per column per page: [sprite_byte, mask_byte].
    /// mask=1 means "write this pixel from sprite", mask=0 means "leave unchanged".
    #[no_panic]
    pub fn draw_plus_mask(&mut self, x: i16, y: i16, sprite_data: &[u8], frame: u8) {
        let w = sprite_data[0] as usize;
        let h = sprite_data[1] as usize;
        let pages = h.div_ceil(8);
        let frame_size = w * pages * 2; // 2 bytes per column per page (sprite + mask)
        let offset = 2 + frame as usize * frame_size;
        self.blit_plus_mask(
            x,
            y,
            w,
            h,
            sprite_data
                .get(offset..offset + frame_size)
                .unwrap_or_default(),
        );
    }

    /// Draw a sprite using "erase" mode: sprite=1 → pixel OFF,
    /// sprite=0 → unchanged.
    #[no_panic]
    pub fn draw_erase(&mut self, x: i16, y: i16, sprite_data: &[u8], frame: u8) {
        let w = sprite_data[0] as usize;
        let h = sprite_data[1] as usize;
        let pages = h.div_ceil(8);
        let frame_size = w * pages;
        let offset = 2 + frame as usize * frame_size;
        self.blit_erase(
            x,
            y,
            w,
            h,
            sprite_data
                .get(offset..offset + frame_size)
                .unwrap_or_default(),
        );
    }

    // ── Internal blitters ───────────────────────────────────────────────

    /// Applies one sprite byte (8 vertical pixels) to column `sx` with its top
    /// pixel at row `ys`: `clear` bits are turned off, then `set` bits on.
    /// Rows outside the framebuffer are dropped. The byte straddles two pages
    /// unless `ys` is a multiple of 8, so this is one or two byte updates
    /// instead of eight per-pixel ones.
    #[inline(always)]
    #[no_panic]
    fn blit_byte(&mut self, sx: usize, ys: i16, clear: u8, set: u8) {
        let (pages, _) = self.buf.as_chunks_mut::<FB_W>();
        let first = ys >> 3;
        let shift = (ys & 7) as u32;
        let clear = u16::from(clear) << shift;
        let set = u16::from(set) << shift;
        for (page, clear, set) in [
            (first, clear as u8, set as u8),
            (first.wrapping_add(1), (clear >> 8) as u8, (set >> 8) as u8),
        ] {
            if let Some(column) = usize::try_from(page).ok().and_then(|p| pages.get_mut(p)) {
                // `sx < FB_W` was checked by the caller; the mask is a no-op
                // that lets the compiler drop the bounds check.
                let cell = &mut column[sx % FB_W];
                *cell = (*cell & !clear) | set;
            }
        }
    }

    /// Walks a `w`×`h` column-major sprite. `bits(col, page)` returns the
    /// `(clear, set)` masks for that sprite byte; bits beyond the sprite's
    /// height in its last page are never touched.
    #[inline(always)]
    #[no_panic]
    fn blit(
        &mut self,
        x: i16,
        y: i16,
        w: usize,
        h: usize,
        bits: impl Fn(usize, usize) -> (u8, u8),
    ) {
        let pages = h.div_ceil(8);
        let tail = match h % 8 {
            0 => 0xFF,
            rows => (1u8 << rows) - 1,
        };
        for col in 0..w {
            let sx = x + col as i16;
            if sx < 0 || sx >= FB_W as i16 {
                continue;
            }
            for page in 0..pages {
                let valid = if page + 1 == pages { tail } else { 0xFF };
                let (clear, set) = bits(col, page);
                self.blit_byte(
                    sx as usize,
                    y + (page * 8) as i16,
                    clear & valid,
                    set & valid,
                );
            }
        }
    }

    #[no_panic]
    fn blit_overwrite(&mut self, x: i16, y: i16, w: usize, h: usize, data: &[u8]) {
        self.blit(x, y, w, h, |col, page| {
            (0xFF, data.get(col + page * w).copied().unwrap_or(0))
        });
    }

    #[no_panic]
    fn blit_self_masked(&mut self, x: i16, y: i16, w: usize, h: usize, data: &[u8]) {
        self.blit(x, y, w, h, |col, page| {
            (0, data.get(col + page * w).copied().unwrap_or(0))
        });
    }

    #[no_panic]
    fn blit_plus_mask(&mut self, x: i16, y: i16, w: usize, h: usize, data: &[u8]) {
        self.blit(x, y, w, h, |col, page| {
            let at = (col + page * w) * 2;
            let sprite = data.get(at).copied().unwrap_or(0);
            let mask = data.get(at + 1).copied().unwrap_or(0);
            (mask, sprite & mask)
        });
    }

    #[no_panic]
    fn blit_erase(&mut self, x: i16, y: i16, w: usize, h: usize, data: &[u8]) {
        self.blit(x, y, w, h, |col, page| {
            (data.get(col + page * w).copied().unwrap_or(0), 0)
        });
    }
}

impl Default for Framebuffer {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy)]
    enum Mode {
        Overwrite,
        SelfMasked,
        PlusMask,
        Erase,
    }

    /// The original per-pixel blitter, kept as the reference for the byte-wise one.
    fn reference_blit(
        fb: &mut Framebuffer,
        mode: Mode,
        x: i16,
        y: i16,
        w: usize,
        h: usize,
        data: &[u8],
    ) {
        let pages = h.div_ceil(8);
        for col in 0..w {
            let sx = x + col as i16;
            if sx < 0 || sx >= FB_W as i16 {
                continue;
            }
            for page in 0..pages {
                let (sprite, mask) = match mode {
                    Mode::PlusMask => {
                        let at = (col + page * w) * 2;
                        (
                            data.get(at).copied().unwrap_or(0),
                            data.get(at + 1).copied().unwrap_or(0),
                        )
                    }
                    _ => (data.get(col + page * w).copied().unwrap_or(0), 0),
                };
                let rows = if page == pages - 1 && h % 8 != 0 {
                    h % 8
                } else {
                    8
                };
                for bit in 0..rows {
                    let sy = y + (page * 8 + bit) as i16;
                    let on = (sprite >> bit) & 1;
                    match mode {
                        Mode::Overwrite => fb.set_pixel(sx, sy, on),
                        Mode::SelfMasked if on != 0 => fb.set_pixel(sx, sy, 1),
                        Mode::Erase if on != 0 => fb.set_pixel(sx, sy, 0),
                        Mode::PlusMask if (mask >> bit) & 1 != 0 => fb.set_pixel(sx, sy, on),
                        _ => {}
                    }
                }
            }
        }
    }

    #[test]
    fn bytewise_blits_match_the_per_pixel_reference() {
        let mut seed = 0x1234_5678_u32;
        let mut next = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed >> 8
        };
        for round in 0..4000 {
            let w = (next() % 20) as usize;
            let h = (next() % 30) as usize;
            let x = (next() % 180) as i16 - 30;
            let y = (next() % 150) as i16 - 30;
            let len = (w * h.div_ceil(8) * 2).saturating_sub((next() % 3) as usize);
            let mut data = [0u8; 160];
            data.iter_mut().for_each(|b| *b = next() as u8);
            let data = &data[..len];
            let mut background = [0u8; FB_SIZE];
            background.iter_mut().for_each(|b| *b = next() as u8);
            for mode in [
                Mode::Overwrite,
                Mode::SelfMasked,
                Mode::PlusMask,
                Mode::Erase,
            ] {
                let mut want = Framebuffer::new();
                want.buf.copy_from_slice(&background);
                reference_blit(&mut want, mode, x, y, w, h, data);
                let mut got = Framebuffer::new();
                got.buf.copy_from_slice(&background);
                match mode {
                    Mode::Overwrite => got.blit_overwrite(x, y, w, h, data),
                    Mode::SelfMasked => got.blit_self_masked(x, y, w, h, data),
                    Mode::PlusMask => got.blit_plus_mask(x, y, w, h, data),
                    Mode::Erase => got.blit_erase(x, y, w, h, data),
                }
                assert!(got.buf == want.buf, "round {round}: {w}x{h} at ({x}, {y})");
            }
        }
    }

    #[test]
    fn test_fill_black() {
        let mut fb = Framebuffer::new();
        fb.fill(0);
        assert!(fb.buf.iter().all(|&b| b == 0));
    }

    #[test]
    fn test_fill_white() {
        let mut fb = Framebuffer::new();
        fb.fill(1);
        assert!(fb.buf.iter().all(|&b| b == 0xFF));
    }

    #[test]
    fn test_set_get_pixel() {
        let mut fb = Framebuffer::new();
        assert_eq!(fb.get_pixel(10, 20), 0);
        fb.set_pixel(10, 20, 1);
        assert_eq!(fb.get_pixel(10, 20), 1);
        fb.set_pixel(10, 20, 0);
        assert_eq!(fb.get_pixel(10, 20), 0);
    }

    #[test]
    fn test_pixel_out_of_bounds() {
        let mut fb = Framebuffer::new();
        // Should not panic
        fb.set_pixel(-1, 0, 1);
        fb.set_pixel(0, -1, 1);
        fb.set_pixel(FB_W as i16, 0, 1);
        fb.set_pixel(0, FB_H as i16, 1);
        assert_eq!(fb.get_pixel(-1, 0), 0);
        assert_eq!(fb.get_pixel(FB_W as i16, 0), 0);
    }

    #[test]
    fn test_draw_overwrite_small() {
        let mut fb = Framebuffer::new();
        fb.fill(0);
        // 2×8 sprite: width=2, height=8, then 2 bytes (one page)
        let sprite = [2, 8, 0b1010_1010, 0b0101_0101];
        fb.draw_overwrite(0, 0, &sprite, 0);
        // Column 0: alternating bits starting from LSB
        assert_eq!(fb.get_pixel(0, 0), 0); // bit 0 of 0xAA = 0
        assert_eq!(fb.get_pixel(0, 1), 1); // bit 1 of 0xAA = 1
        // Column 1: opposite pattern
        assert_eq!(fb.get_pixel(1, 0), 1); // bit 0 of 0x55 = 1
        assert_eq!(fb.get_pixel(1, 1), 0); // bit 1 of 0x55 = 0
    }

    #[test]
    fn test_draw_self_masked_only_sets() {
        let mut fb = Framebuffer::new();
        fb.fill(1); // all white
        // 1×8 sprite with only bit 0 set
        let sprite = [1, 8, 0b0000_0001];
        fb.draw_self_masked(0, 0, &sprite, 0);
        // Pixel (0,0) should remain on (it was already on, and sprite sets it)
        assert_eq!(fb.get_pixel(0, 0), 1);
        // Pixel (0,1) should remain on (sprite bit is 0 → unchanged)
        assert_eq!(fb.get_pixel(0, 1), 1);
    }

    #[test]
    fn test_draw_erase_clears_bits() {
        let mut fb = Framebuffer::new();
        fb.fill(1); // all white
        // 1×8 sprite: erase where sprite=1
        let sprite = [1, 8, 0b0000_0011];
        fb.draw_erase(0, 0, &sprite, 0);
        // Pixels (0,0) and (0,1) should be cleared
        assert_eq!(fb.get_pixel(0, 0), 0);
        assert_eq!(fb.get_pixel(0, 1), 0);
        // Pixel (0,2) should remain on
        assert_eq!(fb.get_pixel(0, 2), 1);
    }

    #[test]
    fn test_draw_plus_mask() {
        let mut fb = Framebuffer::new();
        fb.fill(1); // all white
        // 1×8 plus_mask: [sprite, mask]
        // sprite=0b11 (bits 0,1 on), mask=0b01 (only bit 0 is masked)
        let sprite = [1, 8, 0b0000_0011, 0b0000_0001];
        fb.draw_plus_mask(0, 0, &sprite, 0);
        // Pixel (0,0): mask=1, sprite=1 → set to 1
        assert_eq!(fb.get_pixel(0, 0), 1);
        // Pixel (0,1): mask=0 → unchanged (was 1)
        assert_eq!(fb.get_pixel(0, 1), 1);
    }
}
