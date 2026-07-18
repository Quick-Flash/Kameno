/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Alt-UI version of `settings_group` — see `alt_common`'s module doc
//! for the shared visual style.
//!
//! Displays each group's settings (or its category list for bucketed
//! groups) as a scrollable alt-menu list with name on the left and
//! formatted value on the right. Editing uses the same `sgrp_*` state
//! and field-adjust logic as the standard page — only the navigation
//! and rendering differ.
//!
//! Adds a visible "Back" item at the end of every list (same pattern
//! as `alt_profile_select` / `alt_nav_menu`). The standard page relies
//! on the left-button `MenuBack` gesture alone.

use core::fmt::Write as _;

use embedded_graphics::draw_target::DrawTarget;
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
use crate::ui::display::{DISPLAY_HEIGHT, DISPLAY_WIDTH, RawPixelBytes};
use crate::ui::pages::alt_common::{
    self, CENTER_Y, FONT_SMALL, ITEM_MARGIN, LEFT_X, ROW_HEIGHT, TEXT_COLOR, TITLE_MARGIN, TITLE_Y,
};

use crate::ui::pages::settings_group;

const FONT_MED: UiFont<'static> = &[&FONT_9X15];
const FONT_MED_CHAR_W: i32 = 9;
const FONT_MED_H: i32 = 15;
// `FONT_9X15`'s `baseline` field — see `alt_common::draw_selection_bar`'s
// doc comment for why the row/cursor highlight boxes need this (not just
// `FONT_MED_H`) to actually center on the glyphs.
const FONT_MED_BASELINE: i32 = 11;
const VALUE_RIGHT_X: i32 = DISPLAY_WIDTH - LEFT_X;
// The "now editing" row indicator — same darkening direction and tint as
// `alt_common::SEL_BAR_TINT` (the plain-selection bar every alt list page
// shares), just a heavier alpha so the two states stay visually distinct.
// Text color never changes between "selected" and "selected, editing" —
// only this bar's presence/alpha does.
const EDIT_BAR_TINT: Rgb565 = alt_common::SEL_BAR_TINT;
const EDIT_BAR_ALPHA_PCT: u32 = 45;
// The per-character block cursor within a text field: opaque (it's a
// caret, not a row-level state indicator), a filled box the full glyph
// height with the character redrawn on top in a contrasting color.
const CURSOR_BOX_COLOR: Rgb565 = TEXT_COLOR;
const CURSOR_TEXT_COLOR: Rgb565 = Rgb565::new(2, 4, 2);

/// Total items for the current view (settings/categories + Back).
pub fn item_count(descs: &[SettingDescriptor], group: u8, category: Option<&str>) -> usize {
    let n = if let Some(cat) = category {
        settings_group::count_in_category(descs, group, cat)
    } else if settings_group::use_categories(descs, group) {
        settings_group::categories(descs, group).len()
    } else {
        settings_group::count_writable(descs, group)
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
    edit_bytes: &[u8; settings_group::EDIT_BYTES_LEN],
    edit_cursor: usize,
    cursor_blink_on: bool,
    force_full: bool,
) -> (i32, i32)
where
    D: DrawTarget<Color = Rgb565> + RawPixelBytes,
{
    let in_categories = category.is_none() && settings_group::use_categories(descs, group_id);

    // Dirty-band calculation.
    let (y0, y1) = if force_full {
        (0, DISPLAY_HEIGHT)
    } else {
        let (item_y0, item_y1) = alt_common::occupied_band(
            total_items,
            selected,
            position_scaled,
            bounce_position_scaled,
        );
        let title_y0 = (TITLE_Y - TITLE_MARGIN).clamp(0, DISPLAY_HEIGHT);
        let title_y1 = (TITLE_Y + TITLE_MARGIN).clamp(0, DISPLAY_HEIGHT);
        (item_y0.min(title_y0), item_y1.max(title_y1))
    };

    alt_common::blit_background_rows(display, y0, y1);

    // Title
    let mut title: String<24> = String::new();
    let _ = title.push_str(settings_group::group_title(group_id));
    if let Some(cat) = category {
        let _ = title.push_str(": ");
        for c in cat.chars() {
            let _ = title.push(c.to_ascii_uppercase());
        }
    }
    alt_common::draw_title(display, &title);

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
        Some(settings_group::categories(descs, group_id))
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
        let style = MultiMonoTextStyle::new(font, TEXT_COLOR);

        // Translucent bar under the whole row, drawn before any of this
        // row's text so nothing needs redrawing on top of it. Every
        // selected row gets one (not just while editing) — text color and
        // the bigger font alone didn't read clearly enough against the
        // busy photo background. Editing uses a darker/heavier tint than
        // plain selection so the two states stay visually distinct.
        if is_editing_this {
            let top = y - FONT_MED_BASELINE;
            alt_common::draw_translucent_bar(
                display,
                top - 1,
                top + FONT_MED_H + 1,
                EDIT_BAR_TINT,
                EDIT_BAR_ALPHA_PCT,
            );
        } else if is_selected {
            alt_common::draw_selection_bar(display, y, FONT_MED_BASELINE, FONT_MED_H);
        }

        if i == back_idx {
            Text::with_alignment("Back", Point::new(LEFT_X, y), style, Alignment::Left)
                .draw(display)
                .ok();
        } else if let Some(ref cats) = cat_items {
            // Category list item: "category_name   count"
            if let Some((name, count)) = cats.get(i) {
                Text::with_alignment(name, Point::new(LEFT_X, y), style, Alignment::Left)
                    .draw(display)
                    .ok();
                let mut val: String<8> = String::new();
                let _ = write!(val, "{}", count);
                Text::with_alignment(&val, Point::new(VALUE_RIGHT_X, y), style, Alignment::Right)
                    .draw(display)
                    .ok();
            }
        } else {
            // Settings item: "name   value"
            let desc = if let Some(cat) = category {
                settings_group::nth_in_category(descs, group_id, cat, i)
            } else {
                settings_group::nth_writable(descs, group_id, i)
            };
            if let Some(desc) = desc {
                let name = if category.is_some() {
                    settings_group::name_within_category(desc.name)
                } else {
                    settings_group::short_name(desc.name)
                };
                Text::with_alignment(name, Point::new(LEFT_X, y), style, Alignment::Left)
                    .draw(display)
                    .ok();

                let mut val: String<16> = String::new();
                let is_text = desc.data_type() == DataType::Bytes;
                if is_editing_this {
                    settings_group::fmt_edit_value(desc, edit_bytes, &mut val);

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
                        Text::with_alignment(&val, Point::new(text_x, y), style, Alignment::Left)
                            .draw(display)
                            .ok();
                        if cursor_blink_on {
                            let cx = text_x + edit_cursor as i32 * FONT_MED_CHAR_W;
                            let box_y = y - FONT_MED_BASELINE - 1;
                            Rectangle::new(
                                Point::new(cx, box_y),
                                Size::new(FONT_MED_CHAR_W as u32, (FONT_MED_H + 2) as u32),
                            )
                            .into_styled(
                                PrimitiveStyleBuilder::new()
                                    .fill_color(CURSOR_BOX_COLOR)
                                    .build(),
                            )
                            .draw(display)
                            .ok();

                            let cursor_byte = edit_bytes[edit_cursor];
                            let cursor_char = if cursor_byte == 0 {
                                ' '
                            } else {
                                cursor_byte as char
                            };
                            let mut cursor_str: String<1> = String::new();
                            let _ = cursor_str.push(cursor_char);
                            Text::with_alignment(
                                &cursor_str,
                                Point::new(cx, y),
                                MultiMonoTextStyle::new(FONT_MED, CURSOR_TEXT_COLOR),
                                Alignment::Left,
                            )
                            .draw(display)
                            .ok();
                        }
                    } else {
                        // Numeric/enum/bool: wrap value in chevrons.
                        let mut decorated: String<20> = String::new();
                        let _ = decorated.push_str("< ");
                        let _ = decorated.push_str(&val);
                        let _ = decorated.push_str(" >");
                        Text::with_alignment(
                            &decorated,
                            Point::new(VALUE_RIGHT_X, y),
                            style,
                            Alignment::Right,
                        )
                        .draw(display)
                        .ok();
                    }
                } else {
                    if !struct_bytes.is_empty() {
                        settings_group::fmt_value(desc, struct_bytes, &mut val);
                    }
                    Text::with_alignment(
                        &val,
                        Point::new(VALUE_RIGHT_X, y),
                        style,
                        Alignment::Right,
                    )
                    .draw(display)
                    .ok();
                }
            }
        }
    }

    (y0, y1)
}
