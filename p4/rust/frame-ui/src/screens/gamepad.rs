/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Touch controls in the margins beside the game picture, laid out as on
//! phone emulators: an 8-way D-pad on the left (the thumb's angle picks the
//! direction, diagonals included), A and B on the right with a zone between
//! them that presses both, Select and Start below, and the menu on top.

use crate::fonts::{LABEL, SMALL};
use crate::widgets::theme;
use crate::{Canvas, Rect, mix};

/// Button bits, Game Boy joypad order (the NES maps them the same way).
pub const A: u8 = 1;
pub const B: u8 = 2;
pub const SELECT: u8 = 4;
pub const START: u8 = 8;
pub const RIGHT: u8 = 16;
pub const LEFT: u8 = 32;
pub const UP: u8 = 64;
pub const DOWN: u8 = 128;

/// The game picture's width; controls stay outside it.
pub const SIDE: i32 = 190;
const DPAD: (i32, i32) = (96, 372);
const DPAD_R: i32 = 92;
const BTN_A: (i32, i32) = (972, 338);
const BTN_B: (i32, i32) = (884, 404);
const BTN_R: i32 = 44;
const SELECT_R: Rect = Rect::new(20, 528, 150, 50);
const START_R: Rect = Rect::new(854, 528, 150, 50);
const PHOTOS: Rect = Rect::new(16, 20, 160, 52);
const GAMES: Rect = Rect::new(16, 84, 160, 52);
const HIDE: Rect = Rect::new(848, 20, 160, 52);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Photos,
    Games,
    /// Show or hide the controls (with a gamepad they are not needed).
    Controls,
}

/// The menu button at (x, y).
pub fn menu(x: i32, y: i32) -> Option<Menu> {
    [(PHOTOS, Menu::Photos), (GAMES, Menu::Games), (HIDE, Menu::Controls)].into_iter().find(|(r, _)| r.contains(x, y)).map(|(_, m)| m)
}

/// The buttons held by these touches (screen coordinates).
pub fn pressed(touches: impl IntoIterator<Item = (i32, i32)>) -> u8 {
    touches.into_iter().fold(0, |bits, (x, y)| bits | at(x, y))
}

fn at(x: i32, y: i32) -> u8 {
    let d2 = |(cx, cy): (i32, i32)| (x - cx) * (x - cx) + (y - cy) * (y - cy);
    // D-pad: anywhere in a generous circle; the direction from the centre.
    let (dx, dy) = (x - DPAD.0, y - DPAD.1);
    let r2 = dx * dx + dy * dy;
    if r2 <= (DPAD_R + 30) * (DPAD_R + 30) && x < SIDE + 10 {
        if r2 < 16 * 16 {
            return 0; // dead centre
        }
        // 8 sectors of 45 degrees: tan(22.5) ~ 0.414 = 53/128.
        let (ax, ay) = (dx.abs() * 128, dy.abs() * 128);
        let horiz = ay <= dx.abs() * 309; // within 67.5 deg of horizontal
        let vert = ax <= dy.abs() * 309;
        let mut bits = 0;
        if horiz {
            bits |= if dx > 0 { RIGHT } else { LEFT };
        }
        if vert {
            bits |= if dy > 0 { DOWN } else { UP };
        }
        return bits;
    }
    // A and B, and both from the gap between them.
    let (da, db) = (d2(BTN_A), d2(BTN_B));
    let reach = (BTN_R + 16) * (BTN_R + 16);
    if da <= reach || db <= reach {
        let (ra, rb) = (supren_math::sqrt(da as f32), supren_math::sqrt(db as f32));
        let both = ra < (BTN_R + 16) as f32 && rb < (BTN_R + 16) as f32 && (ra - rb).abs() < 24.0;
        return if both { A | B } else if da < db { A } else { B };
    }
    if SELECT_R.inset(-10).contains(x, y) {
        return SELECT;
    }
    if START_R.inset(-10).contains(x, y) {
        return START;
    }
    0
}

/// Everything in the margins. `visible`: the play controls are shown
/// (otherwise just the menu); `held`: the buttons held now.
pub fn draw(c: &mut Canvas<'_>, visible: bool, held: u8) {
    pill(c, PHOTOS, "Photos", false);
    pill(c, GAMES, "Games", false);
    pill(c, HIDE, if visible { "Hide" } else { "Controls" }, false);
    if !visible {
        return;
    }
    // D-pad: a cross of rounded arms over a soft disc.
    let (cx, cy) = DPAD;
    c.circle(cx, cy, DPAD_R, theme::CARD, 200);
    let arm = 54;
    let len = DPAD_R - 8;
    let face = theme::CARD_HI;
    c.round_rect(Rect::new(cx - arm / 2, cy - len, arm, 2 * len), 14, face, 255);
    c.round_rect(Rect::new(cx - len, cy - arm / 2, 2 * len, arm), 14, face, 255);
    let lit = |c: &mut Canvas<'_>, r: Rect| c.round_rect(r, 14, theme::ACCENT, 255);
    if held & UP != 0 {
        lit(c, Rect::new(cx - arm / 2, cy - len, arm, len - arm / 2 + 6));
    }
    if held & DOWN != 0 {
        lit(c, Rect::new(cx - arm / 2, cy + arm / 2 - 6, arm, len - arm / 2 + 6));
    }
    if held & LEFT != 0 {
        lit(c, Rect::new(cx - len, cy - arm / 2, len - arm / 2 + 6, arm));
    }
    if held & RIGHT != 0 {
        lit(c, Rect::new(cx + arm / 2 - 6, cy - arm / 2, len - arm / 2 + 6, arm));
    }
    c.circle(cx, cy, 10, mix(face, theme::BG_BOTTOM, 120), 255);
    let arrow = |c: &mut Canvas<'_>, p: [(f32, f32); 3], on: bool| c.triangle(p, if on { theme::ON_ACCENT } else { theme::MUTED });
    let (x, y, e) = (cx as f32, cy as f32, (len - 20) as f32);
    arrow(c, [(x, y - e - 9.0), (x - 10.0, y - e + 6.0), (x + 10.0, y - e + 6.0)], held & UP != 0);
    arrow(c, [(x, y + e + 9.0), (x - 10.0, y + e - 6.0), (x + 10.0, y + e - 6.0)], held & DOWN != 0);
    arrow(c, [(x - e - 9.0, y), (x - e + 6.0, y - 10.0), (x - e + 6.0, y + 10.0)], held & LEFT != 0);
    arrow(c, [(x + e + 9.0, y), (x + e - 6.0, y - 10.0), (x + e - 6.0, y + 10.0)], held & RIGHT != 0);

    // A and B: big round buttons, set diagonally.
    for ((bx, by), bit, label) in [(BTN_A, A, "A"), (BTN_B, B, "B")] {
        let on = held & bit != 0;
        c.circle(bx, by + 4, BTN_R, theme::BG_BOTTOM, 160); // shadow
        c.circle(bx, by, BTN_R, if on { theme::ACCENT } else { theme::CARD_HI }, 255);
        c.ring(bx, by, BTN_R, 3, if on { theme::ACCENT } else { theme::LINE });
        c.text_centered(&LABEL, Rect::new(bx - BTN_R, by - BTN_R, 2 * BTN_R, 2 * BTN_R), if on { theme::ON_ACCENT } else { theme::TEXT }, label);
    }
    pill(c, SELECT_R, "Select", held & SELECT != 0);
    pill(c, START_R, "Start", held & START != 0);
}

fn pill(c: &mut Canvas<'_>, r: Rect, label: &str, on: bool) {
    c.round_rect(r, r.h / 2, if on { theme::ACCENT } else { theme::CARD }, 230);
    c.round_outline(r, r.h / 2, 2, theme::LINE);
    c.text_centered(&SMALL, r, if on { theme::ON_ACCENT } else { theme::TEXT }, label);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot() {
        let mut px = [0u16; 1024 * 600];
        let mut c = Canvas::new(&mut px, 1024, 600);
        c.fill(crate::rgb(0, 0, 0));
        // Where the game picture goes.
        c.fill_rect(Rect::new(192, 12, 640, 576), crate::rgb(150, 170, 90));
        draw(&mut c, true, UP | RIGHT | A);
        crate::snapshot::save("gamepad", &px, 1024, 600);
    }

    #[test]
    fn dpad_reads_eight_directions() {
        let (cx, cy) = DPAD;
        assert_eq!(at(cx, cy - 60), UP);
        assert_eq!(at(cx + 60, cy), RIGHT);
        assert_eq!(at(cx + 45, cy + 45), RIGHT | DOWN);
        assert_eq!(at(cx - 45, cy - 45), LEFT | UP);
        assert_eq!(at(cx - 60, cy + 10), LEFT);
        assert_eq!(at(cx, cy), 0);
    }

    #[test]
    fn a_b_and_both() {
        assert_eq!(at(BTN_A.0, BTN_A.1), A);
        assert_eq!(at(BTN_B.0, BTN_B.1), B);
        let mid = ((BTN_A.0 + BTN_B.0) / 2, (BTN_A.1 + BTN_B.1) / 2);
        assert_eq!(at(mid.0, mid.1), A | B);
        assert_eq!(pressed([(SELECT_R.x + 5, SELECT_R.y + 5), (START_R.x + 5, START_R.y + 5)]), SELECT | START);
        assert_eq!(menu(GAMES.x + 3, GAMES.y + 3), Some(Menu::Games));
    }
}
