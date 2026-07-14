/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GamePlugin implementation for Block Dude.

use crate::input::{ButtonAction, EncoderAction};
use crate::plugin::{GameControls, GamePlugin, GameRequest, SessionContext};
use crate::scores::ScoreEntry;
use crate::GameId;

use super::{Action, BlockDude};

/// Block Dude session options: which level to start on.
#[derive(Copy, Clone, Default)]
pub struct BlockDudeOptions {
    pub level: usize,
}

impl GamePlugin for BlockDude {
    const ID: GameId = GameId::BlockDude;
    type Options = BlockDudeOptions;

    fn new_session(_ctx: SessionContext, opts: &BlockDudeOptions) -> Self {
        BlockDude::new(opts.level)
    }

    fn handle_input(&mut self, c: &GameControls) -> (bool, GameRequest) {
        // Won-state and framework responses (level advance, progress recording)
        // are handled by the renderer — the trait covers only in-play input.
        let held =
            |b: ButtonAction| matches!(b, ButtonAction::Pressed | ButtonAction::HeldRepeating);
        let pressed = |b: ButtonAction| matches!(b, ButtonAction::Pressed);

        let action = if held(c.left) {
            Action::Left
        } else if held(c.right) {
            Action::Right
        } else if pressed(c.up) {
            Action::Up
        } else if pressed(c.down) || c.a == ButtonAction::Pressed {
            Action::Grab
        } else if c.encoder == EncoderAction::CounterClockwiseDetent {
            Action::Undo
        } else if c.encoder == EncoderAction::ClockwiseDetent {
            Action::Redo
        } else {
            return (false, GameRequest::None);
        };
        (self.input(action), GameRequest::None)
    }

    fn tick(&mut self, _now_ms: u64) -> bool {
        false
    }

    fn is_frozen(&self) -> bool {
        false
    }

    fn visual_key(&self, _now_ms: u64) -> u64 {
        self.stamp() as u64 | (1 << 59)
    }

    fn take_game_over_score(&mut self) -> Option<ScoreEntry> {
        None
    }
}
