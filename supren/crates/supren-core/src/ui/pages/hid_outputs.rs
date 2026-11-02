/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! HID output: the four axes the radio sends over USB, each as a bar from
//! the centre, and the 32 buttons as keys that light while pressed.

use crate::ui::text::PutText as _;
use supren_no_panic::no_panic;

use heapless::String;

use super::widgets::{self, Font, Window};
use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common;
use crate::ui::theme::theme;

const AXES_Y: i32 = 36;
const AXIS_H: i32 = 26;
const BUTTONS_Y: i32 = AXES_Y + 4 * AXIS_H + 20;
const KEY_W: i32 = 26;
const KEY_H: i32 = 20;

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
    let win = Window {
        y0: window_y0,
        height: window_height,
    };
    let t = theme();
    common::blit_background_rows_windowed(display, window_y0, window_height);
    widgets::header(display, glyph_cache, win, "HID output");

    widgets::card(display, win, 9, AXES_Y, 222, 4 * AXIS_H + 6);
    for (i, (name, value)) in [
        ("X", axes[0]),
        ("Y", axes[1]),
        ("Z", axes[2]),
        ("RZ", axes[3]),
    ]
    .into_iter()
    .enumerate()
    {
        let y = AXES_Y + 3 + i as i32 * AXIS_H;
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Small,
            17,
            y + 2,
            name,
            t.muted,
        );
        let mut v: String<8> = String::new();
        v.put_i32(i32::from(value));
        widgets::text_right(
            display,
            glyph_cache,
            win,
            Font::Small,
            223,
            y + 2,
            &v,
            t.text,
        );
        // Track, centre mark, and a fill from the centre toward the value.
        let (x, w) = (17, 206);
        let mid = x + w / 2;
        widgets::rect(display, win, x, y + 16, w, 5, 2, t.line);
        let reach = i32::from(value) * (w / 2) / 32767;
        let (from, to) = if reach < 0 {
            (mid + reach, mid)
        } else {
            (mid, mid + reach)
        };
        if to > from {
            widgets::rect(display, win, from, y + 16, to - from, 5, 0, t.accent);
        }
        widgets::rect(display, win, mid, y + 14, 1, 9, 0, t.muted);
    }

    // 32 buttons, eight to a row.
    widgets::text(
        display,
        glyph_cache,
        win,
        Font::Small,
        12,
        BUTTONS_Y - 12,
        "BUTTONS",
        t.muted,
    );
    widgets::card(display, win, 9, BUTTONS_Y, 222, 4 * (KEY_H + 3) + 5);
    for b in 0..32u32 {
        let x = 13 + (b % 8) as i32 * (KEY_W + 1);
        let y = BUTTONS_Y + 4 + (b / 8) as i32 * (KEY_H + 3);
        if y >= window_y0 + window_height || y + KEY_H <= window_y0 {
            continue;
        }
        let pressed = (buttons >> b) & 1 != 0;
        let (fill, ink) = if pressed {
            (t.accent, t.surface)
        } else {
            (t.line, t.muted)
        };
        widgets::rect(
            display,
            win,
            x,
            y,
            KEY_W,
            KEY_H,
            (t.radius - 2).max(0),
            fill,
        );
        let mut n: String<2> = String::new();
        n.put_u32(b + 1);
        let tx = x + (KEY_W - Font::Small.width(&n)) / 2;
        widgets::text(display, glyph_cache, win, Font::Small, tx, y + 4, &n, ink);
    }
    widgets::footer(display, glyph_cache, win, "USB joystick", "Back: menu");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SUPREN_UI_DUMP=/some/dir cargo test -p supren-core dump_hid_output -- --ignored`
    #[test]
    #[ignore = "writes images; run by hand"]
    fn dump_hid_output() {
        let mut cache = common::GlyphCache::new();
        common::warm_glyph_cache(&mut cache);
        widgets::dump_page("hid-output", |strip, y0| {
            render_strip(
                strip,
                &mut cache,
                [-20000, 32767, 0, 9000],
                0b1010_0000_0000_0011_0000_0000_1001,
                y0,
                32,
            );
        });
    }
}
