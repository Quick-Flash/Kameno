/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Direct-to-buffer fills and 1-bit masks for pages that used to go through
//! `embedded-graphics`. Everything clips against the buffer and cannot panic:
//! rows or columns outside it are skipped.

use embedded_graphics::pixelcolor::RgbColor;
use supren_no_panic::no_panic;
use supren_render::Rgb444;

use crate::ui::display::RawPixelBytes;

#[inline(always)]
#[no_panic]
fn color_be(color: Rgb444) -> [u8; 2] {
    let raw = (u16::from(color.r()) << 8) | (u16::from(color.g()) << 4) | u16::from(color.b());
    raw.to_be_bytes()
}

/// Fills columns `[x0, x1)` of buffer rows `[y0, y1)` with `color`.
#[no_panic]
pub(crate) fn fill_rect<D: RawPixelBytes>(
    display: &mut D,
    color: Rgb444,
    x0: i32,
    x1: i32,
    y0: i32,
    y1: i32,
) {
    supren_render::fill_rect_rows(display.pixel_rows(), x0, x1, y0, y1, color_be(color));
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
    color: Rgb444,
) {
    let color = color_be(color);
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
            if set && column >= 0 {
                supren_render::raw_pixels::write_color_bytes(row, column as usize, color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::display::DISPLAY_WIDTH;
    use embedded_graphics::image::{GetPixel, ImageRaw};
    use embedded_graphics::pixelcolor::BinaryColor;
    use embedded_graphics::prelude::*;
    use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};
    use supren_render::PackedFrameBuf;

    const HEIGHT: usize = 40;

    fn pixels(buf: &mut [u8]) -> PackedFrameBuf<'_> {
        PackedFrameBuf::new(buf, DISPLAY_WIDTH as usize, HEIGHT)
    }

    #[test]
    fn fill_rect_matches_embedded_graphics_including_clipping() {
        for (x, y, w, h) in [
            (0, 0, 240, 40),
            (4, 3, 100, 10),
            (-5, -4, 20, 9),
            (200, 30, 80, 30),
        ] {
            let (mut expected, mut actual) =
                ([0u8; 240 * HEIGHT / 2 * 3], [0u8; 240 * HEIGHT / 2 * 3]);
            Rectangle::new(Point::new(x, y), Size::new(w, h))
                .into_styled(PrimitiveStyle::with_fill(Rgb444::new(2, 10, 4)))
                .draw(&mut pixels(&mut expected))
                .unwrap();
            let mut display = pixels(&mut actual);
            fill_rect(
                &mut display,
                Rgb444::new(2, 10, 4),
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
            let (mut expected, mut actual) =
                ([0u8; 240 * HEIGHT / 2 * 3], [0u8; 240 * HEIGHT / 2 * 3]);
            let color = Rgb444::new(15, 0, 8);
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
