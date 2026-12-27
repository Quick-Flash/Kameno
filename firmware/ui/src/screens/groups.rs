/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Sorting things into groups: game groups, playlists, recipe tags and
//! albums. One screen for all: choose a group, name a new one, and tick
//! what belongs in it (or, for a photo, the albums it is in). Photos are
//! looked through here too, the albums beside them.

use super::recipes::edit;
use super::shelf::{self, Look, Row, Tile};
use crate::focus::Stop;
use crate::fonts::{BODY, SMALL, TITLE};
use crate::widgets::{self, Kind, theme};
use crate::{Canvas, Rect};

/// Longest name typed: with its extension it still fits the 32 bytes the
/// frame keeps of a list file's name, and a recipe's tag.
pub const NAME_MAX: usize = 24;

/// The name being typed.
#[derive(Clone, Copy)]
pub struct Name {
    bytes: [u8; NAME_MAX],
    len: usize,
    shift: bool,
}

impl Name {
    pub const NEW: Self = Self { bytes: [0; NAME_MAX], len: 0, shift: true };

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.bytes.get(..self.len).unwrap_or(&[])).unwrap_or("").trim()
    }

    pub fn key(&mut self, key: edit::Target) {
        match key {
            edit::Target::Key(k) => {
                if let Some(slot) = self.bytes.get_mut(self.len) {
                    *slot = if self.shift { k.to_ascii_uppercase() } else { k };
                    self.len += 1;
                    self.shift = false;
                }
            }
            edit::Target::Shift => self.shift = !self.shift,
            edit::Target::Backspace => {
                self.len = self.len.saturating_sub(1);
                self.shift = self.len == 0;
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// The groups: a tap opens one.
    Choose,
    /// The groups on the left, and pictures of what is in the one picked.
    Browse,
    /// Things with ticks: a tap puts one in or takes it out.
    Tick,
    /// Typing a new group's name.
    Name,
}

/// What the screen shows. `names` are the tiles on this page of the list.
pub struct Model<'a> {
    pub page: Page,
    pub title: &'a str,
    pub subtitle: &'a str,
    pub names: &'a [&'a str],
    /// Under each name.
    pub notes: &'a [&'a str],
    /// The tiles ticked, or the group shown now, a bit each.
    pub on: u16,
    /// The tiles with a button to change the group, a bit each.
    pub change: u16,
    /// The tiles have pictures ([`shelf::THUMB`]), those loaded; `None`:
    /// names alone.
    pub pictures: Option<&'a [Option<&'a [u16]>]>,
    /// On the left of [`Page::Browse`]: its rows (the last makes a new
    /// group), the one picked, and the first shown.
    pub rows: &'a [&'a str],
    pub picked: usize,
    pub row: usize,
    pub total: usize,
    pub scroll: usize,
    /// [`Page::Browse`]: the group picked can be shown on the frame, and
    /// changed.
    pub show: bool,
    pub changes: bool,
    /// The button that makes a new group ("New playlist"); empty: none.
    pub new: &'a str,
    /// The group ticked for can be deleted.
    pub delete: bool,
    pub typed: &'a Name,
    /// Asking whether to delete: the question, and what stays.
    pub ask: Option<(&'a str, &'a str)>,
    /// Shown when there is nothing to list.
    pub empty: &'a str,
    pub pressed: Option<Target>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Back,
    /// A tile on this page.
    Item(usize),
    /// The button on that tile.
    Change(usize),
    /// On the left.
    Row(Row),
    /// The group picked: show it, or choose what is in it.
    Show,
    ChangePicked,
    Up,
    Down,
    New,
    Delete,
    Done,
    /// The answers to "Delete it?".
    Keep,
    Sure,
    Key(edit::Target),
}

/// Most tiles on a page.
pub const PAGE: usize = 10;

/// How the tiles lie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tiles {
    /// Names, 2 columns x 5 rows.
    Names,
    /// Pictures, so many columns ([`shelf`]).
    Pictures(usize),
}

impl Tiles {
    pub fn of(page: Page, pictures: bool) -> Self {
        match (pictures, page) {
            (false, _) => Tiles::Names,
            (true, Page::Browse) => Tiles::Pictures(shelf::BESIDE),
            (true, _) => Tiles::Pictures(shelf::ALONE),
        }
    }

    /// Tiles per page.
    pub fn page(self) -> usize {
        match self {
            Tiles::Names => PAGE,
            Tiles::Pictures(columns) => columns * shelf::LINES,
        }
    }

    fn at(self, i: usize) -> Rect {
        match self {
            Tiles::Names => tile(i),
            Tiles::Pictures(columns) => shelf::tile(i, columns),
        }
    }

    /// The first tile of the last page (a whole row, so columns stay).
    fn last(self, total: usize) -> usize {
        match self {
            Tiles::Names => total.saturating_sub(PAGE).next_multiple_of(2),
            Tiles::Pictures(columns) => shelf::last_tile(total, columns),
        }
    }

    /// The first tile a page further down or up.
    pub fn paged(self, total: usize, scroll: usize, down: bool) -> usize {
        if down { (scroll + self.page()).min(self.last(total)) } else { scroll.saturating_sub(self.page()) }
    }

    /// The first tile shown once a drag that started at `start` on the
    /// tiles has moved `dy` from where they were at `anchor`; `None` when
    /// it started elsewhere.
    pub fn dragged(self, total: usize, anchor: usize, start: (i32, i32), dy: i32) -> Option<usize> {
        match self {
            Tiles::Names => GRID.contains(start.0, start.1).then(|| crate::touch::scrolled(anchor, dy, TILE_H + GAP, 2, self.last(total))),
            Tiles::Pictures(columns) => shelf::tiles_dragged(total, columns, anchor, start, dy),
        }
    }
}

const GRID: Rect = Rect::new(40, 112, 848, 468);
const TILE_H: i32 = 84;
const GAP: i32 = 12;
const CHANGE_W: i32 = 72;
const DONE: Rect = Rect::new(844, 30, 140, 60);
const NEW: Rect = Rect::new(764, 30, 220, 60);
/// Left of Done.
const BESIDE: Rect = Rect::new(624, 30, 204, 60);
const FIELD: Rect = Rect::new(40, 130, 944, 72);

fn tile(i: usize) -> Rect {
    let w = (GRID.w - GAP) / 2;
    Rect::new(GRID.x + (i % 2) as i32 * (w + GAP), GRID.y + (i / 2) as i32 * (TILE_H + GAP), w, TILE_H)
}

fn change(i: usize) -> Rect {
    let r = tile(i);
    Rect::new(r.right() - CHANGE_W, r.y, CHANGE_W, r.h)
}

/// The controls on screen and where they are, those on top first.
fn targets<'a>(m: &'a Model<'a>) -> impl Iterator<Item = (Target, Rect)> + 'a {
    let ask = m.ask.is_some();
    let list = !ask && m.page != Page::Name;
    let typing = !ask && m.page == Page::Name;
    let ticks = !ask && m.page == Page::Tick;
    let browse = !ask && m.page == Page::Browse;
    let tiles = Tiles::of(m.page, m.pictures.is_some());
    let shown = if list { m.names.len().min(tiles.page()) } else { 0 };
    let beside = if ticks { BESIDE } else { NEW };
    [(Target::Keep, widgets::ASK_KEEP), (Target::Sure, widgets::ASK_DELETE)]
        .into_iter()
        .filter(move |_| ask)
        .chain((!ask).then_some((Target::Back, widgets::BACK)))
        .chain((ticks || typing).then_some((Target::Done, DONE)))
        .chain((browse && m.show).then_some((Target::Show, DONE)))
        .chain((browse && m.changes).then_some((Target::ChangePicked, BESIDE)))
        .chain(shelf::rows(m.rows.len(), m.row).filter(move |_| browse).map(|(t, r)| (Target::Row(t), r)))
        .chain((list && !m.new.is_empty()).then_some((Target::New, beside)))
        .chain((ticks && m.delete).then_some((Target::Delete, BESIDE)))
        .chain((0..shown).filter(|&i| m.change & 1 << i != 0).map(|i| (Target::Change(i), change(i))))
        .chain((0..shown).map(move |i| (Target::Item(i), tiles.at(i))))
        .chain((list && m.scroll > 0).then_some((Target::Up, shelf::UP)))
        .chain((list && m.scroll + tiles.page() < m.total).then_some((Target::Down, shelf::DOWN)))
        .chain(edit::keys().filter(move |_| typing).map(|(k, r)| (Target::Key(k), r)))
}

pub fn draw(c: &mut Canvas<'_>, m: &Model<'_>) {
    widgets::top_bar(c, "", m.subtitle, m.pressed == Some(Target::Back));
    let room = match m.page {
        Page::Tick if m.delete || !m.new.is_empty() => BESIDE.x,
        Page::Choose if !m.new.is_empty() => NEW.x,
        Page::Browse if m.changes => BESIDE.x,
        _ => DONE.x,
    };
    c.text_fit(&TITLE, 116, 62, room - 136, theme::TEXT, m.title);
    if m.page == Page::Name {
        c.round_rect(FIELD, 14, theme::CARD, 255);
        let w = c.text(&TITLE, FIELD.x + 24, FIELD.y + 49, theme::TEXT, m.typed.as_str());
        c.fill_rect(Rect::new(FIELD.x + 27 + w, FIELD.y + 16, 3, 40), theme::ACCENT);
    } else if m.names.is_empty() {
        c.text_centered(&BODY, if m.page == Page::Browse { shelf::grid(shelf::BESIDE) } else { GRID }, theme::MUTED, m.empty);
    }
    // What lies under the question is only looked at.
    let under = Model { ask: None, ..*m };
    for (t, r) in targets(&under) {
        let down = m.pressed == Some(t);
        match t {
            Target::Item(i) => match m.pictures {
                None => draw_tile(c, m, i, down),
                Some(pictures) => {
                    let tile = Tile {
                        name: m.names.get(i).copied().unwrap_or(""),
                        note: m.notes.get(i).copied().unwrap_or(""),
                        picture: pictures.get(i).copied().flatten(),
                        on: m.on & 1 << i != 0,
                        tick: m.page == Page::Tick,
                    };
                    shelf::draw_tile(c, r, &tile, down);
                }
            },
            Target::Row(Row::At(i)) => {
                let look = match i {
                    _ if i + 1 == m.rows.len() => Look::New,
                    _ if i == m.picked => Look::On,
                    _ => Look::Plain,
                };
                if i == 1 && m.row < 1 {
                    shelf::part(c, r);
                }
                shelf::draw_row(c, r, m.rows.get(i).copied().unwrap_or(""), None, look, down);
            }
            Target::Row(t) => widgets::scroll_button(c, r, t == Row::Up, down),
            Target::Show => widgets::button(c, r, "Show it", Kind::Primary, down),
            Target::ChangePicked => widgets::button(c, r, "Change", Kind::Normal, down),
            Target::Change(_) | Target::Back | Target::Keep | Target::Sure => {}
            Target::Up | Target::Down => widgets::scroll_button(c, r, t == Target::Up, down),
            Target::New => widgets::button(c, r, m.new, if m.page == Page::Tick { Kind::Normal } else { Kind::Primary }, down),
            Target::Delete => widgets::button(c, r, "Delete it", Kind::Quiet, down),
            Target::Done => widgets::button(c, r, "Done", Kind::Primary, down),
            Target::Key(k) => edit::draw_key(c, k, r, m.typed.shift, down),
        }
    }
    if let Some((question, stays)) = m.ask {
        widgets::ask_delete(c, question, stays, m.pressed == Some(Target::Keep), m.pressed == Some(Target::Sure));
    }
    c.stops(targets(m).map(|(t, r)| match t {
        Target::Row(row) => shelf::stop(row, r),
        Target::Item(_) => Stop::item(r, 1),
        Target::Up | Target::Down => Stop::scroll(r, 1, t == Target::Up),
        _ => Stop::button(r),
    }));
}

fn draw_tile(c: &mut Canvas<'_>, m: &Model<'_>, i: usize, down: bool) {
    let r = tile(i);
    let on = m.on & 1 << i != 0;
    c.round_rect(r, 16, if down { theme::CARD_HI } else { theme::CARD }, 255);
    if on {
        c.round_outline(r, 16, 2, theme::ACCENT);
    }
    let mut x = r.x + 24;
    let mut right = r.right() - 20;
    if m.page == Page::Tick {
        widgets::tick(c, r.x + 40, r.y + r.h / 2, on);
        x = r.x + 76;
    }
    if m.change & 1 << i != 0 {
        let b = change(i);
        right = b.x;
        let (cx, cy) = b.center();
        let held = m.pressed == Some(Target::Change(i));
        c.circle(cx, cy, 24, if held { theme::ACCENT } else { theme::CARD_HI }, 255);
        for dy in [-9, 0, 9] {
            c.circle(cx, cy + dy, 3, if held { theme::ON_ACCENT } else { theme::TEXT }, 255);
        }
    }
    let note = m.notes.get(i).copied().unwrap_or("");
    let name = m.names.get(i).copied().unwrap_or("");
    let font = if BODY.width(name) <= right - x { &BODY } else { &SMALL };
    c.text_fit(font, x, if note.is_empty() { r.y + 51 } else { r.y + 38 }, right - x, theme::TEXT, name);
    c.text_fit(&SMALL, x, r.y + 65, right - x, if on { theme::ACCENT } else { theme::MUTED }, note);
}

pub fn target<'a>(m: &'a Model<'a>, x: i32, y: i32) -> Option<Target> {
    targets(m).find(|(_, r)| r.contains(x, y)).map(|(t, _)| t)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    const NAMES: [&str; 10] = [
        "Celeste", "Contra", "Dr. Mario", "Kirby's Dream Land", "Legend of Zelda: A Link to the Past & Four Swords",
        "Mario & Luigi - Superstar Saga", "Metroid Fusion", "Slime Soccer", "Super Mario Bros. 3", "Tetris",
    ];
    const NOTES: [&str; 10] = ["PICO-8", "NES", "Game Boy", "Game Boy", "GBA", "GBA", "GBA", "PICO-8", "NES", "Game Boy"];

    fn model(page: Page, typed: &Name) -> Model<'_> {
        Model {
            page,
            title: "Platformers",
            subtitle: "Tap what belongs in it",
            names: &NAMES,
            notes: &NOTES,
            on: 0b1_0010_1001,
            change: 0,
            pictures: None,
            rows: &[],
            picked: 0,
            row: 0,
            show: false,
            changes: false,
            total: 137,
            scroll: 4,
            new: "",
            delete: true,
            typed,
            ask: None,
            empty: "",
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
        let mut typed = Name::NEW;
        shot("groups-tick", &model(Page::Tick, &typed));
        let choose = Model {
            title: "Playlists",
            subtitle: "Tap one to play it",
            names: &["Music", "Christmas", "Evening", "Dinner with friends"],
            notes: &["", "", "Playing", ""],
            on: 0b100,
            change: 0b1100,
            total: 4,
            scroll: 0,
            new: "New playlist",
            delete: false,
            ..model(Page::Choose, &typed)
        };
        shot("groups-choose", &choose);
        shot("groups-ask", &Model { ask: Some(("Delete the group Platformers?", "Only the group goes. Its games stay.")), ..model(Page::Tick, &typed) });
        let thumb: std::vec::Vec<u16> = (0..shelf::THUMB.0 * shelf::THUMB.1).map(|i| crate::rgb((i % 188) as u8, (i / 188) as u8, 90)).collect();
        let pictures = [Some(&thumb[..]), None, Some(&thumb[..]), Some(&thumb[..]), Some(&thumb[..]), Some(&thumb[..]), None, Some(&thumb[..])];
        let browse = Model {
            title: "Nature",
            subtitle: "Tap a photo to show it",
            names: &["Godafoss", "Forest stream", "Madeira Laurel Forest", "Ocean", "IMG 20260704 184501", "Lake"],
            notes: &["", "Video", "", "Video", "", ""],
            on: 0b100,
            pictures: Some(&pictures),
            rows: &["All photos", "Cosy", "Nature", "Temples", "+ New album"],
            picked: 2,
            show: true,
            changes: true,
            delete: false,
            total: 20,
            scroll: 0,
            ..model(Page::Browse, &typed)
        };
        shot("groups-browse", &browse);
        shot("groups-tick-photos", &Model { page: Page::Tick, notes: &[], names: &NAMES[..8], on: 0b1001, delete: true, ..browse });
        for k in b"road trip" {
            typed.key(edit::Target::Key(*k));
        }
        assert_eq!(typed.as_str(), "Road trip");
        shot("groups-name", &Model { title: "New playlist", subtitle: "Type a name, then Done", names: &[], total: 0, scroll: 0, delete: false, ..model(Page::Name, &typed) });
    }

    #[test]
    fn typing() {
        let mut n = Name::NEW;
        for _ in 0..40 {
            n.key(edit::Target::Key(b'a'));
        }
        assert_eq!(n.as_str().len(), NAME_MAX, "no longer than fits");
        for _ in 0..40 {
            n.key(edit::Target::Backspace);
        }
        n.key(edit::Target::Key(b' '));
        assert_eq!(n.as_str(), "", "spaces alone are no name");
    }

    #[test]
    fn taps() {
        let typed = Name::NEW;
        let m = Model { change: 0b10, ..model(Page::Choose, &typed) };
        let at = |m: &Model<'_>, r: Rect| target(m, r.center().0, r.center().1);
        assert_eq!(at(&m, change(1)), Some(Target::Change(1)), "the button is on top of its tile");
        assert_eq!(at(&m, tile(1)), Some(Target::Item(1)));
        assert_eq!(at(&m, change(0)), Some(Target::Item(0)));
        assert_eq!(at(&m, DONE), None, "nothing to finish");
        let m = model(Page::Tick, &typed);
        assert_eq!(at(&m, BESIDE), Some(Target::Delete));
        let asking = Model { ask: Some(("", "")), ..m };
        assert_eq!(at(&asking, widgets::BACK), None, "only the question can be answered");
        assert_eq!(at(&asking, widgets::ASK_DELETE), Some(Target::Sure));
        let names = Tiles::of(Page::Tick, false);
        assert_eq!(names.paged(137, 126, true), 128);
        assert_eq!(names.dragged(137, 4, tile(0).center(), -96), Some(6));
        assert_eq!(names.dragged(137, 4, DONE.center(), -96), None);
        assert_eq!(Tiles::of(Page::Tick, true).paged(20, 0, true), 8);
        let browse = Model { pictures: Some(&[]), rows: &["All", "A", "New"], show: true, ..model(Page::Browse, &typed) };
        assert_eq!(at(&browse, DONE), Some(Target::Show));
        assert_eq!(at(&browse, BESIDE), None, "a folder is not changed");
        assert_eq!(target(&browse, 100, 180), Some(Target::Row(Row::At(1))));
        assert_eq!(at(&browse, shelf::tile(5, shelf::BESIDE)), Some(Target::Item(5)));
    }
}
