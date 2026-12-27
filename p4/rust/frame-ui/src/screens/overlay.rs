/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Controls a tap brings up over a photo or a video: the music player along the top,
//! screen brightness on the right, album and order at the bottom.

use crate::fonts::{LABEL, SMALL};
use crate::widgets::theme;
use crate::focus::{Kind as FocusKind, Stop};
use crate::{Canvas, Color, Rect};

/// What the music player is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Music {
    /// No MP3s in /MUSIC.
    Empty,
    Paused,
    Playing,
}

/// What the overlay shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model<'a> {
    pub brightness: u8,
    /// Speaker volume, percent.
    pub volume: u8,
    pub music: Music,
    /// What to say when there is none.
    pub nothing: &'a str,
    /// The track's name.
    pub title: &'a str,
    /// Whether there is a song list to open.
    pub songs: bool,
    /// The album's name, and how many there are.
    pub album: &'a str,
    pub albums: usize,
    /// The photo can be put in albums.
    pub add: bool,
    /// Buttons that are there only with a text: the order of the photos,
    /// and whose sound a video has.
    pub order: Option<&'a str>,
    pub sound: Option<&'a str>,
    /// The control under the finger.
    pub pressed: Option<Target>,
}

/// Something on the overlay a tap can hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Back to the apps.
    Home,
    Previous,
    PlayPause,
    Next,
    Brightness,
    Volume,
    /// Choose the album.
    Album,
    /// Choose the albums this photo is in.
    Add,
    /// The song list.
    Songs,
    Order,
    Sound,
}

/// What a tap asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Home,
    Previous,
    PlayPause,
    Next,
    /// Percent.
    Brightness(u8),
    /// Percent.
    Volume(u8),
    Albums,
    PhotoAlbums,
    /// Open the song list.
    Songs,
    /// The next choice of each.
    Order,
    Sound,
}

const BAR: Rect = Rect::new(0, 0, 1024, 104);
const BUTTON_Y: i32 = 52;
const BUTTON_R: i32 = 32;
const PLAY_R: i32 = 38;
const PREVIOUS_X: i32 = 760;
const PLAY_X: i32 = 856;
const NEXT_X: i32 = 952;
const HOME_X: i32 = 60;
/// Where the track's name starts, right of the home button.
const TEXT_X: i32 = 120;

/// The slider panels: brightness at the edge, volume beside it.
const PANEL: Rect = Rect::new(924, 136, 84, 420);
const VOLUME_PANEL: Rect = Rect::new(828, 136, 84, 420);
/// A slider's travel within its panel: 100% at the top.
const TRACK_TOP: i32 = 176;
const TRACK_H: i32 = 300;

/// The track's name: opens the song list.
const SONGS: Rect = Rect::new(TEXT_X - 10, 0, PREVIOUS_X - BUTTON_R - TEXT_X - 8, 104);
/// The album, order and sound buttons, along the bottom (over the photo's caption).
const ALBUM: Rect = Rect::new(24, 470, 280, 72);
const ADD: Rect = Rect::new(24, 386, 280, 72);
const ORDER: Rect = Rect::new(320, 470, 220, 72);
const SOUND: Rect = Rect::new(556, 470, 252, 72);

fn track(panel: Rect) -> Rect {
    Rect::new(panel.x + panel.w / 2 - 4, TRACK_TOP, 8, TRACK_H)
}

fn button(cx: i32, r: i32) -> Rect {
    // Wider than the circle: a finger misses small round targets.
    Rect::new(cx - r - 8, BUTTON_Y - r - 8, 2 * r + 16, 2 * r + 16)
}

fn target_rect(t: Target) -> Rect {
    match t {
        Target::Home => button(HOME_X, BUTTON_R),
        Target::Previous => button(PREVIOUS_X, BUTTON_R),
        Target::PlayPause => button(PLAY_X, PLAY_R),
        Target::Next => button(NEXT_X, BUTTON_R),
        Target::Brightness => PANEL,
        Target::Volume => VOLUME_PANEL,
        Target::Album => ALBUM,
        Target::Add => ADD,
        Target::Songs => SONGS,
        Target::Order => ORDER,
        Target::Sound => SOUND,
    }
}

/// Whether (x, y) is on the overlay's bar or panel (a touch there is not a
/// swipe of the photo).
pub fn covers(x: i32, y: i32) -> bool {
    [BAR, PANEL, VOLUME_PANEL, ALBUM, ADD, ORDER, SOUND].iter().any(|r| r.contains(x, y))
}

/// Opaque: blending would read the frame buffer back, slowly (PSRAM) and
/// possibly stale (the photo under it was written by DMA, not the CPU).
pub fn draw(c: &mut Canvas<'_>, m: &Model<'_>) {
    c.fill_rect(BAR, theme::BG_BOTTOM);
    round(c, HOME_X, BUTTON_R, m.pressed == Some(Target::Home), theme::CARD_HI, |c, x, y, color| house(c, x, y, color));
    if m.music == Music::Empty {
        c.text(&LABEL, TEXT_X, 62, theme::MUTED, m.nothing);
    } else {
        c.text(&SMALL, TEXT_X, 40, theme::MUTED, if m.music == Music::Playing { "Playing" } else { "Paused" });
        let title = if m.pressed == Some(Target::Songs) { theme::ACCENT } else { theme::TEXT };
        c.text_fit(&LABEL, TEXT_X, 76, PREVIOUS_X - BUTTON_R - TEXT_X - 48, title, m.title);
        if m.songs {
            let x = (SONGS.right() - 24) as f32;
            c.triangle([(x - 7.0, 41.0), (x - 7.0, 63.0), (x + 7.0, 52.0)], theme::ACCENT);
        }
        round(c, PREVIOUS_X, BUTTON_R, m.pressed == Some(Target::Previous), theme::CARD_HI, |c, x, y, color| {
            skip(c, x, y, color, false)
        });
        round(c, PLAY_X, PLAY_R, m.pressed == Some(Target::PlayPause), theme::ACCENT, |c, x, y, _| {
            if m.music == Music::Playing {
                c.fill_rect(Rect::new(x - 11, y - 14, 8, 28), theme::ON_ACCENT);
                c.fill_rect(Rect::new(x + 3, y - 14, 8, 28), theme::ON_ACCENT);
            } else {
                let (x, y) = (x as f32, y as f32);
                c.triangle([(x - 9.0, y - 16.0), (x - 9.0, y + 16.0), (x + 15.0, y)], theme::ON_ACCENT);
            }
        });
        round(c, NEXT_X, BUTTON_R, m.pressed == Some(Target::Next), theme::CARD_HI, |c, x, y, color| {
            skip(c, x, y, color, true)
        });
    }

    if m.albums > 1 {
        chooser(c, ALBUM, "Album", m.album, m.pressed == Some(Target::Album));
    }
    if m.add {
        chooser(c, ADD, "This photo", "Put in album", m.pressed == Some(Target::Add));
    }
    for (r, what, name, target) in [
        (ORDER, "Order", m.order, Target::Order),
        (SOUND, "Video sound", m.sound, Target::Sound),
    ] {
        if let Some(name) = name {
            chooser(c, r, what, name, m.pressed == Some(target));
        }
    }

    c.round_rect(VOLUME_PANEL, 24, theme::BG_BOTTOM, 255);
    c.round_rect(PANEL, 24, theme::BG_BOTTOM, 255);
    sliders(c, m);
}

/// Only the sliders, over an overlay already drawn: all that changes while
/// one is dragged.
pub fn sliders(c: &mut Canvas<'_>, m: &Model<'_>) {
    slider(c, VOLUME_PANEL, m.volume, m.pressed == Some(Target::Volume));
    speaker(c, VOLUME_PANEL.x + VOLUME_PANEL.w / 2, VOLUME_PANEL.bottom() - 34, theme::TEXT, m.volume == 0);
    slider(c, PANEL, m.brightness, m.pressed == Some(Target::Brightness));
    sun(c, PANEL.x + PANEL.w / 2, PANEL.bottom() - 34, theme::TEXT);
    c.stops(targets(m).map(|t| {
        let upright = |percent| FocusKind::Slider { track: track(target_rect(t)), percent, upright: true };
        let kind = match t {
            Target::Brightness => upright(m.brightness),
            Target::Volume => upright(m.volume),
            _ => FocusKind::Button,
        };
        Stop { rect: target_rect(t), kind }
    }));
}

/// A button for choosing: what it is, the current choice, and an arrow.
fn chooser(c: &mut Canvas<'_>, r: Rect, what: &str, name: &str, pressed: bool) {
    c.round_rect(r, 24, if pressed { theme::CARD_HI } else { theme::BG_BOTTOM }, 255);
    c.text(&SMALL, r.x + 22, r.y + 28, theme::MUTED, what);
    c.text_fit(&LABEL, r.x + 22, r.y + 58, r.w - 76, theme::TEXT, name);
    let (x, y) = ((r.right() - 30) as f32, (r.y + r.h / 2) as f32);
    c.triangle([(x - 7.0, y - 11.0), (x - 7.0, y + 11.0), (x + 7.0, y)], theme::ACCENT);
}

/// A vertical slider at `percent` in its panel, over the last one.
fn slider(c: &mut Canvas<'_>, panel: Rect, percent: u8, pressed: bool) {
    // Inside the rounded corners, which are blended with the photo.
    c.fill_rect(panel.inset(18), theme::BG_BOTTOM);
    let track = track(panel);
    let level = track.h * i32::from(percent.min(100)) / 100;
    c.round_rect(track, 4, theme::LINE, 255);
    c.round_rect(Rect::new(track.x, track.bottom() - level, track.w, level.max(8)), 4, theme::ACCENT, 255);
    let (cx, knob_y) = (track.x + track.w / 2, track.bottom() - level);
    c.circle(cx, knob_y, if pressed { 19 } else { 15 }, theme::TEXT, 255);
    c.circle(cx, knob_y, 7, theme::ACCENT, 255);
}

/// Volume symbol: a speaker, crossed out when muted.
fn speaker(c: &mut Canvas<'_>, cx: i32, cy: i32, color: Color, muted: bool) {
    c.fill_rect(Rect::new(cx - 12, cy - 5, 7, 10), color);
    let (x, y) = (cx as f32, cy as f32);
    c.triangle([(x - 6.0, y - 5.0), (x + 3.0, y - 13.0), (x + 3.0, y + 13.0)], color);
    c.triangle([(x - 6.0, y - 5.0), (x + 3.0, y + 13.0), (x - 6.0, y + 5.0)], color);
    if muted {
        c.fill_rect(Rect::new(cx + 7, cy - 1, 9, 3), color);
    } else {
        c.fill_rect(Rect::new(cx + 7, cy - 4, 3, 8), color);
        c.fill_rect(Rect::new(cx + 13, cy - 8, 3, 16), color);
    }
}

/// A round button of `face` with a symbol; pressed buttons light up.
fn round(c: &mut Canvas<'_>, cx: i32, r: i32, pressed: bool, face: Color, symbol: impl FnOnce(&mut Canvas<'_>, i32, i32, Color)) {
    let face = if pressed { crate::mix(face, theme::TEXT, 90) } else { face };
    c.circle(cx, BUTTON_Y, r, face, 255);
    symbol(c, cx, BUTTON_Y, theme::TEXT);
}

/// A house: roof and walls with a door.
fn house(c: &mut Canvas<'_>, cx: i32, cy: i32, color: Color) {
    let (x, y) = (cx as f32, cy as f32);
    c.triangle([(x - 17.0, y - 1.0), (x, y - 16.0), (x + 17.0, y - 1.0)], color);
    c.fill_rect(Rect::new(cx - 11, cy - 2, 22, 16), color);
    c.fill_rect(Rect::new(cx - 4, cy + 4, 8, 10), theme::CARD_HI);
}

/// Skip to the next (|>|) or previous (|<|) track.
pub(crate) fn skip(c: &mut Canvas<'_>, cx: i32, cy: i32, color: Color, forward: bool) {
    let (x, y) = (cx as f32, cy as f32);
    if forward {
        c.triangle([(x - 10.0, y - 12.0), (x - 10.0, y + 12.0), (x + 7.0, y)], color);
        c.fill_rect(Rect::new(cx + 7, cy - 12, 4, 24), color);
    } else {
        c.triangle([(x + 10.0, y - 12.0), (x + 10.0, y + 12.0), (x - 7.0, y)], color);
        c.fill_rect(Rect::new(cx - 11, cy - 12, 4, 24), color);
    }
}

/// Brightness symbol: a disc with eight rays.
fn sun(c: &mut Canvas<'_>, cx: i32, cy: i32, color: Color) {
    c.circle(cx, cy, 7, color, 255);
    for (dx, dy) in [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)] {
        let d = if dx != 0 && dy != 0 { 9 } else { 12 };
        c.circle(cx + dx * d, cy + dy * d, 2, color, 255);
    }
}

/// The controls; music buttons only when there is music, the album button
/// only when there is another to switch to.
fn targets(m: &Model<'_>) -> impl Iterator<Item = Target> {
    [Target::Home, Target::Previous, Target::PlayPause, Target::Next, Target::Brightness, Target::Volume, Target::Songs, Target::Album, Target::Add, Target::Order, Target::Sound]
        .into_iter()
        .filter(move |&t| match t {
            Target::Home | Target::Brightness | Target::Volume => true,
            Target::Album => m.albums > 1,
            Target::Add => m.add,
            Target::Order => m.order.is_some(),
            Target::Sound => m.sound.is_some(),
            Target::Songs => m.songs && m.music != Music::Empty,
            Target::Previous | Target::PlayPause | Target::Next => m.music != Music::Empty,
        })
}

/// The control at (x, y).
pub fn target(m: &Model<'_>, x: i32, y: i32) -> Option<Target> {
    targets(m).find(|&t| target_rect(t).contains(x, y))
}

/// What a touch at (x, y) does, for the control it started on (`pressed`):
/// the slider keeps tracking the finger anywhere.
pub fn action(pressed: Target, y: i32) -> Action {
    match pressed {
        Target::Home => Action::Home,
        Target::Previous => Action::Previous,
        Target::PlayPause => Action::PlayPause,
        Target::Next => Action::Next,
        Target::Brightness => Action::Brightness(slider_percent(y).max(5)),
        Target::Volume => Action::Volume(slider_percent(y)),
        Target::Album => Action::Albums,
        Target::Add => Action::PhotoAlbums,
        Target::Songs => Action::Songs,
        Target::Order => Action::Order,
        Target::Sound => Action::Sound,
    }
}

fn slider_percent(y: i32) -> u8 {
    ((TRACK_TOP + TRACK_H - y) * 100 / TRACK_H).clamp(0, 100) as u8
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    fn model(music: Music) -> Model<'static> {
        Model {
            brightness: 70,
            volume: 40,
            music,
            nothing: "No music: send MP3s with the Kameno app",
            title: "Clair de lune - Claude Debussy",
            songs: true,
            album: "Nature",
            albums: 3,
            add: true,
            order: Some("Shuffled"),
            sound: Some("The video"),
            pressed: Some(Target::PlayPause),
        }
    }

    #[test]
    fn snapshot() {
        let mut px = [0u16; 1024 * 600];
        let mut c = Canvas::new(&mut px, 1024, 600);
        c.gradient(Rect::new(0, 0, 1024, 600), crate::rgb(120, 160, 200), crate::rgb(200, 150, 90));
        draw(&mut c, &model(Music::Playing));
        crate::snapshot::save("overlay", &px, 1024, 600);
        crate::focus::reach::all("overlay", |c| draw(c, &model(Music::Playing)));
        let mut c = Canvas::new(&mut px, 1024, 600);
        c.gradient(Rect::new(0, 0, 1024, 600), crate::rgb(120, 160, 200), crate::rgb(200, 150, 90));
        draw(&mut c, &model(Music::Empty));
        crate::snapshot::save("overlay-empty", &px, 1024, 600);
    }

    /// Moving a slider over a drawn overlay leaves nothing of the old one.
    #[test]
    fn sliders_over_old() {
        let old = Model { volume: 0, brightness: 100, pressed: Some(Target::Volume), ..model(Music::Paused) };
        let new = Model { volume: 100, brightness: 5, pressed: None, ..old };
        let (mut a, mut b) = (std::vec![0x5555u16; 1024 * 600], std::vec![0x5555u16; 1024 * 600]);
        let c = &mut Canvas::new(&mut a, 1024, 600);
        draw(c, &old);
        sliders(c, &new);
        draw(&mut Canvas::new(&mut b, 1024, 600), &new);
        let wrong = (0..a.len()).find(|&i| a[i] != b[i]).map(|i| (i % 1024, i / 1024, a[i], b[i]));
        assert_eq!(wrong, None);
    }

    #[test]
    fn taps() {
        let m = model(Music::Paused);
        assert_eq!(target(&m, PLAY_X, BUTTON_Y), Some(Target::PlayPause));
        assert_eq!(target(&m, NEXT_X, BUTTON_Y), Some(Target::Next));
        assert_eq!(target(&m, PREVIOUS_X, BUTTON_Y), Some(Target::Previous));
        assert_eq!(target(&m, 500, 300), None);
        assert_eq!(target(&model(Music::Empty), PLAY_X, BUTTON_Y), None);
        assert_eq!(target(&model(Music::Empty), HOME_X, BUTTON_Y), Some(Target::Home));
        assert_eq!(target(&m, 960, 300), Some(Target::Brightness));
        assert_eq!(target(&m, 870, 300), Some(Target::Volume));
        assert_eq!(action(Target::Brightness, TRACK_TOP), Action::Brightness(100));
        assert_eq!(action(Target::Brightness, TRACK_TOP + TRACK_H + 50), Action::Brightness(5));
        assert_eq!(action(Target::Volume, TRACK_TOP + TRACK_H + 50), Action::Volume(0));
        assert!(covers(10, 10) && covers(960, 300) && !covers(500, 300));
        assert_eq!(target(&m, ALBUM.x + 10, ALBUM.y + 10), Some(Target::Album));
        assert_eq!(target(&Model { albums: 1, ..m }, ALBUM.x + 10, ALBUM.y + 10), None);
        assert_eq!(action(Target::Album, 0), Action::Albums);
        assert_eq!(target(&m, ADD.x + 10, ADD.y + 10), Some(Target::Add));
        assert_eq!(target(&m, ORDER.x + 10, ORDER.y + 10), Some(Target::Order));
        assert_eq!(target(&m, SOUND.x + 10, SOUND.y + 10), Some(Target::Sound));
        assert_eq!(target(&m, SONGS.x + 10, SONGS.y + 10), Some(Target::Songs));
    }
}
