/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Blood Moon — a 1:1 port of "Bram: Blood Moon" by 8192 Games (a PICO-8
//! Zelda-like action-adventure: demon hunter Bram vs. Lord Raltus across
//! the city of Z'Oular and its dungeons, sword/bomb/arrow/fire/dash
//! combat, secrets, 4 bosses, 3-slot save system).
//!
//! Same fantasy console as Celeste/PicoZelda (PICO-8), so this reuses
//! `celeste::pico8::Pico8` and `celeste::renderer` directly. See
//! `FOSS-games-source/blood-moon-master/BLOODMOON_PORT_PLAN.md` for the
//! full phased plan and the verified memory-map this port is built from.
//!
//! Fully playable end-to-end: `state::game_update` drives the whole game
//! state machine (title, gameplay, room transitions, bosses, pause,
//! cutscenes, game over) and `draw::draw` renders every screen. What's
//! left is Phase 10 (save integration exercised through the host layer)
//! and Phase 11 (polish/broad playthrough testing) — see
//! `FOSS-games-source/blood-moon-master/BLOODMOON_PORT_PLAN.md`.

pub mod bosses;
pub mod data;
pub mod draw;
pub mod entities;
pub mod game;
pub mod player;
pub mod state;
pub mod world;

use crate::celeste::renderer::{Pico8Screen, Pico8State, ScreenTarget};
use crate::host::{HostRequest, UpdateOutput};
use crate::input::ButtonAction;
use crate::plugin::GameControls;
use game::{BloodMoonGame, BloodMoonSaveSlots};

/// Only resident while Blood Moon is the active game.
pub struct BloodMoonLive {
    pico8: Pico8State,
    game: BloodMoonGame,
    save_dirty: bool,
    next_tick_ms: Option<u64>,
}

impl BloodMoonLive {
    pub fn new(slots: &BloodMoonSaveSlots) -> Self {
        Self {
            pico8: Pico8State::new(),
            game: BloodMoonGame::new(*slots),
            save_dirty: false,
            next_tick_ms: None,
        }
    }

    /// Drain a pending save (if the active slot was mutated since last
    /// drain) — the *whole* `BloodMoonSaveSlots` (all 3 slots), matching
    /// how `ArduventureSaveSlots`/`CelesteSaveSlots` persist: one flash
    /// entry for every slot together, not per-slot entries.
    pub fn take_pending_save(&mut self) -> Option<BloodMoonSaveSlots> {
        if self.save_dirty {
            self.save_dirty = false;
            Some(self.game.slots)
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

    /// PICO-8 layout: 0=left, 1=right, 2=up, 3=down, 4=❎ (attack), 5=🅾️ (use
    /// item) — matches the manual's control diagram (dpad move, X=attack,
    /// O=use item) and `move(this)`'s own `btn(0..3)` reads. Bit 6 is the
    /// dedicated pause/menu button `poke(0x5f30,1)` remaps `btn(6)` to
    /// (`pause()`'s own entry/exit condition) — this codebase's `start`
    /// control fills that same role.
    fn controls_to_bits(c: &GameControls) -> u8 {
        let mut b = 0u8;
        if c.raw.left {
            b |= 1 << 0;
        }
        if c.raw.right {
            b |= 1 << 1;
        }
        if c.raw.up {
            b |= 1 << 2;
        }
        if c.raw.down {
            b |= 1 << 3;
        }
        if c.raw.a {
            b |= 1 << 4;
        }
        if c.raw.b {
            b |= 1 << 5;
        }
        if c.start != ButtonAction::None && c.start != ButtonAction::Released {
            b |= 1 << 6;
        }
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

    /// Steps the simulation at PICO-8's fixed **60 Hz** `_update60()` rate
    /// (`blood_moon.p8:84` — this cart overrides the default 30 Hz update,
    /// unlike PicoZelda/Celeste, which never do). Getting this constant
    /// right from the start matters: PicoZelda's own port ran 2-4x too
    /// fast for several rounds before its fixed-accumulator tick was
    /// corrected to match its *actual* update rate — this cart names its
    /// rate directly in the function itself, removing that ambiguity.
    /// `17` (not `16`) is the closer single-integer-ms approximation of
    /// 1000/60 = 16.67 (17ms/frame = 58.8 Hz, vs 16ms/frame = 62.5 Hz —
    /// 58.8 is closer to 60 than 62.5 is).
    pub fn tick(&mut self, now_ms: u64) -> HostRequest {
        const FRAME_MS: u64 = 17;
        const MAX_CATCHUP_FRAMES: u8 = 4;

        let mut deadline = *self.next_tick_ms.get_or_insert(now_ms + FRAME_MS);
        let mut caught_up = 0;
        while now_ms >= deadline && caught_up < MAX_CATCHUP_FRAMES {
            let slots_before = self.game.slots;
            self.game.stamp = self.game.stamp.wrapping_add(1);
            state::game_update(&mut self.game);
            // Consume the input edge after the frame that observed it —
            // see `PicoZeldaLive::tick`'s identical fix for why: without
            // this, a single physical press replays as freshly-pressed
            // (`btnp`) on every catch-up iteration, not just the first.
            self.game.btn_prev = self.game.btn_held;
            if self.game.slots != slots_before {
                self.save_dirty = true;
            }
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
        let mut screen = Pico8Screen::with_target(&mut self.pico8, target).with_gfx(data::GFX_DATA);
        draw::draw(&mut screen, &mut self.game);
    }
}

impl Default for BloodMoonLive {
    fn default() -> Self {
        Self::new(&BloodMoonSaveSlots::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handle_input_back_requests_quit() {
        let mut live = BloodMoonLive::new(&BloodMoonSaveSlots::default());
        let mut c = GameControls::default();
        c.back = ButtonAction::Pressed;
        let out = live.handle_input(&c);
        assert!(matches!(out.request, HostRequest::Quit));
    }

    #[test]
    fn tick_advances_stamp_at_fixed_60hz_rate_independent_of_poll_rate() {
        let mut live = BloodMoonLive::new(&BloodMoonSaveSlots::default());
        assert_eq!(live.game.stamp, 0);
        live.tick(0);
        assert_eq!(live.game.stamp, 0, "first call only arms the deadline");
        live.tick(1);
        live.tick(10);
        assert_eq!(
            live.game.stamp, 0,
            "polling faster than 60hz must not advance"
        );
        live.tick(17);
        assert_eq!(live.game.stamp, 1);
    }

    #[test]
    fn tick_catches_up_after_a_stall_but_caps_and_resyncs() {
        let mut live = BloodMoonLive::new(&BloodMoonSaveSlots::default());
        live.tick(0);
        live.tick(10_000);
        assert_eq!(live.game.stamp, 4, "must cap at MAX_CATCHUP_FRAMES");
    }

    #[test]
    fn is_frozen_is_always_false() {
        let live = BloodMoonLive::new(&BloodMoonSaveSlots::default());
        assert!(!live.is_frozen());
    }

    #[test]
    fn no_pending_save_initially() {
        let mut live = BloodMoonLive::new(&BloodMoonSaveSlots::default());
        assert!(live.take_pending_save().is_none());
    }

    #[test]
    fn tick_drives_the_boot_sequence_from_title_all_the_way_to_playing() {
        let mut slots = BloodMoonSaveSlots::default();
        slots.slots[0] = Some(game::BloodMoonSaveData::new_game());
        let mut live = BloodMoonLive::new(&slots);
        let mut now: u64 = 0;
        live.tick(now); // arms the deadline, no frame consumed yet

        // Press O: selects slot 0. An existing save skips the intro
        // cutscene, going straight into the 16+16-frame transition wipe.
        let mut press_o = GameControls::default();
        press_o.raw.b = true;
        live.handle_input(&press_o);
        now += 17;
        live.tick(now);
        assert!(matches!(
            live.game.game_state,
            game::GameState::TransitionOut { .. }
        ));

        // Release, then just let ticks run through both 16-step wipes.
        live.handle_input(&GameControls::default());
        for _ in 0..40 {
            now += 17;
            live.tick(now);
        }
        assert!(
            matches!(live.game.game_state, game::GameState::Playing),
            "must reach Playing after both transition wipes, got {:?}",
            live.game.game_state
        );
        assert!(live.game.pl().is_some());
        assert_eq!(live.game.mx, 7, "new_game's own spawn room");
    }

    #[test]
    fn take_pending_save_reports_dirty_once_an_interactable_is_touched() {
        let mut slots = BloodMoonSaveSlots::default();
        slots.slots[0] = Some(game::BloodMoonSaveData::new_game());
        let mut live = BloodMoonLive::new(&slots);
        live.game.active_slot = Some(0);
        live.game.game_state = game::GameState::Playing;
        live.game.mx2 = live.game.mx;
        live.game.my2 = live.game.my;
        let idx = live
            .game
            .entities
            .add(entities::player(24.0, 32.0))
            .unwrap();
        live.game.entities.get_mut(idx).unwrap().hp = 3;
        let _ = live.game.entities.add(world::int(3, 4));

        live.tick(0);
        assert!(live.take_pending_save().is_none());
        live.tick(17);
        assert!(
            live.take_pending_save().is_some(),
            "touching the save trigger must dirty the active slot"
        );
        assert!(
            live.take_pending_save().is_none(),
            "must not report dirty twice for the same save"
        );
    }

    #[test]
    fn new_with_existing_save_loads_slots_but_none_active_yet() {
        let mut slots = BloodMoonSaveSlots::default();
        slots.slots[1] = Some(game::BloodMoonSaveData::new_game());
        let live = BloodMoonLive::new(&slots);
        // The title screen's slot-select loop (Phase 5+) is what picks
        // `active_slot` — a fresh `BloodMoonLive` must not assume slot 0.
        assert_eq!(live.game.active_slot, None);
        assert_eq!(live.game.slots.slots[1].unwrap().mhp, 3);
    }
}
