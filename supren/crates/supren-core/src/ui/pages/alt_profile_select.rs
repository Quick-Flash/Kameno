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

use embedded_graphics::prelude::*;
use embedded_graphics::text::Alignment;
use heapless::String;
use matrix_gui::prelude::*;

use crate::settings::NUM_PROFILES;
use crate::ui::command_pipeline::render_via_commands;
use crate::ui::display::{DISPLAY_HEIGHT, DISPLAY_WIDTH, RawPixelBytes};
use crate::ui::pages::alt_common::{
    self, CENTER_Y, FONT_LARGE, FONT_LARGE_BASELINE, FONT_LARGE_H, FONT_SMALL, ITEM_MARGIN, LEFT_X,
    ROW_HEIGHT, TEXT_COLOR, TITLE_MARGIN, TITLE_Y,
};

/// Total items: 64 profiles + Back.
pub const ITEM_COUNT: usize = NUM_PROFILES + 1;

/// Rendering overhaul Phase 3: title, "Back", and every unselected
/// (`FONT_SMALL`) line each get their own `render_via_commands` call
/// (see `alt_common::render_list`'s doc comment for why not one batched
/// call). The *selected* line (`FONT_LARGE`, up to 20 characters) is
/// split further still, one character at a time via
/// `alt_common::draw_monospace_via_commands` — measured as one
/// whole-string call it cost ~988 commands (~31KB), too close to this
/// project's known-dangerous size; per-glyph bounds it to the single
/// densest character instead. This constant is shared by both paths and
/// sized against the worse of the two measured bounds — see
/// `profile_select_command_pipeline_tests`.
const PROFILE_SELECT_MAX_COMMANDS: usize = 520;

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
    glyph_cache: &mut alt_common::AltGlyphCache,
    position_scaled: i32,
    bounce_position_scaled: i32,
    selected: usize,
    active: u8,
    active_name: &str,
    names: &[[u8; 16]; NUM_PROFILES],
    force_full: bool,
) -> (i32, i32)
where
    D: RawPixelBytes,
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
    render_via_commands::<_, PROFILE_SELECT_MAX_COMMANDS>(
        display,
        DISPLAY_WIDTH,
        DISPLAY_HEIGHT,
        |sink| alt_common::draw_title_cached(sink, glyph_cache, "PROFILES"),
    );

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
        let (font_id, char_w) = if is_selected {
            (alt_common::FONT_LARGE_ID, alt_common::FONT_LARGE_CHAR_W)
        } else {
            (alt_common::FONT_SMALL_ID, alt_common::FONT_SMALL_CHAR_W)
        };

        if i == BACK_INDEX {
            render_via_commands::<_, PROFILE_SELECT_MAX_COMMANDS>(
                display,
                DISPLAY_WIDTH,
                DISPLAY_HEIGHT,
                |sink| {
                    supren_render::draw_str_cached(
                        sink,
                        glyph_cache,
                        font,
                        font_id,
                        "Back",
                        Point::new(LEFT_X, y),
                        char_w,
                        TEXT_COLOR,
                    );
                },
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
            if is_selected {
                // Up to 20 characters at `FONT_LARGE` — measured as one
                // whole-string command batch, this is where
                // `PROFILE_SELECT_MAX_COMMANDS` would have needed to
                // land in the danger zone this crate's own `Blit`-borrow
                // fix had just climbed out of (see
                // `alt_common::draw_monospace_via_commands`'s doc
                // comment). Split per glyph instead.
                alt_common::draw_monospace_via_commands::<_, PROFILE_SELECT_MAX_COMMANDS>(
                    display,
                    glyph_cache,
                    alt_common::FONT_LARGE_ID,
                    &line,
                    Point::new(LEFT_X, y),
                    alt_common::FONT_LARGE_CHAR_W,
                    Alignment::Left,
                    font,
                );
            } else {
                render_via_commands::<_, PROFILE_SELECT_MAX_COMMANDS>(
                    display,
                    DISPLAY_WIDTH,
                    DISPLAY_HEIGHT,
                    |sink| {
                        supren_render::draw_str_cached(
                            sink,
                            glyph_cache,
                            font,
                            font_id,
                            &line,
                            Point::new(LEFT_X, y),
                            char_w,
                            TEXT_COLOR,
                        );
                    },
                );
            }
        }
    }

    (y0, y1)
}

/// Real strip/DMA-window entry point (rendering overhaul's literal
/// Phase 5) — see `alt_common::render_list_strip`'s doc comment for the
/// general pattern. Same layout as [`render`] but uses windowed
/// rendering calls and skips items whose Y doesn't intersect the window.
#[allow(clippy::too_many_arguments)]
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut alt_common::AltGlyphCache,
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

    alt_common::blit_background_rows_windowed(display, window_y0, window_height);

    let title_y0 = TITLE_Y - TITLE_MARGIN;
    let title_y1 = TITLE_Y + TITLE_MARGIN;
    if title_y1 > window_y0 && title_y0 < window_y1 {
        alt_common::draw_title_direct(display, glyph_cache, "PROFILES", window_y0, window_height);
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
            alt_common::draw_selection_bar_windowed(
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
            (alt_common::FONT_LARGE_ID, alt_common::FONT_LARGE_CHAR_W)
        } else {
            (alt_common::FONT_SMALL_ID, alt_common::FONT_SMALL_CHAR_W)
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
                alt_common::TEXT_COLOR,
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
                alt_common::TEXT_COLOR,
            );
        }
    }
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

#[cfg(test)]
mod profile_select_command_pipeline_tests {
    use embedded_graphics::pixelcolor::Rgb565;
    use embedded_graphics::text::Text;
    use lcd_async::raw_framebuf::RawFrameBuf;
    use multi_mono_font::MultiMonoTextStyle;

    use super::*;
    use crate::ui::command_pipeline::command_count_for;
    use crate::ui::display::DISPLAY_HEIGHT as FB_H;

    const FB_BYTES: usize = DISPLAY_WIDTH as usize * DISPLAY_HEIGHT as usize * 2;

    /// Every visible item's line is its own `render_via_commands` call
    /// now (see `PROFILE_SELECT_MAX_COMMANDS`'s doc comment), so the
    /// bound to check is the single longest line — a fully-populated
    /// 16-byte name at `FONT_LARGE` (the selected item's font).
    #[test]
    fn longest_line_command_count_is_known_and_bounded() {
        // Whole-string batch, for comparison/documentation only — NOT
        // what `render` actually does for the selected (FONT_LARGE) line
        // anymore (see `PROFILE_SELECT_MAX_COMMANDS`'s doc comment).
        // Kept here so the ~988 number this module doc cites stays
        // honest if fonts/format ever change.
        const PROBE_CAPACITY: usize = 2048;
        let mut line: String<24> = String::new();
        let _ = write!(line, "*{:>2} ", 63);
        let _ = line.push_str("AAAAAAAAAAAAAAAA");
        let whole_line_style = MultiMonoTextStyle::new(FONT_LARGE, TEXT_COLOR);
        let whole_line_count = command_count_for::<PROBE_CAPACITY>(|sink| {
            Text::with_alignment(
                &line,
                Point::new(LEFT_X, 100),
                whole_line_style,
                Alignment::Left,
            )
            .draw(sink)
            .ok();
        });
        assert!(
            whole_line_count > PROFILE_SELECT_MAX_COMMANDS,
            "whole-string batching for the selected line no longer exceeds \
             PROFILE_SELECT_MAX_COMMANDS ({whole_line_count} commands) — the \
             per-glyph split in `render` may no longer be necessary, but don't \
             revert it without re-deriving this from a real measurement first"
        );

        // What `render` actually uses for the selected line: the single
        // densest printable ASCII glyph at `FONT_LARGE`, one character
        // at a time.
        let mut worst_glyph = 0usize;
        for code in 32u8..127 {
            let ch = code as char;
            let mut buf = [0u8; 4];
            let s = ch.encode_utf8(&mut buf);
            let count = command_count_for::<PROBE_CAPACITY>(|sink| {
                Text::with_alignment(
                    s,
                    Point::new(LEFT_X, 100),
                    whole_line_style,
                    Alignment::Left,
                )
                .draw(sink)
                .ok();
            });
            worst_glyph = worst_glyph.max(count);
        }
        assert!(
            worst_glyph <= PROFILE_SELECT_MAX_COMMANDS,
            "densest single FONT_LARGE glyph produced {worst_glyph} commands — re-measure \
             and update PROFILE_SELECT_MAX_COMMANDS if this genuinely grew"
        );
        assert!(worst_glyph > 0, "must have drawn something");
    }

    #[test]
    fn render_matches_direct_draw_pixel_for_pixel() {
        let mut names = [[0u8; 16]; NUM_PROFILES];
        names[3] = *b"Profile Three!!!";
        let active = 3u8;
        let active_name = "Profile Three!!!";
        let selected = 3usize;
        let position_scaled = selected as i32 * ANIM_SCALE;
        let bounce_position_scaled = position_scaled;

        let mut direct_bytes = [0u8; FB_BYTES];
        {
            let mut fbuf = RawFrameBuf::<Rgb565, _>::new(
                &mut direct_bytes[..],
                DISPLAY_WIDTH as usize,
                FB_H as usize,
            );
            alt_common::blit_background_rows(&mut fbuf, 0, FB_H);
            alt_common::draw_title(&mut fbuf, "PROFILES");
            let selected_item_pos = selected as i32 * ANIM_SCALE;
            for i in 0..ITEM_COUNT {
                let item_pos = i as i32 * ANIM_SCALE;
                let is_selected = item_pos == selected_item_pos;
                let pos = if is_selected {
                    bounce_position_scaled
                } else {
                    position_scaled
                };
                let y = CENTER_Y
                    + ((item_pos - pos) as i64 * ROW_HEIGHT as i64 / ANIM_SCALE as i64) as i32;
                if !(-ITEM_MARGIN..=FB_H + ITEM_MARGIN).contains(&y) {
                    continue;
                }
                if is_selected {
                    alt_common::draw_selection_bar(&mut fbuf, y, FONT_LARGE_BASELINE, FONT_LARGE_H);
                }
                let font = if is_selected { FONT_LARGE } else { FONT_SMALL };
                let style = MultiMonoTextStyle::new(font, TEXT_COLOR);
                if i == BACK_INDEX {
                    Text::with_alignment("Back", Point::new(LEFT_X, y), style, Alignment::Left)
                        .draw(&mut fbuf)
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
                        .draw(&mut fbuf)
                        .ok();
                }
            }
        }

        let mut command_bytes = [0u8; FB_BYTES];
        {
            let mut fbuf = RawFrameBuf::<Rgb565, _>::new(
                &mut command_bytes[..],
                DISPLAY_WIDTH as usize,
                FB_H as usize,
            );
            let mut glyph_cache = alt_common::AltGlyphCache::new();
            render(
                &mut fbuf,
                &mut glyph_cache,
                position_scaled,
                bounce_position_scaled,
                selected,
                active,
                active_name,
                &names,
                true,
            );
        }

        assert!(
            direct_bytes.iter().eq(command_bytes.iter()),
            "command-pipeline profile-select render must match the direct-draw path exactly"
        );
    }
}
