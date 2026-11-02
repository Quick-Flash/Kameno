/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Raw inputs: the MCP23017 GPIO and interrupt-capture registers in hex,
//! and every pin as a lit or unlit dot.

use crate::ui::text::PutText as _;
use supren_no_panic::no_panic;

use heapless::String;

use super::widgets::{self, Font, Window};
use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common;
use crate::ui::theme::theme;

const REG_Y: i32 = 36;
const PINS_Y: i32 = 76;
const CELL_W: i32 = 55;
const CELL_H: i32 = 24;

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
    let win = Window {
        y0: window_y0,
        height: window_height,
    };
    let t = theme();
    common::blit_background_rows_windowed(display, window_y0, window_height);
    widgets::header(display, glyph_cache, win, "Raw inputs");

    let gpio = raw as u32;
    let intcap = (raw >> 32) as u32;
    widgets::card(display, win, 9, REG_Y, 222, 34);
    for (i, (label, value)) in [("GPIO", gpio), ("CAP", intcap)].into_iter().enumerate() {
        let x = 17 + i as i32 * 108;
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Small,
            x,
            REG_Y + 4,
            label,
            t.muted,
        );
        let mut hex: String<8> = String::new();
        hex.put_hex_u32(value, 8);
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Body,
            x,
            REG_Y + 16,
            &hex,
            t.text,
        );
    }

    // 32 pins: four columns of eight, P00-P07 down the first column.
    widgets::card(display, win, 9, PINS_Y, 222, 8 * CELL_H + 8);
    for pin in 0..32u32 {
        let x = 13 + (pin / 8) as i32 * CELL_W;
        let y = PINS_Y + 4 + (pin % 8) as i32 * CELL_H;
        if y >= window_y0 + window_height || y + CELL_H <= window_y0 {
            continue;
        }
        let high = (gpio >> pin) & 1 != 0;
        let mut label: String<4> = String::new();
        label.put("P").put_u32_zero_padded(pin, 2);
        widgets::text(
            display,
            glyph_cache,
            win,
            Font::Small,
            x + 4,
            y + 6,
            &label,
            t.muted,
        );
        let dot = if high { t.good } else { t.line };
        widgets::rect(display, win, x + 30, y + 5, 14, 14, 7, dot);
    }
    widgets::footer(display, glyph_cache, win, "Lit: pin high", "Back: menu");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SUPREN_UI_DUMP=/some/dir cargo test -p supren-core dump_raw_inputs -- --ignored`
    #[test]
    #[ignore = "writes images; run by hand"]
    fn dump_raw_inputs() {
        let mut cache = common::GlyphCache::new();
        common::warm_glyph_cache(&mut cache);
        let raw = 0x0000_0081_8000_a5c3u64;
        widgets::dump_page("raw-inputs", |strip, y0| {
            render_strip(strip, &mut cache, raw, y0, 32);
        });
    }
}
