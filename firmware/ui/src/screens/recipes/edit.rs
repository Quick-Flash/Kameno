/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Writing a recipe on the frame: its title, notes, ingredients and steps,
//! one line at a time, typed on an on-screen keyboard.

use super::{PART_MAX, Recipe, Section, format};
use crate::fonts::{BODY, LABEL, SMALL};
use crate::widgets::{self, Kind, theme};
use crate::{Canvas, Rect};

/// Longest line kept (bytes).
pub const LINE_MAX: usize = 240;
/// Most lines (notes, ingredients, steps and names of parts together).
pub const MAX_LINES: usize = 96;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Note,
    Ingredient,
    Step,
}

const PARTS: [Part; 3] = [Part::Note, Part::Ingredient, Part::Step];

impl Part {
    /// As stored; 0 is no line.
    fn code(self) -> u8 {
        self as u8 + 1
    }

    fn heading(self) -> &'static str {
        match self {
            Part::Note => "Notes",
            Part::Ingredient => "Ingredients",
            Part::Step => "Steps",
        }
    }

    fn add(self) -> &'static str {
        match self {
            Part::Note => "+ Add a note",
            Part::Ingredient => "+ Add an ingredient",
            Part::Step => "+ Add a step",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Save,
    Delete,
    /// Row `i` of the list (counting from the top, scrolled or not).
    Row(usize),
    Up,
    Down,
    Key(u8),
    Shift,
    Backspace,
    /// Finish the line.
    Done,
    /// Delete the line.
    Remove,
    Earlier,
    Later,
}

/// A row of the list.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Row {
    Title,
    Header(Part),
    Line(usize),
    /// Add a line, to go in at this place.
    Add(Part, usize),
    /// Begin another part of the dish (a dough, a filling) there.
    AddPart(Part, usize),
}

/// The recipe being written; all-zero is valid (empty).
pub struct Draft {
    title: [u8; LINE_MAX],
    title_len: usize,
    lines: [[u8; LINE_MAX]; MAX_LINES],
    lens: [u8; MAX_LINES],
    parts: [u8; MAX_LINES],
    /// The line is the name of a part of the dish.
    names: [bool; MAX_LINES],
    count: usize,
    /// The line on the keyboard: 0 none, 1 the title, 2 + `i` line `i`.
    typing: usize,
    shift: bool,
    /// First row shown.
    scroll: usize,
    /// Where it was when a drag began.
    anchor: usize,
    /// Not saved before.
    pub new: bool,
}

const LIST_Y: i32 = 116;
const ROW_H: i32 = 52;
const ROWS: usize = 9;
const LIST_W: i32 = 840;
const UP: Rect = Rect::new(904, 116, 80, 224);
const DOWN: Rect = Rect::new(904, 352, 80, 224);
pub(super) const SAVE: Rect = Rect::new(846, 30, 138, 56);
pub(super) const DELETE: Rect = Rect::new(692, 30, 138, 56);

const FIELD: Rect = Rect::new(40, 110, 944, 60);
const REMOVE: Rect = Rect::new(40, 180, 180, 54);
const EARLIER: Rect = Rect::new(232, 180, 160, 54);
const LATER: Rect = Rect::new(404, 180, 170, 54);
const DONE: Rect = Rect::new(824, 180, 160, 54);
const KEY_W: i32 = 84;
const KEY_H: i32 = 62;
const GAP: i32 = 8;
const KEYS_X: i32 = 56;
const KEYS_W: i32 = 10 * KEY_W + 9 * GAP;
const KEYS_Y: i32 = 246;
const LETTERS: [&[u8]; 3] = [b"1234567890", b"qwertyuiop", b"asdfghjkl'"];

fn key_at(row: i32, x: i32, w: i32) -> Rect {
    Rect::new(KEYS_X + x, KEYS_Y + row * (KEY_H + GAP), w, KEY_H)
}

/// Every key and where it is.
pub(crate) fn keys() -> impl Iterator<Item = (Target, Rect)> {
    let step = KEY_W + GAP;
    let grid = LETTERS
        .into_iter()
        .enumerate()
        .flat_map(move |(row, keys)| {
            keys.iter()
                .enumerate()
                .map(move |(i, &k)| (Target::Key(k), key_at(row as i32, i as i32 * step, KEY_W)))
        });
    // Shift, seven letters, Erase.
    let wide = (KEYS_W - 7 * KEY_W - 8 * GAP) / 2;
    let row3 = core::iter::once((Target::Shift, key_at(3, 0, wide)))
        .chain(b"zxcvbnm".iter().enumerate().map(move |(i, &k)| {
            (
                Target::Key(k),
                key_at(3, wide + GAP + i as i32 * step, KEY_W),
            )
        }))
        .chain(core::iter::once((
            Target::Backspace,
            key_at(3, KEYS_W - wide, wide),
        )));
    // Three marks, the space bar, three more.
    let space = KEYS_W - 6 * KEY_W - 6 * GAP;
    let row4 = b"-/,"
        .iter()
        .enumerate()
        .map(move |(i, &k)| (Target::Key(k), key_at(4, i as i32 * step, KEY_W)))
        .chain(core::iter::once((
            Target::Key(b' '),
            key_at(4, 3 * step, space),
        )))
        .chain(b".()".iter().enumerate().map(move |(i, &k)| {
            (
                Target::Key(k),
                key_at(4, 3 * step + space + GAP + i as i32 * step, KEY_W),
            )
        }));
    grid.chain(row3).chain(row4)
}

/// `bytes` cut to at most `max`, at a character boundary.
fn cut(text: &str, max: usize) -> &str {
    let mut n = text.len().min(max);
    while !text.is_char_boundary(n) {
        n -= 1;
    }
    &text[..n]
}

impl Draft {
    /// Start a new recipe, typing its title.
    pub fn clear(&mut self) {
        (self.title_len, self.count, self.scroll) = (0, 0, 0);
        (self.typing, self.shift, self.new) = (1, true, true);
    }

    /// Start from `r` (to change it).
    pub fn load(&mut self, r: Recipe<'_>) {
        self.clear();
        self.new = false;
        self.typing = 0;
        let title = cut(r.title, LINE_MAX);
        self.title[..title.len()].copy_from_slice(title.as_bytes());
        self.title_len = title.len();
        for (part, section) in PARTS.into_iter().zip([Section::Notes, Section::Ingredients, Section::Steps]) {
            r.entries(section).for_each(|(name, l)| self.push(part, name, l));
        }
    }

    fn push(&mut self, part: Part, name: bool, line: &str) {
        let line = cut(line, LINE_MAX);
        let i = self.count;
        if let (Some(slot), Some(len), Some(p)) = (
            self.lines.get_mut(i),
            self.lens.get_mut(i),
            self.parts.get_mut(i),
        ) {
            slot[..line.len()].copy_from_slice(line.as_bytes());
            *len = line.len() as u8;
            *p = part.code();
            self.names[i] = name;
            self.count += 1;
        }
    }

    pub fn title(&self) -> &str {
        core::str::from_utf8(&self.title[..self.title_len]).unwrap_or("")
    }

    fn line(&self, i: usize) -> &str {
        let len = usize::from(self.lens.get(i).copied().unwrap_or(0));
        self.lines
            .get(i)
            .and_then(|l| core::str::from_utf8(&l[..len]).ok())
            .unwrap_or("")
    }

    fn part(&self, i: usize) -> Option<Part> {
        PARTS
            .into_iter()
            .find(|p| self.parts.get(i) == Some(&p.code()))
    }

    /// The next letter is a capital.
    #[cfg(test)]
    pub(super) fn shifted(&self) -> bool {
        self.shift
    }

    pub fn typing(&self) -> bool {
        self.typing != 0
    }

    fn rows(&self) -> impl Iterator<Item = Row> + '_ {
        core::iter::once(Row::Title).chain(PARTS.into_iter().flat_map(move |p| {
            // Lines stay in part order.
            let start = self.parts[..self.count].iter().take_while(|&&k| k < p.code()).count();
            let end = self.parts[..self.count].iter().take_while(|&&k| k <= p.code()).count();
            core::iter::once(Row::Header(p))
                .chain((start..end).flat_map(move |i| {
                    // Each part of the dish can be added to.
                    let ends = self.names[i] && i > start;
                    ends.then_some(Row::Add(p, i)).into_iter().chain(core::iter::once(Row::Line(i)))
                }))
                .chain(core::iter::once(Row::Add(p, end)))
                .chain((p != Part::Note).then_some(Row::AddPart(p, end)))
        }))
    }

    /// Put an empty line in at `at`, and type it.
    fn insert(&mut self, at: usize, part: Part, name: bool) {
        self.lines.copy_within(at..self.count, at + 1);
        self.lens.copy_within(at..self.count, at + 1);
        self.parts.copy_within(at..self.count, at + 1);
        self.names.copy_within(at..self.count, at + 1);
        self.count += 1;
        (self.lens[at], self.parts[at], self.names[at]) = (0, part.code(), name);
        (self.typing, self.shift) = (at + 2, true);
    }

    /// The recipe as a file: what [`Recipe::parse`] reads back.
    pub fn write(&self, out: &mut [u8]) -> usize {
        use core::fmt::Write;
        let mut w = super::Text { buf: out, len: 0 };
        let _ = writeln!(w, "{}", self.title());
        let mut number = 0;
        for p in PARTS {
            let mut first = true;
            for i in (0..self.count).filter(|&i| self.part(i) == Some(p)) {
                if first && p != Part::Note {
                    let _ = write!(w, "\n{}\n", p.heading());
                }
                first = false;
                let _ = match p {
                    _ if self.names[i] => writeln!(w, "{}:", cut(self.line(i), PART_MAX).trim_end()),
                    Part::Note => writeln!(w, "{}", self.line(i)),
                    Part::Ingredient => writeln!(w, "- {}", self.line(i)),
                    Part::Step => {
                        number += 1;
                        writeln!(w, "{number}. {}", self.line(i))
                    }
                };
            }
        }
        w.len
    }

    /// The bytes and length of the line on the keyboard.
    fn typed(&mut self) -> Option<(&mut [u8; LINE_MAX], usize)> {
        match self.typing {
            0 => None,
            1 => Some((&mut self.title, self.title_len)),
            n => {
                let i = n - 2;
                let len = usize::from(*self.lens.get(i)?);
                Some((self.lines.get_mut(i)?, len))
            }
        }
    }

    fn set_typed_len(&mut self, len: usize) {
        match self.typing {
            0 => {}
            1 => self.title_len = len,
            n => {
                if let Some(l) = self.lens.get_mut(n - 2) {
                    *l = len as u8;
                }
            }
        }
    }

    fn remove(&mut self, i: usize) {
        if i < self.count {
            self.lines.copy_within(i + 1..self.count, i);
            self.lens.copy_within(i + 1..self.count, i);
            self.parts.copy_within(i + 1..self.count, i);
            self.names.copy_within(i + 1..self.count, i);
            self.count -= 1;
        }
    }

    /// Swap line `i` with `j` (the same part).
    fn swap(&mut self, i: usize, j: usize) {
        if i < self.count && j < self.count && self.parts[i] == self.parts[j] {
            self.lines.swap(i, j);
            self.lens.swap(i, j);
            self.names.swap(i, j);
            self.typing = j + 2;
        }
    }

    pub fn tap(&mut self, t: Target) {
        match t {
            Target::Save | Target::Delete => {}
            Target::Row(i) => match { self.rows().nth(i) } {
                Some(Row::Title) => (self.typing, self.shift) = (1, self.title_len == 0),
                Some(Row::Line(k)) => (self.typing, self.shift) = (k + 2, self.lens[k] == 0),
                Some(Row::Add(p, at)) if self.count < MAX_LINES => self.insert(at, p, false),
                Some(Row::AddPart(p, at)) if self.count < MAX_LINES => self.insert(at, p, true),
                _ => {}
            },
            Target::Up => self.scroll = self.scroll.saturating_sub(ROWS - 1),
            Target::Down => self.scroll = (self.scroll + ROWS - 1).min(self.last_scroll()),
            Target::Key(k) => {
                let shift = core::mem::take(&mut self.shift);
                if let Some((buf, len)) = self.typed().filter(|(_, len)| *len < LINE_MAX) {
                    buf[len] = if shift { k.to_ascii_uppercase() } else { k };
                    self.set_typed_len(len + 1);
                }
            }
            Target::Shift => self.shift = !self.shift,
            Target::Backspace => {
                if let Some((buf, mut len)) = self.typed() {
                    // A whole character.
                    while len > 0 {
                        len -= 1;
                        if buf[len] & 0xC0 != 0x80 {
                            break;
                        }
                    }
                    self.shift = len == 0;
                    self.set_typed_len(len);
                }
            }
            Target::Done => {
                // An empty line is dropped.
                if self.typing >= 2 && self.lens.get(self.typing - 2) == Some(&0) {
                    self.remove(self.typing - 2);
                }
                self.typing = 0;
            }
            Target::Remove => {
                if self.typing >= 2 {
                    self.remove(self.typing - 2);
                }
                self.typing = 0;
            }
            Target::Earlier if self.typing >= 3 => self.swap(self.typing - 2, self.typing - 3),
            Target::Later if self.typing >= 2 => self.swap(self.typing - 2, self.typing - 1),
            Target::Earlier | Target::Later => {}
        }
    }

    /// The first row of the last page.
    fn last_scroll(&self) -> usize {
        self.rows().count().saturating_sub(ROWS)
    }

    /// A drag begins.
    pub(super) fn grab(&mut self) {
        self.anchor = self.scroll;
    }

    /// It started at (x, y) and has moved `dy`: on the list, it scrolls it.
    pub(super) fn drag(&mut self, x: i32, y: i32, dy: i32) {
        if self.typing == 0 && Rect::new(40, LIST_Y, LIST_W, ROWS as i32 * ROW_H).contains(x, y) {
            self.scroll = crate::touch::scrolled(self.anchor, dy, ROW_H, 1, self.last_scroll());
        }
    }

    /// The controls on screen and where they are.
    pub(super) fn targets(&self) -> impl Iterator<Item = (Target, Rect)> + '_ {
        let list = self.typing == 0;
        let rows = if list { self.rows().count() } else { 0 };
        let line = self.typing.checked_sub(2);
        let earlier = line.is_some_and(|i| i > 0 && self.parts[i - 1] == self.parts[i]);
        let later = line.is_some_and(|i| i + 1 < self.count && self.parts[i + 1] == self.parts[i]);
        let shown = self
            .rows()
            .enumerate()
            .skip(self.scroll)
            .take(if list { ROWS } else { 0 })
            .enumerate()
            .filter(|(_, (_, row))| !matches!(row, Row::Header(_)))
            .map(|(k, (i, _))| {
                (
                    Target::Row(i),
                    Rect::new(40, LIST_Y + k as i32 * ROW_H, LIST_W, ROW_H - 6),
                )
            });
        list.then_some((Target::Save, SAVE))
            .into_iter()
            .chain((list && !self.new).then_some((Target::Delete, DELETE)))
            .chain(shown)
            .chain((list && self.scroll > 0).then_some((Target::Up, UP)))
            .chain((list && self.scroll + ROWS < rows).then_some((Target::Down, DOWN)))
            .chain(line.is_some().then_some((Target::Remove, REMOVE)))
            .chain(earlier.then_some((Target::Earlier, EARLIER)))
            .chain(later.then_some((Target::Later, LATER)))
            .chain((!list).then_some((Target::Done, DONE)))
            .chain(keys().filter(move |_| !list))
    }

    pub(super) fn draw(
        &self,
        c: &mut Canvas<'_>,
        pressed: Option<Target>,
        back: bool,
        delete_armed: bool,
    ) {
        if self.typing == 0 {
            self.draw_list(c, pressed, back, delete_armed);
        } else {
            self.draw_keyboard(c, pressed, back);
        }
    }

    fn draw_list(
        &self,
        c: &mut Canvas<'_>,
        pressed: Option<Target>,
        back: bool,
        delete_armed: bool,
    ) {
        let title = if self.new {
            "New recipe"
        } else {
            "Change recipe"
        };
        widgets::top_bar(c, title, "Tap a line to change it", back);
        let mut number = 0;
        for (i, row) in self.rows().enumerate() {
            if matches!(row, Row::Line(k) if self.part(k) == Some(Part::Step) && !self.names[k]) {
                number += 1;
            }
            let Some(k) = i.checked_sub(self.scroll).filter(|&k| k < ROWS) else {
                continue;
            };
            let r = Rect::new(40, LIST_Y + k as i32 * ROW_H, LIST_W, ROW_H - 6);
            let base = r.y + 32;
            let down = pressed == Some(Target::Row(i));
            match row {
                Row::Header(p) => {
                    c.text(&LABEL, r.x + 4, base + 6, theme::ACCENT, p.heading());
                }
                Row::Title => {
                    c.round_rect(r, 12, if down { theme::CARD_HI } else { theme::CARD }, 255);
                    c.text(&SMALL, r.x + 16, base, theme::MUTED, "Title");
                    let shown = if self.title_len == 0 {
                        "Tap to name it"
                    } else {
                        self.title()
                    };
                    c.text_fit(&LABEL, r.x + 90, base + 2, r.w - 106, theme::TEXT, shown);
                }
                Row::Line(k) => {
                    c.round_rect(r, 12, if down { theme::CARD_HI } else { theme::CARD }, 255);
                    if self.names[k] {
                        c.text_fit(&BODY, r.x + 16, base, r.w - 32, theme::ACCENT, self.line(k));
                        continue;
                    }
                    let mut buf = [0; 8];
                    let mark = match self.part(k) {
                        Some(Part::Step) => format(&mut buf, format_args!("{number}.")),
                        Some(Part::Ingredient) => "-",
                        _ => "",
                    };
                    c.text(&BODY, r.x + 16, base, theme::MUTED, mark);
                    c.text_fit(&BODY, r.x + 56, base, r.w - 72, theme::TEXT, self.line(k));
                }
                Row::Add(p, _) | Row::AddPart(p, _) => {
                    if down {
                        c.round_rect(r, 12, theme::CARD_HI, 255);
                    }
                    let full = self.count >= MAX_LINES;
                    c.text(
                        &BODY,
                        r.x + 16,
                        base,
                        if full { theme::MUTED } else { theme::ACCENT },
                        if matches!(row, Row::AddPart(..)) { "+ Add a part (dough, filling, sauce)" } else { p.add() },
                    );
                }
            }
        }
        for (t, r) in self.targets() {
            let down = pressed == Some(t);
            match t {
                Target::Save => widgets::button(c, r, "Save", Kind::Primary, down),
                Target::Delete => {
                    let (label, kind) = if delete_armed {
                        ("Sure?", Kind::Primary)
                    } else {
                        ("Delete", Kind::Quiet)
                    };
                    widgets::button(c, r, label, kind, down);
                }
                Target::Up => widgets::scroll_button(c, r, true, down),
                Target::Down => widgets::scroll_button(c, r, false, down),
                _ => {}
            }
        }
    }

    fn draw_keyboard(&self, c: &mut Canvas<'_>, pressed: Option<Target>, back: bool) {
        let line = self.typing.checked_sub(2);
        let mut buf = [0; 24];
        let name = match line.and_then(|i| self.part(i)) {
            None => "Title",
            _ if line.is_some_and(|i| self.names[i]) => "Name of the part",
            Some(Part::Note) => "Note",
            Some(Part::Ingredient) => "Ingredient",
            Some(Part::Step) => {
                let i = line.unwrap_or(0);
                let n = (0..=i)
                    .filter(|&k| self.part(k) == Some(Part::Step) && !self.names[k])
                    .count();
                format(&mut buf, format_args!("Step {n}"))
            }
        };
        widgets::top_bar(c, name, "Type it, then Done", back);
        c.round_rect(FIELD, 14, theme::CARD, 255);
        let text = match line {
            None => self.title(),
            Some(i) => self.line(i),
        };
        // The end of the line, where the typing goes.
        let room = FIELD.w - 48;
        let start = text
            .char_indices()
            .map(|(i, _)| i)
            .find(|&i| BODY.width(&text[i..]) <= room)
            .unwrap_or(text.len());
        let x = FIELD.x + 20;
        let w = c.text(&BODY, x, FIELD.y + 40, theme::TEXT, &text[start..]);
        c.fill_rect(Rect::new(x + w + 2, FIELD.y + 14, 3, 34), theme::ACCENT);
        for (t, r) in self.targets() {
            let down = pressed == Some(t);
            match t {
                Target::Remove => widgets::button(c, r, "Delete line", Kind::Normal, down),
                Target::Earlier => widgets::button(c, r, "Move up", Kind::Normal, down),
                Target::Later => widgets::button(c, r, "Move down", Kind::Normal, down),
                Target::Done => widgets::button(c, r, "Done", Kind::Primary, down),
                _ => draw_key(c, t, r, self.shift, down),
            }
        }
    }
}

/// Draw a key of the keyboard ([`keys`]).
pub(crate) fn draw_key(c: &mut Canvas<'_>, key: Target, r: Rect, shift: bool, down: bool) {
    let capital;
    let (font, label) = match key {
        Target::Key(b' ') => (&LABEL, "space"),
        Target::Key(k) => {
            capital = if shift { k.to_ascii_uppercase() } else { k };
            (&LABEL, core::str::from_utf8(core::slice::from_ref(&capital)).unwrap_or("?"))
        }
        Target::Shift => (&BODY, "Shift"),
        Target::Backspace => (&BODY, "Erase"),
        _ => return,
    };
    let on = down || (shift && key == Target::Shift);
    c.round_rect(r, 12, if on { theme::ACCENT } else { theme::CARD_HI }, 255);
    c.text_centered(font, r, if on { theme::ON_ACCENT } else { theme::TEXT }, label);
}
