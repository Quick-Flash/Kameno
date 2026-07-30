/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write as _;

use heapless::String;
use supren_protocol::entity::{DataType, EntityValue, SettingDescriptor};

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

pub(super) fn short_name(full_name: &'static str) -> &'static str {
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
pub(super) fn category_of(full_name: &'static str) -> &'static str {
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
pub(super) fn name_within_category(full_name: &'static str) -> &'static str {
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

pub(super) fn count_in_category(descs: &[SettingDescriptor], group: u8, category: &str) -> usize {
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

pub(super) fn count_writable(descs: &[SettingDescriptor], group: u8) -> usize {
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
