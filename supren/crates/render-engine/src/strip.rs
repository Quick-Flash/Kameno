/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The strip renderer — see `rendering_overhaul_design.md` Sections 5-6,
//! 12. Consumes the *same* full-frame [`DrawCommand`] list once per
//! strip (Section 7's recommended approach), filtering by Y-intersection
//! each time, rather than re-deriving a per-strip command list.

use embedded_graphics::pixelcolor::{Rgb565, RgbColor};

use crate::command::DrawCommand;

/// Packs an `Rgb565` value into the raw 16-bit RGB565 layout
/// (`RRRRRGGGGGGBBBBB`) and emits it big-endian, matching every
/// existing renderer in this codebase (`Tic80Screen`/`Pico8Screen`'s
/// own `to_be_bytes()` calls) — the strip buffer's bytes need to be
/// exactly what `show_raw_data`/`ScreenTarget::buf` already expect.
#[inline]
pub(crate) fn rgb565_bytes(color: Rgb565) -> [u8; 2] {
    let value = ((color.r() as u16) << 11) | ((color.g() as u16) << 5) | (color.b() as u16);
    value.to_be_bytes()
}

/// Renders every [`DrawCommand`] that intersects the strip
/// `[strip_y0, strip_y0 + strip_height)` (native/unscaled screen space)
/// into `out`, a big-endian RGB565 byte buffer of exactly
/// `strip_width * strip_height * 2` bytes. Commands are applied in
/// list order — later commands draw on top of earlier ones, same as
/// any immediate-mode renderer.
///
/// Does *not* clear `out` first — callers that need a background fill
/// should push their own full-strip `DrawCommand::Rect` first in the
/// list (mirroring how every existing renderer in this codebase treats
/// `cls`/background clear as an explicit draw call, not an implicit
/// reset).
pub fn render_strip(
    commands: &[DrawCommand<'_>],
    strip_y0: i32,
    strip_width: i32,
    strip_height: i32,
    out: &mut [u8],
) {
    let stride_bytes = strip_width as usize * 2;
    debug_assert!(out.len() >= stride_bytes * strip_height as usize);

    for cmd in commands {
        let (cy0, cy1) = cmd.y_range();
        if cy1 <= strip_y0 || cy0 >= strip_y0 + strip_height {
            continue;
        }
        match *cmd {
            DrawCommand::Rect { rect, color } => {
                let bytes = rgb565_bytes(color);
                let (rx0, rx1) = rect.x_range();
                let x0 = rx0.max(0).min(strip_width);
                let x1 = rx1.max(0).min(strip_width);
                if x0 >= x1 {
                    continue;
                }
                let (ry0, ry1) = rect.y_range();
                let y0 = ry0.max(strip_y0);
                let y1 = ry1.min(strip_y0 + strip_height);
                for y in y0..y1 {
                    let row = (y - strip_y0) as usize;
                    let row_off = row * stride_bytes;
                    for x in x0..x1 {
                        let off = row_off + x as usize * 2;
                        if off + 2 <= out.len() {
                            out[off] = bytes[0];
                            out[off + 1] = bytes[1];
                        }
                    }
                }
            }
            DrawCommand::Pixel { x, y, color } => {
                if x < 0 || (x as i32) >= strip_width {
                    continue;
                }
                let y = y as i32;
                if y < strip_y0 || y >= strip_y0 + strip_height {
                    continue;
                }
                let bytes = rgb565_bytes(color);
                let row = (y - strip_y0) as usize;
                let off = row * stride_bytes + x as usize * 2;
                if off + 2 <= out.len() {
                    out[off] = bytes[0];
                    out[off + 1] = bytes[1];
                }
            }
            DrawCommand::Blit { rect, pixels } => {
                let w = rect.w as usize;
                let h = rect.h as usize;
                debug_assert_eq!(pixels.len(), w * h);
                for sy in 0..h {
                    let y = rect.y as i32 + sy as i32;
                    if y < strip_y0 || y >= strip_y0 + strip_height {
                        continue;
                    }
                    let row = (y - strip_y0) as usize;
                    for sx in 0..w {
                        let x = rect.x as i32 + sx as i32;
                        if x < 0 || x >= strip_width {
                            continue;
                        }
                        let value = pixels[sy * w + sx];
                        let bytes = value.to_be_bytes();
                        let off = row * stride_bytes + x as usize * 2;
                        if off + 2 <= out.len() {
                            out[off] = bytes[0];
                            out[off + 1] = bytes[1];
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

    const STRIP_W: i32 = 8;
    const STRIP_H: i32 = 4;
    const BUF_LEN: usize = STRIP_W as usize * STRIP_H as usize * 2;

    fn pixel_at(buf: &[u8], stride_bytes: usize, x: i32, y: i32) -> u16 {
        let off = y as usize * stride_bytes + x as usize * 2;
        u16::from_be_bytes([buf[off], buf[off + 1]])
    }

    #[test]
    fn rect_fully_inside_strip_draws_every_pixel() {
        let mut buf = [0u8; BUF_LEN];
        let cmd = DrawCommand::Rect {
            rect: Rect::new(2, 1, 3, 2),
            color: Rgb565::new(31, 0, 0), // pure red
        };
        render_strip(&[cmd], 0, STRIP_W, STRIP_H, &mut buf);
        let expected = ((31u16) << 11) | 0 | 0;
        for y in 1..3 {
            for x in 2..5 {
                assert_eq!(
                    pixel_at(&buf, STRIP_W as usize * 2, x, y),
                    expected,
                    "pixel ({x},{y})"
                );
            }
        }
        // untouched corner stays zero
        assert_eq!(pixel_at(&buf, STRIP_W as usize * 2, 0, 0), 0);
    }

    #[test]
    fn rect_above_strip_is_skipped_entirely() {
        let mut buf = [0xFFu8; BUF_LEN];
        let cmd = DrawCommand::Rect {
            rect: Rect::new(0, -10, 2, 2), // rows -10..-8, nowhere near strip_y0=0..4
            color: Rgb565::new(31, 63, 31),
        };
        render_strip(&[cmd], 0, STRIP_W, STRIP_H, &mut buf);
        assert!(buf.iter().all(|&b| b == 0xFF), "buffer must be untouched");
    }

    #[test]
    fn rect_straddling_strip_boundary_only_draws_the_overlapping_rows() {
        let mut buf = [0u8; BUF_LEN];
        // strip is native rows 100..104; rect spans 102..108 (only 102,103 overlap)
        let cmd = DrawCommand::Rect {
            rect: Rect::new(0, 102, 1, 6),
            color: Rgb565::new(31, 0, 0),
        };
        render_strip(&[cmd], 100, STRIP_W, STRIP_H, &mut buf);
        let expected = (31u16) << 11;
        assert_eq!(pixel_at(&buf, STRIP_W as usize * 2, 0, 2), expected); // native row 102
        assert_eq!(pixel_at(&buf, STRIP_W as usize * 2, 0, 3), expected); // native row 103
        assert_eq!(pixel_at(&buf, STRIP_W as usize * 2, 0, 1), 0); // native row 101, untouched
    }

    #[test]
    fn later_commands_draw_over_earlier_ones() {
        let mut buf = [0u8; BUF_LEN];
        let red = DrawCommand::Rect {
            rect: Rect::new(0, 0, 4, 4),
            color: Rgb565::new(31, 0, 0),
        };
        let blue = DrawCommand::Rect {
            rect: Rect::new(0, 0, 2, 2),
            color: Rgb565::new(0, 0, 31),
        };
        render_strip(&[red, blue], 0, STRIP_W, STRIP_H, &mut buf);
        let blue_val = 31u16;
        let red_val = (31u16) << 11;
        assert_eq!(pixel_at(&buf, STRIP_W as usize * 2, 0, 0), blue_val);
        assert_eq!(pixel_at(&buf, STRIP_W as usize * 2, 3, 3), red_val);
    }

    #[test]
    fn pixel_command_draws_a_single_point() {
        let mut buf = [0u8; BUF_LEN];
        let cmd = DrawCommand::Pixel {
            x: 5,
            y: 2,
            color: Rgb565::new(0, 63, 0),
        };
        render_strip(&[cmd], 0, STRIP_W, STRIP_H, &mut buf);
        assert_eq!(pixel_at(&buf, STRIP_W as usize * 2, 5, 2), (63u16) << 5);
        assert_eq!(pixel_at(&buf, STRIP_W as usize * 2, 4, 2), 0);
    }

    #[test]
    fn blit_command_copies_prebaked_pixels_at_the_right_offset() {
        let mut buf = [0u8; BUF_LEN];
        // 2x2 patch: top-left=1, top-right=2, bottom-left=3, bottom-right=4
        let pixels = [1u16, 2, 3, 4];
        let cmd = DrawCommand::Blit {
            rect: Rect::new(1, 1, 2, 2),
            pixels: &pixels,
        };
        render_strip(&[cmd], 0, STRIP_W, STRIP_H, &mut buf);
        assert_eq!(pixel_at(&buf, STRIP_W as usize * 2, 1, 1), 1);
        assert_eq!(pixel_at(&buf, STRIP_W as usize * 2, 2, 1), 2);
        assert_eq!(pixel_at(&buf, STRIP_W as usize * 2, 1, 2), 3);
        assert_eq!(pixel_at(&buf, STRIP_W as usize * 2, 2, 2), 4);
    }

    #[test]
    fn rect_clips_to_strip_width_when_it_extends_past_the_right_edge() {
        let mut buf = [0u8; BUF_LEN];
        let cmd = DrawCommand::Rect {
            rect: Rect::new(6, 0, 10, 1), // extends from x=6 to x=16, strip is only 8 wide
            color: Rgb565::new(31, 63, 31),
        };
        // Must not panic (would if x1 weren't clamped to strip_width) and
        // must only touch the 2 columns that actually exist.
        render_strip(&[cmd], 0, STRIP_W, STRIP_H, &mut buf);
        let expected = ((31u16) << 11) | (63u16 << 5) | 31u16;
        assert_eq!(pixel_at(&buf, STRIP_W as usize * 2, 6, 0), expected);
        assert_eq!(pixel_at(&buf, STRIP_W as usize * 2, 7, 0), expected);
    }
}
