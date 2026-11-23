/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GamesHost dispatches input, ticks and drawing for one live game session.
//! Each game manages its own menu, pause, scores and save/load pages.
//!
//! GameDataStore owns every game's persistent options, scores, saves and queued
//! writes. It stays resident outside shared screen storage. ActiveGame holds
//! only current game's live state, sized to largest variant. Switching games
//! discards current run; re-entering current game preserves it.
// ── Persisted<T> ──────────────────────────────────────────────────────

/// A value with snapshot/restore (for edit-cancel) and a pending slot
/// queued for flash persistence.  Plain data — no hardware dependency.
#[derive(Clone, Copy)]
pub struct Persisted<T: Copy> {
    pub val: T,
    backup: T,
    pending: Option<T>,
}

impl<T: Copy + Default> Default for Persisted<T> {
    #[no_panic]
    fn default() -> Self {
        Self {
            val: T::default(),
            backup: T::default(),
            pending: None,
        }
    }
}

impl<T: Copy + Default> Persisted<T> {
    #[no_panic]
    pub fn new() -> Self {
        Self::default()
    }
}

impl<T: Copy> Persisted<T> {
    #[no_panic]
    pub fn snapshot(&mut self) {
        self.backup = self.val;
    }
    #[no_panic]
    pub fn restore(&mut self) {
        self.val = self.backup;
    }
    #[no_panic]
    pub fn persist(&mut self) {
        self.pending = Some(self.val);
    }
    #[no_panic]
    pub fn take_pending(&mut self) -> Option<T> {
        self.pending.take()
    }
}

// ── Output types ─────────────────────────────────────────────────────

/// What the host returns after processing input or a tick.
pub struct UpdateOutput {
    /// Whether the display needs updating this frame.
    pub redraw: bool,
    /// Any framework-level action the active game is requesting.
    pub request: HostRequest,
}

/// Framework-level requests from a self-contained game.
pub enum HostRequest {
    /// No action needed.
    None,
    /// Game wants to return to the games list.
    Quit,
}

// ── define_games! ─────────────────────────────────────────────────────
//
// Generates: GameId enum, PendingGameData enum, PersistedGames struct,
// ActiveGame enum, GamesHost struct + all standard dispatch methods,
// flash key constants (TETRIS_OPTIONS_KEY …), and the
// ESTIMATED_GAME_DATA_FLASH_USAGE / LARGEST_GAME_DATA_ENTITY_SIZE
// storage-size consts.  See supren-games-macros/src/define_games.rs.

use supren_games_macros::define_games;
use supren_no_panic::no_panic;

define_games! {
    base_key: 0x4000,
    Tetris:       crate::tetris::lifecycle::TetrisLive,
    Snake:        crate::snake::session::SnakeLive,
    Game2048:     crate::pico2048::live::Pico2048Live,
    UncleWorm:    crate::uncleworm::session::UncleWormLive,
    BlockDude:    crate::blockdude::session::BlockDudeLive,
    Celeste:      crate::celeste::session::CelesteLive,
    Minesweeper:  crate::minesweeper::session::MinesweeperLive,
    Arduventure:  crate::arduventure::session::ArduventureLive,
    Celeste2:     crate::celeste2::session::Celeste2Live,
    Ardynia:      crate::ardynia::session::ArdyniaLive,
    Balmung:      crate::balmung::BalmungLive,
    JustOneBoss:  crate::just_one_boss::session::JustOneBossLive,
    PicoZelda:    crate::picozelda::PicoZeldaLive,
    BloodMoon:    crate::blood_moon::BloodMoonLive,
    FissureBlade: crate::fissure_blade::FissureBladeLive,
    Cryomancer:   crate::cryomancer::CryomancerLive,
    CursedFlail:  crate::cursed_flail::CursedFlailLive,
    HotWax:       crate::hot_wax::HotWaxLive,
    Checkmate:    crate::pico_checkmate::PicoCheckmateLive,
    Mario:        crate::mario::session::MarioLive,
    DroneSim:     crate::drone_sim::DroneSim,
    GameBoy:      crate::gameboy::GameBoyLive,
    NES:           crate::nes::NesLive,
}

// ── GamesHost bridge methods ──────────────────────────────────────────
//
impl GamesHost {
    /// Per-phase Balmung render timings — `None` unless Balmung is active.
    #[no_panic]
    pub fn balmung_draw_timings(&self) -> Option<crate::balmung::game::DrawPhaseTimings> {
        match &self.active {
            ActiveGame::Balmung(live) => Some(live.last_draw_timings()),
            _ => None,
        }
    }

    /// Drone City benchmark frame counters and CPU timings; `None` outside
    /// the orbit benchmark.
    #[no_panic]
    pub fn drone_frame_stats(&self) -> Option<crate::drone_sim::renderer::FrameStats> {
        match &self.active {
            ActiveGame::DroneSim(live) => live.stats(),
            _ => None,
        }
    }

    /// Feeds flight sticks, already mapped by the global stick mode.
    #[no_panic]
    pub fn set_sticks(&mut self, sticks: crate::input::Sticks) {
        if let ActiveGame::DroneSim(live) = &mut self.active {
            live.set_sticks(sticks);
        }
    }

    /// Feeds the current volume and backlight to the emulators' menu.
    #[no_panic]
    pub fn set_levels(&mut self, levels: crate::ui::emu_menu::Levels) {
        match &mut self.active {
            ActiveGame::GameBoy(live) => live.levels = levels,
            ActiveGame::NES(live) => live.levels = levels,
            _ => {}
        }
    }

    /// The level row an open emulator menu has selected, with the levels it
    /// shows (and the caller previews); `None` off those rows.
    #[no_panic]
    pub fn menu_levels(&self) -> Option<(usize, crate::ui::emu_menu::Levels)> {
        match &self.active {
            ActiveGame::GameBoy(live) => live.menu_levels(),
            ActiveGame::NES(live) => live.menu_levels(),
            _ => None,
        }
    }

    // ── Strip rendering bridge ─────────────────────────────────────────

    /// Render one strip of the active game via the embedded-graphics
    /// `DrawTarget` path. Creates a [`supren_render::WindowedTarget`]
    /// from the raw byte slice and delegates to the macro-generated
    /// `draw<D>()`. Returns `true` if the game handled the draw,
    /// `false` if the raw-bytes path should be used instead.
    #[no_panic]
    pub fn draw_strip(
        &mut self,
        fb: &mut [u8],
        (w, h): (usize, usize),
        window_y0: i32,
        (display_w, display_h): (i32, i32),
        back_idx: usize,
        data: &GameDataStore,
    ) -> bool {
        let mut target =
            supren_render::WindowedTarget::new(fb, w, h, window_y0, display_w, display_h);
        self.draw(&mut target, true, back_idx, data)
    }

    /// Render one strip of the active game via the raw-pixel path.
    /// Packs the strip geometry into a [`crate::plugin::StripBuf`] and calls
    /// the macro-generated `draw_raw()` dispatch. Returns `true` if the
    /// active game handled the draw.
    #[no_panic]
    pub fn draw_raw_strip(
        &mut self,
        rows: &mut [supren_render::PixelRow],
        window_y0: i32,
        display_w: i32,
        display_h: i32,
        back_idx: usize,
        data: &GameDataStore,
    ) -> bool {
        self.draw_raw(
            crate::plugin::StripBuf {
                rows,
                window_y0,
                display_w,
                display_h,
                back_idx,
            },
            data,
        )
    }
}

#[cfg(test)]
mod tests {
    /// `ActiveGame` is an unboxed enum sized to its largest variant.
    /// This test makes that size visible so it can't grow unnoticed.
    #[test]
    fn active_game_size_is_known_and_bounded() {
        let size = super::ACTIVE_GAME_STORAGE_BYTES;
        // The Game Boy is the largest: its machine plus the frame, sound and
        // cartridge pool it owns (`gameboy::cart::POOL_BYTES`). The NES is
        // ~20 KiB smaller. Linker checks complete RP2350 RAM too.
        let limit = 188 * 1024;
        assert!(
            size <= limit,
            "ActiveGame grew to {size} bytes (limit {limit} bytes) — check the largest Live session types"
        );
    }

    /// `enter_game(Balmung)` must actually run `BalmungLive::start` (now via
    /// `GamePlugin::post_start`) — checked by a real observable effect only
    /// `start` produces: `GameSession::new` leaves every mob slot
    /// `delete: true`, and only `start`'s `spawn_mobs` call populates any.
    /// If this breaks, Balmung loads into a world with no mobs at all — not
    /// a hang, but a silent, wrong-feeling bug.
    #[test]
    fn entering_balmung_actually_starts_the_session() {
        use super::{ActiveGame, GameDataStore, GameId, GamesHost};

        let mut host = GamesHost::new();
        let data = GameDataStore::new();
        host.enter_game(GameId::Balmung, 0, &data);
        let ActiveGame::Balmung(live) = &host.active else {
            panic!("expected ActiveGame::Balmung after enter_game(Balmung)");
        };
        assert!(
            live.session().mobs.iter().any(|m| !m.delete),
            "start() must have spawned at least one mob"
        );
    }

    /// The letterbox bars around a raw game's viewport are painted once and
    /// then left alone, so `content_rows` must report only the viewport band
    /// — the same geometry `draw_raw` resolves. Pins two games with
    /// different native resolutions against a 240×320 panel.
    #[test]
    fn raw_game_content_rows_exclude_letterbox_bars() {
        use super::{GameDataStore, GameId, GamesHost};

        let mut host = GamesHost::new();
        let data = GameDataStore::new();

        host.enter_game(GameId::Ardynia, 0, &data);
        assert_eq!(host.content_rows(240, 320), Some((96, 224)));

        host.enter_game(GameId::Balmung, 0, &data);
        assert_eq!(host.content_rows(240, 320), Some((72, 248)));
    }

    #[test]
    fn session_switches_preserve_persisted_values_and_pending_writes() {
        use super::{GameDataStore, GameId, GamesHost};

        let mut host = GamesHost::new();
        let mut data = GameDataStore::new();
        data.persisted.snake.options.val.wrap = true;
        data.persisted.snake.options.persist();
        data.persisted.snake.scores.entries[0].score = 1234;
        data.persisted.snake.scores.entries[0].initials = *b"INK";
        data.persisted.snake.mark_scores_dirty();
        data.persisted.block_dude.save.best_moves[0] = 42;
        data.persisted.block_dude.mark_save_dirty();
        let options = postcard::to_allocvec(&data.persisted.snake.options.val).unwrap();
        let scores = postcard::to_allocvec(&data.persisted.snake.scores).unwrap();
        let save = postcard::to_allocvec(&data.persisted.block_dude.save).unwrap();
        for game in GameId::ALL {
            host.enter_game(game, 0, &data);
            host.leave_game();
            assert_eq!(
                postcard::to_allocvec(&data.persisted.snake.options.val).unwrap(),
                options
            );
            assert_eq!(
                postcard::to_allocvec(&data.persisted.snake.scores).unwrap(),
                scores
            );
            assert_eq!(
                postcard::to_allocvec(&data.persisted.block_dude.save).unwrap(),
                save
            );
        }
        assert!(data.persisted.snake.options.take_pending().unwrap().wrap);
        assert!(data.persisted.snake.options.take_pending().is_none());
        assert_eq!(
            data.persisted.snake.take_scores_if_dirty().unwrap().entries[0].score,
            1234
        );
        assert!(data.persisted.snake.take_scores_if_dirty().is_none());
        assert_eq!(
            data.persisted
                .block_dude
                .take_save_if_dirty()
                .unwrap()
                .best_moves[0],
            42
        );
        assert!(data.persisted.block_dude.take_save_if_dirty().is_none());
        host.leave_game();
    }

    #[test]
    fn cursed_flail_is_registered_in_games_menu() {
        use super::GameId;

        assert!(GameId::ALL.contains(&GameId::CursedFlail));
        assert_eq!(GameId::CursedFlail.display_name(), "Cursed Flail");
    }

    /// Every registered game must actually put pixels on screen.
    ///
    /// Regression test for the `cleanup shared games logic` refactor, which
    /// moved dispatch into `define_games!` but left `GamePlugin::draw_raw`
    /// with no implementors — so all eleven raw-framebuffer games (PICO-8
    /// ports, the mono Arduboy ports, Balmung) silently rendered nothing and
    /// the display showed stale strip-buffer contents. Both draw paths
    /// default to "not handled", so a game that never overrides either one
    /// compiles perfectly and just never appears.
    ///
    /// Drives one frame exactly as `UiRenderer::render_strip_window` does:
    /// `prepare_draw` once, then `draw_strip` per strip falling back to
    /// `draw_raw_strip`, and asserts the strip bytes were written.
    #[test]
    fn every_game_writes_pixels_on_the_first_frame() {
        use super::{GameDataStore, GameId, GamesHost};

        const W: usize = 240;
        const H: i32 = 320;
        const STRIP_H: usize = 32;

        for game in GameId::ALL {
            let mut host = GamesHost::new();
            let data = GameDataStore::new();
            host.leave_game();
            assert_eq!(host.active_game_id(), None);
            host.enter_game(game, 0, &data);
            host.prepare_draw();

            // 0xA5 stands in for the stale contents of a recycled strip
            // buffer — anything the game leaves untouched keeps this value.
            let mut painted = false;
            for strip in 0..(H as usize / STRIP_H) {
                let mut fb = [[[0xA5u8; 3]; (W) / 2]; STRIP_H];
                let window_y0 = (strip * STRIP_H) as i32;
                let handled = host.draw_strip(
                    fb.as_flattened_mut().as_flattened_mut(),
                    (W, STRIP_H),
                    window_y0,
                    (W as i32, H),
                    0,
                    &data,
                ) || host.draw_raw_strip(&mut fb, window_y0, W as i32, H, 0, &data);
                assert!(
                    handled,
                    "{game:?} handled neither the DrawTarget nor the raw draw path — \
                     it needs a GamePlugin::draw or GamePlugin::draw_raw impl"
                );
                painted |= fb.as_flattened().as_flattened().iter().any(|&b| b != 0xA5);
            }
            assert!(
                painted,
                "{game:?} reported the draw as handled but never wrote a pixel"
            );
            host.leave_game();
            assert_eq!(host.active_game_id(), None);
        }
    }
}
