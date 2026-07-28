/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Session lifecycle for the Mario port — wraps `MarioGame` with pause
//! handling, input routing, and the `Live` type the `GamesHost`
//! `ActiveGame` enum stores while this game is active.

use crate::host::{HostRequest, UpdateOutput};
use crate::input::ButtonAction;
use crate::plugin::{GameControls, GamePlugin};
use crate::pico8::renderer::{Pico8Screen, ScreenTarget};

use super::MarioGame;

// ── MarioPersisted ────────────────────────────────────────────────────────

/// Always-resident Mario state (survives game switch).
/// Mario has no save slots — just high score tracking.
#[derive(Default)]
pub struct MarioPersisted {
    /// Best score ever achieved (displayed on title screen).
    pub top_score: u32,
}

// ── MarioLive ────────────────────────────────────────────────────────────

/// Only resident while Mario is the active game.
pub struct MarioLive {
    pub game: MarioGame,
    paused: bool,
}

impl MarioLive {
    pub fn new(now_ms: u64, _persisted: &MarioPersisted) -> Self {
        let mut game = MarioGame::new(now_ms as u32);
        game.game_init();
        Self { game, paused: false }
    }

    // ── Queries ───────────────────────────────────────────────────────

    pub fn is_frozen(&self) -> bool {
        self.game.eb
    }

    pub fn stamp(&self) -> u32 {
        self.game.stamp()
    }

    pub fn visual_key(&self, now_ms: u64) -> u64 {
        GamePlugin::visual_key(&self.game, now_ms)
    }

    // ── Input ─────────────────────────────────────────────────────────

    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        if self.paused {
            let request = self.input_pause(c);
            return UpdateOutput { redraw: true, request };
        }

        if c.start == ButtonAction::Pressed {
            self.paused = true;
            return UpdateOutput { redraw: true, request: HostRequest::None };
        }

        let (changed, _) = GamePlugin::handle_input(&mut self.game, c);
        UpdateOutput { redraw: changed, request: HostRequest::None }
    }

    fn input_pause(&mut self, c: &GameControls) -> HostRequest {
        if c.back == ButtonAction::Pressed || c.start == ButtonAction::Pressed {
            self.paused = false;
        } else if c.b == ButtonAction::Pressed {
            return HostRequest::Quit;
        }
        HostRequest::None
    }

    // ── Tick ──────────────────────────────────────────────────────────

    pub fn tick(&mut self, now_ms: u64) -> HostRequest {
        if self.paused {
            return HostRequest::None;
        }
        let mut pico8 = self.game.pico8;
        {
            let mut screen = Pico8Screen::state_only(&mut pico8);
            self.game.advance(&mut screen);
        }
        self.game.pico8 = pico8;
        let _ = now_ms;
        HostRequest::None
    }

    // ── Draw ──────────────────────────────────────────────────────────

    pub fn draw(&mut self, target: ScreenTarget<'_>) {
        let mut pico8 = self.game.pico8;
        let mut screen = Pico8Screen::with_target(&mut pico8, target)
            .with_gfx(crate::mario::data::GFX_DATA);
        self.game.draw(&mut screen);
        self.game.pico8 = pico8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_session_initializes() {
        let persisted = MarioPersisted::default();
        let live = MarioLive::new(12345, &persisted);
        assert!(!live.is_frozen());
        assert_eq!(live.stamp(), 0);
    }

    #[test]
    fn pause_toggle() {
        let mut live = MarioLive::new(0, &MarioPersisted::default());
        assert!(!live.paused);

        let mut c = GameControls::default();
        c.start = ButtonAction::Pressed;
        let out = live.handle_input(&c);
        assert!(out.redraw);
        assert!(live.paused);

        c.start = ButtonAction::Pressed;
        live.handle_input(&c);
        assert!(!live.paused);
    }
}
