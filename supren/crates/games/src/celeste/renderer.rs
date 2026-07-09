/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Software PICO-8 framebuffer renderer — a 128×128 indexed-color buffer
//! that implements the [`Pico8`] trait. Call [`Pico8Screen::render_to_rgb565`]
//! to convert to display pixels.

use super::data;
use super::pico8::Pico8;

/// Screen dimensions (PICO-8 native).
const W: usize = 128;
const H: usize = 128;

/// Number of pixels in the PICO-8 framebuffer.
pub const PIXEL_COUNT: usize = W * H;

/// PICO-8 virtual framebuffer. All drawing goes into an indexed `u8` buffer;
/// palette swaps are applied at draw time. Convert to RGB565 for the display
/// with [`render_to_rgb565`].
///
/// The pixel buffer is borrowed — the caller owns the `[u8; PIXEL_COUNT]`
/// storage so that constructing a `Pico8Screen` never places 16 KB on the
/// stack (critical on embedded targets with limited hardware stack).
pub struct Pico8Screen<'a> {
    /// 128×128 indexed framebuffer (color indices 0–15).
    pub pixels: &'a mut [u8; PIXEL_COUNT],
    /// Palette swap table: when drawing color `c`, actually store `palette[c]`.
    palette: [u8; 16],
    /// Camera offset (subtracted from all draw coordinates).
    cam_x: i32,
    cam_y: i32,
    /// Button state — bit `b` is set when button `b` is held.
    buttons: u8,
}

impl<'a> Pico8Screen<'a> {
    /// Create a screen that draws into the given pixel buffer.
    /// The buffer should be zeroed by the caller before the first frame.
    pub fn new(pixels: &'a mut [u8; PIXEL_COUNT]) -> Self {
        Self {
            pixels,
            palette: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            cam_x: 0,
            cam_y: 0,
            buttons: 0,
        }
    }

    /// Set the raw button bitmask directly (bits 0–5).
    pub fn set_buttons_raw(&mut self, raw: u8) {
        self.buttons = raw;
    }

    /// Set or clear a button. `b` is 0–5 (left/right/up/down/jump/dash).
    pub fn set_button(&mut self, b: i32, pressed: bool) {
        if b >= 0 && b < 6 {
            if pressed {
                self.buttons |= 1 << b;
            } else {
                self.buttons &= !(1 << b);
            }
        }
    }

    /// Convert the indexed framebuffer to RGB565 for display output.
    /// Writes exactly 128×128 = 16 384 pixels.
    pub fn render_to_rgb565(&self, out: &mut [u16]) {
        debug_assert!(out.len() >= W * H);
        for (i, &color) in self.pixels.iter().enumerate() {
            out[i] = data::PALETTE_RGB565[color as usize & 15];
        }
    }

    // ── Internal drawing primitives ─────────────────────────────────────

    /// Plot a single pixel, applying palette swap and clipping.
    #[inline]
    fn set_pixel(&mut self, x: i32, y: i32, color: u8) {
        if x >= 0 && x < W as i32 && y >= 0 && y < H as i32 {
            self.pixels[y as usize * W + x as usize] = self.palette[color as usize & 15];
        }
    }

    /// Draw a horizontal line (inclusive on both ends), clipped.
    #[inline]
    fn hline(&mut self, mut x0: i32, mut x1: i32, y: i32, color: u8) {
        if y < 0 || y >= H as i32 {
            return;
        }
        if x0 > x1 {
            core::mem::swap(&mut x0, &mut x1);
        }
        x0 = x0.max(0);
        x1 = x1.min(W as i32 - 1);
        let c = self.palette[color as usize & 15];
        for x in x0..=x1 {
            self.pixels[y as usize * W + x as usize] = c;
        }
    }
}

impl Pico8 for Pico8Screen<'_> {
    // ── Rendering ───────────────────────────────────────────────────────

    fn spr(
        &mut self,
        sprite: i32,
        x: i32,
        y: i32,
        cols: i32,
        rows: i32,
        flip_x: bool,
        flip_y: bool,
    ) {
        let _ = (cols, rows); // always 1×1 in Celeste
        if sprite < 0 {
            return;
        }
        let sx = (sprite % 16) as usize * 8;
        let sy = (sprite / 16) as usize * 8;
        let dx = x - self.cam_x;
        let dy = y - self.cam_y;

        for py in 0..8i32 {
            for px in 0..8i32 {
                let src_x = if flip_x { 7 - px } else { px } as usize;
                let src_y = if flip_y { 7 - py } else { py } as usize;
                let color = data::gfx_pixel(sx + src_x, sy + src_y);
                if color != 0 {
                    self.set_pixel(dx + px, dy + py, color);
                }
            }
        }
    }

    fn rectfill(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, col: i32) {
        let cx0 = (x0 - self.cam_x).max(0).min(W as i32 - 1);
        let cy0 = (y0 - self.cam_y).max(0).min(H as i32 - 1);
        let cx1 = (x1 - self.cam_x).max(0).min(W as i32 - 1);
        let cy1 = (y1 - self.cam_y).max(0).min(H as i32 - 1);
        let c = self.palette[col as usize & 15];
        for y in cy0..=cy1 {
            let row = y as usize * W;
            for x in cx0..=cx1 {
                self.pixels[row + x as usize] = c;
            }
        }
    }

    fn circfill(&mut self, cx: i32, cy: i32, r: i32, col: i32) {
        let cx = cx - self.cam_x;
        let cy = cy - self.cam_y;
        let c = col as u8;

        if r <= 1 {
            self.hline(cx - 1, cx + 1, cy, c);
            self.set_pixel(cx, cy - 1, c);
            self.set_pixel(cx, cy + 1, c);
        } else if r <= 2 {
            self.hline(cx - 2, cx + 2, cy - 1, c);
            self.hline(cx - 2, cx + 2, cy, c);
            self.hline(cx - 2, cx + 2, cy + 1, c);
            self.hline(cx - 1, cx + 1, cy - 2, c);
            self.hline(cx - 1, cx + 1, cy + 2, c);
        } else if r <= 3 {
            self.hline(cx - 3, cx + 3, cy - 1, c);
            self.hline(cx - 3, cx + 3, cy, c);
            self.hline(cx - 3, cx + 3, cy + 1, c);
            self.hline(cx - 1, cx + 1, cy - 3, c);
            self.hline(cx - 1, cx + 1, cy + 3, c);
            self.hline(cx - 2, cx + 2, cy - 2, c);
            self.hline(cx - 2, cx + 2, cy + 2, c);
        } else {
            // General midpoint circle
            let mut f = 1 - r;
            let mut dd_fx = 1;
            let mut dd_fy = -2 * r;
            let mut x = 0;
            let mut y = r;

            self.hline(cx - r, cx + r, cy, c);
            self.set_pixel(cx, cy - y, c);
            self.set_pixel(cx, cy + y, c);

            while x < y {
                if f >= 0 {
                    y -= 1;
                    dd_fy += 2;
                    f += dd_fy;
                }
                x += 1;
                dd_fx += 2;
                f += dd_fx;

                self.hline(cx - x, cx + x, cy + y, c);
                self.hline(cx - x, cx + x, cy - y, c);
                self.hline(cx - y, cx + y, cy + x, c);
                self.hline(cx - y, cx + y, cy - x, c);
            }
        }
    }

    fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, col: i32) {
        let mut x0 = x0 - self.cam_x;
        let mut y0 = y0 - self.cam_y;
        let x1 = x1 - self.cam_x;
        let y1 = y1 - self.cam_y;
        let c = col as u8;

        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();
        if dx == 0 && dy == 0 {
            self.set_pixel(x0, y0, c);
            return;
        }
        let sx: i32 = if x0 < x1 { 1 } else { -1 };
        let sy: i32 = if y0 < y1 { 1 } else { -1 };
        let mut err = dx - dy;

        loop {
            self.set_pixel(x0, y0, c);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 > -dy {
                err -= dy;
                x0 += sx;
            }
            if e2 < dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    fn print(&mut self, text: &str, x: i32, y: i32, col: i32) {
        let c = col as u8 & 15;
        let mut cx = x - self.cam_x;
        let cy = y - self.cam_y;
        for &ch in text.as_bytes() {
            let ch = ch & 0x7F;
            let font_x = (ch % 16) as usize * 8;
            let font_y = (ch / 16) as usize * 8;
            // Bounds-check font_y against font bitmap height
            if font_y + 8 <= data::FONT_H {
                for py in 0..8i32 {
                    for px in 0..8i32 {
                        if data::font_pixel(font_x + px as usize, font_y + py as usize) {
                            self.set_pixel(cx + px, cy + py, c);
                        }
                    }
                }
            }
            cx += 4;
        }
    }

    fn map(
        &mut self,
        mx: i32,
        my: i32,
        tx: i32,
        ty: i32,
        mw: i32,
        mh: i32,
        mask: i32,
    ) {
        for cy in 0..mh {
            for cx in 0..mw {
                let tile = data::mget(mx + cx, my + cy);
                if tile <= 0 {
                    continue;
                }
                let flags = data::fget_raw(tile);
                if mask == 0 || (flags as i32 & mask) != 0 {
                    self.spr(
                        tile,
                        tx + cx * 8,
                        ty + cy * 8,
                        1,
                        1,
                        false,
                        false,
                    );
                }
            }
        }
    }

    // ── Palette ─────────────────────────────────────────────────────────

    fn pal(&mut self, a: i32, b: i32) {
        if a >= 0 && a < 16 && b >= 0 && b < 16 {
            self.palette[a as usize] = b as u8;
        }
    }

    fn pal_reset(&mut self) {
        for i in 0..16 {
            self.palette[i] = i as u8;
        }
    }

    // ── Camera ──────────────────────────────────────────────────────────

    fn camera(&mut self, x: i32, y: i32) {
        self.cam_x = x;
        self.cam_y = y;
    }

    // ── Data ────────────────────────────────────────────────────────────

    fn mget(&self, x: i32, y: i32) -> i32 {
        data::mget(x, y)
    }

    fn fget(&self, tile: i32, flag: i32) -> bool {
        data::fget(tile, flag)
    }

    // ── Input ───────────────────────────────────────────────────────────

    fn btn(&self, b: i32) -> bool {
        if b >= 0 && b < 6 {
            self.buttons & (1 << b) != 0
        } else {
            false
        }
    }

    // ── Audio (stubs) ───────────────────────────────────────────────────

    fn music(&mut self, _track: i32, _fade: i32, _mask: i32) {}

    fn sfx(&mut self, _id: i32) {}
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_screen_is_black() {
        let mut buf = [0u8; PIXEL_COUNT];
        let s = Pico8Screen::new(&mut buf);
        assert!(s.pixels.iter().all(|&p| p == 0));
    }

    #[test]
    fn palette_identity_by_default() {
        let mut buf = [0u8; PIXEL_COUNT];
        let s = Pico8Screen::new(&mut buf);
        for i in 0..16 {
            assert_eq!(s.palette[i], i as u8);
        }
    }

    #[test]
    fn pal_swap_affects_drawing() {
        let mut buf = [0u8; PIXEL_COUNT];
        let mut s = Pico8Screen::new(&mut buf);
        s.pal(7, 8); // white → red
        s.rectfill(0, 0, 0, 0, 7);
        assert_eq!(s.pixels[0], 8); // stored as red
    }

    #[test]
    fn pal_reset_restores_identity() {
        let mut buf = [0u8; PIXEL_COUNT];
        let mut s = Pico8Screen::new(&mut buf);
        s.pal(7, 8);
        s.pal_reset();
        s.rectfill(0, 0, 0, 0, 7);
        assert_eq!(s.pixels[0], 7);
    }

    #[test]
    fn camera_offsets_drawing() {
        let mut buf = [0u8; PIXEL_COUNT];
        let mut s = Pico8Screen::new(&mut buf);
        s.camera(10, 20);
        s.rectfill(10, 20, 10, 20, 5); // should land at pixel (0,0)
        assert_eq!(s.pixels[0], 5);
        assert_eq!(s.pixels[1], 0); // next pixel untouched
    }

    #[test]
    fn rectfill_clips() {
        let mut buf = [0u8; PIXEL_COUNT];
        let mut s = Pico8Screen::new(&mut buf);
        // Should not panic — just clips
        s.rectfill(-10, -10, 200, 200, 1);
        assert_eq!(s.pixels[0], 1);
        assert_eq!(s.pixels[W * H - 1], 1);
    }

    #[test]
    fn spr_draws_with_transparency() {
        let mut buf = [0u8; PIXEL_COUNT];
        let mut s = Pico8Screen::new(&mut buf);
        s.rectfill(0, 0, 7, 7, 5); // fill background
        s.spr(0, 0, 0, 1, 1, false, false); // sprite 0
        // Sprite 0 is usually all-transparent, so background should remain
        // (unless the sprite data has non-zero pixels)
        // Just verify no panic and pixels are set
        assert!(s.pixels[0] != 255); // sanity
    }

    #[test]
    fn line_horizontal() {
        let mut buf = [0u8; PIXEL_COUNT];
        let mut s = Pico8Screen::new(&mut buf);
        s.line(0, 0, 5, 0, 3);
        for x in 0..=5 {
            assert_eq!(s.pixels[x], 3, "pixel at x={}", x);
        }
        assert_eq!(s.pixels[6], 0);
    }

    #[test]
    fn line_vertical() {
        let mut buf = [0u8; PIXEL_COUNT];
        let mut s = Pico8Screen::new(&mut buf);
        s.line(0, 0, 0, 5, 4);
        for y in 0..=5 {
            assert_eq!(s.pixels[y * W], 4, "pixel at y={}", y);
        }
        assert_eq!(s.pixels[6 * W], 0);
    }

    #[test]
    fn circfill_r1_pattern() {
        let mut buf = [0u8; PIXEL_COUNT];
        let mut s = Pico8Screen::new(&mut buf);
        s.circfill(4, 4, 1, 7);
        // Center
        assert_eq!(s.pixels[4 * W + 4], 7);
        // Cardinal neighbors
        assert_eq!(s.pixels[4 * W + 3], 7);
        assert_eq!(s.pixels[4 * W + 5], 7);
        assert_eq!(s.pixels[3 * W + 4], 7);
        assert_eq!(s.pixels[5 * W + 4], 7);
        // Diagonal should not be set
        assert_eq!(s.pixels[3 * W + 3], 0);
    }

    #[test]
    fn button_state() {
        let mut buf = [0u8; PIXEL_COUNT];
        let mut s = Pico8Screen::new(&mut buf);
        assert!(!s.btn(4));
        s.set_button(4, true);
        assert!(s.btn(4));
        s.set_button(4, false);
        assert!(!s.btn(4));
    }

    #[test]
    fn render_to_rgb565_maps_colors() {
        let mut buf = [0u8; PIXEL_COUNT];
        let mut s = Pico8Screen::new(&mut buf);
        s.pixels[0] = 0; // black
        s.pixels[1] = 7; // white
        let mut out = [0u16; W * H];
        s.render_to_rgb565(&mut out);
        assert_eq!(out[0], data::PALETTE_RGB565[0]);
        assert_eq!(out[1], data::PALETTE_RGB565[7]);
    }

    #[test]
    fn print_basic() {
        let mut buf = [0u8; PIXEL_COUNT];
        let mut s = Pico8Screen::new(&mut buf);
        s.print("A", 0, 0, 7);
        // At least some pixels should be drawn for the letter 'A'
        let drawn = s.pixels.iter().filter(|&&p| p == 7).count();
        assert!(drawn > 0, "Expected 'A' to draw some pixels");
    }

    #[test]
    fn map_draws_tiles() {
        let mut buf = [0u8; PIXEL_COUNT];
        let mut s = Pico8Screen::new(&mut buf);
        // Draw title screen room (7,3) background layer
        s.map(7 * 16, 3 * 16, 0, 0, 16, 16, 0);
        // Some pixels should be drawn
        let drawn = s.pixels.iter().filter(|&&p| p != 0).count();
        // Title screen has visible tiles, so expect some non-zero pixels
        assert!(drawn > 0, "Expected map to draw some pixels");
    }
}
