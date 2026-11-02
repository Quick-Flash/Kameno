/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Profile switching: all 64 profile slots as a scrolling list, plus Back.

use crate::ui::text::PutText as _;
use supren_no_panic::no_panic;

use heapless::String;

use crate::settings::NUM_PROFILES;
use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common;
use crate::ui::pages::widgets::{self, Font, Window};
use crate::ui::theme::theme;

/// Total items: 64 profiles + Back.
pub const ITEM_COUNT: usize = NUM_PROFILES + 1;

/// Index of the "Back" item — special-cased in input handling (navigates
/// to `psel_return_page` rather than triggering a profile change).
pub const BACK_INDEX: usize = NUM_PROFILES;

/// Renders `profile_names` into `out`, trimming trailing `\0` padding and
/// rendering any embedded `\0` ("blank" char) as a space.
#[no_panic]
fn push_name(out: &mut String<24>, bytes: &[u8; 16]) {
    let Ok(s) = core::str::from_utf8(bytes) else {
        return;
    };
    for c in s.trim_end_matches('\0').chars() {
        let _ = out.push(if c == '\0' { ' ' } else { c });
    }
}

/// One strip of the profile list: number and name per row, the active
/// profile tagged, Back last.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    selected: usize,
    active: u8,
    active_name: &str,
    names: &[[u8; 16]; NUM_PROFILES],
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
    widgets::list_header(
        display,
        glyph_cache,
        win,
        "Profiles",
        selected == BACK_INDEX,
    );

    let visible = BACK_INDEX.min(widgets::LIST_ROWS);
    let first = widgets::list_first(selected, BACK_INDEX);
    widgets::list_card(display, win, first, visible, selected);
    for i in first..first + visible {
        let row_y = widgets::list_row_y(i, first, selected);
        let h = widgets::list_row_h(i, selected);
        if row_y >= window_y0 + window_height || row_y + h <= window_y0 {
            continue;
        }
        let focused = i == selected;
        if focused {
            widgets::list_focus(display, win, row_y, h);
        }
        let (font, ink, dim) = widgets::row_ink(focused);
        let y = widgets::row_text_top(row_y, focused) - 2;
        let mut number: String<4> = String::new();
        number.put_u32_zero_padded(i as u32, 2);
        widgets::text(display, glyph_cache, win, font, 17, y + 2, &number, dim);
        let is_active = i as u8 == active;
        let mut name: String<24> = String::new();
        if is_active {
            let _ = name.push_str(active_name);
        } else if let Some(bytes) = names.get(i) {
            push_name(&mut name, bytes);
        }
        if name.is_empty() {
            let _ = name.push_str("-");
        }
        widgets::text(display, glyph_cache, win, font, 41, y + 2, &name, ink);
        if is_active {
            widgets::text_right(
                display,
                glyph_cache,
                win,
                Font::Small,
                223,
                y + 4,
                "active",
                if focused && widgets::pressed() {
                    ink
                } else {
                    t.good
                },
            );
        }
    }
    widgets::footer(
        display,
        glyph_cache,
        win,
        "Up/Down: choose",
        "Center: switch",
    );
}

#[cfg(test)]
mod dump_tests {
    use super::*;

    /// `SUPREN_UI_DUMP=/some/dir cargo test -p supren-core dump_profile_select -- --ignored`
    #[test]
    #[ignore = "writes images; run by hand"]
    fn dump_profile_select() {
        let mut cache = common::GlyphCache::new();
        common::warm_glyph_cache(&mut cache);
        let mut names = [[0u8; 16]; NUM_PROFILES];
        for (i, n) in ["Quad 5in", "Tiny Whoop", "Wing", "Sim"].iter().enumerate() {
            names[i][..n.len()].copy_from_slice(n.as_bytes());
        }
        widgets::dump_page("profiles", |strip, y0| {
            render_strip(strip, &mut cache, 2, 0, "Quad 5in", &names, y0, 32);
        });
    }
}
