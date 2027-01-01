/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! What a controller's buttons do in games: a map per controller model,
//! and the table of maps kept in flash.

use crate::GamepadState;
use crate::usb::Kind;

/// The games' controls, by index in a [`ButtonMap`] and by bit in
/// [`GamepadState::controls`]. The first ten are the GBA's key order.
pub const A: usize = 0;
pub const B: usize = 1;
pub const SELECT: usize = 2;
pub const START: usize = 3;
pub const RIGHT: usize = 4;
pub const LEFT: usize = 5;
pub const UP: usize = 6;
pub const DOWN: usize = 7;
pub const R: usize = 8;
pub const L: usize = 9;
/// Leaves the game (and returns to it).
pub const MENU: usize = 10;
pub const CONTROLS: usize = 11;
/// The bits of the SNES's other two buttons beside those of the first ten controls. No map has them: see
/// [`Pad::x_and_y`].
pub const X: usize = 10;
pub const Y: usize = 11;

/// A controller model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pad {
    pub vendor: u16,
    pub product: u16,
    pub kind: Kind,
}

impl Pad {
    /// PowerA's wired Switch pads, which are plain HID.
    fn wired_switch(self) -> bool {
        self.vendor == 0x20d6 && matches!(self.product, 0xa711..=0xa718)
    }

    /// The buttons (0 for none) above and to the left of the others: the SNES's X and Y.
    pub fn x_and_y(self) -> [u8; 2] {
        match self.kind {
            Kind::SwitchPro => [3, 4],
            Kind::Xbox360 | Kind::XboxOne => [4, 3],
            // PlayStation and wired Switch pads, and most others.
            Kind::Hid => [4, 1],
        }
    }

    pub fn name(self) -> &'static str {
        match self.kind {
            Kind::SwitchPro => "Switch Pro Controller",
            Kind::Xbox360 | Kind::XboxOne => "Xbox controller",
            Kind::Hid if self.wired_switch() => "Switch controller",
            Kind::Hid => "USB controller",
        }
    }
}

/// The button (1..=32, 0 for none) behind each control. The D-pad and the
/// left stick steer whatever the map says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ButtonMap(pub [u8; CONTROLS]);

impl ButtonMap {
    const fn new(a: u8, b: u8, l: u8, r: u8, select: u8, start: u8, menu: u8) -> Self {
        Self([a, b, select, start, 0, 0, 0, 0, r, l, menu])
    }

    /// The map a pad starts with. A and B sit where the GBA has them (A on
    /// the right), whatever the pad prints on them.
    pub fn default_for(pad: Pad) -> Self {
        const VENDOR_8BITDO: u16 = 0x2dc8;
        match pad.kind {
            Kind::SwitchPro => Self::new(1, 2, 5, 6, 9, 10, 11),
            Kind::Xbox360 | Kind::XboxOne => Self::new(2, 1, 5, 6, 9, 10, 11),
            // DirectInput mode.
            Kind::Hid if pad.vendor == VENDOR_8BITDO => Self::new(2, 1, 4, 3, 11, 12, 13),
            // PlayStation and wired Switch pads, and most others.
            Kind::Hid => Self::new(3, 2, 5, 6, 9, 10, 13),
        }
    }

    pub fn get(&self, control: usize) -> u8 {
        self.0.get(control).copied().unwrap_or(0)
    }

    pub fn set(&mut self, control: usize, button: u8) {
        if let Some(slot) = self.0.get_mut(control) {
            *slot = button;
        }
    }
}

impl GamepadState {
    /// The controls held, one bit each.
    pub fn controls(&self, map: &ButtonMap) -> u16 {
        let d = self.directions();
        let steer = [(RIGHT, d.right), (LEFT, d.left), (UP, d.up), (DOWN, d.down)];
        let steer = steer.iter().fold(0, |bits, &(i, on)| bits | u16::from(on) << i);
        map.0.iter().enumerate().fold(steer, |bits, (i, &n)| bits | u16::from(self.button(n)) << i)
    }
}

/// What the pad prints on button `n`, if known.
pub fn button_name(pad: Pad, n: u8) -> Option<&'static str> {
    const SWITCH: [&str; 14] = ["A", "B", "X", "Y", "L", "R", "ZL", "ZR", "-", "+", "Home", "Capture", "Left stick", "Right stick"];
    const XBOX: [&str; 14] = ["A", "B", "X", "Y", "LB", "RB", "LT", "RT", "View", "Menu", "Xbox", "Share", "Left stick", "Right stick"];
    const WIRED: [&str; 14] = ["Y", "B", "A", "X", "L", "R", "ZL", "ZR", "-", "+", "Left stick", "Right stick", "Home", "Capture"];
    let names = match pad.kind {
        Kind::SwitchPro => &SWITCH,
        Kind::Xbox360 | Kind::XboxOne => &XBOX,
        Kind::Hid if pad.wired_switch() => &WIRED,
        Kind::Hid => return None,
    };
    names.get(usize::from(n).checked_sub(1)?).copied()
}

/// How a pad's sticks reach the games that have sticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sticks {
    /// How far from the middle a stick does nothing, percent.
    pub dead: u8,
    /// What the lightest push past that gives, percent: games ignore the
    /// middle too, and this skips it.
    pub start: u8,
    /// Off, the pad has none, and the left one is a D-pad.
    pub on: bool,
}

impl Default for Sticks {
    fn default() -> Self {
        Self { dead: 5, start: 0, on: true }
    }
}

impl Sticks {
    /// The sticks' positions as games get them.
    pub fn tune(self, axes: [i16; 4]) -> [i16; 4] {
        const FULL: i64 = 32_767;
        let [dead, start] = [self.dead, self.start].map(|percent| FULL * i64::from(percent.min(99)) / 100);
        let one = |x: i16, y: i16| {
            let (x, y) = (i64::from(x), i64::from(y));
            let far = (x * x + y * y).isqrt();
            if far <= dead {
                return [0; 2];
            }
            let to = start + (FULL - start) * (far - dead) / (FULL - dead);
            [x, y].map(|axis| (axis * to / far).clamp(-FULL - 1, FULL) as i16)
        };
        let [lx, ly, rx, ry] = axes;
        let ([lx, ly], [rx, ry]) = (one(lx, ly), one(rx, ry));
        [lx, ly, rx, ry]
    }

    fn to_bytes(self) -> [u8; STICKS] {
        [self.dead, self.start, u8::from(self.on)]
    }

    fn from_bytes([dead, start, on]: [u8; STICKS]) -> Self {
        Self { dead, start, on: on != 0 }
    }
}

const STICKS: usize = 3;

/// Models remembered; the one set longest ago makes room.
const SAVED: usize = 6;
/// The longest entry: a map.
const ENTRY: usize = 4 + CONTROLS;

pub type MapTable = Table<CONTROLS>;
pub type StickTable = Table<STICKS>;

/// What was changed from its default, `N` bytes for a model, newest first,
/// as stored.
#[derive(Clone, Copy)]
pub struct Table<const N: usize> {
    bytes: [u8; SIZE],
    len: usize,
}

/// Most bytes stored.
pub const SIZE: usize = SAVED * ENTRY;

impl<const N: usize> Table<N> {
    pub const fn new() -> Self {
        Self { bytes: [0; SIZE], len: 0 }
    }

    /// From stored bytes; an entry cut short is dropped.
    pub fn from_bytes(stored: &[u8]) -> Self {
        let mut table = Self::new();
        table.len = stored.len().min(SAVED * (4 + N)) / (4 + N) * (4 + N);
        for (to, from) in table.bytes.iter_mut().zip(stored).take(table.len) {
            *to = *from;
        }
        table
    }

    pub fn as_bytes(&self) -> &[u8] {
        self.bytes.get(..self.len).unwrap_or(&[])
    }

    fn saved(&self, pad: Pad) -> Option<[u8; N]> {
        let id = id(pad);
        self.as_bytes().chunks_exact(4 + N).find_map(|e| e.strip_prefix(&id))?.try_into().ok()
    }

    fn save(&mut self, pad: Pad, value: [u8; N]) {
        let old = *self;
        let id = id(pad);
        let others = old.as_bytes().chunks_exact(4 + N).filter(|e| !e.starts_with(&id)).take(SAVED - 1);
        let entries = id.iter().chain(&value).chain(others.flatten());
        self.len = 0;
        for (to, from) in self.bytes.iter_mut().zip(entries) {
            *to = *from;
            self.len += 1;
        }
    }
}

impl MapTable {
    /// The pad's map: saved, or its default.
    pub fn get(&self, pad: Pad) -> ButtonMap {
        self.saved(pad).map_or(ButtonMap::default_for(pad), ButtonMap)
    }

    pub fn set(&mut self, pad: Pad, map: ButtonMap) {
        self.save(pad, map.0);
    }
}

impl StickTable {
    pub fn get(&self, pad: Pad) -> Sticks {
        self.saved(pad).map_or(Sticks::default(), Sticks::from_bytes)
    }

    pub fn set(&mut self, pad: Pad, sticks: Sticks) {
        self.save(pad, sticks.to_bytes());
    }
}

impl<const N: usize> Default for Table<N> {
    fn default() -> Self {
        Self::new()
    }
}

fn id(pad: Pad) -> [u8; 4] {
    let ([a, b], [c, d]) = (pad.vendor.to_le_bytes(), pad.product.to_le_bytes());
    [a, b, c, d]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(product: u16) -> Pad {
        Pad { vendor: 0x057e, product, kind: Kind::SwitchPro }
    }

    #[test]
    fn controls_from_buttons_and_sticks() {
        let mut map = ButtonMap::default_for(pad(0x2009));
        let s = GamepadState { buttons: 1 | 1 << 9 | 1 << 4, axes: [-32000, 0, 0, 0], hat: Some(0) };
        assert_eq!(s.controls(&map), 1 << A | 1 << START | 1 << L | 1 << LEFT | 1 << UP);
        map.set(DOWN, 1);
        map.set(A, 0);
        let s = GamepadState { buttons: 1, ..Default::default() };
        assert_eq!(s.controls(&map), 1 << DOWN);
        assert_eq!(button_name(pad(0x2009), 8), Some("ZR"));
        assert_eq!(button_name(pad(0x2009), 0), None);
    }

    #[test]
    fn sticks_are_tuned() {
        let s = Sticks { dead: 10, start: 40, on: true };
        assert_eq!(s.tune([3000, 0, 0, -3200]), [0; 4], "in the middle");
        let [x, _, _, y] = s.tune([3400, 0, 0, i16::MIN]);
        assert!((13_000..13_400).contains(&x), "{x}");
        assert!(y <= -32_767, "{y}");
        let [x, y, ..] = s.tune([10_000, 10_000, 0, 0]);
        assert_eq!(x, y, "keeps its direction");
        let raw = [12_345, -20_000, 1, i16::MAX];
        assert_eq!(Sticks { dead: 0, start: 0, on: true }.tune(raw).map(|v| v / 10), raw.map(|v| v / 10));
    }

    #[test]
    fn sticks_are_kept_per_model() {
        let mut t = StickTable::new();
        for p in 0..8 {
            t.set(pad(p), Sticks { dead: p as u8 + 20, start: 7, on: false });
        }
        let t = StickTable::from_bytes(t.as_bytes());
        assert_eq!(t.get(pad(7)), Sticks { dead: 27, start: 7, on: false });
        assert_eq!(t.get(pad(2)).dead, 22);
        assert_eq!(t.get(pad(1)), Sticks::default(), "dropped");
    }

    #[test]
    fn table_keeps_the_newest() {
        let mut t = MapTable::new();
        assert_eq!(t.get(pad(1)), ButtonMap::default_for(pad(1)));
        for p in 0..8 {
            t.set(pad(p), ButtonMap([p as u8 + 1; CONTROLS]));
        }
        t.set(pad(3), ButtonMap([99; CONTROLS]));
        let t = MapTable::from_bytes(t.as_bytes());
        assert_eq!(t.as_bytes().len(), SIZE);
        assert_eq!(t.get(pad(3)).get(A), 99);
        assert_eq!(t.get(pad(2)).get(A), 3);
        assert_eq!(t.get(pad(1)), ButtonMap::default_for(pad(1)), "dropped");
        assert_eq!(MapTable::from_bytes(&t.as_bytes()[..20]).as_bytes().len(), ENTRY);
    }
}
