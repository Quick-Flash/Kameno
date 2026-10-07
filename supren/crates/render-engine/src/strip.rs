/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The strip renderer — see `rendering_overhaul_design.md` Sections 5-6,
//! 12. Consumes the *same* full-frame [`DrawCommand`] list once per
//! strip (Section 7's recommended approach), filtering by Y-intersection
//! each time, rather than re-deriving a per-strip command list.

use embedded_graphics::pixelcolor::{Rgb565, RgbColor};
use supren_no_panic::no_panic;

use crate::command::DrawCommand;
use crate::raw_pixels::{PixelRow, STRIP_WIDTH};

/// Packs an `Rgb565` value into the raw 16-bit RGB565 layout
/// (`RRRRRGGGGGGBBBBB`) and emits it big-endian, matching every
/// existing renderer in this codebase (`Tic80Screen`/`Pico8Screen`'s
/// own `to_be_bytes()` calls) — the strip buffer's bytes need to be
/// exactly what `show_raw_data`/`ScreenTarget::buf` already expect.
#[inline]
#[no_panic]
pub(crate) fn rgb565_bytes(color: Rgb565) -> [u8; 2] {
    let value = ((color.r() as u16) << 11) | ((color.g() as u16) << 5) | (color.b() as u16);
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
                let bytes = rgb565_bytes(color);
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
                    row[x0..x1].fill(bytes);
                }
            }
            DrawCommand::Pixel { x, y, color } => {
                let (x, y) = (i32::from(x), i32::from(y));
                if x < 0 || x >= width || y < strip_y0 || y >= strip_y1 {
                    continue;
                }
                if let Some(pixel) = rows
                    .get_mut((y - strip_y0) as usize)
                    .and_then(|row| row.get_mut(x as usize))
                {
                    *pixel = rgb565_bytes(color);
                }
            }
            DrawCommand::Blit { rect, pixels } => {
                let w = rect.w as usize;
                debug_assert_eq!(pixels.len(), w * rect.h as usize);
                // Source columns that land inside the strip.
                let left = i32::from(rect.x);
                let first = (-left).clamp(0, w as i32) as usize;
                let last = (width - left).clamp(0, w as i32) as usize;
                if first >= last {
                    continue;
                }
                let dst_x = (left + first as i32) as usize;
                for (sy, source_row) in pixels.chunks(w.max(1)).enumerate() {
                    let y = i32::from(rect.y) + sy as i32;
                    if y < strip_y0 || y >= strip_y1 {
                        continue;
                    }
                    let (Some(source), Some(span)) = (
                        source_row.get(first..last),
                        rows.get_mut((y - strip_y0) as usize)
                            .and_then(|row| row.get_mut(dst_x..dst_x + (last - first))),
                    ) else {
                        continue;
                    };
                    for (pixel, value) in span.iter_mut().zip(source) {
                        *pixel = value.to_be_bytes();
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
        [[[fill; 2]; STRIP_WIDTH]; STRIP_H]
    }

    fn pixel_at(buf: &[PixelRow], x: i32, y: i32) -> u16 {
        u16::from_be_bytes(buf[y as usize][x as usize])
    }

    #[test]
    fn rect_fully_inside_strip_draws_every_pixel() {
        let mut buf = rows(0);
        let cmd = DrawCommand::Rect {
            rect: Rect::new(2, 1, 3, 2),
            color: Rgb565::new(31, 0, 0), // pure red
        };
        render_strip(&[cmd], 0, &mut buf);
        let expected = ((31u16) << 11) | 0 | 0;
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
            color: Rgb565::new(31, 63, 31),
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
            color: Rgb565::new(31, 0, 0),
        };
        render_strip(&[cmd], 100, &mut buf);
        let expected = (31u16) << 11;
        assert_eq!(pixel_at(&buf, 0, 2), expected); // native row 102
        assert_eq!(pixel_at(&buf, 0, 3), expected); // native row 103
        assert_eq!(pixel_at(&buf, 0, 1), 0); // native row 101, untouched
    }

    #[test]
    fn later_commands_draw_over_earlier_ones() {
        let mut buf = rows(0);
        let red = DrawCommand::Rect {
            rect: Rect::new(0, 0, 4, 4),
            color: Rgb565::new(31, 0, 0),
        };
        let blue = DrawCommand::Rect {
            rect: Rect::new(0, 0, 2, 2),
            color: Rgb565::new(0, 0, 31),
        };
        render_strip(&[red, blue], 0, &mut buf);
        let blue_val = 31u16;
        let red_val = (31u16) << 11;
        assert_eq!(pixel_at(&buf, 0, 0), blue_val);
        assert_eq!(pixel_at(&buf, 3, 3), red_val);
    }

    #[test]
    fn pixel_command_draws_a_single_point() {
        let mut buf = rows(0);
        let cmd = DrawCommand::Pixel {
            x: 5,
            y: 2,
            color: Rgb565::new(0, 63, 0),
        };
        render_strip(&[cmd], 0, &mut buf);
        assert_eq!(pixel_at(&buf, 5, 2), (63u16) << 5);
        assert_eq!(pixel_at(&buf, 4, 2), 0);
    }

    #[test]
    fn blit_command_copies_prebaked_pixels_at_the_right_offset() {
        let mut buf = rows(0);
        // 2x2 patch: top-left=1, top-right=2, bottom-left=3, bottom-right=4
        let pixels = [1u16, 2, 3, 4];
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
    fn rect_clips_to_strip_width_when_it_extends_past_the_right_edge() {
        let mut buf = rows(0);
        let cmd = DrawCommand::Rect {
            rect: Rect::new(238, 0, 10, 1), // runs from x=238 to x=248, strip is 240 wide
            color: Rgb565::new(31, 63, 31),
        };
        // Must not panic (would if x1 weren't clamped to strip_width) and
        // must only touch the 2 columns that actually exist.
        render_strip(&[cmd], 0, &mut buf);
        let expected = ((31u16) << 11) | (63u16 << 5) | 31u16;
        assert_eq!(pixel_at(&buf, 238, 0), expected);
        assert_eq!(pixel_at(&buf, 239, 0), expected);
    }
}
