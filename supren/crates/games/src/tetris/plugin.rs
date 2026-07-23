/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GamePlugin implementation for Tetris.
//!
//! The plugin wraps `TetrisSession` (the complete game + timing layer).
//! `visual_key` includes all time-dependent components (blink, danger
//! pulse, sprint clock) via the `now_ms` parameter.

use crate::GameId;
use crate::input::{ButtonAction, EncoderAction};
use crate::plugin::{GameControls, GamePlugin, GameRequest, SessionContext};
use crate::scores::ScoreEntry;

use super::options::TetrisOptions;
use super::session::{GameMode, TetrisSession};

/// Combined options for Tetris session creation: game-level settings + mode.
#[derive(Copy, Clone)]
pub struct TetrisSessionOptions {
    pub opts: TetrisOptions,
    pub mode: GameMode,
}

impl Default for TetrisSessionOptions {
    fn default() -> Self {
        Self {
            opts: TetrisOptions::default(),
            mode: GameMode::Marathon,
        }
    }
}

impl GamePlugin for TetrisSession {
    const ID: GameId = GameId::Tetris;
    type Options = TetrisSessionOptions;

    fn new_session(ctx: SessionContext, opts: &TetrisSessionOptions) -> Self {
        TetrisSession::with_options_seeded(ctx.now_ms, ctx.seed, opts.opts, opts.mode)
    }

    fn handle_input(&mut self, c: &GameControls) -> (bool, GameRequest) {
        let pressed = |b: ButtonAction| {
            matches!(
                b,
                ButtonAction::Pressed | ButtonAction::Held | ButtonAction::HeldRepeating
            )
        };

        let mut changed = false;
        if pressed(c.left) {
            changed |= self.move_left();
        }
        if pressed(c.right) {
            changed |= self.move_right();
        }
        if c.b == ButtonAction::Pressed || c.center == ButtonAction::Pressed {
            self.hard_drop();
            return (true, GameRequest::None);
        }
        self.set_soft_drop(c.raw.down);
        if c.y == ButtonAction::Pressed || c.encoder == EncoderAction::CounterClockwiseDetent {
            changed |= self.rotate(false);
        }
        if c.x == ButtonAction::Pressed || c.encoder == EncoderAction::ClockwiseDetent {
            changed |= self.rotate(true);
        }
        (changed, GameRequest::None)
    }

    fn tick(&mut self, now_ms: u64) -> (bool, GameRequest) {
        self.tick(now_ms);
        (true, GameRequest::None)
    }

    fn is_frozen(&self) -> bool {
        self.game.is_game_over() || self.is_sprint_done()
    }

    fn visual_key(&self, now_ms: u64) -> u64 {
        let blink = self.clear_blink(now_ms).unwrap_or(false) as u64;
        let danger = !self.game.is_game_over()
            && self.game.board[..4]
                .iter()
                .any(|row| row.iter().any(|c| c.is_some()));
        let pulse = if danger { (now_ms / 250) & 1 } else { 0 };
        let clock_ds = if self.mode == GameMode::Sprint && !self.is_sprint_done() {
            (self.elapsed_ms() / 100) & 0xFF_FFFF
        } else {
            0
        };
        (self.stamp() as u64) | (blink << 32) | (pulse << 33) | (clock_ds << 34)
    }

    fn take_game_over_score(&mut self) -> Option<ScoreEntry> {
        self.take_game_over_score()
    }
}
