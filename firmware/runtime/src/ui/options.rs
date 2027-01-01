/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The menu of the running game (`frame_ui::screens::options`).

use core::sync::atomic::Ordering::Acquire;

use frame_ui::screens::library;
use frame_ui::screens::options::{self, Model, Target};
use frame_ui::touch::Event;
use log::warn;
use platform::board::Display;
use platform::gamepad::{Port, port};

use super::{Input, Mode};
use crate::board_settings::{update_and_queue_game_settings, update_and_queue_global_settings, update_and_queue_hardware_settings};
use crate::storage::files::GameSystem;
use crate::settings::storage::get_cached_app_cache;

#[derive(Default)]
pub struct Screen {
    press: Option<Target>,
    /// What the slider under the finger is at, applied when it lifts.
    preview: Option<u8>,
    /// The registry's update last drawn.
    seen: usize,
    /// The link cable's state last drawn.
    link: Option<options::Link>,
    /// The controller last drawn.
    port: Option<Port>,
    /// Tuning its sticks.
    sticks: Option<super::sticks::Screen>,
}

impl Screen {
    /// The sticks are being tuned: they do nothing else.
    pub fn takes_pad(&self) -> bool {
        self.sticks.is_some()
    }

    pub async fn touch(&mut self, input: &Input, dirty: &mut bool) -> Option<Mode> {
        if let Some(sticks) = &mut self.sticks {
            let stay = match port() {
                Port::Pad(pad, _) => sticks.update(input, pad, dirty).await,
                _ => false,
            };
            if !stay {
                self.sticks = None;
                *dirty = true;
            }
            return None;
        }
        let (x, y) = input.at();
        match input.event {
            Event::Down => {
                self.press = self.model("", |m| options::target(m, x, y));
                self.preview = self.press.and_then(|t| options::slid(t, x));
                *dirty = true;
            }
            Event::Drag | Event::None => {
                if input.held() && self.preview.is_some() {
                    let preview = self.press.and_then(|t| options::slid(t, x));
                    *dirty |= preview != self.preview;
                    self.preview = preview;
                } else if input.event == Event::Drag {
                    *dirty |= self.press.take().is_some();
                }
            }
            Event::Tap | Event::DragEnd => {
                let (target, value) = (self.press.take()?, self.preview.take());
                *dirty = true;
                if target == Target::Sticks {
                    self.sticks = Some(super::sticks::Screen::default());
                    return None;
                }
                return apply(target, value).await;
            }
        }
        None
    }

    pub async fn frame(&mut self, display: &mut Display, dirty: &mut bool) {
        let updates = crate::settings::storage::CACHE_UPDATE_COUNT.load(Acquire);
        let link = link();
        let port = port();
        // Its sticks never rest quite still: they matter only while tuned.
        let pad = |p: Port| matches!(p, Port::Pad(..));
        let moved = self.port.replace(port).is_none_or(|before| if self.sticks.is_some() { before != port } else { pad(before) != pad(port) });
        if !core::mem::take(dirty) && updates == self.seen && link == self.link && !moved {
            return super::tick().await;
        }
        self.seen = updates;
        self.link = link;
        if let (Some(sticks), Port::Pad(pad, state)) = (&self.sticks, port) {
            return sticks.frame(display, pad, state.axes).await;
        }
        let file = crate::games::running_file();
        let mut buf = [0u8; 64];
        let game = file.as_ref().map_or("Game", |f| library::title(f.as_str().as_bytes(), &mut buf));
        self.model(game, |m| options::draw(&mut super::canvas(&mut display.back_buffer()), m));
        super::present(display).await;
    }

    fn model<R>(&self, game: &str, f: impl FnOnce(&Model<'_>) -> R) -> R {
        let cache = get_cached_app_cache();
        let system = crate::games::running_system();
        let set = |t: Target, saved: u8| self.preview.filter(|_| self.press == Some(t)).unwrap_or(saved);
        f(&Model {
            game,
            brightness: set(Target::Brightness, cache.global_settings.backlight),
            volume: set(Target::Volume, cache.global_settings.volume),
            palette: (system == Some(GameSystem::GameBoy) && crate::games::gameboy::takes_palette()).then_some(cache.game_settings.gb_palette),
            gba_fit: (system == Some(GameSystem::Gba)).then_some(cache.hardware_settings.gba_fit == 1),
            link: link(),
            sticks: system == Some(GameSystem::Ps1) && matches!(port(), Port::Pad(..)),
            pressed: self.press,
        })
    }
}

/// The link cable, for a game that can have one.
fn link() -> Option<options::Link> {
    matches!(crate::games::running_system(), Some(GameSystem::GameBoy | GameSystem::Gba)).then(crate::games::link::shown)
}

/// Carry out a tap, or a slider let go at `value`; returns the screen it
/// leads to.
async fn apply(target: Target, value: Option<u8>) -> Option<Mode> {
    let result = match (target, value) {
        (Target::Back | Target::Resume, _) => return Some(Mode::Game),
        (Target::Games, _) => return Some(Mode::Library),
        (Target::Home, _) => return Some(Mode::Home),
        (Target::Brightness, Some(value)) => update_and_queue_global_settings(|s| s.backlight = value).await,
        (Target::Volume, Some(value)) => update_and_queue_global_settings(|s| s.volume = value).await,
        (Target::Palette(i), _) => update_and_queue_game_settings(|s| s.gb_palette = i).await,
        (Target::GbaFit(on), _) => update_and_queue_hardware_settings(|s| s.gba_fit = u8::from(on)).await,
        (Target::Link(on), _) => {
            crate::games::link::set_wanted(on);
            return None;
        }
        (Target::Brightness | Target::Volume, None) | (Target::Sticks, _) => return None,
    };
    if result.is_err() {
        warn!("options: write rejected");
    }
    None
}
