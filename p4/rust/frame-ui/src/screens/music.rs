/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Music: the playlist's songs (tap one to play it), shuffle, the next
//! playlist, and the player along the bottom.

use crate::fonts::{BODY, LABEL, SMALL};
use crate::screens::overlay::{Music, skip};
use crate::widgets::{self, Kind, theme};
use crate::{Canvas, Rect};

/// What the screen shows. `names` are the songs on this page.
pub struct Model<'a> {
    pub names: &'a [&'a str],
    /// Songs in the playlist.
    pub total: usize,
    /// First song shown.
    pub scroll: usize,
    /// The song playing (or paused), by its place in the playlist.
    pub current: Option<usize>,
    pub music: Music,
    pub title: &'a str,
    /// Under the screen's title, e.g. "Christmas, 25 songs".
    pub subtitle: &'a str,
    pub playlist: &'a str,
    pub playlists: usize,
    pub shuffle: bool,
    pub pressed: Option<Target>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Back,
    /// A song on this page.
    Song(usize),
    Up,
    Down,
    Shuffle,
    Playlist,
    Previous,
    PlayPause,
    Next,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Back,
    /// Play this song (its place in the playlist).
    Play(usize),
    /// New first song.
    Scroll(usize),
    Shuffle,
    NextPlaylist,
    Previous,
    PlayPause,
    Next,
}

/// Songs per page.
pub const PAGE: usize = 6;
const LIST: Rect = Rect::new(40, 116, 840, 372);
const ROW_H: i32 = 62;
const SHUFFLE: Rect = Rect::new(784, 30, 200, 60);
const PLAYLIST: Rect = Rect::new(520, 30, 248, 60);
const PLAYER: Rect = Rect::new(40, 504, 944, 80);
const PLAYER_Y: i32 = 544;
const PREVIOUS_X: i32 = 772;
const PLAY_X: i32 = 860;
const NEXT_X: i32 = 944;

fn row(i: usize) -> Rect {
    Rect::new(LIST.x, LIST.y + i as i32 * ROW_H, LIST.w, ROW_H)
}

fn round(cx: i32, r: i32) -> Rect {
    Rect::new(cx - r - 6, PLAYER_Y - r - 6, 2 * r + 12, 2 * r + 12)
}

fn rect(t: Target) -> Rect {
    match t {
        Target::Back => widgets::BACK,
        Target::Song(i) => row(i),
        Target::Up => Rect::new(904, 116, 80, 178),
        Target::Down => Rect::new(904, 310, 80, 178),
        Target::Shuffle => SHUFFLE,
        Target::Playlist => PLAYLIST,
        Target::Previous => round(PREVIOUS_X, 30),
        Target::PlayPause => round(PLAY_X, 34),
        Target::Next => round(NEXT_X, 30),
    }
}

fn targets<'a>(m: &'a Model<'a>) -> impl Iterator<Item = Target> + 'a {
    let songs = m.names.len().min(PAGE);
    let music = m.music != Music::Empty;
    [Target::Back]
        .into_iter()
        .chain((0..songs).map(Target::Song))
        .chain((m.scroll > 0).then_some(Target::Up))
        .chain((m.scroll + PAGE < m.total).then_some(Target::Down))
        .chain(music.then_some(Target::Shuffle))
        .chain((m.playlists > 1).then_some(Target::Playlist))
        .chain([Target::Previous, Target::PlayPause, Target::Next].into_iter().filter(move |_| music))
}

pub fn draw(c: &mut Canvas<'_>, m: &Model<'_>) {
    widgets::top_bar(c, "Music", m.subtitle, m.pressed == Some(Target::Back));
    widgets::card(c, LIST);
    if m.names.is_empty() {
        c.text_centered(&BODY, LIST, theme::MUTED, "No songs here yet: send MP3s with the Kameno app");
    }
    for t in targets(m) {
        let pressed = m.pressed == Some(t);
        let face = if pressed { theme::CARD_HI } else { theme::CARD };
        match t {
            Target::Song(i) => {
                let r = row(i);
                let Some(name) = m.names.get(i) else { continue };
                let index = m.scroll + i;
                let current = m.current == Some(index);
                if pressed {
                    c.round_rect(r, 12, theme::CARD_HI, 255);
                }
                let mut buf = [0u8; 12];
                let number = crate::screens::scores::number(&mut buf, index as i32 + 1, false);
                let base = r.y + r.h / 2 + 9;
                c.text(&SMALL, r.x + 24, base - 1, if current { theme::ACCENT } else { theme::MUTED }, number);
                let state = match (current, m.music) {
                    (true, Music::Playing) => "Playing",
                    (true, _) => "Paused",
                    _ => "",
                };
                let state_w = SMALL.width(state);
                c.text_fit(&BODY, r.x + 76, base, r.w - 120 - state_w, if current { theme::ACCENT } else { theme::TEXT }, name);
                c.text(&SMALL, r.right() - 24 - state_w, base - 1, theme::ACCENT, state);
                if i + 1 < m.names.len().min(PAGE) {
                    c.fill_rect(Rect::new(r.x + 22, r.bottom() - 1, r.w - 44, 1), theme::LINE);
                }
            }
            Target::Up | Target::Down => {
                let r = rect(t);
                c.round_rect(r, 16, face, 255);
                let (cx, cy) = r.center();
                let (x, y) = (cx as f32, cy as f32);
                let tri = if t == Target::Up {
                    [(x, y - 12.0), (x - 14.0, y + 8.0), (x + 14.0, y + 8.0)]
                } else {
                    [(x, y + 12.0), (x - 14.0, y - 8.0), (x + 14.0, y - 8.0)]
                };
                c.triangle(tri, theme::TEXT);
            }
            Target::Shuffle => {
                let label = if m.shuffle { "Shuffle on" } else { "Shuffle off" };
                widgets::button(c, SHUFFLE, label, if m.shuffle { Kind::Primary } else { Kind::Normal }, pressed);
            }
            Target::Playlist => {
                let r = PLAYLIST;
                c.round_rect(r, 22, if pressed { theme::LINE } else { theme::CARD_HI }, 255);
                c.text(&SMALL, r.x + 20, r.y + 23, theme::MUTED, "Playlist");
                c.text_fit(&LABEL, r.x + 20, r.y + 50, r.w - 66, theme::TEXT, m.playlist);
                widgets::arrow_right(c, r.right() - 26, r.y + r.h / 2, theme::ACCENT);
            }
            Target::Back | Target::Previous | Target::PlayPause | Target::Next => {}
        }
    }
    c.round_rect(PLAYER, 24, theme::CARD, 255);
    if m.music == Music::Empty {
        c.text(&LABEL, PLAYER.x + 24, PLAYER_Y + 9, theme::MUTED, "Nothing to play");
        return;
    }
    c.text(&SMALL, PLAYER.x + 24, PLAYER_Y - 8, theme::MUTED, if m.music == Music::Playing { "Playing" } else { "Paused" });
    c.text_fit(&LABEL, PLAYER.x + 24, PLAYER_Y + 22, PREVIOUS_X - 30 - PLAYER.x - 40, theme::TEXT, m.title);
    for (t, cx, r) in [(Target::Previous, PREVIOUS_X, 30), (Target::Next, NEXT_X, 30)] {
        c.circle(cx, PLAYER_Y, r, if m.pressed == Some(t) { theme::LINE } else { theme::CARD_HI }, 255);
        skip(c, cx, PLAYER_Y, theme::TEXT, t == Target::Next);
    }
    let play = m.pressed == Some(Target::PlayPause);
    c.circle(PLAY_X, PLAYER_Y, 34, if play { theme::TEXT } else { theme::ACCENT }, 255);
    if m.music == Music::Playing {
        c.fill_rect(Rect::new(PLAY_X - 11, PLAYER_Y - 14, 8, 28), theme::ON_ACCENT);
        c.fill_rect(Rect::new(PLAY_X + 3, PLAYER_Y - 14, 8, 28), theme::ON_ACCENT);
    } else {
        let (x, y) = (PLAY_X as f32, PLAYER_Y as f32);
        c.triangle([(x - 9.0, y - 16.0), (x - 9.0, y + 16.0), (x + 15.0, y)], theme::ON_ACCENT);
    }
}

pub fn target<'a>(m: &'a Model<'a>, x: i32, y: i32) -> Option<Target> {
    targets(m).find(|&t| rect(t).contains(x, y))
}

/// What a tap on `t` does.
pub fn action(m: &Model<'_>, t: Target) -> Action {
    match t {
        Target::Back => Action::Back,
        Target::Song(i) => Action::Play(m.scroll + i),
        Target::Up => Action::Scroll(m.scroll.saturating_sub(PAGE)),
        Target::Down => Action::Scroll(m.scroll + PAGE),
        Target::Shuffle => Action::Shuffle,
        Target::Playlist => Action::NextPlaylist,
        Target::Previous => Action::Previous,
        Target::PlayPause => Action::PlayPause,
        Target::Next => Action::Next,
    }
}

/// The first song shown once a drag that started at `start` on the list
/// has moved `dy` from where the list was at `anchor`; `None` when it
/// started elsewhere.
pub fn dragged(total: usize, anchor: usize, start: (i32, i32), dy: i32) -> Option<usize> {
    LIST.contains(start.0, start.1)
        .then(|| crate::touch::scrolled(anchor, dy, ROW_H, 1, total.saturating_sub(PAGE)))
}

/// The first song of the page that shows song `index`.
pub fn page_of(index: usize) -> usize {
    index - index % PAGE
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 8] = [
        "Adeste Fideles - Bing Crosby",
        "Caroling, Caroling - Nat King Cole",
        "Christmas in Killarney - Bing Crosby",
        "Deck the Halls - Nat King Cole",
        "Faith of Our Fathers - Bing Crosby",
        "God Rest Ye Merry Gentlemen - Bing Crosby",
        "God Rest Ye Merry Gentlemen - Nat King Cole",
        "Hark! The Herald Angels Sing - Nat King Cole",
    ];

    fn model() -> Model<'static> {
        Model {
            names: &NAMES[..PAGE],
            total: 25,
            scroll: 0,
            current: Some(3),
            music: Music::Playing,
            title: "Deck the Halls - Nat King Cole",
            subtitle: "Christmas, 25 songs",
            playlist: "Christmas",
            playlists: 2,
            shuffle: true,
            pressed: Some(Target::Song(1)),
        }
    }

    #[test]
    fn snapshot() {
        let mut px = [0u16; 1024 * 600];
        draw(&mut Canvas::new(&mut px, 1024, 600), &model());
        crate::snapshot::save("music", &px, 1024, 600);
        let empty = Model { names: &[], total: 0, current: None, music: Music::Empty, playlists: 1, shuffle: false, pressed: None, ..model() };
        draw(&mut Canvas::new(&mut px, 1024, 600), &empty);
        crate::snapshot::save("music-empty", &px, 1024, 600);
    }

    #[test]
    fn drags() {
        let start = row(2).center();
        assert_eq!(dragged(25, 6, start, -70), Some(7));
        assert_eq!(dragged(25, 6, start, -5000), Some(19));
        assert_eq!(dragged(25, 6, start, 5000), Some(0));
        assert_eq!(dragged(25, 6, (500, 540), -70), None);
    }

    #[test]
    fn taps() {
        let m = model();
        let (x, y) = row(2).center();
        assert_eq!(target(&m, x, y).map(|t| action(&m, t)), Some(Action::Play(2)));
        let (x, y) = rect(Target::Down).center();
        assert_eq!(target(&m, x, y).map(|t| action(&m, t)), Some(Action::Scroll(6)));
        let (x, y) = rect(Target::Up).center();
        assert_eq!(target(&m, x, y), None, "first page");
        let (x, y) = SHUFFLE.center();
        assert_eq!(target(&m, x, y), Some(Target::Shuffle));
        let page = Model { names: &NAMES[6..], scroll: 24, ..m };
        let (x, y) = row(0).center();
        assert_eq!(target(&page, x, y).map(|t| action(&page, t)), Some(Action::Play(24)));
        let (x, y) = row(1).center();
        assert_eq!(target(&Model { names: &NAMES[7..], ..page }, x, y), None, "one song on the last page");
        assert_eq!(page_of(13), 12);
    }
}
