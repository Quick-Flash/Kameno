/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::ui::text::PutText as _;
use supren_no_panic::no_panic;

use heapless::String;
use supren_protocol::entity::{DataType, EntityValue, SettingDescriptor};

#[no_panic]
pub(super) fn group_title(group_id: u8) -> &'static str {
    match group_id {
        0 => "Global settings",
        1 => "Profile",
        3 => "Hardware",
        4 => "ELRS",
        _ => "Settings",
    }
}

/// Hardware settings (group 3) are display-only: they include the input
/// pin/active-level mappings used for navigation itself (e.g. the "Back"
/// button), so editing them live could strand the user with no way back.
#[no_panic]
pub fn is_editable(group_id: u8) -> bool {
    group_id != 3
}

#[no_panic]
pub(super) fn short_name(full_name: &'static str) -> &'static str {
    match full_name.as_bytes().iter().position(|&b| b == b'.') {
        Some(pos) => full_name.get(pos + 1..).unwrap_or(full_name),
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
#[no_panic]
pub(super) fn category_of(full_name: &'static str) -> &'static str {
    let mut dots = full_name
        .bytes()
        .enumerate()
        .filter(|&(_, b)| b == b'.')
        .map(|(pos, _)| pos);
    let segment = match (dots.next(), dots.next()) {
        (Some(first), Some(second)) => full_name.get(first + 1..second),
        (Some(first), None) => full_name.get(..first),
        (None, _) => None,
    };
    segment.unwrap_or(full_name)
}

/// Display name once inside a category page, e.g. `ui.left.pin` -> `left.pin`.
#[no_panic]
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
#[no_panic]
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
#[no_panic]
pub fn use_categories(descs: &[SettingDescriptor], group: u8) -> bool {
    let cats = categories(descs, group);
    cats.len() > 1 && cats.len() < count_writable(descs, group)
}

#[no_panic]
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

#[no_panic]
pub(super) fn count_in_category(descs: &[SettingDescriptor], group: u8, category: &str) -> usize {
    descs
        .iter()
        .filter(|d| d.entity_group == group && !d.is_readonly() && category_of(d.name) == category)
        .count()
}

#[no_panic]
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

#[no_panic]
pub(super) fn count_writable(descs: &[SettingDescriptor], group: u8) -> usize {
    descs
        .iter()
        .filter(|d| d.entity_group == group && !d.is_readonly())
        .count()
}

/// Size of the field-edit working buffer — large enough for the biggest
/// editable field (`Profile.name: [u8; 16]`).
pub const EDIT_BYTES_LEN: usize = 16;

#[no_panic]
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
    match (out.get_mut(..len), struct_bytes.get(offset..end)) {
        (Some(dst), Some(src)) if dst.len() == src.len() => {
            dst.copy_from_slice(src);
            (out, len)
        }
        _ => ([0; EDIT_BYTES_LEN], 0),
    }
}

/// Cycles the character at `cursor` through blank (stored as `\0`) followed
/// by the printable ASCII range ' '..='~', wrapping in either direction.
/// Cycling back to blank lets the user shorten a text field, since
/// `*_str()` accessors truncate at the first `\0`.
#[no_panic]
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

/// `v.clamp(min, max)` without the `min <= max` assertion, which bounds read
/// from a descriptor could violate.
#[inline(always)]
#[no_panic]
fn clamp(v: i32, min: i32, max: i32) -> i32 {
    v.max(min).min(max)
}

#[no_panic]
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
            bytes[0] = clamp(v, min, max) as u8;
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
            bytes[0] = clamp(v, min, max) as i8 as u8;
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
            // Field's `by N` edit step, else 1/50 of the range.
            let step = match u16::from_le_bytes([desc.constraints[4], desc.constraints[5]]) {
                0 => ((range.1 as i32 - range.0 as i32) / 50).max(1),
                by => i32::from(by),
            };
            let v = cur as i32 + delta * step;
            let clamped = clamp(v, range.0 as i32, range.1 as i32) as u16;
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
            let clamped = clamp(v, mn, mx) as i16;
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
            let step = (mx.saturating_sub(mn) / 50).clamp(1, 100_000);
            let new_v = if delta > 0 {
                cur.saturating_add(step * delta as u32)
            } else {
                cur.saturating_sub(step * (-delta) as u32)
            };
            let clamped = new_v.max(mn).min(mx);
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
            let step = (range / 50).clamp(1, 100_000);
            let new_v = cur.saturating_add(step * delta);
            let clamped = new_v.max(mn).min(mx);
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
            let clamped = new_v.max(mn).min(mx);
            bytes[0..4].copy_from_slice(&clamped.to_le_bytes());
        }
        DataType::Bool => {
            bytes[0] = if bytes[0] == 0 { 1 } else { 0 };
        }
        DataType::Enum => {
            if let Some(variants) = desc.enum_variants {
                let current = bytes[0];
                let pos = variants
                    .iter()
                    .position(|v| v.value == current)
                    .unwrap_or(0);
                // Wrap by comparison; no division.
                let new_pos = if delta > 0 {
                    if pos + 1 >= variants.len() {
                        0
                    } else {
                        pos + 1
                    }
                } else if pos == 0 {
                    variants.len().saturating_sub(1)
                } else {
                    pos - 1
                };
                if let Some(variant) = variants.get(new_pos) {
                    bytes[0] = variant.value;
                }
            }
        }
        _ => {}
    }
}

/// Appends the name of enum value `v`, or `?v` when it has no variant.
#[no_panic]
fn put_enum(desc: &SettingDescriptor, v: u8, out: &mut String<16>) {
    if let Some(variants) = desc.enum_variants {
        for variant in variants.iter() {
            if variant.value == v {
                for c in variant.name.chars().take(12) {
                    let _ = out.push(c);
                }
                return;
            }
        }
    }
    out.put("?").put_u32(u32::from(v));
}

/// Appends a scalar value; false when it is not one.
#[no_panic]
fn put_scalar(value: &EntityValue, out: &mut String<16>) -> bool {
    match *value {
        EntityValue::U8(v) => _ = out.put_u32(u32::from(v)),
        EntityValue::U16(v) => _ = out.put_u32(u32::from(v)),
        EntityValue::U32(v) => _ = out.put_u32(v),
        EntityValue::U64(v) => _ = out.put_u64(v),
        EntityValue::I8(v) => _ = out.put_i32(i32::from(v)),
        EntityValue::I16(v) => _ = out.put_i32(i32::from(v)),
        EntityValue::I32(v) => _ = out.put_i32(v),
        EntityValue::I64(v) => _ = out.put_i64(v),
        EntityValue::Bool(v) => _ = out.put(if v { "on" } else { "off" }),
        EntityValue::F32(v) => {
            let tenths = (v * 10.0) as i32;
            out.put_i32(tenths / 10)
                .put(".")
                .put_u32((tenths % 10).unsigned_abs());
        }
        _ => return false,
    }
    true
}

/// Where a number with both bounds sits in its range, 0-100; `None` for
/// anything else. `bytes` starts at the field.
#[no_panic]
pub(super) fn fill_pct(desc: &SettingDescriptor, bytes: &[u8]) -> Option<u32> {
    if !(desc.has_min() && desc.has_max()) {
        return None;
    }
    let c = &desc.constraints;
    let b = |i: usize| bytes.get(i).copied();
    let (v, min, max) = match desc.data_type() {
        DataType::U8 => (f32::from(b(0)?), f32::from(c[0]), f32::from(c[1])),
        DataType::I8 => (
            f32::from(b(0)? as i8),
            f32::from(c[0] as i8),
            f32::from(c[1] as i8),
        ),
        DataType::U16 => (
            f32::from(u16::from_le_bytes([b(0)?, b(1)?])),
            f32::from(u16::from_le_bytes([c[0], c[1]])),
            f32::from(u16::from_le_bytes([c[2], c[3]])),
        ),
        DataType::I16 => (
            f32::from(i16::from_le_bytes([b(0)?, b(1)?])),
            f32::from(i16::from_le_bytes([c[0], c[1]])),
            f32::from(i16::from_le_bytes([c[2], c[3]])),
        ),
        DataType::F32 => (
            f32::from_le_bytes([b(0)?, b(1)?, b(2)?, b(3)?]),
            f32::from_le_bytes([c[0], c[1], c[2], c[3]]),
            f32::from_le_bytes([c[4], c[5], c[6], c[7]]),
        ),
        _ => return None,
    };
    if max.partial_cmp(&min) != Some(core::cmp::Ordering::Greater) {
        return None;
    }
    let pct = (v - min) / (max - min) * 100.0;
    Some(pct.clamp(0.0, 100.0) as u32)
}

#[no_panic]
pub(super) fn fmt_value(desc: &SettingDescriptor, bytes: &[u8], out: &mut String<16>) {
    let offset = desc.field_offset as usize;
    let end = if desc.data_type() == DataType::Bytes {
        (offset + desc.bytes_len() as usize).min(bytes.len())
    } else {
        bytes.len()
    };
    let Some(field_bytes) = bytes.get(offset..end) else {
        let _ = out.push('?');
        return;
    };

    match EntityValue::from_bytes(desc.data_type(), field_bytes) {
        Some(EntityValue::Enum(v)) => put_enum(desc, v, out),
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
                out.put("[").put_u32(b.len() as u32).put("b]");
            }
        }
        Some(value) => {
            if !put_scalar(&value, out) {
                let _ = out.push('?');
            }
        }
        None => {
            let _ = out.push('?');
        }
    }
}

#[no_panic]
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
    let Some(field_bytes) = edit_bytes.get(..len) else {
        return;
    };
    match EntityValue::from_bytes(desc.data_type(), field_bytes) {
        Some(EntityValue::Enum(v)) => put_enum(desc, v, out),
        Some(value) => {
            if !put_scalar(&value, out) {
                let _ = out.push('?');
            }
        }
        None => {
            let _ = out.push('?');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_of_buckets_by_sub_group() {
        assert_eq!(category_of("volume"), "volume");
        assert_eq!(category_of("display.spi"), "display");
        assert_eq!(category_of("io_config.ui.left"), "ui");
        assert_eq!(category_of("io_config.ui.left.pin"), "ui");
    }
}
