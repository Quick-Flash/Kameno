/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Fissure Blade — a 1:1 port of the PICO-8 game by Abhi Sundu: a
//! single-screen, room-based, top-down Zelda-like boss-rush action game.
//! 4-directional melee/ranged combat, checkpoints, three multi-attack
//! bosses (a mechanical ape, a teleporting wizard, and a sword-wielding
//! finale boss fought twice), light dialogue/cutscenes.
//!
//! Same fantasy console as Celeste/Celeste2/PicoZelda/Just One
//! Boss/Blood Moon (PICO-8), so this reuses `crate::pico8::Pico8` and
//! `crate::pico8::renderer` directly. See
//! `/home/quickflash/.claude/plans/greedy-meandering-snail.md` (at time
//! of writing) / the `project-fissure-blade-port` memory for the full
//! phased plan.
//!
//! **Phase 1 (skeleton & data) only** — `FissureBladeGame` has no real
//! gameplay yet; `tick`/`draw` are placeholders. See `data.rs`'s module
//! doc for the cart-data provenance (extracted from `fissure_blade.p8.png`,
//! not the `.p8` text export, which is missing two boss encounters).

pub mod bosses;
pub mod camera;
pub mod cutscenes;
pub mod data;
pub mod entity;
pub mod npcs;
pub mod player;
pub mod save;
pub mod world;

/// `main.lua`'s global `difficulty` ("normal"/"easy"), toggled via a
/// PICO-8 pause-menu `menuitem()` — per-run only, never persisted (the
/// source never saves it via `cartdata`, so neither does this port).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Difficulty {
    #[default]
    Normal,
    Easy,
}

use crate::host::{HostRequest, UpdateOutput};
use crate::input::ButtonAction;
use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};
use crate::plugin::GameControls;
use save::FissureBladeSaveData;

/// Placeholder for the real game state (world/player/bosses), filled in
/// by later phases. Only owns the save data for now.
pub struct FissureBladeGame {
    pub save: FissureBladeSaveData,
    pub stamp: u32,
}

impl FissureBladeGame {
    pub fn new(save: FissureBladeSaveData) -> Self {
        Self { save, stamp: 0 }
    }
}

/// Only resident while Fissure Blade is the active game.
pub struct FissureBladeLive {
    pico8: Pico8State,
    game: FissureBladeGame,
    /// Snapshot of `game.save` as of the last `take_pending_save` drain —
    /// compared against the live value to decide whether a write is due
    /// (same pattern as `balmung::BalmungLive::last_saved`), rather than
    /// threading a manual dirty flag through every save-mutating call site.
    last_saved: FissureBladeSaveData,
    next_tick_ms: Option<u64>,
}

impl FissureBladeLive {
    pub fn new(save: &FissureBladeSaveData) -> Self {
        Self {
            pico8: Pico8State::new(),
            game: FissureBladeGame::new(*save),
            last_saved: *save,
            next_tick_ms: None,
        }
    }

    /// Drains the save if it's changed since the last drain.
    pub fn take_pending_save(&mut self) -> Option<FissureBladeSaveData> {
        if self.game.save != self.last_saved {
            self.last_saved = self.game.save;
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

    /// `main.lua` defines plain `_update()`, not `_update60()`, so this
    /// runs at PICO-8's default 30 Hz — matches Celeste/PicoZelda's own
    /// `FRAME_MS`, not Blood Moon's 60 Hz (that cart explicitly overrides
    /// the rate; this one doesn't).
    pub fn tick(&mut self, now_ms: u64) -> HostRequest {
        const FRAME_MS: u64 = 33;
        const MAX_CATCHUP_FRAMES: u8 = 4;

        let mut deadline = *self.next_tick_ms.get_or_insert(now_ms + FRAME_MS);
        let mut caught_up = 0;
        while now_ms >= deadline && caught_up < MAX_CATCHUP_FRAMES {
            self.game.stamp = self.game.stamp.wrapping_add(1);
            deadline += FRAME_MS;
            caught_up += 1;
        }
        if now_ms >= deadline {
            deadline = now_ms + FRAME_MS;
        }
        self.next_tick_ms = Some(deadline);
        HostRequest::None
    }

    pub fn draw(&mut self, target: ScreenTarget<'_>) {
        let _screen = Pico8Screen::with_target(&mut self.pico8, target)
            .with_gfx(data::GFX_DATA)
            .with_map(
                data::TILEMAP_DATA,
                data::TILE_FLAGS,
                data::MAP_W as i32,
                data::MAP_H as i32,
            );
    }
}

impl Default for FissureBladeLive {
    fn default() -> Self {
        Self::new(&FissureBladeSaveData::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handle_input_back_requests_quit() {
        let mut live = FissureBladeLive::default();
        let mut c = GameControls::default();
        c.back = ButtonAction::Pressed;
        let out = live.handle_input(&c);
        assert!(matches!(out.request, HostRequest::Quit));
    }

    #[test]
    fn tick_advances_stamp_at_fixed_30hz_rate_independent_of_poll_rate() {
        let mut live = FissureBladeLive::default();
        assert_eq!(live.game.stamp, 0);
        live.tick(0);
        assert_eq!(live.game.stamp, 0, "first call only arms the deadline");
        live.tick(1);
        live.tick(10);
        assert_eq!(
            live.game.stamp, 0,
            "polling faster than 30hz must not advance"
        );
        live.tick(33);
        assert_eq!(live.game.stamp, 1);
    }

    #[test]
    fn tick_catches_up_after_a_stall_but_caps() {
        let mut live = FissureBladeLive::default();
        live.tick(0);
        live.tick(10_000);
        assert_eq!(live.game.stamp, 4, "must cap at MAX_CATCHUP_FRAMES");
    }

    #[test]
    fn no_pending_save_initially() {
        let mut live = FissureBladeLive::default();
        assert!(live.take_pending_save().is_none());
    }

    #[test]
    fn pending_save_drains_once_after_a_mutation() {
        let mut live = FissureBladeLive::default();
        live.game.save.current_hp -= 5;
        assert!(live.take_pending_save().is_some());
        assert!(live.take_pending_save().is_none());
    }
}
