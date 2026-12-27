/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! What games, recipes and photos share: the groups in rows on the left,
//! and pictures in tiles beside them.

use crate::focus::Stop;
use crate::fonts::{BODY, SMALL, TITLE};
use crate::widgets::{self, theme};
use crate::{Canvas, Font, Rect};

const ROWS: Rect = Rect::new(24, 112, 216, 468);
const ROW_H: i32 = 52;
/// Rows that fit; one less when there are more, for the scroll buttons.
const ROWS_SHOWN: usize = 9;
/// The scroll buttons of what is on the right.
pub const UP: Rect = Rect::new(904, 112, 80, 228);
pub const DOWN: Rect = Rect::new(904, 352, 80, 228);

const GAP: i32 = 12;
const TILE_W: i32 = 204;
const TILE_H: i32 = 228;
const INSET: i32 = 8;
/// The size of a tile's picture.
pub const THUMB: (u32, u32) = ((TILE_W - 2 * INSET) as u32, 146);
/// Rows of tiles on a page; beside the groups there are [`BESIDE`] columns,
/// alone [`ALONE`].
pub const LINES: usize = 2;
pub const BESIDE: usize = 3;
pub const ALONE: usize = 4;

/// On the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    At(usize),
    Up,
    Down,
}

/// The first of `count` rows shown at their end.
pub fn last_row(count: usize) -> usize {
    if count > ROWS_SHOWN { count - (ROWS_SHOWN - 1) } else { 0 }
}

/// The rows on screen, from `first` of `count`, and their scroll buttons.
pub fn rows(count: usize, first: usize) -> impl Iterator<Item = (Row, Rect)> {
    let more = count > ROWS_SHOWN;
    let fit = if more { ROWS_SHOWN - 1 } else { count };
    let half = |right: i32| Rect::new(ROWS.x + right * (ROWS.w / 2 + 4), ROWS.y + (ROWS_SHOWN as i32 - 1) * ROW_H, ROWS.w / 2 - 4, ROW_H - 4);
    (0..fit)
        .filter(move |i| first + i < count)
        .map(move |i| (Row::At(first + i), Rect::new(ROWS.x, ROWS.y + i as i32 * ROW_H, ROWS.w, ROW_H - 4)))
        .chain((more && first > 0).then_some((Row::Up, half(0))))
        .chain((more && first < last_row(count)).then_some((Row::Down, half(1))))
}

/// A row for a game controller: list 0 of the screen.
pub fn stop(row: Row, r: Rect) -> Stop {
    match row {
        Row::At(_) => Stop::item(r, 0),
        Row::Up | Row::Down => Stop::scroll(r, 0, row == Row::Up),
    }
}

/// The first row shown a page further down or up.
pub fn rows_paged(count: usize, first: usize, down: bool) -> usize {
    if down { (first + ROWS_SHOWN - 2).min(last_row(count)) } else { first.saturating_sub(ROWS_SHOWN - 2) }
}

/// The first row to show, from `first`, so that row `at` is in view.
pub fn row_in_view(at: usize, first: usize, count: usize) -> usize {
    first.clamp((at + 2).saturating_sub(ROWS_SHOWN), at).min(last_row(count))
}

/// The first row shown once a drag that started at `start` has moved `dy`
/// from where the rows were at `anchor`; `None`: it started elsewhere.
pub fn rows_dragged(count: usize, anchor: usize, start: (i32, i32), dy: i32) -> Option<usize> {
    ROWS.contains(start.0, start.1).then(|| crate::touch::scrolled(anchor, dy, ROW_H, 1, last_row(count)))
}

/// How a row looks.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Plain,
    /// The group shown.
    On,
    /// It makes a new group.
    New,
}

pub fn draw_row(c: &mut Canvas<'_>, r: Rect, name: &str, count: Option<usize>, look: Look, down: bool) {
    let on = look == Look::On;
    if on || down {
        c.round_rect(r, 14, if on { theme::ACCENT } else { theme::CARD_HI }, 255);
    }
    let ink = match look {
        Look::On => theme::ON_ACCENT,
        Look::New => theme::ACCENT,
        Look::Plain => theme::TEXT,
    };
    let mut right = r.right() - 14;
    if let Some(n) = count {
        let mut buf = [0u8; 12];
        let n = super::scores::number(&mut buf, n as i32, false);
        right -= SMALL.width(n);
        c.text(&SMALL, right, r.y + 31, if on { theme::ON_ACCENT } else { theme::MUTED }, n);
        right -= 8;
    }
    c.text_fit(&BODY, r.x + 14, r.y + 33, right - r.x - 14, ink, name);
}

/// A line over the row at `r`, parting it from those above.
pub fn part(c: &mut Canvas<'_>, r: Rect) {
    c.fill_rect(Rect::new(r.x + 14, r.y - 3, r.w - 28, 1), theme::LINE);
}

/// Where the tiles are, `columns` across.
pub const fn grid(columns: usize) -> Rect {
    let w = columns as i32 * (TILE_W + GAP) - GAP;
    Rect::new(892 - w, 112, w, LINES as i32 * (TILE_H + GAP) - GAP)
}

pub fn tile(i: usize, columns: usize) -> Rect {
    let g = grid(columns);
    Rect::new(g.x + (i % columns) as i32 * (TILE_W + GAP), g.y + (i / columns) as i32 * (TILE_H + GAP), TILE_W, TILE_H)
}

/// The first tile of the last page (a whole row, so columns stay).
pub fn last_tile(total: usize, columns: usize) -> usize {
    total.saturating_sub(columns * LINES).next_multiple_of(columns)
}

/// As [`rows_dragged`], for the tiles.
pub fn tiles_dragged(total: usize, columns: usize, anchor: usize, start: (i32, i32), dy: i32) -> Option<usize> {
    let last = last_tile(total, columns);
    grid(columns).contains(start.0, start.1).then(|| crate::touch::scrolled(anchor, dy, TILE_H + GAP, columns, last))
}

/// What a tile shows.
#[derive(Clone, Copy, Default)]
pub struct Tile<'a> {
    pub name: &'a str,
    /// Under the name, which then has one line.
    pub note: &'a str,
    /// [`THUMB`] in size, upright RGB565.
    pub picture: Option<&'a [u16]>,
    /// Marked: ticked, or the one shown now.
    pub on: bool,
    /// It can be ticked.
    pub tick: bool,
}

pub fn draw_tile(c: &mut Canvas<'_>, r: Rect, t: &Tile<'_>, down: bool) {
    c.round_rect(r, 16, if down { theme::CARD_HI } else { theme::CARD }, 255);
    let picture = Rect::new(r.x + INSET, r.y + INSET, THUMB.0 as i32, THUMB.1 as i32);
    draw_picture(c, picture, t.picture, t.name);
    if t.on {
        c.round_outline(r, 16, 3, theme::ACCENT);
    }
    if t.tick {
        let (x, y) = (picture.right() - 25, picture.y + 25);
        c.circle(x, y, 21, theme::CARD, 255);
        widgets::tick(c, x, y, t.on);
    }
    let (x, w, y) = (r.x + 14, r.w - 28, picture.bottom());
    if !t.note.is_empty() {
        let font = if BODY.width(t.name) <= w { &BODY } else { &SMALL };
        c.text_fit(font, x, y + 32, w, theme::TEXT, t.name);
        c.text_fit(&SMALL, x, y + 58, w, theme::ACCENT, t.note);
        return;
    }
    match two_lines(&BODY, t.name, w) {
        (one, "") => c.text_fit(&BODY, x, y + 44, w, theme::TEXT, one),
        (one, two) => {
            c.text_fit(&BODY, x, y + 31, w, theme::TEXT, one);
            c.text_fit(&BODY, x, y + 59, w, theme::TEXT, two);
        }
    }
}

/// A picture, or `title`'s first letter until there is one.
pub fn draw_picture(c: &mut Canvas<'_>, r: Rect, picture: Option<&[u16]>, title: &str) {
    match picture {
        Some(px) => c.image(r, 12, px),
        None => {
            c.round_rect(r, 12, theme::ACCENT_DIM, 255);
            c.text_centered(&TITLE, r, theme::TEXT, title.chars().next().map_or("?", |f| &title[..f.len_utf8()]));
        }
    }
}

/// `text` in two lines, broken at the last space that lets the first fit
/// `w`; the second is empty when one is enough.
pub fn two_lines<'a>(font: &Font, text: &'a str, w: i32) -> (&'a str, &'a str) {
    if font.width(text) <= w {
        return (text, "");
    }
    let at = text.match_indices(' ').map(|(i, _)| i).take_while(|&i| font.width(&text[..i]) <= w).last();
    at.map_or((text, ""), |i| (&text[..i], text[i..].trim_start_matches([' ', '-'])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_comes_into_view() {
        assert_eq!(row_in_view(5, 0, 18), 0);
        assert_eq!(row_in_view(9, 0, 18), 2, "row 9 is the eighth from 2");
        assert_eq!(row_in_view(5, 9, 18), 5);
        assert_eq!(row_in_view(6, 0, 8), 0, "all rows fit");
        assert_eq!(row_in_view(17, 0, 18), 10);
    }

    #[test]
    fn names_take_two_lines() {
        assert_eq!(two_lines(&BODY, "Tetris", 220), ("Tetris", ""));
        let (one, two) = two_lines(&BODY, "Pokemon Mystery Dungeon - Red Rescue Team", 220);
        assert!(BODY.width(one) <= 220 && one.starts_with("Pokemon") && two.ends_with("Team"));
        assert_eq!(two_lines(&BODY, "Abcdefghijklmnopqrstuvwxyzabcdefghijkl", 220).1, "", "nowhere to break");
    }

    #[test]
    fn tiles_scroll_whole_lines() {
        assert_eq!((grid(BESIDE).x, grid(ALONE).x, grid(ALONE).bottom()), (256, 40, 580));
        assert_eq!(last_tile(20, 3), 15);
        assert_eq!(last_tile(20, 4), 12);
        assert_eq!(tiles_dragged(20, 3, 3, tile(0, 3).center(), -240), Some(6));
        assert_eq!(tiles_dragged(20, 3, 3, (100, 300), -240), None);
        assert_eq!(rows_dragged(18, 0, (100, 300), -5000), Some(10));
    }
}
