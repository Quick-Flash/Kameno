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
use crate::input::apply_raw_menu_overrides;
use crate::plugin::{CoreGame, GameControls, GameRequest, SessionContext};
use crate::scores::ScoreEntry;

use super::{ArduventureGame, ButtonState};

impl CoreGame for ArduventureGame {
    const ID: GameId = GameId::Arduventure;
    type Options = ();

    fn new_session(_ctx: SessionContext, _opts: &()) -> Self {
        let mut game = ArduventureGame::new();
        game.reset();
        game
    }

    fn handle_input(&mut self, c: &GameControls) -> (bool, GameRequest) {
        let mut raw = c.raw;
        if self.accepts_shared_menu_controls() {
            apply_raw_menu_overrides(&mut raw, c.up, c.down, c.center, c.b, c.encoder);
        }
        let buttons = ButtonState {
            up: raw.up,
            down: raw.down,
            left: raw.left,
            right: raw.right,
            a: raw.a,
            b: raw.b,
            y: raw.y,
            start: raw.start,
            back: raw.back,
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
