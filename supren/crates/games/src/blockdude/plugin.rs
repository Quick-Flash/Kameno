/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GamePlugin implementation for Block Dude.

use crate::GameId;
use crate::input::GameControls;
use crate::input::{ButtonAction, EncoderAction};
use crate::plugin::{CoreGame, GameRequest, SessionContext};
use crate::scores::ScoreEntry;
use supren_no_panic::no_panic;

use super::{Action, BlockDude};

/// Block Dude session options: which level to start on.
#[derive(Copy, Clone, Default)]
pub struct BlockDudeOptions {
    pub level: usize,
}

impl CoreGame for BlockDude {
    const ID: GameId = GameId::BlockDude;
    type Options = BlockDudeOptions;

    #[no_panic]
    fn new_session(_ctx: SessionContext, opts: &BlockDudeOptions) -> Self {
        BlockDude::new(opts.level)
    }

    #[no_panic]
    fn handle_input(&mut self, c: &GameControls) -> (bool, GameRequest) {
        // Won-state: any button advances to the next level, or (none left)
        // asks the framework to return to this game's start menu. Progress
        // recording (is this a new best?) stays in the renderer — it needs
        // flash-backed storage this crate doesn't have.
        if self.won {
            let pressed = |b: ButtonAction| matches!(b, ButtonAction::Pressed);
            let dialed = c.encoder == EncoderAction::ClockwiseDetent
                || c.encoder == EncoderAction::CounterClockwiseDetent;
            let any = pressed(c.left)
                || pressed(c.right)
                || pressed(c.up)
                || pressed(c.down)
                || c.a == ButtonAction::Pressed
                || c.center == ButtonAction::Pressed
                || dialed;
            if !any {
                return (false, GameRequest::None);
            }
            if self.advance_level() {
                return (true, GameRequest::None);
            }
            return (true, GameRequest::OpenMenu);
        }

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

    #[no_panic]
    fn tick(&mut self, _now_ms: u64) -> (bool, GameRequest) {
        (false, GameRequest::None)
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        false
    }

    #[no_panic]
    fn visual_key(&self, _now_ms: u64) -> u64 {
        self.stamp() as u64 | (1 << 59)
    }

    #[no_panic]
    fn take_game_over_score(&mut self) -> Option<ScoreEntry> {
        None
    }
}
