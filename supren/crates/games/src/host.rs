/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `GamesHost` — owns per-game state and provides the full input → tick
//! → draw lifecycle as plain data-in/data-out calls.
//!
//! Each game is a self-contained state machine that manages its own
//! menu, options, pause, scores, and initials pages internally. The
//! renderer delegates to `GamesHost` and only needs to know whether a
//! game is active and when it requests `Quit`.
//!
//! Split into two halves, since only one game is ever played at a time:
//! - [`PersistedGames`] — ten small, always-resident structs (options,
//!   scores, save slots). Loaded once from flash at boot, read/written
//!   whenever that game is (re)entered, polled by the display task's
//!   flash-write drain every frame — so these have to survive regardless
//!   of which game (if any) is currently active.
//! - [`ActiveGame`] — an enum holding *only* the currently active game's
//!   gameplay + chrome/menu state, sized to its largest variant rather
//!   than the sum of all ten. Switching to a different game discards
//!   whatever run was in progress (options/scores/saves are unaffected —
//!   they live in `PersistedGames`, never touched by this); re-entering
//!   the game you're already in is a no-op.
use crate::scores::{HighScores, ScoreEntry, SprintEntry, SprintScores};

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
    fn default() -> Self {
        Self {
            val: T::default(),
            backup: T::default(),
            pending: None,
        }
    }
}

impl<T: Copy + Default> Persisted<T> {
    pub fn new() -> Self {
        Self::default()
    }
}

impl<T: Copy> Persisted<T> {
    pub fn snapshot(&mut self) {
        self.backup = self.val;
    }
    pub fn restore(&mut self) {
        self.val = self.backup;
    }
    pub fn persist(&mut self) {
        self.pending = Some(self.val);
    }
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
    // Mario:        crate::mario::session::MarioLive, // re-enable once it works
    Cryomancer:   crate::cryomancer::CryomancerLive,
    CursedFlail:  crate::cursed_flail::CursedFlailLive,
    HotWax:       crate::hot_wax::HotWaxLive,
    Checkmate:    crate::pico_checkmate::PicoCheckmateLive,
}

// ── GamesHost bridge methods ──────────────────────────────────────────
//
// These expose the renderer's legacy per-game persistence API while the
// firmware display task migrates to the unified take_next_pending_game_data()
// path. They will shrink away once that migration is complete.

impl GamesHost {
    /// Feed a game's high-score table (called at boot by the display task).
    pub fn set_high_scores(&mut self, game: GameId, scores: HighScores) {
        match game {
            GameId::Tetris => self.persisted.tetris.scores.marathon = scores,
            GameId::Snake => self.persisted.snake.scores = scores,
            GameId::Game2048 => self.persisted.game2048.scores = scores,
            GameId::UncleWorm => self.persisted.uncle_worm.scores = scores,
            GameId::JustOneBoss => self.persisted.just_one_boss.scores = scores,
            _ => {}
        }
    }

    /// Drain a pending score entry. Returns `None` in the new model —
    /// scores are now flushed via `take_next_pending_game_data()`.
    pub fn take_pending_score(&mut self) -> Option<(GameId, ScoreEntry)> {
        None
    }

    /// Feed Tetris sprint scores (called at boot by the display task).
    pub fn set_sprint_scores(&mut self, scores: SprintScores) {
        self.persisted.tetris.scores.sprint = scores;
    }

    /// Drain a pending sprint result. Returns `None` in the new model —
    /// sprint is now part of `TetrisScores`, flushed via
    /// `take_next_pending_game_data()`.
    pub fn take_pending_sprint(&mut self) -> Option<SprintEntry> {
        None
    }

    /// Per-phase Balmung render timings — `None` unless Balmung is active.
    pub fn balmung_draw_timings(&self) -> Option<crate::balmung::game::DrawPhaseTimings> {
        match &self.active {
            ActiveGame::Balmung(live) => Some(live.last_draw_timings()),
            _ => None,
        }
    }

    // ── Strip rendering bridge ─────────────────────────────────────────

    /// Render one strip of the active game via the embedded-graphics
    /// `DrawTarget` path. Creates a [`supren_render::WindowedTarget`]
    /// from the raw byte slice and delegates to the macro-generated
    /// `draw<D>()`. Returns `true` if the game handled the draw,
    /// `false` if the raw-bytes path should be used instead.
    pub fn draw_strip(
        &mut self,
        fb: &mut [u8],
        w: usize,
        h: usize,
        window_y0: i32,
        display_w: i32,
        display_h: i32,
        back_idx: usize,
    ) -> bool {
        let mut target =
            supren_render::WindowedTarget::new(fb, w, h, window_y0, display_w, display_h);
        self.draw(&mut target, true, back_idx)
    }

    /// Render one strip of the active game via the raw-bytes path.
    /// Packs the strip geometry into a [`crate::plugin::StripBuf`] and calls
    /// the macro-generated `draw_raw()` dispatch. Returns `true` if the
    /// active game handled the draw.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_raw_strip(
        &mut self,
        fb: &mut [u8],
        w: usize,
        h: usize,
        window_y0: i32,
        display_w: i32,
        display_h: i32,
        back_idx: usize,
    ) -> bool {
        self.draw_raw(crate::plugin::StripBuf {
            dst: fb,
            stride_px: w,
            strip_height: h,
            window_y0,
            display_w,
            display_h,
            back_idx,
        })
    }
}

#[cfg(test)]
mod tests {
    /// `ActiveGame` is an unboxed enum sized to its largest variant.
    /// This test makes that size visible so it can't grow unnoticed.
    #[test]
    fn active_game_size_is_known_and_bounded() {
        let size = core::mem::size_of::<super::ActiveGame>();
        let limit = 57 * 1024;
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
        use super::{ActiveGame, GameId, GamesHost};

        let mut host = GamesHost::new();
        host.enter_game(GameId::Balmung, 0);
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
        use super::{GameId, GamesHost};

        let mut host = GamesHost::new();

        host.enter_game(GameId::Ardynia, 0);
        assert_eq!(host.content_rows(240, 320), Some((96, 224)));

        host.enter_game(GameId::Balmung, 0);
        assert_eq!(host.content_rows(240, 320), Some((72, 248)));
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
        use super::{GameId, GamesHost};

        const W: usize = 240;
        const H: i32 = 320;
        const STRIP_H: usize = 32;

        for game in GameId::ALL {
            let mut host = GamesHost::new();
            host.enter_game(game, 0);
            host.prepare_draw();

            // 0xA5 stands in for the stale contents of a recycled strip
            // buffer — anything the game leaves untouched keeps this value.
            let mut painted = false;
            for strip in 0..(H as usize / STRIP_H) {
                let mut fb = [0xA5u8; W * STRIP_H * 2];
                let window_y0 = (strip * STRIP_H) as i32;
                let handled = host.draw_strip(&mut fb, W, STRIP_H, window_y0, W as i32, H, 0)
                    || host.draw_raw_strip(&mut fb, W, STRIP_H, window_y0, W as i32, H, 0);
                assert!(
                    handled,
                    "{game:?} handled neither the DrawTarget nor the raw draw path — \
                     it needs a GamePlugin::draw or GamePlugin::draw_raw impl"
                );
                painted |= fb.iter().any(|&b| b != 0xA5);
            }
            assert!(
                painted,
                "{game:?} reported the draw as handled but never wrote a pixel"
            );
        }
    }
}
