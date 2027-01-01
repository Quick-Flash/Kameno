/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The menu of a running game, which waits meanwhile: the settings that
//! matter for it, and the ways out.

use crate::fonts::{LABEL, TITLE};
use crate::focus::Stop;
use crate::widgets::{self, Kind, theme};
use crate::{Canvas, Color, Rect, rgb};

/// The colours of games made for the first Game Boy, light to dark: the
/// green of its screen, gray, brown, blue.
pub const PALETTES: [[Color; 4]; 4] = [
    [0x9772, 0x6E2C, 0x3446, 0x0A04],
    [rgb(255, 255, 255), rgb(170, 170, 170), rgb(85, 85, 85), rgb(0, 0, 0)],
    [rgb(255, 232, 188), rgb(222, 160, 88), rgb(140, 82, 38), rgb(44, 24, 14)],
    [rgb(226, 240, 255), rgb(132, 176, 232), rgb(56, 88, 168), rgb(14, 20, 56)],
];

/// What the screen shows.
#[derive(Clone, Copy)]
pub struct Model<'a> {
    pub game: &'a str,
    /// Percent.
    pub brightness: u8,
    pub volume: u8,
    /// The one of [`PALETTES`] in use, for a game that takes one.
    pub palette: Option<u8>,
    /// GBA games: the picture between the controls (smaller) instead of
    /// under them.
    pub gba_fit: Option<bool>,
    /// The link cable to another frame, for games that have one.
    pub link: Option<Link>,
    /// A game with sticks, and a controller to tune.
    pub sticks: bool,
    /// The control under the finger.
    pub pressed: Option<Target>,
}

/// The link cable's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    Off,
    /// The frame is on no Wi-Fi network.
    NoNetwork,
    Looking,
    Linked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Back,
    Resume,
    Games,
    Home,
    Brightness,
    Volume,
    Palette(u8),
    GbaFit(bool),
    Link(bool),
    Sticks,
}

const ROW_H: i32 = 88;
const RESUME: Rect = Rect::new(40, 500, 400, 72);
const GAMES: Rect = Rect::new(460, 500, 252, 72);
const HOME: Rect = Rect::new(732, 500, 252, 72);

fn row(i: i32) -> Rect {
    Rect::new(40, 132 + i * ROW_H, 944, ROW_H)
}

fn slider(i: i32) -> Rect {
    let r = row(i);
    Rect::new(r.x + 340, r.y + 20, 470, ROW_H - 40)
}

/// The third row's control.
const CHOICE: Rect = choice(2);

const fn choice(i: i32) -> Rect {
    Rect::new(500, 132 + i * ROW_H + 14, 460, ROW_H - 28)
}

/// The link cable's row: the last.
fn link_row(m: &Model<'_>) -> i32 {
    if m.palette.is_some() || m.gba_fit.is_some() { 3 } else { 2 }
}

fn palette(i: usize) -> Rect {
    Rect::new(CHOICE.x + i as i32 * 118, CHOICE.y, 106, CHOICE.h)
}

fn targets(m: &Model<'_>) -> impl Iterator<Item = (Target, Rect)> + use<> {
    let (palettes, fit) = (m.palette.is_some(), m.gba_fit.is_some());
    let link = m.link.map(|_| choice(link_row(m)));
    let sticks = m.sticks.then_some((Target::Sticks, CHOICE));
    [
        (Target::Back, widgets::BACK),
        (Target::Resume, RESUME),
        (Target::Games, GAMES),
        (Target::Home, HOME),
        (Target::Brightness, slider(0)),
        (Target::Volume, slider(1)),
    ]
    .into_iter()
    .chain((0..PALETTES.len()).filter(move |_| palettes).map(|i| (Target::Palette(i as u8), palette(i))))
    .chain([false, true].into_iter().filter(move |_| fit).map(|on| (Target::GbaFit(on), widgets::segment(CHOICE, 2, i32::from(on)))))
    .chain(sticks)
    .chain(link.into_iter().flat_map(|r| [false, true].map(|on| (Target::Link(on), widgets::segment(r, 2, i32::from(on))))))
}

pub fn draw(c: &mut Canvas<'_>, m: &Model<'_>) {
    widgets::top_bar(c, "", "The game waits", m.pressed == Some(Target::Back));
    c.text_fit(&TITLE, 116, 62, 868, theme::TEXT, m.game);
    let rows = link_row(m) + i32::from(m.link.is_some() || m.sticks);
    widgets::card(c, Rect::new(row(0).x, row(0).y, row(0).w, rows * ROW_H));
    for i in 1..rows {
        c.fill_rect(Rect::new(row(i).x + 24, row(i).y, row(i).w - 48, 1), theme::LINE);
    }
    for (i, name, value) in [(0, "Brightness", m.brightness), (1, "Volume", m.volume)] {
        widgets::setting_label(c, row(i), name, "");
        widgets::slider(c, slider(i), f32::from(value) / 100.0);
        let mut buf = [0u8; 12];
        let s = if value == 0 { "Off" } else { super::scores::number(&mut buf, i32::from(value), false) };
        let w = c.text(&LABEL, slider(i).right() + 34, row(i).y + 58, theme::TEXT, s);
        if value > 0 {
            c.text(&LABEL, slider(i).right() + 34 + w, row(i).y + 58, theme::TEXT, "%");
        }
    }
    if let Some(on) = m.palette {
        widgets::setting_label(c, row(2), "Colors", "Of games in black and white");
        for (i, colors) in PALETTES.iter().enumerate() {
            let r = palette(i);
            c.round_rect(r, 14, if on == i as u8 { theme::ACCENT } else { theme::LINE }, 255);
            let inner = r.inset(if on == i as u8 { 5 } else { 2 });
            for (k, &color) in colors.iter().enumerate() {
                let part = widgets::segment(Rect::new(inner.x + 8, inner.y + 8, inner.w - 16, inner.h - 16), 4, k as i32);
                c.fill_rect(part, color);
            }
        }
    }
    if let Some(fit) = m.gba_fit {
        widgets::setting_label(c, row(2), "Picture", "Under the controls, or between");
        widgets::segments(c, CHOICE, &["Large", "Fit"], usize::from(fit));
    }
    if m.sticks {
        widgets::setting_label(c, row(2), "Sticks", "When a light push does nothing");
        widgets::button(c, CHOICE, "Tune", Kind::Normal, m.pressed == Some(Target::Sticks));
    }
    if let Some(link) = m.link {
        let i = link_row(m);
        widgets::setting_label(c, row(i), "Link cable", match link {
            Link::Off => "To a game on another frame",
            Link::NoNetwork => "Needs a USB cable or the same Wi-Fi",
            Link::Looking => "Looking for the other frame...",
            Link::Linked => "Linked to the other frame",
        });
        widgets::segments(c, choice(i), &["Off", "On"], usize::from(link != Link::Off));
    }
    for (r, t, label, kind) in [
        (RESUME, Target::Resume, "Resume", Kind::Primary),
        (GAMES, Target::Games, "Games", Kind::Normal),
        (HOME, Target::Home, "Home", Kind::Normal),
    ] {
        widgets::button(c, r, label, kind, m.pressed == Some(t));
    }
    let (brightness, volume) = (m.brightness, m.volume);
    c.stops(targets(m).map(|(t, r)| match t {
        Target::Brightness => Stop::slider(r, brightness),
        Target::Volume => Stop::slider(r, volume),
        _ => Stop::button(r),
    }));
}

/// The control at (x, y).
pub fn target(m: &Model<'_>, x: i32, y: i32) -> Option<Target> {
    targets(m)
        .find(|&(t, r)| {
            // Some slack at the ends of a slider.
            let slack = if matches!(t, Target::Brightness | Target::Volume) { 20 } else { 0 };
            Rect::new(r.x - slack, r.y, r.w + 2 * slack, r.h).contains(x, y)
        })
        .map(|(t, _)| t)
}

/// What a finger at `x` sets `t` to, percent; `None`: it is no slider.
pub fn slid(t: Target, x: i32) -> Option<u8> {
    let percent = |i: i32| (widgets::slider_value(slider(i), x) * 100.0 + 0.5) as u8;
    match t {
        Target::Brightness => Some(percent(0).max(5)),
        Target::Volume => Some(percent(1)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: Model<'static> = Model { game: "The Legend of Zelda", brightness: 70, volume: 25, palette: None, gba_fit: None, link: None, sticks: false, pressed: None };

    #[test]
    fn snapshot() {
        let mut px = [0u16; 1024 * 600];
        let mut save = |name: &str, m: &Model<'_>| {
            // The first control in focus.
            draw(&mut Canvas::new(&mut px, 1024, 600).with_stops(|stops| stops.nth(1).map(|s| s.rect)), m);
            crate::snapshot::save(name, &px, 1024, 600);
            crate::focus::reach::all(name, |c| draw(c, m));
        };
        save("options", &PLAIN);
        save("options-gb", &Model { palette: Some(0), link: Some(Link::Looking), ..PLAIN });
        save("options-gbc", &Model { link: Some(Link::Linked), ..PLAIN });
        save("options-ps1", &Model { sticks: true, ..PLAIN });
        save("options-gba", &Model { gba_fit: Some(false), volume: 0, ..PLAIN });
    }

    #[test]
    fn taps() {
        let gb = Model { palette: Some(0), ..PLAIN };
        let (x, y) = palette(2).center();
        assert_eq!(target(&gb, x, y), Some(Target::Palette(2)));
        assert_eq!(target(&PLAIN, x, y), None, "not for this game");
        let gba = Model { gba_fit: Some(false), ..PLAIN };
        assert_eq!(target(&gba, CHOICE.right() - 20, y), Some(Target::GbaFit(true)));
        for (m, i) in [(Model { link: Some(Link::Off), ..PLAIN }, 2), (Model { link: Some(Link::Off), ..gb }, 3)] {
            let (x, y) = widgets::segment(choice(i), 2, 1).center();
            assert_eq!(target(&m, x, y), Some(Target::Link(true)));
        }
        let (x, y) = CHOICE.center();
        assert_eq!(target(&Model { sticks: true, ..PLAIN }, x, y), Some(Target::Sticks));
        let r = slider(0);
        assert_eq!(target(&PLAIN, r.x - 10, r.y + 5), Some(Target::Brightness));
        assert_eq!(slid(Target::Brightness, 0), Some(5), "never dark");
        assert_eq!(slid(Target::Volume, r.right()), Some(100));
        assert_eq!(slid(Target::Resume, 500), None);
    }
}
