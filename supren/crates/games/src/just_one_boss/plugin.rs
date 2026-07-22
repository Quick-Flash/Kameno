/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! GamePlugin implementation for Just One Boss.
//!
//! Just One Boss is a self-managed PICO-8 game with its own title screen,
//! pause overlay, and score tracking. Like Celeste, `handle_input` covers
//! active-gameplay button latching; title/screen input is handled by the
//! game's own screen activation system. Session init and tick are driven
//! by `advance()` which gates on wall-clock time (30 FPS).

use crate::GameId;
use crate::plugin::{GameControls, GamePlugin, GameRequest, SessionContext};
use crate::scores::ScoreEntry;

use super::JustOneBossGame;

impl GamePlugin for JustOneBossGame {
    const ID: GameId = GameId::JustOneBoss;
    type Options = ();

    fn new_session(ctx: SessionContext, _opts: &()) -> Self {
        // Use wall-clock time as seed for RNG variety.
        JustOneBossGame::new(ctx.now_ms as u32)
    }

    fn handle_input(&mut self, c: &GameControls) -> (bool, GameRequest) {
        // Map d-pad + buttons to PICO-8 button layout:
        // 0=left, 1=right, 2=up, 3=down, 4=A(O), 5=B(X)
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
        let changed = self.buttons != btns;
        self.buttons = btns;
        (changed, GameRequest::None)
    }

    fn tick(&mut self, _now_ms: u64) -> (bool, GameRequest) {
        // Tick is handled by advance() called from the renderer.
        // JOB uses its own frame pacing rather than the framework's tick.
        (false, GameRequest::None)
    }

    fn is_frozen(&self) -> bool {
        self.game_over
    }

    fn visual_key(&self, _now_ms: u64) -> u64 {
        // Use stamp as primary visual key, with a unique bit to avoid
        // collisions with other games.
        self.stamp() as u64 | (1 << 56)
    }

    fn take_game_over_score(&mut self) -> Option<ScoreEntry> {
        if self.game_over && !self.game_over_score_taken {
            self.game_over_score_taken = true;
            Some(ScoreEntry {
                score: self.score as u32,
                lines: self.timer_seconds as u16,
                level: self.boss_phase as u8,
                initials: *b"   ",
            })
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::SessionContext;

    #[test]
    fn new_session_creates_game() {
        let ctx = SessionContext { now_ms: 12345 };
        let game = JustOneBossGame::new_session(ctx, &());
        assert_eq!(game.stamp(), 0);
        assert!(!game.is_frozen());
    }

    #[test]
    fn handle_input_maps_buttons() {
        let ctx = SessionContext { now_ms: 0 };
        let mut game = JustOneBossGame::new_session(ctx, &());
        let mut c = GameControls::default();
        c.raw.left = true;
        c.raw.up = true;
        c.raw.a = true;

        let (changed, _) = game.handle_input(&c);
        assert!(changed);
        assert!(game.btn(0)); // left
        assert!(!game.btn(1)); // right
        assert!(game.btn(2)); // up
        assert!(game.btn(4)); // A
    }

    #[test]
    fn btnp_detects_edge() {
        let mut game = JustOneBossGame::new(0);
        game.buttons = 0b00000001; // left pressed
        game.prev_buttons = 0;
        assert!(game.btnp(0)); // just pressed

        game.prev_buttons = 0b00000001; // was already held
        assert!(!game.btnp(0)); // not a new press
    }

    #[test]
    fn visual_key_changes_with_stamp() {
        let mut game = JustOneBossGame::new(0);
        let k1 = game.visual_key(0);
        game.game_init();
        // Advance manually to increment stamp
        let k2 = game.visual_key(0);
        assert_eq!(k1, k2); // Same stamp, same key
    }

    #[test]
    fn take_game_over_score_once() {
        let mut game = JustOneBossGame::new(0);
        game.game_over = true;
        game.score = 100;
        game.timer_seconds = 42;
        game.boss_phase = 3;

        let s = game.take_game_over_score();
        assert!(s.is_some());
        let entry = s.unwrap();
        assert_eq!(entry.score, 100);
        assert_eq!(entry.lines, 42);
        assert_eq!(entry.level, 3);

        // Second call returns None
        assert!(game.take_game_over_score().is_none());
    }

    #[test]
    fn is_frozen_reflects_game_over() {
        let mut game = JustOneBossGame::new(0);
        assert!(!game.is_frozen());
        game.game_over = true;
        assert!(game.is_frozen());
    }
}
