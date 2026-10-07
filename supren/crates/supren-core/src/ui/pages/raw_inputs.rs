/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::ui::text::PutText as _;
use supren_no_panic::no_panic;

use embedded_graphics::prelude::Point;
use heapless::String;

use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common::{
    self, FONT_SMALL_CHAR_W, FONT_SMALL_ID, LEFT_X, TEXT_COLOR, TITLE_MARGIN, TITLE_Y,
};

const DATA_TOP: i32 = 78;
const LINE_H: i32 = 14;

#[no_panic]
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    raw: u64,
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
        common::draw_title_direct(display, glyph_cache, "RAW INPUTS", window_y0, window_height);
    }

    let gpio = raw as u32;
    let intcap = (raw >> 32) as u32;
    let mut line: String<40> = String::new();
    line.put("GPIO  ")
        .put_hex_u32(gpio, 8)
        .put("  CAP ")
        .put_hex_u32(intcap, 8);
    supren_render::draw_str_cached_direct(
        display,
        window_y0,
        window_height,
        glyph_cache,
        FONT_SMALL_ID,
        &line,
        Point::new(LEFT_X, 54),
        FONT_SMALL_CHAR_W,
        TEXT_COLOR,
    );

    for row in 0..16 {
        let y = DATA_TOP + row * LINE_H;
        if y - LINE_H >= window_y1 || y + LINE_H <= window_y0 {
            continue;
        }

        let pin_a = row;
        let pin_b = row + 16;
        let mut left: String<16> = String::new();
        let mut right: String<16> = String::new();
        left.put("P")
            .put_u32_zero_padded(pin_a as u32, 2)
            .put("  ")
            .put_u32((gpio >> pin_a) & 1);
        right
            .put("P")
            .put_u32_zero_padded(pin_b as u32, 2)
            .put("  ")
            .put_u32((gpio >> pin_b) & 1);

        for (text, x) in [(&left, 20), (&right, 130)] {
            supren_render::draw_str_cached_direct(
                display,
                window_y0,
                window_height,
                glyph_cache,
                FONT_SMALL_ID,
                text,
                Point::new(x, y),
                FONT_SMALL_CHAR_W,
                TEXT_COLOR,
            );
        }
    }
}
