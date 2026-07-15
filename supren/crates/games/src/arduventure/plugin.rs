/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GamePlugin implementation for Arduventure.
//!
//! Arduventure is a self-managed game: it has its own title screen, in-game
//! menus, save system, and no external pause. The trait covers gameplay
//! input (button latching) and tick (advance, plus emitting `GameRequest::
//! Quit` when the in-game menu's "quit" is picked). Session init stays in
//! the renderer because it interacts with framework-level save state.

use crate::GameId;
use crate::plugin::{GameControls, GamePlugin, GameRequest, SessionContext};
use crate::scores::ScoreEntry;

use super::{ArduventureGame, ButtonState};

impl GamePlugin for ArduventureGame {
    const ID: GameId = GameId::Arduventure;
    type Options = ();

    fn new_session(_ctx: SessionContext, _opts: &()) -> Self {
        let mut game = ArduventureGame::new();
        game.reset();
        game
    }

    fn handle_input(&mut self, c: &GameControls) -> (bool, GameRequest) {
        let buttons = ButtonState {
            up: c.raw.up,
            down: c.raw.down,
            left: c.raw.left,
            right: c.raw.right,
            a: c.raw.a,
            b: c.raw.b,
            y: c.raw.y,
            start: c.raw.start,
            back: c.raw.back,
        };
        self.set_buttons(buttons);
        (true, GameRequest::None)
    }

    fn tick(&mut self, now_ms: u64) -> (bool, GameRequest) {
        let changed = self.advance(now_ms);
        let req = if self.take_exit_request() {
            GameRequest::Quit
        } else {
            GameRequest::None
        };
        (changed, req)
    }

    fn is_frozen(&self) -> bool {
        false
    }

    fn visual_key(&self, _now_ms: u64) -> u64 {
        self.visual_dirty_key()
    }

    fn take_game_over_score(&mut self) -> Option<ScoreEntry> {
        None
    }
}
