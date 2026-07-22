/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Y-offsetting `DrawTarget` adapter for strip-based game rendering.
//!
//! Games draw with absolute screen coordinates (e.g. Y=100 on a 240×320
//! display). When rendering into a strip buffer that only covers rows
//! `[window_y0, window_y0 + window_height)`, this adapter translates
//! every Y coordinate by `-window_y0` so the game's absolute position
//! maps into the strip buffer's local coordinate space.
//!
//! `OriginDimensions::size()` reports the *full* display dimensions so
//! the game's own layout logic (centering, aspect ratio, etc.) works
//! unchanged. Draws that land outside the strip's local `[0, height)`
//! are silently clipped — no out-of-bounds write can occur.

use embedded_graphics::Pixel;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::{OriginDimensions, Size};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::pixelcolor::raw::RawData;
use embedded_graphics::primitives::Rectangle;

use crate::raw_pixels::RawPixelBytes;

/// Wraps a strip buffer's raw RGB565 bytes and presents a full-screen
/// `DrawTarget` that silently clips to the strip window. Created per
/// strip, not per frame — the display task builds one for each strip in
/// the render loop and hands it to `GamesHost::draw`.
pub struct WindowedTarget<'a> {
    /// Raw RGB565 bytes of the strip buffer (row-major, big-endian).
    buf: &'a mut [u8],
    /// Pixels per row (display width, e.g. 240).
    width: usize,
    /// Rows in the strip buffer (e.g. 32).
    height: usize,
    /// The screen-space Y coordinate of the strip's first row.
    window_y0: i32,
    /// Full display width reported to the game.
    display_w: i32,
    /// Full display height reported to the game.
    display_h: i32,
}

impl<'a> WindowedTarget<'a> {
    /// `buf` must be at least `width * height * 2` bytes. `display_w`
    /// and `display_h` are the full screen dimensions the game expects
    /// to see from `OriginDimensions::size()`.
    pub fn new(
        buf: &'a mut [u8],
        width: usize,
        height: usize,
        window_y0: i32,
        display_w: i32,
        display_h: i32,
    ) -> Self {
        Self {
            buf,
            width,
            height,
            window_y0,
            display_w,
            display_h,
        }
    }

    /// Write a single RGB565 pixel at local (strip-relative) coordinates.
    /// Out-of-bounds writes are silently ignored.
    #[inline]
    fn put_pixel(&mut self, x: i32, y: i32, color: Rgb565) {
        if x < 0 || x >= self.width as i32 || y < 0 || y >= self.height as i32 {
            return;
        }
        let off = (y as usize * self.width + x as usize) * 2;
        let [hi, lo] = embedded_graphics::pixelcolor::raw::RawU16::from(color)
            .into_inner()
            .to_be_bytes();
        self.buf[off] = hi;
        self.buf[off + 1] = lo;
    }
}

impl OriginDimensions for WindowedTarget<'_> {
    fn size(&self) -> Size {
        // Report the full display size so games layout correctly.
        Size::new(self.display_w as u32, self.display_h as u32)
    }
}

impl DrawTarget for WindowedTarget<'_> {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(point, color) in pixels {
            let local_y = point.y - self.window_y0;
            self.put_pixel(point.x, local_y, color);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        // Translate to strip-local coordinates and clip.
        let x0 = area.top_left.x.max(0);
        let y0_global = area.top_left.y;
        let x1 = (area.top_left.x + area.size.width as i32).min(self.width as i32);
        let y0_local = (y0_global - self.window_y0).max(0);
        let y1_local =
            (y0_global + area.size.height as i32 - self.window_y0).min(self.height as i32);

        if x0 >= x1 || y0_local >= y1_local {
            return Ok(());
        }

        let [hi, lo] = embedded_graphics::pixelcolor::raw::RawU16::from(color)
            .into_inner()
            .to_be_bytes();

        for y in y0_local..y1_local {
            let row_start = (y as usize * self.width + x0 as usize) * 2;
            for x in 0..(x1 - x0) as usize {
                let off = row_start + x * 2;
                self.buf[off] = hi;
                self.buf[off + 1] = lo;
            }
        }
        Ok(())
    }
}

impl RawPixelBytes for WindowedTarget<'_> {
    fn as_mut_rgb565_bytes(&mut self) -> &mut [u8] {
        self.buf
    }

    fn width_px(&self) -> usize {
        self.width
    }

    fn window_rows(&self) -> Option<(i32, i32)> {
        Some((self.window_y0, self.height as i32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::prelude::*;
    use embedded_graphics::primitives::PrimitiveStyle;

    #[test]
    fn pixel_in_window_is_drawn() {
        let mut buf = [0u8; 4 * 2 * 2]; // 4×2 strip
        let mut wt = WindowedTarget::new(&mut buf, 4, 2, 10, 4, 20);
        // Draw pixel at absolute Y=11, which is local Y=1.
        wt.draw_iter([Pixel(Point::new(1, 11), Rgb565::new(31, 0, 0))])
            .unwrap();
        let off = (1 * 4 + 1) * 2; // local row 1, col 1
        assert_ne!(buf[off], 0, "pixel should be written");
    }

    #[test]
    fn pixel_outside_window_is_clipped() {
        let mut buf = [0u8; 4 * 2 * 2];
        let mut wt = WindowedTarget::new(&mut buf, 4, 2, 10, 4, 20);
        // Y=5 is before the window (local Y = -5), should be clipped.
        wt.draw_iter([Pixel(Point::new(0, 5), Rgb565::new(31, 0, 0))])
            .unwrap();
        assert!(buf.iter().all(|&b| b == 0), "no pixel should be written");
    }

    #[test]
    fn fill_solid_clips_to_window() {
        let mut buf = [0u8; 4 * 4 * 2]; // 4×4 strip
        let mut wt = WindowedTarget::new(&mut buf, 4, 4, 10, 4, 20);
        // Fill a 4×10 rect starting at Y=8. Only Y=10..14 (local 0..4) should be drawn.
        Rectangle::new(Point::new(0, 8), Size::new(4, 10))
            .into_styled(PrimitiveStyle::with_fill(Rgb565::new(0, 63, 0)))
            .draw(&mut wt)
            .unwrap();
        // All 4×4 pixels should be filled (the rect covers local 0..4).
        assert!(buf.iter().any(|&b| b != 0), "some pixels should be filled");
    }

    #[test]
    fn size_reports_full_display() {
        let mut buf = [0u8; 4 * 2 * 2];
        let wt = WindowedTarget::new(&mut buf, 4, 2, 10, 240, 320);
        assert_eq!(wt.size(), Size::new(240, 320));
    }
}
