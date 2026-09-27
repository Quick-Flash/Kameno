/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GamePlugin implementation for the Mario port.

use crate::GameId;
use crate::input::GameControls;
use crate::plugin::{CoreGame, GameRequest, SessionContext};

use super::MarioGame;

impl CoreGame for MarioGame {
    const ID: GameId = GameId::Mario;
    type Options = ();

    fn new_session(ctx: SessionContext, _opts: &()) -> Self {
        MarioGame::new(ctx.seed as u32)
    }

    fn handle_input(&mut self, c: &GameControls) -> (bool, GameRequest) {
        // PICO-8 button layout: 0=left, 1=right, 2=up, 3=down, 4=O(jump), 5=X(run)
        let btns = c.raw.pico8_bits();
        let changed = self.buttons != btns;
        self.buttons = btns;
        (changed, GameRequest::None)
    }

    fn tick(&mut self, _now_ms: u64) -> (bool, GameRequest) {
        // Tick is handled by advance() called from MarioLive::tick.
        (false, GameRequest::None)
    }

    fn is_frozen(&self) -> bool {
        self.eb
    }

    fn visual_key(&self, _now_ms: u64) -> u64 {
        self.stamp() as u64 | (1u64 << 57)
    }

    fn take_game_over_score(&mut self) -> Option<crate::scores::ScoreEntry> {
        None
    }
}
