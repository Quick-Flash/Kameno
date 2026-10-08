/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GamePlugin implementation for Snake.

use crate::GameId;
use crate::input::ButtonAction;
use crate::input::GameControls;
use crate::plugin::{CoreGame, GameRequest, SessionContext};
use crate::scores::ScoreEntry;
use supren_no_panic::no_panic;

use super::options::SnakeOptions;
use super::{Direction, Snake};

impl CoreGame for Snake {
    const ID: GameId = GameId::Snake;
    type Options = SnakeOptions;

    #[no_panic]
    fn new_session(ctx: SessionContext, opts: &SnakeOptions) -> Self {
        let (w, h) = opts.size.dims();
        Snake::with_size(ctx.seed, w, h, opts.wrap)
    }

    #[no_panic]
    fn handle_input(&mut self, c: &GameControls) -> (bool, GameRequest) {
        let pressed = |b: ButtonAction| matches!(b, ButtonAction::Pressed);
        let changed = if pressed(c.up) {
            self.set_direction(Direction::Up);
            true
        } else if pressed(c.down) {
            self.set_direction(Direction::Down);
            true
        } else if pressed(c.left) {
            self.set_direction(Direction::Left);
            true
        } else if pressed(c.right) {
            self.set_direction(Direction::Right);
            true
        } else {
            false
        };
        (changed, GameRequest::None)
    }

    #[no_panic]
    fn tick(&mut self, now_ms: u64) -> (bool, GameRequest) {
        (self.tick(now_ms), GameRequest::None)
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        self.game_over
    }

    #[no_panic]
    fn visual_key(&self, _now_ms: u64) -> u64 {
        self.stamp() as u64 | (1 << 62)
    }

    #[no_panic]
    fn take_game_over_score(&mut self) -> Option<ScoreEntry> {
        self.take_game_over_score()
    }
}
