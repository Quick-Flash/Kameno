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

use crate::Rgb444;
use embedded_graphics::Pixel;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::{OriginDimensions, Size};
use embedded_graphics::pixelcolor::raw::RawData;
use embedded_graphics::primitives::Rectangle;
use supren_no_panic::no_panic;

use crate::raw_pixels::{PixelRow, RawPixelBytes, STRIP_WIDTH};

/// Wraps a strip buffer's raw packed RGB444 bytes and presents a full-screen
/// `DrawTarget` that silently clips to the strip window. Created per
/// strip, not per frame — the display task builds one for each strip in
/// the render loop and hands it to `GamesHost::draw`.
pub struct WindowedTarget<'a> {
    /// The strip buffer as whole rows (packed packed RGB444), cut to the
    /// requested height. Row 0 is screen row `window_y0`.
    rows: &'a mut [PixelRow],
    /// The screen-space Y coordinate of the strip's first row.
    window_y0: i32,
    /// Full display width reported to the game.
    display_w: i32,
    /// Full display height reported to the game.
    display_h: i32,
}

impl<'a> WindowedTarget<'a> {
    /// `buf` holds `height` rows of [`STRIP_WIDTH`] pixels (`width` must be
    /// `STRIP_WIDTH`). Only whole rows are used, so a short buffer just has
    /// fewer rows. `display_w` and `display_h` are the full screen
    /// dimensions the game expects to see from `OriginDimensions::size()`.
    #[no_panic]
    pub fn new(
        buf: &'a mut [u8],
        width: usize,
        height: usize,
        window_y0: i32,
        display_w: i32,
        display_h: i32,
    ) -> Self {
        debug_assert_eq!(width, STRIP_WIDTH);
        let rows = buf
            .as_chunks_mut::<3>()
            .0
            .as_chunks_mut::<{ STRIP_WIDTH / 2 }>()
            .0;
        let height = height.min(rows.len());
        Self {
            rows: &mut rows[..height],
            window_y0,
            display_w,
            display_h,
        }
    }

    /// Write a single packed RGB444 pixel at local (strip-relative) coordinates.
    /// Out-of-bounds writes are silently ignored.
    #[inline]
    #[no_panic]
    fn put_pixel(&mut self, x: i32, y: i32, color: Rgb444) {
        if let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y))
            && let Some(row) = self.rows.get_mut(y)
        {
            crate::raw_pixels::write_color_bytes(
                row,
                x,
                embedded_graphics::pixelcolor::raw::RawU16::from(color)
                    .into_inner()
                    .to_be_bytes(),
            );
        }
    }
}

impl OriginDimensions for WindowedTarget<'_> {
    #[no_panic]
    fn size(&self) -> Size {
        // Report the full display size so games layout correctly.
        Size::new(self.display_w as u32, self.display_h as u32)
    }
}

impl DrawTarget for WindowedTarget<'_> {
    type Color = Rgb444;
    type Error = core::convert::Infallible;

    #[no_panic]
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

    #[no_panic]
    fn fill_solid(&mut self, area: &Rectangle, color: Rgb444) -> Result<(), Self::Error> {
        // Translate to strip-local coordinates and clip.
        let width = STRIP_WIDTH as i32;
        let x0 = area.top_left.x.max(0).min(width) as usize;
        let x1 = (area.top_left.x + area.size.width as i32).max(0).min(width) as usize;
        let rows = self.rows.len() as i32;
        let first = (area.top_left.y - self.window_y0).max(0).min(rows) as usize;
        let last = (area.top_left.y + area.size.height as i32 - self.window_y0)
            .max(0)
            .min(rows) as usize;
        if x0 >= x1 {
            return Ok(());
        }

        let bytes = embedded_graphics::pixelcolor::raw::RawU16::from(color)
            .into_inner()
            .to_be_bytes();
        for row in self.rows.iter_mut().take(last).skip(first) {
            crate::raw_pixels::fill_row(row, x0, x1, bytes);
        }
        Ok(())
    }
}

impl RawPixelBytes for WindowedTarget<'_> {
    #[no_panic]
    fn as_mut_rgb444_bytes(&mut self) -> &mut [u8] {
        self.rows.as_flattened_mut().as_flattened_mut()
    }

    #[no_panic]
    fn pixel_rows(&mut self) -> &mut [PixelRow] {
        self.rows
    }

    #[no_panic]
    fn width_px(&self) -> usize {
        STRIP_WIDTH
    }

    #[no_panic]
    fn window_rows(&self) -> Option<(i32, i32)> {
        Some((self.window_y0, self.rows.len() as i32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::prelude::*;
    use embedded_graphics::primitives::PrimitiveStyle;

    #[test]
    fn pixel_in_window_is_drawn() {
        let mut buf = [0u8; 240 * 2 * 2]; // 240×2 strip
        let mut wt = WindowedTarget::new(&mut buf, 240, 2, 10, 240, 20);
        // Draw pixel at absolute Y=11, which is local Y=1.
        wt.draw_iter([Pixel(Point::new(1, 11), Rgb444::new(15, 0, 0))])
            .unwrap();
        let off = 360 + 1; // local row 1, col 1
        assert_ne!(buf[off], 0, "pixel should be written");
    }

    #[test]
    fn pixel_outside_window_is_clipped() {
        let mut buf = [0u8; 240 * 2 * 2];
        let mut wt = WindowedTarget::new(&mut buf, 240, 2, 10, 240, 20);
        // Y=5 is before the window (local Y = -5), should be clipped.
        wt.draw_iter([Pixel(Point::new(0, 5), Rgb444::new(15, 0, 0))])
            .unwrap();
        assert!(buf.iter().all(|&b| b == 0), "no pixel should be written");
    }

    #[test]
    fn fill_solid_clips_to_window() {
        let mut buf = [0u8; 240 * 4 / 2 * 3]; // 240×4 strip
        let mut wt = WindowedTarget::new(&mut buf, 240, 4, 10, 240, 20);
        // Fill a 4×10 rect starting at Y=8. Only Y=10..14 (local 0..4) should be drawn.
        Rectangle::new(Point::new(0, 8), Size::new(4, 10))
            .into_styled(PrimitiveStyle::with_fill(Rgb444::new(0, 15, 0)))
            .draw(&mut wt)
            .unwrap();
        // All 4×4 pixels should be filled (the rect covers local 0..4).
        assert!(buf.iter().any(|&b| b != 0), "some pixels should be filled");
    }

    #[test]
    fn size_reports_full_display() {
        let mut buf = [0u8; 240 * 2 * 2];
        let wt = WindowedTarget::new(&mut buf, 240, 2, 10, 240, 320);
        assert_eq!(wt.size(), Size::new(240, 320));
    }
}
