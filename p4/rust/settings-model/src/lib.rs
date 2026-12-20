/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The settings schema as a Kameno device describes it, and value conversion.

use kameno_protocol::body::{EntityInfoBody, EnumVariantBody, decode_body};

const FLAG_UTF8: u8 = 0x01;
const FLAG_READONLY: u8 = 0x02;
const FLAG_MIN: u8 = 0x04;
const FLAG_MAX: u8 = 0x08;

/// One setting.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: u16,
    pub name: String,
    pub group: u8,
    flags: u8,
    constraints: [u8; 16],
    pub variants: Vec<(u8, String)>,
}

/// How a setting is edited.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// An integer or float with optional bounds.
    Number {
        float: bool,
        min: Option<f64>,
        max: Option<f64>,
    },
    Bool,
    Enum,
    Text,
    Bytes,
}

impl Entry {
    pub fn decode(payload: &[u8]) -> Option<Self> {
        let body: EntityInfoBody<Vec<EnumVariantBody>> = decode_body(payload)?;
        Some(Self {
            id: body.id,
            name: String::from_utf8_lossy(body.name).into_owned(),
            group: body.entity_group,
            flags: body.flags,
            constraints: body.constraints,
            variants: body
                .variants
                .into_iter()
                .map(|v| (v.value, String::from_utf8_lossy(v.name).into_owned()))
                .collect(),
        })
    }

    fn data_type(&self) -> u8 {
        (self.flags >> 4) & 0x0F
    }

    pub fn readonly(&self) -> bool {
        self.flags & FLAG_READONLY != 0
    }

    pub fn kind(&self) -> Kind {
        match self.data_type() {
            dt @ 0..=9 => {
                let (min, max) = self.bounds(dt);
                Kind::Number {
                    float: dt >= 8,
                    min,
                    max,
                }
            }
            10 => Kind::Bool,
            11 => Kind::Enum,
            _ if self.flags & FLAG_UTF8 != 0 => Kind::Text,
            _ => Kind::Bytes,
        }
    }

    /// The declared minimum and maximum, as `f64` for display and sliders.
    fn bounds(&self, dt: u8) -> (Option<f64>, Option<f64>) {
        let c = &self.constraints;
        let at = |range: core::ops::Range<usize>| c.get(range).unwrap_or(&[]);
        let read = |lo: &[u8]| -> Option<f64> {
            Some(match dt {
                0 => f64::from(*lo.first()?),
                1 => f64::from(u16::from_le_bytes(lo.get(..2)?.try_into().ok()?)),
                2 => f64::from(u32::from_le_bytes(lo.get(..4)?.try_into().ok()?)),
                4 => f64::from(*lo.first()? as i8),
                5 => f64::from(i16::from_le_bytes(lo.get(..2)?.try_into().ok()?)),
                6 => f64::from(i32::from_le_bytes(lo.get(..4)?.try_into().ok()?)),
                8 => f64::from(f32::from_le_bytes(lo.get(..4)?.try_into().ok()?)),
                _ => return None,
            })
        };
        let width = match dt {
            0 | 4 => 1,
            1 | 5 => 2,
            _ => 4,
        };
        (
            (self.flags & FLAG_MIN != 0)
                .then(|| read(at(0..width)))
                .flatten(),
            (self.flags & FLAG_MAX != 0)
                .then(|| read(at(width..2 * width)))
                .flatten(),
        )
    }

    /// `target_fps` → `Target fps`; the last dotted part of a nested name.
    pub fn label(&self) -> String {
        let leaf = self.name.rsplit('.').next().unwrap_or(&self.name);
        let leaf = leaf.strip_suffix("_ms").unwrap_or(leaf);
        let mut words = leaf.replace('_', " ");
        if let Some(first) = words.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        words
    }

    /// The range and unit, such as `0 – 10000 ms`.
    pub fn hint(&self) -> Option<String> {
        let unit = if self.name.ends_with("_ms") {
            " ms"
        } else {
            ""
        };
        match self.kind() {
            Kind::Number {
                min: Some(min),
                max: Some(max),
                ..
            } => Some(format!("{min} – {max}{unit}")),
            Kind::Number { min: Some(min), .. } => Some(format!("at least {min}{unit}")),
            Kind::Number { max: Some(max), .. } => Some(format!("at most {max}{unit}")),
            Kind::Number { .. } if !unit.is_empty() => Some(unit.trim().to_string()),
            _ if self.readonly() => Some("Read only".into()),
            _ => None,
        }
    }

    /// The value as the user sees it.
    pub fn format(&self, bytes: &[u8]) -> String {
        let le = |n: usize| bytes.get(..n);
        let text = match self.data_type() {
            0 => bytes.first().map(u8::to_string),
            1 => le(2)
                .and_then(|b| b.try_into().ok())
                .map(u16::from_le_bytes)
                .map(|v| v.to_string()),
            2 => le(4)
                .and_then(|b| b.try_into().ok())
                .map(u32::from_le_bytes)
                .map(|v| v.to_string()),
            3 => le(8)
                .and_then(|b| b.try_into().ok())
                .map(u64::from_le_bytes)
                .map(|v| v.to_string()),
            4 => bytes.first().map(|v| (*v as i8).to_string()),
            5 => le(2)
                .and_then(|b| b.try_into().ok())
                .map(i16::from_le_bytes)
                .map(|v| v.to_string()),
            6 => le(4)
                .and_then(|b| b.try_into().ok())
                .map(i32::from_le_bytes)
                .map(|v| v.to_string()),
            7 => le(8)
                .and_then(|b| b.try_into().ok())
                .map(i64::from_le_bytes)
                .map(|v| v.to_string()),
            8 => le(4)
                .and_then(|b| b.try_into().ok())
                .map(f32::from_le_bytes)
                .map(|v| format!("{v:.2}")),
            9 => le(8)
                .and_then(|b| b.try_into().ok())
                .map(f64::from_le_bytes)
                .map(|v| format!("{v:.3}")),
            10 => Some(
                if bytes.first().is_some_and(|v| *v != 0) {
                    "On"
                } else {
                    "Off"
                }
                .into(),
            ),
            11 => {
                let v = bytes.first().copied().unwrap_or(0);
                Some(
                    self.variants
                        .iter()
                        .find(|(value, _)| *value == v)
                        .map_or_else(|| v.to_string(), |(_, name)| name.clone()),
                )
            }
            _ if self.flags & FLAG_UTF8 != 0 => Some(
                String::from_utf8_lossy(bytes)
                    .trim_end_matches('\0')
                    .to_string(),
            ),
            _ => Some(
                bytes
                    .iter()
                    .map(|b| format!("{b:02X}"))
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
        };
        text.unwrap_or_default()
    }

    /// Encodes typed text, or `None` when it is not a valid value for this setting.
    pub fn parse(&self, text: &str) -> Option<Vec<u8>> {
        let text = text.trim();
        let in_bounds = |v: f64| match self.kind() {
            Kind::Number { min, max, .. } => {
                min.is_none_or(|min| v >= min) && max.is_none_or(|max| v <= max)
            }
            _ => true,
        };
        let number = |v: f64, bytes: Vec<u8>| in_bounds(v).then_some(bytes);
        match self.data_type() {
            0 => text
                .parse::<u8>()
                .ok()
                .and_then(|v| number(f64::from(v), vec![v])),
            1 => text
                .parse::<u16>()
                .ok()
                .and_then(|v| number(f64::from(v), v.to_le_bytes().to_vec())),
            2 => text
                .parse::<u32>()
                .ok()
                .and_then(|v| number(f64::from(v), v.to_le_bytes().to_vec())),
            3 => text.parse::<u64>().ok().map(|v| v.to_le_bytes().to_vec()),
            4 => text
                .parse::<i8>()
                .ok()
                .and_then(|v| number(f64::from(v), vec![v as u8])),
            5 => text
                .parse::<i16>()
                .ok()
                .and_then(|v| number(f64::from(v), v.to_le_bytes().to_vec())),
            6 => text
                .parse::<i32>()
                .ok()
                .and_then(|v| number(f64::from(v), v.to_le_bytes().to_vec())),
            7 => text.parse::<i64>().ok().map(|v| v.to_le_bytes().to_vec()),
            8 => text
                .parse::<f32>()
                .ok()
                .and_then(|v| number(f64::from(v), v.to_le_bytes().to_vec())),
            9 => text.parse::<f64>().ok().map(|v| v.to_le_bytes().to_vec()),
            10 => Some(vec![u8::from(matches!(text, "On" | "on" | "1" | "true"))]),
            11 => self
                .variants
                .iter()
                .find(|(_, name)| name == text)
                .map(|(value, _)| vec![*value]),
            _ if self.flags & FLAG_UTF8 != 0 => {
                let mut bytes = text.as_bytes().to_vec();
                bytes.push(0);
                Some(bytes)
            }
            _ => text
                .split_whitespace()
                .map(|s| u8::from_str_radix(s, 16).ok())
                .collect(),
        }
    }

    /// A number setting's value as `f64`, for sliders.
    pub fn number(&self, bytes: &[u8]) -> Option<f64> {
        self.format(bytes).parse().ok()
    }

    /// Encodes a slider position, rounding integers.
    pub fn encode_number(&self, value: f64) -> Option<Vec<u8>> {
        match self.kind() {
            Kind::Number { float: true, .. } => self.parse(&value.to_string()),
            _ => self.parse(&format!("{}", value.round() as i64)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(data_type: u8, flags: u8, constraints: [u8; 16]) -> Entry {
        Entry {
            id: 1,
            name: "startup_time_ms".into(),
            group: 0,
            flags: (data_type << 4) | flags,
            constraints,
            variants: vec![(0, "Mode1".into()), (1, "Mode2".into())],
        }
    }

    #[test]
    fn u16_with_bounds_round_trips_and_rejects_out_of_range() {
        let mut c = [0; 16];
        c[2..4].copy_from_slice(&10_000_u16.to_le_bytes());
        let e = entry(1, FLAG_MIN | FLAG_MAX, c);
        assert_eq!(e.label(), "Startup time");
        assert_eq!(e.hint().as_deref(), Some("0 – 10000 ms"));
        let bytes = e.parse("3000").unwrap();
        assert_eq!(e.format(&bytes), "3000");
        assert_eq!(e.parse("10001"), None);
    }

    #[test]
    fn i16_negative_bounds() {
        let mut c = [0; 16];
        c[0..2].copy_from_slice(&(-100_i16).to_le_bytes());
        c[2..4].copy_from_slice(&100_i16.to_le_bytes());
        let e = entry(5, FLAG_MIN | FLAG_MAX, c);
        assert_eq!(
            e.kind(),
            Kind::Number {
                float: false,
                min: Some(-100.0),
                max: Some(100.0)
            }
        );
        assert_eq!(e.format(&e.encode_number(-4.4).unwrap()), "-4");
    }

    #[test]
    fn enum_and_text() {
        let e = entry(11, 0, [0; 16]);
        assert_eq!(e.format(&[1]), "Mode2");
        assert_eq!(e.parse("Mode1"), Some(vec![0]));
        let t = entry(12, FLAG_UTF8, [0; 16]);
        assert_eq!(t.format(b"Quad\0\0"), "Quad");
        assert_eq!(t.parse("Wing"), Some(b"Wing\0".to_vec()));
    }
}
