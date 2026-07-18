/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Alt-UI version of `profile_select` — see `alt_common`'s module doc for
//! the shared mechanics this delegates to.
//!
//! The regular `profile_select` is a scrolling row list with 64 numbered
//! slots. This version uses the alt-menu visual style (background image +
//! centered text, large/small font for selected/unselected) and adds a
//! visible "Back" item at the end instead of relying on the left-button
//! back gesture alone.
//!
//! With 64 profiles + Back = 65 items, most are off-screen at any given
//! time. To avoid generating 65 formatted strings every frame, only items
//! whose y-position falls within the display are rendered.

use core::fmt::Write as _;

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::text::{Alignment, Text};
use heapless::String;
use matrix_gui::prelude::*;
use multi_mono_font::MultiMonoTextStyle;

use crate::settings::NUM_PROFILES;
use crate::ui::display::{DISPLAY_HEIGHT, RawPixelBytes};
use crate::ui::pages::alt_common::{
    self, CENTER_Y, FONT_LARGE, FONT_LARGE_BASELINE, FONT_LARGE_H, FONT_SMALL, ITEM_MARGIN, LEFT_X,
    ROW_HEIGHT, TEXT_COLOR, TITLE_MARGIN, TITLE_Y,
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
pub fn render<D>(
    display: &mut D,
    position_scaled: i32,
    bounce_position_scaled: i32,
    selected: usize,
    active: u8,
    active_name: &str,
    names: &[[u8; 16]; NUM_PROFILES],
    force_full: bool,
) -> (i32, i32)
where
    D: DrawTarget<Color = Rgb565> + RawPixelBytes,
{
    // Dirty band: full screen on first draw, otherwise only the rows items
    // actually occupy (plus the title).
    let (y0, y1) = if force_full {
        (0, DISPLAY_HEIGHT)
    } else {
        // For 65 items, computing the full occupied_band is wasteful —
        // only items near the selection can be on-screen. Clamp to the
        // window of items that could possibly be visible.
        let window = (DISPLAY_HEIGHT / ROW_HEIGHT + 2) as usize; // ~16
        let lo = selected.saturating_sub(window);
        let hi = (selected + window).min(ITEM_COUNT);
        let (item_y0, item_y1) =
            occupied_band_window(position_scaled, bounce_position_scaled, selected, lo, hi);
        let title_y0 = (TITLE_Y - TITLE_MARGIN).clamp(0, DISPLAY_HEIGHT);
        let title_y1 = (TITLE_Y + TITLE_MARGIN).clamp(0, DISPLAY_HEIGHT);
        (item_y0.min(title_y0), item_y1.max(title_y1))
    };

    alt_common::blit_background_rows(display, y0, y1);
    alt_common::draw_title(display, "PROFILES");

    let selected_item_pos = selected as i32 * ANIM_SCALE;

    // Only generate labels and draw text for items whose y falls on screen.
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

        // Skip items that are fully off-screen — avoids formatting their
        // label string and the (clipped) text draw call.
        if !(-ITEM_MARGIN..=DISPLAY_HEIGHT + ITEM_MARGIN).contains(&y) {
            continue;
        }

        if is_selected {
            alt_common::draw_selection_bar(display, y, FONT_LARGE_BASELINE, FONT_LARGE_H);
        }

        let font = if is_selected { FONT_LARGE } else { FONT_SMALL };
        let style = MultiMonoTextStyle::new(font, TEXT_COLOR);

        if i == BACK_INDEX {
            Text::with_alignment("Back", Point::new(LEFT_X, y), style, Alignment::Left)
                .draw(display)
                .ok();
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
            Text::with_alignment(&line, Point::new(LEFT_X, y), style, Alignment::Left)
                .draw(display)
                .ok();
        }
    }

    (y0, y1)
}

/// Like `alt_common`'s `occupied_band` but only considers items in `lo..hi`
/// to avoid iterating all 65 entries every frame.
fn occupied_band_window(
    position_scaled: i32,
    bounce_position_scaled: i32,
    selected: usize,
    lo: usize,
    hi: usize,
) -> (i32, i32) {
    let mut min_y = i32::MAX;
    let mut max_y = i32::MIN;
    for i in lo..hi {
        let item_pos = i as i32 * ANIM_SCALE;
        let pos = if i == selected {
            bounce_position_scaled
        } else {
            position_scaled
        };
        let y = CENTER_Y + ((item_pos - pos) as i64 * ROW_HEIGHT as i64 / ANIM_SCALE as i64) as i32;
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    if min_y > max_y {
        return (0, 0);
    }
    (
        (min_y - ITEM_MARGIN).clamp(0, DISPLAY_HEIGHT),
        (max_y + ITEM_MARGIN).clamp(0, DISPLAY_HEIGHT),
    )
}
