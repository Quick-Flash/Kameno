/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Wi-Fi: whether the frame is on a network, and how to put it on one.

use crate::fonts::{BODY, LABEL, SMALL, TITLE};
use crate::focus::Stop;
use crate::widgets::{self, theme};
use crate::{Canvas, Color, Rect, rgb};

/// How the frame is connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link<'a> {
    Starting,
    /// Trying this network.
    Joining(&'a str),
    /// On this network, with this address.
    Connected { ssid: &'a str, address: &'a str },
    /// On its own network. The network last tried, and why it did not work
    /// (both empty if there was none).
    Own { missed: &'a str, why: &'a str },
    /// The radio does not work.
    Broken,
}

/// Its colour as a light: on a network, on the way, or not.
pub fn light(link: &Link<'_>) -> Color {
    match link {
        Link::Connected { .. } => theme::ACCENT,
        Link::Starting | Link::Joining(_) => rgb(244, 178, 64),
        Link::Own { .. } | Link::Broken => theme::DANGER,
    }
}

pub(super) const CARD: Rect = Rect::new(40, 116, 944, 452);
/// The code, with the white border readers need.
pub(super) const CODE: Rect = Rect::new(72, 176, MODULE * (SIZE + 8), MODULE * (SIZE + 8));
const MODULE: i32 = 9;
pub(super) const SIZE: i32 = 29;

/// "WIFI:T:WPA;S:Kameno;P:kameno-photos;;" as a QR code (`qrencode -l M`):
/// a phone's camera joins the frame's own network.
const QR: [u32; SIZE as usize] = [
    0x1fcea07f, 0x1046e841, 0x1755af5d, 0x175b715d, 0x1750025d, 0x105b1a41, 0x1fd5557f,
    0x01f4700, 0x17ce307c, 0x1030c249, 0x1ddddb15, 0x15318ef9, 0x11ec788f, 0xf15040f,
    0x5463924, 0xf955ddc, 0x2d73964, 0x1497d21b, 0x15e1cf32, 0x10a79ef9, 0x17fb61f7,
    0x01b331c, 0x1fc73b5c, 0x10525318, 0x175c37f0, 0x1759d522, 0x17578a0a, 0x10415d27,
    0x1fdae7de,
];

/// `ssid` and `password` are those of the frame's own network, `page` its
/// address there.
pub fn draw(c: &mut Canvas<'_>, link: &Link<'_>, (ssid, password, page): (&str, &str, &str), pressed: bool) {
    widgets::top_bar(c, "Wi-Fi", "For the clock, the weather, and sending photos and games", pressed);
    widgets::card(c, CARD);
    match *link {
        Link::Starting => note(c, link, "Starting...", "", ""),
        Link::Joining(ssid) => note(c, link, "Joining", ssid, "This takes up to 45 seconds."),
        Link::Connected { ssid, address } => {
            note(c, link, "Connected to", ssid, "The Kameno app finds the frame from a phone on this Wi-Fi.");
            c.text(&SMALL, 160, 460, theme::MUTED, "Address");
            c.text(&LABEL, 160, 492, theme::TEXT, address);
        }
        Link::Broken => note(c, link, "Wi-Fi does not work", "", "Unplug the frame, then plug it in again."),
        Link::Own { missed, why } => {
            if missed.is_empty() {
                c.text(&LABEL, CARD.x + 32, CARD.y + 40, theme::TEXT, "The frame is not on a Wi-Fi network yet");
            } else {
                c.text(&LABEL, CARD.x + 32, CARD.y + 40, theme::DANGER, "Not connected to");
                let x = CARD.x + 32 + LABEL.width("Not connected to ") + 4;
                c.text_fit(&LABEL, x, CARD.y + 40, CARD.right() - 32 - x, theme::TEXT, missed);
            }
            code(c, &QR);
            let x = CODE.right() + 40;
            let w = CARD.right() - 32 - x;
            let mut y = CODE.y + 22;
            if !why.is_empty() {
                c.text_fit(&SMALL, x, y, w, theme::MUTED, why);
            }
            y += 50;
            for (n, title, detail) in [
                ("1", "Point your phone's camera here", "and tap to join the frame's network"),
                ("2", "Choose your Wi-Fi", "on the page that opens on the phone"),
            ] {
                c.circle(x + 20, y - 4, 20, theme::ACCENT, 255);
                c.text_centered(&LABEL, Rect::new(x, y - 24, 40, 40), theme::ON_ACCENT, n);
                c.text_fit(&LABEL, x + 58, y, w - 58, theme::TEXT, title);
                c.text_fit(&SMALL, x + 58, y + 28, w - 58, theme::MUTED, detail);
                y += 84;
            }
            c.fill_rect(Rect::new(x, y - 26, w, 1), theme::LINE);
            for (what, value) in [("Network", ssid), ("Password", password), ("Page", page)] {
                c.text(&SMALL, x, y + 6, theme::MUTED, what);
                c.text(&BODY, x + 110, y + 6, theme::TEXT, value);
                y += 34;
            }
        }
    }
    c.stops([Stop::button(widgets::BACK)].into_iter());
}

fn note(c: &mut Canvas<'_>, link: &Link<'_>, small: &str, large: &str, below: &str) {
    c.circle(108, 262, 18, light(link), 255);
    c.text(&LABEL, 160, 240, theme::MUTED, small);
    c.text_fit(&TITLE, 160, 288, 780, theme::TEXT, large);
    c.text_fit(&BODY, 160, 346, 790, theme::MUTED, below);
}

/// Draws a QR code: a row of modules in each number, the first highest.
pub(super) fn code(c: &mut Canvas<'_>, qr: &[u32; SIZE as usize]) {
    c.round_rect(CODE, 14, rgb(255, 255, 255), 255);
    for (y, row) in (0..).zip(qr) {
        for x in (0..SIZE).filter(|x| row >> (SIZE - 1 - x) & 1 != 0) {
            c.fill_rect(Rect::new(CODE.x + (x + 4) * MODULE, CODE.y + (y + 4) * MODULE, MODULE, MODULE), rgb(0, 0, 0));
        }
    }
}

/// Whether (x, y) is on the back button.
pub fn back(x: i32, y: i32) -> bool {
    widgets::BACK.contains(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot() {
        let mut px = [0u16; 1024 * 600];
        for (name, link) in [
            ("wifi-new", Link::Own { missed: "", why: "" }),
            ("wifi-missed", Link::Own { missed: "My home network", why: "The network refused the password." }),
            ("wifi-joining", Link::Joining("My home network")),
            ("wifi-connected", Link::Connected { ssid: "My home network", address: "10.0.0.175" }),
        ] {
            draw(&mut Canvas::new(&mut px, 1024, 600), &link, ("Kameno", "kameno-photos", "http://192.168.4.1"), false);
            crate::snapshot::save(name, &px, 1024, 600);
        }
    }
}
