/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write as _;

use embedded_graphics::geometry::{Point, Size};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::primitives::{PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::text::{Alignment, Text};
use embedded_graphics::{draw_target::DrawTarget, prelude::*};
use heapless::String;
use matrix_gui::prelude::*;
use multi_mono_font::MultiMonoTextStyle;
use supren_protocol::entity::{DataType, EntityValue, SettingDescriptor};

use crate::settings::{GlobalSettings, Profile};
use crate::ui::display::{
    ACCENT_TITLE, BODY_FONT, TITLE_FONT, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG, panel_bg_style,
};

matrix_gui::free_form_region!(
    RegionId,
    (TITLE, 0, 4, 240, 24),
    (LIST, 0, 32, 240, 266),
    (HINT, 0, 302, 240, 14),
);

pub const ROW_H: i32 = 12;
pub const MAX_VISIBLE: usize = 22;
const NAME_X: i32 = 4;
const VALUE_X: i32 = 236; // right-align anchor
pub const LIST_TOP: i32 = 32;
/// Width of the scrollbar column at the right edge (see `draw_scrollbar`'s
/// `TRACK_W`). The row-recolor fast path skips these columns so the scrollbar
/// isn't corrupted when the highlight passes over it.
pub const SCROLLBAR_W: i32 = 2;

/// Height of the hardware vertical-scroll area (the list region), in pixels.
pub const VSA_PX: i32 = MAX_VISIBLE as i32 * ROW_H;

/// Framebuffer/GRAM slot top-y where list item `item` is stored in the circular
/// scroll buffer. Storage is a fixed ring (item `i` always lives at the same
/// slot); the panel's VSCSAD rotates the ring so the current top item is shown
/// at the top of the list. At `scroll == 0` this equals the on-screen row
/// position, so unscrolled rendering is unchanged.
pub fn slot_top(item: usize) -> i32 {
    LIST_TOP + (item as i32 * ROW_H).rem_euclid(VSA_PX)
}

/// Pixel scroll offset within the ring for a top-row index `scroll`.
pub fn ring_offset_px(scroll: usize) -> i32 {
    (scroll as i32 * ROW_H).rem_euclid(VSA_PX)
}

/// The ring slot top-y that should appear at on-screen list offset `screen_off`
/// (pixels below `LIST_TOP`) for the given `scroll`. Used to place screen-fixed
/// chrome — the scrollbar thumb — into the scrolling ring so VSCSAD rotates it
/// back to its fixed screen position.
pub fn slot_for_screen_off(scroll: usize, screen_off: i32) -> i32 {
    LIST_TOP + (ring_offset_px(scroll) + screen_off).rem_euclid(VSA_PX)
}

/// Vertical span `(y0, y1)` covering the visible rows `view_a..=view_b` (given
/// in either order) within the `LIST` region. Lets the renderer transmit only
/// the rows that changed on a selection move rather than the whole screen.
pub fn row_band(view_a: usize, view_b: usize) -> (i32, i32) {
    let lo = view_a.min(view_b) as i32;
    let hi = view_a.max(view_b) as i32;
    (LIST_TOP + lo * ROW_H, LIST_TOP + (hi + 1) * ROW_H)
}

pub(super) fn group_title(group_id: u8) -> &'static str {
    match group_id {
        0 => "GLOBAL SETTINGS",
        1 => "PROFILE",
        3 => "HARDWARE",
        _ => "SETTINGS",
    }
}

/// Hardware settings (group 3) are display-only: they include the input
/// pin/active-level mappings used for navigation itself (e.g. the "Back"
/// button), so editing them live could strand the user with no way back.
pub fn is_editable(group_id: u8) -> bool {
    group_id != 3
}

pub fn short_name(full_name: &'static str) -> &'static str {
    match full_name.as_bytes().iter().position(|&b| b == b'.') {
        Some(pos) => &full_name[pos + 1..],
        None => full_name,
    }
}

/// The category a setting is bucketed under in its group's category list.
///
/// Buckets by the entity's immediate sub-group: a deeply-nested field (≥3 path
/// segments, e.g. `io_config.ui.left.pin`) groups by its *second* segment (`ui`),
/// while a shallow field (e.g. `display.spi`) groups by its *first* segment
/// (`display`). Flat structs (Global/Profile leaves like `volume`, a single
/// segment) fall back to the whole name, so every setting becomes its own category
/// and `use_categories` won't bucket them.
pub fn category_of(full_name: &'static str) -> &'static str {
    let mut parts = full_name.split('.');
    let first = parts.next().unwrap_or(full_name);
    let second = parts.next();
    let has_third = parts.next().is_some();
    match second {
        Some(sub) if has_third => sub,
        _ => first,
    }
}

/// Display name once inside a category page, e.g. `ui.left.pin` -> `left.pin`.
pub fn name_within_category(full_name: &'static str) -> &'static str {
    short_name(short_name(full_name))
}

/// Max distinct categories tracked per settings group. Sized with headroom over the
/// hardware group's current bucketing (io_config's ui/encoder/trims/switches plus one
/// per peripheral: display/mcp23017/dfplayer/neopixel) so adding a peripheral or an
/// io_config sub-group can't silently drop a category off the menu.
pub const MAX_CATEGORIES: usize = 16;

/// Distinct categories for `group`, in first-seen order, paired with how many
/// settings fall into each.
pub fn categories(
    descs: &[SettingDescriptor],
    group: u8,
) -> heapless::Vec<(&'static str, usize), MAX_CATEGORIES> {
    let mut cats: heapless::Vec<(&'static str, usize), MAX_CATEGORIES> = heapless::Vec::new();
    for d in descs
        .iter()
        .filter(|d| d.entity_group == group && !d.is_readonly())
    {
        let cat = category_of(d.name);
        if let Some(entry) = cats.iter_mut().find(|(c, _)| *c == cat) {
            entry.1 += 1;
        } else {
            let _ = cats.push((cat, 1));
        }
    }
    cats
}

/// Whether `group` should be browsed via a category list first — only
/// worthwhile if grouping actually collapses the list (fewer categories than
/// settings).
pub fn use_categories(descs: &[SettingDescriptor], group: u8) -> bool {
    let cats = categories(descs, group);
    cats.len() > 1 && cats.len() < count_writable(descs, group)
}

pub fn nth_in_category<'a>(
    descs: &'a [SettingDescriptor],
    group: u8,
    category: &str,
    n: usize,
) -> Option<&'a SettingDescriptor> {
    descs
        .iter()
        .filter(|d| d.entity_group == group && !d.is_readonly() && category_of(d.name) == category)
        .nth(n)
}

pub fn count_in_category(descs: &[SettingDescriptor], group: u8, category: &str) -> usize {
    descs
        .iter()
        .filter(|d| d.entity_group == group && !d.is_readonly() && category_of(d.name) == category)
        .count()
}

pub fn nth_writable(
    descs: &[SettingDescriptor],
    group: u8,
    n: usize,
) -> Option<&SettingDescriptor> {
    descs
        .iter()
        .filter(|d| d.entity_group == group && !d.is_readonly())
        .nth(n)
}

pub fn count_writable(descs: &[SettingDescriptor], group: u8) -> usize {
    descs
        .iter()
        .filter(|d| d.entity_group == group && !d.is_readonly())
        .count()
}

/// Size of the field-edit working buffer — large enough for the biggest
/// editable field (`Profile.name: [u8; 16]`).
pub const EDIT_BYTES_LEN: usize = 16;

pub fn copy_field(desc: &SettingDescriptor, struct_bytes: &[u8]) -> ([u8; EDIT_BYTES_LEN], usize) {
    let offset = desc.field_offset as usize;
    let len = match desc.data_type() {
        DataType::U8 | DataType::I8 | DataType::Bool | DataType::Enum => 1,
        DataType::U16 | DataType::I16 => 2,
        DataType::U32 | DataType::I32 | DataType::F32 => 4,
        DataType::U64 | DataType::I64 => 8,
        DataType::Bytes => (desc.bytes_len() as usize).min(EDIT_BYTES_LEN),
        _ => return ([0; EDIT_BYTES_LEN], 0),
    };
    let end = offset + len;
    if end > struct_bytes.len() {
        return ([0; EDIT_BYTES_LEN], 0);
    }
    let mut out = [0u8; EDIT_BYTES_LEN];
    out[..len].copy_from_slice(&struct_bytes[offset..end]);
    (out, len)
}

/// Cycles the character at `cursor` through blank (stored as `\0`) followed
/// by the printable ASCII range ' '..='~', wrapping in either direction.
/// Cycling back to blank lets the user shorten a text field, since
/// `*_str()` accessors truncate at the first `\0`.
pub fn adjust_text_char(bytes: &mut [u8; EDIT_BYTES_LEN], cursor: usize, delta: i32) {
    const PRINTABLE_LO: u8 = b' ';
    const PRINTABLE_HI: u8 = b'~';
    const COUNT: i32 = (PRINTABLE_HI - PRINTABLE_LO) as i32 + 2; // blank + printable range

    let Some(byte) = bytes.get_mut(cursor) else {
        return;
    };
    let idx = if (PRINTABLE_LO..=PRINTABLE_HI).contains(byte) {
        (*byte - PRINTABLE_LO) as i32 + 1
    } else {
        0
    };
    let new_idx = (idx + delta).rem_euclid(COUNT);
    *byte = if new_idx == 0 {
        0
    } else {
        PRINTABLE_LO + (new_idx - 1) as u8
    };
}

pub fn adjust(desc: &SettingDescriptor, bytes: &mut [u8; EDIT_BYTES_LEN], delta: i32) {
    match desc.data_type() {
        DataType::U8 => {
            let v = bytes[0] as i32 + delta;
            let min = if desc.has_min() {
                desc.constraints[0] as i32
            } else {
                0
            };
            let max = if desc.has_max() {
                desc.constraints[1] as i32
            } else {
                255
            };
            bytes[0] = v.clamp(min, max) as u8;
        }
        DataType::I8 => {
            let v = bytes[0] as i8 as i32 + delta;
            let min = if desc.has_min() {
                desc.constraints[0] as i8 as i32
            } else {
                i8::MIN as i32
            };
            let max = if desc.has_max() {
                desc.constraints[1] as i8 as i32
            } else {
                i8::MAX as i32
            };
            bytes[0] = v.clamp(min, max) as i8 as u8;
        }
        DataType::U16 => {
            let cur = u16::from_le_bytes([bytes[0], bytes[1]]);
            let range = {
                let mn = if desc.has_min() {
                    u16::from_le_bytes([desc.constraints[0], desc.constraints[1]])
                } else {
                    u16::MIN
                };
                let mx = if desc.has_max() {
                    u16::from_le_bytes([desc.constraints[2], desc.constraints[3]])
                } else {
                    u16::MAX
                };
                (mn, mx)
            };
            let step = ((range.1 as i32 - range.0 as i32) / 50).max(1);
            let v = cur as i32 + delta * step;
            let clamped = v.clamp(range.0 as i32, range.1 as i32) as u16;
            bytes[0..2].copy_from_slice(&clamped.to_le_bytes());
        }
        DataType::I16 => {
            let cur = i16::from_le_bytes([bytes[0], bytes[1]]);
            let mn = if desc.has_min() {
                i16::from_le_bytes([desc.constraints[0], desc.constraints[1]]) as i32
            } else {
                i16::MIN as i32
            };
            let mx = if desc.has_max() {
                i16::from_le_bytes([desc.constraints[2], desc.constraints[3]]) as i32
            } else {
                i16::MAX as i32
            };
            let step = ((mx - mn) / 50).max(1);
            let v = cur as i32 + delta * step;
            let clamped = v.clamp(mn, mx) as i16;
            bytes[0..2].copy_from_slice(&clamped.to_le_bytes());
        }
        DataType::U32 => {
            let cur = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            let mn = if desc.has_min() {
                u32::from_le_bytes([
                    desc.constraints[0],
                    desc.constraints[1],
                    desc.constraints[2],
                    desc.constraints[3],
                ])
            } else {
                u32::MIN
            };
            let mx = if desc.has_max() {
                u32::from_le_bytes([
                    desc.constraints[4],
                    desc.constraints[5],
                    desc.constraints[6],
                    desc.constraints[7],
                ])
            } else {
                u32::MAX
            };
            let step = ((mx.saturating_sub(mn) as i64 / 50).max(1) as u32).min(100_000);
            let new_v = if delta > 0 {
                cur.saturating_add(step * delta as u32)
            } else {
                cur.saturating_sub(step * (-delta) as u32)
            };
            let clamped = new_v.clamp(mn, mx);
            bytes[0..4].copy_from_slice(&clamped.to_le_bytes());
        }
        DataType::I32 => {
            let cur = i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            let mn = if desc.has_min() {
                i32::from_le_bytes([
                    desc.constraints[0],
                    desc.constraints[1],
                    desc.constraints[2],
                    desc.constraints[3],
                ])
            } else {
                i32::MIN
            };
            let mx = if desc.has_max() {
                i32::from_le_bytes([
                    desc.constraints[4],
                    desc.constraints[5],
                    desc.constraints[6],
                    desc.constraints[7],
                ])
            } else {
                i32::MAX
            };
            let range = mx.saturating_sub(mn);
            let step = ((range as i64 / 50).max(1) as i32).min(100_000);
            let new_v = cur.saturating_add(step * delta);
            let clamped = new_v.clamp(mn, mx);
            bytes[0..4].copy_from_slice(&clamped.to_le_bytes());
        }
        DataType::F32 => {
            let cur = f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            let mn = if desc.has_min() {
                f32::from_le_bytes([
                    desc.constraints[0],
                    desc.constraints[1],
                    desc.constraints[2],
                    desc.constraints[3],
                ])
            } else {
                f32::NEG_INFINITY
            };
            let mx = if desc.has_max() {
                f32::from_le_bytes([
                    desc.constraints[4],
                    desc.constraints[5],
                    desc.constraints[6],
                    desc.constraints[7],
                ])
            } else {
                f32::INFINITY
            };
            let step = if mx.is_finite() && mn.is_finite() {
                ((mx - mn) / 50.0).max(0.01)
            } else {
                0.1
            };
            let new_v = cur + step * delta as f32;
            let clamped = new_v.clamp(mn, mx);
            bytes[0..4].copy_from_slice(&clamped.to_le_bytes());
        }
        DataType::Bool => {
            bytes[0] = if bytes[0] == 0 { 1 } else { 0 };
        }
        DataType::Enum => {
            if let Some(variants_fn) = desc.enum_variants {
                let variants = variants_fn();
                if !variants.is_empty() {
                    let current = bytes[0];
                    let pos = variants
                        .iter()
                        .position(|v| v.value == current)
                        .unwrap_or(0);
                    let new_pos = if delta > 0 {
                        (pos + 1) % variants.len()
                    } else {
                        (pos + variants.len() - 1) % variants.len()
                    };
                    bytes[0] = variants[new_pos].value;
                }
            }
        }
        _ => {}
    }
}

pub(super) fn fmt_value(desc: &SettingDescriptor, bytes: &[u8], out: &mut String<16>) {
    let offset = desc.field_offset as usize;
    if offset >= bytes.len() {
        let _ = out.push('?');
        return;
    }
    let end = if desc.data_type() == DataType::Bytes {
        (offset + desc.bytes_len() as usize).min(bytes.len())
    } else {
        bytes.len()
    };
    let field_bytes = &bytes[offset..end];

    match EntityValue::from_bytes(desc.data_type(), field_bytes) {
        Some(EntityValue::U8(v)) => {
            let _ = write!(out, "{}", v);
        }
        Some(EntityValue::U16(v)) => {
            let _ = write!(out, "{}", v);
        }
        Some(EntityValue::U32(v)) => {
            let _ = write!(out, "{}", v);
        }
        Some(EntityValue::U64(v)) => {
            let _ = write!(out, "{}", v);
        }
        Some(EntityValue::I8(v)) => {
            let _ = write!(out, "{}", v);
        }
        Some(EntityValue::I16(v)) => {
            let _ = write!(out, "{}", v);
        }
        Some(EntityValue::I32(v)) => {
            let _ = write!(out, "{}", v);
        }
        Some(EntityValue::I64(v)) => {
            let _ = write!(out, "{}", v);
        }
        Some(EntityValue::Bool(v)) => {
            let _ = out.push_str(if v { "on" } else { "off" });
        }
        Some(EntityValue::F32(v)) => {
            let tenths = (v * 10.0) as i32;
            let whole = tenths / 10;
            let frac = (tenths % 10).unsigned_abs();
            let _ = write!(out, "{}.{}", whole, frac);
        }
        Some(EntityValue::Enum(v)) => {
            if let Some(variants_fn) = desc.enum_variants {
                for vt in variants_fn().iter() {
                    if vt.value == v {
                        for c in vt.name.chars().take(12) {
                            let _ = out.push(c);
                        }
                        return;
                    }
                }
            }
            let _ = write!(out, "?{}", v);
        }
        Some(EntityValue::Bytes(b)) => {
            if desc.is_utf8() {
                if let Ok(s) = core::str::from_utf8(b) {
                    let trimmed = s.trim_end_matches('\0');
                    if trimmed.is_empty() {
                        let _ = out.push('-');
                    } else {
                        // A `\0` mid-string is a "blank" character (see
                        // `adjust_text_char`) — render it as a space, not
                        // the font's missing-glyph fallback ('?').
                        for c in trimmed.chars().take(EDIT_BYTES_LEN) {
                            let _ = out.push(if c == '\0' { ' ' } else { c });
                        }
                    }
                } else {
                    let _ = out.push_str("?utf8");
                }
            } else {
                let _ = write!(out, "[{}b]", b.len());
            }
        }
        _ => {
            let _ = out.push('?');
        }
    }
}

pub(super) fn fmt_edit_value(
    desc: &SettingDescriptor,
    edit_bytes: &[u8; EDIT_BYTES_LEN],
    out: &mut String<16>,
) {
    if desc.data_type() == DataType::Bytes {
        // Render every slot (blank -> space) so the string has a fixed
        // width and the cursor's pixel offset is a simple multiple of the
        // character width.
        for &b in edit_bytes.iter() {
            let _ = out.push(if b == 0 { ' ' } else { b as char });
        }
        return;
    }
    let len = match desc.data_type() {
        DataType::U8 | DataType::I8 | DataType::Bool | DataType::Enum => 1,
        DataType::U16 | DataType::I16 => 2,
        DataType::U32 | DataType::I32 | DataType::F32 => 4,
        DataType::U64 | DataType::I64 => 8,
        _ => return,
    };
    match EntityValue::from_bytes(desc.data_type(), &edit_bytes[..len]) {
        Some(EntityValue::U8(v)) => {
            let _ = write!(out, "{}", v);
        }
        Some(EntityValue::U16(v)) => {
            let _ = write!(out, "{}", v);
        }
        Some(EntityValue::U32(v)) => {
            let _ = write!(out, "{}", v);
        }
        Some(EntityValue::I8(v)) => {
            let _ = write!(out, "{}", v);
        }
        Some(EntityValue::I16(v)) => {
            let _ = write!(out, "{}", v);
        }
        Some(EntityValue::I32(v)) => {
            let _ = write!(out, "{}", v);
        }
        Some(EntityValue::Bool(v)) => {
            let _ = out.push_str(if v { "on" } else { "off" });
        }
        Some(EntityValue::F32(v)) => {
            let tenths = (v * 10.0) as i32;
            let whole = tenths / 10;
            let frac = (tenths % 10).unsigned_abs();
            let _ = write!(out, "{}.{}", whole, frac);
        }
        Some(EntityValue::Enum(v)) => {
            if let Some(variants_fn) = desc.enum_variants {
                for vt in variants_fn().iter() {
                    if vt.value == v {
                        for c in vt.name.chars().take(12) {
                            let _ = out.push(c);
                        }
                        return;
                    }
                }
            }
            let _ = write!(out, "?{}", v);
        }
        _ => {
            let _ = out.push('?');
        }
    }
}

/// Draws the scroll-position track + thumb at the right edge of `LIST`, if
/// `total` exceeds `MAX_VISIBLE`.
fn draw_scrollbar<D>(ui: &mut Ui<'_, D, Rgb565>, total: usize, scroll: usize)
where
    D: DrawTarget<Color = Rgb565>,
{
    if total <= MAX_VISIBLE {
        return;
    }

    const TRACK_X: i32 = 238;
    const TRACK_W: u32 = SCROLLBAR_W as u32;
    const TRACK_H: i32 = MAX_VISIBLE as i32 * ROW_H;
    const MIN_THUMB_H: i32 = 8;

    let thumb_h = (TRACK_H * MAX_VISIBLE as i32 / total as i32).max(MIN_THUMB_H);
    let max_scroll = total - MAX_VISIBLE;
    // On-screen offset of the thumb below the list top.
    let thumb_off = if max_scroll > 0 {
        (TRACK_H - thumb_h) * scroll as i32 / max_scroll as i32
    } else {
        0
    };

    // The track is uniform, so it's rotation-invariant under VSCSAD — draw it
    // once spanning the whole scroll area.
    ui.draw(
        &Rectangle::new(
            Point::new(TRACK_X, LIST_TOP),
            Size::new(TRACK_W, TRACK_H as u32),
        )
        .into_styled(PrimitiveStyleBuilder::new().fill_color(TOKYO_BG).build()),
    )
    .ok();

    // The thumb is screen-fixed chrome, so it must be written into the ring at
    // the slot that VSCSAD rotates back to `thumb_off`. That slot range can
    // wrap the VSA boundary, so draw it in up to two segments.
    let thumb_style = PrimitiveStyleBuilder::new()
        .fill_color(TOKYO_COMMENT)
        .build();
    let slot_start = (ring_offset_px(scroll) + thumb_off).rem_euclid(VSA_PX);
    let first_h = (VSA_PX - slot_start).min(thumb_h);
    ui.draw(
        &Rectangle::new(
            Point::new(TRACK_X, LIST_TOP + slot_start),
            Size::new(TRACK_W, first_h as u32),
        )
        .into_styled(thumb_style),
    )
    .ok();
    if thumb_h > first_h {
        // The hardware VSA is one line taller than the 264px ring (the extra
        // line is the blank scroll seam, scanned between the ring's wrap). When
        // the thumb straddles the wrap its two halves are split by that seam
        // line on screen — paint the seam too so there's no 1px gap.
        ui.draw(
            &Rectangle::new(
                Point::new(TRACK_X, LIST_TOP + VSA_PX),
                Size::new(TRACK_W, 1),
            )
            .into_styled(thumb_style),
        )
        .ok();
        ui.draw(
            &Rectangle::new(
                Point::new(TRACK_X, LIST_TOP),
                Size::new(TRACK_W, (thumb_h - first_h) as u32),
            )
            .into_styled(thumb_style),
        )
        .ok();
    }
}

/// Top-level page for a group bucketed by `use_categories` — lists each
/// category with its item count; selecting one drills into `render_items`
/// filtered to that category.
fn render_categories<D>(
    ui: &mut Ui<'_, D, Rgb565>,
    group_id: u8,
    descs: &[SettingDescriptor],
    scroll: usize,
    selected: usize,
    redraw_band: Option<(i32, i32)>,
) where
    D: DrawTarget<Color = Rgb565>,
{
    ui.lazy_draw(TITLE.id(), |ui| {
        ui.add(
            Label::new(TITLE, group_title(group_id))
                .with_font(TITLE_FONT)
                .with_align(HorizontalAlign::Center)
                .with_color(ACCENT_TITLE),
        )
    });

    let sel_color = TOKYO_COMMENT;
    let normal_style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
    let inv_style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_BG);

    let cats = categories(descs, group_id);
    let total = cats.len();

    ui.lazy_draw(LIST.id(), |ui| {
        if redraw_band.is_none() {
            ui.draw(&LIST.rectangle().into_styled(panel_bg_style()))
                .ok();
        }

        for (row, (name, count)) in cats.iter().enumerate() {
            if row < scroll || row >= scroll + MAX_VISIBLE {
                continue;
            }
            // Circular ring slot (HW scroll); equals the screen row at scroll 0.
            let row_top = slot_top(row);
            if !row_in_band(redraw_band, row_top) {
                continue;
            }
            // On a partial redraw, clear this row's background before
            // repainting (the whole-LIST fill above is skipped).
            if redraw_band.is_some() {
                ui.draw(
                    &Rectangle::new(Point::new(0, row_top), Size::new(240, ROW_H as u32))
                        .into_styled(panel_bg_style()),
                )
                .ok();
            }
            let text_y = row_top + ROW_H - 2;

            let is_selected = row == selected;
            if is_selected {
                ui.draw(
                    &Rectangle::new(Point::new(0, row_top), Size::new(240, ROW_H as u32))
                        .into_styled(PrimitiveStyleBuilder::new().fill_color(sel_color).build()),
                )
                .ok();
            }
            let style = if is_selected { inv_style } else { normal_style };

            ui.draw(&Text::with_alignment(
                name,
                Point::new(NAME_X, text_y),
                style,
                Alignment::Left,
            ))
            .ok();

            let mut val: String<16> = String::new();
            let _ = write!(val, "{}", count);
            ui.draw(&Text::with_alignment(
                &val,
                Point::new(VALUE_X, text_y),
                style,
                Alignment::Right,
            ))
            .ok();
        }

        // Always redraw the scrollbar last: a selected row's full-width
        // highlight paints over the scrollbar column, so it must be repainted
        // on top — even on a partial redraw — or it vanishes under the cursor.
        draw_scrollbar(ui, total, scroll);

        if let Ok(ws) = ui.get_widget_state(LIST.id()) {
            ws.set_status(RenderStatus::Rendered);
        }
        Response::from_change(false)
    });

    ui.lazy_draw(HINT.id(), |ui| {
        ui.add(
            Label::new(HINT, "back   ctr: select")
                .with_font(BODY_FONT)
                .with_color(TOKYO_COMMENT)
                .with_align(HorizontalAlign::Center),
        )
    });
}

/// Renders a settings group page. If `category` is `None` and `group_id`'s
/// settings are bucketed (see `use_categories`), shows the category list
/// instead of the flat item list; otherwise (or once a category has been
/// selected) shows the items, optionally filtered to `category`.
#[allow(clippy::too_many_arguments)]
pub fn render<D>(
    ui: &mut Ui<'_, D, Rgb565>,
    group_id: u8,
    category: Option<&'static str>,
    descs: &[SettingDescriptor],
    gs: &GlobalSettings,
    profile: &Profile,
    hw_bytes: &[u8],
    scroll: usize,
    selected: usize,
    editing: bool,
    edit_bytes: &[u8; EDIT_BYTES_LEN],
    edit_cursor: usize,
    is_editable: bool,
    cursor_blink_on: bool,
    cursor_selected: bool,
    // `None` redraws every visible row; `Some((y0, y1))` redraws only the LIST
    // rows overlapping that pixel band (a selection move's old + new rows), so
    // the common case rasterizes 2 rows instead of all `MAX_VISIBLE`.
    redraw_band: Option<(i32, i32)>,
) where
    D: DrawTarget<Color = Rgb565>,
{
    if category.is_none() && use_categories(descs, group_id) {
        render_categories(ui, group_id, descs, scroll, selected, redraw_band);
        return;
    }

    render_items(
        ui,
        group_id,
        category,
        descs,
        gs,
        profile,
        hw_bytes,
        scroll,
        selected,
        editing,
        edit_bytes,
        edit_cursor,
        is_editable,
        cursor_blink_on,
        cursor_selected,
        redraw_band,
    );
}

/// Whether the row at `row_top` overlaps `band` (a pixel range). On a full
/// redraw (`None`) every row qualifies; on a partial redraw only the rows in
/// the band are repainted and the rest keep their prior framebuffer content.
fn row_in_band(band: Option<(i32, i32)>, row_top: i32) -> bool {
    match band {
        None => true,
        Some((y0, y1)) => row_top < y1 && row_top + ROW_H > y0,
    }
}

#[allow(clippy::too_many_arguments)]
fn render_items<D>(
    ui: &mut Ui<'_, D, Rgb565>,
    group_id: u8,
    category: Option<&'static str>,
    descs: &[SettingDescriptor],
    gs: &GlobalSettings,
    profile: &Profile,
    hw_bytes: &[u8],
    scroll: usize,
    selected: usize,
    editing: bool,
    edit_bytes: &[u8; EDIT_BYTES_LEN],
    edit_cursor: usize,
    is_editable: bool,
    cursor_blink_on: bool,
    cursor_selected: bool,
    redraw_band: Option<(i32, i32)>,
) where
    D: DrawTarget<Color = Rgb565>,
{
    let mut title: String<24> = String::new();
    let _ = title.push_str(group_title(group_id));
    if let Some(cat) = category {
        let _ = title.push_str(": ");
        for c in cat.chars() {
            let _ = title.push(c.to_ascii_uppercase());
        }
    }
    ui.lazy_draw(TITLE.id(), |ui| {
        ui.add(
            Label::new(TITLE, &title)
                .with_font(TITLE_FONT)
                .with_align(HorizontalAlign::Center)
                .with_color(ACCENT_TITLE),
        )
    });

    // SAFETY: GlobalSettings and Profile are plain data structs; we read only at
    // descriptor-validated offsets.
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

    let sel_color = TOKYO_COMMENT;
    let edit_color = ACCENT_TITLE;
    let normal_style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
    let inv_style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_BG);

    let in_group = |d: &SettingDescriptor| {
        d.entity_group == group_id
            && !d.is_readonly()
            && category.is_none_or(|c| category_of(d.name) == c)
    };

    let total = descs.iter().filter(|d| in_group(d)).count();

    let mut editing_text_field = false;

    ui.lazy_draw(LIST.id(), |ui| {
        if redraw_band.is_none() {
            ui.draw(&LIST.rectangle().into_styled(panel_bg_style()))
                .ok();
        }

        let mut row = 0usize;
        for desc in descs.iter().filter(|d| in_group(d)) {
            if row < scroll {
                row += 1;
                continue;
            }
            if row >= scroll + MAX_VISIBLE {
                break;
            }
            // Circular ring slot (HW scroll); equals the screen row at scroll 0.
            let row_top = slot_top(row);
            if !row_in_band(redraw_band, row_top) {
                row += 1;
                continue;
            }
            // On a partial redraw, clear this row's background before
            // repainting (the whole-LIST fill above is skipped).
            if redraw_band.is_some() {
                ui.draw(
                    &Rectangle::new(Point::new(0, row_top), Size::new(240, ROW_H as u32))
                        .into_styled(panel_bg_style()),
                )
                .ok();
            }
            let text_y = row_top + ROW_H - 2;

            let is_selected = row == selected;
            let is_editing_this = is_selected && editing;

            if is_editing_this {
                ui.draw(
                    &Rectangle::new(Point::new(0, row_top), Size::new(240, ROW_H as u32))
                        .into_styled(PrimitiveStyleBuilder::new().fill_color(edit_color).build()),
                )
                .ok();
            } else if is_selected {
                ui.draw(
                    &Rectangle::new(Point::new(0, row_top), Size::new(240, ROW_H as u32))
                        .into_styled(PrimitiveStyleBuilder::new().fill_color(sel_color).build()),
                )
                .ok();
            }

            let style = if is_selected { inv_style } else { normal_style };

            let name = if category.is_some() {
                name_within_category(desc.name)
            } else {
                short_name(desc.name)
            };
            ui.draw(&Text::with_alignment(
                name,
                Point::new(NAME_X, text_y),
                style,
                Alignment::Left,
            ))
            .ok();

            let mut val: String<16> = String::new();
            if is_editing_this {
                fmt_edit_value(desc, edit_bytes, &mut val);
            } else if !struct_bytes.is_empty() {
                fmt_value(desc, struct_bytes, &mut val);
            }
            ui.draw(&Text::with_alignment(
                &val,
                Point::new(VALUE_X, text_y),
                style,
                Alignment::Right,
            ))
            .ok();

            if is_editing_this && desc.data_type() == DataType::Bytes {
                editing_text_field = true;
                // FONT_6X10 glyphs are 6px wide; `val` is padded to
                // EDIT_BYTES_LEN chars by fmt_edit_value, so its on-screen
                // width is fixed and the cursor's x offset is a simple
                // multiple of the glyph width.
                const CHAR_W: i32 = 6;
                let text_w = EDIT_BYTES_LEN as i32 * CHAR_W;
                let cursor_x = VALUE_X - text_w + edit_cursor as i32 * CHAR_W;

                // Block cursor: paint the cursor cell in a dark color, then
                // redraw just that character on top in the foreground color
                // — an inverted block, much more visible than a thin
                // underline. Blinks (toggling on/off) to mark the cursor
                // position as not-yet-edited, like a text-input caret.
                if cursor_blink_on {
                    ui.draw(
                        &Rectangle::new(
                            Point::new(cursor_x, row_top),
                            Size::new(CHAR_W as u32, ROW_H as u32),
                        )
                        .into_styled(PrimitiveStyleBuilder::new().fill_color(TOKYO_BG).build()),
                    )
                    .ok();

                    let cursor_byte = edit_bytes[edit_cursor];
                    let cursor_char = if cursor_byte == 0 {
                        ' '
                    } else {
                        cursor_byte as char
                    };
                    let mut cursor_str: String<1> = String::new();
                    let _ = cursor_str.push(cursor_char);
                    ui.draw(&Text::with_alignment(
                        &cursor_str,
                        Point::new(cursor_x, text_y),
                        MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG),
                        Alignment::Left,
                    ))
                    .ok();
                }
            }

            row += 1;
        }

        // Always last, on top of the rows' full-width highlights (see
        // `render_categories`).
        draw_scrollbar(ui, total, scroll);

        if let Ok(ws) = ui.get_widget_state(LIST.id()) {
            ws.set_status(RenderStatus::Rendered);
        }
        Response::from_change(false)
    });

    let hint: &'static str = if editing_text_field {
        if cursor_selected {
            "^v/whl:char ctr:deselect hold back:cancel"
        } else {
            "<>:cursor ctr:select hold ctr:save"
        }
    } else if editing {
        "back: cancel   ctr: save"
    } else if is_editable && total > 0 {
        "back   ctr: edit"
    } else {
        "back"
    };

    ui.lazy_draw(HINT.id(), |ui| {
        ui.add(
            Label::new(HINT, hint)
                .with_font(BODY_FONT)
                .with_color(TOKYO_COMMENT)
                .with_align(HorizontalAlign::Center),
        )
    });
}
