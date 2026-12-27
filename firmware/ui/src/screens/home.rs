/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Home: one tile per app, and the music player along the bottom.

use crate::focus::Stop;
use crate::fonts::{BODY, LABEL, SMALL, TITLE};
use crate::screens::overlay::Music;
use crate::widgets::{self, theme};
use crate::{Canvas, Color, Rect, rgb};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    Photos,
    Games,
    Recipes,
    Scores,
    /// The round button top right, not a tile.
    Settings,
}

/// The tiles.
const APPS: [App; 4] = [App::Photos, App::Games, App::Recipes, App::Scores];

/// What the screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model<'a> {
    /// Under each tile's name, e.g. "7 photos".
    pub details: [&'a str; 4],
    /// Under the title: the network, and its light's colour.
    pub subtitle: &'a str,
    pub light: Color,
    pub music: Music,
    pub title: &'a str,
    /// The playlist's name, and how many there are.
    pub playlist: &'a str,
    pub playlists: usize,
    pub pressed: Option<Target>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    App(App),
    PlayPause,
    Next,
    /// The next playlist.
    Playlist,
    /// The rest of the music card: the song list.
    Music,
    /// The line under the title.
    Wifi,
    /// The round button left of the settings.
    Sleep,
}

const TILE_Y: i32 = 128;
const TILE_H: i32 = 300;
const GAP: i32 = 20;
const PLAYER: Rect = Rect::new(40, 452, 944, 116);
const PLAY: (i32, i32) = (838, 510);
const NEXT: (i32, i32) = (928, 510);
const SETTINGS: (i32, i32) = (946, 62);
const SLEEP: (i32, i32) = (858, 62);
/// The playlist button, left of play.
const PLAYLIST: Rect = Rect::new(520, 478, 250, 64);

fn tile(i: usize) -> Rect {
    let w = (944 - 3 * GAP) / 4;
    Rect::new(40 + i as i32 * (w + GAP), TILE_Y, w, TILE_H)
}

fn button(center: (i32, i32)) -> Rect {
    Rect::new(center.0 - 40, center.1 - 40, 80, 80)
}

fn rect(t: Target) -> Rect {
    match t {
        Target::App(App::Settings) => button(SETTINGS),
        Target::App(app) => tile(APPS.iter().position(|&a| a == app).unwrap_or(0)),
        Target::PlayPause => button(PLAY),
        Target::Next => button(NEXT),
        Target::Playlist => PLAYLIST,
        Target::Music => PLAYER,
        Target::Wifi => Rect::new(24, 20, 640, 100),
        Target::Sleep => button(SLEEP),
    }
}

/// Each app's colour.
fn color(app: App) -> Color {
    match app {
        App::Photos => rgb(56, 190, 214),
        App::Games => rgb(232, 88, 96),
        App::Recipes => rgb(96, 196, 112),
        App::Scores => rgb(244, 178, 64),
        App::Settings => rgb(132, 120, 232),
    }
}

fn name(app: App) -> &'static str {
    match app {
        App::Photos => "Photos",
        App::Games => "Games",
        App::Recipes => "Recipes",
        App::Scores => "Scores",
        App::Settings => "Settings",
    }
}

pub fn draw(c: &mut Canvas<'_>, m: &Model<'_>) {
    widgets::background(c);
    c.text(&TITLE, 40, 70, theme::TEXT, "Kameno");
    c.circle(50, 96, 6, m.light, 255);
    c.text_fit(&SMALL, 66, 102, 580, if m.pressed == Some(Target::Wifi) { theme::TEXT } else { theme::MUTED }, m.subtitle);
    let settings = m.pressed == Some(Target::App(App::Settings));
    c.circle(SETTINGS.0, SETTINGS.1, 36, if settings { theme::CARD_HI } else { theme::CARD }, 255);
    icon(c, App::Settings, SETTINGS, theme::MUTED);
    let well = if m.pressed == Some(Target::Sleep) { theme::CARD_HI } else { theme::CARD };
    c.circle(SLEEP.0, SLEEP.1, 36, well, 255);
    moon(c, SLEEP, 16, theme::MUTED, well);

    for (i, app) in APPS.into_iter().enumerate() {
        let r = tile(i);
        let pressed = m.pressed == Some(Target::App(app));
        let accent = color(app);
        c.round_rect(r, 28, if pressed { theme::CARD_HI } else { theme::CARD }, 255);
        // A tinted icon well at the top of the tile.
        let well = Rect::new(r.x + 24, r.y + 28, 112, 112);
        c.round_rect(well, 30, crate::mix(theme::CARD, accent, if pressed { 140 } else { 70 }), 255);
        icon(c, app, well.center(), accent);
        c.text(&TITLE, r.x + 24, r.y + 206, theme::TEXT, name(app));
        c.text_fit(&BODY, r.x + 24, r.y + 246, r.w - 48, theme::MUTED, m.details.get(i).copied().unwrap_or(""));
    }

    c.round_rect(PLAYER, 28, theme::CARD, 255);
    let note = Rect::new(PLAYER.x + 20, PLAYER.y + 18, 80, 80);
    c.round_rect(note, 22, crate::mix(theme::CARD, theme::ACCENT, 60), 255);
    music_note(c, note.center(), theme::ACCENT);
    // Text ends at the playlist button, or at the play button.
    let end = if m.playlists > 1 { PLAYLIST.x - 16 } else { PLAY.0 - 54 };
    match m.music {
        Music::Empty => {
            c.text(&LABEL, note.right() + 22, PLAYER.y + 52, theme::TEXT, "No music yet");
            c.text_fit(&SMALL, note.right() + 22, PLAYER.y + 82, end - note.right() - 22, theme::MUTED, "Send MP3s with the Kameno app");
        }
        state => {
            c.text_fit(&LABEL, note.right() + 22, PLAYER.y + 52, end - note.right() - 22, theme::TEXT, m.title);
            c.text(&SMALL, note.right() + 22, PLAYER.y + 82, theme::MUTED, if state == Music::Playing { "Playing" } else { "Paused" });
            let play = m.pressed == Some(Target::PlayPause);
            c.circle(PLAY.0, PLAY.1, 36, if play { theme::TEXT } else { theme::ACCENT }, 255);
            let (x, y) = PLAY;
            if state == Music::Playing {
                c.fill_rect(Rect::new(x - 11, y - 14, 8, 28), theme::ON_ACCENT);
                c.fill_rect(Rect::new(x + 3, y - 14, 8, 28), theme::ON_ACCENT);
            } else {
                let (x, y) = (x as f32, y as f32);
                c.triangle([(x - 9.0, y - 16.0), (x - 9.0, y + 16.0), (x + 15.0, y)], theme::ON_ACCENT);
            }
            let next = m.pressed == Some(Target::Next);
            c.circle(NEXT.0, NEXT.1, 32, if next { theme::LINE } else { theme::CARD_HI }, 255);
            let (x, y) = (NEXT.0 as f32, NEXT.1 as f32);
            c.triangle([(x - 10.0, y - 12.0), (x - 10.0, y + 12.0), (x + 7.0, y)], theme::TEXT);
            c.fill_rect(Rect::new(NEXT.0 + 7, NEXT.1 - 12, 4, 24), theme::TEXT);
        }
    }
    if m.playlists > 1 {
        let r = PLAYLIST;
        c.round_rect(r, 22, if m.pressed == Some(Target::Playlist) { theme::LINE } else { theme::CARD_HI }, 255);
        c.text(&SMALL, r.x + 20, r.y + 25, theme::MUTED, "Playlist");
        c.text_fit(&LABEL, r.x + 20, r.y + 52, r.w - 66, theme::TEXT, m.playlist);
        let (x, y) = ((r.right() - 26) as f32, (r.y + r.h / 2) as f32);
        c.triangle([(x - 7.0, y - 11.0), (x - 7.0, y + 11.0), (x + 7.0, y)], theme::ACCENT);
    }
    c.stops(targets(m).map(|t| Stop::button(rect(t))));
}

/// The app's symbol, drawn from shapes, centred on `(cx, cy)`.
fn icon(c: &mut Canvas<'_>, app: App, (cx, cy): (i32, i32), color: Color) {
    let (x, y) = (cx as f32, cy as f32);
    match app {
        App::Photos => {
            // A framed landscape: sun over two hills.
            c.round_outline(Rect::new(cx - 34, cy - 28, 68, 56), 10, 4, color);
            c.circle(cx + 12, cy - 10, 7, color, 255);
            c.triangle([(x - 26.0, y + 20.0), (x - 8.0, y - 4.0), (x + 10.0, y + 20.0)], color);
            c.triangle([(x - 2.0, y + 20.0), (x + 12.0, y + 4.0), (x + 26.0, y + 20.0)], color);
        }
        App::Games => {
            // A gamepad: body, cross, two buttons.
            c.round_rect(Rect::new(cx - 38, cy - 20, 76, 40), 20, color, 255);
            c.fill_rect(Rect::new(cx - 25, cy - 3, 18, 6), theme::CARD);
            c.fill_rect(Rect::new(cx - 19, cy - 9, 6, 18), theme::CARD);
            c.circle(cx + 14, cy + 4, 5, theme::CARD, 255);
            c.circle(cx + 24, cy - 6, 5, theme::CARD, 255);
        }
        App::Scores => {
            // A podium: three bars.
            c.round_rect(Rect::new(cx - 33, cy - 4, 20, 32), 4, color, 255);
            c.round_rect(Rect::new(cx - 10, cy - 26, 20, 54), 4, color, 255);
            c.round_rect(Rect::new(cx + 13, cy + 6, 20, 22), 4, color, 255);
            c.circle(cx, cy - 36, 5, color, 255);
        }
        App::Recipes => {
            // A pot: lid knob, lid, body, two handles, steam.
            c.circle(cx, cy - 22, 5, color, 255);
            c.round_rect(Rect::new(cx - 32, cy - 16, 64, 7), 3, color, 255);
            c.round_rect(Rect::new(cx - 28, cy - 6, 56, 34), 8, color, 255);
            c.round_rect(Rect::new(cx - 40, cy - 2, 14, 6), 3, color, 255);
            c.round_rect(Rect::new(cx + 26, cy - 2, 14, 6), 3, color, 255);
            c.fill_rect(Rect::new(cx - 20, cy + 4, 40, 3), theme::CARD);
        }
        App::Settings => {
            // Three small sliders.
            for (i, knob) in [7, -6, 2].into_iter().enumerate() {
                let ly = cy - 12 + i as i32 * 12;
                c.round_rect(Rect::new(cx - 18, ly - 1, 36, 3), 1, color, 255);
                c.circle(cx + knob, ly, 5, color, 255);
                c.circle(cx + knob, ly, 2, theme::CARD, 255);
            }
        }
    }
}

/// A crescent of radius `r` on `ground`.
pub(super) fn moon(c: &mut Canvas<'_>, (cx, cy): (i32, i32), r: i32, color: Color, ground: Color) {
    c.circle(cx, cy, r, color, 255);
    c.circle(cx + r / 2, cy - r / 3, r * 5 / 6, ground, 255);
}

/// An eighth note.
fn music_note(c: &mut Canvas<'_>, (cx, cy): (i32, i32), color: Color) {
    c.circle(cx - 6, cy + 14, 10, color, 255);
    c.fill_rect(Rect::new(cx + 1, cy - 20, 5, 34), color);
    let (x, y) = (cx as f32, cy as f32);
    c.triangle([(x + 1.0, y - 20.0), (x + 18.0, y - 8.0), (x + 1.0, y - 8.0)], color);
}

/// The controls; the player's buttons only when there is music. The card's
/// buttons come before the card itself.
fn targets(m: &Model<'_>) -> impl Iterator<Item = Target> + use<> {
    let (music, playlists) = (m.music != Music::Empty, m.playlists > 1);
    APPS.into_iter()
        .chain([App::Settings])
        .map(Target::App)
        .chain([Target::PlayPause, Target::Next].into_iter().filter(move |_| music))
        .chain([Target::Playlist].into_iter().filter(move |_| playlists))
        .chain([Target::Music, Target::Wifi, Target::Sleep])
}

/// The control at (x, y).
pub fn target(m: &Model<'_>, x: i32, y: i32) -> Option<Target> {
    targets(m).find(|&t| rect(t).contains(x, y))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(music: Music) -> Model<'static> {
        Model {
            details: ["7 photos", "12 games", "5 recipes", "Keep score"],
            subtitle: "home network   10.0.0.175",
            light: theme::ACCENT,
            music,
            title: "Clair de lune - Claude Debussy",
            playlist: "Christmas",
            playlists: 2,
            pressed: None,
        }
    }

    #[test]
    fn snapshot() {
        let mut px = [0u16; 1024 * 600];
        draw(&mut Canvas::new(&mut px, 1024, 600), &model(Music::Playing));
        crate::snapshot::save("home", &px, 1024, 600);
        crate::focus::reach::all("home", |c| draw(c, &model(Music::Playing)));
        draw(&mut Canvas::new(&mut px, 1024, 600), &model(Music::Empty));
        crate::snapshot::save("home-empty", &px, 1024, 600);
        crate::focus::reach::all("home-empty", |c| draw(c, &model(Music::Empty)));
    }

    #[test]
    fn taps() {
        let m = model(Music::Paused);
        let (x, y) = tile(2).center();
        assert_eq!(target(&m, x, y), Some(Target::App(App::Recipes)));
        assert_eq!(target(&m, SETTINGS.0, SETTINGS.1), Some(Target::App(App::Settings)));
        assert_eq!(target(&m, PLAY.0, PLAY.1), Some(Target::PlayPause));
        assert_eq!(target(&model(Music::Empty), PLAY.0, PLAY.1), Some(Target::Music));
        assert_eq!(target(&m, SLEEP.0, SLEEP.1), Some(Target::Sleep));
        assert_eq!(target(&m, 700, 20), None);
        assert_eq!(target(&m, 100, 96), Some(Target::Wifi));
        assert_eq!(target(&m, PLAYLIST.x + 10, PLAYLIST.y + 10), Some(Target::Playlist));
        assert_eq!(target(&Model { playlists: 1, ..m }, PLAYLIST.x + 10, PLAYLIST.y + 10), Some(Target::Music));
        assert_eq!(target(&m, PLAYER.x + 200, PLAYER.y + 40), Some(Target::Music));
    }
}
