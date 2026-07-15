/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `GamesHost` — owns per-game sessions and provides the full
//! input → tick → draw lifecycle as plain data-in/data-out calls.
//!
//! Each migrated game is a self-contained state machine that manages its
//! own menu, options, pause, scores, and initials pages internally.
//! The renderer delegates to `GamesHost` and only needs to know whether
//! a game is active and when it requests `Quit`.
//!
use crate::GameId;
use crate::blockdude::BlockDudeProgress;
use crate::minesweeper::options::MinesweeperOptions;
use crate::plugin::GameControls;
use crate::scores::{HighScores, ScoreEntry, SprintEntry, SprintScores};
use crate::snake::options::SnakeOptions;
use crate::tetris::options::TetrisOptions;
use crate::uncleworm::options::UncleWormOptions;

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

// ── GamesHost ─────────────────────────────────────────────────────────

/// Wrapper that owns per-game persistent state and the active game's
/// full lifecycle (menu → options → play → pause → scores → initials).
pub struct GamesHost {
    /// Which game (if any) the user has entered from the games list.
    active_game: Option<GameId>,

    // ── Per-game sessions (always present — hold persistent state) ──
    #[cfg(feature = "render")]
    snake: crate::snake::session::SnakeSession,
    #[cfg(not(feature = "render"))]
    snake_options: Persisted<SnakeOptions>,

    #[cfg(feature = "render")]
    game2048: crate::game2048::session::Game2048Session,

    #[cfg(feature = "render")]
    uncleworm: crate::uncleworm::session::UncleWormSession,
    #[cfg(not(feature = "render"))]
    uncleworm_options: Persisted<UncleWormOptions>,

    #[cfg(feature = "render")]
    minesweeper: crate::minesweeper::session::MinesweeperSession,
    #[cfg(not(feature = "render"))]
    minesweeper_options: Persisted<MinesweeperOptions>,

    #[cfg(feature = "render")]
    blockdude: crate::blockdude::session::BlockDudeSession,
    #[cfg(not(feature = "render"))]
    blockdude_progress: Persisted<BlockDudeProgress>,

    #[cfg(feature = "render")]
    tetris: crate::tetris::lifecycle::TetrisLifecycle,
    #[cfg(not(feature = "render"))]
    tetris_options: Persisted<TetrisOptions>,
}

#[allow(clippy::derivable_impls)] // cfg-conditional fields prevent derive
impl Default for GamesHost {
    fn default() -> Self {
        Self {
            active_game: None,
            #[cfg(feature = "render")]
            snake: crate::snake::session::SnakeSession::new(),
            #[cfg(not(feature = "render"))]
            snake_options: Persisted::new(),
            #[cfg(feature = "render")]
            game2048: crate::game2048::session::Game2048Session::new(),
            #[cfg(feature = "render")]
            uncleworm: crate::uncleworm::session::UncleWormSession::new(),
            #[cfg(not(feature = "render"))]
            uncleworm_options: Persisted::new(),
            #[cfg(feature = "render")]
            minesweeper: crate::minesweeper::session::MinesweeperSession::new(),
            #[cfg(not(feature = "render"))]
            minesweeper_options: Persisted::new(),
            #[cfg(feature = "render")]
            blockdude: crate::blockdude::session::BlockDudeSession::new(),
            #[cfg(not(feature = "render"))]
            blockdude_progress: Persisted::new(),
            #[cfg(feature = "render")]
            tetris: crate::tetris::lifecycle::TetrisLifecycle::new(),
            #[cfg(not(feature = "render"))]
            tetris_options: Persisted::new(),
        }
    }
}

impl GamesHost {
    pub fn new() -> Self {
        Self::default()
    }

    // ── Query ─────────────────────────────────────────────────────

    /// Which game the user has entered, if any.
    pub fn active_game_id(&self) -> Option<GameId> {
        self.active_game
    }

    /// Whether this host manages the given game.
    pub fn manages(&self, game: GameId) -> bool {
        matches!(
            game,
            GameId::Snake
                | GameId::Game2048
                | GameId::UncleWorm
                | GameId::Minesweeper
                | GameId::BlockDude
                | GameId::Tetris
        )
    }

    // ── Persistence API (display task) ────────────────────────────

    // -- Snake --
    pub fn set_snake_options(&mut self, opts: SnakeOptions) {
        #[cfg(feature = "render")]
        { self.snake.set_options(opts); }
        #[cfg(not(feature = "render"))]
        { self.snake_options.val = opts; }
    }
    #[cfg(feature = "render")]
    pub fn set_snake_scores(&mut self, scores: HighScores) {
        self.snake.set_scores(scores);
    }
    pub fn take_pending_snake_options(&mut self) -> Option<SnakeOptions> {
        #[cfg(feature = "render")]
        { self.snake.take_pending_options() }
        #[cfg(not(feature = "render"))]
        { self.snake_options.take_pending() }
    }
    #[cfg(feature = "render")]
    pub fn take_pending_snake_score(&mut self) -> Option<(ScoreEntry, bool)> {
        self.snake.take_pending_score()
    }

    // -- Game2048 --
    #[cfg(feature = "render")]
    pub fn set_game2048_scores(&mut self, scores: HighScores) {
        self.game2048.set_scores(scores);
    }
    #[cfg(feature = "render")]
    pub fn take_pending_game2048_score(&mut self) -> Option<(ScoreEntry, bool)> {
        self.game2048.take_pending_score()
    }

    // -- UncleWorm --
    pub fn set_uncleworm_options(&mut self, opts: UncleWormOptions) {
        #[cfg(feature = "render")]
        { self.uncleworm.set_options(opts); }
        #[cfg(not(feature = "render"))]
        { self.uncleworm_options.val = opts; }
    }
    #[cfg(feature = "render")]
    pub fn set_uncleworm_scores(&mut self, scores: HighScores) {
        self.uncleworm.set_scores(scores);
    }
    pub fn take_pending_uncleworm_options(&mut self) -> Option<UncleWormOptions> {
        #[cfg(feature = "render")]
        { self.uncleworm.take_pending_options() }
        #[cfg(not(feature = "render"))]
        { self.uncleworm_options.take_pending() }
    }
    #[cfg(feature = "render")]
    pub fn take_pending_uncleworm_score(&mut self) -> Option<(ScoreEntry, bool)> {
        self.uncleworm.take_pending_score()
    }

    // -- Minesweeper --
    pub fn set_minesweeper_options(&mut self, opts: MinesweeperOptions) {
        #[cfg(feature = "render")]
        { self.minesweeper.set_options(opts); }
        #[cfg(not(feature = "render"))]
        { self.minesweeper_options.val = opts; }
    }
    pub fn take_pending_minesweeper_options(&mut self) -> Option<MinesweeperOptions> {
        #[cfg(feature = "render")]
        { self.minesweeper.take_pending_options() }
        #[cfg(not(feature = "render"))]
        { self.minesweeper_options.take_pending() }
    }

    // -- BlockDude --
    pub fn set_blockdude_progress(&mut self, p: BlockDudeProgress) {
        #[cfg(feature = "render")]
        { self.blockdude.set_progress(p); }
        #[cfg(not(feature = "render"))]
        { self.blockdude_progress.val = p; }
    }
    pub fn take_pending_blockdude_progress(&mut self) -> Option<BlockDudeProgress> {
        #[cfg(feature = "render")]
        { self.blockdude.take_pending_progress() }
        #[cfg(not(feature = "render"))]
        { self.blockdude_progress.take_pending() }
    }

    // -- Tetris --
    pub fn set_tetris_options(&mut self, opts: TetrisOptions) {
        #[cfg(feature = "render")]
        { self.tetris.set_options(opts); }
        #[cfg(not(feature = "render"))]
        { self.tetris_options.val = opts; }
    }
    #[cfg(feature = "render")]
    pub fn set_tetris_marathon_scores(&mut self, scores: HighScores) {
        self.tetris.set_marathon_scores(scores);
    }
    #[cfg(feature = "render")]
    pub fn set_tetris_sprint_scores(&mut self, scores: SprintScores) {
        self.tetris.set_sprint_scores(scores);
    }
    pub fn take_pending_tetris_options(&mut self) -> Option<TetrisOptions> {
        #[cfg(feature = "render")]
        { self.tetris.take_pending_options() }
        #[cfg(not(feature = "render"))]
        { self.tetris_options.take_pending() }
    }
    #[cfg(feature = "render")]
    pub fn take_pending_tetris_marathon_score(&mut self) -> Option<(ScoreEntry, bool)> {
        self.tetris.take_pending_marathon_score()
    }
    #[cfg(feature = "render")]
    pub fn take_pending_tetris_sprint_score(&mut self) -> Option<(SprintEntry, bool)> {
        self.tetris.take_pending_sprint_score()
    }

    // ── Unified persistence API (called by renderer's display-task setters) ──

    /// Feed high scores for a managed game.
    #[cfg(feature = "render")]
    pub fn set_high_scores(&mut self, game: GameId, scores: HighScores) {
        match game {
            GameId::Snake => self.snake.set_scores(scores),
            GameId::Game2048 => self.game2048.set_scores(scores),
            GameId::UncleWorm => self.uncleworm.set_scores(scores),
            GameId::Tetris => self.tetris.set_marathon_scores(scores),
            _ => {} // Minesweeper/BlockDude have no high scores
        }
    }

    /// Drain the next pending score submission from any managed game.
    #[cfg(feature = "render")]
    pub fn take_pending_score(&mut self) -> Option<(GameId, ScoreEntry)> {
        if let Some((entry, _placed)) = self.snake.take_pending_score() {
            return Some((GameId::Snake, entry));
        }
        if let Some((entry, _placed)) = self.game2048.take_pending_score() {
            return Some((GameId::Game2048, entry));
        }
        if let Some((entry, _placed)) = self.uncleworm.take_pending_score() {
            return Some((GameId::UncleWorm, entry));
        }
        if let Some((entry, _placed)) = self.tetris.take_pending_marathon_score() {
            return Some((GameId::Tetris, entry));
        }
        None
    }

    /// Feed sprint scores.
    #[cfg(feature = "render")]
    pub fn set_sprint_scores(&mut self, scores: SprintScores) {
        self.tetris.set_sprint_scores(scores);
    }

    /// Drain the next pending sprint result from any managed game.
    #[cfg(feature = "render")]
    pub fn take_pending_sprint(&mut self) -> Option<SprintEntry> {
        self.tetris.take_pending_sprint_score().map(|(e, _)| e)
    }

    // ── Game lifecycle ────────────────────────────────────────────

    /// Enter a game from the games list.  The session is always alive;
    /// entering just marks it as the active game.
    pub fn enter_game(&mut self, game: GameId) {
        if self.manages(game) {
            self.active_game = Some(game);
        }
    }

    /// Leave the current game (called when renderer navigates away).
    pub fn leave_game(&mut self) {
        self.active_game = None;
    }
}

// ── Per-frame dispatch (feature-gated) ───────────────────────────────

#[cfg(feature = "render")]
impl GamesHost {
    /// Whether the active gameplay is in a frozen state (game over).
    pub fn is_frozen(&self) -> bool {
        match self.active_game {
            Some(GameId::Snake) => self.snake.is_frozen(),
            Some(GameId::Game2048) => self.game2048.is_frozen(),
            Some(GameId::UncleWorm) => self.uncleworm.is_frozen(),
            Some(GameId::Minesweeper) => self.minesweeper.is_frozen(),
            Some(GameId::BlockDude) => self.blockdude.is_frozen(),
            Some(GameId::Tetris) => self.tetris.is_frozen(),
            _ => false,
        }
    }

    /// Compact fingerprint of visual state for render-gating.
    pub fn visual_key(&self, now_ms: u64) -> u64 {
        match self.active_game {
            Some(GameId::Snake) => self.snake.visual_key(now_ms),
            Some(GameId::Game2048) => self.game2048.visual_key(now_ms),
            Some(GameId::UncleWorm) => self.uncleworm.visual_key(now_ms),
            Some(GameId::Minesweeper) => self.minesweeper.visual_key(now_ms),
            Some(GameId::BlockDude) => self.blockdude.visual_key(now_ms),
            Some(GameId::Tetris) => self.tetris.visual_key(now_ms),
            _ => 0,
        }
    }

    /// Whether a managed game needs a single persistent framebuffer
    /// (incremental rendering) rather than the double-buffered ping-pong.
    pub fn wants_single_buffer(&self) -> bool {
        match self.active_game {
            Some(GameId::Snake) => self.snake.is_playing(),
            Some(GameId::UncleWorm) => self.uncleworm.is_playing(),
            Some(GameId::Minesweeper) => self.minesweeper.is_playing(),
            _ => false,
        }
    }

    /// Map controls to the active game's input handler.
    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        let out = match self.active_game {
            Some(GameId::Snake) => self.snake.handle_input(c),
            Some(GameId::Game2048) => self.game2048.handle_input(c),
            Some(GameId::UncleWorm) => self.uncleworm.handle_input(c),
            Some(GameId::Minesweeper) => self.minesweeper.handle_input(c),
            Some(GameId::BlockDude) => self.blockdude.handle_input(c),
            Some(GameId::Tetris) => self.tetris.handle_input(c),
            _ => UpdateOutput {
                redraw: false,
                request: HostRequest::None,
            },
        };
        if matches!(out.request, HostRequest::Quit) {
            self.active_game = None;
        }
        out
    }

    /// Advance time-based state for the active game.
    pub fn tick(&mut self, now_ms: u64) {
        match self.active_game {
            Some(GameId::Snake) => self.snake.tick(now_ms),
            Some(GameId::Game2048) => self.game2048.tick(now_ms),
            Some(GameId::UncleWorm) => self.uncleworm.tick(now_ms),
            Some(GameId::Minesweeper) => self.minesweeper.tick(now_ms),
            Some(GameId::BlockDude) => self.blockdude.tick(now_ms),
            Some(GameId::Tetris) => self.tetris.tick(now_ms),
            _ => {}
        }
    }

    /// Draw the active game's current page.
    pub fn draw<D: embedded_graphics::draw_target::DrawTarget<Color = embedded_graphics::pixelcolor::Rgb565>>(
        &mut self,
        target: &mut D,
        needs_full: bool,
    ) {
        match self.active_game {
            Some(GameId::Snake) => self.snake.draw(target, needs_full),
            Some(GameId::Game2048) => self.game2048.draw(target, needs_full),
            Some(GameId::UncleWorm) => self.uncleworm.draw(target, needs_full),
            Some(GameId::Minesweeper) => self.minesweeper.draw(target, needs_full),
            Some(GameId::BlockDude) => self.blockdude.draw(target, needs_full),
            Some(GameId::Tetris) => self.tetris.draw(target, needs_full),
            _ => {}
        }
    }
}
