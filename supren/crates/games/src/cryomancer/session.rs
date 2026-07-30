/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Host lifecycle for Cryomancer.

use crate::host::{HostRequest, UpdateOutput};
use crate::input::ButtonAction;
use crate::pico8::Pico8;
use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};
use crate::plugin::GameControls;

use super::{CryomancerGame, CryomancerSaveData, data};

pub struct CryomancerLive {
    pub pico8: Pico8State,
    pub game: CryomancerGame,
    save: CryomancerSaveData,
    save_dirty: bool,
    last_tick_ms: Option<u64>,
    tick_accum: u32,
}

impl CryomancerLive {
    pub fn new(save: &CryomancerSaveData) -> Self {
        Self {
            pico8: Pico8State::new(),
            game: CryomancerGame::new(save),
            save: *save,
            save_dirty: false,
            last_tick_ms: None,
            tick_accum: 0,
        }
    }

    pub fn take_pending_save(&mut self) -> Option<CryomancerSaveData> {
        if self.save_dirty {
            self.save_dirty = false;
            Some(self.save)
        } else {
            None
        }
    }

    pub fn is_frozen(&self) -> bool {
        false
    }
    pub fn stamp(&self) -> u32 {
        self.game.stamp
    }
    pub fn visual_key(&self, _now_ms: u64) -> u64 {
        self.game.stamp as u64
    }

    fn controls_to_bits(c: &GameControls) -> u8 {
        let mut bits = 0;
        if c.raw.left {
            bits |= 1 << 0;
        }
        if c.raw.right {
            bits |= 1 << 1;
        }
        if c.raw.up {
            bits |= 1 << 2;
        }
        if c.raw.down {
            bits |= 1 << 3;
        }
        if c.raw.a {
            bits |= 1 << 4;
        }
        if c.raw.b {
            bits |= 1 << 5;
        }
        bits
    }

    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        if c.back == ButtonAction::Pressed {
            return UpdateOutput {
                redraw: false,
                request: HostRequest::Quit,
            };
        }
        self.game.set_buttons(Self::controls_to_bits(c));
        UpdateOutput {
            redraw: true,
            request: HostRequest::None,
        }
    }

    pub fn tick(&mut self, now_ms: u64, save: &mut CryomancerSaveData) -> HostRequest {
        // Cryomancer cart defines `_update`, not `_update60`; PICO-8 runs it
        // at exactly 30 Hz. Keep fractional milliseconds in accumulator.
        let previous = self.last_tick_ms.replace(now_ms).unwrap_or(now_ms);
        let elapsed = now_ms.saturating_sub(previous).min(250) as u32;
        self.tick_accum = self.tick_accum.saturating_add(elapsed * 30);
        let mut frames = 0;
        while self.tick_accum >= 1_000 && frames < 4 {
            self.tick_accum -= 1_000;
            let before = *save;
            self.game.tick(save);
            self.save = *save;
            if *save != before {
                self.save_dirty = true;
            }
            frames += 1;
        }
        HostRequest::None
    }

    pub fn draw(&mut self, target: ScreenTarget<'_>) {
        let mut screen = Pico8Screen::with_target(&mut self.pico8, target)
            .with_gfx(data::GFX_DATA)
            .with_map(
                data::MAP_DATA,
                data::SPRITE_FLAGS,
                data::MAP_W as i32,
                data::MAP_H as i32,
            );
        while let Some(id) = self.game.take_sfx() {
            screen.sfx(id as i32);
        }
        while let Some((track, fade, mask)) = self.game.take_music() {
            screen.music(track as i32, fade as i32, mask as i32);
        }
        self.game.draw(&mut screen);
    }
}
