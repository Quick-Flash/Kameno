/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! PicoZelda — a 1:1 port of "pico zelda" by thesebonesalone (a PICO-8
//! Zelda-like action-adventure: overworld + 3 dungeons, room-based
//! scrolling, sword combat, items, 2 bosses, save system).
//!
//! Same fantasy console as Celeste (PICO-8), so this reuses
//! `crate::pico8::Pico8` and `crate::pico8::renderer` directly rather than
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
mod entities;
pub mod game;
mod player;
mod world;

use crate::host::{HostRequest, UpdateOutput};
#[cfg(test)]
use crate::input::ButtonAction;
use crate::input::apply_raw_menu_overrides;
use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};
use crate::plugin::GameControls;
use game::{PicoZeldaGame, PicoZeldaSaveData};

/// Only resident while PicoZelda is the active game.
pub struct PicoZeldaLive {
    pico8: Pico8State,
    game: PicoZeldaGame,
    /// Set when `game.save` has been mutated and needs to be persisted.
    save_dirty: bool,
    /// Wall-clock deadline (ms) for the next fixed-rate simulation step —
    /// see `tick`'s doc comment. `None` until the first `tick` call, same
    /// pattern as `celeste::CelesteGame::advance`/`BalmungLive::tick`.
    next_tick_ms: Option<u64>,
}

impl PicoZeldaLive {
    pub fn new(save: &PicoZeldaSaveData) -> Self {
        let has_save = save.has_save != 0;
        let mut s = Self {
            pico8: Pico8State::new(),
            game: PicoZeldaGame::new(),
            save_dirty: false,
            next_tick_ms: None,
        };
        if has_save {
            s.game.save = *save;
        }
        s.game.start_at_title(has_save);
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
    fn controls_to_bits(c: &GameControls, menu_active: bool) -> u8 {
        let mut raw = c.raw;
        if menu_active {
            apply_raw_menu_overrides(&mut raw, c.up, c.down, c.center, c.b, c.encoder);
        }
        let mut b = 0u8;
        if raw.left {
            b |= 1 << 0;
        }
        if raw.right {
            b |= 1 << 1;
        }
        if raw.up {
            b |= 1 << 2;
        }
        if raw.down {
            b |= 1 << 3;
        }
        if raw.a {
            b |= 1 << 4;
        }
        if raw.b {
            b |= 1 << 5;
        }
        b
    }

    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        if c.cancel_pressed() {
            return UpdateOutput {
                redraw: false,
                request: HostRequest::Quit,
            };
        }
        let menu_active = matches!(
            self.game.game_state,
            game::GameState::StartTitle | game::GameState::GameOver
        );
        let bits = Self::controls_to_bits(c, menu_active);
        self.game.btn_prev = self.game.btn_held;
        self.game.btn_held = bits;
        if c.b == crate::input::ButtonAction::Pressed
            && matches!(self.game.game_state, game::GameState::Playing)
        {
            self.game.pending_sfx = Some(0);
        }
        UpdateOutput {
            redraw: false,
            request: HostRequest::None,
        }
    }

    /// Steps the simulation at PICO-8's fixed 30 Hz `_update()` rate,
    /// independent of how often the caller polls. Every physics/timer
    /// constant in the port (enemy AI timers, projectile speeds, the
    /// animation toggle's frame count) assumes exactly one `game_update`/
    /// `tick_anim` call per 1/30 s of simulated time — the display's
    /// render/tick loop shares one `target_fps` setting (60-120 Hz) with
    /// every other game, so calling this once per *poll* (as an earlier
    /// pass here did, ignoring `now_ms` entirely) ran the whole game
    /// 2-4x too fast: animations, enemy attack timers, and projectile
    /// speed all scale directly with how often this is called. Same
    /// fixed-accumulator fix already applied to `CelesteGame::advance`
    /// and `BalmungLive::tick` in this codebase (30 Hz here, matching
    /// PICO-8's default `_update()` — the source never defines
    /// `_update60`).
    pub fn tick(&mut self, now_ms: u64) -> HostRequest {
        const FRAME_MS: u64 = 33; // 1000/30 Hz, matching PICO-8's own rate.
        const MAX_CATCHUP_FRAMES: u8 = 4;

        let mut deadline = *self.next_tick_ms.get_or_insert(now_ms + FRAME_MS);
        let mut caught_up = 0;
        while now_ms >= deadline && caught_up < MAX_CATCHUP_FRAMES {
            let save_before = self.game.save;
            self.game.stamp = self.game.stamp.wrapping_add(1);
            self.game.tick_anim();
            self.game.game_update();
            // Consume the input edge after the frame that observed it.
            // `handle_input` is not re-called between catch-up iterations,
            // so without this, a single physical button press would look
            // freshly-pressed (`btnp`) on *every* replayed frame in this
            // loop, not just the first — e.g. the same O press that closes
            // an NPC text box would still read as "just pressed" on the
            // next catch-up frame and immediately reopen a new one.
            self.game.btn_prev = self.game.btn_held;
            if self.game.save != save_before {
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

    /// Draw the current room: clear, map tiles, entities, player, HUD.
    pub fn draw(&mut self, target: ScreenTarget<'_>) {
        let mut screen = Pico8Screen::with_target(&mut self.pico8, target).with_gfx(data::GFX_DATA);
        self.game.game_draw(&mut screen);
    }

    fn take_audio_event(&mut self) -> Option<crate::plugin::GameAudioEvent> {
        self.game
            .pending_sfx
            .take()
            .map(crate::plugin::GameAudioEvent::PicoZeldaSfx)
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
    use game::{EntityKind, NpcAction};

    /// Regression test: closing an NPC dialogue box with O must not
    /// immediately reopen it, even when that close-press lands inside a
    /// `tick()` catch-up burst (a real scheduling stutter, or just running
    /// slightly behind real time, replays several simulated frames off one
    /// physical input sample since `handle_input` isn't re-called between
    /// catch-up iterations).
    ///
    /// Sequence, mirroring a real stutter: iteration 1 of the burst sees
    /// the dialogue open (`self.pause == true`) and, since O was just
    /// pressed and the box has been open long enough, `update_text` closes
    /// it (`picozelda.p8`'s own `newtext.update`: `btnp(🅾️) and
    /// this.x > 4`). Iteration 2, still inside the *same* `tick()` call,
    /// recomputes `self.pause` fresh from live entity state (matching
    /// `_update()`'s own per-frame recompute) — with the `Text` entity now
    /// gone, `self.pause` flips back to `false`, so `update_player`
    /// (hence `interaction()`) runs *this same iteration*. Without
    /// `tick`'s `btn_prev` reset, `btnp(4)` is still reporting the exact
    /// same stale press as fresh, so `interaction()` fires again and
    /// reopens the box in the same `tick()` call the user pressed O to
    /// close it in.
    #[test]
    fn catchup_frames_do_not_reopen_npc_dialogue_on_the_same_press_that_closed_it() {
        let mut live = PicoZeldaLive::new(&PicoZeldaSaveData::default());
        live.game.startgame(false);
        live.game
            .spawn_npc(112, 40.0, 32.0, "hello there!", NpcAction::None);
        live.game.setat(40.0, 32.0, 169);
        live.game.entities.get_mut(0).unwrap().x = 32.0;
        live.game.entities.get_mut(0).unwrap().y = 32.0;

        // Face right toward the NPC tile (one real frame so
        // `get_input_inner` updates the player's `gx,gy` grab point).
        live.tick(0);
        live.game.btn_prev = live.game.btn_held;
        live.game.btn_held = 1 << 1;
        live.tick(33);

        // Press O (open): one real frame, matching a normal single-step
        // `handle_input` + `tick` call with no backlog.
        live.game.btn_prev = live.game.btn_held;
        live.game.btn_held = 1 << 4;
        live.tick(66);
        assert_eq!(
            live.game
                .entities
                .iter()
                .filter(|(_, en)| matches!(en.kind, EntityKind::Text { .. }))
                .count(),
            1,
            "O press should have opened the dialogue"
        );
        // Skip past `update_text`'s own `e.timer > 4.0` guard without
        // needing 5 more real frames.
        let text_idx = live
            .game
            .entities
            .iter()
            .find(|(_, en)| matches!(en.kind, EntityKind::Text { .. }))
            .map(|(idx, _)| idx)
            .expect("text entity just spawned");
        live.game.entities.get_mut(text_idx).unwrap().timer = 10.0;

        // Release O: one real frame, O no longer held.
        live.game.btn_prev = live.game.btn_held;
        live.game.btn_held = 0;
        live.tick(99);

        // Press O again (close) -- but this sample lands inside a
        // multi-frame catch-up burst (`now_ms` jumps 3 simulated frames
        // ahead in one `tick()` call, capped at `MAX_CATCHUP_FRAMES`),
        // exactly like a real stutter: `handle_input` is called once here
        // for the new press, then `tick` alone replays the backlog.
        live.game.btn_prev = live.game.btn_held;
        live.game.btn_held = 1 << 4;
        live.tick(99 + 33 * 3);

        let text_count = live
            .game
            .entities
            .iter()
            .filter(|(_, en)| matches!(en.kind, EntityKind::Text { .. }))
            .count();
        assert_eq!(
            text_count, 0,
            "the same O press that closed the dialogue must not reopen it"
        );
    }

    #[test]
    fn handle_input_back_requests_quit() {
        let mut live = PicoZeldaLive::new(&PicoZeldaSaveData::default());
        let mut c = GameControls::default();
        c.back = ButtonAction::Pressed;
        let out = live.handle_input(&c);
        assert!(matches!(out.request, HostRequest::Quit));
    }

    #[test]
    fn tick_advances_stamp_at_fixed_30hz_rate_independent_of_poll_rate() {
        let mut live = PicoZeldaLive::new(&PicoZeldaSaveData::default());
        assert_eq!(live.game.stamp, 0);
        // First call only arms the deadline; no simulated frame yet.
        live.tick(0);
        assert_eq!(live.game.stamp, 0);
        // Polling again immediately (much faster than 30 Hz) must not
        // advance the simulation — this is the exact bug that made
        // animations/enemy timers run 2-4x too fast: an earlier version
        // ticked once per *call*, not once per elapsed 1/30s.
        live.tick(1);
        live.tick(10);
        assert_eq!(live.game.stamp, 0);
        // Advancing real time by exactly one simulated frame (33ms) ticks
        // exactly once.
        live.tick(33);
        assert_eq!(live.game.stamp, 1);
    }

    #[test]
    fn tick_catches_up_after_a_stall_but_caps_and_resyncs() {
        let mut live = PicoZeldaLive::new(&PicoZeldaSaveData::default());
        live.tick(0);
        let start = live.game.stamp;
        // A long stall (e.g. a blocking flash write) followed by a huge
        // wall-clock jump must not replay the entire backlog in one call.
        live.tick(10_000);
        assert_eq!(live.game.stamp, start + 4, "must cap at MAX_CATCHUP_FRAMES");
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
        let bits = PicoZeldaLive::controls_to_bits(&c, false);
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

impl crate::plugin::GamePlugin for PicoZeldaLive {
    const DISPLAY_NAME: &'static str = "PicoZelda";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"PICOZELDA",
        sub_unit: "",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];

    type Options = ();
    type Scores = ();
    type Save = game::PicoZeldaSaveData;

    fn new_session(
        ctx: crate::plugin::SessionContext,
        data: &crate::plugin::GameData<Self>,
    ) -> Self {
        let _ = ctx;
        PicoZeldaLive::new(&data.save)
    }

    fn handle_input(
        &mut self,
        c: &crate::plugin::GameControls,
        data: &mut crate::plugin::GameData<Self>,
    ) -> (bool, crate::plugin::GameRequest) {
        let out = PicoZeldaLive::handle_input(self, c);
        if let Some(save) = PicoZeldaLive::take_pending_save(self) {
            data.save = save;
            data.mark_save_dirty();
        }
        let req = match out.request {
            crate::host::HostRequest::Quit => crate::plugin::GameRequest::Quit,
            crate::host::HostRequest::None => crate::plugin::GameRequest::None,
        };
        (out.redraw, req)
    }

    fn tick(
        &mut self,
        now_ms: u64,
        data: &mut crate::plugin::GameData<Self>,
    ) -> crate::plugin::GameRequest {
        let req = PicoZeldaLive::tick(self, now_ms);
        if let Some(save) = PicoZeldaLive::take_pending_save(self) {
            data.save = save;
            data.mark_save_dirty();
        }
        match req {
            crate::host::HostRequest::Quit => crate::plugin::GameRequest::Quit,
            crate::host::HostRequest::None => crate::plugin::GameRequest::None,
        }
    }

    fn take_audio_event(&mut self) -> Option<crate::plugin::GameAudioEvent> {
        PicoZeldaLive::take_audio_event(self)
    }

    fn is_frozen(&self) -> bool {
        PicoZeldaLive::is_frozen(self)
    }

    fn visual_key(&self, now_ms: u64) -> u64 {
        PicoZeldaLive::visual_key(self, now_ms)
    }

    fn stamp(&self) -> u32 {
        PicoZeldaLive::stamp(self)
    }

    fn content_rows(&self, display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
        Some((
            geo.origin_y.max(0),
            (geo.origin_y + geo.scaled_h).min(display_h),
        ))
    }

    // See arduventure/session.rs's `draw_raw` doc comment.
    #[inline(never)]
    fn draw_raw(
        &mut self,
        buf: crate::plugin::StripBuf<'_>,
        _data: &crate::plugin::GameData<Self>,
    ) -> bool {
        let target = crate::pico8::renderer::strip_screen_target(
            buf,
            Some(crate::pico8::renderer::NATIVE_H),
        );
        self.draw(target);
        true
    }
}
