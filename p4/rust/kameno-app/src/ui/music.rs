/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The song list of the playlist, and the player.

use core::sync::atomic::Ordering::Relaxed;

use frame_ui::screens::music::{self, Action, Target};
use frame_ui::touch::Event;
use platform::board::{Display, FrameBuffer};

use super::{Input, Mode};
use crate::card::Summary;
use crate::music::{Command, command};

#[derive(Default)]
pub struct Screen {
    press: Option<(Target, Action)>,
    scroll: usize,
    /// Where the list was when a drag began.
    anchor: usize,
    /// The player's state last drawn.
    seen: u32,
}

impl Screen {
    /// Open on the page with the song that is playing.
    pub fn open(&mut self) {
        self.press = None;
        self.scroll = music::page_of(crate::music::now(|n| n.track));
    }

    pub async fn touch(&mut self, input: &Input, dirty: &mut bool) -> Option<Mode> {
        match input.event {
            Event::Down => {
                let (x, y) = input.at();
                self.press = target(self.scroll, x, y);
                self.anchor = self.scroll;
                *dirty = true;
            }
            Event::Drag => {
                *dirty |= self.press.take().is_some();
                let total = crate::music::now(|n| n.count);
                if let Some(first) = music::dragged(total, self.anchor, input.start, input.delta.1) {
                    *dirty |= first != self.scroll;
                    self.scroll = first;
                }
            }
            Event::Tap => {
                let (_, action) = self.press.take()?;
                *dirty = true;
                match action {
                    Action::Back => return Some(Mode::Home),
                    Action::Play(i) => command(Command::Play(i)),
                    Action::Scroll(first) => self.scroll = first,
                    Action::Shuffle => {
                        command(Command::Shuffle);
                        crate::music::save().await;
                    }
                    Action::NextPlaylist => {
                        command(Command::NextPlaylist);
                        self.scroll = 0;
                    }
                    Action::Previous => command(Command::Previous),
                    Action::PlayPause => command(Command::PlayPause),
                    Action::Next => command(Command::Next),
                }
            }
            Event::DragEnd | Event::None => {}
        }
        None
    }

    /// Redrawn when the player changes too (a new song, another playlist).
    pub async fn frame(&mut self, display: &mut Display, dirty: &mut bool) {
        let changed = crate::music::CHANGED.load(Relaxed);
        if core::mem::take(dirty) || changed != self.seen {
            self.seen = changed;
            let count = crate::music::now(|n| n.count);
            if self.scroll >= count {
                self.scroll = music::page_of(count.saturating_sub(1));
            }
            draw(&mut display.back_buffer(), self.scroll, self.press.map(|(t, _)| t));
            super::present(display).await;
        } else {
            super::tick().await;
        }
    }
}

/// The song list from `scroll`, and what is playing.
fn draw(fb: &mut FrameBuffer<'_>, scroll: usize, pressed: Option<music::Target>) {
    // Copied out of the player's lock: drawing takes milliseconds.
    let mut names = [crate::files::TrackName::EMPTY; music::PAGE];
    let n = crate::music::names(scroll, &mut names);
    let shown: [&str; music::PAGE] = core::array::from_fn(|i| names.get(i).map_or("", |t| t.title()));
    let mut title = heapless::String::<{ crate::files::UPLOAD_NAME_MAX }>::new();
    let mut playlist = heapless::String::<{ crate::files::FOLDER_MAX }>::new();
    let (state, playlists, track, count, shuffle) = crate::music::now(|n| {
        let _ = title.push_str(n.title);
        let _ = playlist.push_str(n.playlist);
        (n.music, n.playlists, n.track, n.count, n.shuffle)
    });
    let mut subtitle = Summary::new();
    match count {
        0 => subtitle.set(format_args!("{}", playlist.as_str())),
        1 => subtitle.set(format_args!("{}, 1 song", playlist.as_str())),
        n => subtitle.set(format_args!("{}, {} songs", playlist.as_str(), n)),
    }
    let model = music::Model {
        names: shown.get(..n).unwrap_or(&[]),
        total: count,
        scroll,
        current: (count > 0).then_some(track),
        music: state,
        title: &title,
        subtitle: subtitle.as_str(),
        playlist: &playlist,
        playlists,
        shuffle,
        pressed,
    };
    music::draw(&mut super::canvas(fb), &model);
}

/// The song list's layout for a tap (names are not needed to hit-test).
fn target(scroll: usize, x: i32, y: i32) -> Option<(music::Target, music::Action)> {
    let blanks = [""; music::PAGE];
    let (state, playlists, count) = crate::music::now(|n| (n.music, n.playlists, n.count));
    let shown = count.saturating_sub(scroll).min(music::PAGE);
    let model = music::Model {
        names: blanks.get(..shown).unwrap_or(&[]),
        total: count,
        scroll,
        current: None,
        music: state,
        title: "",
        subtitle: "",
        playlist: "",
        playlists,
        shuffle: false,
        pressed: None,
    };
    music::target(&model, x, y).map(|t| (t, music::action(&model, t)))
}
