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
//! Phase 3+: `PicoZeldaLive` owns a `PicoZeldaGame` (game state + mutable
//! map copy + entity pool) and wires `draw()` to the real `draw_map`
//! renderer path.  Button input feeds the game's `btn_held`/`btn_prev`
//! bitmask; `tick()` advances the animation toggle.

pub mod data;
pub mod game;
mod player;
mod entities;
mod world;

use crate::celeste::renderer::{Pico8Screen, Pico8State, ScreenTarget};
use crate::host::{HostRequest, UpdateOutput};
use crate::input::ButtonAction;
use crate::plugin::GameControls;
use game::{PicoZeldaGame, PicoZeldaSaveData};

/// Only resident while PicoZelda is the active game.
pub struct PicoZeldaLive {
    pico8: Pico8State,
    game: PicoZeldaGame,
    /// Set when `game.save` has been mutated and needs to be persisted.
    save_dirty: bool,
}

impl PicoZeldaLive {
    pub fn new(save: &PicoZeldaSaveData) -> Self {
        let has_save = save.has_save != 0;
        let mut s = Self {
            pico8: Pico8State::new(),
            game: PicoZeldaGame::new(),
            save_dirty: false,
        };
        if has_save {
            s.game.save = *save;
        }
        s.game.startgame(has_save);
        s
    }

    /// Drain a pending save (if `game.save` was mutated since last drain).
    pub fn take_pending_save(&mut self) -> Option<PicoZeldaSaveData> {
        if self.save_dirty {
            self.save_dirty = false;
            Some(self.game.save)
        } else {
            None
        }
    }

    pub fn is_frozen(&self) -> bool {
        false
    }

    pub fn visual_key(&self, _now_ms: u64) -> u64 {
        self.game.stamp as u64
    }

    pub fn stamp(&self) -> u32 {
        self.game.stamp
    }

    /// Convert `GameControls` to the PICO-8 button bitmask used by the game.
    /// PICO-8 layout: 0=left, 1=right, 2=up, 3=down, 4=O (jump/interact), 5=X (attack/use)
    fn controls_to_bits(c: &GameControls) -> u8 {
        let mut b = 0u8;
        if c.raw.left  { b |= 1 << 0; }
        if c.raw.right { b |= 1 << 1; }
        if c.raw.up    { b |= 1 << 2; }
        if c.raw.down  { b |= 1 << 3; }
        if c.raw.a     { b |= 1 << 4; }
        if c.raw.b     { b |= 1 << 5; }
        b
    }

    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        if c.back == ButtonAction::Pressed {
            return UpdateOutput {
                redraw: false,
                request: HostRequest::Quit,
            };
        }
        let bits = Self::controls_to_bits(c);
        self.game.btn_prev = self.game.btn_held;
        self.game.btn_held = bits;
        UpdateOutput {
            redraw: false,
            request: HostRequest::None,
        }
    }

    pub fn tick(&mut self, _now_ms: u64) -> HostRequest {
        let save_before = self.game.save;
        self.game.stamp = self.game.stamp.wrapping_add(1);
        self.game.tick_anim();
        self.game.game_update();
        if self.game.save != save_before {
            self.save_dirty = true;
        }
        HostRequest::None
    }

    /// Draw the current room: clear, map tiles, entities, player, HUD.
    pub fn draw(&mut self, target: ScreenTarget<'_>) {
        let mut screen = Pico8Screen::with_target(&mut self.pico8, target)
            .with_gfx(data::GFX_DATA);
        self.game.game_draw(&mut screen);
    }
}

impl Default for PicoZeldaLive {
    fn default() -> Self {
        Self::new(&PicoZeldaSaveData::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handle_input_back_requests_quit() {
        let mut live = PicoZeldaLive::new(&PicoZeldaSaveData::default());
        let mut c = GameControls::default();
        c.back = ButtonAction::Pressed;
        let out = live.handle_input(&c);
        assert!(matches!(out.request, HostRequest::Quit));
    }

    #[test]
    fn tick_advances_stamp() {
        let mut live = PicoZeldaLive::new(&PicoZeldaSaveData::default());
        assert_eq!(live.game.stamp, 0);
        live.tick(0);
        live.tick(17);
        assert_eq!(live.game.stamp, 2);
    }

    #[test]
    fn is_frozen_is_always_false() {
        let live = PicoZeldaLive::new(&PicoZeldaSaveData::default());
        assert!(!live.is_frozen());
    }

    #[test]
    fn controls_to_bits_maps_raw() {
        let mut c = GameControls::default();
        c.raw.left = true;
        c.raw.up = true;
        c.raw.a = true;
        let bits = PicoZeldaLive::controls_to_bits(&c);
        // bit 0=left, bit 2=up, bit 4=O
        assert_eq!(bits, 0b0001_0101);
    }

    #[test]
    fn no_pending_save_initially() {
        let mut live = PicoZeldaLive::new(&PicoZeldaSaveData::default());
        assert!(live.take_pending_save().is_none());
    }

    #[test]
    fn new_with_existing_save_loads_correctly() {
        let save = PicoZeldaSaveData::new_game();
        let live = PicoZeldaLive::new(&save);
        assert_eq!(live.game.save.has_save, 1);
        assert_eq!(live.game.save.maxhp, 3);
    }

    #[test]
    fn take_pending_save_drains_once() {
        let mut live = PicoZeldaLive::new(&PicoZeldaSaveData::default());
        live.save_dirty = true;
        assert!(live.take_pending_save().is_some());
        assert!(live.take_pending_save().is_none());
    }

    #[test]
    fn no_save_sentinel_starts_fresh_game() {
        let save = PicoZeldaSaveData::default();
        assert_eq!(save.has_save, 0, "sentinel: no flash data");
        let live = PicoZeldaLive::new(&save);
        assert_eq!(live.game.save.has_save, 1, "fresh game sets has_save=1");
        assert_eq!(live.game.save.maxhp, 3);
    }
}
