/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::ui::text::PutText as _;
use supren_no_panic::no_panic;

use embedded_graphics::prelude::Point;
use heapless::String;

use crate::ui::display::RawPixelBytes;
use crate::ui::ink::Ink;
use crate::ui::pages::common::{
    self, FONT_SMALL, FONT_SMALL_CHAR_W, FONT_SMALL_ID, LEFT_X, TEXT_COLOR, TITLE_MARGIN, TITLE_Y,
};
use crate::ui::raster::{blit_mask, fill_rect};

const PLOT_Y: i32 = 52;
const PLOT_SIZE: u32 = 88;
const DATA_TOP: i32 = 180;
const LINE_H: i32 = 32;
/// Pixels from plot centre to full deflection.
const TRAVEL: i32 = PLOT_SIZE as i32 / 2 - 5;
const TRAIL_LEN: usize = 64;
const _: () = assert!(TRAIL_LEN <= u8::MAX as usize);
/// Trail lifetime in 1ms stick samples.
const TRAIL_MS: u32 = 600;
/// A 1kHz sample only becomes a trail point once it is this far (in plot
/// pixels) from the previous one, so a still stick adds nothing and a moving
/// one keeps its real curve without drawing hundreds of 1px segments.
const TRAIL_STEP_PX: i8 = 2;
const TRAIL_MAX_ALPHA: u32 = 200;

/// Every row either plot can touch.
pub const PLOT_ROWS: (i32, i32) = (PLOT_Y - 2, PLOT_Y + PLOT_SIZE as i32 + 2);
const PLOT_CENTER_Y: i32 = PLOT_Y + PLOT_SIZE as i32 / 2;
const PLOT_XS: [i32; 2] = [12, 140];

/// Rows the readout lines' glyphs cover (text is drawn on its baseline).
const TEXT_ROWS: (i32, i32) = (
    DATA_TOP - FONT_SMALL[0].baseline as i32,
    DATA_TOP + 3 * LINE_H - FONT_SMALL[0].baseline as i32
        + FONT_SMALL[0].character_size.height as i32,
);

#[no_panic]
pub fn dirty_regions(plot: Option<(i32, i32)>, text: bool) -> [Option<(i32, i32)>; 3] {
    [plot, text.then_some(TEXT_ROWS), None]
}

/// Rows the trails and dots of both plots currently cover. Everything else
/// in the plots is static, so only these rows (plus last frame's) need
/// redrawing.
#[no_panic]
pub fn content_rows(trails: &[Trail; 2]) -> (i32, i32) {
    let (first_low, first_high) = trails[0].y_extent();
    let (second_low, second_high) = trails[1].y_extent();
    // 6 covers the dot's radius, which also covers the 3px line brush.
    let high = i32::from(first_high.max(second_high));
    let low = i32::from(first_low.min(second_low));
    (PLOT_CENTER_Y - high - 6, PLOT_CENTER_Y - low + 6)
}

/// Screen position of each stick's dot; the ink nozzles sit under them.
#[no_panic]
pub fn ink_nozzles(trails: &[Trail; 2]) -> [(f32, f32); 2] {
    core::array::from_fn(|n| {
        let (x, y) = trails[n].position;
        (
            (PLOT_XS[n] + PLOT_SIZE as i32 / 2 + i32::from(x)) as f32,
            (PLOT_CENTER_Y - i32::from(y)) as f32,
        )
    })
}

#[derive(Clone, Copy)]
struct TrailPoint {
    x: i8,
    y: i8,
    // Byte storage removes two alignment bytes per point; clock stays full u32.
    sequence: [u8; 4],
}

impl TrailPoint {
    #[no_panic]
    fn sequence(self) -> u32 {
        u32::from_le_bytes(self.sequence)
    }
}

/// Ring index of `newest`. `TRAIL_LEN` is a power of two, so the mask is
/// provably in range where a `u8` index could not be.
#[inline(always)]
#[no_panic]
fn slot(newest: u8) -> usize {
    const _: () = assert!(TRAIL_LEN.is_power_of_two());
    usize::from(newest) & (TRAIL_LEN - 1)
}

/// One stick's recent path, in pixel offsets from its plot centre.
pub struct Trail {
    points: [TrailPoint; TRAIL_LEN],
    newest: u8,
    len: u8,
    position: (i8, i8),
    /// Sequence of the newest sample; the fade clock.
    now: u32,
}

impl Trail {
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            points: [TrailPoint {
                x: 0,
                y: 0,
                sequence: [0; 4],
            }; TRAIL_LEN],
            newest: 0,
            len: 0,
            position: (0, 0),
            now: 0,
        }
    }

    /// Feeds one 1kHz sample (HID axis scale). Returns whether anything
    /// drawn changed.
    #[no_panic]
    pub fn push(&mut self, sequence: u32, x: i16, y: i16) -> bool {
        self.now = sequence;
        let to_px = |value: i16| (i32::from(value) * TRAVEL / i32::from(i16::MAX)) as i8;
        let position = (to_px(x), to_px(y));
        let newest = self.points[slot(self.newest)];
        let far_enough = (position.0 - newest.x).abs() >= TRAIL_STEP_PX
            || (position.1 - newest.y).abs() >= TRAIL_STEP_PX;
        let added = self.len == 0 || far_enough;
        if added {
            self.newest = ((usize::from(self.newest) + 1) % TRAIL_LEN) as u8;
            self.points[slot(self.newest)] = TrailPoint {
                x: position.0,
                y: position.1,
                sequence: sequence.to_le_bytes(),
            };
            self.len = (usize::from(self.len) + 1).min(TRAIL_LEN) as u8;
        }
        let moved = position != self.position;
        self.position = position;
        added || moved
    }

    /// True while any segment is still fading out.
    #[no_panic]
    pub fn is_fading(&self) -> bool {
        self.len >= 2 && self.now.wrapping_sub(self.point(1).sequence()) < TRAIL_MS
    }

    /// Lowest and highest y offset of the dot and every point still drawn.
    #[no_panic]
    fn y_extent(&self) -> (i8, i8) {
        let (mut low, mut high) = (self.position.1, self.position.1);
        for age in 0..usize::from(self.len) {
            let point = self.point(age);
            if age > 0 && self.now.wrapping_sub(point.sequence()) >= TRAIL_MS {
                break;
            }
            low = low.min(point.y);
            high = high.max(point.y);
        }
        (low, high)
    }

    /// `age` 0 is the newest point.
    #[no_panic]
    fn point(&self, age: usize) -> TrailPoint {
        self.points[(usize::from(self.newest) + TRAIL_LEN - age) % TRAIL_LEN]
    }
}

#[allow(clippy::too_many_arguments)]
#[no_panic]
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    values: [u16; 4],
    normalized: [f32; 4],
    trails: &[Trail; 2],
    ink: Option<&Ink>,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    let window_y1 = window_y0 + window_height;
    match ink {
        Some(ink) => {
            let stride = display.width_px() * 2;
            ink.render_rows(
                display.as_mut_rgb565_bytes(),
                stride,
                window_y0,
                window_height,
            );
        }
        None => common::blit_background_rows_windowed(display, window_y0, window_height),
    }

    let title_y0 = TITLE_Y - TITLE_MARGIN;
    let title_y1 = TITLE_Y + TITLE_MARGIN;
    if title_y1 > window_y0 && title_y0 < window_y1 {
        common::draw_title_direct(
            display,
            glyph_cache,
            "STICK INPUTS",
            window_y0,
            window_height,
        );
    }

    // Plot both physical sticks only in plot-intersecting strips. Rendering
    // them in every strip redraws all trail segments repeatedly, even in the
    // data area below the plots.
    let plot_y1 = PLOT_Y + PLOT_SIZE as i32;
    if plot_y1 > window_y0 && PLOT_Y < window_y1 {
        draw_plot(
            display,
            PLOT_XS[0],
            PLOT_Y,
            &trails[0],
            window_y0,
            window_height,
        );
        draw_plot(
            display,
            PLOT_XS[1],
            PLOT_Y,
            &trails[1],
            window_y0,
            window_height,
        );
    }

    if 56 > window_y0 && 36 < window_y1 {
        supren_render::draw_str_cached_direct(
            display,
            window_y0,
            window_height,
            glyph_cache,
            FONT_SMALL_ID,
            "STICK 1",
            Point::new(34, 46),
            FONT_SMALL_CHAR_W,
            TEXT_COLOR,
        );
        supren_render::draw_str_cached_direct(
            display,
            window_y0,
            window_height,
            glyph_cache,
            FONT_SMALL_ID,
            "STICK 2",
            Point::new(162, 46),
            FONT_SMALL_CHAR_W,
            TEXT_COLOR,
        );
    }

    for (index, value) in values.into_iter().enumerate() {
        let y = DATA_TOP + index as i32 * LINE_H;
        if y - LINE_H >= window_y1 || y + LINE_H <= window_y0 {
            continue;
        }
        let millivolts = (u32::from(value) * 3300) / 4095;
        let normalized_milli = (normalized[index] * 1000.0) as i32;
        let normalized_abs = normalized_milli.unsigned_abs();
        let normalized_sign = if normalized_milli < 0 { "-" } else { "+" };
        let mut line: String<40> = String::new();
        line.put("GPIO")
            .put_u32(index as u32 + 26)
            .put(" ")
            .put_u32_width(u32::from(value), 4)
            .put("  N ")
            .put(normalized_sign)
            .put_u32(normalized_abs / 1000)
            .put(".")
            .put_u32_zero_padded(normalized_abs % 1000, 3)
            .put("  ")
            .put_u32(millivolts / 1000)
            .put(".")
            .put_u32((millivolts % 1000) / 100)
            .put("V");
        supren_render::draw_str_cached_direct(
            display,
            window_y0,
            window_height,
            glyph_cache,
            FONT_SMALL_ID,
            &line,
            Point::new(LEFT_X, y),
            FONT_SMALL_CHAR_W,
            TEXT_COLOR,
        );
    }
}

#[no_panic]
fn draw_plot<D: RawPixelBytes>(
    display: &mut D,
    x: i32,
    y: i32,
    trail: &Trail,
    window_y0: i32,
    window_height: i32,
) {
    let y = y - window_y0;
    draw_outline(display, x, y);

    let center_x = x + PLOT_SIZE as i32 / 2;
    let center_y = y + PLOT_SIZE as i32 / 2;
    let point = |px: i8, py: i8| Point::new(center_x + i32::from(px), center_y - i32::from(py));

    let width = display.width_px() as i32;
    for age in 1..usize::from(trail.len) {
        let older = trail.point(age);
        let elapsed = trail.now.wrapping_sub(older.sequence());
        if elapsed >= TRAIL_MS {
            break;
        }
        let newer = trail.point(age - 1);
        let newer = point(newer.x, newer.y);
        let older = point(older.x, older.y);
        if newer.y.max(older.y) < -1 || newer.y.min(older.y) > window_height {
            continue;
        }
        let alpha = TRAIL_MAX_ALPHA * (TRAIL_MS - elapsed) / TRAIL_MS;
        blend_line(
            display.as_mut_rgb565_bytes(),
            width,
            window_height,
            newer,
            older,
            alpha,
        );
    }

    // Center cross: two 17px, 1px-wide lines.
    fill_rect(
        display,
        TEXT_COLOR,
        center_x - 8,
        center_x + 9,
        center_y,
        center_y + 1,
    );
    fill_rect(
        display,
        TEXT_COLOR,
        center_x,
        center_x + 1,
        center_y - 8,
        center_y + 9,
    );

    let dot = point(trail.position.0, trail.position.1);
    blit_mask(display, &DOT, 10, dot.x - 5, dot.y - 5, TEXT_COLOR);
}

/// The stick dot: a filled 10px circle, one row per `u16` (leftmost pixel in
/// bit 9), stored as the 2-byte rows `blit_mask` reads.
const DOT: [u8; 20] = {
    const ROWS: [u16; 10] = [
        0x078, 0x1fe, 0x1fe, 0x3ff, 0x3ff, 0x3ff, 0x3ff, 0x1fe, 0x1fe, 0x078,
    ];
    let mut bytes = [0u8; 20];
    let mut row = 0;
    while row < 10 {
        let pair = (ROWS[row] << 6).to_be_bytes();
        bytes[row * 2] = pair[0];
        bytes[row * 2 + 1] = pair[1];
        row += 1;
    }
    bytes
};

/// Same pixels as a 2px-stroked, 5px-radius `RoundedRectangle` around the
/// plot (a test compares them). The stroke is centered on the rectangle's
/// edge, so it spans one pixel outside it. Rows `0..4` from the top (and
/// mirrored from the bottom) shape the corner; below that the sides are plain.
#[no_panic]
fn draw_outline<D: RawPixelBytes>(display: &mut D, x: i32, y: i32) {
    // Per corner row: the leftmost stroke column, and the rightmost one
    // before the stroke runs on to the opposite corner (`None`: it runs
    // across to the mirrored start). Columns count from the stroke's
    // outer edge, `x - 1`.
    const CORNER: [(i32, Option<i32>); 4] = [(4, None), (2, None), (1, Some(3)), (1, Some(2))];
    let size = PLOT_SIZE as i32;
    for (row, (start, end)) in CORNER.into_iter().enumerate() {
        let row = row as i32;
        for edge_y in [y - 1 + row, y + size - row] {
            match end {
                None => fill_rect(
                    display,
                    TEXT_COLOR,
                    x - 1 + start,
                    x + size - start + 1,
                    edge_y,
                    edge_y + 1,
                ),
                Some(end) => {
                    fill_rect(
                        display,
                        TEXT_COLOR,
                        x - 1 + start,
                        x + end,
                        edge_y,
                        edge_y + 1,
                    );
                    fill_rect(
                        display,
                        TEXT_COLOR,
                        x + size - end,
                        x + size - start + 1,
                        edge_y,
                        edge_y + 1,
                    );
                }
            }
        }
    }
    // Straight sides, two pixels thick.
    for left in [x - 1, x + size - 1] {
        fill_rect(display, TEXT_COLOR, left, left + 2, y + 3, y + size - 3);
    }
}

/// 3px-wide line from `start` up to (not including) `end`, blended toward
/// white. The brush spans the minor axis only, so every pixel is blended
/// once per segment, and skipping `end` avoids double-blending polyline
/// joints.
#[no_panic]
fn blend_line(bytes: &mut [u8], width: i32, height: i32, start: Point, end: Point, alpha: u32) {
    let mut x = start.x;
    let mut y = start.y;
    let dx = (end.x - start.x).abs();
    let sx = if start.x < end.x { 1 } else { -1 };
    let dy = -(end.y - start.y).abs();
    let sy = if start.y < end.y { 1 } else { -1 };
    let (brush_x, brush_y) = if dx >= -dy { (0, 1) } else { (1, 0) };
    let mut error = dx + dy;

    while x != end.x || y != end.y {
        for offset in -1..=1 {
            let px = x + offset * brush_x;
            let py = y + offset * brush_y;
            if px >= 0 && py >= 0 && px < width && py < height {
                blend_pixel(bytes, (py * width + px) as usize * 2, alpha);
            }
        }
        let twice_error = 2 * error;
        if twice_error >= dy {
            error += dy;
            x += sx;
        }
        if twice_error <= dx {
            error += dx;
            y += sy;
        }
    }
}

/// Blends one big-endian Rgb565 pixel toward white by `alpha`/256.
#[no_panic]
fn blend_pixel(bytes: &mut [u8], index: usize, alpha: u32) {
    let Some(pixel) = bytes
        .get_mut(index..)
        .and_then(|rest| rest.first_chunk_mut::<2>())
    else {
        return;
    };
    let background = u32::from(u16::from_be_bytes(*pixel));
    let red = background >> 11;
    let green = (background >> 5) & 0x3F;
    let blue = background & 0x1F;
    let red = red + (((31 - red) * alpha) >> 8);
    let green = green + (((63 - green) * alpha) >> 8);
    let blue = blue + (((31 - blue) * alpha) >> 8);
    let blended = ((red << 11) | (green << 5) | blue) as u16;
    *pixel = blended.to_be_bytes();
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::Drawable;
    use embedded_graphics::pixelcolor::Rgb565;
    use embedded_graphics::prelude::{Primitive, Size};
    use embedded_graphics::primitives::{
        Circle, Line, PrimitiveStyle, Rectangle, RoundedRectangle,
    };
    use lcd_async::raw_framebuf::RawFrameBuf;

    const WIDTH: usize = 240;
    const STRIP: usize = 32;

    #[test]
    fn compact_trail_keeps_full_sequences_across_ring_and_clock_wraps() {
        assert_eq!(core::mem::size_of::<TrailPoint>(), 6);
        assert_eq!(core::mem::size_of::<Trail>(), 392);
        for start in [0u32, 0x7fff_ff00, 0xffff_ff00] {
            let mut trail = Trail::new();
            for frame in 0..TRAIL_LEN * 3 {
                let sequence = start.wrapping_add(frame as u32 * 7);
                let x = if frame % 2 == 0 { i16::MAX } else { -i16::MAX };
                assert!(trail.push(sequence, x, 0));
                assert_eq!(usize::from(trail.len), (frame + 1).min(TRAIL_LEN));
                for age in 0..usize::from(trail.len) {
                    let point = trail.point(age);
                    let source = frame - age;
                    assert_eq!(point.sequence(), start.wrapping_add(source as u32 * 7));
                    assert_eq!(
                        point.x,
                        if source % 2 == 0 {
                            TRAVEL as i8
                        } else {
                            -TRAVEL as i8
                        }
                    );
                    assert_eq!(point.y, 0);
                }
            }
            assert!(trail.is_fading());
            assert!(!trail.push(trail.now.wrapping_add(TRAIL_MS + 1), -i16::MAX, 0));
            assert!(!trail.is_fading());
            assert_eq!(trail.y_extent(), (0, 0));
        }
    }

    #[test]
    fn outline_matches_rounded_rectangle_in_every_strip() {
        for window_y0 in PLOT_Y - STRIP as i32..PLOT_Y + PLOT_SIZE as i32 + 2 {
            let mut expected = [0u8; WIDTH * STRIP * 2];
            let mut actual = [0u8; WIDTH * STRIP * 2];
            let y = PLOT_Y - window_y0;
            RoundedRectangle::with_equal_corners(
                Rectangle::new(Point::new(12, y), Size::new(PLOT_SIZE, PLOT_SIZE)),
                Size::new(5, 5),
            )
            .into_styled(PrimitiveStyle::with_stroke(TEXT_COLOR, 2))
            .draw(&mut RawFrameBuf::<Rgb565, _>::new(
                &mut expected[..],
                WIDTH,
                STRIP,
            ))
            .ok();
            draw_outline(
                &mut RawFrameBuf::<Rgb565, _>::new(&mut actual[..], WIDTH, STRIP),
                12,
                y,
            );
            assert!(expected == actual, "strip at y={window_y0}");
        }
    }

    #[test]
    fn cross_and_dot_match_embedded_graphics_in_every_strip() {
        for position in [(0i8, 0i8), (30, -20), (-38, 38), (38, -38)] {
            let mut trail = Trail::new();
            trail.position = position;
            for window_y0 in PLOT_Y - STRIP as i32..PLOT_Y + PLOT_SIZE as i32 + 2 {
                let (mut expected, mut actual) =
                    ([0u8; WIDTH * STRIP * 2], [0u8; WIDTH * STRIP * 2]);
                {
                    let mut display =
                        RawFrameBuf::<Rgb565, _>::new(&mut expected[..], WIDTH, STRIP);
                    let y = PLOT_Y - window_y0;
                    let (cx, cy) = (12 + PLOT_SIZE as i32 / 2, y + PLOT_SIZE as i32 / 2);
                    let style = PrimitiveStyle::with_stroke(TEXT_COLOR, 1);
                    Line::new(Point::new(cx - 8, cy), Point::new(cx + 8, cy))
                        .into_styled(style)
                        .draw(&mut display)
                        .ok();
                    Line::new(Point::new(cx, cy - 8), Point::new(cx, cy + 8))
                        .into_styled(style)
                        .draw(&mut display)
                        .ok();
                    let dot = Point::new(cx + i32::from(position.0), cy - i32::from(position.1));
                    Circle::new(Point::new(dot.x - 5, dot.y - 5), 10)
                        .into_styled(PrimitiveStyle::with_fill(TEXT_COLOR))
                        .draw(&mut display)
                        .ok();
                }
                let mut display = RawFrameBuf::<Rgb565, _>::new(&mut actual[..], WIDTH, STRIP);
                // Outline is covered by its own test; draw it into both.
                draw_plot(&mut display, 12, PLOT_Y, &trail, window_y0, STRIP as i32);
                let mut with_outline = [0u8; WIDTH * STRIP * 2];
                draw_outline(
                    &mut RawFrameBuf::<Rgb565, _>::new(&mut with_outline[..], WIDTH, STRIP),
                    12,
                    PLOT_Y - window_y0,
                );
                for (pixel, outline) in expected.iter_mut().zip(with_outline) {
                    *pixel |= outline;
                }
                assert!(expected == actual, "{position:?} strip {window_y0}");
            }
        }
    }
}
