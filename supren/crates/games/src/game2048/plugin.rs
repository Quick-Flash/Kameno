/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GamePlugin implementation for 2048.

use crate::GameId;
use crate::input::ButtonAction;
use crate::input::GameControls;
use crate::plugin::{CoreGame, GameRequest, SessionContext};
use crate::scores::ScoreEntry;
use supren_no_panic::no_panic;

use super::{Game2048, Move};

impl CoreGame for Game2048 {
    const ID: GameId = GameId::Game2048;
    type Options = ();

    #[no_panic]
    fn new_session(ctx: SessionContext, _opts: &()) -> Self {
        Game2048::new(ctx.seed)
    }

    #[no_panic]
    fn handle_input(&mut self, c: &GameControls) -> (bool, GameRequest) {
        let pressed = |b: ButtonAction| matches!(b, ButtonAction::Pressed);
        let mv = if pressed(c.up) {
            Move::Up
        } else if pressed(c.down) {
            Move::Down
        } else if pressed(c.left) {
            Move::Left
        } else if pressed(c.right) {
            Move::Right
        } else {
            return (false, GameRequest::None);
        };
        (self.make_move(mv), GameRequest::None)
    }

    #[no_panic]
    fn tick(&mut self, _now_ms: u64) -> (bool, GameRequest) {
        (false, GameRequest::None)
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        self.game_over
    }

    #[no_panic]
    fn visual_key(&self, _now_ms: u64) -> u64 {
        self.stamp() as u64 | (1 << 61)
    }

    #[no_panic]
    fn take_game_over_score(&mut self) -> Option<ScoreEntry> {
        self.take_game_over_score()
    }
}
