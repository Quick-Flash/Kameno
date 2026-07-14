/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GamePlugin trait — the universal contract every game implements.
//!
//! The framework (renderer) calls these methods instead of per-game match
//! arms, enabling generic dispatch. Phase 3 implements Snake only; other
//! games will be migrated in subsequent phases.

use crate::input::{ButtonAction, EncoderAction, RawButtons};
use crate::scores::ScoreEntry;
use crate::GameId;

// ── Types fed into / returned from the trait ────────────────────────

/// Controls fed to the game each frame, mirroring UIControls but owned
/// by the games crate so the trait has no supren-core dependency.
#[derive(Copy, Clone)]
pub struct GameControls {
    pub up: ButtonAction,
    pub down: ButtonAction,
    pub left: ButtonAction,
    pub right: ButtonAction,
    pub a: ButtonAction,
    pub b: ButtonAction,
    pub x: ButtonAction,
    pub y: ButtonAction,
    pub center: ButtonAction,
    pub start: ButtonAction,
    pub back: ButtonAction,
    pub encoder: EncoderAction,
    pub raw: RawButtons,
}

/// What a game needs from the framework to create a session.
#[derive(Copy, Clone)]
pub struct SessionContext {
    pub now_ms: u64,
}

/// What the game tells the framework after handling input or a tick.
pub enum GameRequest {
    /// Nothing special — game continues.
    None,
    /// Game ended with a final score for the leaderboard.
    GameOver(ScoreEntry),
}

// ── The trait ────────────────────────────────────────────────────────

/// The universal game contract.
///
/// Each game implements this so the renderer can dispatch generically
/// instead of maintaining per-game match arms for input handling,
/// session creation, game-over flow, and (eventually) rendering.
pub trait GamePlugin: Sized {
    /// Unique identifier used by the framework for routing.
    const ID: GameId;

    /// Per-game options (e.g. grid size, speed). `()` if none.
    type Options: Copy + Default;

    /// Create a new game session from context and game-specific options.
    fn new_session(ctx: SessionContext, opts: &Self::Options) -> Self;

    /// Map controls to game actions each frame.
    ///
    /// Returns `(changed, request)`:
    /// - `changed`: whether the display needs updating
    /// - `request`: any framework-level action the game wants
    fn handle_input(&mut self, c: &GameControls) -> (bool, GameRequest);

    /// Advance time-based state (gravity, timers, etc.). Called every
    /// frame with the current timestamp. Returns whether anything changed.
    fn tick(&mut self, now_ms: u64) -> bool;

    /// Is the game in a frozen state (game over, sprint done, etc.)?
    /// The framework uses this for shared post-game controls (retry / back).
    fn is_frozen(&self) -> bool;

    /// Compact fingerprint of visual state for render-gating.
    /// The framework skips rendering when this hasn't changed.
    /// `now_ms` is the current wall-clock time for time-dependent
    /// components (e.g. Tetris blink/pulse, Minesweeper timer).
    fn visual_key(&self, now_ms: u64) -> u64;

    /// Extract the final score exactly once after game-over.
    /// Called by `handle_game_endings` in the renderer.
    fn take_game_over_score(&mut self) -> Option<ScoreEntry>;
}
