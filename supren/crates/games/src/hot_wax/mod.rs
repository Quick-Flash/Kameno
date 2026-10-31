/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! 1:1 port of the PICO-8 game **Hot Wax** (postjam version, by Remy).
//! See `HOT_WAX_PORT_PLAN.md` for the full port plan, source recovery
//! story, and phase breakdown.
//!
//! All phases (1-7) are done: `game::HotWaxGame` runs the real turn
//! loop at a fixed ~30Hz cadence, fire/gravity/particles are real, and
//! `render::draw_game` renders the actual board/UI/fire/particles
//! rather than the earlier placeholder tiled sprite sheet. See
//! `render.rs`'s module doc comment for the one deliberate fidelity
//! deviation (the GAMEOVER portal finale, stood in per explicit product
//! decision) and for why three of `draw_ui`'s side effects
//! (`add_shake`/`dset`/`run()`) live in this file's `tick`/`restart`
//! instead of in `render::draw_ui` itself — this host's `prepare_draw`
//! has no `GameData`/controls access, unlike PICO-8's `_draw()`.

pub mod camera;
pub mod data;
pub mod fire;
pub mod game;
pub mod gravity;
pub mod particles;
pub mod piece;
pub mod render;
pub mod save;
pub mod screen;
pub mod tables;

use fire::GfxFlames;
use game::HotWaxGame;
use render::MapBoardCache;
use save::HotWaxSave;
use screen::{HotWaxScreen, HotWaxState, IndexedFb, MapRam, SpriteFlagsRam};
use supren_no_panic::no_panic;
use tables::{CircleTables, ColorTables};

/// Fixed logic-tick period — the source's `dt=0.03` assumes `_update` is
/// called once per PICO-8 frame at ~30fps, not measured wall-clock delta
/// (see `game::HotWaxGame::t`'s doc comment). Advancing on a fixed
/// cadence rather than once per host `tick()` call keeps game speed
/// independent of the display's own refresh rate, the same pattern
/// `ArdyniaLive::tick` already uses.
const FRAME_MS: u64 = 33;

pub struct HotWaxLive {
    fb: IndexedFb,
    state: HotWaxState,
    /// Per-frame flame-redraw scratch (`GFX_FLAMES`) — a field rather
    /// than a `prepare_draw` stack local since even at its current,
    /// performance-trimmed 64-slot capacity it's still ~2.5KB of
    /// position+wick data; see `fire::GfxFlames`'s own doc comment and
    /// this crate's general stack-overflow caution (no debug probe on
    /// this hardware to diagnose one). Cleared every `draw_game` call.
    flames: GfxFlames,
    map_cache: MapBoardCache,
    game: HotWaxGame,
    /// `local ui_score=0` (`hot_wax.p8:1235`) — the score-reveal
    /// "odometer" animation value. Advanced once per logic frame in
    /// [`Self::update_ui_score`]; see `render.rs`'s module doc comment
    /// for why that's in `tick` rather than `render::draw_ui`.
    ui_score: f32,
    /// `dget(DIFF)` as a plain value, refreshed every logic frame — the
    /// stored high score `draw_ui` shows during TITLE/GAMEOVER-flicker.
    /// Cached here because `render::draw_ui`, called from
    /// `prepare_draw`, has no `GameData` access to call `dget` itself.
    high_score_display: f32,
    /// Whether this game-over's final score has already been checked
    /// against the stored high score (and saved, if it's a new one) —
    /// see [`Self::maybe_save_final_score`]'s doc comment for why this
    /// happens exactly once rather than repeatedly during the reveal.
    /// Reset in [`Self::restart`].
    game_over_score_saved: bool,
    latest_controls: crate::input::GameControls,
    next_tick_ms: Option<u64>,
    stamp: u32,
}

impl HotWaxLive {
    #[no_panic]
    pub fn new(seed: u64) -> Self {
        let map_ram = MapRam::from_rom(data::MAP_ROM);
        let mut flags_ram = SpriteFlagsRam::from_rom(data::SPRITE_FLAGS);
        let colors = ColorTables::build(data::GFX_DATA);
        let mut fb = IndexedFb::new();
        let circles = CircleTables::build(&colors.lit, &mut fb);
        let pieces = tables::init_pieces(&map_ram, &mut flags_ram, data::GFX_DATA, &colors);

        Self {
            fb,
            state: HotWaxState::new(),
            flames: GfxFlames::new(),
            map_cache: MapBoardCache::new(),
            game: HotWaxGame::new(map_ram, flags_ram, colors, circles, pieces, seed),
            ui_score: 0.0,
            high_score_display: 0.0,
            game_over_score_saved: false,
            latest_controls: crate::input::GameControls::default(),
            next_tick_ms: None,
            stamp: 0,
        }
    }

    /// `run()` (`hot_wax.p8:1487`) — restarts the cart. PICO-8 never
    /// calls `srand()` in `_init()`, so its RNG isn't reset on restart
    /// either; reusing `self.game.rng` here (via
    /// [`HotWaxGame::new_with_rng`] instead of [`HotWaxGame::new`])
    /// matches that instead of reseeding from a fixed value every time.
    #[no_panic]
    fn restart(&mut self) {
        let rng = self.game.rng;
        unsafe {
            core::ptr::drop_in_place(core::ptr::addr_of_mut!(self.game));
            HotWaxGame::init_from_rom(core::ptr::addr_of_mut!(self.game), rng, &mut self.fb);
        }
        self.game.start();
        self.ui_score = 0.0;
        self.game_over_score_saved = false;
    }

    /// The `ui_score` display value (`hot_wax.p8:1332-1341`). Score
    /// changes apply immediately; a long
    /// odometer animation made every new score wait several seconds.
    /// See `render.rs`'s module doc
    /// comment for why this runs here instead of in `render::draw_ui`,
    /// and [`Self::maybe_save_final_score`] for the actual high-score
    /// persistence, which this no longer has anything to do with.
    #[no_panic]
    fn update_ui_score(&mut self) {
        self.ui_score = self.score_display_value();
    }

    #[no_panic]
    fn score_display_value(&self) -> f32 {
        self.game.player.qscore.min(9) as f32 + self.game.player.score as f32 / 10_000.0
    }

    /// Checks the final score against the stored high score, and
    /// persists it if it's a new one — exactly once, on the tick
    /// `game_over` first becomes set, not repeatedly during `ui_score`'s
    /// reveal animation.
    ///
    /// The source's `draw_ui` instead calls `dset(DIFF,ui_score)` every
    /// frame `ui_score` is still climbing above the old high score
    /// (`hot_wax.p8:1347-1349`), reading the *animated* value rather
    /// than the final one — harmless on real PICO-8, where cartdata
    /// writes are an in-VM operation, but on this platform
    /// `mark_save_dirty` feeds a real flash-write queue
    /// (`run_storage_task`, `src/tasks/storage.rs`), and firing one on
    /// every one of the ~60-70 logic ticks (~2s) a large score gap's
    /// climb takes to converge was a real, measured multi-second stall.
    /// There's also no reason to wait for the animation at all:
    /// `game.player.score`/`qscore` are already frozen the instant
    /// `game_over` is set (`update_game`'s GAMEOVER branch is empty),
    /// so the value worth persisting is already fully known then —
    /// `ui_score` climbing toward it is cosmetic only.
    #[no_panic]
    fn maybe_save_final_score(&mut self, data: &mut crate::plugin::GameData<Self>) {
        if self.game.game_over.is_none() || self.game_over_score_saved {
            self.high_score_display = data.save.get(self.game.diff) as f32 / 65536.0;
            return;
        }
        self.game_over_score_saved = true;

        let final_score = self.score_display_value();
        let stored = data.save.get(self.game.diff) as f32 / 65536.0;
        if final_score > stored {
            data.save
                .set(self.game.diff, (final_score * 65536.0) as i32);
            data.mark_save_dirty();
        }
        self.high_score_display = data.save.get(self.game.diff) as f32 / 65536.0;
    }

    /// `add_shake` and the `btnp(4)`-triggered `run()` from the
    /// GAMEOVER branch of `draw_ui` (`hot_wax.p8:1424-1432,1483`) — see
    /// `render.rs`'s module doc comment for why these run here. Does
    /// *not* replicate the `v>=1 and ti>2` portal-branch condition on
    /// the restart check: that branch is deliberately never taken (see
    /// `render::draw_ui`'s doc comment), so `render::draw_ui` always
    /// renders the plain restart prompt whose `btnp(4)` check this
    /// mirrors unconditionally on `ti>0.6`.
    #[no_panic]
    fn update_gameover_effects(&mut self) {
        let Some(go) = self.game.game_over else {
            return;
        };
        let ti = self.game.t - go - 1.0;
        let v = crate::pico8::math::p8_min(
            self.game.player.qscore as f32 * 0.5 + self.game.player.score as f32 / 20000.0,
            1.0,
        );
        if (0.0..0.8).contains(&ti) {
            let p = v * 3.0 - ti;
            self.game.camera.add_shake(p, &mut self.game.rng);
        }
        if ti > 0.6 && game::accept(&self.latest_controls) {
            self.restart();
        }
    }
}

impl Default for HotWaxLive {
    #[no_panic]
    fn default() -> Self {
        Self::new(0)
    }
}

impl crate::plugin::GamePlugin for HotWaxLive {
    // In-place entry chain uses 1,112 B in audited release graph.
    // Resident pools never become constructor temporaries.
    const SESSION_ENTRY_STACK_BYTES: usize = 8 * 1024;
    const DISPLAY_NAME: &'static str = "Hot Wax";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"HOT WAX",
        sub_unit: "",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];
    const RAM_CODE: Option<crate::ram_code::RamCode> = Some(crate::ram_code::RamCode::Pico8);

    type Options = ();
    type Scores = ();
    type Save = HotWaxSave;

    #[no_panic]
    fn new_session(
        ctx: crate::plugin::SessionContext,
        _data: &crate::plugin::GameData<Self>,
    ) -> Self {
        HotWaxLive::new(ctx.seed)
    }

    #[no_panic]
    fn post_start(&mut self) {
        self.game.start();
    }

    #[no_panic]
    unsafe fn init_session(
        destination: *mut Self,
        ctx: crate::plugin::SessionContext,
        _data: &crate::plugin::GameData<Self>,
    ) {
        let mut rng = crate::pico8::math::Pico8Rng::new();
        rng.srand(ctx.seed as u32);
        // SAFETY: caller provides uninitialized Self storage. Write every
        // field without making a reference to the incomplete session. Fields
        // own no drop resources, so partial initialization needs no cleanup.
        unsafe {
            let fb = core::ptr::addr_of_mut!((*destination).fb);
            IndexedFb::init(fb);
            // Only borrow the initialized framebuffer, disjoint from game storage.
            HotWaxGame::init_from_rom(core::ptr::addr_of_mut!((*destination).game), rng, &mut *fb);
            core::ptr::addr_of_mut!((*destination).state).write(HotWaxState::new());
            GfxFlames::init(core::ptr::addr_of_mut!((*destination).flames));
            MapBoardCache::init(core::ptr::addr_of_mut!((*destination).map_cache));
            core::ptr::addr_of_mut!((*destination).ui_score).write(0.0);
            core::ptr::addr_of_mut!((*destination).high_score_display).write(0.0);
            core::ptr::addr_of_mut!((*destination).game_over_score_saved).write(false);
            core::ptr::addr_of_mut!((*destination).latest_controls).write(Default::default());
            core::ptr::addr_of_mut!((*destination).next_tick_ms).write(None);
            core::ptr::addr_of_mut!((*destination).stamp).write(0);
        }
    }

    #[no_panic]
    fn handle_input(
        &mut self,
        c: &crate::input::GameControls,
        _data: &mut crate::plugin::GameData<Self>,
    ) -> (bool, crate::plugin::GameRequest) {
        if c.cancel_pressed() {
            return (false, crate::plugin::GameRequest::Quit);
        }
        // Buffered; game logic runs in tick() at a fixed cadence, same
        // reasoning as ArdyniaLive::handle_input.
        self.latest_controls = *c;
        (true, crate::plugin::GameRequest::None)
    }

    // GamesHost::tick_hot_wax calls this once per frame; without a real
    // call boundary update_game's own chain inlines straight into that
    // generated wrapper. Same reasoning as draw_raw's #[inline(never)]
    // elsewhere in this codebase. See docs/stack-budget.md.
    #[inline(never)]
    #[no_panic]
    fn tick(
        &mut self,
        now_ms: u64,
        data: &mut crate::plugin::GameData<Self>,
    ) -> crate::plugin::GameRequest {
        let (frames, deadline) =
            crate::frame_clock::due_frames(self.next_tick_ms, now_ms, FRAME_MS);
        for _ in 0..frames {
            game::update_game(&mut self.game, &self.latest_controls);
            self.stamp = self.stamp.wrapping_add(1);
            // Presentation-only side effects normally in `_draw()`; see
            // `render.rs`'s module doc comment for why they're here.
            self.update_ui_score();
            self.maybe_save_final_score(data);
            self.update_gameover_effects();

            // Clear edge-triggered button actions after this logic
            // frame consumes them, same pattern (and same reason) as
            // `ArdyniaLive::advance_one_frame`: `self.latest_controls`
            // is a buffered snapshot that can outlive a single logic
            // frame (this loop can run it through `update_game`/`btnp`
            // up to four times before the next real
            // `handle_input` call refreshes it), so leaving a
            // `Pressed`/`HeldRepeating` edge in place would re-fire it
            // on every extra catch-up iteration instead of exactly
            // once — pieces sliding/rotating many cells per real
            // button press instead of one. `raw` (continuous held
            // state, read by `btn` for soft-drop) is untouched.
            self.latest_controls.clear_events();
        }
        self.next_tick_ms = Some(deadline);

        crate::plugin::GameRequest::None
    }

    #[no_panic]
    fn take_audio_event(&mut self) -> Option<crate::plugin::GameAudioEvent> {
        self.game
            .pending_music
            .take()
            .map(crate::plugin::GameAudioEvent::HotWaxMusic)
            .or_else(|| {
                self.game
                    .pending_sfx
                    .take()
                    .map(crate::plugin::GameAudioEvent::HotWaxSfx)
            })
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        self.game.game_over.is_some()
    }

    #[no_panic]
    fn visual_key(&self, _now_ms: u64) -> u64 {
        self.stamp as u64
    }

    #[no_panic]
    fn stamp(&self) -> u32 {
        self.stamp
    }

    #[no_panic]
    fn content_rows(&self, display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
        Some((
            geo.origin_y.max(0),
            (geo.origin_y + geo.scaled_h).min(display_h),
        ))
    }

    #[no_panic]
    fn prepare_draw(&mut self) {
        let mut screen = HotWaxScreen::new(&mut self.fb, &mut self.state, data::GFX_DATA);
        render::draw_game_cached(
            &mut self.game,
            &mut screen,
            &mut self.flames,
            self.ui_score,
            self.high_score_display,
            &mut self.map_cache,
        );
    }

    // See arduventure/session.rs's `draw_raw` doc comment.
    #[inline(never)]
    #[no_panic]
    fn draw_raw(
        &mut self,
        buf: crate::plugin::StripBuf<'_>,
        _data: &crate::plugin::GameData<Self>,
    ) -> bool {
        // Outside of active play (title screen, game over), favor
        // showing the full right edge over a centered crop — see
        // `blit_to_rows`'s own doc comment.
        let in_menu = self.game.title || self.game.game_over.is_some();
        screen::blit_to_rows(&self.fb, &self.state, buf, in_menu);
        true
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::plugin::GameData;

    #[test]
    fn poisoned_session_initializes_pixels_and_flame_storage() {
        use crate::plugin::{GamePlugin, SessionContext};
        let mut storage = std::boxed::Box::<HotWaxLive>::new_uninit();
        unsafe {
            storage
                .as_mut_ptr()
                .cast::<u8>()
                .write_bytes(0xa5, core::mem::size_of::<HotWaxLive>());
            HotWaxLive::init_session(
                storage.as_mut_ptr(),
                SessionContext {
                    now_ms: 0,
                    seed: 42,
                },
                &GameData::default(),
            );
        }
        let mut live = unsafe { storage.assume_init() };
        live.post_start();
        assert_eq!(live.flames.count(), 0);
        for y in 0..screen::H {
            for x in 0..screen::W {
                assert_eq!(live.fb.get(x, y), 0);
            }
        }
        live.prepare_draw();
    }

    #[test]
    fn restart_matches_original_table_construction_and_preserves_rng() {
        use crate::plugin::GamePlugin;
        let mut live = HotWaxLive::new(42);
        let mut expected = HotWaxLive::new(99);
        live.game.rng.random(100);
        let map = MapRam::from_rom(data::MAP_ROM);
        let mut flags = SpriteFlagsRam::from_rom(data::SPRITE_FLAGS);
        let colors = ColorTables::build(data::GFX_DATA);
        let circles = CircleTables::build(&colors.lit, &mut expected.fb);
        let pieces = tables::init_pieces(&map, &mut flags, data::GFX_DATA, &colors);
        expected.game =
            HotWaxGame::new_with_rng(map, flags, colors, circles, pieces, live.game.rng);
        live.restart();
        assert_eq!(live.game.rng.lo, expected.game.rng.lo);
        assert_eq!(live.game.rng.hi, expected.game.rng.hi);
        let mut live_data = GameData::default();
        let mut expected_data = GameData::default();
        for frame in 0..30 {
            live.tick(frame * 33, &mut live_data);
            expected.tick(frame * 33, &mut expected_data);
            live.prepare_draw();
            expected.prepare_draw();
            for y in 0..screen::H {
                for x in 0..screen::W {
                    assert_eq!(live.fb.get(x, y), expected.fb.get(x, y));
                }
            }
        }
    }

    #[test]
    fn in_place_session_matches_value_constructor_through_frames() {
        use crate::plugin::{GamePlugin, InPlaceSlot, SessionContext};
        let mut direct = HotWaxLive::new(42);
        let mut placed = unsafe { InPlaceSlot::<HotWaxLive>::empty() };
        let mut direct_data = GameData::default();
        let mut placed_data = GameData::default();
        unsafe {
            placed.initialize(|destination| {
                HotWaxLive::init_session(
                    destination,
                    SessionContext {
                        now_ms: 0,
                        seed: 42,
                    },
                    &placed_data,
                )
            });
        }
        placed.post_start();
        for frame in 0..30 {
            direct.tick(frame * 33, &mut direct_data);
            placed.tick(frame * 33, &mut placed_data);
            direct.prepare_draw();
            placed.prepare_draw();
            assert_eq!(direct.stamp, placed.stamp);
            for y in 0..screen::H {
                for x in 0..screen::W {
                    assert_eq!(direct.fb.get(x, y), placed.fb.get(x, y));
                }
            }
        }
    }

    #[test]
    fn maybe_save_final_score_writes_exactly_once_on_the_game_over_edge() {
        let mut live = HotWaxLive::new(1);
        live.game.title = false;
        live.game.game_over = Some(0.0);
        live.game.player.score = 5000;
        live.game.player.qscore = 0;

        let mut data = GameData::<HotWaxLive>::default();

        let mut write_count = 0u32;
        let mut last_written: Option<i32> = None;
        // The real ui_score reveal takes many ticks to animate, but the
        // save must not wait for it -- run several ticks with
        // game_over already set (mirroring how tick()'s catch-up loop
        // can run multiple logic frames) and confirm only the first one
        // writes anything.
        for _ in 0..50u32 {
            live.maybe_save_final_score(&mut data);
            if let Some(save) = data.take_save_if_dirty() {
                write_count += 1;
                last_written = Some(save.get(live.game.diff));
            }
        }

        assert_eq!(write_count, 1, "must write exactly once, not once per tick");
        assert_eq!(
            last_written,
            Some((5000 * 65536) / 10_000),
            "must persist the final score directly, not wait for ui_score to animate up to it"
        );
    }

    #[test]
    fn maybe_save_final_score_does_not_overwrite_a_higher_existing_score() {
        let mut live = HotWaxLive::new(1);
        live.game.title = false;
        live.game.game_over = Some(0.0);
        live.game.player.score = 100;
        live.game.player.qscore = 0;

        let mut data = GameData::<HotWaxLive>::default();
        data.save.set(live.game.diff, 9000 * 65536);

        live.maybe_save_final_score(&mut data);

        assert!(
            data.take_save_if_dirty().is_none(),
            "a lower final score must not overwrite an existing higher one"
        );
    }

    #[test]
    fn restart_allows_a_fresh_game_over_to_save_again() {
        let mut live = HotWaxLive::new(1);
        live.game.title = false;
        live.game.game_over = Some(0.0);
        live.game.player.score = 100;

        let mut data = GameData::<HotWaxLive>::default();
        live.maybe_save_final_score(&mut data);
        assert!(data.take_save_if_dirty().is_some());

        live.restart();
        live.game.title = false;
        live.game.game_over = Some(0.0);
        live.game.player.score = 200;

        live.maybe_save_final_score(&mut data);
        assert!(
            data.take_save_if_dirty().is_some(),
            "a new game-over after restart must be able to save again"
        );
    }

    #[test]
    fn score_display_updates_without_replaying_old_score() {
        let mut live = HotWaxLive::new(1);
        live.game.player.score = 9000;
        live.update_ui_score();
        assert_eq!(live.ui_score, 0.9);

        live.game.player.score = 9050;
        live.update_ui_score();
        assert_eq!(live.ui_score, 0.905);

        live.game.player.score = 9990;
        live.update_ui_score();
        live.game.player.score = 10;
        live.game.player.qscore = 1;
        live.update_ui_score();
        assert_eq!(live.ui_score, 1.001);
    }
}
