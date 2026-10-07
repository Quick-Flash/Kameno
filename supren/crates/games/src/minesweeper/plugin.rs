/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GamePlugin implementation for Minesweeper.
//!
//! `handle_input` covers active gameplay only. Minesweeper handles its own
//! post-game controls (board panning, zoom, retry) because they interact
//! with renderer-side overlay-dismissal bookkeeping, so `is_frozen` returns
//! false and the renderer's `minesweeper_input` handles that case itself
//! before falling through to this trait method for active play.

use crate::GameId;
use crate::input::GameControls;
use crate::input::{ButtonAction, EncoderAction};
use crate::plugin::{CoreGame, GameRequest, SessionContext};
use crate::scores::ScoreEntry;
use supren_no_panic::no_panic;

use super::Minesweeper;
use super::options::MinesweeperOptions;

impl CoreGame for Minesweeper {
    const ID: GameId = GameId::Minesweeper;
    type Options = MinesweeperOptions;

    #[no_panic]
    fn new_session(ctx: SessionContext, opts: &MinesweeperOptions) -> Self {
        Minesweeper::new(ctx.seed, *opts)
    }

    #[no_panic]
    fn handle_input(&mut self, c: &GameControls) -> (bool, GameRequest) {
        // Active gameplay only — post-game input is handled by the renderer
        // because it interacts with session metadata (overlay dismissal, retry).
        let pressed =
            |b: ButtonAction| matches!(b, ButtonAction::Pressed | ButtonAction::HeldRepeating);

        if pressed(c.up) {
            return (self.move_cursor(0, -1), GameRequest::None);
        }
        if pressed(c.down) {
            return (self.move_cursor(0, 1), GameRequest::None);
        }
        if pressed(c.left) {
            return (self.move_cursor(-1, 0), GameRequest::None);
        }
        if pressed(c.right) {
            return (self.move_cursor(1, 0), GameRequest::None);
        }

        let (cx, cy) = self.cursor;

        if c.center == ButtonAction::Pressed || c.a == ButtonAction::Pressed {
            let cell = self.cell(cx, cy);
            if cell.is_revealed() {
                return (self.chord_reveal(cx, cy, c.now_ms), GameRequest::None);
            }
            return (self.reveal(cx, cy, c.now_ms), GameRequest::None);
        }

        if c.b == ButtonAction::Pressed {
            return (self.toggle_flag(cx, cy), GameRequest::None);
        }

        let cw = c.encoder == EncoderAction::ClockwiseDetent;
        let ccw = c.encoder == EncoderAction::CounterClockwiseDetent;
        if cw {
            return (self.zoom_in(), GameRequest::None);
        }
        if ccw {
            return (self.zoom_out(), GameRequest::None);
        }

        (false, GameRequest::None)
    }

    #[no_panic]
    fn tick(&mut self, _now_ms: u64) -> (bool, GameRequest) {
        (false, GameRequest::None)
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        // Minesweeper handles all post-game controls itself.
        false
    }

    #[no_panic]
    fn visual_key(&self, now_ms: u64) -> u64 {
        let timer_s = if !self.game_over && !self.won {
            (now_ms / 1000) & 0xFFFF
        } else {
            0
        };
        (self.stamp as u64 & 0xFFFFF)
            | (1u64 << 57)
            | ((self.cursor_stamp as u64 & 0xFFFF) << 20)
            | (timer_s << 36)
            | ((self.flag_stamp as u64 & 0xFF) << 52)
    }

    #[no_panic]
    fn take_game_over_score(&mut self) -> Option<ScoreEntry> {
        None
    }
}
