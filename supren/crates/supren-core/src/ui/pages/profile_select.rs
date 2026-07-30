/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! UI version of `profile_select` — see `common`'s module doc for
//! the shared mechanics this delegates to.
//!
//! The regular `profile_select` is a scrolling row list with 64 numbered
//! slots. This version uses the menu visual style (background image +
//! centered text, large/small font for selected/unselected) and adds a
//! visible "Back" item at the end instead of relying on the left-button
//! back gesture alone.
//!
//! With 64 profiles + Back = 65 items, most are off-screen at any given
//! time. To avoid generating 65 formatted strings every frame, only items
//! whose y-position falls within the display are rendered.

use core::fmt::Write as _;

use embedded_graphics::prelude::*;
use heapless::String;
use matrix_gui::animation::ANIM_SCALE;

use crate::settings::NUM_PROFILES;
use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common::{
    self, CENTER_Y, FONT_LARGE, FONT_LARGE_BASELINE, FONT_LARGE_H, FONT_SMALL, ITEM_MARGIN, LEFT_X,
    ROW_HEIGHT, TITLE_MARGIN, TITLE_Y,
};

/// Total items: 64 profiles + Back.
pub const ITEM_COUNT: usize = NUM_PROFILES + 1;

/// Index of the "Back" item — special-cased in input handling (navigates
/// to `psel_return_page` rather than triggering a profile change).
pub const BACK_INDEX: usize = NUM_PROFILES;

/// Renders `profile_names` into `out`, trimming trailing `\0` padding and
/// rendering any embedded `\0` ("blank" char) as a space.
fn push_name(out: &mut String<24>, bytes: &[u8; 16]) {
    let Ok(s) = core::str::from_utf8(bytes) else {
        return;
    };
    for c in s.trim_end_matches('\0').chars() {
        let _ = out.push(if c == '\0' { ' ' } else { c });
    }
}

#[allow(clippy::too_many_arguments)]
/// Real strip/DMA-window entry point — see `common::render_list_strip`'s
/// doc comment for the general pattern.
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    position_scaled: i32,
    bounce_position_scaled: i32,
    selected: usize,
    active: u8,
    active_name: &str,
    names: &[[u8; 16]; NUM_PROFILES],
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
        common::draw_title_direct(display, glyph_cache, "PROFILES", window_y0, window_height);
    }

    let selected_item_pos = selected as i32 * ANIM_SCALE;

    #[allow(clippy::needless_range_loop)]
    for i in 0..ITEM_COUNT {
        let item_pos = i as i32 * ANIM_SCALE;
        let is_selected = item_pos == selected_item_pos;

        let pos = if is_selected {
            bounce_position_scaled
        } else {
            position_scaled
        };
        let y = CENTER_Y + ((item_pos - pos) as i64 * ROW_HEIGHT as i64 / ANIM_SCALE as i64) as i32;

        if y + ITEM_MARGIN <= window_y0 || y - ITEM_MARGIN >= window_y1 {
            continue;
        }

        if is_selected {
            common::draw_selection_bar_windowed(
                display,
                y,
                FONT_LARGE_BASELINE,
                FONT_LARGE_H,
                window_y0,
                window_height,
            );
        }

        let font = if is_selected { FONT_LARGE } else { FONT_SMALL };
        let (font_id, char_w) = if is_selected {
            (common::FONT_LARGE_ID, common::FONT_LARGE_CHAR_W)
        } else {
            (common::FONT_SMALL_ID, common::FONT_SMALL_CHAR_W)
        };

        if i == BACK_INDEX {
            supren_render::draw_str_cached_direct(
                display,
                window_y0,
                window_height,
                glyph_cache,
                font,
                font_id,
                "Back",
                Point::new(LEFT_X, y),
                char_w,
                common::TEXT_COLOR,
            );
        } else {
            let mut line: String<24> = String::new();
            let is_active = i as u8 == active;
            let marker = if is_active { '*' } else { ' ' };
            let _ = write!(line, "{}{:>2} ", marker, i);
            if is_active {
                let _ = line.push_str(active_name);
            } else {
                push_name(&mut line, &names[i]);
            }
            supren_render::draw_str_cached_direct(
                display,
                window_y0,
                window_height,
                glyph_cache,
                font,
                font_id,
                &line,
                Point::new(LEFT_X, y),
                char_w,
                common::TEXT_COLOR,
            );
        }
    }
}
