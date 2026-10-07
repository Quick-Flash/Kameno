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

const DATA_TOP: i32 = 72;
const LINE_H: i32 = 20;

#[no_panic]
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    axes: [i16; 4],
    buttons: u32,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    let window_y1 = window_y0 + window_height;
    common::blit_background_rows_windowed(display, window_y0, window_height);
    if TITLE_Y + TITLE_MARGIN > window_y0 && TITLE_Y - TITLE_MARGIN < window_y1 {
        common::draw_title_direct(display, glyph_cache, "HID OUTPUT", window_y0, window_height);
    }

    let rows = [
        ("X", axes[0]),
        ("Y", axes[1]),
        ("Z", axes[2]),
        ("RZ", axes[3]),
    ];
    for (index, (name, value)) in rows.into_iter().enumerate() {
        draw_line(
            display,
            glyph_cache,
            &axis_line(name, value),
            DATA_TOP + index as i32 * LINE_H,
            window_y0,
            window_height,
        );
    }
    for row in 0..4 {
        draw_line(
            display,
            glyph_cache,
            &button_line(buttons, row),
            DATA_TOP + (row + 4) as i32 * LINE_H,
            window_y0,
            window_height,
        );
    }
}

#[no_panic]
fn axis_line(name: &str, value: i16) -> String<32> {
    let mut line = String::new();
    line.put_left(name, 2)
        .put(" ")
        .put_i32_width(i32::from(value), 6);
    line
}

#[no_panic]
fn button_line(buttons: u32, row: usize) -> String<32> {
    let first = row * 8 + 1;
    let mut line = String::new();
    line.put("B")
        .put_u32_zero_padded(first as u32, 2)
        .put("-")
        .put_u32_zero_padded(first as u32 + 7, 2)
        .put(" ");
    for bit in row * 8..row * 8 + 8 {
        line.put(if (buttons >> bit) & 1 != 0 { "1" } else { "0" });
    }
    line
}

#[no_panic]
fn draw_line<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    text: &str,
    y: i32,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    supren_render::draw_str_cached_direct(
        display,
        window_y0,
        window_height,
        glyph_cache,
        FONT_SMALL_ID,
        text,
        Point::new(LEFT_X, y),
        FONT_SMALL_CHAR_W,
        TEXT_COLOR,
    );
}
