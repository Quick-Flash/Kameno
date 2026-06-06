/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use gpui::{AnyElement, Context, *};

use super::super::BuildPanel;
use super::{SchemaEntry, SettingsCmd};

pub struct StepBtnParams {
    pub id: u16,
    pub dir: i32,
    pub dtype: u8,
    pub constraints: [u8; 16],
    pub flags: u8,
    pub viewing_active: bool,
    pub viewed_idx: u8,
}

pub fn step_btn(
    label: &'static str,
    element_id: u64,
    p: StepBtnParams,
    cx: &mut gpui::Context<BuildPanel>,
) -> impl IntoElement {
    let StepBtnParams {
        id,
        dir,
        dtype,
        constraints,
        flags,
        viewing_active,
        viewed_idx,
    } = p;
    div()
        .id(ElementId::Integer(element_id))
        .w(px(18.))
        .h(px(18.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .text_xs()
        .flex_shrink_0()
        .bg(rgb(0x21262d))
        .text_color(rgb(0x8b949e))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(0x30363d)).text_color(rgb(0xc9d1d9)))
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(s) = &mut this.settings {
                let cur = if viewing_active {
                    s.pending.get(&id).or_else(|| s.values.get(&id)).cloned()
                } else {
                    s.pending_instance
                        .get(&(viewed_idx, id))
                        .cloned()
                        .or_else(|| {
                            s.all_instances
                                .get(&(1u8, viewed_idx))
                                .and_then(|m| m.get(&id))
                                .cloned()
                        })
                };
                if let Some(cur) = cur
                    && let Some(new_val) = step_numeric_value(dtype, &cur, dir, constraints, flags)
                {
                    if viewing_active {
                        s.pending.insert(id, new_val);
                    } else {
                        s.pending_instance.insert((viewed_idx, id), new_val);
                    }
                }
            }
            cx.notify();
        }))
        .child(label)
}

pub fn step_numeric_value(
    dtype: u8,
    bytes: &[u8],
    dir: i32,
    constraints: [u8; 16],
    flags: u8,
) -> Option<Vec<u8>> {
    let has_min = (flags & 0x04) != 0;
    let has_max = (flags & 0x08) != 0;
    let c = &constraints;
    match dtype {
        0 => {
            let v = *bytes.first()? as i64;
            let min = if has_min { c[0] as i64 } else { 0 };
            let max = if has_max { c[1] as i64 } else { u8::MAX as i64 };
            Some(vec![(v + dir as i64).clamp(min, max) as u8])
        }
        1 => {
            let v = bytes
                .get(..2)
                .and_then(|b| b.try_into().ok())
                .map(u16::from_le_bytes)? as i64;
            let min = if has_min {
                u16::from_le_bytes([c[0], c[1]]) as i64
            } else {
                0
            };
            let max = if has_max {
                u16::from_le_bytes([c[2], c[3]]) as i64
            } else {
                u16::MAX as i64
            };
            Some(
                ((v + dir as i64).clamp(min, max) as u16)
                    .to_le_bytes()
                    .to_vec(),
            )
        }
        2 => {
            let v = bytes
                .get(..4)
                .and_then(|b| b.try_into().ok())
                .map(u32::from_le_bytes)? as i64;
            let min = if has_min {
                u32::from_le_bytes(c[..4].try_into().ok()?) as i64
            } else {
                0
            };
            let max = if has_max {
                u32::from_le_bytes(c[4..8].try_into().ok()?) as i64
            } else {
                u32::MAX as i64
            };
            Some(
                ((v + dir as i64).clamp(min, max) as u32)
                    .to_le_bytes()
                    .to_vec(),
            )
        }
        3 => {
            let v = bytes
                .get(..8)
                .and_then(|b| b.try_into().ok())
                .map(u64::from_le_bytes)?;
            let new_v = if dir > 0 {
                v.saturating_add(1)
            } else {
                v.saturating_sub(1)
            };
            Some(new_v.to_le_bytes().to_vec())
        }
        4 => {
            let v = bytes.first().copied().map(|b| b as i8)? as i64;
            let min = if has_min {
                c[0] as i8 as i64
            } else {
                i8::MIN as i64
            };
            let max = if has_max {
                c[1] as i8 as i64
            } else {
                i8::MAX as i64
            };
            Some(vec![(v + dir as i64).clamp(min, max) as i8 as u8])
        }
        5 => {
            let v = bytes
                .get(..2)
                .and_then(|b| b.try_into().ok())
                .map(i16::from_le_bytes)? as i64;
            let min = if has_min {
                i16::from_le_bytes([c[0], c[1]]) as i64
            } else {
                i16::MIN as i64
            };
            let max = if has_max {
                i16::from_le_bytes([c[2], c[3]]) as i64
            } else {
                i16::MAX as i64
            };
            Some(
                ((v + dir as i64).clamp(min, max) as i16)
                    .to_le_bytes()
                    .to_vec(),
            )
        }
        6 => {
            let v = bytes
                .get(..4)
                .and_then(|b| b.try_into().ok())
                .map(i32::from_le_bytes)? as i64;
            let min = if has_min {
                i32::from_le_bytes(c[..4].try_into().ok()?) as i64
            } else {
                i32::MIN as i64
            };
            let max = if has_max {
                i32::from_le_bytes(c[4..8].try_into().ok()?) as i64
            } else {
                i32::MAX as i64
            };
            Some(
                ((v + dir as i64).clamp(min, max) as i32)
                    .to_le_bytes()
                    .to_vec(),
            )
        }
        7 => {
            let v = bytes
                .get(..8)
                .and_then(|b| b.try_into().ok())
                .map(i64::from_le_bytes)?;
            let min = if has_min {
                i64::from_le_bytes(c[..8].try_into().ok()?)
            } else {
                i64::MIN
            };
            let max = if has_max {
                i64::from_le_bytes(c[8..16].try_into().ok()?)
            } else {
                i64::MAX
            };
            Some(
                v.saturating_add(dir as i64)
                    .clamp(min, max)
                    .to_le_bytes()
                    .to_vec(),
            )
        }
        8 => {
            let v = bytes
                .get(..4)
                .and_then(|b| b.try_into().ok())
                .map(f32::from_le_bytes)?;
            let new_v = v + dir as f32;
            let new_v = if has_min {
                new_v.max(f32::from_le_bytes(c[..4].try_into().ok()?))
            } else {
                new_v
            };
            let new_v = if has_max {
                new_v.min(f32::from_le_bytes(c[4..8].try_into().ok()?))
            } else {
                new_v
            };
            Some(new_v.to_le_bytes().to_vec())
        }
        9 => {
            let v = bytes
                .get(..8)
                .and_then(|b| b.try_into().ok())
                .map(f64::from_le_bytes)?;
            let new_v = v + dir as f64;
            let new_v = if has_min {
                new_v.max(f64::from_le_bytes(c[..8].try_into().ok()?))
            } else {
                new_v
            };
            let new_v = if has_max {
                new_v.min(f64::from_le_bytes(c[8..16].try_into().ok()?))
            } else {
                new_v
            };
            Some(new_v.to_le_bytes().to_vec())
        }
        _ => None,
    }
}

pub fn apply_button(
    id: u16,
    has_pending: bool,
    viewing_active: bool,
    viewed_idx: u8,
    cx: &mut gpui::Context<BuildPanel>,
) -> AnyElement {
    if has_pending {
        div()
            .id(ElementId::Integer((4u64 << 20) | id as u64))
            .px_2()
            .py_px()
            .rounded_sm()
            .text_xs()
            .flex_shrink_0()
            .bg(rgb(0x238636))
            .text_color(rgb(0xffffff))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(0x2ea043)))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(s) = &mut this.settings {
                    if viewing_active {
                        if let Some(bytes) = s.pending.get(&id).cloned() {
                            let _ = s.cmd_tx.try_send(SettingsCmd::Set(id, bytes));
                        }
                    } else {
                        if let Some(bytes) = s.pending_instance.get(&(viewed_idx, id)).cloned() {
                            let _ = s
                                .cmd_tx
                                .try_send(SettingsCmd::SetInstance(viewed_idx, id, bytes));
                        }
                    }
                }
                cx.notify();
            }))
            .child("Apply")
            .into_any_element()
    } else {
        div().w(px(44.)).flex_shrink_0().into_any_element()
    }
}

#[allow(clippy::too_many_arguments)]
pub fn commit_inline_edit(
    this: &mut BuildPanel,
    id: u16,
    dtype: u8,
    constraints: [u8; 16],
    flags: u8,
    is_utf8: bool,
    viewing_active: bool,
    viewed_idx: u8,
    cx: &mut Context<BuildPanel>,
) {
    let text = this.settings.as_ref().and_then(|s| {
        s.editing.as_ref().and_then(|(eid, editor)| {
            if *eid == id {
                Some(editor.read(cx).state.read(cx).value().to_string())
            } else {
                None
            }
        })
    });
    if let Some(text) = text {
        let bytes = parse_setting_value(dtype, &text, constraints, flags, is_utf8);
        if let Some(s) = &mut this.settings {
            if let Some(bytes) = bytes {
                if viewing_active {
                    s.pending.insert(id, bytes.clone());
                    let _ = s.cmd_tx.try_send(SettingsCmd::Set(id, bytes));
                } else {
                    s.pending_instance.insert((viewed_idx, id), bytes.clone());
                    let _ = s
                        .cmd_tx
                        .try_send(SettingsCmd::SetInstance(viewed_idx, id, bytes));
                }
            }
            s.editing = None;
        }
    }
    cx.notify();
}

pub fn str_djb2(s: &str) -> u32 {
    let mut h: u32 = 5381;
    for b in s.bytes() {
        h = h.wrapping_mul(33).wrapping_add(b as u32);
    }
    h
}

pub fn setting_type_label(dtype: u8, is_utf8: bool) -> &'static str {
    match dtype {
        0 => "u8",
        1 => "u16",
        2 => "u32",
        3 => "u64",
        4 => "i8",
        5 => "i16",
        6 => "i32",
        7 => "i64",
        8 => "f32",
        9 => "f64",
        10 => "bool",
        11 => "enum",
        12 => {
            if is_utf8 {
                "string"
            } else {
                "bytes"
            }
        }
        _ => "?",
    }
}

pub fn constraint_hint(dtype: u8, constraints: [u8; 16], flags: u8) -> Option<String> {
    let has_min = (flags & 0x04) != 0;
    let has_max = (flags & 0x08) != 0;
    if !has_min && !has_max {
        return None;
    }
    let c = &constraints;
    let (min_str, max_str) = match dtype {
        0 => (
            has_min.then(|| c[0].to_string()),
            has_max.then(|| c[1].to_string()),
        ),
        1 => (
            has_min.then(|| u16::from_le_bytes([c[0], c[1]]).to_string()),
            has_max.then(|| u16::from_le_bytes([c[2], c[3]]).to_string()),
        ),
        2 => (
            has_min.then(|| u32::from_le_bytes(c[..4].try_into().unwrap_or_default()).to_string()),
            has_max.then(|| u32::from_le_bytes(c[4..8].try_into().unwrap_or_default()).to_string()),
        ),
        4 => (
            has_min.then(|| (c[0] as i8).to_string()),
            has_max.then(|| (c[1] as i8).to_string()),
        ),
        5 => (
            has_min.then(|| i16::from_le_bytes([c[0], c[1]]).to_string()),
            has_max.then(|| i16::from_le_bytes([c[2], c[3]]).to_string()),
        ),
        6 => (
            has_min.then(|| i32::from_le_bytes(c[..4].try_into().unwrap_or_default()).to_string()),
            has_max.then(|| i32::from_le_bytes(c[4..8].try_into().unwrap_or_default()).to_string()),
        ),
        8 => (
            has_min.then(|| {
                format!(
                    "{:.2}",
                    f32::from_le_bytes(c[..4].try_into().unwrap_or_default())
                )
            }),
            has_max.then(|| {
                format!(
                    "{:.2}",
                    f32::from_le_bytes(c[4..8].try_into().unwrap_or_default())
                )
            }),
        ),
        _ => return None,
    };
    Some(match (min_str, max_str) {
        (Some(mn), Some(mx)) => format!("{mn}–{mx}"),
        (Some(mn), None) => format!("≥{mn}"),
        (None, Some(mx)) => format!("≤{mx}"),
        (None, None) => return None,
    })
}

pub fn parse_setting_value(
    dtype: u8,
    text: &str,
    constraints: [u8; 16],
    flags: u8,
    is_utf8: bool,
) -> Option<Vec<u8>> {
    let has_min = (flags & 0x04) != 0;
    let has_max = (flags & 0x08) != 0;
    let c = &constraints;
    let text = text.trim();

    match dtype {
        0 => {
            let v: u8 = text.parse().ok()?;
            let min = if has_min { c[0] } else { u8::MIN };
            let max = if has_max { c[1] } else { u8::MAX };
            (v >= min && v <= max).then_some(vec![v])
        }
        1 => {
            let v: u16 = text.parse().ok()?;
            let min = if has_min {
                u16::from_le_bytes([c[0], c[1]])
            } else {
                u16::MIN
            };
            let max = if has_max {
                u16::from_le_bytes([c[2], c[3]])
            } else {
                u16::MAX
            };
            (v >= min && v <= max).then_some(v.to_le_bytes().to_vec())
        }
        2 => {
            let v: u32 = text.parse().ok()?;
            let min = if has_min {
                u32::from_le_bytes(c[..4].try_into().ok()?)
            } else {
                u32::MIN
            };
            let max = if has_max {
                u32::from_le_bytes(c[4..8].try_into().ok()?)
            } else {
                u32::MAX
            };
            (v >= min && v <= max).then_some(v.to_le_bytes().to_vec())
        }
        3 => {
            let v: u64 = text.parse().ok()?;
            Some(v.to_le_bytes().to_vec())
        }
        4 => {
            let v: i8 = text.parse().ok()?;
            Some(vec![v as u8])
        }
        5 => {
            let v: i16 = text.parse().ok()?;
            Some(v.to_le_bytes().to_vec())
        }
        6 => {
            let v: i32 = text.parse().ok()?;
            Some(v.to_le_bytes().to_vec())
        }
        7 => {
            let v: i64 = text.parse().ok()?;
            Some(v.to_le_bytes().to_vec())
        }
        8 => {
            let v: f32 = text.parse().ok()?;
            let min = if has_min {
                f32::from_le_bytes(c[..4].try_into().ok()?)
            } else {
                f32::NEG_INFINITY
            };
            let max = if has_max {
                f32::from_le_bytes(c[4..8].try_into().ok()?)
            } else {
                f32::INFINITY
            };
            (v >= min && v <= max).then_some(v.to_le_bytes().to_vec())
        }
        9 => {
            let v: f64 = text.parse().ok()?;
            Some(v.to_le_bytes().to_vec())
        }
        12 => {
            if is_utf8 {
                let mut bytes = text.as_bytes().to_vec();
                bytes.push(0);
                Some(bytes)
            } else {
                text.split_whitespace()
                    .map(|s| u8::from_str_radix(s, 16).ok())
                    .collect()
            }
        }
        _ => None,
    }
}

pub fn format_setting_value(entry: &SchemaEntry, bytes: &[u8]) -> String {
    match entry.data_type() {
        0 => bytes.first().map(|v| v.to_string()).unwrap_or_default(),
        1 => bytes
            .get(..2)
            .and_then(|b| b.try_into().ok())
            .map(u16::from_le_bytes)
            .map(|v| v.to_string())
            .unwrap_or_default(),
        2 => bytes
            .get(..4)
            .and_then(|b| b.try_into().ok())
            .map(u32::from_le_bytes)
            .map(|v| v.to_string())
            .unwrap_or_default(),
        3 => bytes
            .get(..8)
            .and_then(|b| b.try_into().ok())
            .map(u64::from_le_bytes)
            .map(|v| v.to_string())
            .unwrap_or_default(),
        4 => bytes
            .first()
            .map(|v| (*v as i8).to_string())
            .unwrap_or_default(),
        5 => bytes
            .get(..2)
            .and_then(|b| b.try_into().ok())
            .map(i16::from_le_bytes)
            .map(|v| v.to_string())
            .unwrap_or_default(),
        6 => bytes
            .get(..4)
            .and_then(|b| b.try_into().ok())
            .map(i32::from_le_bytes)
            .map(|v| v.to_string())
            .unwrap_or_default(),
        7 => bytes
            .get(..8)
            .and_then(|b| b.try_into().ok())
            .map(i64::from_le_bytes)
            .map(|v| v.to_string())
            .unwrap_or_default(),
        8 => bytes
            .get(..4)
            .and_then(|b| b.try_into().ok())
            .map(f32::from_le_bytes)
            .map(|v| format!("{:.2}", v))
            .unwrap_or_default(),
        9 => bytes
            .get(..8)
            .and_then(|b| b.try_into().ok())
            .map(f64::from_le_bytes)
            .map(|v| format!("{:.3}", v))
            .unwrap_or_default(),
        10 => bytes
            .first()
            .map(|&v| if v != 0 { "On" } else { "Off" })
            .unwrap_or("Off")
            .to_string(),
        11 => {
            let v = *bytes.first().unwrap_or(&0);
            entry
                .variants
                .iter()
                .find(|(val, _)| *val == v)
                .map(|(_, name)| name.clone())
                .unwrap_or_else(|| v.to_string())
        }
        12 => {
            if entry.is_utf8() {
                let s = String::from_utf8_lossy(bytes)
                    .trim_end_matches('\0')
                    .to_string();
                if s.is_empty() {
                    "(empty)".to_string()
                } else {
                    s
                }
            } else {
                bytes
                    .iter()
                    .map(|b| format!("{:02X}", b))
                    .collect::<Vec<_>>()
                    .join(" ")
            }
        }
        _ => format!("{:?}", bytes),
    }
}
