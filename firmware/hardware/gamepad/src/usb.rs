/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Controllers on a USB port: finding one in a configuration descriptor,
//! and the report formats of those that don't describe themselves (Switch
//! Pro Controller, Xbox).

use crate::GamepadState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Its report descriptor says how to read it.
    Hid,
    /// Nintendo's own: silent until the handshake below.
    SwitchPro,
    /// Xbox 360 and the many pads with an "X" mode.
    Xbox360,
    /// Xbox One and Series.
    XboxOne,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Endpoint {
    pub address: u8,
    pub max_packet: u16,
    /// As the descriptor has it.
    pub interval: u8,
}

/// An interface that may be a controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interface {
    pub number: u8,
    pub kind: Kind,
    /// Length of the HID report descriptor.
    pub report_descriptor: u16,
    pub input: Endpoint,
    pub output: Option<Endpoint>,
}

/// The interfaces of `config` that may be controllers. A `Hid` one still
/// needs its report descriptor checked.
pub fn interfaces(config: &[u8], vendor: u16, product: u16) -> impl Iterator<Item = Interface> + '_ {
    let mut rest = config;
    core::iter::from_fn(move || {
        loop {
            let d = take(&mut rest)?;
            // Interface, first setting only.
            if let [_, 4, number, 0, _, class, subclass, protocol, ..] = *d
                && let Some(kind) = kind(class, subclass, protocol, vendor, product)
                && let Some(found) = endpoints(rest, number, kind)
            {
                return Some(found);
            }
        }
    })
}

/// Class, subclass and protocol of the interface that frames link through.
pub const LINK_CABLE: (u8, u8, u8) = (0xff, 0x4c, 1);

/// The endpoints of another frame's link interface: to read, to write.
pub fn link_cable(config: &[u8]) -> Option<(Endpoint, Endpoint)> {
    let mut rest = config;
    loop {
        if let [_, 4, number, 0, _, class, subclass, protocol, ..] = *take(&mut rest)?
            && (class, subclass, protocol) == LINK_CABLE
        {
            let found = endpoints(rest, number, Kind::Hid)?;
            return Some((found.input, found.output?));
        }
    }
}

fn kind(class: u8, subclass: u8, protocol: u8, vendor: u16, product: u16) -> Option<Kind> {
    match (class, subclass, protocol) {
        (3, ..) if (vendor, product) == (0x057e, 0x2009) => Some(Kind::SwitchPro),
        // Not a boot keyboard or mouse.
        (3, _, 0) => Some(Kind::Hid),
        (0xff, 0x5d, 1) => Some(Kind::Xbox360),
        (0xff, 0x47, 0xd0) => Some(Kind::XboxOne),
        _ => None,
    }
}

/// The rest of an interface, up to the next one.
fn endpoints(mut rest: &[u8], number: u8, kind: Kind) -> Option<Interface> {
    let mut report_descriptor = 0;
    let (mut input, mut output) = (None, None);
    while let Some(d) = take(&mut rest) {
        match *d {
            [_, 4, ..] => break,
            [_, 0x21, _, _, _, _, 0x22, lo, hi, ..] => report_descriptor = u16::from_le_bytes([lo, hi]),
            [_, 5, address, attributes, lo, hi, interval, ..] if attributes & 3 == 3 => {
                let side = if address & 0x80 != 0 { &mut input } else { &mut output };
                side.get_or_insert(Endpoint { address, max_packet: u16::from_le_bytes([lo, hi]) & 0x7ff, interval });
            }
            _ => {}
        }
    }
    Some(Interface { number, kind, report_descriptor, input: input?, output })
}

/// The next descriptor.
fn take<'a>(rest: &mut &'a [u8]) -> Option<&'a [u8]> {
    let len = usize::from(*rest.first()?);
    if len < 2 {
        return None;
    }
    let (d, after) = rest.split_at_checked(len)?;
    *rest = after;
    Some(d)
}

/// Sent to a Switch Pro Controller on its cable, each answered by `81 xx`
/// but the last: shake hands, 3 Mbit/s inside, shake hands again, stay on
/// the cable.
pub const SWITCH_HANDSHAKE: [[u8; 2]; 4] = [[0x80, 2], [0x80, 3], [0x80, 2], [0x80, 4]];

/// Then these: a report every few milliseconds, and the first player light.
pub const SWITCH_SETUP: [[u8; 2]; 2] = [[0x03, 0x30], [0x30, 0x01]];

/// A command of [`SWITCH_SETUP`] as an output report, with the motors still.
pub fn switch_command(count: u8, [command, argument]: [u8; 2]) -> [u8; 12] {
    [1, count & 15, 0, 1, 0x40, 0x40, 0, 1, 0x40, 0x40, command, argument]
}

/// Xbox One: turn on, and light the logo.
pub const XBOX_ONE_START: [&[u8]; 2] = [&[5, 0x20, 0, 1, 0], &[0x0a, 0x20, 1, 3, 0, 1, 0x14]];
/// Xbox 360: first player light.
pub const XBOX_360_START: [&[u8]; 1] = [&[1, 3, 6]];

/// Decode a report of a pad that isn't `Hid`; `None` for other reports.
/// Buttons are numbered as in [`crate::map::button_name`].
pub fn decode(kind: Kind, report: &[u8]) -> Option<GamepadState> {
    match kind {
        Kind::Hid => None,
        Kind::SwitchPro => switch_pro(report),
        Kind::Xbox360 => xbox_360(report),
        Kind::XboxOne => xbox_one(report),
    }
}

/// Bits of `held` in the order of `masks`, first as button 1.
fn buttons(held: u32, masks: [u32; 14]) -> u32 {
    masks.iter().enumerate().fold(0, |bits, (i, &mask)| bits | u32::from(held & mask != 0) << i)
}

/// Up, down, left and right to a hat position.
fn hat(up: bool, down: bool, left: bool, right: bool) -> Option<u8> {
    match (up, right, down, left) {
        (true, false, false, false) => Some(0),
        (true, true, false, false) => Some(1),
        (false, true, false, false) => Some(2),
        (false, true, true, false) => Some(3),
        (false, false, true, false) => Some(4),
        (false, false, true, true) => Some(5),
        (false, false, false, true) => Some(6),
        (true, false, false, true) => Some(7),
        _ => None,
    }
}

fn switch_pro(report: &[u8]) -> Option<GamepadState> {
    // Input, or input with a command's answer.
    let [0x30 | 0x21, _, _, right, middle, left, l0, l1, l2, r0, r1, r2, ..] = *report else { return None };
    let held = u32::from_le_bytes([right, middle, left, 0]);
    // 12 bits an axis, up positive, about 1500 either side of the middle.
    let x = |a: u8, b: u8| i32::from(a) | i32::from(b & 15) << 8;
    let y = |b: u8, c: u8| i32::from(b >> 4) | i32::from(c) << 4;
    let axis = |v: i32| ((v - 2048) * 20).clamp(-32767, 32767) as i16;
    Some(GamepadState {
        // A B X Y, L R ZL ZR, - +, Home Capture, sticks.
        buttons: buttons(held, [8, 4, 2, 1, 0x40_0000, 0x40, 0x80_0000, 0x80, 0x100, 0x200, 0x1000, 0x2000, 0x800, 0x400]),
        axes: [axis(x(l0, l1)), -axis(y(l1, l2)), axis(x(r0, r1)), -axis(y(r1, r2))],
        hat: hat(left & 2 != 0, left & 1 != 0, left & 8 != 0, left & 4 != 0),
    })
}

/// Four little-endian axes, up positive.
fn xbox_axes(b: &[u8]) -> Option<[i16; 4]> {
    let [a, b, c, d, e, f, g, h, ..] = *b else { return None };
    let up = |v: i16| v.saturating_neg();
    Some([i16::from_le_bytes([a, b]), up(i16::from_le_bytes([c, d])), i16::from_le_bytes([e, f]), up(i16::from_le_bytes([g, h]))])
}

fn xbox_360(report: &[u8]) -> Option<GamepadState> {
    let [0, 0x14, low, high, lt, rt, ref axes @ ..] = *report else { return None };
    let held = u32::from_le_bytes([low, high, u8::from(lt > 60), u8::from(rt > 60)]);
    Some(GamepadState {
        buttons: buttons(held, [0x1000, 0x2000, 0x4000, 0x8000, 0x100, 0x200, 0x1_0000, 0x100_0000, 0x20, 0x10, 0x400, 0, 0x40, 0x80]),
        axes: xbox_axes(axes)?,
        hat: hat(low & 1 != 0, low & 2 != 0, low & 4 != 0, low & 8 != 0),
    })
}

fn xbox_one(report: &[u8]) -> Option<GamepadState> {
    let [0x20, _, _, _, low, high, lt0, lt1, rt0, rt1, ref axes @ ..] = *report else { return None };
    // Triggers go to 1023.
    let trigger = |lo, hi| u8::from(u16::from_le_bytes([lo, hi]) > 240);
    let held = u32::from_le_bytes([low, high, trigger(lt0, lt1), trigger(rt0, rt1)]);
    Some(GamepadState {
        // The Xbox button comes in a report of its own.
        buttons: buttons(held, [0x10, 0x20, 0x40, 0x80, 0x1000, 0x2000, 0x1_0000, 0x100_0000, 8, 4, 0, 0, 0x4000, 0x8000]),
        axes: xbox_axes(axes)?,
        hat: hat(high & 1 != 0, high & 2 != 0, high & 4 != 0, high & 8 != 0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Pro Controller's: one HID interface with an endpoint each way.
    const PRO: &[u8] = &[
        9, 2, 41, 0, 1, 1, 0, 0xa0, 0xfa, //
        9, 4, 0, 0, 2, 3, 0, 0, 0, //
        9, 0x21, 0x11, 1, 0, 1, 0x22, 203, 0, //
        7, 5, 0x81, 3, 64, 0, 8, //
        7, 5, 0x01, 3, 64, 0, 8,
    ];

    #[test]
    fn finds_interfaces() {
        let found: Vec<_> = interfaces(PRO, 0x057e, 0x2009).collect();
        let [pro] = found[..] else { panic!("{found:?}") };
        assert_eq!((pro.kind, pro.number, pro.report_descriptor), (Kind::SwitchPro, 0, 203));
        assert_eq!(pro.input, Endpoint { address: 0x81, max_packet: 64, interval: 8 });
        assert_eq!(pro.output.unwrap().address, 1);
        assert_eq!(interfaces(PRO, 1, 2).next().unwrap().kind, Kind::Hid);

        // A boot keyboard, then an Xbox 360 interface, then its other setting.
        let config = [
            9, 4, 0, 0, 1, 3, 1, 1, 0, 7, 5, 0x81, 3, 8, 0, 10, //
            9, 4, 1, 0, 2, 0xff, 0x5d, 1, 0, 17, 0x21, 0, 1, 1, 0x25, 0x81, 0x14, 0, 0, 0, 0, 0x13, 1, 8, 0, 0, //
            7, 5, 0x82, 3, 32, 0, 4, 7, 5, 2, 3, 32, 0, 8, //
            9, 4, 1, 1, 0, 0xff, 0x5d, 1, 0,
        ];
        let found: Vec<_> = interfaces(&config, 1, 2).collect();
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].kind, found[0].input.address), (Kind::Xbox360, 0x82));
        // Cut short or nonsense: no panic, no endless loop.
        for n in 0..config.len() {
            interfaces(&config[..n], 1, 2).count();
        }
        assert_eq!(interfaces(&[0; 9], 1, 2).count(), 0);
    }

    #[test]
    fn switch_pro_reports() {
        // Sticks centred (0x800 each), A and L and + held, D-pad up-right.
        let mut r = [0u8; 64];
        r[..12].copy_from_slice(&[0x30, 7, 0x91, 8, 2, 0x46, 0x00, 0x08, 0x80, 0x00, 0x08, 0x80]);
        let s = decode(Kind::SwitchPro, &r).unwrap();
        assert_eq!(s.buttons, 1 | 1 << 4 | 1 << 9);
        assert_eq!((s.axes, s.hat), ([0; 4], Some(1)));
        // Left stick far left and up: x 0x200, y 0xe00.
        r[6..9].copy_from_slice(&[0x00, 0x02, 0xe0]);
        let d = decode(Kind::SwitchPro, &r[..12]).unwrap();
        assert!(d.axes[0] < -30000 && d.axes[1] < -30000);
        assert_eq!(decode(Kind::SwitchPro, &[0x81, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), None);
        assert_eq!(decode(Kind::SwitchPro, &r[..11]), None);
        assert_eq!(switch_command(17, SWITCH_SETUP[0]), [1, 1, 0, 1, 0x40, 0x40, 0, 1, 0x40, 0x40, 3, 0x30]);
    }

    #[test]
    fn xbox_reports() {
        // A, Back, LB, right trigger; D-pad left; left stick up.
        let r = [0, 0x14, 0x24, 0x11, 0, 255, 0, 0, 0xff, 0x7f, 0, 0, 0, 0x80, 0, 0, 0, 0, 0, 0];
        let s = decode(Kind::Xbox360, &r).unwrap();
        assert_eq!(s.buttons, 1 | 1 << 4 | 1 << 7 | 1 << 8);
        assert_eq!((s.axes, s.hat), ([0, -32767, 0, 32767], Some(6)));
        // The same on an Xbox One pad.
        let r = [0x20, 0, 5, 14, 0x18, 0x14, 0, 0, 0xff, 3, 0, 0, 0xff, 0x7f, 0, 0, 0, 0x80];
        assert_eq!(decode(Kind::XboxOne, &r).unwrap(), s);
        assert_eq!(decode(Kind::XboxOne, &[7, 0x20, 1, 2, 1, 0x5b]), None);
        assert_eq!(decode(Kind::Xbox360, &r[..5]), None);
    }

    #[test]
    fn another_frame() {
        let config = [
            9, 2, 32, 0, 1, 1, 0, 0xc0, 50, // configuration
            9, 4, 0, 0, 2, 0xff, 0x4c, 1, 0, // the link
            7, 5, 0x81, 3, 64, 0, 1, // in
            7, 5, 0x01, 3, 64, 0, 1, // out
        ];
        let (input, output) = link_cable(&config).unwrap();
        assert_eq!((input.address, output.address, input.max_packet), (0x81, 1, 64));
        assert_eq!(interfaces(&config, 0x1209, 1).count(), 0, "no controller");
        assert_eq!(link_cable(&config[..27]), None);
    }
}
