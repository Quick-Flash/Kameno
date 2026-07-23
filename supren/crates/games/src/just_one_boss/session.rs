/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Session lifecycle for Just One Boss — wraps `JustOneBossGame` with
//! pause handling, input routing, and the `Live` type the `GamesHost`
//! `ActiveGame` enum stores while this game is active.

use crate::host::{HostRequest, UpdateOutput};
use crate::input::ButtonAction;
use crate::plugin::{GameControls, GamePlugin};
use crate::scores::{HighScores, ScoreEntry};

use super::JustOneBossGame;

#[derive(Default)]
pub struct JustOneBossPersisted {
    pub(crate) scores: HighScores,
    pub(crate) pending_score: Option<(ScoreEntry, bool)>,
}

impl JustOneBossPersisted {
    pub fn set_scores(&mut self, scores: HighScores) {
        self.scores = scores;
    }

    pub fn take_pending_score(&mut self) -> Option<(ScoreEntry, bool)> {
        self.pending_score.take()
    }
}

/// Only resident while Just One Boss is the active game.
pub struct JustOneBossLive {
    pub game: JustOneBossGame,
    paused: bool,
    seeded_from_clock: bool,
}

impl JustOneBossLive {
    pub fn new(now_ms: u64, persisted: &JustOneBossPersisted) -> Self {
        let mut game = JustOneBossGame::new(now_ms as u32);
        if let Some(best) = persisted
            .scores
            .entries
            .iter()
            .find(|entry| entry.score > 0)
        {
            game.starting_phase = 1;
            game.best_score = (best.score / 100) as i32;
            game.best_time_seconds = best.lines as i32;
        }
        game.game_init();
        Self {
            game,
            paused: false,
            seeded_from_clock: now_ms != 0,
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

    pub fn tick(&mut self, now_ms: u64, persisted: &mut JustOneBossPersisted) -> HostRequest {
        if self.paused {
            return HostRequest::None;
        }
        if !self.seeded_from_clock {
            self.game.rng.srand(now_ms as u32);
            self.seeded_from_clock = true;
        }
        let mut pico8 = self.game.pico8;
        {
            let mut screen = crate::celeste::renderer::Pico8Screen::state_only(&mut pico8);
            self.game.advance(&mut screen, now_ms);
        }
        self.game.pico8 = pico8;
        if self.game.boss_phase == 5 && !self.game.victory_score_taken {
            self.game.victory_score_taken = true;
            let entry = ScoreEntry {
                score: self.game.score.max(0) as u32 * 100,
                lines: self.game.timer_seconds.max(0) as u16,
                level: if self.game.hard_mode { 2 } else { 1 },
                initials: *b"   ",
            };
            let placed = persisted.scores.submit(entry);
            persisted.pending_score = Some((entry, placed));
            if placed {
                self.game.best_score = self.game.score;
                self.game.best_time_seconds = self.game.timer_seconds;
            }
        }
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
            if self.paused {
                crate::just_one_boss::drawing::draw_pause_overlay(&mut screen);
            }
            self.game.pico8 = pico8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_session_initializes() {
        let live = JustOneBossLive::new(12345, &JustOneBossPersisted::default());
        assert!(!live.is_frozen());
        assert!(live.game.title_screen.is_some());
        assert!(live.game.curtains.is_some());
    }

    #[test]
    fn pause_toggle() {
        let mut live = JustOneBossLive::new(0, &JustOneBossPersisted::default());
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

    #[test]
    fn game_over_does_not_stop_scene_updates() {
        let mut live = JustOneBossLive::new(0, &JustOneBossPersisted::default());
        live.game.game_over = true;

        let mut persisted = JustOneBossPersisted::default();
        live.tick(1_000, &mut persisted);
        live.tick(1_000 + super::super::FRAME_MS, &mut persisted);

        assert_eq!(live.stamp(), 1);
    }

    #[test]
    fn victory_queues_score_once_and_unlocks_hard_mode() {
        let mut persisted = JustOneBossPersisted::default();
        let mut live = JustOneBossLive::new(1, &persisted);
        live.game.boss_phase = 5;
        live.game.score = 123;
        live.game.timer_seconds = 45;

        live.tick(1_000, &mut persisted);
        live.tick(1_100, &mut persisted);

        let (entry, placed) = persisted.take_pending_score().unwrap();
        assert_eq!(entry.score, 12_300);
        assert_eq!(entry.lines, 45);
        assert!(placed);
        assert!(persisted.take_pending_score().is_none());

        let next = JustOneBossLive::new(2, &persisted);
        assert_eq!(next.game.starting_phase, 1);
        assert_eq!(next.game.best_score, 123);
        assert_eq!(next.game.best_time_seconds, 45);
    }
}
