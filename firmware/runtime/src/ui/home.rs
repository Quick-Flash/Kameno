/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Home: the apps and the music card.

use core::fmt::Write;
use core::sync::atomic::Ordering::Relaxed;

use frame_ui::screens::home::{self, App, Target};
use frame_ui::screens::wifi::{Link, light};
use frame_ui::touch::Event;
use platform::board::{Display, FrameBuffer};

use super::{Input, Mode};
use crate::storage::card::Summary;
use crate::media::music::{Command, command};

#[derive(Default)]
pub struct Screen {
    press: Option<Target>,
    /// The player's and the network's state last drawn.
    seen: (u32, u32),
}

impl Screen {
    pub fn touch(&mut self, input: &Input, dirty: &mut bool) -> Option<Mode> {
        match input.event {
            Event::Down => {
                let (music, playlists) = crate::media::music::now(|n| (n.music, n.playlists));
                let model = home::Model { details: [""; 4], subtitle: "", light: 0, music, title: "", playlist: "", playlists, pressed: None };
                let (x, y) = input.at();
                self.press = home::target(&model, x, y);
                *dirty = true;
            }
            Event::Drag => *dirty |= self.press.take().is_some(),
            Event::Tap => {
                let target = self.press.take()?;
                *dirty = true;
                match target {
                    Target::App(App::Photos) => return Some(Mode::Photo),
                    Target::App(App::Games) => return Some(Mode::Library),
                    Target::App(App::Scores) => return Some(Mode::Scores),
                    Target::App(App::Recipes) => return Some(Mode::Recipes),
                    Target::App(App::Settings) => return Some(Mode::Settings),
                    Target::Music => return Some(Mode::Music),
                    Target::Wifi => return Some(Mode::Wifi),
                    Target::Sleep => return Some(Mode::Sleep),
                    Target::PlayPause => command(Command::PlayPause),
                    Target::Next => command(Command::Next),
                    Target::Playlist => command(Command::NextPlaylist),
                }
            }
            Event::DragEnd | Event::None => {}
        }
        None
    }

    pub async fn frame(&mut self, display: &mut Display, dirty: &mut bool) {
        let changed = (crate::media::music::CHANGED.load(Relaxed), crate::network::wifi::CHANGED.load(Relaxed));
        if core::mem::take(dirty) || changed != self.seen {
            self.seen = changed;
            draw(&mut display.back_buffer(), self.press);
            super::present(display).await;
        } else {
            super::tick().await;
        }
    }
}

fn draw(fb: &mut FrameBuffer<'_>, pressed: Option<home::Target>) {
    let mut subtitle = Summary::new();
    super::battery::write_level(&mut subtitle);
    let light = crate::network::wifi::link(|link| {
        let _ = match *link {
            Link::Starting => subtitle.write_str("Wi-Fi is starting"),
            Link::Joining(ssid) => write!(subtitle, "Joining {ssid}..."),
            Link::Connected { ssid, address } => write!(subtitle, "{ssid}   {address}"),
            Link::Own { missed: "", .. } => subtitle.write_str("No Wi-Fi yet. Tap here to set it up"),
            Link::Own { missed, .. } => write!(subtitle, "Not connected to {missed}. Tap for help"),
            Link::Broken => subtitle.write_str("Wi-Fi does not work"),
        };
        light(link)
    });
    let photos = crate::media::photo::GALLERY.lock(|g| g.borrow().count);
    let mut photo_line = Summary::new();
    match photos {
        0 => photo_line.set(format_args!("No photos yet")),
        1 => photo_line.set(format_args!("1 photo")),
        n => photo_line.set(format_args!("{n} photos")),
    }
    // Copied out of the player's lock: drawing takes milliseconds.
    let mut title = heapless::String::<{ crate::storage::files::UPLOAD_NAME_MAX }>::new();
    let mut playlist = heapless::String::<{ crate::storage::files::FOLDER_MAX }>::new();
    let (music, playlists) = crate::media::music::now(|n| {
        let _ = title.push_str(n.title);
        let _ = playlist.push_str(n.playlist);
        (n.music, n.playlists)
    });
    let model = home::Model {
        details: [photo_line.as_str(), "Your library", "Step by step", "Keep score"],
        subtitle: subtitle.as_str(),
        light,
        music,
        title: &title,
        playlist: &playlist,
        playlists,
        pressed,
    };
    home::draw(&mut super::canvas(fb), &model);
}
