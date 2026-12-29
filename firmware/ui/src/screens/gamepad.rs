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
/// GBA shoulder buttons, in the extended Direct Sound/GBA button word.
pub const L: u16 = 1 << 9;
pub const R: u16 = 1 << 8;
/// The other two buttons of the SNES.
pub const X: u16 = 1 << 10;
pub const Y: u16 = 1 << 11;
/// The second shoulder buttons of the PS1.
pub const L2: u16 = 1 << 12;
pub const R2: u16 = 1 << 13;

/// The buttons that a system has beside the D-pad, Select and Start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// A and B.
    Two,
    /// A, B, L and R.
    Gba,
    /// A, B, X, Y, L and R.
    Snes,
    /// The PS1: its four symbols, where the SNES has A, B, X and Y, and two
    /// shoulder buttons on each side.
    Ps1,
}

/// Width of each margin reserved for controls.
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
/// Where [`Show::Menu`] and [`Show::Nothing`] differ, in each margin.
pub const MENU: [Rect; 2] = [Rect::new(16, 20, 160, 116), HIDE];
const SHOULDER_L: (i32, i32) = (94, 180);
const SHOULDER_R: (i32, i32) = (930, 180);
const SHOULDER_RADIUS: i32 = 34;
/// The PS1's two on each side, the second ones outside.
const PS1_SHOULDERS: [(u16, (i32, i32), &str); 4] =
    [(L2, (50, 180), "L2"), (L, (138, 180), "L1"), (R, (886, 180), "R1"), (R2, (974, 180), "R2")];
/// The SNES's four buttons, as on its own controller: A right, B below, X above and Y left.
const DIAMOND: (i32, i32) = (928, 374);
const DIAMOND_STEP: i32 = 58;
const DIAMOND_R: i32 = 34;
const DIAMOND_BUTTONS: [(u16, (i32, i32), &str); 4] = [
    (A as u16, (DIAMOND.0 + DIAMOND_STEP, DIAMOND.1), "A"),
    (B as u16, (DIAMOND.0, DIAMOND.1 + DIAMOND_STEP), "B"),
    (X, (DIAMOND.0, DIAMOND.1 - DIAMOND_STEP), "X"),
    (Y, (DIAMOND.0 - DIAMOND_STEP, DIAMOND.1), "Y"),
];
/// Around those four, with their shadows.
pub const DIAMOND_AREA: Rect = Rect::new(DIAMOND.0 - 94, DIAMOND.1 - 94, 190, 194);

/// What is laid over a game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    Nothing,
    /// The menu buttons.
    Menu,
    /// The menu buttons and the play controls.
    Controls,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Photos,
    Games,
    /// Show or hide the controls (with a gamepad they are not needed).
    Controls,
}

/// The menu button at (x, y).
pub fn menu(x: i32, y: i32) -> Option<Menu> {
    [
        (PHOTOS, Menu::Photos),
        (GAMES, Menu::Games),
        (HIDE, Menu::Controls),
    ]
    .into_iter()
    .find(|(r, _)| r.contains(x, y))
    .map(|(_, m)| m)
}

/// The buttons held by these touches (screen coordinates).
pub fn pressed(touches: impl IntoIterator<Item = (i32, i32)>) -> u8 {
    touches.into_iter().fold(0, |bits, (x, y)| bits | at(x, y))
}

/// Like [`pressed`], with the buttons of `layout`.
pub fn pressed_with(
    touches: impl IntoIterator<Item = (i32, i32)>,
    layout: Layout,
) -> u16 {
    touches.into_iter().fold(0u16, |bits, (x, y)| {
        let on_diamond = if matches!(layout, Layout::Snes | Layout::Ps1) { diamond_at(x, y) } else { None };
        let mut next = bits | on_diamond.unwrap_or_else(|| u16::from(at(x, y)));
        if layout == Layout::Ps1 {
            next = PS1_SHOULDERS.iter().filter(|(_, at, _)| shoulder_at(x, y, *at)).fold(next, |held, (bit, ..)| held | bit);
        } else if layout != Layout::Two {
            if shoulder_at(x, y, SHOULDER_L) {
                next |= L;
            }
            if shoulder_at(x, y, SHOULDER_R) {
                next |= R;
            }
        }
        next
    })
}

fn shoulder_at(x: i32, y: i32, center: (i32, i32)) -> bool {
    let (dx, dy) = (x - center.0, y - center.1);
    dx * dx + dy * dy <= SHOULDER_RADIUS * SHOULDER_RADIUS
}

/// What is held at (x, y) if that is on the SNES's four buttons or around them: between two, both.
fn diamond_at(x: i32, y: i32) -> Option<u16> {
    const REACH: i32 = DIAMOND_STEP + DIAMOND_R + 16;
    let (dx, dy) = (x - DIAMOND.0, y - DIAMOND.1);
    if x < 1024 - SIDE || dx * dx + dy * dy > REACH * REACH {
        return None;
    }
    // Sectors as those of the D-pad, but narrower where two are held.
    let mut bits = 0;
    if dx.abs() * 2 > dy.abs() {
        bits |= if dx > 0 { u16::from(A) } else { Y };
    }
    if dy.abs() * 2 > dx.abs() {
        bits |= if dy > 0 { u16::from(B) } else { X };
    }
    Some(if dx * dx + dy * dy < 16 * 16 { 0 } else { bits })
}

fn at(x: i32, y: i32) -> u8 {
    if (SIDE..1024 - SIDE).contains(&x) {
        return 0;
    }
    let d2 = |(cx, cy): (i32, i32)| (x - cx) * (x - cx) + (y - cy) * (y - cy);
    // D-pad: anywhere in a generous circle; the direction from the centre.
    let (dx, dy) = (x - DPAD.0, y - DPAD.1);
    let r2 = dx * dx + dy * dy;
    if r2 <= (DPAD_R + 30) * (DPAD_R + 30) && x < SIDE {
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
        let (ra, rb) = (kameno_math::sqrt(da as f32), kameno_math::sqrt(db as f32));
        let both = ra < (BTN_R + 16) as f32 && rb < (BTN_R + 16) as f32 && (ra - rb).abs() < 24.0;
        return if both {
            A | B
        } else if da < db {
            A
        } else {
            B
        };
    }
    if SELECT_R.inset(-10).contains(x, y) {
        return SELECT;
    }
    if START_R.inset(-10).contains(x, y) {
        return START;
    }
    0
}

/// Everything in the margins; `held`: the buttons held now.
pub fn draw(c: &mut Canvas<'_>, show: Show, held: u8) {
    draw_with(c, show, u16::from(held), Layout::Two);
}

/// Draw the controls with the buttons of `layout`.
pub fn draw_with(c: &mut Canvas<'_>, show: Show, held: u16, layout: Layout) {
    if show == Show::Nothing {
        return;
    }
    let visible = show == Show::Controls;
    pill(c, PHOTOS, "Home", false);
    pill(c, GAMES, "Games", false);
    pill(c, HIDE, if visible { "Hide" } else { "Controls" }, false);
    if !visible {
        return;
    }
    if layout == Layout::Ps1 {
        for (bit, at, label) in PS1_SHOULDERS {
            shoulder(c, at, label, held & bit != 0);
        }
    } else if layout != Layout::Two {
        shoulder(c, SHOULDER_L, "L", held & L != 0);
        shoulder(c, SHOULDER_R, "R", held & R != 0);
    }
    // D-pad: a cross of rounded arms over a soft disc.
    let (cx, cy) = DPAD;
    c.circle(cx, cy, DPAD_R, theme::CARD, 200);
    let arm = 54;
    let len = DPAD_R - 8;
    let face = theme::CARD_HI;
    c.round_rect(
        Rect::new(cx - arm / 2, cy - len, arm, 2 * len),
        14,
        face,
        255,
    );
    c.round_rect(
        Rect::new(cx - len, cy - arm / 2, 2 * len, arm),
        14,
        face,
        255,
    );
    let lit = |c: &mut Canvas<'_>, r: Rect| c.round_rect(r, 14, theme::ACCENT, 255);
    if held & u16::from(UP) != 0 {
        lit(c, Rect::new(cx - arm / 2, cy - len, arm, len - arm / 2 + 6));
    }
    if held & u16::from(DOWN) != 0 {
        lit(
            c,
            Rect::new(cx - arm / 2, cy + arm / 2 - 6, arm, len - arm / 2 + 6),
        );
    }
    if held & u16::from(LEFT) != 0 {
        lit(c, Rect::new(cx - len, cy - arm / 2, len - arm / 2 + 6, arm));
    }
    if held & u16::from(RIGHT) != 0 {
        lit(
            c,
            Rect::new(cx + arm / 2 - 6, cy - arm / 2, len - arm / 2 + 6, arm),
        );
    }
    c.circle(cx, cy, 10, mix(face, theme::BG_BOTTOM, 120), 255);
    let arrow = |c: &mut Canvas<'_>, p: [(f32, f32); 3], on: bool| {
        c.triangle(p, if on { theme::ON_ACCENT } else { theme::MUTED })
    };
    let (x, y, e) = (cx as f32, cy as f32, (len - 20) as f32);
    arrow(
        c,
        [
            (x, y - e - 9.0),
            (x - 10.0, y - e + 6.0),
            (x + 10.0, y - e + 6.0),
        ],
        held & u16::from(UP) != 0,
    );
    arrow(
        c,
        [
            (x, y + e + 9.0),
            (x - 10.0, y + e - 6.0),
            (x + 10.0, y + e - 6.0),
        ],
        held & u16::from(DOWN) != 0,
    );
    arrow(
        c,
        [
            (x - e - 9.0, y),
            (x - e + 6.0, y - 10.0),
            (x - e + 6.0, y + 10.0),
        ],
        held & u16::from(LEFT) != 0,
    );
    arrow(
        c,
        [
            (x + e + 9.0, y),
            (x + e - 6.0, y - 10.0),
            (x + e - 6.0, y + 10.0),
        ],
        held & u16::from(RIGHT) != 0,
    );

    if layout == Layout::Snes {
        for (bit, at, label) in DIAMOND_BUTTONS {
            button(c, at, DIAMOND_R, label, held & bit != 0);
        }
    } else if layout == Layout::Ps1 {
        for (bit, at, _) in DIAMOND_BUTTONS {
            button(c, at, DIAMOND_R, "", held & bit != 0);
            symbol(c, at, bit, if held & bit != 0 { theme::ON_ACCENT } else { theme::TEXT });
        }
    } else {
        // A and B: big round buttons, set diagonally.
        button(c, BTN_A, BTN_R, "A", held & u16::from(A) != 0);
        button(c, BTN_B, BTN_R, "B", held & u16::from(B) != 0);
    }
    pill(c, SELECT_R, "Select", held & u16::from(SELECT) != 0);
    pill(c, START_R, "Start", held & u16::from(START) != 0);
}

/// The PS1's mark on the button that the SNES calls `bit`: circle, cross,
/// triangle or square.
fn symbol(c: &mut Canvas<'_>, (x, y): (i32, i32), bit: u16, color: crate::Color) {
    const S: i32 = 12;
    let (fx, fy, s) = (x as f32, y as f32, S as f32);
    if bit == u16::from(A) {
        c.ring(x, y, S + 1, 3, color);
    } else if bit == u16::from(B) {
        // Two bars across each other, each as two triangles.
        for side in [-1.0, 1.0] {
            let (from, to) = ((fx - s, fy - s * side), (fx + s, fy + s * side));
            let w = 2.2 * side;
            c.triangle([(from.0 - 1.1, from.1 + w / 2.0), (from.0 + 1.1, from.1 - w / 2.0), (to.0 + 1.1, to.1 - w / 2.0)], color);
            c.triangle([(from.0 - 1.1, from.1 + w / 2.0), (to.0 + 1.1, to.1 - w / 2.0), (to.0 - 1.1, to.1 + w / 2.0)], color);
        }
    } else if bit == X {
        let corners = [(fx, fy - s - 3.0), (fx + s + 2.0, fy + s - 1.0), (fx - s - 2.0, fy + s - 1.0)];
        let middle = (fx, fy + 2.0);
        // Three sides, each a band from the outline towards the middle.
        for i in 0..3 {
            let (a, b) = (corners[i], corners[(i + 1) % 3]);
            let inner = |p: (f32, f32)| (p.0 + (middle.0 - p.0) * 0.28, p.1 + (middle.1 - p.1) * 0.28);
            c.triangle([a, b, inner(b)], color);
            c.triangle([a, inner(b), inner(a)], color);
        }
    } else {
        c.round_outline(Rect::new(x - S, y - S, 2 * S, 2 * S), 2, 3, color);
    }
}

fn button(c: &mut Canvas<'_>, (x, y): (i32, i32), radius: i32, label: &str, on: bool) {
    c.circle(x, y + 4, radius, theme::BG_BOTTOM, 160); // shadow
    c.circle(x, y, radius, if on { theme::ACCENT } else { theme::CARD_HI }, 255);
    c.ring(x, y, radius, 3, if on { theme::ACCENT } else { theme::LINE });
    c.text_centered(
        &LABEL,
        Rect::new(x - radius, y - radius, 2 * radius, 2 * radius),
        if on { theme::ON_ACCENT } else { theme::TEXT },
        label,
    );
}

fn shoulder(c: &mut Canvas<'_>, (x, y): (i32, i32), label: &str, on: bool) {
    c.circle(
        x,
        y,
        SHOULDER_RADIUS,
        if on { theme::ACCENT } else { theme::CARD_HI },
        255,
    );
    c.ring(
        x,
        y,
        SHOULDER_RADIUS,
        3,
        if on { theme::ACCENT } else { theme::LINE },
    );
    c.text_centered(
        &LABEL,
        Rect::new(
            x - SHOULDER_RADIUS,
            y - SHOULDER_RADIUS,
            2 * SHOULDER_RADIUS,
            2 * SHOULDER_RADIUS,
        ),
        if on { theme::ON_ACCENT } else { theme::TEXT },
        label,
    );
}

fn pill(c: &mut Canvas<'_>, r: Rect, label: &str, on: bool) {
    c.round_rect(
        r,
        r.h / 2,
        if on { theme::ACCENT } else { theme::CARD },
        230,
    );
    c.round_outline(r, r.h / 2, 2, theme::LINE);
    c.text_centered(
        &SMALL,
        r,
        if on { theme::ON_ACCENT } else { theme::TEXT },
        label,
    );
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    #[test]
    fn clipped_drawing_matches_the_full_screen() {
        let held = u16::from(UP | A) | L;
        let mut full = std::vec![0u16; 1024 * 600];
        draw_with(&mut Canvas::new(&mut full, 1024, 600), Show::Controls, held, Layout::Gba);
        for clip in [Rect::new(0, 276, 190, 192), Rect::new(928, 290, 96, 100), Rect::new(60, 146, 68, 68), Rect::new(854, 528, 150, 50)] {
            let mut part = std::vec![0u16; (clip.w * clip.h) as usize];
            draw_with(&mut Canvas::with_clip_stride(&mut part, 1024, 600, clip.w as usize, clip), Show::Controls, held, Layout::Gba);
            for y in 0..clip.h {
                for x in 0..clip.w {
                    let want = full[((clip.y + y) * 1024 + clip.x + x) as usize];
                    assert_eq!(part[(y * clip.w + x) as usize], want, "{clip:?} at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn snapshot() {
        let mut px = [0u16; 1024 * 600];
        let mut c = Canvas::new(&mut px, 1024, 600);
        c.fill(crate::rgb(0, 0, 0));
        // Where the game picture goes.
        c.fill_rect(Rect::new(192, 12, 640, 576), crate::rgb(150, 170, 90));
        draw(&mut c, Show::Controls, UP | RIGHT | A);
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
        assert_eq!(
            pressed([
                (SELECT_R.x + 5, SELECT_R.y + 5),
                (START_R.x + 5, START_R.y + 5)
            ]),
            SELECT | START
        );
        assert_eq!(menu(GAMES.x + 3, GAMES.y + 3), Some(Menu::Games));
    }

    #[test]
    fn gba_shoulders_live_in_side_margins_and_are_opt_in() {
        let left = SHOULDER_L;
        let right = SHOULDER_R;
        assert_eq!(pressed_with([left, right], Layout::Two), 0);
        assert_eq!(pressed_with([left, right], Layout::Gba), L | R);
        assert!(left.0 + SHOULDER_RADIUS < 192);
        assert!(right.0 - SHOULDER_RADIUS > 832);
    }

    #[test]
    fn clipped_side_surfaces_match_full_screen_controls() {
        const WIDTH: usize = 1024;
        const HEIGHT: usize = 600;
        const SIDE_WIDTH: usize = SIDE as usize;
        for show in [Show::Nothing, Show::Menu, Show::Controls] {
            for held in [0, u16::from(A | UP), u16::from(B | LEFT) | L, u16::from(START | DOWN) | R] {
                let mut full = std::vec![0u16; WIDTH * HEIGHT];
                draw_with(&mut Canvas::new(&mut full, WIDTH as i32, HEIGHT as i32), show, held, Layout::Gba);
                assert_eq!(show == Show::Nothing, full.iter().all(|&p| p == 0));
                for x_origin in [0, WIDTH - SIDE_WIDTH] {
                    let mut cropped = std::vec![0u16; SIDE_WIDTH * HEIGHT];
                    draw_with(
                        &mut Canvas::with_clip_stride(
                            &mut cropped,
                            WIDTH as i32,
                            HEIGHT as i32,
                            SIDE_WIDTH,
                            Rect::new(x_origin as i32, 0, SIDE, HEIGHT as i32),
                        ),
                        show,
                        held,
                        Layout::Gba,
                    );
                    for y in 0..HEIGHT {
                        assert_eq!(
                            &cropped[y * SIDE_WIDTH..(y + 1) * SIDE_WIDTH],
                            &full[y * WIDTH + x_origin..y * WIDTH + x_origin + SIDE_WIDTH],
                            "{show:?} held={held:#x} x={x_origin} y={y}",
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn ps1_shoulders_and_buttons() {
        let at = |x, y| pressed_with([(x, y)], Layout::Ps1);
        for (bit, (x, y), _) in PS1_SHOULDERS {
            assert_eq!(at(x, y), bit);
        }
        for (bit, (x, y), _) in DIAMOND_BUTTONS {
            assert_eq!(at(x, y), bit);
        }
        let mut px = [0u16; 1024 * 600];
        draw_with(&mut Canvas::new(&mut px, 1024, 600), Show::Controls, X, Layout::Ps1);
        crate::snapshot::save("gamepad-ps1", &px, 1024, 600);
    }

    #[test]
    fn snes_buttons_lie_as_on_its_controller() {
        let at = |x, y| pressed_with([(x, y)], Layout::Snes);
        for (bit, (x, y), _) in DIAMOND_BUTTONS {
            assert_eq!(at(x, y), bit);
            let area = DIAMOND_AREA;
            assert!(area.contains(x - DIAMOND_R, y - DIAMOND_R) && area.contains(x + DIAMOND_R, y + DIAMOND_R + 4));
        }
        assert_eq!(at(DIAMOND.0 + 40, DIAMOND.1 + 40), u16::from(A | B));
        assert_eq!(at(DIAMOND.0 - 40, DIAMOND.1 + 40), Y | u16::from(B));
        assert_eq!(at(START_R.x + 20, START_R.y + 20), u16::from(START));
        assert_eq!(at(SHOULDER_R.0, SHOULDER_R.1), R);
        assert_eq!(pressed_with([(DIAMOND.0, DIAMOND.1 - DIAMOND_STEP)], Layout::Gba) & (X | Y), 0);
    }
}
