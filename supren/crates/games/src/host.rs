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

    /// Called once per frame before the strip loop begins. No-op in the
    /// macro-based model — frame state is derived from `draw_stamp` and
    /// `visual_key` by the renderer.
    pub fn prepare_draw(&mut self) {}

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
    /// Calls the macro-generated `draw_raw()` dispatch.
    pub fn draw_raw_strip(
        &mut self,
        fb: &mut [u8],
        _w: usize,
        h: usize,
        window_y0: i32,
        _display_w: i32,
        _display_h: i32,
        _back_idx: usize,
    ) {
        let strip = if h > 0 { (window_y0 / h as i32) as u8 } else { 0 };
        self.draw_raw(fb, strip);
    }
}

#[cfg(test)]
mod tests {
    /// `ActiveGame` is an unboxed enum sized to its largest variant.
    /// This test makes that size visible so it can't grow unnoticed.
    #[test]
    fn active_game_size_is_known_and_bounded() {
        let size = core::mem::size_of::<super::ActiveGame>();
        assert!(
            size < 54_000,
            "ActiveGame grew to {size} bytes (was ~50 KB) — check the largest Live session types"
        );
    }
}
