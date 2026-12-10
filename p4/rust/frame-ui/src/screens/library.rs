/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The game library: NES, Game Boy, GBA and PICO-8 games as tiles, two
//! columns.

use crate::fonts::{BODY, LABEL, SMALL};
use crate::widgets::{self, Kind, theme};
use crate::{Canvas, Rect, rgb};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Nes,
    GameBoy,
    Gba,
    Pico8,
}

/// What the screen shows. `names` are the visible games in the current tab.
pub struct Model<'a> {
    pub tab: Tab,
    pub names: &'a [&'a str],
    pub total: usize,
    /// First game shown.
    pub scroll: usize,
    /// Absolute index of the running game in this tab, if listed.
    pub running: Option<usize>,
    pub can_resume: bool,
    /// Shown instead of the hint line (loading, errors).
    pub message: &'a str,
    pub pressed: Option<Target>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Tab(Tab),
    Game(usize),
    Up,
    Down,
    Back,
    Resume,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Tab(Tab),
    /// Absolute game index in this tab.
    Open(usize),
    /// New first game.
    Scroll(usize),
    Back,
    Resume,
}

/// Games per page: 2 columns x 4 rows.
pub const PAGE: usize = 8;
const GRID: Rect = Rect::new(40, 128, 840, 360);
const TILE_H: i32 = 82;
const GAP: i32 = 12;
const TABS: Rect = Rect::new(424, 30, 560, 60);

fn tile(i: usize) -> Rect {
    let (col, row) = ((i % 2) as i32, (i / 2) as i32);
    let w = (GRID.w - GAP) / 2;
    Rect::new(
        GRID.x + col * (w + GAP),
        GRID.y + row * (TILE_H + GAP),
        w,
        TILE_H,
    )
}

fn rect(t: Target) -> Rect {
    match t {
        Target::Tab(Tab::Nes) => widgets::segment(TABS, 4, 0),
        Target::Tab(Tab::GameBoy) => widgets::segment(TABS, 4, 1),
        Target::Tab(Tab::Gba) => widgets::segment(TABS, 4, 2),
        Target::Tab(Tab::Pico8) => widgets::segment(TABS, 4, 3),
        Target::Game(i) => tile(i),
        Target::Up => Rect::new(904, 128, 80, 172),
        Target::Down => Rect::new(904, 316, 80, 172),
        Target::Back => Rect::new(40, 512, 200, 64),
        Target::Resume => Rect::new(704, 512, 280, 64),
    }
}

fn targets<'a>(m: &'a Model<'a>) -> impl Iterator<Item = Target> + 'a {
    let shown = m.names.len().min(PAGE);
    [
        Target::Tab(Tab::Nes),
        Target::Tab(Tab::GameBoy),
        Target::Tab(Tab::Gba),
        Target::Tab(Tab::Pico8),
        Target::Back,
    ]
    .into_iter()
    .chain((0..shown).map(Target::Game))
    .chain((m.scroll > 0).then_some(Target::Up))
    .chain((m.scroll + PAGE < m.total).then_some(Target::Down))
    .chain(m.can_resume.then_some(Target::Resume))
}

pub fn draw(c: &mut Canvas<'_>, m: &Model<'_>) {
    widgets::background(c);
    widgets::header(c, "Games", "Tap a game to play it");
    widgets::segments(
        c,
        TABS,
        &["NES", "Game Boy", "GBA", "PICO-8"],
        match m.tab {
            Tab::Nes => 0,
            Tab::GameBoy => 1,
            Tab::Gba => 2,
            Tab::Pico8 => 3,
        },
    );
    let accent = match m.tab {
        Tab::Nes => rgb(214, 64, 72),
        Tab::GameBoy => rgb(120, 92, 220),
        Tab::Gba => rgb(72, 150, 190),
        Tab::Pico8 => rgb(255, 0, 77),
    };
    for t in targets(m) {
        let pressed = m.pressed == Some(t);
        match t {
            Target::Game(i) => {
                let r = tile(i);
                let Some(name) = m.names.get(i) else { continue };
                c.round_rect(
                    r,
                    16,
                    if pressed { theme::CARD_HI } else { theme::CARD },
                    255,
                );
                // A cartridge-coloured mark with the initial.
                let mark = Rect::new(r.x + 14, r.y + 14, r.h - 28, r.h - 28);
                c.round_rect(mark, 12, accent, 255);
                let initial = name.get(..1).unwrap_or("?");
                c.text_centered(&LABEL, mark, theme::TEXT, initial);
                let playing = m.running == Some(m.scroll + i);
                c.text_fit(
                    &BODY,
                    mark.right() + 16,
                    r.y + 38,
                    r.right() - mark.right() - 34,
                    theme::TEXT,
                    name,
                );
                c.text(
                    &SMALL,
                    mark.right() + 16,
                    r.y + 64,
                    if playing { theme::ACCENT } else { theme::MUTED },
                    if playing { "Playing" } else { "Tap to play" },
                );
            }
            Target::Up | Target::Down => {
                let r = rect(t);
                c.round_rect(
                    r,
                    16,
                    if pressed { theme::CARD_HI } else { theme::CARD },
                    255,
                );
                let (cx, cy) = r.center();
                let (x, y) = (cx as f32, cy as f32);
                let tri = if t == Target::Up {
                    [(x, y - 12.0), (x - 14.0, y + 8.0), (x + 14.0, y + 8.0)]
                } else {
                    [(x, y + 12.0), (x - 14.0, y - 8.0), (x + 14.0, y - 8.0)]
                };
                c.triangle(tri, theme::TEXT);
            }
            Target::Back => widgets::button(c, rect(t), "Back", Kind::Quiet, pressed),
            Target::Resume => widgets::button(c, rect(t), "Resume game", Kind::Primary, pressed),
            Target::Tab(_) => {}
        }
    }
    let note = if !m.message.is_empty() {
        m.message
    } else if m.names.is_empty() {
        match m.tab {
            Tab::Nes => "No NES games yet: send .nes files with the Supren app.",
            Tab::GameBoy => "No Game Boy games yet: send .gb or .gbc files with the Supren app.",
            Tab::Gba => "No GBA games yet: send .gba files with the Supren app.",
            Tab::Pico8 => "No PICO-8 games yet: send .p8.png or .p8 carts with the Supren app.",
        }
    } else {
        ""
    };
    if !note.is_empty() {
        let y = if m.names.is_empty() { 300 } else { 556 };
        let x = if m.names.is_empty() {
            512 - BODY.width(note) / 2
        } else {
            260
        };
        let max_width = if m.names.is_empty() {
            944
        } else if m.can_resume {
            424
        } else {
            724
        };
        c.text_fit(
            &BODY,
            x.max(40),
            y,
            max_width,
            if m.message.is_empty() {
                theme::MUTED
            } else {
                theme::TEXT
            },
            note,
        );
    }
}

pub fn target<'a>(m: &'a Model<'a>, x: i32, y: i32) -> Option<Target> {
    targets(m).find(|&t| rect(t).contains(x, y))
}

pub fn hit(m: &Model<'_>, x: i32, y: i32) -> Option<Action> {
    Some(match target(m, x, y)? {
        Target::Tab(t) => Action::Tab(t),
        Target::Game(i) => Action::Open(m.scroll + i),
        Target::Up => Action::Scroll(m.scroll.saturating_sub(PAGE)),
        Target::Down => Action::Scroll(m.scroll + PAGE),
        Target::Back => Action::Back,
        Target::Resume => Action::Resume,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 10] = [
        "Super Mario Bros. 3 (USA)",
        "Pokemon Crystal Version",
        "Tetris",
        "The Legend of Zelda - Link's Awakening DX",
        "Kirby's Dream Land",
        "Metroid II",
        "Mega Man 2",
        "Castlevania",
        "Duck Tales",
        "Contra",
    ];

    #[test]
    fn snapshot() {
        let mut px = [0u16; 1024 * 600];
        let m = Model {
            tab: Tab::Nes,
            names: &NAMES[..PAGE],
            total: NAMES.len(),
            scroll: 0,
            running: Some(0),
            can_resume: true,
            message: "",
            pressed: Some(Target::Game(1)),
        };
        draw(&mut Canvas::new(&mut px, 1024, 600), &m);
        crate::snapshot::save("library", &px, 1024, 600);
        let empty = Model {
            tab: Tab::GameBoy,
            names: &[],
            total: 0,
            scroll: 0,
            running: None,
            can_resume: false,
            message: "",
            pressed: None,
        };
        draw(&mut Canvas::new(&mut px, 1024, 600), &empty);
        crate::snapshot::save("library-empty", &px, 1024, 600);
    }

    #[test]
    fn taps() {
        let m = Model {
            tab: Tab::Nes,
            names: &NAMES[..PAGE],
            total: NAMES.len(),
            scroll: 0,
            running: None,
            can_resume: false,
            message: "",
            pressed: None,
        };
        let (x, y) = tile(3).center();
        assert_eq!(hit(&m, x, y), Some(Action::Open(3)));
        let (x, y) = rect(Target::Down).center();
        assert_eq!(hit(&m, x, y), Some(Action::Scroll(8)));
        let (x, y) = rect(Target::Resume).center();
        assert_eq!(hit(&m, x, y), None, "nothing running");
        let page2 = Model {
            names: &NAMES[8..],
            scroll: 8,
            ..m
        };
        let (x, y) = tile(2).center();
        assert_eq!(hit(&page2, x, y), None, "only 2 games on page 2");
    }
}
