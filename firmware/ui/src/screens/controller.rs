/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Setting up the game controller: what each control of the games is on
//! the pad, lit while held.

use hid_gamepad::map::{self, A, B, ButtonMap, CONTROLS, DOWN, L, LEFT, MENU, Pad, R, RIGHT, SELECT, START, UP};

use super::settings::write_num;
use crate::fonts::{BODY, LABEL, SMALL};
use crate::widgets::{self, Kind, theme};
use crate::{Canvas, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Back,
    /// Choose the button for this control.
    Control(usize),
    /// Go through the buttons one by one; while choosing, stop.
    All,
    /// Back to the pad's defaults; while choosing, leave this one as it is.
    Defaults,
    /// Tune the sticks.
    Sticks,
}

pub struct Model<'a> {
    /// The pad and its map; `None` shows `status` instead.
    pub pad: Option<(Pad, ButtonMap)>,
    pub status: &'a str,
    /// The controls held, by bit.
    pub held: u16,
    /// The control waiting for its button.
    pub choosing: Option<usize>,
    pub pressed: Option<Target>,
}

/// The controls as shown, four to a row.
const ORDER: [usize; CONTROLS] = [A, B, L, R, SELECT, START, MENU, UP, DOWN, LEFT, RIGHT];
/// Those "Set up all" asks for; the D-pad steers already.
pub const BUTTONS: [usize; 7] = [A, B, L, R, SELECT, START, MENU];

/// The free cell beside the buttons.
const STICKS: Rect = Rect::new(757, 244, 227, 116);
const ALL: Rect = Rect::new(40, 514, 300, 64);
const DEFAULTS: Rect = Rect::new(360, 514, 220, 64);

fn name(control: usize) -> &'static str {
    match control {
        A => "A",
        B => "B",
        SELECT => "Select",
        START => "Start",
        RIGHT => "Right",
        LEFT => "Left",
        UP => "Up",
        DOWN => "Down",
        R => "R",
        L => "L",
        _ => "Game menu",
    }
}

/// Whether `control` is a direction.
pub fn steers(control: usize) -> bool {
    matches!(control, UP | DOWN | LEFT | RIGHT)
}

/// The `i`-th cell; the directions have the last row.
fn cell(i: usize) -> Rect {
    let i = if i < BUTTONS.len() { i } else { i + 1 } as i32;
    Rect::new(40 + i % 4 * 239, 116 + i / 4 * 128, 227, 116)
}

pub fn draw(c: &mut Canvas<'_>, m: &Model<'_>) {
    widgets::top_bar(c, "Controller", m.status, m.pressed == Some(Target::Back));
    let Some((pad, map)) = m.pad else {
        let card = Rect::new(40, 116, 944, 200);
        widgets::card(c, card);
        c.text_centered(&BODY, Rect::new(card.x, card.y + 30, card.w, 70), theme::TEXT, "Plug a controller into the USB-A port");
        c.text_centered(&SMALL, Rect::new(card.x, card.y + 100, card.w, 50), theme::MUTED, "Switch, Xbox, PlayStation and most USB gamepads, on a cable; two through a hub");
        return;
    };
    for (i, &control) in ORDER.iter().enumerate() {
        let r = cell(i);
        let choosing = m.choosing == Some(control);
        let held = m.choosing.is_none() && m.held & 1 << control != 0;
        let lit = choosing || held;
        let face = if lit {
            theme::ACCENT
        } else if m.pressed == Some(Target::Control(control)) {
            theme::CARD_HI
        } else {
            theme::CARD
        };
        c.round_rect(r, widgets::RADIUS, face, 255);
        let (text, muted) = if lit { (theme::ON_ACCENT, theme::ON_ACCENT) } else { (theme::TEXT, theme::MUTED) };
        c.text(&BODY, r.x + 20, r.y + 48, text, name(control));
        let mut buf = *b"Button \0\0\0";
        let button = map.get(control);
        let label = if choosing {
            "Press a button"
        } else if button == 0 {
            if steers(control) { "D-pad, left stick" } else { "Not set" }
        } else {
            map::button_name(pad, button).unwrap_or_else(|| {
                let end = write_num(&mut buf, u32::from(button), 7);
                core::str::from_utf8(buf.get(..end).unwrap_or(&[])).unwrap_or("")
            })
        };
        c.text_fit(&SMALL, r.x + 20, r.y + 86, r.w - 40, muted, label);
    }
    c.round_rect(STICKS, widgets::RADIUS, if m.pressed == Some(Target::Sticks) { theme::CARD_HI } else { theme::CARD }, 255);
    c.text(&BODY, STICKS.x + 20, STICKS.y + 48, theme::TEXT, "Sticks");
    c.text(&SMALL, STICKS.x + 20, STICKS.y + 86, theme::MUTED, "Tune them");
    let (all, defaults) = if m.choosing.is_some() { ("Stop", "Skip") } else { ("Set up all", "Defaults") };
    widgets::button(c, ALL, all, Kind::Primary, m.pressed == Some(Target::All));
    widgets::button(c, DEFAULTS, defaults, Kind::Normal, m.pressed == Some(Target::Defaults));
    let hint = if m.choosing.is_some() { "Press it on the controller" } else { "Tap one to change it" };
    c.text(&LABEL, DEFAULTS.right() + 30, DEFAULTS.y + 28, theme::MUTED, hint);
    if m.choosing.is_none() {
        c.text(&SMALL, DEFAULTS.right() + 30, DEFAULTS.y + 58, theme::MUTED, "Hold B to go back");
    }
}

/// What is at (x, y); without a pad only the way back.
pub fn target(pad: bool, x: i32, y: i32) -> Option<Target> {
    let cells = ORDER.iter().enumerate().map(|(i, &control)| (Target::Control(control), cell(i)));
    [(Target::Back, widgets::BACK), (Target::All, ALL), (Target::Defaults, DEFAULTS), (Target::Sticks, STICKS)]
        .into_iter()
        .chain(cells)
        .find(|(t, r)| (pad || *t == Target::Back) && r.contains(x, y))
        .map(|(t, _)| t)
}

/// The next control "Set up all" asks for.
pub fn after(control: usize) -> Option<usize> {
    let i = BUTTONS.iter().position(|&b| b == control)?;
    BUTTONS.get(i + 1).copied()
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use hid_gamepad::usb;

    fn save(name: &str, m: &Model<'_>) {
        let mut px = std::vec![0u16; 1024 * 600];
        draw(&mut Canvas::new(&mut px, 1024, 600), m);
        crate::snapshot::save(name, &px, 1024, 600);
    }

    #[test]
    fn snapshots() {
        let pad = Pad { vendor: 0x20d6, product: 0xa713, kind: usb::Kind::Hid };
        let mut map = ButtonMap::default_for(pad);
        let m = Model { pad: Some((pad, map)), status: "Switch controller", held: 1 << A | 1 << LEFT, choosing: None, pressed: None };
        save("controller", &m);
        map.set(R, 0);
        let other = Pad { vendor: 1, ..pad };
        save("controller-choose", &Model { pad: Some((other, map)), status: "USB controller", choosing: Some(L), ..m });
        save("controller-none", &Model { pad: None, status: "None plugged in", ..m });
    }

    #[test]
    fn taps() {
        for (i, &control) in ORDER.iter().enumerate() {
            let (x, y) = cell(i).center();
            assert_eq!(target(true, x, y), Some(Target::Control(control)));
            assert_eq!(target(false, x, y), None);
        }
        let (x, y) = STICKS.center();
        assert_eq!(target(true, x, y), Some(Target::Sticks));
        let (x, y) = ALL.center();
        assert_eq!(target(true, x, y), Some(Target::All));
        let (x, y) = widgets::BACK.center();
        assert_eq!(target(false, x, y), Some(Target::Back));
        let asked: std::vec::Vec<_> = core::iter::successors(Some(A), |&c| after(c)).collect();
        assert_eq!(asked, BUTTONS);
        assert_eq!(after(UP), None);
    }
}
