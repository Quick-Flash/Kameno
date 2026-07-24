/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! PicoZelda — a 1:1 port of "pico zelda" by thesebonesalone (a PICO-8
//! Zelda-like action-adventure: overworld + 3 dungeons, room-based
//! scrolling, sword combat, items, 2 bosses, save system).
//!
//! Same fantasy console as Celeste (PICO-8), so this reuses
//! `celeste::pico8::Pico8` and `celeste::renderer` directly rather than
//! writing a new platform layer (contrast with Balmung, a genuinely
//! different console, TIC-80). See
//! `FOSS-games-source/picozelda-master/PICOZELDA_PORT_PLAN.md` for the
//! full phased plan.
//!
//! Phase 1 (this module): skeleton only. `PicoZeldaLive` is a stub —
//! quits on Back, fills the screen with a placeholder color via the
//! real Celeste renderer plumbing (`Pico8State`/`Pico8Screen`/
//! `ScreenTarget`), proving the wiring out ahead of real game logic.

pub mod data;

use crate::celeste::Pico8;
use crate::celeste::renderer::{Pico8Screen, Pico8State, ScreenTarget};
use crate::host::{HostRequest, UpdateOutput};
use crate::input::ButtonAction;
use crate::plugin::GameControls;

/// Only resident while PicoZelda is the active game.
pub struct PicoZeldaLive {
    pico8: Pico8State,
    frame: u64,
}

impl PicoZeldaLive {
    pub fn new() -> Self {
        Self {
            pico8: Pico8State::new(),
            frame: 0,
        }
    }

    pub fn is_frozen(&self) -> bool {
        false
    }

    pub fn visual_key(&self, _now_ms: u64) -> u64 {
        self.frame
    }

    pub fn stamp(&self) -> u32 {
        self.frame as u32
    }

    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        if c.back == ButtonAction::Pressed {
            return UpdateOutput {
                redraw: false,
                request: HostRequest::Quit,
            };
        }
        UpdateOutput {
            redraw: false,
            request: HostRequest::None,
        }
    }

    pub fn tick(&mut self, _now_ms: u64) -> HostRequest {
        self.frame = self.frame.wrapping_add(1);
        HostRequest::None
    }

    /// Placeholder draw — fills the native 128x128 canvas with a flat
    /// color through the real `Pico8` trait/renderer path. Replaced by
    /// real gameplay rendering once later phases land.
    pub fn draw(&mut self, target: ScreenTarget<'_>) {
        let mut screen = Pico8Screen::with_target(&mut self.pico8, target);
        screen.rectfill(0, 0, 127, 127, 1);
    }
}

impl Default for PicoZeldaLive {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handle_input_back_requests_quit() {
        let mut live = PicoZeldaLive::new();
        let mut c = GameControls::default();
        c.back = ButtonAction::Pressed;
        let out = live.handle_input(&c);
        assert!(matches!(out.request, HostRequest::Quit));
    }

    #[test]
    fn tick_advances_frame_counter() {
        let mut live = PicoZeldaLive::new();
        assert_eq!(live.frame, 0);
        live.tick(0);
        live.tick(17);
        assert_eq!(live.frame, 2);
    }

    #[test]
    fn is_frozen_is_always_false_in_the_stub() {
        let live = PicoZeldaLive::new();
        assert!(!live.is_frozen());
    }
}
