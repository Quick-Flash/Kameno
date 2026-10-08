/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GamePlugin implementation for Uncle Worm.

use crate::GameId;
use crate::input::GameControls;
use crate::plugin::{CoreGame, GameRequest, SessionContext};
use crate::scores::ScoreEntry;
use supren_no_panic::no_panic;

use super::UncleWorm;
use super::options::UncleWormOptions;

impl CoreGame for UncleWorm {
    const ID: GameId = GameId::UncleWorm;
    type Options = UncleWormOptions;

    #[no_panic]
    fn new_session(ctx: SessionContext, opts: &UncleWormOptions) -> Self {
        UncleWorm::with_speed(ctx.seed, opts.speed)
    }

    #[no_panic]
    fn handle_input(&mut self, c: &GameControls) -> (bool, GameRequest) {
        let steer = if c.raw.left {
            -1
        } else if c.raw.right {
            1
        } else {
            0
        };
        self.set_steer(steer);
        // Steering changes future motion, not the current frame's pixels.
        (false, GameRequest::None)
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
        self.stamp() as u64 | (1 << 60)
    }

    #[no_panic]
    fn take_game_over_score(&mut self) -> Option<ScoreEntry> {
        self.take_game_over_score()
    }
}
