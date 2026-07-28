/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! UI version of `settings_group` — see `common`'s module doc
//! for the shared visual style.
//!
//! Displays each group's settings (or its category list for bucketed
//! groups) as a scrollable menu list with name on the left and
//! formatted value on the right. Editing uses the same `sgrp_*` state
//! and field-adjust logic as the standard page — only the navigation
//! and rendering differ.
//!
//! Adds a visible "Back" item at the end of every list (same pattern
//! as `profile_select` / `nav_menu`). The standard page relies
//! on the left-button `MenuBack` gesture alone.

use core::fmt::Write as _;

use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::text::{Alignment, Text};
use heapless::String;
use matrix_gui::prelude::*;
use multi_mono_font::MultiMonoTextStyle;
use multi_mono_font::ascii::FONT_9X15;
use supren_protocol::entity::{DataType, SettingDescriptor};

use crate::settings::{GlobalSettings, Profile};
use crate::ui::command_pipeline::render_via_commands;
use crate::ui::display::{DISPLAY_HEIGHT, DISPLAY_WIDTH, RawPixelBytes};
use crate::ui::pages::common::{
    self, CENTER_Y, FONT_LARGE, FONT_LARGE_CHAR_W, FONT_SMALL, ITEM_MARGIN, LEFT_X, ROW_HEIGHT,
    TEXT_COLOR, TITLE_MARGIN, TITLE_Y,
};

use crate::ui::pages::settings_group_data;

const FONT_MED: UiFont<'static> = &[&FONT_9X15];
const FONT_MED_CHAR_W: i32 = 9;
const FONT_MED_H: i32 = 15;

/// Rendering overhaul Phase 8 (design doc Section 7.3, items 1-2):
/// `render_strip` is called once per dirty strip (up to `NUM_STRIPS`
/// times per frame in the display task's per-strip loop), and each call
/// used to re-derive the same descriptor lookups (`nth_writable`/
/// `nth_in_category`) and category list (`categories`) from scratch —
/// identical work redone on every strip an item happens to overlap
/// (an item can appear in 1-3 overlapping strips, per `ITEM_MARGIN`'s
/// own doc comment). This cache holds that resolution for one
/// strip-render frame; [`rebuild_strip_cache`] is called once, before
/// the per-strip loop starts (`UiRenderer::prepare_strip_frame`), and
/// every subsequent `render_strip` call in that frame just reads it.
///
/// Deliberately does **not** cache formatted *values* (`fmt_value`/
/// `fmt_edit_value`) — those are cheap string formatting, not a
/// table scan, and (for the editing row) depend on `edit_bytes`, which
/// the cache has no natural invalidation hook for. Only the descriptor
/// *lookup* (the actual `O(n)` scan over the shared descriptor table)
/// is cached.
///
/// Sized generously relative to the real descriptor table (a dozen or
/// so entries today) — `Option<&'static SettingDescriptor>` is a single
/// pointer (4 bytes on this target, niche-optimized since references are
/// non-null), so even a generous bound costs well under 200 bytes.
const MAX_SGRP_ITEMS: usize = 32;

pub struct SgrpStripCache {
    cat_items: heapless::Vec<(&'static str, usize), { settings_group_data::MAX_CATEGORIES }>,
    items: heapless::Vec<Option<&'static SettingDescriptor>, MAX_SGRP_ITEMS>,
    in_categories: bool,
    /// `(group_id, category)` this cache was built for — a `render_strip`
    /// call whose own `(group_id, category)` doesn't match falls back to
    /// direct (uncached) lookups rather than risk showing stale data;
    /// this should never actually happen if `prepare_strip_frame` is
    /// always called before the per-strip loop, but a display-task bug
    /// here should degrade to "slower," never "wrong."
    built_for: Option<(u8, Option<&'static str>)>,
}

impl SgrpStripCache {
    pub const fn new() -> Self {
        Self {
            cat_items: heapless::Vec::new(),
            items: heapless::Vec::new(),
            in_categories: false,
            built_for: None,
        }
    }
}

impl Default for SgrpStripCache {
    fn default() -> Self {
        Self::new()
    }
}

/// Rebuilds `cache` for `(group_id, category)` — see [`SgrpStripCache`]'s
/// own doc comment. Call once per strip-render frame, before the
/// per-strip loop, not once per strip.
pub fn rebuild_strip_cache(
    cache: &mut SgrpStripCache,
    descs: &'static [SettingDescriptor],
    group_id: u8,
    category: Option<&'static str>,
    total_items: usize,
) {
    let in_categories = category.is_none() && settings_group_data::use_categories(descs, group_id);
    cache.in_categories = in_categories;
    cache.items.clear();
    if in_categories {
        cache.cat_items = settings_group_data::categories(descs, group_id);
    } else {
        cache.cat_items.clear();
        // Every item except the trailing "Back" entry (see `item_count`)
        // resolves to a real descriptor.
        for i in 0..total_items.saturating_sub(1) {
            let desc = if let Some(cat) = category {
                settings_group_data::nth_in_category(descs, group_id, cat, i)
            } else {
                settings_group_data::nth_writable(descs, group_id, i)
            };
            if cache.items.push(desc).is_err() {
                break; // Exceeded MAX_SGRP_ITEMS — see this const's doc comment.
            }
        }
    }
    cache.built_for = Some((group_id, category));
}

/// Rendering overhaul Phase 3: shared bound for every `render_via_commands`
/// call on this page. The selected row (`FONT_MED`, up to a 20-char
/// decorated value) draws through `draw_row_text` below, which — like
/// `profile_select`'s selected line — splits per glyph via
/// `common::draw_monospace_via_commands` rather than batching the
/// whole string, for the same measured reason (a long string at a
/// large-ish font risked landing back in this project's known-dangerous
/// transient-stack range). Unselected (`FONT_SMALL`) rows and the
/// per-row translucent bars are each their own small call too, same
/// discipline as `render_list`, just never split per glyph — measured
/// safely under this bound as a whole string. See
/// `settings_group_command_pipeline_tests` for the real numbers.
const SETTINGS_GROUP_MAX_COMMANDS: usize = 520;

// Next free glyph-cache font id after `common`'s `FONT_SMALL_ID`/
// `FONT_LARGE_ID` (0/1) — this page's own `FONT_MED`.
const FONT_MED_ID: u8 = 2;

/// Draws one row's worth of text: split per glyph through
/// `common::draw_monospace_via_commands` when `is_selected` (the
/// `FONT_MED` row, which can be long enough to matter — see
/// `SETTINGS_GROUP_MAX_COMMANDS`'s doc comment), otherwise one plain
/// `render_via_commands` call for the whole (short, `FONT_SMALL`)
/// string.
#[allow(clippy::too_many_arguments)]
fn draw_row_text<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    text: &str,
    anchor: Point,
    alignment: Alignment,
    font: UiFont<'static>,
    is_selected: bool,
) where
    D: RawPixelBytes,
{
    if is_selected {
        common::draw_monospace_via_commands::<_, SETTINGS_GROUP_MAX_COMMANDS>(
            display,
            glyph_cache,
            FONT_MED_ID,
            text,
            anchor,
            FONT_MED_CHAR_W,
            alignment,
            font,
        );
    } else {
        // Unselected rows are always `FONT_SMALL` (see this fn's callers
        // in `render` — `font` is only ever `FONT_MED` when `is_selected`).
        // Whole string in one call, same as before caching existed — one
        // `render_via_commands` call, now drawing each glyph through the
        // shared cache instead of `Text::with_alignment` directly.
        let start = common::resolve_monospace_left_start(
            anchor,
            text,
            common::FONT_SMALL_CHAR_W,
            alignment,
        );
        render_via_commands::<_, SETTINGS_GROUP_MAX_COMMANDS>(
            display,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                supren_render::draw_str_cached(
                    sink,
                    glyph_cache,
                    font,
                    common::FONT_SMALL_ID,
                    text,
                    start,
                    common::FONT_SMALL_CHAR_W,
                    TEXT_COLOR,
                );
            },
        );
    }
}

/// Strip-local variant of [`draw_row_text`] — same per-glyph split for
/// selected rows, just rendered via windowed calls.
#[allow(clippy::too_many_arguments)]
fn draw_row_text_windowed<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    text: &str,
    anchor: Point,
    alignment: Alignment,
    font: UiFont<'static>,
    is_selected: bool,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    let (font_id, char_w) = if is_selected {
        (FONT_MED_ID, FONT_MED_CHAR_W)
    } else {
        (common::FONT_SMALL_ID, common::FONT_SMALL_CHAR_W)
    };
    let start = common::resolve_monospace_left_start(anchor, text, char_w, alignment);
    supren_render::draw_str_cached_direct(
        display,
        window_y0,
        window_height,
        glyph_cache,
        font,
        font_id,
        text,
        start,
        char_w,
        TEXT_COLOR,
    );
}

// `FONT_9X15`'s `baseline` field — see `common::draw_selection_bar`'s
// doc comment for why the row/cursor highlight boxes need this (not just
// `FONT_MED_H`) to actually center on the glyphs.
const FONT_MED_BASELINE: i32 = 11;
const VALUE_RIGHT_X: i32 = DISPLAY_WIDTH - LEFT_X;
// The "now editing" row indicator — same darkening direction and tint as
// `common::SEL_BAR_TINT` (the plain-selection bar every alt list page
// shares), just a heavier alpha so the two states stay visually distinct.
// Text color never changes between "selected" and "selected, editing" —
// only this bar's presence/alpha does.
const EDIT_BAR_TINT: Rgb565 = common::SEL_BAR_TINT;
const EDIT_BAR_ALPHA_PCT: u32 = 45;
// The per-character block cursor within a text field: opaque (it's a
// caret, not a row-level state indicator), a filled box the full glyph
// height with the character redrawn on top in a contrasting color.
const CURSOR_BOX_COLOR: Rgb565 = TEXT_COLOR;
const CURSOR_TEXT_COLOR: Rgb565 = Rgb565::new(2, 4, 2);

/// Total items for the current view (settings/categories + Back).
pub fn item_count(descs: &[SettingDescriptor], group: u8, category: Option<&str>) -> usize {
    let n = if let Some(cat) = category {
        settings_group_data::count_in_category(descs, group, cat)
    } else if settings_group_data::use_categories(descs, group) {
        settings_group_data::categories(descs, group).len()
    } else {
        settings_group_data::count_writable(descs, group)
    };
    n + 1 // + Back
}

/// Index of the "Back" item.
pub fn back_index(total: usize) -> usize {
    total.saturating_sub(1)
}

#[allow(clippy::too_many_arguments)]
pub fn render<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    group_id: u8,
    category: Option<&'static str>,
    descs: &[SettingDescriptor],
    gs: &GlobalSettings,
    profile: &Profile,
    hw_bytes: &[u8],
    position_scaled: i32,
    bounce_position_scaled: i32,
    selected: usize,
    total_items: usize,
    editing: bool,
    edit_bytes: &[u8; settings_group_data::EDIT_BYTES_LEN],
    edit_cursor: usize,
    cursor_blink_on: bool,
    force_full: bool,
) -> (i32, i32)
where
    D: RawPixelBytes,
{
    let in_categories = category.is_none() && settings_group_data::use_categories(descs, group_id);

    // Dirty-band calculation.
    let (y0, y1) = if force_full {
        (0, DISPLAY_HEIGHT)
    } else {
        let (item_y0, item_y1) = common::occupied_band(
            total_items,
            selected,
            position_scaled,
            bounce_position_scaled,
        );
        let title_y0 = (TITLE_Y - TITLE_MARGIN).clamp(0, DISPLAY_HEIGHT);
        let title_y1 = (TITLE_Y + TITLE_MARGIN).clamp(0, DISPLAY_HEIGHT);
        (item_y0.min(title_y0), item_y1.max(title_y1))
    };

    common::blit_background_rows(display, y0, y1);

    // Title
    let mut title: String<24> = String::new();
    let _ = title.push_str(settings_group_data::group_title(group_id));
    if let Some(cat) = category {
        let _ = title.push_str(": ");
        for c in cat.chars() {
            let _ = title.push(c.to_ascii_uppercase());
        }
    }
    // Unlike every other UI page's title (all short, fixed strings —
    // "ABOUT", "MENU", "CPU USAGE", ...), this one is built at runtime
    // from a group name plus an optional ": CATEGORY" suffix and can run
    // well past 15 characters ("GLOBAL SETTINGS" alone already measured
    // ~700+ commands as one whole-string batch — silently overflowed
    // `SETTINGS_GROUP_MAX_COMMANDS`, dropping ink pixels, before this was
    // caught by the byte-identical regression test). Splitting per glyph
    // avoids needing to re-measure every time a group/category name
    // changes, same reasoning as the selected row's own split.
    common::draw_monospace_via_commands::<_, SETTINGS_GROUP_MAX_COMMANDS>(
        display,
        glyph_cache,
        common::FONT_LARGE_ID,
        &title,
        Point::new(DISPLAY_WIDTH / 2, TITLE_Y),
        FONT_LARGE_CHAR_W,
        Alignment::Center,
        FONT_LARGE,
    );

    // Struct bytes for value formatting.
    let gs_bytes: &[u8] = unsafe {
        core::slice::from_raw_parts(
            core::ptr::from_ref(gs) as *const u8,
            core::mem::size_of::<GlobalSettings>(),
        )
    };
    let prof_bytes: &[u8] = unsafe {
        core::slice::from_raw_parts(
            core::ptr::from_ref(profile) as *const u8,
            core::mem::size_of::<Profile>(),
        )
    };
    let struct_bytes: &[u8] = match group_id {
        0 => gs_bytes,
        1 => prof_bytes,
        _ => hw_bytes,
    };

    let selected_item_pos = selected as i32 * ANIM_SCALE;
    let back_idx = back_index(total_items);

    let cat_items = if in_categories {
        Some(settings_group_data::categories(descs, group_id))
    } else {
        None
    };

    #[allow(clippy::needless_range_loop)]
    for i in 0..total_items {
        let item_pos = i as i32 * ANIM_SCALE;
        let is_selected = item_pos == selected_item_pos;

        let pos = if is_selected {
            bounce_position_scaled
        } else {
            position_scaled
        };
        let y = CENTER_Y + ((item_pos - pos) as i64 * ROW_HEIGHT as i64 / ANIM_SCALE as i64) as i32;

        if !(-ITEM_MARGIN..=DISPLAY_HEIGHT + ITEM_MARGIN).contains(&y) {
            continue;
        }

        let is_editing_this = is_selected && editing;
        let font = if is_selected { FONT_MED } else { FONT_SMALL };

        // Translucent bar under the whole row, drawn before any of this
        // row's text so nothing needs redrawing on top of it. Every
        // selected row gets one (not just while editing) — text color and
        // the bigger font alone didn't read clearly enough against the
        // busy photo background. Editing uses a darker/heavier tint than
        // plain selection so the two states stay visually distinct.
        if is_editing_this {
            let top = y - FONT_MED_BASELINE;
            common::draw_translucent_bar(
                display,
                top - 1,
                top + FONT_MED_H + 1,
                EDIT_BAR_TINT,
                EDIT_BAR_ALPHA_PCT,
            );
        } else if is_selected {
            common::draw_selection_bar(display, y, FONT_MED_BASELINE, FONT_MED_H);
        }

        if i == back_idx {
            draw_row_text(
                display,
                glyph_cache,
                "Back",
                Point::new(LEFT_X, y),
                Alignment::Left,
                font,
                is_selected,
            );
        } else if let Some(ref cats) = cat_items {
            // Category list item: "category_name   count"
            if let Some((name, count)) = cats.get(i) {
                draw_row_text(
                    display,
                    glyph_cache,
                    name,
                    Point::new(LEFT_X, y),
                    Alignment::Left,
                    font,
                    is_selected,
                );
                let mut val: String<8> = String::new();
                let _ = write!(val, "{}", count);
                draw_row_text(
                    display,
                    glyph_cache,
                    &val,
                    Point::new(VALUE_RIGHT_X, y),
                    Alignment::Right,
                    font,
                    is_selected,
                );
            }
        } else {
            // Settings item: "name   value"
            let desc = if let Some(cat) = category {
                settings_group_data::nth_in_category(descs, group_id, cat, i)
            } else {
                settings_group_data::nth_writable(descs, group_id, i)
            };
            if let Some(desc) = desc {
                let name = if category.is_some() {
                    settings_group_data::name_within_category(desc.name)
                } else {
                    settings_group_data::short_name(desc.name)
                };
                draw_row_text(
                    display,
                    glyph_cache,
                    name,
                    Point::new(LEFT_X, y),
                    Alignment::Left,
                    font,
                    is_selected,
                );

                let mut val: String<16> = String::new();
                let is_text = desc.data_type() == DataType::Bytes;
                if is_editing_this {
                    settings_group_data::fmt_edit_value(desc, edit_bytes, &mut val);

                    if is_text {
                        // Text field: draw value left-aligned at a fixed
                        // position, with a block cursor over the character
                        // at `edit_cursor`. The block is always drawn while
                        // `cursor_blink_on` is set — which is itself always
                        // true once a character is locked in for value
                        // adjustment (`sgrp_edit_char_selected`) and only
                        // blinks (~500ms) while just moving between
                        // character positions — so the cursor reads as a
                        // steady "this is what you're editing" highlight
                        // once selected, not a flicker.
                        let text_x = DISPLAY_WIDTH / 2;
                        draw_row_text(
                            display,
                            glyph_cache,
                            &val,
                            Point::new(text_x, y),
                            Alignment::Left,
                            font,
                            is_selected,
                        );
                        if cursor_blink_on {
                            let cx = text_x + edit_cursor as i32 * FONT_MED_CHAR_W;
                            let box_y = y - FONT_MED_BASELINE - 1;
                            // One fill per cursor box — a single
                            // `DrawCommand::Rect` regardless of size, so
                            // this never needs the per-glyph split
                            // `draw_row_text` uses.
                            render_via_commands::<_, SETTINGS_GROUP_MAX_COMMANDS>(
                                display,
                                DISPLAY_WIDTH,
                                DISPLAY_HEIGHT,
                                |sink| {
                                    Rectangle::new(
                                        Point::new(cx, box_y),
                                        Size::new(FONT_MED_CHAR_W as u32, (FONT_MED_H + 2) as u32),
                                    )
                                    .into_styled(
                                        PrimitiveStyleBuilder::new()
                                            .fill_color(CURSOR_BOX_COLOR)
                                            .build(),
                                    )
                                    .draw(sink)
                                    .ok();
                                },
                            );

                            let cursor_byte = edit_bytes[edit_cursor];
                            let cursor_char = if cursor_byte == 0 {
                                ' '
                            } else {
                                cursor_byte as char
                            };
                            let mut cursor_str: String<1> = String::new();
                            let _ = cursor_str.push(cursor_char);
                            // A single glyph — always safe as one whole
                            // (unsplit) call regardless of font.
                            render_via_commands::<_, SETTINGS_GROUP_MAX_COMMANDS>(
                                display,
                                DISPLAY_WIDTH,
                                DISPLAY_HEIGHT,
                                |sink| {
                                    Text::with_alignment(
                                        &cursor_str,
                                        Point::new(cx, y),
                                        MultiMonoTextStyle::new(FONT_MED, CURSOR_TEXT_COLOR),
                                        Alignment::Left,
                                    )
                                    .draw(sink)
                                    .ok();
                                },
                            );
                        }
                    } else {
                        // Numeric/enum/bool: wrap value in chevrons.
                        let mut decorated: String<20> = String::new();
                        let _ = decorated.push_str("< ");
                        let _ = decorated.push_str(&val);
                        let _ = decorated.push_str(" >");
                        draw_row_text(
                            display,
                            glyph_cache,
                            &decorated,
                            Point::new(VALUE_RIGHT_X, y),
                            Alignment::Right,
                            font,
                            is_selected,
                        );
                    }
                } else {
                    if !struct_bytes.is_empty() {
                        settings_group_data::fmt_value(desc, struct_bytes, &mut val);
                    }
                    draw_row_text(
                        display,
                        glyph_cache,
                        &val,
                        Point::new(VALUE_RIGHT_X, y),
                        Alignment::Right,
                        font,
                        is_selected,
                    );
                }
            }
        }
    }

    (y0, y1)
}

/// Real strip/DMA-window entry point (rendering overhaul's literal
/// Phase 5) — see `common::render_list_strip`'s doc comment for the
/// general pattern. Same layout as [`render`] but uses windowed
/// rendering calls.
#[allow(clippy::too_many_arguments)]
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    strip_cache: &SgrpStripCache,
    group_id: u8,
    category: Option<&'static str>,
    descs: &[SettingDescriptor],
    gs: &GlobalSettings,
    profile: &Profile,
    hw_bytes: &[u8],
    position_scaled: i32,
    bounce_position_scaled: i32,
    selected: usize,
    total_items: usize,
    editing: bool,
    edit_bytes: &[u8; settings_group_data::EDIT_BYTES_LEN],
    edit_cursor: usize,
    cursor_blink_on: bool,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    use crate::ui::command_pipeline::render_via_commands_windowed;

    let window_y1 = window_y0 + window_height;
    // `strip_cache` is rebuilt once per strip-render frame by
    // `UiRenderer::prepare_strip_frame` (see `SgrpStripCache`'s own doc
    // comment) — falls back to direct (uncached) lookups if it wasn't
    // built for this exact `(group_id, category)`, which should never
    // happen in practice but must never show wrong data if it does.
    let cache_valid = strip_cache.built_for == Some((group_id, category));
    let in_categories = if cache_valid {
        strip_cache.in_categories
    } else {
        category.is_none() && settings_group_data::use_categories(descs, group_id)
    };

    common::blit_background_rows_windowed(display, window_y0, window_height);

    // Struct bytes for value formatting.
    let gs_bytes: &[u8] = unsafe {
        core::slice::from_raw_parts(
            core::ptr::from_ref(gs) as *const u8,
            core::mem::size_of::<GlobalSettings>(),
        )
    };
    let prof_bytes: &[u8] = unsafe {
        core::slice::from_raw_parts(
            core::ptr::from_ref(profile) as *const u8,
            core::mem::size_of::<Profile>(),
        )
    };
    let struct_bytes: &[u8] = match group_id {
        0 => gs_bytes,
        1 => prof_bytes,
        _ => hw_bytes,
    };

    let selected_item_pos = selected as i32 * ANIM_SCALE;
    let back_idx = back_index(total_items);

    let fallback_cats;
    let cat_items: Option<
        &heapless::Vec<(&'static str, usize), { settings_group_data::MAX_CATEGORIES }>,
    > = if in_categories {
        if cache_valid {
            Some(&strip_cache.cat_items)
        } else {
            fallback_cats = settings_group_data::categories(descs, group_id);
            Some(&fallback_cats)
        }
    } else {
        None
    };

    // Title
    let mut title: String<24> = String::new();
    let _ = title.push_str(settings_group_data::group_title(group_id));
    if let Some(cat) = category {
        let _ = title.push_str(": ");
        for c in cat.chars() {
            let _ = title.push(c.to_ascii_uppercase());
        }
    }
    let title_top = TITLE_Y - TITLE_MARGIN;
    let title_bot = TITLE_Y + TITLE_MARGIN;
    if title_bot > window_y0 && title_top < window_y1 {
        common::draw_monospace_via_commands_windowed::<_, SETTINGS_GROUP_MAX_COMMANDS>(
            display,
            glyph_cache,
            common::FONT_LARGE_ID,
            &title,
            Point::new(DISPLAY_WIDTH / 2, TITLE_Y),
            FONT_LARGE_CHAR_W,
            Alignment::Center,
            FONT_LARGE,
            window_y0,
            window_height,
        );
    }

    #[allow(clippy::needless_range_loop)]
    for i in 0..total_items {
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

        let is_editing_this = is_selected && editing;
        let font = if is_selected { FONT_MED } else { FONT_SMALL };

        if is_editing_this {
            let top = y - FONT_MED_BASELINE;
            common::draw_translucent_bar_windowed(
                display,
                top - 1,
                top + FONT_MED_H + 1,
                EDIT_BAR_TINT,
                EDIT_BAR_ALPHA_PCT,
                window_y0,
                window_height,
            );
        } else if is_selected {
            common::draw_selection_bar_windowed(
                display,
                y,
                FONT_MED_BASELINE,
                FONT_MED_H,
                window_y0,
                window_height,
            );
        }

        if i == back_idx {
            draw_row_text_windowed(
                display,
                glyph_cache,
                "Back",
                Point::new(LEFT_X, y),
                Alignment::Left,
                font,
                is_selected,
                window_y0,
                window_height,
            );
        } else if let Some(cats) = cat_items {
            if let Some((name, count)) = cats.get(i) {
                draw_row_text_windowed(
                    display,
                    glyph_cache,
                    name,
                    Point::new(LEFT_X, y),
                    Alignment::Left,
                    font,
                    is_selected,
                    window_y0,
                    window_height,
                );
                let mut val: String<8> = String::new();
                let _ = write!(val, "{}", count);
                draw_row_text_windowed(
                    display,
                    glyph_cache,
                    &val,
                    Point::new(VALUE_RIGHT_X, y),
                    Alignment::Right,
                    font,
                    is_selected,
                    window_y0,
                    window_height,
                );
            }
        } else {
            let desc = if cache_valid {
                strip_cache.items.get(i).copied().flatten()
            } else if let Some(cat) = category {
                settings_group_data::nth_in_category(descs, group_id, cat, i)
            } else {
                settings_group_data::nth_writable(descs, group_id, i)
            };
            if let Some(desc) = desc {
                let name = if category.is_some() {
                    settings_group_data::name_within_category(desc.name)
                } else {
                    settings_group_data::short_name(desc.name)
                };
                draw_row_text_windowed(
                    display,
                    glyph_cache,
                    name,
                    Point::new(LEFT_X, y),
                    Alignment::Left,
                    font,
                    is_selected,
                    window_y0,
                    window_height,
                );

                let mut val: String<16> = String::new();
                let is_text = desc.data_type() == DataType::Bytes;
                if is_editing_this {
                    settings_group_data::fmt_edit_value(desc, edit_bytes, &mut val);

                    if is_text {
                        let text_x = DISPLAY_WIDTH / 2;
                        draw_row_text_windowed(
                            display,
                            glyph_cache,
                            &val,
                            Point::new(text_x, y),
                            Alignment::Left,
                            font,
                            is_selected,
                            window_y0,
                            window_height,
                        );
                        if cursor_blink_on {
                            let cx = text_x + edit_cursor as i32 * FONT_MED_CHAR_W;
                            let box_y = y - FONT_MED_BASELINE - 1;
                            render_via_commands_windowed::<_, SETTINGS_GROUP_MAX_COMMANDS>(
                                display,
                                DISPLAY_WIDTH,
                                DISPLAY_HEIGHT,
                                window_y0,
                                window_height,
                                |sink| {
                                    Rectangle::new(
                                        Point::new(cx, box_y),
                                        Size::new(FONT_MED_CHAR_W as u32, (FONT_MED_H + 2) as u32),
                                    )
                                    .into_styled(
                                        PrimitiveStyleBuilder::new()
                                            .fill_color(CURSOR_BOX_COLOR)
                                            .build(),
                                    )
                                    .draw(sink)
                                    .ok();
                                },
                            );

                            let cursor_byte = edit_bytes[edit_cursor];
                            let cursor_char = if cursor_byte == 0 {
                                ' '
                            } else {
                                cursor_byte as char
                            };
                            let mut cursor_str: String<1> = String::new();
                            let _ = cursor_str.push(cursor_char);
                            render_via_commands_windowed::<_, SETTINGS_GROUP_MAX_COMMANDS>(
                                display,
                                DISPLAY_WIDTH,
                                DISPLAY_HEIGHT,
                                window_y0,
                                window_height,
                                |sink| {
                                    Text::with_alignment(
                                        &cursor_str,
                                        Point::new(cx, y),
                                        MultiMonoTextStyle::new(FONT_MED, CURSOR_TEXT_COLOR),
                                        Alignment::Left,
                                    )
                                    .draw(sink)
                                    .ok();
                                },
                            );
                        }
                    } else {
                        let mut decorated: String<20> = String::new();
                        let _ = decorated.push_str("< ");
                        let _ = decorated.push_str(&val);
                        let _ = decorated.push_str(" >");
                        draw_row_text_windowed(
                            display,
                            glyph_cache,
                            &decorated,
                            Point::new(VALUE_RIGHT_X, y),
                            Alignment::Right,
                            font,
                            is_selected,
                            window_y0,
                            window_height,
                        );
                    }
                } else {
                    if !struct_bytes.is_empty() {
                        settings_group_data::fmt_value(desc, struct_bytes, &mut val);
                    }
                    draw_row_text_windowed(
                        display,
                        glyph_cache,
                        &val,
                        Point::new(VALUE_RIGHT_X, y),
                        Alignment::Right,
                        font,
                        is_selected,
                        window_y0,
                        window_height,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod settings_group_command_pipeline_tests {
    use embedded_graphics::pixelcolor::Rgb565;
    use lcd_async::raw_framebuf::RawFrameBuf;

    use super::*;
    use crate::settings::{GlobalSettings, Profile, all_setting_descriptors};
    use crate::ui::command_pipeline::command_count_for;
    use crate::ui::display::DISPLAY_HEIGHT as FB_H;

    const FB_BYTES: usize = DISPLAY_WIDTH as usize * DISPLAY_HEIGHT as usize * 2;

    /// `draw_row_text` splits per glyph at `FONT_MED` (the selected row)
    /// and draws whole strings at `FONT_SMALL` (unselected rows) — the
    /// two bounds to verify, mirroring `profile_select`'s discipline.
    #[test]
    fn command_counts_are_known_and_bounded() {
        const PROBE_CAPACITY: usize = 2048;

        // Densest single FONT_MED glyph (what the selected row actually
        // draws per character now).
        let mut worst_glyph = 0usize;
        for code in 32u8..127 {
            let ch = code as char;
            let mut buf = [0u8; 4];
            let s = ch.encode_utf8(&mut buf);
            let style = MultiMonoTextStyle::new(FONT_MED, TEXT_COLOR);
            let count = command_count_for::<PROBE_CAPACITY>(|sink| {
                Text::with_alignment(s, Point::new(LEFT_X, 100), style, Alignment::Left)
                    .draw(sink)
                    .ok();
            });
            worst_glyph = worst_glyph.max(count);
        }
        assert!(
            worst_glyph <= SETTINGS_GROUP_MAX_COMMANDS,
            "densest single FONT_MED glyph produced {worst_glyph} commands — re-measure \
             and update SETTINGS_GROUP_MAX_COMMANDS if this genuinely grew"
        );
        assert!(worst_glyph > 0);

        // Longest realistic FONT_SMALL whole-string row (a full 20-char
        // decorated value, "< " + 16 chars + " >").
        let mut decorated: String<20> = String::new();
        let _ = decorated.push_str("< ");
        let _ = decorated.push_str("AAAAAAAAAAAAAAAA");
        let _ = decorated.push_str(" >");
        let style = MultiMonoTextStyle::new(FONT_SMALL, TEXT_COLOR);
        let whole_line = command_count_for::<PROBE_CAPACITY>(|sink| {
            Text::with_alignment(&decorated, Point::new(LEFT_X, 100), style, Alignment::Left)
                .draw(sink)
                .ok();
        });
        assert!(
            whole_line <= SETTINGS_GROUP_MAX_COMMANDS,
            "longest FONT_SMALL settings-group line produced {whole_line} commands — \
             re-measure and update SETTINGS_GROUP_MAX_COMMANDS if this genuinely grew"
        );
    }

    /// Real correctness proof, same discipline as every other migrated
    /// page: byte-identical output against the pre-migration direct-draw
    /// sequence, using the *real* descriptor table and default settings
    /// (group 0 = `GlobalSettings`), not synthetic ones — this exercises
    /// the actual production data shape, not just a contrived case.
    #[test]
    fn render_matches_direct_draw_pixel_for_pixel() {
        let descs = all_setting_descriptors();
        let gs = GlobalSettings::const_default();
        let profile = Profile::const_default();
        let hw_bytes: [u8; 0] = [];
        let group_id = 0u8;
        let category = None;
        let total_items = item_count(descs, group_id, category);
        let selected = 0usize;
        let position_scaled = selected as i32 * ANIM_SCALE;
        let bounce_position_scaled = position_scaled;
        let editing = false;
        let edit_bytes = [0u8; settings_group_data::EDIT_BYTES_LEN];
        let edit_cursor = 0usize;
        let cursor_blink_on = false;

        let mut direct_bytes = [0u8; FB_BYTES];
        {
            let mut fbuf = RawFrameBuf::<Rgb565, _>::new(
                &mut direct_bytes[..],
                DISPLAY_WIDTH as usize,
                FB_H as usize,
            );
            let in_categories =
                category.is_none() && settings_group_data::use_categories(descs, group_id);
            common::blit_background_rows(&mut fbuf, 0, FB_H);
            let mut title: String<24> = String::new();
            let _ = title.push_str(settings_group_data::group_title(group_id));
            common::draw_title(&mut fbuf, &title);
            let gs_bytes: &[u8] = unsafe {
                core::slice::from_raw_parts(
                    core::ptr::from_ref(&gs) as *const u8,
                    core::mem::size_of::<GlobalSettings>(),
                )
            };
            let struct_bytes: &[u8] = gs_bytes;
            let selected_item_pos = selected as i32 * ANIM_SCALE;
            let back_idx = back_index(total_items);
            let cat_items = if in_categories {
                Some(settings_group_data::categories(descs, group_id))
            } else {
                None
            };
            #[allow(clippy::needless_range_loop)]
            for i in 0..total_items {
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
                let is_editing_this = is_selected && editing;
                let font = if is_selected { FONT_MED } else { FONT_SMALL };
                let style = MultiMonoTextStyle::new(font, TEXT_COLOR);
                if is_editing_this {
                    let top = y - FONT_MED_BASELINE;
                    common::draw_translucent_bar(
                        &mut fbuf,
                        top - 1,
                        top + FONT_MED_H + 1,
                        EDIT_BAR_TINT,
                        EDIT_BAR_ALPHA_PCT,
                    );
                } else if is_selected {
                    common::draw_selection_bar(&mut fbuf, y, FONT_MED_BASELINE, FONT_MED_H);
                }
                if i == back_idx {
                    Text::with_alignment("Back", Point::new(LEFT_X, y), style, Alignment::Left)
                        .draw(&mut fbuf)
                        .ok();
                } else if let Some(ref cats) = cat_items {
                    if let Some((name, count)) = cats.get(i) {
                        Text::with_alignment(name, Point::new(LEFT_X, y), style, Alignment::Left)
                            .draw(&mut fbuf)
                            .ok();
                        let mut val: String<8> = String::new();
                        let _ = write!(val, "{}", count);
                        Text::with_alignment(
                            &val,
                            Point::new(VALUE_RIGHT_X, y),
                            style,
                            Alignment::Right,
                        )
                        .draw(&mut fbuf)
                        .ok();
                    }
                } else {
                    let desc = if let Some(cat) = category {
                        settings_group_data::nth_in_category(descs, group_id, cat, i)
                    } else {
                        settings_group_data::nth_writable(descs, group_id, i)
                    };
                    if let Some(desc) = desc {
                        let name = if category.is_some() {
                            settings_group_data::name_within_category(desc.name)
                        } else {
                            settings_group_data::short_name(desc.name)
                        };
                        Text::with_alignment(name, Point::new(LEFT_X, y), style, Alignment::Left)
                            .draw(&mut fbuf)
                            .ok();
                        let mut val: String<16> = String::new();
                        if !struct_bytes.is_empty() {
                            settings_group_data::fmt_value(desc, struct_bytes, &mut val);
                        }
                        Text::with_alignment(
                            &val,
                            Point::new(VALUE_RIGHT_X, y),
                            style,
                            Alignment::Right,
                        )
                        .draw(&mut fbuf)
                        .ok();
                    }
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
            let mut glyph_cache = common::GlyphCache::new();
            render(
                &mut fbuf,
                &mut glyph_cache,
                group_id,
                category,
                descs,
                &gs,
                &profile,
                &hw_bytes,
                position_scaled,
                bounce_position_scaled,
                selected,
                total_items,
                editing,
                &edit_bytes,
                edit_cursor,
                cursor_blink_on,
                true,
            );
        }

        assert!(
            direct_bytes.iter().eq(command_bytes.iter()),
            "command-pipeline settings-group render must match the direct-draw path exactly"
        );
    }

    /// Rendering overhaul Phase 5: `GlyphCache` is a shared, persistent
    /// instance in real use (`UiRenderer` holds one, threaded into every
    /// frame's render call) — this page alone draws 3 distinct font ids
    /// worth of glyphs across the full real `GlobalSettings` descriptor
    /// table, guaranteed to exceed `GlyphCache`'s 32 slots and force
    /// round-robin eviction. Proves the *warm* (post-eviction-churn) path
    /// still matches direct-draw exactly, not just a fresh/cold cache —
    /// the more realistic real-frame-2-and-beyond scenario.
    #[test]
    fn repeated_renders_with_a_warm_evicting_cache_match_direct_draw_pixel_for_pixel() {
        let descs = all_setting_descriptors();
        let gs = GlobalSettings::const_default();
        let profile = Profile::const_default();
        let hw_bytes: [u8; 0] = [];
        let group_id = 0u8;
        let category = None;
        let total_items = item_count(descs, group_id, category);
        let edit_bytes = [0u8; settings_group_data::EDIT_BYTES_LEN];

        let mut direct_bytes = [0u8; FB_BYTES];
        {
            let mut fbuf = RawFrameBuf::<Rgb565, _>::new(
                &mut direct_bytes[..],
                DISPLAY_WIDTH as usize,
                FB_H as usize,
            );
            // Sweep every item as "selected" once via the direct path —
            // exercises every row at both FONT_SMALL and FONT_MED, same
            // as the cached sweep below, so both sides see the same
            // total content across the whole run (only the last
            // iteration's pixels are actually compared, matching the
            // cached loop's own last iteration).
            for selected in 0..total_items {
                let position_scaled = selected as i32 * ANIM_SCALE;
                render_direct_reference(
                    &mut fbuf,
                    descs,
                    &gs,
                    &profile,
                    group_id,
                    category,
                    position_scaled,
                    position_scaled,
                    selected,
                    total_items,
                );
            }
        }

        let mut command_bytes = [0u8; FB_BYTES];
        {
            let mut fbuf = RawFrameBuf::<Rgb565, _>::new(
                &mut command_bytes[..],
                DISPLAY_WIDTH as usize,
                FB_H as usize,
            );
            let mut glyph_cache = common::GlyphCache::new();
            for selected in 0..total_items {
                let position_scaled = selected as i32 * ANIM_SCALE;
                render(
                    &mut fbuf,
                    &mut glyph_cache,
                    group_id,
                    category,
                    descs,
                    &gs,
                    &profile,
                    &hw_bytes,
                    position_scaled,
                    position_scaled,
                    selected,
                    total_items,
                    false,
                    &edit_bytes,
                    0,
                    false,
                    true,
                );
            }
        }

        assert!(
            direct_bytes.iter().eq(command_bytes.iter()),
            "the final frame of a repeated-render sweep (warm, evicting cache) must \
             still match the direct-draw path exactly"
        );
    }

    /// Rendering overhaul Phase 8: `SgrpStripCache` must be purely a
    /// speed optimization, never a correctness change — assembling a
    /// full-screen render from real strip windows (`STRIP_HEIGHT=32`,
    /// matching the display task's real constant) with a properly
    /// rebuilt cache must produce byte-identical output to the same
    /// assembly done with a stale/empty cache (which falls back to the
    /// direct, uncached lookups on every call). If this ever diverges,
    /// the cache is serving wrong descriptor data for some item.
    #[test]
    fn strip_render_with_and_without_the_cache_match_exactly() {
        const STRIP_HEIGHT: i32 = 32;

        let descs = all_setting_descriptors();
        let gs = GlobalSettings::const_default();
        let profile = Profile::const_default();
        let hw_bytes: [u8; 0] = [];
        let group_id = 0u8;
        let category = None;
        let total_items = item_count(descs, group_id, category);
        let selected = 1usize;
        let position_scaled = selected as i32 * ANIM_SCALE;
        let bounce_position_scaled = position_scaled;
        let edit_bytes = [0u8; settings_group_data::EDIT_BYTES_LEN];

        let render_all_strips = |fbuf: &mut RawFrameBuf<Rgb565, &mut [u8]>,
                                 strip_cache: &SgrpStripCache| {
            let mut y0 = 0;
            while y0 < DISPLAY_HEIGHT {
                let mut glyph_cache = common::GlyphCache::new();
                render_strip(
                    fbuf,
                    &mut glyph_cache,
                    strip_cache,
                    group_id,
                    category,
                    descs,
                    &gs,
                    &profile,
                    &hw_bytes,
                    position_scaled,
                    bounce_position_scaled,
                    selected,
                    total_items,
                    false,
                    &edit_bytes,
                    0,
                    false,
                    y0,
                    STRIP_HEIGHT,
                );
                y0 += STRIP_HEIGHT;
            }
        };

        let mut cached_bytes = [0u8; FB_BYTES];
        {
            let mut fbuf = RawFrameBuf::<Rgb565, _>::new(
                &mut cached_bytes[..],
                DISPLAY_WIDTH as usize,
                FB_H as usize,
            );
            let mut strip_cache = SgrpStripCache::new();
            rebuild_strip_cache(&mut strip_cache, descs, group_id, category, total_items);
            render_all_strips(&mut fbuf, &strip_cache);
        }

        let mut uncached_bytes = [0u8; FB_BYTES];
        {
            let mut fbuf = RawFrameBuf::<Rgb565, _>::new(
                &mut uncached_bytes[..],
                DISPLAY_WIDTH as usize,
                FB_H as usize,
            );
            // Fresh, never-rebuilt cache — `built_for` is `None`, so every
            // call falls back to the direct (uncached) lookup path.
            let strip_cache = SgrpStripCache::new();
            render_all_strips(&mut fbuf, &strip_cache);
        }

        assert!(
            cached_bytes.iter().eq(uncached_bytes.iter()),
            "strip rendering with a rebuilt cache must match the uncached fallback exactly"
        );
    }

    /// Verbatim copy of `render`'s pre-cache body, parameterized just
    /// enough for the sweep above — used only to build the direct-draw
    /// reference for `repeated_renders_with_a_warm_evicting_cache_...`.
    #[allow(clippy::too_many_arguments)]
    fn render_direct_reference<D: DrawTarget<Color = Rgb565> + RawPixelBytes>(
        fbuf: &mut D,
        descs: &[SettingDescriptor],
        gs: &GlobalSettings,
        _profile: &Profile,
        group_id: u8,
        category: Option<&'static str>,
        position_scaled: i32,
        bounce_position_scaled: i32,
        selected: usize,
        total_items: usize,
    ) {
        let in_categories =
            category.is_none() && settings_group_data::use_categories(descs, group_id);
        common::blit_background_rows(fbuf, 0, FB_H);
        let mut title: String<24> = String::new();
        let _ = title.push_str(settings_group_data::group_title(group_id));
        common::draw_title(fbuf, &title);
        let gs_bytes: &[u8] = unsafe {
            core::slice::from_raw_parts(
                core::ptr::from_ref(gs) as *const u8,
                core::mem::size_of::<GlobalSettings>(),
            )
        };
        let struct_bytes: &[u8] = gs_bytes;
        let selected_item_pos = selected as i32 * ANIM_SCALE;
        let back_idx = back_index(total_items);
        let cat_items = if in_categories {
            Some(settings_group_data::categories(descs, group_id))
        } else {
            None
        };
        #[allow(clippy::needless_range_loop)]
        for i in 0..total_items {
            let item_pos = i as i32 * ANIM_SCALE;
            let is_selected = item_pos == selected_item_pos;
            let pos = if is_selected {
                bounce_position_scaled
            } else {
                position_scaled
            };
            let y =
                CENTER_Y + ((item_pos - pos) as i64 * ROW_HEIGHT as i64 / ANIM_SCALE as i64) as i32;
            if !(-ITEM_MARGIN..=FB_H + ITEM_MARGIN).contains(&y) {
                continue;
            }
            let font = if is_selected { FONT_MED } else { FONT_SMALL };
            let style = MultiMonoTextStyle::new(font, TEXT_COLOR);
            if is_selected {
                common::draw_selection_bar(fbuf, y, FONT_MED_BASELINE, FONT_MED_H);
            }
            if i == back_idx {
                Text::with_alignment("Back", Point::new(LEFT_X, y), style, Alignment::Left)
                    .draw(fbuf)
                    .ok();
            } else if let Some(ref cats) = cat_items {
                if let Some((name, count)) = cats.get(i) {
                    Text::with_alignment(name, Point::new(LEFT_X, y), style, Alignment::Left)
                        .draw(fbuf)
                        .ok();
                    let mut val: String<8> = String::new();
                    let _ = write!(val, "{}", count);
                    Text::with_alignment(
                        &val,
                        Point::new(VALUE_RIGHT_X, y),
                        style,
                        Alignment::Right,
                    )
                    .draw(fbuf)
                    .ok();
                }
            } else {
                let desc = if let Some(cat) = category {
                    settings_group_data::nth_in_category(descs, group_id, cat, i)
                } else {
                    settings_group_data::nth_writable(descs, group_id, i)
                };
                if let Some(desc) = desc {
                    let name = if category.is_some() {
                        settings_group_data::name_within_category(desc.name)
                    } else {
                        settings_group_data::short_name(desc.name)
                    };
                    Text::with_alignment(name, Point::new(LEFT_X, y), style, Alignment::Left)
                        .draw(fbuf)
                        .ok();
                    let mut val: String<16> = String::new();
                    if !struct_bytes.is_empty() {
                        settings_group_data::fmt_value(desc, struct_bytes, &mut val);
                    }
                    Text::with_alignment(
                        &val,
                        Point::new(VALUE_RIGHT_X, y),
                        style,
                        Alignment::Right,
                    )
                    .draw(fbuf)
                    .ok();
                }
            }
        }
    }
}
