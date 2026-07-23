/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GamePlugin trait — the universal contract every game implements.
//!
//! The framework (renderer) calls these methods instead of per-game match
//! arms, enabling generic dispatch. Phase 3 implements Snake only; other
//! games will be migrated in subsequent phases.

use crate::GameId;
use crate::input::{ButtonAction, EncoderAction, RawButtons};
use crate::scores::ScoreEntry;

// ── Types fed into / returned from the trait ────────────────────────

/// Controls fed to the game each frame, mirroring UIControls but owned
/// by the games crate so the trait has no supren-core dependency.
#[derive(Copy, Clone, Default)]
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
    /// Current wall-clock time, for games whose input needs a timestamp
    /// (e.g. Minesweeper stamping `end_ms` on the revealing move that wins
    /// or loses).
    pub now_ms: u64,
}

/// What a game needs from the framework to create a session.
#[derive(Copy, Clone)]
pub struct SessionContext {
    /// Current wall-clock time, for physics / timing (gravity, lock delay, etc.).
    pub now_ms: u64,
    /// RNG seed for this run. By default the framework sets this to `now_ms` so
    /// each new run is unique; a future "pick your seed" feature will override it
    /// without touching `now_ms` so timing stays correct.
    pub seed: u64,
}

/// What the game tells the framework after handling input or a tick.
pub enum GameRequest {
    /// Nothing special — game continues.
    None,
    /// Game ended with a final score for the leaderboard.
    GameOver(ScoreEntry),
    /// Close the current overlay/menu and resume gameplay.
    Resume,
    /// Abandon the current run, back to this game's own title screen.
    Restart,
    /// Leave this game entirely, back to the games list.
    Quit,
    /// Return to this game's own start menu (the shared `GameMenu` page) —
    /// for "standard" games that have one, as opposed to `Quit`'s "leave
    /// to the games list" for self-managed games without a start menu.
    OpenMenu,
    /// Open the save-slot picker in this mode. The framework owns save-slot
    /// storage and the picker's own navigation (shared, flash-backed) — the
    /// game only asks for it to be shown.
    OpenSaveUi(SaveUiMode),
    /// Play a sound cue. No backend yet — DFPlayer is being replaced, so
    /// this is purely the interface, treated as a no-op by the framework
    /// until real audio lands. Lets game code be written against it now.
    PlaySound(u16),
}

/// Which save-slot flow the save-slot picker overlay is showing — reached
/// from a game's own pause menu (Save) or title screen (Load).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SaveUiMode {
    Save,
    Load,
}

/// Bookkeeping for a game whose `GamePlay` redraw incrementally recolors
/// just the moved head/tail cells (a per-step `stamp` counter) instead of
/// repainting the whole board every frame — shared shape for Snake and
/// Uncle Worm. `T` is the (x, y) cell-coordinate type. Framework-side
/// render-gating state, not game logic, but it's plain data (no hardware
/// dependency) and lives inside the game struct alongside everything else
/// scoped to one session's lifetime.
pub struct IncrementalRedraw<T> {
    /// Forces one full repaint (e.g. right after a fresh session starts).
    pub needs_full: bool,
    pub prev_tail: T,
    pub prev_len: usize,
    pub prev_stamp: u32,
}

impl<T: Default> Default for IncrementalRedraw<T> {
    fn default() -> Self {
        Self {
            needs_full: true,
            prev_tail: T::default(),
            prev_len: 0,
            prev_stamp: 0,
        }
    }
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
    /// frame with the current timestamp.
    ///
    /// Returns `(changed, request)`, same shape as `handle_input` — most
    /// games only need `changed`; self-managed games (e.g. Arduventure's
    /// own in-game "quit" menu) use `request` to ask the framework to
    /// navigate away.
    fn tick(&mut self, now_ms: u64) -> (bool, GameRequest);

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

/// The subset of `GamePlugin` usable as a trait object (`&dyn GameFrame`).
/// `GamePlugin` itself can't be: `new_session` returns `Self` and
/// `Options` is a different concrete type per game, so there's no single
/// `dyn GamePlugin` type spanning all 9 games. But the per-frame queries
/// the shared renderer flow needs generically — "is this game frozen?",
/// "has its visuals changed?" — take no `Self`-shaped arguments, so they
/// can be. Every `GamePlugin` implementor gets this for free via the
/// blanket impl below; nothing needs to implement it directly.
pub trait GameFrame {
    /// See `GamePlugin::is_frozen`.
    fn is_frozen(&self) -> bool;
    /// See `GamePlugin::visual_key`.
    fn visual_key(&self, now_ms: u64) -> u64;
}

impl<T: GamePlugin> GameFrame for T {
    fn is_frozen(&self) -> bool {
        GamePlugin::is_frozen(self)
    }

    fn visual_key(&self, now_ms: u64) -> u64 {
        GamePlugin::visual_key(self, now_ms)
    }
}
