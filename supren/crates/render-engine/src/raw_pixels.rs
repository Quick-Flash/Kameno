/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `RawPixelBytes` — moved here from `supren-core` (rendering overhaul
//! Phase 4) so that both `supren-core` (UI) and `supren-games` (the six
//! `DrawTarget` games) can drive [`crate::pipeline::render_via_commands`]
//! against the same concrete framebuffer type without either crate
//! depending on the other. `supren-core` re-exports this trait from its
//! own `ui::display` module so existing call sites there don't need to
//! change.
//!
//! Stays implementable for the foreign `RawFrameBuf` type (from
//! `lcd_async`) because the trait itself — not the type — is local to
//! this crate (Rust's orphan rule only requires one or the other).

use embedded_graphics::pixelcolor::Rgb565;
use lcd_async::raw_framebuf::{RawBufferBackendMut, RawFrameBuf};
use supren_no_panic::no_panic;

/// Bridges from the generic `embedded_graphics::DrawTarget` most
/// rendering code draws through, to the raw RGB565 bytes a handful of
/// call sites need directly (background image blits, the command
/// pipeline's own strip rasterization, the raw-draw games'
/// `GamesHost::draw_raw`).
/// Width in pixels of every strip, window and full-frame buffer in the
/// firmware: the panel is 240 pixels wide. Fixing it in the type lets
/// [`PixelRow`] be an exact-size row, so code that fills rows by clipping
/// `x` to `0..STRIP_WIDTH` needs no "is the buffer long enough" branch.
pub const STRIP_WIDTH: usize = 240;

/// Firmware display window height. DMA color buffers and game depth scratch
/// use the same capacity; individual draws may still use shorter windows.
pub const STRIP_HEIGHT: usize = 32;

/// One buffer row: exactly [`STRIP_WIDTH`] big-endian RGB565 pixels.
pub type PixelRow = [[u8; 2]; STRIP_WIDTH];

/// Fills columns `[x0, x1)` of rows `[y0, y1)` with `pixel`, clipped to
/// `rows`. Coordinates are relative to `rows[0]`.
// Shared by pixel-heavy renderers: duplicating this loop bloats their callers.
#[inline(never)]
#[no_panic]
pub fn fill_rect_rows(rows: &mut [PixelRow], x0: i32, x1: i32, y0: i32, y1: i32, pixel: [u8; 2]) {
    let x0 = x0.max(0) as usize;
    let x1 = (x1.max(0) as usize).min(STRIP_WIDTH);
    let first = y0.max(0) as usize;
    let last = (y1.max(0) as usize).min(rows.len());
    let rows = rows.get_mut(first..last).unwrap_or_default();
    for row in rows {
        if let Some(span) = row.get_mut(x0..x1) {
            span.fill(pixel);
        }
    }
}

pub trait RawPixelBytes {
    fn as_mut_rgb565_bytes(&mut self) -> &mut [u8];
    fn width_px(&self) -> usize;

    /// The buffer as whole [`PixelRow`]s (row 0 is the buffer's first row).
    /// Buffers whose rows are not `STRIP_WIDTH` wide yield no rows; a
    /// partial trailing row is left out. Implementors that own typed rows
    /// override this so the shape is exact by construction.
    #[no_panic]
    fn pixel_rows(&mut self) -> &mut [PixelRow] {
        // A buffer of another width would silently yield no rows.
        debug_assert_eq!(self.width_px(), STRIP_WIDTH);
        self.as_mut_rgb565_bytes()
            .as_chunks_mut::<2>()
            .0
            .as_chunks_mut::<STRIP_WIDTH>()
            .0
    }

    /// Screen-space rows represented by this backing buffer. Full-frame
    /// targets return `None`; strip adapters override this so raw-byte
    /// renderers preserve screen Y instead of treating every strip as row 0.
    #[no_panic]
    fn window_rows(&self) -> Option<(i32, i32)> {
        None
    }
}

impl<BUF: RawBufferBackendMut> RawPixelBytes for RawFrameBuf<Rgb565, BUF> {
    #[no_panic]
    fn as_mut_rgb565_bytes(&mut self) -> &mut [u8] {
        self.as_mut_bytes()
    }

    #[no_panic]
    fn width_px(&self) -> usize {
        self.width()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangle_fill_matches_pixel_clipping_for_extreme_and_reversed_bounds() {
        let xs = [i32::MIN, -1, 0, 1, 239, 240, 241, i32::MAX];
        let ys = [i32::MIN, -1, 0, 1, 3, 4, 5, i32::MAX];
        for x0 in xs {
            for x1 in xs {
                for y0 in ys {
                    for y1 in ys {
                        let mut actual = [[[0xA5, 0x5A]; STRIP_WIDTH]; 4];
                        let mut expected = actual;
                        fill_rect_rows(&mut actual, x0, x1, y0, y1, [0x12, 0x34]);
                        for (y, row) in expected.iter_mut().enumerate() {
                            for (x, pixel) in row.iter_mut().enumerate() {
                                if x as i32 >= x0
                                    && (x as i32) < x1
                                    && y as i32 >= y0
                                    && (y as i32) < y1
                                {
                                    *pixel = [0x12, 0x34];
                                }
                            }
                        }
                        assert_eq!(actual, expected, "{x0},{x1},{y0},{y1}");
                    }
                }
            }
        }
    }
}
