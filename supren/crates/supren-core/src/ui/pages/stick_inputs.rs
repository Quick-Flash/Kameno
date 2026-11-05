/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::ui::text::PutText as _;
use supren_no_panic::no_panic;

use embedded_graphics::prelude::Point;
use heapless::String;

use super::widgets::{self, Font, Window};
use crate::ui::display::RawPixelBytes;
use crate::ui::ink::Ink;
use crate::ui::pages::common;
use crate::ui::raster::blit_mask;
use crate::ui::theme::theme;
use supren_render::PixelRow;

const PLOT_Y: i32 = 42;
const PLOT_SIZE: u32 = 88;
/// Card around each plot and its label.
const PLOT_CARD_Y: i32 = 36;
const PLOT_CARD_H: i32 = PLOT_SIZE as i32 + 26;
const DATA_TOP: i32 = PLOT_CARD_Y + PLOT_CARD_H + 6;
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
/// Plots centred in two 110px cards at x 9 and 121.
const PLOT_XS: [i32; 2] = [20, 132];

/// Rows the readout card covers.
const TEXT_ROWS: (i32, i32) = (DATA_TOP, DATA_TOP + 4 * LINE_H + 6);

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
            ink.render_rows(display.pixel_rows(), window_y0, window_height);
        }
        None => common::blit_background_rows_windowed(display, window_y0, window_height),
    }

    let win = Window {
        y0: window_y0,
        height: window_height,
    };
    let t = theme();
    // Over the ink effect, skip opaque fills so the ink shows through.
    let solid = ink.is_none();
    widgets::header(display, glyph_cache, win, "Stick inputs");

    for (n, label) in ["Stick 1", "Stick 2"].into_iter().enumerate() {
        let card_x = 9 + n as i32 * 112;
        if solid {
            widgets::card(display, win, card_x, PLOT_CARD_Y, 110, PLOT_CARD_H);
        }
        let label_x = card_x + (110 - Font::Small.width(label)) / 2;
        let label_y = PLOT_Y + PLOT_SIZE as i32 + 6;
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Small,
            label_x,
            label_y,
            label,
            t.muted,
        );
    }
    let plot_y1 = PLOT_Y + PLOT_SIZE as i32;
    if plot_y1 > window_y0 && PLOT_Y < window_y1 {
        for (n, trail) in trails.iter().enumerate() {
            draw_plot(display, win, PLOT_XS[n], trail, solid);
        }
    }

    // Readouts: pin, raw ADC value, volts, and the calibrated position as
    // a bar from the centre.
    if solid {
        widgets::card(display, win, 9, DATA_TOP, 222, 4 * LINE_H + 6);
    }
    for (index, value) in values.into_iter().enumerate() {
        let top = DATA_TOP + 3 + index as i32 * LINE_H;
        if top >= window_y1 || top + LINE_H <= window_y0 {
            continue;
        }
        let mut pin: String<8> = String::new();
        pin.put("GPIO").put_u32(index as u32 + 26);
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Small,
            17,
            top + 3,
            &pin,
            t.muted,
        );
        let millivolts = (u32::from(value) * 3300) / 4095;
        let mut raw: String<16> = String::new();
        raw.put_u32_width(u32::from(value), 4)
            .put("  ")
            .put_u32(millivolts / 1000)
            .put(".")
            .put_u32((millivolts % 1000) / 100)
            .put("V");
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Small,
            71,
            top + 3,
            &raw,
            t.text,
        );
        let normalized_milli = (normalized[index] * 1000.0) as i32;
        let normalized_abs = normalized_milli.unsigned_abs();
        let mut norm: String<8> = String::new();
        norm.put(if normalized_milli < 0 { "-" } else { "+" })
            .put_u32(normalized_abs / 1000)
            .put(".")
            .put_u32_zero_padded(normalized_abs % 1000, 3);
        widgets::text_right(
            display,
            glyph_cache,
            win,
            Font::Small,
            223,
            top + 3,
            &norm,
            t.text,
        );

        let (x, w) = (17, 206);
        let mid = x + w / 2;
        widgets::rect(display, win, x, top + 19, w, 5, 2, t.line);
        let reach = normalized_milli.clamp(-1000, 1000) * (w / 2) / 1000;
        let (from, to) = if reach < 0 {
            (mid + reach, mid)
        } else {
            (mid, mid + reach)
        };
        if to > from {
            widgets::rect(display, win, from, top + 19, to - from, 5, 0, t.accent);
        }
        widgets::rect(display, win, mid, top + 17, 1, 9, 0, t.muted);
    }
    widgets::footer(display, glyph_cache, win, "Bar: calibrated", "Back: menu");
}

#[no_panic]
fn draw_plot<D: RawPixelBytes>(display: &mut D, win: Window, x: i32, trail: &Trail, solid: bool) {
    let t = theme();
    let size = PLOT_SIZE as i32;
    // Border marks full deflection; over the ink effect only the border.
    let r = (t.radius - 2).max(0);
    if solid {
        widgets::outline(display, win, x, PLOT_Y, size, size, r, t.line, t.select);
    } else {
        widgets::rect(display, win, x, PLOT_Y, size, 1, 0, t.line);
        widgets::rect(display, win, x, PLOT_Y + size - 1, size, 1, 0, t.line);
        widgets::rect(display, win, x, PLOT_Y, 1, size, 0, t.line);
        widgets::rect(display, win, x + size - 1, PLOT_Y, 1, size, 0, t.line);
    }
    // Centre axes, inset 4px from the plot edge.
    let center_x = x + size / 2;
    widgets::rect(display, win, x + 4, PLOT_CENTER_Y, size - 8, 1, 0, t.line);
    widgets::rect(display, win, center_x, PLOT_Y + 4, 1, size - 8, 0, t.line);

    let y = PLOT_Y - win.y0;
    let center_y = y + size / 2;
    let point = |px: i8, py: i8| Point::new(center_x + i32::from(px), center_y - i32::from(py));
    let target = t.accent.raw();
    for age in 1..usize::from(trail.len) {
        let older = trail.point(age);
        let elapsed = trail.now.wrapping_sub(older.sequence());
        if elapsed >= TRAIL_MS {
            break;
        }
        let newer = trail.point(age - 1);
        let newer = point(newer.x, newer.y);
        let older = point(older.x, older.y);
        if newer.y.max(older.y) < -1 || newer.y.min(older.y) > win.height {
            continue;
        }
        let alpha = TRAIL_MAX_ALPHA * (TRAIL_MS - elapsed) / TRAIL_MS;
        blend_line(
            display.pixel_rows(),
            win.height,
            newer,
            older,
            alpha,
            target,
        );
    }

    let dot = point(trail.position.0, trail.position.1);
    blit_mask(display, &DOT, 10, dot.x - 5, dot.y - 5, t.accent);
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

/// 3px-wide line from `start` up to (not including) `end`, blended toward
/// the 0RGB colour `target`. The brush spans the minor axis only, so every pixel is blended
/// once per segment, and skipping `end` avoids double-blending polyline
/// joints.
#[no_panic]
fn blend_line(
    rows: &mut [PixelRow],
    height: i32,
    start: Point,
    end: Point,
    alpha: u32,
    target: u16,
) {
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
            if px >= 0
                && py >= 0
                && py < height
                && let Some(row) = rows.get_mut(py as usize)
            {
                blend_pixel(row, px as usize, alpha, target);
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

/// Blend a packed RGB444 pixel toward the 0RGB colour `target`, preserving
/// its neighbor.
#[no_panic]
fn blend_pixel(row: &mut PixelRow, x: usize, alpha: u32, target: u16) {
    let value = u32::from(supren_render::raw_pixels::read_rgb444(row, x));
    let target = u32::from(target);
    let mix = |shift: u32| {
        let from = (value >> shift) & 15;
        let to = (target >> shift) & 15;
        // Signed step toward `to`, scaled by alpha/256.
        ((from as i32) + ((((to as i32) - (from as i32)) * alpha as i32) >> 8)) as u32
    };
    let (r, g, b) = (mix(8), mix(4), mix(0));
    supren_render::raw_pixels::write_rgb444(row, x, ((r << 8) | (g << 4) | b) as u16);
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// `SUPREN_UI_DUMP=/some/dir cargo test -p supren-core dump_stick_inputs -- --ignored`
    #[test]
    #[ignore = "writes images; run by hand"]
    fn dump_stick_inputs() {
        let mut cache = common::GlyphCache::new();
        common::warm_glyph_cache(&mut cache);
        extern crate std;
        let mut trails = [Trail::new(), Trail::new()];
        for (n, trail) in trails.iter_mut().enumerate() {
            for i in 0..40u32 {
                let a = i as f32 * 0.15 + n as f32;
                trail.push(
                    i * 10,
                    (std::primitive::f32::sin(a) * 20000.0) as i16,
                    (std::primitive::f32::cos(a) * 16000.0) as i16,
                );
            }
        }
        widgets::dump_page("stick-inputs", |strip, y0| {
            render_strip(
                strip,
                &mut cache,
                [2048, 3900, 600, 2500],
                [0.0, 0.9, -0.7, 0.2],
                &trails,
                None,
                y0,
                32,
            );
        });
    }
}
