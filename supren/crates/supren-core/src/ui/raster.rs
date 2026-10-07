/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Direct-to-buffer fills and 1-bit masks for pages that used to go through
//! `embedded-graphics`. Everything clips against the buffer and cannot panic:
//! rows or columns outside it are skipped.

use embedded_graphics::pixelcolor::{Rgb565, RgbColor};
use supren_no_panic::no_panic;

use crate::ui::display::{DISPLAY_WIDTH, RawPixelBytes};

#[inline(always)]
#[no_panic]
fn rgb565_be(color: Rgb565) -> [u8; 2] {
    let raw = (u16::from(color.r()) << 11) | (u16::from(color.g()) << 5) | u16::from(color.b());
    raw.to_be_bytes()
}

/// Fills columns `[x0, x1)` of buffer rows `[y0, y1)` with `color`.
#[no_panic]
pub(crate) fn fill_rect<D: RawPixelBytes>(
    display: &mut D,
    color: Rgb565,
    x0: i32,
    x1: i32,
    y0: i32,
    y1: i32,
) {
    let (x0, x1) = (x0.max(0) as usize, x1.min(DISPLAY_WIDTH) as usize);
    if x0 >= x1 {
        return;
    }
    let color = rgb565_be(color);
    let rows = display.pixel_rows();
    let height = rows.len() as i32;
    let first = y0.max(0).min(height) as usize;
    let last = y1.max(0).min(height) as usize;
    for row in rows.iter_mut().take(last).skip(first) {
        row[x0..x1].fill(color);
    }
}

/// Paints the set bits of a 1-bit image (rows padded to whole bytes, most
/// significant bit first, like `ImageRaw<BinaryColor>`) in `color`, with its
/// top-left at `(x, y)` in buffer coordinates. Clear bits stay transparent.
#[no_panic]
pub(crate) fn blit_mask<D: RawPixelBytes>(
    display: &mut D,
    mask: &[u8],
    width: usize,
    x: i32,
    y: i32,
    color: Rgb565,
) {
    let color = rgb565_be(color);
    let rows = display.pixel_rows();
    for (source_row, bits) in mask.chunks(width.div_ceil(8).max(1)).enumerate() {
        let Some(row) = usize::try_from(y + source_row as i32)
            .ok()
            .and_then(|row_y| rows.get_mut(row_y))
        else {
            continue;
        };
        for source_x in 0..width {
            let set = bits
                .get(source_x / 8)
                .is_some_and(|byte| (byte >> (7 - source_x % 8)) & 1 != 0);
            let column = x + source_x as i32;
            if set
                && column >= 0
                && let Some(pixel) = row.get_mut(column as usize)
            {
                *pixel = color;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::image::{GetPixel, ImageRaw};
    use embedded_graphics::pixelcolor::BinaryColor;
    use embedded_graphics::prelude::*;
    use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};
    use lcd_async::raw_framebuf::RawFrameBuf;

    const HEIGHT: usize = 40;

    fn pixels(buf: &mut [u8]) -> RawFrameBuf<Rgb565, &mut [u8]> {
        RawFrameBuf::new(buf, DISPLAY_WIDTH as usize, HEIGHT)
    }

    #[test]
    fn fill_rect_matches_embedded_graphics_including_clipping() {
        for (x, y, w, h) in [
            (0, 0, 240, 40),
            (4, 3, 100, 10),
            (-5, -4, 20, 9),
            (200, 30, 80, 30),
        ] {
            let (mut expected, mut actual) = ([0u8; 240 * HEIGHT * 2], [0u8; 240 * HEIGHT * 2]);
            Rectangle::new(Point::new(x, y), Size::new(w, h))
                .into_styled(PrimitiveStyle::with_fill(Rgb565::new(5, 40, 9)))
                .draw(&mut pixels(&mut expected))
                .unwrap();
            let mut display = pixels(&mut actual);
            fill_rect(
                &mut display,
                Rgb565::new(5, 40, 9),
                x,
                x + w as i32,
                y,
                y + h as i32,
            );
            assert_eq!(expected, actual, "{x},{y},{w},{h}");
        }
    }

    #[test]
    fn blit_mask_matches_embedded_graphics_image() {
        let data: [u8; 6] = [
            0b1010_0001,
            0b1000_0000,
            0b0111_1111,
            0b0000_0000,
            0xFF,
            0x80,
        ];
        let raw: ImageRaw<BinaryColor> = ImageRaw::new(&data, 9);
        for (x, y) in [(10, 5), (-3, -1), (236, 38)] {
            let (mut expected, mut actual) = ([0u8; 240 * HEIGHT * 2], [0u8; 240 * HEIGHT * 2]);
            let color = Rgb565::new(31, 1, 17);
            {
                let mut target = pixels(&mut expected);
                for py in 0..3 {
                    for px in 0..9 {
                        if raw.pixel(Point::new(px, py)) == Some(BinaryColor::On) {
                            Pixel(Point::new(px + x, py + y), color)
                                .draw(&mut target)
                                .unwrap();
                        }
                    }
                }
            }
            blit_mask(&mut pixels(&mut actual), &data, 9, x, y, color);
            assert_eq!(expected, actual, "{x},{y}");
        }
    }
}
