/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Generic HID gamepad support: parse a HID report descriptor once, then
//! decode input reports into a [`GamepadState`].
//!
//! Transport-neutral: the same descriptor and report bytes come from a USB
//! HID interface or a Bluetooth LE HID-over-GATT service. Covers the usual
//! "DirectInput"-style pads: Generic Desktop X/Y/Z/Rx/Ry/Rz axes, a hat
//! switch or D-pad usages, and the Button page. Xbox controllers in XInput
//! mode are not HID and need their own driver.

#![cfg_attr(not(test), no_std)]

/// Most input values tracked per descriptor (buttons count one each).
pub const MAX_ELEMENTS: usize = 64;
/// Most usages remembered from one run of local Usage items.
const MAX_LOCAL_USAGES: usize = 16;
/// Most distinct report IDs tracked.
const MAX_REPORT_IDS: usize = 8;

const PAGE_GENERIC_DESKTOP: u16 = 0x01;
const PAGE_BUTTON: u16 = 0x09;

const USAGE_X: u16 = 0x30;
const USAGE_Y: u16 = 0x31;
const USAGE_Z: u16 = 0x32;
const USAGE_RX: u16 = 0x33;
const USAGE_RY: u16 = 0x34;
const USAGE_RZ: u16 = 0x35;
const USAGE_HAT: u16 = 0x39;
/// D-pad usages 0x90..=0x93: up, down, right, left.
const USAGE_DPAD_UP: u16 = 0x90;
const USAGE_DPAD_LEFT: u16 = 0x93;

/// One input value inside a report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Element {
    report_id: u8,
    bit_offset: u16,
    bit_size: u8,
    page: u16,
    usage: u16,
    logical_min: i32,
    logical_max: i32,
}

/// Why a descriptor could not be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// An item's data runs past the end of the descriptor.
    Truncated,
    /// More input values than [`MAX_ELEMENTS`] that matter to a gamepad.
    TooManyElements,
    /// More than [`MAX_REPORT_IDS`] report IDs.
    TooManyReports,
    /// No axes, hat, D-pad or buttons found.
    NotAGamepad,
}

/// Global item state (pushed and popped as a unit).
#[derive(Clone, Copy, Default)]
struct Globals {
    page: u16,
    logical_min: i32,
    logical_max: i32,
    report_size: u32,
    report_count: u32,
    report_id: u8,
}

/// Parsed layout of a gamepad's input reports.
#[derive(Clone, Debug)]
pub struct GamepadLayout {
    elements: [Element; MAX_ELEMENTS],
    len: usize,
    uses_report_ids: bool,
}

impl GamepadLayout {
    /// Parse a HID report descriptor.
    pub fn parse(descriptor: &[u8]) -> Result<Self, ParseError> {
        let empty = Element {
            report_id: 0,
            bit_offset: 0,
            bit_size: 0,
            page: 0,
            usage: 0,
            logical_min: 0,
            logical_max: 0,
        };
        let mut layout = Self {
            elements: [empty; MAX_ELEMENTS],
            len: 0,
            uses_report_ids: false,
        };

        let mut globals = Globals::default();
        let mut stack = [Globals::default(); 4];
        let mut depth = 0usize;
        let mut usages = [(0u16, 0u16); MAX_LOCAL_USAGES];
        let mut usage_count = 0usize;
        let mut usage_min: Option<(u16, u16)> = None;
        let mut usage_max: Option<u16> = None;
        let mut offsets = [(0u8, 0u32); MAX_REPORT_IDS];
        let mut offset_count = 0usize;

        let mut i = 0usize;
        while let Some(&prefix) = descriptor.get(i) {
            if prefix == 0xFE {
                // Long item: skip it.
                let size = usize::from(*descriptor.get(i + 1).ok_or(ParseError::Truncated)?);
                i += 3 + size;
                continue;
            }
            let size = match prefix & 0x03 {
                3 => 4,
                n => usize::from(n),
            };
            let data = descriptor
                .get(i + 1..i + 1 + size)
                .ok_or(ParseError::Truncated)?;
            i += 1 + size;
            let unsigned = data
                .iter()
                .rev()
                .fold(0u32, |v, &b| (v << 8) | u32::from(b));
            let signed = match size {
                1 => i32::from(unsigned as u8 as i8),
                2 => i32::from(unsigned as u16 as i16),
                _ => unsigned as i32,
            };
            let item_type = (prefix >> 2) & 0x03;
            let tag = prefix >> 4;
            match (item_type, tag) {
                // Main: Input.
                (0, 0x8) => {
                    let constant = unsigned & 0x01 != 0;
                    let variable = unsigned & 0x02 != 0;
                    let id = globals.report_id;
                    let offset = match offsets
                        .iter_mut()
                        .take(offset_count)
                        .find(|(r, _)| *r == id)
                    {
                        Some((_, o)) => o,
                        None => {
                            let slot = offsets
                                .get_mut(offset_count)
                                .ok_or(ParseError::TooManyReports)?;
                            *slot = (id, 0);
                            offset_count += 1;
                            &mut slot.1
                        }
                    };
                    for n in 0..globals.report_count {
                        let usage = if constant || !variable {
                            None
                        } else if usage_count > 0 {
                            usages.get((n as usize).min(usage_count - 1)).copied()
                        } else if let Some((page, min)) = usage_min {
                            let u = u32::from(min) + n;
                            let max = u32::from(usage_max.unwrap_or(min));
                            (u <= max).then_some((page, u as u16))
                        } else {
                            None
                        };
                        if let Some((page, usage)) = usage
                            && globals.report_size <= 32
                            && is_gamepad_usage(page, usage)
                        {
                            let slot = layout
                                .elements
                                .get_mut(layout.len)
                                .ok_or(ParseError::TooManyElements)?;
                            *slot = Element {
                                report_id: id,
                                bit_offset: *offset as u16,
                                bit_size: globals.report_size as u8,
                                page,
                                usage,
                                logical_min: globals.logical_min,
                                logical_max: globals.logical_max,
                            };
                            layout.len += 1;
                        }
                        *offset += globals.report_size;
                    }
                    usage_count = 0;
                    usage_min = None;
                    usage_max = None;
                }
                // Main: Output, Feature, Collection, End Collection.
                (0, _) => {
                    usage_count = 0;
                    usage_min = None;
                    usage_max = None;
                }
                (1, 0x0) => globals.page = unsigned as u16,
                (1, 0x1) => globals.logical_min = signed,
                (1, 0x2) => {
                    // A positive maximum with the sign bit set is common
                    // (e.g. 0xFF in one byte); read it unsigned then.
                    globals.logical_max = if globals.logical_min >= 0 {
                        unsigned as i32
                    } else {
                        signed
                    };
                }
                (1, 0x7) => globals.report_size = unsigned,
                (1, 0x8) => {
                    globals.report_id = unsigned as u8;
                    layout.uses_report_ids = true;
                }
                (1, 0x9) => globals.report_count = unsigned,
                (1, 0xA) => {
                    if let Some(slot) = stack.get_mut(depth) {
                        *slot = globals;
                        depth += 1;
                    }
                }
                (1, 0xB) => {
                    if depth > 0 {
                        depth -= 1;
                        if let Some(g) = stack.get(depth) {
                            globals = *g;
                        }
                    }
                }
                (2, 0x0) => {
                    let page = if size == 4 {
                        (unsigned >> 16) as u16
                    } else {
                        globals.page
                    };
                    if let Some(slot) = usages.get_mut(usage_count) {
                        *slot = (page, unsigned as u16);
                        usage_count += 1;
                    }
                }
                (2, 0x1) => {
                    let page = if size == 4 {
                        (unsigned >> 16) as u16
                    } else {
                        globals.page
                    };
                    usage_min = Some((page, unsigned as u16));
                }
                (2, 0x2) => usage_max = Some(unsigned as u16),
                _ => {}
            }
        }
        if layout.len == 0 {
            return Err(ParseError::NotAGamepad);
        }
        Ok(layout)
    }

    /// Whether reports start with a report ID byte.
    pub fn uses_report_ids(&self) -> bool {
        self.uses_report_ids
    }

    /// Decode one input report into `state`. Reports for other report IDs
    /// leave `state` unchanged. Returns whether anything was decoded.
    pub fn decode(&self, report: &[u8], state: &mut GamepadState) -> bool {
        let (id, payload) = if self.uses_report_ids {
            match report.split_first() {
                Some((&id, rest)) => (id, rest),
                None => return false,
            }
        } else {
            (0, report)
        };
        let mut any = false;
        let mut buttons = state.buttons;
        let mut dpad = 0u8;
        let mut dpad_seen = false;
        for e in self
            .elements
            .iter()
            .take(self.len)
            .filter(|e| e.report_id == id)
        {
            let Some(raw) = extract(payload, e.bit_offset, e.bit_size) else {
                continue;
            };
            any = true;
            let value = if e.logical_min < 0 {
                sign_extend(raw, e.bit_size)
            } else {
                raw as i32
            };
            match (e.page, e.usage) {
                (PAGE_BUTTON, n @ 1..=32) => {
                    let bit = 1u32 << (n - 1);
                    if value != 0 {
                        buttons |= bit
                    } else {
                        buttons &= !bit
                    }
                }
                (PAGE_GENERIC_DESKTOP, USAGE_X) => state.axes[0] = normalize(value, e),
                (PAGE_GENERIC_DESKTOP, USAGE_Y) => state.axes[1] = normalize(value, e),
                (PAGE_GENERIC_DESKTOP, USAGE_Z | USAGE_RX) => state.axes[2] = normalize(value, e),
                (PAGE_GENERIC_DESKTOP, USAGE_RZ | USAGE_RY) => state.axes[3] = normalize(value, e),
                (PAGE_GENERIC_DESKTOP, USAGE_HAT) => {
                    let pos = value - e.logical_min;
                    state.hat = (0..8).contains(&pos).then_some(pos as u8);
                }
                (PAGE_GENERIC_DESKTOP, u @ USAGE_DPAD_UP..=USAGE_DPAD_LEFT) => {
                    dpad_seen = true;
                    if value != 0 {
                        dpad |= 1 << (u - USAGE_DPAD_UP);
                    }
                }
                _ => {}
            }
        }
        if dpad_seen {
            // Up/down/right/left bits -> hat position.
            state.hat = match dpad & 0x0F {
                0b0001 => Some(0),
                0b0101 => Some(1),
                0b0100 => Some(2),
                0b0110 => Some(3),
                0b0010 => Some(4),
                0b1010 => Some(5),
                0b1000 => Some(6),
                0b1001 => Some(7),
                _ => None,
            };
        }
        state.buttons = buttons;
        any
    }
}

fn is_gamepad_usage(page: u16, usage: u16) -> bool {
    match page {
        PAGE_BUTTON => (1..=32).contains(&usage),
        PAGE_GENERIC_DESKTOP => {
            matches!(
                usage,
                USAGE_X | USAGE_Y | USAGE_Z | USAGE_RX | USAGE_RY | USAGE_RZ | USAGE_HAT
            ) || (USAGE_DPAD_UP..=USAGE_DPAD_LEFT).contains(&usage)
        }
        _ => false,
    }
}

/// Little-endian, LSB-first bit field, as HID packs them.
fn extract(bytes: &[u8], bit_offset: u16, bit_size: u8) -> Option<u32> {
    if bit_size == 0 || bit_size > 32 {
        return None;
    }
    let mut value = 0u64;
    let first = usize::from(bit_offset / 8);
    let last = (usize::from(bit_offset) + usize::from(bit_size) - 1) / 8;
    for (k, byte) in bytes.get(first..=last)?.iter().enumerate() {
        value |= u64::from(*byte) << (8 * k);
    }
    value >>= bit_offset % 8;
    Some((value & ((1u64 << bit_size) - 1)) as u32)
}

fn sign_extend(raw: u32, bits: u8) -> i32 {
    let shift = 32 - u32::from(bits);
    ((raw << shift) as i32) >> shift
}

/// Map a logical value to -32768..=32767.
fn normalize(value: i32, e: &Element) -> i16 {
    let span = i64::from(e.logical_max) - i64::from(e.logical_min);
    if span <= 0 {
        return 0;
    }
    let v = (i64::from(value) - i64::from(e.logical_min)).clamp(0, span);
    (v * 65535 / span - 32768) as i16
}

/// Decoded controller state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GamepadState {
    /// HID buttons 1..=32 in bits 0..=31.
    pub buttons: u32,
    /// Left X, left Y, right X, right Y; -32768..=32767, Y down positive.
    pub axes: [i16; 4],
    /// Hat position 0 = up, clockwise to 7 = up-left; `None` centered.
    pub hat: Option<u8>,
}

/// Directions, from the hat or the left stick past a dead zone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Directions {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
}

impl GamepadState {
    pub fn button(&self, n: u8) -> bool {
        (1..=32).contains(&n) && self.buttons & (1 << (n - 1)) != 0
    }

    /// Hat directions merged with the left stick (dead zone ~40 %).
    pub fn directions(&self) -> Directions {
        const DEAD: i16 = 13_000;
        let mut d = Directions::default();
        if let Some(h) = self.hat {
            d.up = matches!(h, 7 | 0 | 1);
            d.right = matches!(h, 1..=3);
            d.down = matches!(h, 3..=5);
            d.left = matches!(h, 5..=7);
        }
        d.left |= self.axes[0] < -DEAD;
        d.right |= self.axes[0] > DEAD;
        d.up |= self.axes[1] < -DEAD;
        d.down |= self.axes[1] > DEAD;
        d
    }
}

/// Which HID button numbers act as each logical button. Pads disagree on
/// numbering, so this is per-controller configuration; 0 means unmapped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonMap {
    pub a: u8,
    pub b: u8,
    pub x: u8,
    pub y: u8,
    /// Left shoulder (GBA L on common DirectInput pads).
    pub l: u8,
    /// Right shoulder (GBA R on common DirectInput pads).
    pub r: u8,
    pub back: u8,
    pub start: u8,
    pub center: u8,
}

impl ButtonMap {
    /// 8BitDo pads in DirectInput mode: A=2, B=1, X=4, Y=3, Select=11,
    /// Start=12, Home=13. Other pads need their own map (to be learned
    /// through a "press A" setup screen and stored in settings).
    pub const DINPUT_8BITDO: Self = Self {
        a: 2,
        b: 1,
        x: 4,
        y: 3,
        l: 4,
        r: 3,
        back: 11,
        start: 12,
        center: 13,
    };
}

/// Logical buttons for Supren's games (`supren_games::input::RawButtons`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LogicalButtons {
    pub left: bool,
    pub up: bool,
    pub right: bool,
    pub down: bool,
    pub center: bool,
    pub a: bool,
    pub b: bool,
    pub x: bool,
    pub y: bool,
    pub l: bool,
    pub r: bool,
    pub start: bool,
    pub back: bool,
}

impl GamepadState {
    pub fn logical(&self, map: &ButtonMap) -> LogicalButtons {
        let d = self.directions();
        LogicalButtons {
            left: d.left,
            up: d.up,
            right: d.right,
            down: d.down,
            center: self.button(map.center),
            a: self.button(map.a),
            b: self.button(map.b),
            x: self.button(map.x),
            y: self.button(map.y),
            l: self.button(map.l),
            r: self.button(map.r),
            start: self.button(map.start),
            back: self.button(map.back),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Typical generic USB gamepad: 4 byte axes, 4-bit hat with null state,
    /// 12 buttons, padding. No report ID.
    const GENERIC: &[u8] = &[
        0x05, 0x01, // Usage Page (Generic Desktop)
        0x09, 0x05, // Usage (Game Pad)
        0xA1, 0x01, // Collection (Application)
        0x15, 0x00, //   Logical Minimum (0)
        0x26, 0xFF, 0x00, // Logical Maximum (255)
        0x75, 0x08, //   Report Size (8)
        0x95, 0x04, //   Report Count (4)
        0x09, 0x30, 0x09, 0x31, 0x09, 0x32, 0x09, 0x35, // X Y Z Rz
        0x81, 0x02, //   Input (Data,Var,Abs)
        0x25, 0x07, //   Logical Maximum (7)
        0x75, 0x04, //   Report Size (4)
        0x95, 0x01, //   Report Count (1)
        0x09, 0x39, //   Usage (Hat switch)
        0x81, 0x42, //   Input (Data,Var,Abs,Null)
        0x75, 0x04, 0x95, 0x01, 0x81, 0x03, // 4 bits padding (Const)
        0x05, 0x09, //   Usage Page (Button)
        0x19, 0x01, 0x29, 0x0C, // Usage Min 1, Max 12
        0x15, 0x00, 0x25, 0x01, //   Logical 0..1
        0x75, 0x01, 0x95, 0x0C, //   1 bit x 12
        0x81, 0x02, //   Input
        0x75, 0x04, 0x95, 0x01, 0x81, 0x03, // padding
        0xC0, // End Collection
    ];

    #[test]
    fn parses_generic_pad() {
        let layout = GamepadLayout::parse(GENERIC).unwrap();
        assert!(!layout.uses_report_ids());
        assert_eq!(layout.len, 4 + 1 + 12);
    }

    #[test]
    fn decodes_axes_hat_and_buttons() {
        let layout = GamepadLayout::parse(GENERIC).unwrap();
        let mut s = GamepadState::default();
        // X=0 (full left), Y=128 (center), Z=255, Rz=128, hat=2 (right),
        // buttons 1 and 12 pressed.
        let report = [0x00, 0x80, 0xFF, 0x80, 0x02, 0x01, 0x08];
        assert!(layout.decode(&report, &mut s));
        assert_eq!(s.axes[0], -32768);
        assert_eq!(s.axes[2], 32767);
        assert_eq!(s.hat, Some(2));
        assert!(s.button(1));
        assert!(s.button(12));
        assert!(!s.button(2));
        let d = s.directions();
        assert!(d.right && d.left && !d.up && !d.down);
    }

    #[test]
    fn null_hat_is_centered() {
        let layout = GamepadLayout::parse(GENERIC).unwrap();
        let mut s = GamepadState::default();
        layout.decode(&[0x80, 0x80, 0x80, 0x80, 0x0F, 0x00, 0x00], &mut s);
        assert_eq!(s.hat, None);
        assert_eq!(s.directions(), Directions::default());
    }

    #[test]
    fn report_ids_and_signed_axes() {
        let desc: &[u8] = &[
            0x05, 0x01, 0x09, 0x05, 0xA1, 0x01, //
            0x85, 0x03, // Report ID 3
            0x15, 0x81, 0x25, 0x7F, // Logical -127..127
            0x75, 0x08, 0x95, 0x02, 0x09, 0x30, 0x09, 0x31, 0x81, 0x02, //
            0x05, 0x09, 0x19, 0x01, 0x29, 0x08, 0x15, 0x00, 0x25, 0x01, //
            0x75, 0x01, 0x95, 0x08, 0x81, 0x02, //
            0xC0,
        ];
        let layout = GamepadLayout::parse(desc).unwrap();
        assert!(layout.uses_report_ids());
        let mut s = GamepadState::default();
        assert!(!layout.decode(&[0x01, 0x00, 0x00, 0x00], &mut s));
        assert!(layout.decode(&[0x03, 0x81, 0x7F, 0b0000_0100], &mut s));
        assert_eq!(s.axes[0], -32768);
        assert_eq!(s.axes[1], 32767);
        assert!(s.button(3));
    }

    #[test]
    fn dpad_usages_become_hat() {
        let desc: &[u8] = &[
            0x05, 0x01, 0x09, 0x05, 0xA1, 0x01, //
            0x19, 0x90, 0x29, 0x93, 0x15, 0x00, 0x25, 0x01, // D-pad up..left
            0x75, 0x01, 0x95, 0x04, 0x81, 0x02, //
            0x95, 0x04, 0x81, 0x03, //
            0xC0,
        ];
        let layout = GamepadLayout::parse(desc).unwrap();
        let mut s = GamepadState::default();
        layout.decode(&[0b0101], &mut s); // up + right
        assert_eq!(s.hat, Some(1));
    }

    #[test]
    fn keyboard_is_not_a_gamepad() {
        let desc: &[u8] = &[
            0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0x05, 0x07, 0x19, 0xE0, 0x29, 0xE7, 0x75, 0x01,
            0x95, 0x08, 0x81, 0x02, 0xC0,
        ];
        assert_eq!(
            GamepadLayout::parse(desc).unwrap_err(),
            ParseError::NotAGamepad
        );
    }

    #[test]
    fn truncated_descriptor() {
        assert_eq!(
            GamepadLayout::parse(&[0x26, 0xFF]).unwrap_err(),
            ParseError::Truncated
        );
    }

    #[test]
    fn logical_mapping() {
        let layout = GamepadLayout::parse(GENERIC).unwrap();
        let mut s = GamepadState::default();
        layout.decode(
            &[0x80, 0x80, 0x80, 0x80, 0x0F, 0b0000_0010, 0b0000_1000],
            &mut s,
        );
        let b = s.logical(&ButtonMap::DINPUT_8BITDO);
        assert!(b.a); // button 2
        assert!(b.start); // button 12
        assert!(!b.b);
    }

    #[test]
    fn directinput_x_y_are_gba_shoulders() {
        let s = GamepadState {
            buttons: (1 << 3) | (1 << 2),
            ..GamepadState::default()
        };
        let b = s.logical(&ButtonMap::DINPUT_8BITDO);
        assert!(b.l);
        assert!(b.r);
    }
}
