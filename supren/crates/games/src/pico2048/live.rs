/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Runtime wrapper for the source-faithful PICO-8 2048 game.

use crate::host::{HostRequest, UpdateOutput};
use crate::input::{ButtonAction, EncoderAction};
use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};
use crate::plugin::GameControls;
use crate::scores::{HighScores, ScoreEntry};

use super::game::Pico2048Game;
use super::settings::Pico2048Settings;

pub struct Pico2048Live {
    pub game: Pico2048Game,
    pico8: Pico8State,
    held: u8,
    previous: u8,
    next_tick_ms: Option<u64>,
    score_reported: bool,
    menu_open: bool,
    high_scores_open: bool,
    initials_entry: Option<ScoreEntry>,
    initials: [u8; 3],
    initials_cursor: usize,
    menu_selection: u8,
    pub music_on: bool,
    pub sfx_on: bool,
}

impl Pico2048Live {
    pub fn new(high_score: u32, seed: u64, settings: Pico2048Settings) -> Self {
        Self {
            game: Pico2048Game::new(seed, high_score),
            pico8: Pico8State::new(),
            held: 0,
            previous: 0,
            next_tick_ms: None,
            score_reported: false,
            menu_open: false,
            high_scores_open: false,
            initials_entry: None,
            initials: *b"AAA",
            initials_cursor: 0,
            menu_selection: 0,
            music_on: settings.music_on,
            sfx_on: settings.sfx_on,
        }
    }

    fn controls_to_bits(c: &GameControls) -> u8 {
        let mut bits = 0;
        if c.raw.left {
            bits |= 1 << 0;
        }
        if c.raw.right {
            bits |= 1 << 1;
        }
        if c.raw.up {
            bits |= 1 << 2;
        }
        if c.raw.down {
            bits |= 1 << 3;
        }
        if c.raw.b {
            bits |= 1 << 5;
        }
        bits
    }

    pub fn handle_input(
        &mut self,
        c: &GameControls,
        persisted: &mut crate::game2048::session::Game2048Persisted,
    ) -> UpdateOutput {
        if self.initials_entry.is_some() {
            self.handle_initials(c, persisted);
        } else if c.back == ButtonAction::Pressed && self.high_scores_open {
            self.high_scores_open = false;
        } else if c.back == ButtonAction::Pressed && !self.menu_open {
            return UpdateOutput {
                redraw: false,
                request: HostRequest::Quit,
            };
        }
        if self.high_scores_open {
            if c.start == ButtonAction::Pressed || c.center == ButtonAction::Pressed {
                self.high_scores_open = false;
            }
        } else if self.menu_open {
            if c.start == ButtonAction::Pressed || c.back == ButtonAction::Pressed {
                self.menu_open = false;
            } else if c.up == ButtonAction::Pressed {
                self.menu_selection = (self.menu_selection + 2) % 3;
            } else if c.down == ButtonAction::Pressed {
                self.menu_selection = (self.menu_selection + 1) % 3;
            } else if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
                match self.menu_selection {
                    0 => self.sfx_on = !self.sfx_on,
                    1 => self.music_on = !self.music_on,
                    _ => self.menu_open = false,
                }
                let settings = Pico2048Settings {
                    music_on: self.music_on,
                    sfx_on: self.sfx_on,
                };
                persisted.update_settings(settings);
            }
        } else if c.center == ButtonAction::Pressed
            && matches!(self.game.state, super::game::GameState::Title)
        {
            self.high_scores_open = true;
        } else if self.game.game_over
            && (c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed)
        {
            self.game.reset_game();
            self.high_scores_open = false;
        } else if c.start == ButtonAction::Pressed
            && matches!(self.game.state, super::game::GameState::Game)
        {
            self.menu_open = true;
            self.menu_selection = 2;
        }
        self.previous = self.held;
        self.held = Self::controls_to_bits(c);
        UpdateOutput {
            redraw: true,
            request: HostRequest::None,
        }
    }

    fn handle_initials(
        &mut self,
        c: &GameControls,
        persisted: &mut crate::game2048::session::Game2048Persisted,
    ) {
        let step_letter = |ch: u8, up: bool| -> u8 {
            match (ch, up) {
                (b'Z', true) => b'A',
                (b'A', false) => b'Z',
                (_, true) => ch + 1,
                (_, false) => ch - 1,
            }
        };
        if c.up == ButtonAction::Pressed
            || c.up == ButtonAction::HeldRepeating
            || c.encoder == EncoderAction::ClockwiseDetent
        {
            self.initials[self.initials_cursor] =
                step_letter(self.initials[self.initials_cursor], true);
        } else if c.down == ButtonAction::Pressed
            || c.down == ButtonAction::HeldRepeating
            || c.encoder == EncoderAction::CounterClockwiseDetent
        {
            self.initials[self.initials_cursor] =
                step_letter(self.initials[self.initials_cursor], false);
        } else if c.right == ButtonAction::Pressed {
            self.initials_cursor = (self.initials_cursor + 1).min(2);
        } else if c.left == ButtonAction::Pressed {
            self.initials_cursor = self.initials_cursor.saturating_sub(1);
        } else if (c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed)
            && let Some(mut entry) = self.initials_entry.take()
        {
            entry.initials = self.initials;
            let changed = persisted.scores.submit(entry);
            persisted.pending_score = Some((entry, changed));
            self.high_scores_open = true;
        }
    }

    pub fn tick(
        &mut self,
        now_ms: u64,
        persisted: &mut crate::game2048::session::Game2048Persisted,
    ) -> HostRequest {
        const FRAME_MS: u64 = 16;
        const MAX_CATCHUP_FRAMES: u8 = 4;
        let mut deadline = *self.next_tick_ms.get_or_insert(now_ms + FRAME_MS);
        let mut caught_up = 0;
        while now_ms >= deadline && caught_up < MAX_CATCHUP_FRAMES {
            if !self.menu_open && self.initials_entry.is_none() {
                self.game.tick(self.held, self.previous);
            }
            self.previous = self.held;
            deadline += FRAME_MS;
            caught_up += 1;
        }
        if now_ms >= deadline {
            deadline = now_ms + FRAME_MS;
        }
        self.next_tick_ms = Some(deadline);
        if self.game.game_over && !self.score_reported {
            let entry = ScoreEntry {
                score: self.game.score,
                level: 0,
                lines: self
                    .game
                    .board
                    .tiles
                    .iter()
                    .map(|t| t.val)
                    .max()
                    .unwrap_or(0),
                ..Default::default()
            };
            if persisted.scores.would_place(entry.score) {
                self.initials = *b"AAA";
                self.initials_cursor = 0;
                self.initials_entry = Some(entry);
            } else {
                self.high_scores_open = true;
            }
            self.score_reported = true;
        } else if !self.game.game_over {
            self.score_reported = false;
        }
        HostRequest::None
    }

    pub fn is_frozen(&self) -> bool {
        self.game.game_over
    }

    pub fn is_playing(&self) -> bool {
        true
    }

    pub fn visual_key(&self, _now_ms: u64) -> u64 {
        self.game.clock as u64
            | ((self.game.state as u64) << 32)
            | ((self.menu_open as u64) << 33)
            | ((self.menu_selection as u64) << 34)
            | ((self.high_scores_open as u64) << 35)
            | ((self.initials_entry.is_some() as u64) << 36)
    }

    pub fn draw(&mut self, target: ScreenTarget<'_>, scores: &HighScores) {
        let mut screen =
            Pico8Screen::with_target(&mut self.pico8, target).with_gfx(super::data::GFX_DATA);
        super::render::draw(&mut self.game, &mut screen);
        if self.high_scores_open {
            super::render::draw_high_scores(&mut screen, scores);
        }
        if let Some(entry) = self.initials_entry {
            super::render::draw_initials(
                &mut screen,
                entry.score,
                &self.initials,
                self.initials_cursor,
            );
        }
        if self.menu_open {
            super::render::draw_settings_menu(
                &mut screen,
                self.menu_selection,
                self.music_on,
                self.sfx_on,
            );
        }
    }
}

// ── impl GamePlugin for Pico2048Live ──────────────────────────────────

impl crate::plugin::GamePlugin for Pico2048Live {
    const DISPLAY_NAME: &'static str = "2048";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"2048",
        sub_unit: "pts",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[
        crate::MenuItemKind::Start,
        crate::MenuItemKind::Options,
        crate::MenuItemKind::Scores,
    ];

    type Options = super::settings::Pico2048Settings;
    type Scores = crate::scores::HighScores;
    type Save = ();

    fn new_session(
        ctx: crate::plugin::SessionContext,
        data: &crate::plugin::GameData<Self>,
    ) -> Self {
        let high_score = data.scores.entries[0].score;
        Pico2048Live::new(high_score, ctx.seed, data.options.val)
    }

    fn handle_input(
        &mut self,
        c: &crate::plugin::GameControls,
        data: &mut crate::plugin::GameData<Self>,
    ) -> (bool, crate::plugin::GameRequest) {
        let mut p = crate::game2048::session::Game2048Persisted {
            scores: data.scores,
            pending_score: None,
            settings: data.options.val,
            pending_settings: None,
        };
        let out = Pico2048Live::handle_input(self, c, &mut p);
        data.options.val = p.settings;
        if p.take_pending_settings().is_some() {
            data.options.persist();
        }
        if p.pending_score.map(|(_, c)| c).unwrap_or(false) {
            data.scores = p.scores;
            data.mark_scores_dirty();
        }
        let req = match out.request {
            crate::host::HostRequest::Quit => crate::plugin::GameRequest::Quit,
            crate::host::HostRequest::None => crate::plugin::GameRequest::None,
        };
        (out.redraw, req)
    }

    fn tick(
        &mut self,
        now_ms: u64,
        data: &mut crate::plugin::GameData<Self>,
    ) -> crate::plugin::GameRequest {
        let mut p = crate::game2048::session::Game2048Persisted {
            scores: data.scores,
            pending_score: None,
            settings: data.options.val,
            pending_settings: None,
        };
        let req = Pico2048Live::tick(self, now_ms, &mut p);
        if p.pending_score.map(|(_, c)| c).unwrap_or(false) {
            data.scores = p.scores;
            data.mark_scores_dirty();
        }
        match req {
            crate::host::HostRequest::Quit => crate::plugin::GameRequest::Quit,
            crate::host::HostRequest::None => crate::plugin::GameRequest::None,
        }
    }

    fn is_frozen(&self) -> bool {
        Pico2048Live::is_frozen(self)
    }

    fn visual_key(&self, now_ms: u64) -> u64 {
        Pico2048Live::visual_key(self, now_ms)
    }

    fn stamp(&self) -> u32 {
        self.game.clock
    }

    fn content_rows(&self, display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
        Some((
            geo.origin_y.max(0),
            (geo.origin_y + geo.scaled_h).min(display_h),
        ))
    }

    // See arduventure/session.rs's `draw_raw` doc comment.
    #[inline(never)]
    fn draw_raw(
        &mut self,
        buf: crate::plugin::StripBuf<'_>,
        data: &crate::plugin::GameData<Self>,
    ) -> bool {
        let target = crate::pico8::renderer::strip_screen_target(
            buf,
            Some(crate::pico8::renderer::NATIVE_H),
        );
        self.draw(target, &data.scores);
        true
    }
}
