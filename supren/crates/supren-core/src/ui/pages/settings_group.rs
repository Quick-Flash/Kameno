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

use crate::ui::text::PutText as _;
use supren_no_panic::no_panic;

use heapless::String;
use matrix_gui::prelude::*;
use supren_protocol::entity::{DataType, SettingDescriptor};

use supren_render::fonts::TER_8X16;

use crate::settings::{GlobalSettings, Profile};
use crate::ui::display::{DISPLAY_WIDTH, RawPixelBytes};
use crate::ui::pages::common;

use crate::ui::pages::settings_group_data;
use crate::ui::pages::widgets::{self, Window};
use crate::ui::theme::theme;

pub(super) const FONT_MED: UiFont<'static> = &[&TER_8X16];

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
    #[no_panic]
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
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

/// Rebuilds `cache` for `(group_id, category)` — see [`SgrpStripCache`]'s
/// own doc comment. Call once per strip-render frame, before the
/// per-strip loop, not once per strip.
#[no_panic]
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

// Next free glyph-cache font id after `common`'s `FONT_SMALL_ID`/
// `FONT_LARGE_ID` (0/1) — this page's own `FONT_MED`.
pub(super) const FONT_MED_ID: u8 = 2;

// The "now editing" row indicator is the theme's `edit` bar; text color
// never changes between "selected" and "selected, editing". The
// per-character block cursor within a text field is opaque (a caret, not a
// row-level state indicator): a text-colored box the full glyph height
// with the character redrawn on top in the surface color.

/// Total items for the current view (settings/categories + Back).
#[no_panic]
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
#[no_panic]
pub fn back_index(total: usize) -> usize {
    total.saturating_sub(1)
}

/// All render parameters for [`render_strip`] except the display target,
/// glyph cache, and window bounds — grouped to reduce the call's parameter
/// count. Built by the caller once per frame and passed by reference.
pub struct SgrpRenderCtx<'a> {
    pub strip_cache: &'a SgrpStripCache,
    pub group_id: u8,
    pub category: Option<&'static str>,
    pub descs: &'a [SettingDescriptor],
    pub gs: &'a GlobalSettings,
    pub profile: &'a Profile,
    pub hw_bytes: &'a [u8],
    pub selected: usize,
    pub total_items: usize,
    pub editing: bool,
    pub edit_bytes: &'a [u8; settings_group_data::EDIT_BYTES_LEN],
    pub edit_cursor: usize,
    pub cursor_blink_on: bool,
}

/// Real strip/DMA-window entry point (rendering overhaul's literal
/// Phase 5) — see `common::render_list_strip`'s doc comment for the
/// general pattern. Same item layout and position math as the former
/// full-frame render function, drawn via windowed rendering calls.
#[no_panic]
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    ctx: &SgrpRenderCtx<'_>,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    let strip_cache = ctx.strip_cache;
    let group_id = ctx.group_id;
    let category = ctx.category;
    let descs = ctx.descs;
    let gs = ctx.gs;
    let profile = ctx.profile;
    let hw_bytes = ctx.hw_bytes;
    let selected = ctx.selected;
    let total_items = ctx.total_items;
    let editing = ctx.editing;
    let edit_bytes = ctx.edit_bytes;
    let edit_cursor = ctx.edit_cursor;
    let cursor_blink_on = ctx.cursor_blink_on;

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

    let win = Window {
        y0: window_y0,
        height: window_height,
    };
    let t = theme();

    let mut title: String<24> = String::new();
    let _ = title.push_str(settings_group_data::group_title(group_id));
    if let Some(cat) = category {
        let _ = title.push_str(": ");
        let _ = title.push_str(cat);
    }
    // Back is the header, not a row.
    widgets::list_header(display, glyph_cache, win, &title, selected == back_idx);
    let desc_at = |i: usize| {
        if cache_valid {
            strip_cache.items.get(i).copied().flatten()
        } else if let Some(cat) = category {
            settings_group_data::nth_in_category(descs, group_id, cat, i)
        } else {
            settings_group_data::nth_writable(descs, group_id, i)
        }
    };
    // A bounded number shows a bar under its name, in a taller row.
    let fill_at = |i: usize| {
        if cat_items.is_some() {
            return None;
        }
        let desc = desc_at(i)?;
        if i == selected && editing {
            settings_group_data::fill_pct(desc, edit_bytes)
        } else {
            struct_bytes
                .get(desc.field_offset as usize..)
                .and_then(|b| settings_group_data::fill_pct(desc, b))
        }
    };
    let row_h = |i: usize| {
        widgets::list_row_h(i, selected) + if fill_at(i).is_some() { BAR_EXTRA } else { 0 }
    };
    let first = first_row(selected, back_idx, row_h);
    let mut last = first;
    let mut card_h = 6;
    while last < back_idx && card_h + row_h(last) <= LIST_BUDGET {
        card_h += row_h(last);
        last += 1;
    }
    widgets::card(display, win, 9, widgets::LIST_Y, 222, card_h);

    let mut ry = widgets::LIST_Y + 3;
    for i in first..last {
        let h = row_h(i);
        let row_top = ry;
        ry += h;
        if !(row_top < window_y1 && row_top + h > window_y0) {
            continue;
        }
        let ry = row_top;
        let is_selected = i == selected;
        let is_editing_this = is_selected && editing;
        if is_selected {
            widgets::list_focus(display, win, ry, h);
        }
        let (font, ink, dim) = widgets::row_ink(is_selected);
        let top = widgets::row_text_top(ry, is_selected);
        if let Some(pct) = fill_at(i) {
            let color = if is_editing_this {
                t.accent
            } else if is_selected {
                dim
            } else {
                t.muted
            };
            widgets::meter(display, win, (17, top + 19), 206, 4, pct, color);
        }

        if let Some(cats) = cat_items {
            if let Some((name, count)) = cats.get(i) {
                widgets::text(display, glyph_cache, win, font, (17, top), name, ink);
                let mut val: String<8> = String::new();
                val.put_u32(*count as u32).put(" >");
                widgets::text_right(display, glyph_cache, win, font, (223, top), &val, dim);
            }
            continue;
        }
        let Some(desc) = desc_at(i) else {
            continue;
        };
        let name = if category.is_some() {
            settings_group_data::name_within_category(desc.name)
        } else {
            settings_group_data::short_name(desc.name)
        };
        let mut label: String<24> = String::new();
        for (i, c) in name.chars().enumerate() {
            let c = match c {
                '_' => ' ',
                c if i == 0 => c.to_ascii_uppercase(),
                c => c,
            };
            let _ = label.push(c);
        }
        widgets::text(display, glyph_cache, win, font, (17, top), &label, ink);

        let mut val: String<16> = String::new();
        if !is_editing_this {
            if !struct_bytes.is_empty() {
                settings_group_data::fmt_value(desc, struct_bytes, &mut val);
            }
            widgets::text_right(display, glyph_cache, win, font, (223, top), &val, ink);
            continue;
        }
        settings_group_data::fmt_edit_value(desc, edit_bytes, &mut val);
        if desc.data_type() != DataType::Bytes {
            let mut decorated: String<20> = String::new();
            decorated.put("< ").put(&val).put(" >");
            widgets::text_right(
                display,
                glyph_cache,
                win,
                font,
                (223, top),
                &decorated,
                t.accent,
            );
            continue;
        }
        // Text field: the value from mid-row, with a block cursor.
        let text_x = DISPLAY_WIDTH / 2;
        widgets::text(
            display,
            glyph_cache,
            win,
            font,
            (text_x, top),
            &val,
            t.accent,
        );
        if cursor_blink_on {
            let cx = text_x + edit_cursor as i32 * font.char_width();
            widgets::rect(display, win, (cx, top), font.char_width(), 16, 0, t.text);
            let cursor_byte = edit_bytes.get(edit_cursor).copied().unwrap_or(0);
            let mut cursor_str: String<1> = String::new();
            let _ = cursor_str.push(if cursor_byte == 0 {
                ' '
            } else {
                cursor_byte as char
            });
            widgets::text(
                display,
                glyph_cache,
                win,
                font,
                (cx, top),
                &cursor_str,
                t.surface,
            );
        }
    }

    if editing {
        widgets::footer(display, glyph_cache, win, "<> adjust", "Center: done");
    } else {
        widgets::footer(display, glyph_cache, win, "Up/Down: choose", "Center: edit");
    }
}

/// Extra height of a row with a bar under its name.
const BAR_EXTRA: i32 = 10;
/// Height of the list card between the header and the footer.
const LIST_BUDGET: i32 = 302 - widgets::LIST_Y;

/// First row on screen for rows of height `h(i)`: the focused row sits
/// near the middle, and the list fills the card at either end.
#[no_panic]
fn first_row(selected: usize, total: usize, h: impl Fn(usize) -> i32) -> usize {
    if selected >= total {
        return 0;
    }
    let budget = LIST_BUDGET - 6;
    let mut used = h(selected);
    let mut below = 0;
    for i in selected + 1..total {
        if used + below + h(i) > budget || below >= budget / 2 {
            break;
        }
        below += h(i);
    }
    let mut first = selected;
    while first > 0 && used + below + h(first - 1) <= budget {
        first -= 1;
        used += h(first);
    }
    first
}

#[cfg(test)]
mod settings_group_command_pipeline_tests {
    use supren_render::PackedFrameBuf;

    use super::*;
    use crate::settings::{GlobalSettings, Profile, all_setting_descriptors};
    use crate::ui::display::DISPLAY_HEIGHT;
    use crate::ui::display::DISPLAY_HEIGHT as FB_H;

    const FB_BYTES: usize = DISPLAY_WIDTH as usize * DISPLAY_HEIGHT as usize / 2 * 3;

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
        let edit_bytes = [0u8; settings_group_data::EDIT_BYTES_LEN];

        let render_all_strips = |fbuf: &mut PackedFrameBuf<'_>, strip_cache: &SgrpStripCache| {
            let mut y0 = 0;
            while y0 < DISPLAY_HEIGHT {
                let mut glyph_cache = common::GlyphCache::new();
                let ctx = SgrpRenderCtx {
                    strip_cache,
                    group_id,
                    category,
                    descs,
                    gs: &gs,
                    profile: &profile,
                    hw_bytes: &hw_bytes,
                    selected,
                    total_items,
                    editing: false,
                    edit_bytes: &edit_bytes,
                    edit_cursor: 0,
                    cursor_blink_on: false,
                };
                render_strip(fbuf, &mut glyph_cache, &ctx, y0, STRIP_HEIGHT);
                y0 += STRIP_HEIGHT;
            }
        };

        let mut cached_bytes = [0u8; FB_BYTES];
        {
            let mut fbuf =
                PackedFrameBuf::new(&mut cached_bytes[..], DISPLAY_WIDTH as usize, FB_H as usize);
            let mut strip_cache = SgrpStripCache::new();
            rebuild_strip_cache(&mut strip_cache, descs, group_id, category, total_items);
            render_all_strips(&mut fbuf, &strip_cache);
        }

        let mut uncached_bytes = [0u8; FB_BYTES];
        {
            let mut fbuf = PackedFrameBuf::new(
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

    /// Writes the global settings page (browsing, editing a value) to
    /// `$SUPREN_UI_DUMP`:
    /// `SUPREN_UI_DUMP=/some/dir cargo test -p supren-core dump_settings_page -- --ignored`
    #[test]
    #[ignore = "writes images; run by hand"]
    fn dump_settings_page() {
        let descs = all_setting_descriptors();
        let gs = GlobalSettings::const_default();
        let profile = Profile::const_default();
        let total_items = item_count(descs, 0, None);
        let mut edit_bytes = [0u8; settings_group_data::EDIT_BYTES_LEN];
        edit_bytes[0] = 80;
        let mut strip_cache = SgrpStripCache::new();
        rebuild_strip_cache(&mut strip_cache, descs, 0, None, total_items);
        let mut glyph_cache = common::GlyphCache::new();
        common::warm_glyph_cache(&mut glyph_cache);
        for (name, selected, editing) in [("settings", 1, false), ("settings-edit", 2, true)] {
            super::super::widgets::dump_page(name, |strip, y0| {
                let ctx = SgrpRenderCtx {
                    strip_cache: &strip_cache,
                    group_id: 0,
                    category: None,
                    descs,
                    gs: &gs,
                    profile: &profile,
                    hw_bytes: &[],
                    selected,
                    total_items,
                    editing,
                    edit_bytes: &edit_bytes,
                    edit_cursor: 0,
                    cursor_blink_on: true,
                };
                render_strip(strip, &mut glyph_cache, &ctx, y0, 32);
            });
        }
    }
}
