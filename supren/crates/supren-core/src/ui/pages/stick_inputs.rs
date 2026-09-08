/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write as _;

use embedded_graphics::Drawable;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::{Point, Primitive, Size};
use embedded_graphics::primitives::{Circle, Line, PrimitiveStyle, Rectangle, RoundedRectangle};
use heapless::String;
use lcd_async::raw_framebuf::{RawBufferBackendMut, RawFrameBuf};

use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common::{
    self, FONT_SMALL, FONT_SMALL_CHAR_W, FONT_SMALL_ID, LEFT_X, TEXT_COLOR, TITLE_MARGIN, TITLE_Y,
};

const PLOT_Y: i32 = 52;
const PLOT_SIZE: u32 = 88;
const DATA_TOP: i32 = 180;
const LINE_H: i32 = 32;
pub const TRAIL_LEN: usize = 30;

pub fn dirty_regions() -> [Option<(i32, i32)>; 3] {
    [
        Some((PLOT_Y - 2, PLOT_Y + PLOT_SIZE as i32 + 2)),
        Some((DATA_TOP - LINE_H, DATA_TOP + 4 * LINE_H)),
        None,
    ]
}

#[derive(Clone, Copy, Default)]
pub struct TrailPoint {
    pub x: i16,
    pub y: i16,
    pub age: u8,
    pub valid: bool,
}

pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    values: [u16; 4],
    normalized: [f32; 4],
    trails: &[[TrailPoint; TRAIL_LEN]; 2],
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    let window_y1 = window_y0 + window_height;
    common::blit_background_rows_windowed(display, window_y0, window_height);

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
        let width = display.width_px();
        let mut fbuf = RawFrameBuf::<Rgb565, _>::new(
            display.as_mut_rgb565_bytes(),
            width,
            window_height as usize,
        );
        draw_plot(
            &mut fbuf,
            12,
            PLOT_Y,
            normalized[0],
            normalized[1],
            &trails[0],
            window_y0,
        );
        draw_plot(
            &mut fbuf,
            140,
            PLOT_Y,
            normalized[2],
            normalized[3],
            &trails[1],
            window_y0,
        );
    }

    if 56 > window_y0 && 36 < window_y1 {
        supren_render::draw_str_cached_direct(
            display,
            window_y0,
            window_height,
            glyph_cache,
            FONT_SMALL,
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
            FONT_SMALL,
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
        let normalized_sign = if normalized_milli < 0 { '-' } else { '+' };
        let mut line: String<40> = String::new();
        let _ = write!(
            line,
            "GPIO{} {:4}  N {}{}.{:03}  {}.{}V",
            index + 26,
            value,
            normalized_sign,
            normalized_abs / 1000,
            normalized_abs % 1000,
            millivolts / 1000,
            (millivolts % 1000) / 100,
        );
        supren_render::draw_str_cached_direct(
            display,
            window_y0,
            window_height,
            glyph_cache,
            FONT_SMALL,
            FONT_SMALL_ID,
            &line,
            Point::new(LEFT_X, y),
            FONT_SMALL_CHAR_W,
            TEXT_COLOR,
        );
    }
}

fn draw_plot<BUF>(
    display: &mut RawFrameBuf<Rgb565, BUF>,
    x: i32,
    y: i32,
    x_value: f32,
    y_value: f32,
    trail: &[TrailPoint; TRAIL_LEN],
    window_y0: i32,
) where
    BUF: RawBufferBackendMut,
{
    let y = y - window_y0;
    let size = PLOT_SIZE as i32;
    let outline = PrimitiveStyle::with_stroke(TEXT_COLOR, 2);
    RoundedRectangle::with_equal_corners(
        Rectangle::new(Point::new(x, y), Size::new(PLOT_SIZE, PLOT_SIZE)),
        Size::new(5, 5),
    )
    .into_styled(outline)
    .draw(display)
    .ok();

    let center_x = x + size / 2;
    let center_y = y + size / 2;
    let travel = size / 2 - 5;

    let point = |trail_point: TrailPoint| {
        Point::new(
            center_x + (i32::from(trail_point.x) * travel) / 1000,
            center_y - (i32::from(trail_point.y) * travel) / 1000,
        )
    };
    for segment in trail.windows(2).rev() {
        let newer = segment[0];
        let older = segment[1];
        if !newer.valid || !older.valid {
            continue;
        }
        let fade = 48u16.saturating_sub(u16::from(older.age));
        let alpha = (8 + fade * 2).min(110) as u8;
        let newer = point(newer);
        let older = point(older);
        let min_y = newer.y.min(older.y) - 1;
        let max_y = newer.y.max(older.y) + 1;
        if max_y < 0 || min_y >= display.height() as i32 {
            continue;
        }
        blend_line(display, newer, older, alpha);
    }

    let center_style = PrimitiveStyle::with_stroke(TEXT_COLOR, 1);
    Line::new(
        Point::new(center_x - 8, center_y),
        Point::new(center_x + 8, center_y),
    )
    .into_styled(center_style)
    .draw(display)
    .ok();
    Line::new(
        Point::new(center_x, center_y - 8),
        Point::new(center_x, center_y + 8),
    )
    .into_styled(center_style)
    .draw(display)
    .ok();

    let x_value = x_value.clamp(-1.0, 1.0);
    let y_value = y_value.clamp(-1.0, 1.0);
    let circle_x = center_x + (x_value * travel as f32) as i32;
    let circle_y = center_y - (y_value * travel as f32) as i32;
    Circle::new(Point::new(circle_x - 5, circle_y - 5), 10)
        .into_styled(PrimitiveStyle::with_fill(TEXT_COLOR))
        .draw(display)
        .ok();
}

fn blend_line<BUF>(display: &mut RawFrameBuf<Rgb565, BUF>, start: Point, end: Point, alpha: u8)
where
    BUF: RawBufferBackendMut,
{
    let mut x = start.x;
    let mut y = start.y;
    let dx = (end.x - start.x).abs();
    let sx = if start.x < end.x { 1 } else { -1 };
    let dy = -(end.y - start.y).abs();
    let sy = if start.y < end.y { 1 } else { -1 };
    let mut error = dx + dy;

    loop {
        for offset_y in -1..=1 {
            for offset_x in -1..=1 {
                blend_pixel(display, x + offset_x, y + offset_y, alpha);
            }
        }
        if x == end.x && y == end.y {
            break;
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

fn blend_pixel<BUF>(display: &mut RawFrameBuf<Rgb565, BUF>, x: i32, y: i32, alpha: u8)
where
    BUF: RawBufferBackendMut,
{
    if x < 0 || y < 0 || x >= display.width() as i32 || y >= display.height() as i32 {
        return;
    }
    let index = (y as usize * display.width() + x as usize) * 2;
    let bytes = display.as_mut_bytes();
    let background = u16::from_be_bytes([bytes[index], bytes[index + 1]]);
    let background_r = (background >> 11) & 0x1F;
    let background_g = (background >> 5) & 0x3F;
    let background_b = background & 0x1F;
    let alpha = u16::from(alpha);
    let inverse = 255 - alpha;
    let red = (background_r * inverse + 31 * alpha) / 255;
    let green = (background_g * inverse + 63 * alpha) / 255;
    let blue = (background_b * inverse + 31 * alpha) / 255;
    let blended = (red << 11) | (green << 5) | blue;
    bytes[index..index + 2].copy_from_slice(&blended.to_be_bytes());
}
