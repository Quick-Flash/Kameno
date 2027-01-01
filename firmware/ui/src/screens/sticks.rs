/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Tuning a controller's sticks: where they are, and what games get.

use hid_gamepad::map::Sticks;

use super::settings::write_num;
use crate::fonts::{BODY, LABEL, SMALL};
use crate::widgets::{self, theme};
use crate::{Canvas, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Back,
    Dead,
    Start,
    On,
}

pub struct Model {
    pub sticks: Sticks,
    /// The sticks as they are held.
    pub axes: [i16; 4],
    pub back_pressed: bool,
}

/// The most each slider gives, percent.
const MOST_DEAD: u8 = 50;
const MOST_START: u8 = 80;
/// The size of a drawn stick.
const RADIUS: i32 = 84;

fn row(i: i32) -> Rect {
    Rect::new(360, 116 + i * 158, 624, 146)
}

fn slider(i: i32) -> Rect {
    let r = row(i);
    Rect::new(r.x + 40, r.y + 88, r.w - 170, 44)
}

fn switch() -> Rect {
    let r = row(2);
    Rect::new(r.right() - 24 - 84, r.y + 51, 84, 44)
}

pub fn draw(c: &mut Canvas<'_>, m: &Model) {
    widgets::top_bar(c, "Sticks", "Kept for this kind of controller", m.back_pressed);
    widgets::card(c, Rect::new(40, 116, 304, 462));
    let games = m.sticks.tune(m.axes);
    let ([lx, ly, rx, ry], [gx, gy, hx, hy]) = (m.axes, games);
    for (cy, name, held, game) in [(222, "Left", (lx, ly), (gx, gy)), (440, "Right", (rx, ry), (hx, hy))] {
        let cx = 192;
        c.circle(cx, cy, RADIUS, theme::BG_BOTTOM, 255);
        c.circle(cx, cy, RADIUS * i32::from(m.sticks.dead) / 100, theme::LINE, 255);
        c.ring(cx, cy, RADIUS, 2, theme::LINE);
        let at = |(x, y): (i16, i16)| (cx + i32::from(x) * RADIUS / 32768, cy + i32::from(y) * RADIUS / 32768);
        let (x, y) = at(held);
        c.ring(x, y, 11, 2, theme::MUTED);
        let (x, y) = at(game);
        c.circle(x, y, 7, theme::ACCENT, 255);
        c.text(&SMALL, 56, cy - RADIUS + 8, theme::MUTED, name);
    }
    let rows = [
        ("Ignore the middle", "More, if something moves by itself", m.sticks.dead, MOST_DEAD),
        ("Start at", "More, until a light push does something", m.sticks.start, MOST_START),
    ];
    for (i, (name, hint, value, most)) in (0..).zip(rows) {
        let r = row(i);
        widgets::card(c, r);
        c.text(&BODY, r.x + 24, r.y + 40, theme::TEXT, name);
        c.text(&SMALL, r.x + 24, r.y + 68, theme::MUTED, hint);
        widgets::slider(c, slider(i), f32::from(value) / f32::from(most));
        let mut buf = *b"   %";
        let end = write_num(&mut buf, u32::from(value), 0);
        if let Some(percent) = buf.get_mut(end) {
            *percent = b'%';
        }
        let label = core::str::from_utf8(buf.get(..=end).unwrap_or(&[])).unwrap_or("");
        c.text(&LABEL, slider(i).right() + 34, slider(i).y + 30, theme::TEXT, label);
    }
    let r = row(2);
    widgets::card(c, r);
    c.text(&BODY, r.x + 24, r.y + 54, theme::TEXT, "Sticks in PS1 games");
    c.text(&SMALL, r.x + 24, r.y + 84, theme::MUTED, "Off for games where the D-pad");
    c.text(&SMALL, r.x + 24, r.y + 110, theme::MUTED, "stops working; the left stick acts as one");
    widgets::toggle(c, switch(), m.sticks.on);
}

pub fn target(x: i32, y: i32) -> Option<Target> {
    [(Target::Back, widgets::BACK), (Target::Dead, row(0)), (Target::Start, row(1)), (Target::On, row(2))]
        .into_iter()
        .find(|(_, r)| r.contains(x, y))
        .map(|(t, _)| t)
}

/// `sticks` with the slider `t` under a finger at `x`.
pub fn slide(t: Target, x: i32, sticks: Sticks) -> Sticks {
    let percent = |i: i32, most: u8| (widgets::slider_value(slider(i), x) * f32::from(most) + 0.5) as u8;
    match t {
        Target::Dead => Sticks { dead: percent(0, MOST_DEAD), ..sticks },
        Target::Start => Sticks { start: percent(1, MOST_START), ..sticks },
        _ => sticks,
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    #[test]
    fn snapshot() {
        let m = Model { sticks: Sticks { dead: 10, start: 35, on: true }, axes: [9000, -3000, 500, -900], back_pressed: false };
        let mut px = std::vec![0u16; 1024 * 600];
        draw(&mut Canvas::new(&mut px, 1024, 600), &m);
        crate::snapshot::save("sticks", &px, 1024, 600);
    }

    #[test]
    fn sliders_reach_their_ends() {
        let s = Sticks::default();
        let (dead, start) = (slider(0), slider(1));
        assert_eq!(target(dead.x, dead.center().1), Some(Target::Dead));
        assert_eq!(target(start.x, start.center().1), Some(Target::Start));
        assert_eq!(slide(Target::Dead, 0, s).dead, 0);
        assert_eq!(slide(Target::Dead, 1023, s).dead, MOST_DEAD);
        assert_eq!(slide(Target::Start, 1023, s).start, MOST_START);
    }
}
