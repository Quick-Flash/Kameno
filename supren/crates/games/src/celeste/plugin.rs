/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GamePlugin implementation for Celeste Classic.
//!
//! Celeste is a self-managed PICO-8 game: it has its own title screen, pause
//! overlay, and save/load slots. The trait covers `is_frozen`, `visual_key`,
//! and `take_game_over_score` (all trivial — Celeste never ends). Session
//! init, tick, and the multi-mode input handlers (title, pause, save UI) stay
//! in the renderer because they need the Pico8State subsystem and framework
//! navigation that live outside CelesteGame.

use crate::plugin::{GameControls, GamePlugin, GameRequest, SessionContext};
use crate::scores::ScoreEntry;
use crate::GameId;

use super::CelesteGame;

impl GamePlugin for CelesteGame {
    const ID: GameId = GameId::Celeste;
    type Options = ();

    fn new_session(_ctx: SessionContext, _opts: &()) -> Self {
        // Celeste needs a seed (Instant::now) and pico8 init + optional
        // checkpoint load — session creation stays in the renderer.
        CelesteGame::new(0)
    }

    fn handle_input(&mut self, c: &GameControls) -> (bool, GameRequest) {
        // Gameplay button latching (d-pad + A jump + B dash).
        // Title/pause/save UI input stays in the renderer (framework navigation).
        let mut btns: u8 = 0;
        if c.raw.left {
            btns |= 1;
        }
        if c.raw.right {
            btns |= 1 << 1;
        }
        if c.raw.up {
            btns |= 1 << 2;
        }
        if c.raw.down {
            btns |= 1 << 3;
        }
        if c.raw.a {
            btns |= 1 << 4;
        }
        if c.raw.b {
            btns |= 1 << 5;
        }
        // Returns the button byte; the caller writes it to the session's
        // `buttons` field which pico8 reads on the next advance().
        // We can't set it here because `buttons` lives in GameSession, not
        // in CelesteGame. The renderer still does the actual latch.
        let _ = btns;
        (true, GameRequest::None)
    }

    fn tick(&mut self, _now_ms: u64) -> bool {
        // Celeste tick needs pico8 state (set_buttons_raw + advance with
        // Pico8Screen) — stays in the renderer's update() match arm.
        false
    }

    fn is_frozen(&self) -> bool {
        false
    }

    fn visual_key(&self, _now_ms: u64) -> u64 {
        self.stamp() as u64 | (1 << 58)
    }

    fn take_game_over_score(&mut self) -> Option<ScoreEntry> {
        None
    }
}
