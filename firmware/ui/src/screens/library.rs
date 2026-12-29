/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The game library: on the left all games, each console's and the groups;
//! on the right the games of the one picked, two columns.

use crate::focus::Stop;
use crate::fonts::{BODY, SMALL, TITLE};
use crate::widgets::{self, Kind, theme};
use crate::{Canvas, Color, Rect, rgb};
use super::shelf::{self, Look, Row};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tab {
    Nes,
    GameBoy,
    Gba,
    Pico8,
    Snes,
    #[cfg(feature = "ps1")]
    Ps1,
}

#[cfg(not(feature = "ps1"))]
pub const TABS: [Tab; 5] = [Tab::Nes, Tab::GameBoy, Tab::Gba, Tab::Pico8, Tab::Snes];
#[cfg(feature = "ps1")]
pub const TABS: [Tab; 6] = [
    Tab::Nes,
    Tab::GameBoy,
    Tab::Gba,
    Tab::Pico8,
    Tab::Snes,
    Tab::Ps1,
];

impl Tab {
    pub fn name(self) -> &'static str {
        match self {
            Tab::Nes => "NES",
            Tab::GameBoy => "Game Boy",
            Tab::Gba => "GBA",
            Tab::Pico8 => "PICO-8",
            Tab::Snes => "SNES",
            #[cfg(feature = "ps1")]
            Tab::Ps1 => "PS1",
        }
    }

    /// Its games' mark: what is on it, and its colour.
    fn mark(self) -> (&'static str, Color) {
        match self {
            Tab::Nes => ("NES", rgb(178, 52, 60)),
            Tab::GameBoy => ("GB", rgb(104, 78, 196)),
            Tab::Gba => ("GBA", rgb(46, 116, 156)),
            Tab::Pico8 => ("P8", rgb(206, 24, 84)),
            Tab::Snes => ("SNES", rgb(92, 92, 150)),
            #[cfg(feature = "ps1")]
            Tab::Ps1 => ("PS1", rgb(96, 98, 108)),
        }
    }
}

/// The games listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    All,
    Console(Tab),
    /// Group `i`.
    Group(usize),
}

/// What the screen shows. `names` are the games on this page of the list.
pub struct Model<'a> {
    pub list: List,
    pub groups: &'a [&'a str],
    /// How many games there are in all, and of each console.
    pub all: usize,
    pub counts: [usize; TABS.len()],
    /// First row shown on the left.
    pub row: usize,
    pub names: &'a [&'a str],
    /// What each of `names` runs on.
    pub systems: &'a [Tab],
    pub total: usize,
    /// First game shown.
    pub scroll: usize,
    /// The running game's place in this list, if in it.
    pub running: Option<usize>,
    pub can_resume: bool,
    /// Shown under the title (loading, errors).
    pub message: &'a str,
    pub pressed: Option<Target>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// On the left.
    Row(Row),
    Game(usize),
    Up,
    Down,
    Back,
    Resume,
    Change,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Show(List),
    /// A game, by its place in the list.
    Open(usize),
    /// New first game.
    Scroll(usize),
    /// New first row on the left.
    Rows(usize),
    Back,
    Resume,
    /// Choose the games of the group shown.
    Change,
    NewGroup,
}

/// Games per page: 2 columns x 5 rows.
pub const PAGE: usize = 10;
const GRID: Rect = Rect::new(256, 112, 636, 468);
const TILE_H: i32 = 84;
const GAP: i32 = 12;
const CHANGE: Rect = Rect::new(844, 30, 140, 60);
const RESUME: Rect = Rect::new(644, 30, 184, 60);

fn tile(i: usize) -> Rect {
    let w = (GRID.w - GAP) / 2;
    Rect::new(GRID.x + (i % 2) as i32 * (w + GAP), GRID.y + (i / 2) as i32 * (TILE_H + GAP), w, TILE_H)
}

/// Rows on the left: all games, the consoles, the groups, and "New group".
fn rows(groups: usize) -> usize {
    2 + TABS.len() + groups
}

/// The first row to show, from `row`, so that group `i` of `groups` (or the
/// end, if there are none after it) is in view.
pub fn row_for(i: usize, row: usize, groups: usize) -> usize {
    shelf::row_in_view(1 + TABS.len() + i, row, rows(groups))
}

pub fn last_row_of(groups: usize) -> usize {
    shelf::last_row(rows(groups))
}

/// What row `i` on the left lists; `None`: it makes a new group.
fn listed(i: usize, groups: usize) -> Option<List> {
    match i {
        0 => Some(List::All),
        _ => TABS.get(i - 1).map(|&t| List::Console(t)).or_else(|| Some(i - 1 - TABS.len()).filter(|&g| g < groups).map(List::Group)),
    }
}

/// The controls on screen and where they are.
fn targets<'a>(m: &'a Model<'a>) -> impl Iterator<Item = (Target, Rect)> + 'a {
    [(Target::Back, widgets::BACK)]
        .into_iter()
        .chain(shelf::rows(rows(m.groups.len()), m.row).map(|(t, r)| (Target::Row(t), r)))
        .chain((0..m.names.len().min(PAGE)).map(|i| (Target::Game(i), tile(i))))
        .chain((m.scroll > 0).then_some((Target::Up, shelf::UP)))
        .chain((m.scroll + PAGE < m.total).then_some((Target::Down, shelf::DOWN)))
        .chain(m.can_resume.then_some((Target::Resume, RESUME)))
        .chain(matches!(m.list, List::Group(_)).then_some((Target::Change, CHANGE)))
}

pub fn draw(c: &mut Canvas<'_>, m: &Model<'_>) {
    let mut buf = [0u8; 12];
    widgets::top_bar(c, "", m.message, m.pressed == Some(Target::Back));
    let title = match m.list {
        List::All => "Games",
        List::Console(t) => t.name(),
        List::Group(i) => m.groups.get(i).copied().unwrap_or(""),
    };
    let room = if m.can_resume { RESUME.x } else { CHANGE.x };
    c.text_fit(&TITLE, 116, 62, room - 136, theme::TEXT, title);
    if m.message.is_empty() {
        let w = c.text(&SMALL, 118, 92, theme::MUTED, super::scores::number(&mut buf, m.total as i32, false));
        c.text(&SMALL, 118 + w, 92, theme::MUTED, if m.total == 1 { " game" } else { " games" });
    }
    if m.names.is_empty() && m.message.is_empty() {
        let note = match m.list {
            List::Group(_) => "Nothing in it yet: tap Change.",
            List::All => "No games yet: send some with the Kameno app.",
            List::Console(Tab::Nes) => "Send .nes files with the Kameno app.",
            List::Console(Tab::GameBoy) => "Send .gb or .gbc files with the Kameno app.",
            List::Console(Tab::Gba) => "Send .gba files with the Kameno app.",
            List::Console(Tab::Pico8) => "Send .p8.png carts with the Kameno app.",
            List::Console(Tab::Snes) => "Send .sfc or .smc files with the Kameno app.",
            #[cfg(feature = "ps1")]
            List::Console(Tab::Ps1) => "Put a game's .cue and .bin files in ROMS on the card.",
        };
        c.text_centered(&BODY, GRID, theme::MUTED, note);
    }
    for (t, r) in targets(m) {
        let down = m.pressed == Some(t);
        match t {
            Target::Row(Row::At(i)) => draw_row(c, m, i, r, down),
            Target::Game(i) => draw_game(c, m, i, r, down),
            Target::Up | Target::Row(Row::Up) => widgets::scroll_button(c, r, true, down),
            Target::Down | Target::Row(Row::Down) => widgets::scroll_button(c, r, false, down),
            Target::Resume => widgets::button(c, r, "Resume", Kind::Primary, down),
            Target::Change => widgets::button(c, r, "Change", Kind::Normal, down),
            Target::Back => {}
        }
    }
    c.stops(targets(m).map(|(t, r)| match t {
        Target::Row(row) => shelf::stop(row, r),
        Target::Game(_) => Stop::item(r, 1),
        Target::Up | Target::Down => Stop::scroll(r, 1, t == Target::Up),
        _ => Stop::button(r),
    }));
}

fn draw_row(c: &mut Canvas<'_>, m: &Model<'_>, i: usize, r: Rect, down: bool) {
    let list = listed(i, m.groups.len());
    let look = match list {
        None => Look::New,
        on if on == Some(m.list) => Look::On,
        _ => Look::Plain,
    };
    // Between the consoles and the groups.
    if i == 1 + TABS.len() && i > m.row {
        shelf::part(c, r);
    }
    let (name, count) = match list {
        Some(List::All) => ("All games", Some(m.all)),
        Some(List::Console(t)) => (t.name(), Some(m.counts[t as usize])),
        Some(List::Group(g)) => (m.groups.get(g).copied().unwrap_or(""), None),
        None => ("+ New group", None),
    };
    shelf::draw_row(c, r, name, count, look, down);
}

fn draw_game(c: &mut Canvas<'_>, m: &Model<'_>, i: usize, r: Rect, down: bool) {
    let playing = m.running == Some(m.scroll + i);
    c.round_rect(r, 16, if down { theme::CARD_HI } else { theme::CARD }, 255);
    if playing {
        c.round_outline(r, 16, 2, theme::ACCENT);
    }
    let (label, color) = m.systems.get(i).copied().unwrap_or(Tab::Nes).mark();
    let mark = Rect::new(r.x + 14, r.y + 16, 52, 52);
    c.round_rect(mark, 12, color, 255);
    c.text_centered(&SMALL, mark, theme::TEXT, label);
    let (x, w) = (mark.right() + 14, r.right() - mark.right() - 28);
    let ink = if playing { theme::ACCENT } else { theme::TEXT };
    match shelf::two_lines(&BODY, m.names.get(i).copied().unwrap_or(""), w) {
        (one, "") => c.text_fit(&BODY, x, r.y + 51, w, ink, one),
        (one, two) => {
            c.text_fit(&BODY, x, r.y + 38, w, ink, one);
            c.text_fit(&BODY, x, r.y + 66, w, ink, two);
        }
    }
}

pub fn target<'a>(m: &'a Model<'a>, x: i32, y: i32) -> Option<Target> {
    targets(m).find(|(_, r)| r.contains(x, y)).map(|(t, _)| t)
}

pub fn hit(m: &Model<'_>, x: i32, y: i32) -> Option<Action> {
    Some(match target(m, x, y)? {
        Target::Row(Row::At(i)) => listed(i, m.groups.len()).map_or(Action::NewGroup, Action::Show),
        Target::Row(t) => Action::Rows(shelf::rows_paged(rows(m.groups.len()), m.row, t == Row::Down)),
        Target::Game(i) => Action::Open(m.scroll + i),
        Target::Up => Action::Scroll(m.scroll.saturating_sub(PAGE)),
        Target::Down => Action::Scroll((m.scroll + PAGE).min(last_scroll(m.total))),
        Target::Back => Action::Back,
        Target::Resume => Action::Resume,
        Target::Change => Action::Change,
    })
}

/// The first game of the last page (a whole row, so columns stay).
fn last_scroll(total: usize) -> usize {
    total.saturating_sub(PAGE).next_multiple_of(2)
}

/// Where a drag that started at `start` and has moved `dy` puts the list it
/// started on: the first game of `total` from the one at `anchor.0`, or the
/// first row on the left (with `groups` groups) from the one at `anchor.1`.
pub fn dragged(total: usize, groups: usize, anchor: (usize, usize), start: (i32, i32), dy: i32) -> Option<Action> {
    if GRID.contains(start.0, start.1) {
        Some(Action::Scroll(crate::touch::scrolled(anchor.0, dy, TILE_H + GAP, 2, last_scroll(total))))
    } else {
        shelf::rows_dragged(rows(groups), anchor.1, start, dy).map(Action::Rows)
    }
}

/// The title of a game file, at most 60 characters: without extension,
/// region and version (`_USA_`, `(V1.1)`) or a cart's revision (`-3`), and
/// with capitals.
pub fn title<'a>(file: &[u8], buf: &'a mut [u8; 64]) -> &'a str {
    let ends = |ext: &[u8]| file.len() > ext.len() && file[file.len() - ext.len()..].eq_ignore_ascii_case(ext);
    let cart = [&b".p8.png"[..], b".p8"].into_iter().find(|ext| ends(ext));
    let mut stem = match cart {
        Some(ext) => &file[..file.len() - ext.len()],
        None => file.iter().rposition(|&c| c == b'.').map_or(file, |dot| &file[..dot]),
    };
    if cart.is_some()
        && let Some(dash) = stem.iter().rposition(|&c| c == b'-').filter(|&at| at > 0)
        && stem.len() > dash + 1
        && stem[dash + 1..].iter().all(u8::is_ascii_digit)
    {
        stem = &stem[..dash];
    }
    // Uploads turn the brackets of a tag into `_`: ` _USA_`, but not the
    // `&` of `Mario _ Luigi`.
    let tag = |w: &[u8]| w[0] == b' ' && (matches!(w[1], b'(' | b'[') || w[1] == b'_' && w[2] != b' ');
    if let Some(tag) = stem.windows(3).position(tag).filter(|&at| at > 0) {
        stem = &stem[..tag];
    }
    // Other marks are `_` too: guess `'s`, `&`, and the comma of `, The`.
    let mut n = 0;
    let mut put = |c: u8| {
        if let Some(slot) = buf[..60].get_mut(n) {
            *slot = c;
            n += 1;
        }
    };
    let mut i = 0;
    while let Some(&c) = stem.get(i) {
        let rest = &stem[i..];
        let ends_word = |at: usize| rest.get(at).is_none_or(|&c| c == b' ');
        match c {
            b'_' if rest.starts_with(b"_ The") && ends_word(5) => i += 4,
            b'_' if cart.is_none() && i > 0 && rest.get(1) == Some(&b's') && ends_word(2) => put(b'\''),
            b'_' if cart.is_none() && ends_word(1) => {
                if i > 0 && stem[i - 1] == b' ' {
                    put(b'&');
                }
            }
            b'_' => put(b' '),
            c if c.is_ascii_graphic() || c == b' ' => put(c),
            _ => put(b'?'),
        }
        i += 1;
    }
    while n > 0 && buf[n - 1] == b' ' {
        n -= 1;
    }
    for (i, word) in buf[..n].split_mut(|&c| c == b' ').enumerate() {
        match &*word {
            b"rpg" => word.make_ascii_uppercase(),
            b"a" | b"an" | b"and" | b"in" | b"of" | b"on" | b"the" | b"to" if i > 0 => {}
            _ => {
                if let Some(first) = word.first_mut() {
                    first.make_ascii_uppercase();
                }
            }
        }
    }
    core::str::from_utf8(&buf[..n]).unwrap_or("?")
}

#[cfg(test)]
mod tests {
    #[test]
    fn titles_are_names() {
        for (file, title) in [
            ("soulbound_recursed-3.p8.png", "Soulbound Recursed"),
            ("celeste_classic_2-5.p8.png", "Celeste Classic 2"),
            ("puzzles_of_the_paladin.p8.png", "Puzzles of the Paladin"),
            ("king_bullet_hell_rpg.P8", "King Bullet Hell RPG"),
            ("the_x-12a.p8", "The X-12a"),
            ("2048.p8.png", "2048"),
            ("-3.p8", "-3"),
            ("Pokemon - Emerald Version _USA_ Europe_.gba", "Pokemon - Emerald Version"),
            ("Pokemon - Crystal Version _V1.1_.gbc", "Pokemon - Crystal Version"),
            ("Super Mario Bros. 3 (USA).nes", "Super Mario Bros. 3"),
            ("caf\u{e9}-2.gb", "Caf??-2"),
            ("Mario _ Luigi - Superstar Saga.gba", "Mario & Luigi - Superstar Saga"),
            ("Legend of Zelda_ The - Link_s Awakening DX.gbc", "Legend of Zelda - Link's Awakening DX"),
            ("Legend of Zelda_ The.nes", "Legend of Zelda"),
            ("Mario is Missing_.nes", "Mario Is Missing"),
            ("2 Games in One_ - Dr. Mario _ Puzzle League.gba", "2 Games in One - Dr. Mario & Puzzle League"),
            ("WarioWare_ Inc. - Mega Microgame__.gba", "WarioWare Inc. - Mega Microgame"),
            ("", ""),
        ] {
            assert_eq!(super::title(file.as_bytes(), &mut [0; 64]), title);
        }
    }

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

    fn model<'a>(names: &'a [&'a str]) -> Model<'a> {
        Model {
            list: List::All,
            groups: &["Co-op", "Mario", "Platformers", "Puzzle", "Role-playing"],
            all: 137,
            counts: core::array::from_fn(|i| [21, 34, 38, 41, 3].get(i).copied().unwrap_or(2)),
            row: 0,
            systems: &[Tab::Nes, Tab::GameBoy, Tab::Gba, Tab::Pico8],
            names,
            total: 137,
            scroll: 0,
            running: Some(0),
            can_resume: true,
            message: "",
            pressed: None,
        }
    }

    fn shot(name: &str, m: &Model<'_>) {
        let mut px = [0u16; 1024 * 600];
        draw(&mut Canvas::new(&mut px, 1024, 600), m);
        crate::snapshot::save(name, &px, 1024, 600);
        crate::focus::reach::all(name, |c| draw(c, m));
    }

    #[test]
    fn snapshots() {
        shot("library", &Model { pressed: Some(Target::Game(1)), ..model(&NAMES) });
        shot("library-group", &Model { list: List::Group(3), row: 3, total: 3, scroll: 0, running: None, ..model(&NAMES[..3]) });
        shot("library-empty", &Model { list: List::Console(Tab::GameBoy), groups: &[], total: 0, running: None, can_resume: false, ..model(&[]) });
    }

    // Rows are counted for the five tabs without `ps1`.
    #[cfg(not(feature = "ps1"))]
    #[test]
    fn drags() {
        let start = tile(3).center();
        assert_eq!(dragged(137, 5, (8, 0), start, -96), Some(Action::Scroll(10)), "a row is two games");
        assert_eq!(dragged(137, 5, (8, 0), start, -100_000), Some(Action::Scroll(128)), "the last row stays in its columns");
        assert_eq!(dragged(137, 5, (8, 0), start, 5000), Some(Action::Scroll(0)));
        assert_eq!(dragged(5, 5, (0, 0), start, -500), Some(Action::Scroll(0)), "nothing to scroll");
        assert_eq!(dragged(137, 5, (8, 0), (100, 300), -5000), Some(Action::Rows(4)));
        assert_eq!(dragged(137, 1, (8, 0), (100, 300), -5000), Some(Action::Rows(0)), "all rows fit");
        assert_eq!(dragged(137, 5, (8, 0), RESUME.center(), -94), None);
    }

    // Rows are counted for the five tabs without `ps1`.
    #[cfg(not(feature = "ps1"))]
    #[test]
    fn taps() {
        let m = model(&NAMES);
        let at = |m: &Model<'_>, t: Target| targets(m).find(|(k, _)| *k == t).and_then(|(_, r)| hit(m, r.center().0, r.center().1));
        assert_eq!(at(&m, Target::Game(3)), Some(Action::Open(3)));
        assert_eq!(at(&m, Target::Down), Some(Action::Scroll(10)));
        assert_eq!(at(&m, Target::Up), None);
        assert_eq!(at(&m, Target::Row(Row::At(0))), Some(Action::Show(List::All)));
        assert_eq!(at(&m, Target::Row(Row::At(3))), Some(Action::Show(List::Console(Tab::Gba))));
        assert_eq!(at(&m, Target::Row(Row::At(6))), Some(Action::Show(List::Group(0))));
        assert_eq!(at(&m, Target::Row(Row::At(8))), None, "the scroll buttons are there");
        assert_eq!(at(&m, Target::Row(Row::Down)), Some(Action::Rows(4)));
        assert_eq!(at(&m, Target::Change), None, "no group");
        let end = Model { row: 4, list: List::Group(4), scroll: 128, ..model(&NAMES[..9]) };
        assert_eq!(at(&end, Target::Row(Row::At(11))), Some(Action::NewGroup));
        assert_eq!(at(&end, Target::Change), Some(Action::Change));
        assert_eq!(at(&end, Target::Game(8)), Some(Action::Open(136)));
        assert_eq!(at(&end, Target::Game(9)), None, "only 9 games on the last page");
        assert_eq!(at(&end, Target::Down), None);
        assert_eq!(at(&Model { can_resume: false, ..end }, Target::Resume), None, "nothing running");
    }
}
