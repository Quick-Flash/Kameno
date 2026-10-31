/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Blood Moon — a 1:1 port of "Bram: Blood Moon" by 8192 Games (a PICO-8
//! Zelda-like action-adventure: demon hunter Bram vs. Lord Raltus across
//! the city of Z'Oular and its dungeons, sword/bomb/arrow/fire/dash
//! combat, secrets, 4 bosses, 3-slot save system).
//!
//! Same fantasy console as Celeste/PicoZelda (PICO-8), so this reuses
//! `crate::pico8::Pico8` and `crate::pico8::renderer` directly. See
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

use crate::host::{HostRequest, UpdateOutput};
#[cfg(test)]
use crate::input::ButtonAction;
use crate::input::GameControls;
use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};
use game::{BloodMoonGame, BloodMoonSaveSlots};
use supren_no_panic::no_panic;

/// Only resident while Blood Moon is the active game.
pub struct BloodMoonLive {
    pico8: Pico8State,
    game: BloodMoonGame,
    save_dirty: bool,
    next_tick_ms: Option<u64>,
}

impl BloodMoonLive {
    #[no_panic]
    pub const fn new(slots: &BloodMoonSaveSlots) -> Self {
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
    #[no_panic]
    pub fn take_pending_save(&mut self) -> Option<BloodMoonSaveSlots> {
        if self.save_dirty {
            self.save_dirty = false;
            Some(self.game.slots)
        } else {
            None
        }
    }

    #[no_panic]
    pub fn is_frozen(&self) -> bool {
        false
    }

    #[no_panic]
    pub fn visual_key(&self, _now_ms: u64) -> u64 {
        self.game.stamp as u64
    }

    #[no_panic]
    pub fn stamp(&self) -> u32 {
        self.game.stamp
    }

    /// PICO-8 layout: 0=left, 1=right, 2=up, 3=down, 4=❎ (attack), 5=🅾️ (use
    /// item) — matches the manual's control diagram (dpad move, X=attack,
    /// O=use item) and `move(this)`'s own `btn(0..3)` reads. Bit 6 is the
    /// dedicated pause/menu button `poke(0x5f30,1)` remaps `btn(6)` to
    /// (`pause()`'s own entry/exit condition) — this codebase's `start`
    /// control fills that same role.
    ///
    /// Every bit here reads `c.raw.*` (the "physically down this instant"
    /// snapshot), never `c.start`/`ButtonAction` directly — `ButtonAction`
    /// is *edge*-triggered (its own doc comment: "edge-triggered button
    /// state fed to games each frame"), so `None` is its ordinary value on
    /// most polls of an *ongoing* hold, not "released". Reading `c.start`
    /// as if it were a level (`!= None && != Released` ⇒ "down") made
    /// `btn_held`'s bit 6 flicker to 0 the instant a ButtonAction poll
    /// happened to report `None` mid-hold (routinely, since `Held`/
    /// `HeldRepeating` only fire at fixed timing thresholds, not every
    /// poll) — this port's own `btnp(6)` edge detection (`game.rs`'s
    /// `btn_prev`/`btn_held`) then saw that spurious 0→1 transition as a
    /// second genuine press, re-triggering pause/unpause on what was a
    /// single continuous physical hold. Using `c.raw.start` (a real level
    /// signal, matching every other button here) fixes it at the source —
    /// this port's own edge detection is the only edge detector now,
    /// instead of layering one edge detector's *lossy* output on top of
    /// another and hoping they stay in sync.
    #[no_panic]
    fn controls_to_bits(c: &GameControls, menu_active: bool) -> u8 {
        let raw = c.raw_for_menu(menu_active);
        raw.pico8_bits() | (u8::from(raw.start) << 6)
    }

    #[no_panic]
    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        if c.cancel_pressed() {
            return UpdateOutput {
                redraw: false,
                request: HostRequest::Quit,
            };
        }
        let menu_active = matches!(
            self.game.game_state,
            game::GameState::Title { .. } | game::GameState::GameOver
        );
        let bits = Self::controls_to_bits(c, menu_active);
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
    #[no_panic]
    pub fn tick(&mut self, now_ms: u64) -> HostRequest {
        const FRAME_MS: u64 = 17;

        let (frames, deadline) =
            crate::frame_clock::due_frames(self.next_tick_ms, now_ms, FRAME_MS);
        for _ in 0..frames {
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
        }
        self.next_tick_ms = Some(deadline);
        HostRequest::None
    }

    #[no_panic]
    pub fn draw(&mut self, target: ScreenTarget<'_>) {
        let mut screen = Pico8Screen::with_target(&mut self.pico8, target).with_gfx(data::GFX_DATA);
        draw::draw(&mut screen, &mut self.game);
    }

    #[no_panic]
    fn take_audio_event(&mut self) -> Option<crate::plugin::GameAudioEvent> {
        self.game
            .pending_music
            .take()
            .map(crate::plugin::GameAudioEvent::BloodMoonMusic)
            .or_else(|| {
                self.game
                    .pending_sfx
                    .take()
                    .map(crate::plugin::GameAudioEvent::BloodMoonSfx)
            })
    }
}

impl Default for BloodMoonLive {
    #[no_panic]
    fn default() -> Self {
        Self::new(&BloodMoonSaveSlots::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poisoned_constant_session_matches_normal_constructor_with_saved_slot() {
        let mut data = crate::plugin::GameData::<BloodMoonLive>::default();
        data.save.slots[0] = Some(game::BloodMoonSaveData::new_game());
        let mut expected = BloodMoonLive::new(&data.save);
        let mut storage = core::mem::MaybeUninit::<BloodMoonLive>::uninit();
        let mut actual = unsafe {
            storage.as_mut_ptr().write_bytes(0xa5, 1);
            <BloodMoonLive as crate::plugin::GamePlugin>::init_session(
                storage.as_mut_ptr(),
                crate::plugin::SessionContext {
                    now_ms: 123,
                    seed: 456,
                },
                &data,
            );
            storage.assume_init()
        };
        for frame in 0..64 {
            let controls = GameControls {
                now_ms: frame * 17,
                raw: crate::input::RawButtons {
                    a: frame == 0,
                    right: frame > 16,
                    ..Default::default()
                },
                ..Default::default()
            };
            expected.handle_input(&controls);
            actual.handle_input(&controls);
            expected.tick(frame * 17);
            actual.tick(frame * 17);
            let mut expected_pixels = [[[0u8; 3]; (240) / 2]; 128];
            let mut actual_pixels = [[[0u8; 3]; (240) / 2]; 128];
            fn target(buf: &mut [supren_render::PixelRow]) -> ScreenTarget<'_> {
                ScreenTarget {
                    buf,
                    origin_x: 0,
                    origin_y: 0,
                    scale: 1,
                    crop_x: 0,
                    native_h: 128,
                }
            }
            expected.draw(target(&mut expected_pixels));
            actual.draw(target(&mut actual_pixels));
            assert_eq!(actual_pixels, expected_pixels, "frame={frame}");
            assert_eq!(actual.game.game_state, expected.game.game_state);
            assert_eq!(actual.game.slots, expected.game.slots);
            assert_eq!(actual.take_audio_event(), expected.take_audio_event());
        }
    }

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
    fn start_held_across_multiple_polls_does_not_reopen_pause_from_a_single_press() {
        // Regression test: `ButtonAction` is *edge*-triggered (its own doc
        // comment) -- `None` is its ordinary value on most polls of an
        // *ongoing* hold (`Held`/`HeldRepeating` only fire at fixed timing
        // thresholds, not every poll), not "released". `controls_to_bits`
        // used to read `c.start` as if it were a level, flickering
        // `btn_held`'s bit 6 to 0 mid-hold and letting this port's own
        // `btnp(6)` edge detection see a second spurious press -- closing
        // pause would immediately reopen it from what was one continuous
        // physical hold.
        let mut slots = BloodMoonSaveSlots::default();
        slots.slots[0] = Some(game::BloodMoonSaveData::new_game());
        let mut live = BloodMoonLive::new(&slots);
        live.game.active_slot = Some(0);
        live.game.game_state = game::GameState::Playing;
        let _ = live.game.entities.add(entities::player(50.0, 50.0));
        live.game.mx2 = live.game.mx;
        live.game.my2 = live.game.my;

        let mut now: u64 = 0;
        live.tick(now); // arm the deadline

        // Real press: raw.start goes true; ButtonAction reports Pressed once.
        let mut c = GameControls::default();
        c.raw.start = true;
        c.start = ButtonAction::Pressed;
        live.handle_input(&c);
        now += 17;
        live.tick(now);
        assert!(
            matches!(live.game.game_state, game::GameState::Pause),
            "start opens pause"
        );

        // Still physically held (raw.start unchanged) across several more
        // polls, each reporting a *different* ButtonAction as the button
        // sits there — None (the common case pre-Held), then eventually
        // Held/HeldRepeating — none of which may be read as a fresh edge.
        for action in [
            ButtonAction::None,
            ButtonAction::None,
            ButtonAction::Held,
            ButtonAction::HeldRepeating,
        ] {
            c.start = action;
            live.handle_input(&c);
            now += 17;
            live.tick(now);
            assert!(
                matches!(live.game.game_state, game::GameState::Pause),
                "must stay paused through a ButtonAction::{action:?} poll mid-hold, still one continuous press"
            );
        }

        // Genuine release, then a second real press closes it.
        c.raw.start = false;
        c.start = ButtonAction::Released;
        live.handle_input(&c);
        now += 17;
        live.tick(now);
        assert!(
            matches!(live.game.game_state, game::GameState::Pause),
            "releasing alone must not close it"
        );

        c.raw.start = true;
        c.start = ButtonAction::Pressed;
        live.handle_input(&c);
        now += 17;
        live.tick(now);
        assert!(
            matches!(live.game.game_state, game::GameState::Playing),
            "a genuine second press closes pause"
        );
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

impl crate::plugin::GamePlugin for BloodMoonLive {
    const DISPLAY_NAME: &'static str = "Blood Moon";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"BLOOD MOON",
        sub_unit: "",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];
    const RAM_CODE: Option<crate::ram_code::RamCode> = Some(crate::ram_code::RamCode::Pico8);

    type Options = ();
    type Scores = ();
    type Save = game::BloodMoonSaveSlots;

    #[no_panic]
    fn new_session(
        ctx: crate::plugin::SessionContext,
        data: &crate::plugin::GameData<Self>,
    ) -> Self {
        let _ = ctx;
        BloodMoonLive::new(&data.save)
    }

    #[no_panic]
    unsafe fn init_session(
        destination: *mut Self,
        _ctx: crate::plugin::SessionContext,
        data: &crate::plugin::GameData<Self>,
    ) {
        // Copy constant blank directly from ROM, then assign only dynamic save
        // slots. Entity pool and map never exist as whole stack temporaries.
        unsafe {
            destination.write(const { Self::new(&BloodMoonSaveSlots::const_default()) });
            core::ptr::addr_of_mut!((*destination).game.slots).write(data.save);
        }
    }

    #[no_panic]
    fn handle_input(
        &mut self,
        c: &crate::input::GameControls,
        data: &mut crate::plugin::GameData<Self>,
    ) -> (bool, crate::plugin::GameRequest) {
        let out = BloodMoonLive::handle_input(self, c);
        if let Some(save) = BloodMoonLive::take_pending_save(self) {
            data.save = save;
            data.mark_save_dirty();
        }
        let req = match out.request {
            crate::host::HostRequest::Quit => crate::plugin::GameRequest::Quit,
            crate::host::HostRequest::None => crate::plugin::GameRequest::None,
        };
        (out.redraw, req)
    }

    #[no_panic]
    fn tick(
        &mut self,
        now_ms: u64,
        data: &mut crate::plugin::GameData<Self>,
    ) -> crate::plugin::GameRequest {
        let req = BloodMoonLive::tick(self, now_ms);
        if let Some(save) = BloodMoonLive::take_pending_save(self) {
            data.save = save;
            data.mark_save_dirty();
        }
        match req {
            crate::host::HostRequest::Quit => crate::plugin::GameRequest::Quit,
            crate::host::HostRequest::None => crate::plugin::GameRequest::None,
        }
    }

    #[no_panic]
    fn take_audio_event(&mut self) -> Option<crate::plugin::GameAudioEvent> {
        BloodMoonLive::take_audio_event(self)
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        BloodMoonLive::is_frozen(self)
    }

    #[no_panic]
    fn visual_key(&self, now_ms: u64) -> u64 {
        BloodMoonLive::visual_key(self, now_ms)
    }

    #[no_panic]
    fn stamp(&self) -> u32 {
        BloodMoonLive::stamp(self)
    }

    #[no_panic]
    fn content_rows(&self, display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
        Some((
            geo.origin_y.max(0),
            (geo.origin_y + geo.scaled_h).min(display_h),
        ))
    }

    // See arduventure/session.rs's `draw_raw` doc comment.
    #[inline(never)]
    #[no_panic]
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
