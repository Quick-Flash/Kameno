/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Get the app: a code for a phone's camera, and the address to type on a
//! computer.

use super::wifi::{CARD, CODE, SIZE, code};
use crate::focus::Stop;
use crate::fonts::{BODY, LABEL, SMALL};
use crate::widgets::{self, theme};
use crate::{Canvas, Rect};

/// The page with the app's downloads (`p4/updater/app/index.html`).
const ADDRESS: &str = "quick-flash.github.io/Kameno/app";

/// "https://quick-flash.github.io/Kameno/app/" as a QR code (`qrencode -l M`).
const QR: [u32; SIZE as usize] = [
    0x1fc6837f, 0x1044f141, 0x1755545d, 0x1756ca5d, 0x175b1f5d, 0x105c2541, 0x1fd5557f, 0x105700,
    0x17c7c87c, 0x80a53f1, 0x1ff230e0, 0x132a335a, 0x9f0ea8c, 0x52a56f1, 0x2503c7c, 0x1d083402,
    0x19d48e0c, 0x151f9ff5, 0x12e8f934, 0x141466f2, 0x136a29f7, 0x129f1f, 0x1fcdf75c, 0x10568310,
    0x175349f7, 0x1756be2f, 0x175a38fe, 0x1044d17a, 0x1fd58e9c,
];

pub fn draw(c: &mut Canvas<'_>, pressed: bool) {
    widgets::top_bar(c, "Get the app", "For a phone or a computer", pressed);
    widgets::card(c, CARD);
    code(c, &QR);
    let x = CODE.right() + 40;
    let w = CARD.right() - 32 - x;
    let mut y = CODE.y + 22;
    for (n, title, detail) in [
        ("1", "Point your phone's camera here", "On your home Wi-Fi or mobile data"),
        ("2", "Install the app", "Android asks you to allow it, once"),
        ("3", "Open it near the frame", "On the same Wi-Fi it finds the frame by itself"),
    ] {
        c.circle(x + 20, y - 4, 20, theme::ACCENT, 255);
        c.text_centered(&LABEL, Rect::new(x, y - 24, 40, 40), theme::ON_ACCENT, n);
        c.text_fit(&LABEL, x + 58, y, w - 58, theme::TEXT, title);
        c.text_fit(&SMALL, x + 58, y + 28, w - 58, theme::MUTED, detail);
        y += 84;
    }
    c.fill_rect(Rect::new(x, y - 26, w, 1), theme::LINE);
    c.text(&SMALL, x, y + 10, theme::MUTED, "On a computer");
    c.text_fit(&BODY, x, y + 44, w, theme::TEXT, ADDRESS);
    c.stops([Stop::button(widgets::BACK)].into_iter());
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
        draw(&mut Canvas::new(&mut px, 1024, 600), false);
        crate::snapshot::save("app", &px, 1024, 600);
        crate::focus::reach::all("app", |c| draw(c, false));
    }
}
