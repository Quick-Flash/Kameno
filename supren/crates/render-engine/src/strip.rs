/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The strip renderer — see `rendering_overhaul_design.md` Sections 5-6,
//! 12. Consumes the *same* full-frame [`DrawCommand`] list once per
//! strip (Section 7's recommended approach), filtering by Y-intersection
//! each time, rather than re-deriving a per-strip command list.

use crate::Rgb444;
use embedded_graphics::pixelcolor::RgbColor;
use supren_no_panic::no_panic;

use crate::command::DrawCommand;
use crate::raw_pixels::{PixelRow, STRIP_WIDTH};

/// Scalar RGB444 color for packed row writers. No RGB444 backing image.
#[inline]
#[no_panic]
pub(crate) fn color_bytes(color: Rgb444) -> [u8; 2] {
    let value = ((color.r() as u16) << 8) | ((color.g() as u16) << 4) | (color.b() as u16);
    value.to_be_bytes()
}

/// Renders every [`DrawCommand`] that intersects the strip into `rows`, the
/// strip's pixels as whole [`PixelRow`]s: row 0 is screen row `strip_y0` and
/// there are `rows.len()` of them. Commands are applied in list order — later
/// commands draw on top of earlier ones, same as any immediate-mode renderer.
///
/// Because a row is exactly [`STRIP_WIDTH`] pixels, a buffer that is too
/// short or too narrow cannot be passed: clipping `x` to `0..STRIP_WIDTH` is
/// all the bounds work there is.
///
/// Does *not* clear `rows` first — callers that need a background fill
/// should push their own full-strip `DrawCommand::Rect` first in the
/// list (mirroring how every existing renderer in this codebase treats
/// `cls`/background clear as an explicit draw call, not an implicit
/// reset).
#[no_panic]
pub fn render_strip(commands: &[DrawCommand<'_>], strip_y0: i32, rows: &mut [PixelRow]) {
    let strip_y1 = strip_y0.saturating_add(rows.len() as i32);
    let width = STRIP_WIDTH as i32;

    for cmd in commands {
        let (cy0, cy1) = cmd.y_range();
        if cy1 <= strip_y0 || cy0 >= strip_y1 {
            continue;
        }
        match *cmd {
            DrawCommand::Rect { rect, color } => {
                let bytes = color_bytes(color);
                let (rx0, rx1) = rect.x_range();
                let x0 = rx0.max(0).min(width) as usize;
                let x1 = rx1.max(0).min(width) as usize;
                if x0 >= x1 {
                    continue;
                }
                let (ry0, ry1) = rect.y_range();
                let first = (ry0.max(strip_y0) - strip_y0) as usize;
                let last = (ry1.min(strip_y1) - strip_y0).max(0) as usize;
                for row in rows.iter_mut().take(last).skip(first) {
                    crate::raw_pixels::fill_row(row, x0, x1, bytes);
                }
            }
            DrawCommand::Pixel { x, y, color } => {
                let (x, y) = (i32::from(x), i32::from(y));
                if x < 0 || x >= width || y < strip_y0 || y >= strip_y1 {
                    continue;
                }
                if let Some(row) = rows.get_mut((y - strip_y0) as usize) {
                    crate::raw_pixels::write_color_bytes(row, x as usize, color_bytes(color));
                }
            }
            DrawCommand::Blit { rect, pixels } => {
                let w = rect.w as usize;
                let count = w * rect.h as usize;
                debug_assert_eq!(pixels.len(), (count * 3).div_ceil(2));
                let pairs = pixels.as_chunks::<3>().0;
                for sy in 0..rect.h as usize {
                    let y = i32::from(rect.y) + sy as i32 - strip_y0;
                    let Some(row) = usize::try_from(y).ok().and_then(|y| rows.get_mut(y)) else {
                        continue;
                    };
                    for sx in 0..w {
                        let x = i32::from(rect.x) + sx as i32;
                        if x >= 0 && x < width {
                            let index = sy * w + sx;
                            // Odd final pixels occupy two bytes; do not read beyond patch.
                            let value = if index & 1 == 0 {
                                let offset = index / 2 * 3;
                                match pixels
                                    .get(offset..offset + 2)
                                    .and_then(|b| b.first_chunk::<2>())
                                {
                                    Some(&[a, b]) => (u16::from(a) << 4) | u16::from(b >> 4),
                                    None => 0,
                                }
                            } else {
                                crate::raw_pixels::read_rgb444(pairs, index)
                            };
                            crate::raw_pixels::write_rgb444(row, x as usize, value);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Rect;

    const STRIP_H: usize = 4;

    fn rows(fill: u8) -> [PixelRow; STRIP_H] {
        [[[fill; 3]; (STRIP_WIDTH) / 2]; STRIP_H]
    }

    fn pixel_at(buf: &[PixelRow], x: i32, y: i32) -> u16 {
        u16::from_be_bytes(crate::raw_pixels::read_color_bytes(
            &buf[y as usize],
            x as usize,
        ))
    }

    #[test]
    fn rect_fully_inside_strip_draws_every_pixel() {
        let mut buf = rows(0);
        let cmd = DrawCommand::Rect {
            rect: Rect::new(2, 1, 3, 2),
            color: Rgb444::new(15, 0, 0), // pure red
        };
        render_strip(&[cmd], 0, &mut buf);
        let expected = ((15u16) << 8) | 0 | 0;
        for y in 1..3 {
            for x in 2..5 {
                assert_eq!(pixel_at(&buf, x, y), expected, "pixel ({x},{y})");
            }
        }
        // untouched corner stays zero
        assert_eq!(pixel_at(&buf, 0, 0), 0);
    }

    #[test]
    fn rect_above_strip_is_skipped_entirely() {
        let mut buf = rows(0xFF);
        let cmd = DrawCommand::Rect {
            rect: Rect::new(0, -10, 2, 2), // rows -10..-8, nowhere near strip_y0=0..4
            color: Rgb444::new(15, 15, 15),
        };
        render_strip(&[cmd], 0, &mut buf);
        assert!(
            buf.iter().flatten().flatten().all(|&b| b == 0xFF),
            "buffer must be untouched"
        );
    }

    #[test]
    fn rect_straddling_strip_boundary_only_draws_the_overlapping_rows() {
        let mut buf = rows(0);
        // strip is native rows 100..104; rect spans 102..108 (only 102,103 overlap)
        let cmd = DrawCommand::Rect {
            rect: Rect::new(0, 102, 1, 6),
            color: Rgb444::new(15, 0, 0),
        };
        render_strip(&[cmd], 100, &mut buf);
        let expected = (15u16) << 8;
        assert_eq!(pixel_at(&buf, 0, 2), expected); // native row 102
        assert_eq!(pixel_at(&buf, 0, 3), expected); // native row 103
        assert_eq!(pixel_at(&buf, 0, 1), 0); // native row 101, untouched
    }

    #[test]
    fn later_commands_draw_over_earlier_ones() {
        let mut buf = rows(0);
        let red = DrawCommand::Rect {
            rect: Rect::new(0, 0, 4, 4),
            color: Rgb444::new(15, 0, 0),
        };
        let blue = DrawCommand::Rect {
            rect: Rect::new(0, 0, 2, 2),
            color: Rgb444::new(0, 0, 15),
        };
        render_strip(&[red, blue], 0, &mut buf);
        let blue_val = 15u16;
        let red_val = (15u16) << 8;
        assert_eq!(pixel_at(&buf, 0, 0), blue_val);
        assert_eq!(pixel_at(&buf, 3, 3), red_val);
    }

    #[test]
    fn pixel_command_draws_a_single_point() {
        let mut buf = rows(0);
        let cmd = DrawCommand::Pixel {
            x: 5,
            y: 2,
            color: Rgb444::new(0, 15, 0),
        };
        render_strip(&[cmd], 0, &mut buf);
        assert_eq!(pixel_at(&buf, 5, 2), (15u16) << 4);
        assert_eq!(pixel_at(&buf, 4, 2), 0);
    }

    #[test]
    fn blit_command_copies_prebaked_pixels_at_the_right_offset() {
        let mut buf = rows(0);
        // 2x2 patch: top-left=1, top-right=2, bottom-left=3, bottom-right=4
        let pixels = [0x00u8, 0x10, 0x02, 0x00, 0x30, 0x04];
        let cmd = DrawCommand::Blit {
            rect: Rect::new(1, 1, 2, 2),
            pixels: &pixels,
        };
        render_strip(&[cmd], 0, &mut buf);
        assert_eq!(pixel_at(&buf, 1, 1), 1);
        assert_eq!(pixel_at(&buf, 2, 1), 2);
        assert_eq!(pixel_at(&buf, 1, 2), 3);
        assert_eq!(pixel_at(&buf, 2, 2), 4);
    }

    #[test]
    fn odd_width_blit_keeps_source_pair_phase_across_rows_and_clips() {
        // 3x3 source, consecutive native RGB444 colors 1..=9. Final low
        // nibble is padding, not another pixel. Source row 1 starts mid-pair.
        let pixels = [
            0x00, 0x10, 0x02, 0x00, 0x30, 0x04, 0x00, 0x50, 0x06, 0x00, 0x70, 0x08, 0x00, 0x90,
        ];
        let mut buf = rows(0x55);
        render_strip(
            &[DrawCommand::Blit {
                rect: Rect::new(-1, 9, 3, 3),
                pixels: &pixels,
            }],
            10,
            &mut buf,
        );
        use crate::raw_pixels::read_rgb444;
        assert_eq!(read_rgb444(&buf[0], 0), 5);
        assert_eq!(read_rgb444(&buf[0], 1), 6);
        assert_eq!(read_rgb444(&buf[1], 0), 8);
        assert_eq!(read_rgb444(&buf[1], 1), 9);
        assert_eq!(read_rgb444(&buf[0], 2), 0x555);
        assert_eq!(read_rgb444(&buf[2], 0), 0x555);
    }

    #[test]
    fn rect_clips_to_strip_width_when_it_extends_past_the_right_edge() {
        let mut buf = rows(0);
        let cmd = DrawCommand::Rect {
            rect: Rect::new(238, 0, 10, 1), // runs from x=238 to x=248, strip is 240 wide
            color: Rgb444::new(15, 15, 15),
        };
        // Must not panic (would if x1 weren't clamped to strip_width) and
        // must only touch the 2 columns that actually exist.
        render_strip(&[cmd], 0, &mut buf);
        let expected = ((15u16) << 8) | (15u16 << 4) | 15u16;
        assert_eq!(pixel_at(&buf, 238, 0), expected);
        assert_eq!(pixel_at(&buf, 239, 0), expected);
    }
}
