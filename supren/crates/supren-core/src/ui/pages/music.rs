/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! UI version of `music` — a browsable list of `/MUSIC` tracks (plus
//! "Shuffle All"/"Back") and a "now playing" sub-view with shuffle/skip
//! controls. See `common`'s module doc for the shared mechanics this
//! delegates to, and `profile_select.rs` for the windowed-list pattern this
//! copies (dynamic item count, only on-screen rows formatted/drawn).

use core::fmt::Write as _;

use embedded_graphics::prelude::*;
use heapless::String;
use matrix_gui::animation::ANIM_SCALE;

use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common::{
    self, CENTER_Y, FONT_LARGE, FONT_LARGE_BASELINE, FONT_LARGE_H, FONT_SMALL, ITEM_MARGIN, LEFT_X,
    ROW_HEIGHT, TITLE_MARGIN, TITLE_Y,
};
use supren_protocol::file_ops::{FILE_LIST_PAGE_MAX, FILE_NAME_MAX_LEN};

/// Renders a track name, trimming trailing `\0` padding.
fn push_name(out: &mut String<40>, bytes: &[u8]) {
    let Ok(s) = core::str::from_utf8(bytes) else {
        return;
    };
    let _ = out.push_str(s.trim_end_matches('\0'));
}

#[allow(clippy::too_many_arguments)]
pub fn render_strip_browse<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    position_scaled: i32,
    bounce_position_scaled: i32,
    selected: usize,
    track_names: &[[u8; FILE_NAME_MAX_LEN]; FILE_LIST_PAGE_MAX],
    track_lens: &[u8; FILE_LIST_PAGE_MAX],
    track_count: usize,
    now_playing_name: &[u8],
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    let window_y1 = window_y0 + window_height;
    let shuffle_all_idx = track_count;
    let back_idx = track_count + 1;
    let item_count = track_count + 2;

    common::blit_background_rows_windowed(display, window_y0, window_height);

    let title_y0 = TITLE_Y - TITLE_MARGIN;
    let title_y1 = TITLE_Y + TITLE_MARGIN;
    if title_y1 > window_y0 && title_y0 < window_y1 {
        common::draw_title_direct(display, glyph_cache, "MUSIC", window_y0, window_height);
    }

    let selected_item_pos = selected as i32 * ANIM_SCALE;

    #[allow(clippy::needless_range_loop)]
    for i in 0..item_count {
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

        let mut line: String<40> = String::new();
        if i == back_idx {
            let _ = line.push_str("Back");
        } else if i == shuffle_all_idx {
            let _ = line.push_str("Shuffle All");
        } else {
            let name = &track_names[i][..track_lens[i] as usize];
            let is_playing = name == now_playing_name;
            let _ = line.push(if is_playing { '>' } else { ' ' });
            let _ = line.push(' ');
            push_name(&mut line, name);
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

pub fn render_now_playing<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    name: &[u8],
    playing: bool,
    shuffle: bool,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    common::render_static_strip(display, glyph_cache, "MUSIC", window_y0, window_height);

    let mut name_line: String<40> = String::new();
    if playing {
        push_name(&mut name_line, name);
    } else {
        let _ = name_line.push_str("Not playing");
    }
    let name_x = 120 - (name_line.chars().count() as i32 * common::FONT_LARGE_CHAR_W) / 2;
    supren_render::draw_str_cached_direct(
        display,
        window_y0,
        window_height,
        glyph_cache,
        FONT_LARGE,
        common::FONT_LARGE_ID,
        &name_line,
        Point::new(name_x, CENTER_Y),
        common::FONT_LARGE_CHAR_W,
        common::TEXT_COLOR,
    );

    let mut status_line: String<40> = String::new();
    let _ = write!(
        status_line,
        "Shuffle: {}",
        if shuffle { "on" } else { "off" }
    );
    let status_x = 120 - (status_line.chars().count() as i32 * common::FONT_SMALL_CHAR_W) / 2;
    supren_render::draw_str_cached_direct(
        display,
        window_y0,
        window_height,
        glyph_cache,
        FONT_SMALL,
        common::FONT_SMALL_ID,
        &status_line,
        Point::new(status_x, CENTER_Y + ROW_HEIGHT),
        common::FONT_SMALL_CHAR_W,
        common::TEXT_COLOR,
    );

    let hint = "Y shuffle   X next   Back list";
    let hint_x = 120 - (hint.chars().count() as i32 * common::FONT_SMALL_CHAR_W) / 2;
    supren_render::draw_str_cached_direct(
        display,
        window_y0,
        window_height,
        glyph_cache,
        FONT_SMALL,
        common::FONT_SMALL_ID,
        hint,
        Point::new(hint_x, CENTER_Y + ROW_HEIGHT * 3),
        common::FONT_SMALL_CHAR_W,
        common::TEXT_COLOR,
    );
}
