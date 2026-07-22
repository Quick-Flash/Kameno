/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Session lifecycle for Just One Boss — wraps `JustOneBossGame` with
//! pause handling, input routing, and the `Live` type the `GamesHost`
//! `ActiveGame` enum stores while this game is active.

use crate::input::ButtonAction;
use crate::plugin::{GameControls, GamePlugin};
use crate::host::{HostRequest, UpdateOutput};

use super::JustOneBossGame;

/// Only resident while Just One Boss is the active game.
pub struct JustOneBossLive {
    pub game: JustOneBossGame,
    paused: bool,
}

impl JustOneBossLive {
    pub fn new(now_ms: u64) -> Self {
        let mut game = JustOneBossGame::new(now_ms as u32);
        game.game_init();
        Self {
            game,
            paused: false,
        }
    }

    // ── Public queries ───────────────────────────────────────────────

    pub fn is_frozen(&self) -> bool {
        self.game.game_over
    }

    pub fn stamp(&self) -> u32 {
        self.game.stamp()
    }

    pub fn visual_key(&self, now_ms: u64) -> u64 {
        GamePlugin::visual_key(&self.game, now_ms)
    }

    // ── Input ────────────────────────────────────────────────────────

    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        let (redraw, request) = if self.paused {
            (true, self.input_pause(c))
        } else {
            self.input_play(c)
        };
        UpdateOutput { redraw, request }
    }

    fn input_play(&mut self, c: &GameControls) -> (bool, HostRequest) {
        if c.start == ButtonAction::Pressed {
            self.paused = true;
            self.game.is_paused = true;
            return (true, HostRequest::None);
        }
        let (changed, _) = GamePlugin::handle_input(&mut self.game, c);
        (changed, HostRequest::None)
    }

    fn input_pause(&mut self, c: &GameControls) -> HostRequest {
        if c.back == ButtonAction::Pressed || c.start == ButtonAction::Pressed {
            self.paused = false;
            self.game.is_paused = false;
            return HostRequest::None;
        }
        // Quit from pause
        if c.b == ButtonAction::Pressed {
            return HostRequest::Quit;
        }
        HostRequest::None
    }

    // ── Tick ─────────────────────────────────────────────────────────

    pub fn tick(&mut self, now_ms: u64) -> HostRequest {
        if self.paused || self.game.game_over {
            return HostRequest::None;
        }
        let mut pico8 = self.game.pico8;
        {
            let mut screen =
                crate::celeste::renderer::Pico8Screen::state_only(&mut pico8);
            self.game.advance(&mut screen, now_ms);
        }
        self.game.pico8 = pico8;
        HostRequest::None
    }
}

// ── Rendering (feature-gated) ────────────────────────────────────────

#[cfg(feature = "render")]
mod render_impl {
    use super::*;
    use crate::celeste::renderer::{Pico8Screen, ScreenTarget};

    impl JustOneBossLive {
        /// Run once-per-frame draw preparation before strip rendering.
        pub fn prepare_draw(&mut self) {
            // JOB uses PICO-8 screen — preparation is a no-op for now.
            // Future: advance visual-only state (particles, etc.) here.
        }

        /// Render the game to a PICO-8 screen target (128×128 → scaled).
        pub fn draw(&mut self, target: ScreenTarget<'_>) {
            let mut pico8 = self.game.pico8;
            let mut screen = Pico8Screen::with_target(&mut pico8, target)
                .with_gfx(crate::just_one_boss::data::GFX_DATA);
            self.game.draw(&mut screen);
            self.game.pico8 = pico8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_session_initializes() {
        let live = JustOneBossLive::new(12345);
        assert!(!live.is_frozen());
        assert!(live.game.title_screen.is_some());
        assert!(live.game.curtains.is_some());
    }

    #[test]
    fn pause_toggle() {
        let mut live = JustOneBossLive::new(0);
        assert!(!live.paused);

        let mut c = GameControls::default();
        c.start = ButtonAction::Pressed;
        let out = live.handle_input(&c);
        assert!(out.redraw);
        assert!(live.paused);
        assert!(live.game.is_paused);

        c.start = ButtonAction::Pressed;
        let _out = live.handle_input(&c);
        assert!(!live.paused);
        assert!(!live.game.is_paused);
    }
}
