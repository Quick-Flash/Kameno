/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write as _;

use embedded_graphics::Drawable;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::{DrawTarget, Point, Primitive, Size};
use embedded_graphics::primitives::{Circle, Line, PrimitiveStyle, Rectangle};
use heapless::String;
use lcd_async::raw_framebuf::RawFrameBuf;

use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common::{
    self, FONT_SMALL, FONT_SMALL_CHAR_W, FONT_SMALL_ID, LEFT_X, TEXT_COLOR, TITLE_MARGIN, TITLE_Y,
};

const PLOT_Y: i32 = 52;
const PLOT_SIZE: u32 = 88;
const DATA_TOP: i32 = 180;
const LINE_H: i32 = 32;

pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    values: [u16; 4],
    normalized: [f32; 4],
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

    // Plot both physical sticks. Values are already normalized using stored
    // calibration; screen Y is inverted because larger Y is lower on screen.
    let width = display.width_px();
    let mut fbuf =
        RawFrameBuf::<Rgb565, _>::new(display.as_mut_rgb565_bytes(), width, window_height as usize);
    draw_plot(
        &mut fbuf,
        12,
        PLOT_Y,
        normalized[0],
        normalized[1],
        window_y0,
    );
    draw_plot(
        &mut fbuf,
        140,
        PLOT_Y,
        normalized[2],
        normalized[3],
        window_y0,
    );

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

fn draw_plot<D>(display: &mut D, x: i32, y: i32, x_value: f32, y_value: f32, window_y0: i32)
where
    D: DrawTarget<Color = Rgb565>,
{
    let y = y - window_y0;
    let size = PLOT_SIZE as i32;
    let outline = PrimitiveStyle::with_stroke(TEXT_COLOR, 2);
    Rectangle::new(Point::new(x, y), Size::new(PLOT_SIZE, PLOT_SIZE))
        .into_styled(outline)
        .draw(display)
        .ok();

    let center_x = x + size / 2;
    let center_y = y + size / 2;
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
    let circle_x = center_x + (x_value * (size / 2 - 7) as f32) as i32;
    let circle_y = center_y - (y_value * (size / 2 - 7) as f32) as i32;
    Circle::new(Point::new(circle_x - 6, circle_y - 6), 12)
        .into_styled(PrimitiveStyle::with_fill(TEXT_COLOR))
        .draw(display)
        .ok();
}
