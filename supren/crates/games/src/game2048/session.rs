/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Self-contained 2048 lifecycle — menu, gameplay, pause, scores, and
//! initials entry. `GamesHost` delegates everything here once 2048 is
//! the active game.
//!
//! Split into [`Game2048Persisted`] (scores — survives regardless of
//! whether 2048 is active) and [`Game2048Live`] (gameplay + chrome —
//! only resident while 2048 actually is the active game).

use crate::game2048::Game2048;
use crate::host::{HostRequest, UpdateOutput};
use crate::input::{ButtonAction, EncoderAction};
use crate::plugin::{GameControls, GamePlugin, SessionContext};
use crate::scores::{HighScores, ScoreEntry};
use crate::ui::MenuNav;

use super::menu as g2048_menu;
use crate::pico2048::settings::Pico2048Settings;

// ── Internal page ────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Menu,
    Play,
    Pause,
    Scores,
    Initials,
}

// ── Game2048Persisted ────────────────────────────────────────────────

/// Survives regardless of whether 2048 is the active game.
pub struct Game2048Persisted {
    pub(crate) scores: HighScores,
    pub(crate) pending_score: Option<(ScoreEntry, bool)>,
    pub(crate) settings: Pico2048Settings,
    pub(crate) pending_settings: Option<Pico2048Settings>,
}

impl Default for Game2048Persisted {
    fn default() -> Self {
        Self::new()
    }
}

impl Game2048Persisted {
    pub fn new() -> Self {
        Self {
            scores: HighScores::default(),
            pending_score: None,
            settings: Pico2048Settings {
                music_on: true,
                sfx_on: true,
            },
            pending_settings: None,
        }
    }

    pub fn set_scores(&mut self, scores: HighScores) {
        self.scores = scores;
    }

    pub fn take_pending_score(&mut self) -> Option<(ScoreEntry, bool)> {
        self.pending_score.take()
    }

    pub fn set_settings(&mut self, settings: Pico2048Settings) {
        self.settings = settings;
    }

    pub fn update_settings(&mut self, settings: Pico2048Settings) {
        self.settings = settings;
        self.pending_settings = Some(settings);
    }

    pub fn take_pending_settings(&mut self) -> Option<Pico2048Settings> {
        self.pending_settings.take()
    }
}

// ── Game2048Live ─────────────────────────────────────────────────────

/// Only resident while 2048 is the active game.
pub struct Game2048Live {
    page: Page,
    /// Page last drawn into each ping-pong buffer — see `SnakeLive`'s
    /// field of the same name for why this is needed per buffer.
    last_page: [Option<Page>; 2],
    pub(crate) game: Option<Game2048>,
    menu_nav: MenuNav,
    pause_nav: MenuNav,
    hs_your_score: Option<u32>,
    initials: [u8; 3],
    initials_cursor: usize,
    initials_entry: Option<ScoreEntry>,
}

impl Default for Game2048Live {
    fn default() -> Self {
        Self::new()
    }
}

impl Game2048Live {
    pub fn new() -> Self {
        Self {
            page: Page::Menu,
            last_page: [None, None],
            game: None,
            menu_nav: MenuNav::new(),
            pause_nav: MenuNav::new(),
            hs_your_score: None,
            initials: *b"AAA",
            initials_cursor: 0,
            initials_entry: None,
        }
    }

    // ── Public queries ───────────────────────────────────────────────

    pub fn is_frozen(&self) -> bool {
        self.game.as_ref().is_some_and(GamePlugin::is_frozen)
    }

    pub fn visual_key(&self, now_ms: u64) -> u64 {
        match self.page {
            Page::Play => self
                .game
                .as_ref()
                .map_or(0, |g| GamePlugin::visual_key(g, now_ms)),
            _ => 0,
        }
    }

    pub fn is_playing(&self) -> bool {
        self.page == Page::Play
    }

    // ── Input ────────────────────────────────────────────────────────

    pub fn handle_input(&mut self, c: &GameControls, p: &mut Game2048Persisted) -> UpdateOutput {
        let request = match self.page {
            Page::Menu => self.input_menu(c),
            Page::Play => self.input_play(c),
            Page::Pause => self.input_pause(c),
            Page::Scores => self.input_scores(c),
            Page::Initials => self.input_initials(c, p),
        };
        UpdateOutput {
            redraw: true,
            request,
        }
    }

    fn input_menu(&mut self, c: &GameControls) -> HostRequest {
        self.menu_nav.step(c, g2048_menu::ITEM_COUNT);
        if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match self.menu_nav.sel {
                g2048_menu::ITEM_START => {
                    self.start_game(c.now_ms);
                }
                g2048_menu::ITEM_SCORES => {
                    self.hs_your_score = None;
                    self.page = Page::Scores;
                }
                _ => {
                    return HostRequest::Quit;
                }
            }
        } else if c.back == ButtonAction::Pressed {
            return HostRequest::Quit;
        }
        HostRequest::None
    }

    fn input_play(&mut self, c: &GameControls) -> HostRequest {
        if self.is_frozen() {
            if c.center == ButtonAction::Pressed
                || c.b == ButtonAction::Pressed
                || c.back == ButtonAction::Pressed
            {
                if self.initials_entry.is_some() {
                    self.page = Page::Initials;
                } else if self.hs_your_score.is_some() {
                    self.page = Page::Scores;
                } else {
                    self.page = Page::Menu;
                    self.game = None;
                }
            }
            return HostRequest::None;
        }
        if c.start == ButtonAction::Pressed {
            self.pause_nav.reset();
            self.page = Page::Pause;
            return HostRequest::None;
        }
        if let Some(g) = self.game.as_mut() {
            GamePlugin::handle_input(g, c);
        }
        HostRequest::None
    }

    fn input_pause(&mut self, c: &GameControls) -> HostRequest {
        self.pause_nav.step(c, 3);
        if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match self.pause_nav.sel {
                0 => self.page = Page::Play,
                1 => self.start_game(c.now_ms),
                _ => {
                    self.page = Page::Menu;
                    self.game = None;
                }
            }
        } else if c.back == ButtonAction::Pressed {
            self.page = Page::Play;
        }
        HostRequest::None
    }

    fn input_scores(&mut self, c: &GameControls) -> HostRequest {
        if c.back == ButtonAction::Pressed
            || c.center == ButtonAction::Pressed
            || c.b == ButtonAction::Pressed
        {
            self.page = Page::Menu;
        }
        HostRequest::None
    }

    fn input_initials(&mut self, c: &GameControls, p: &mut Game2048Persisted) -> HostRequest {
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
        } else if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            if let Some(mut entry) = self.initials_entry.take() {
                entry.initials = self.initials;
                let changed = p.scores.submit(entry);
                p.pending_score = Some((entry, changed));
            }
            self.page = Page::Scores;
        }
        HostRequest::None
    }

    // ── Tick ─────────────────────────────────────────────────────────

    pub fn tick(&mut self, now_ms: u64, p: &Game2048Persisted) {
        if self.page != Page::Play {
            return;
        }
        if let Some(g) = self.game.as_mut() {
            GamePlugin::tick(g, now_ms);
            if GamePlugin::is_frozen(g)
                && let Some(entry) = GamePlugin::take_game_over_score(g)
            {
                let score = entry.score;
                if p.scores.would_place(score) {
                    self.initials = *b"AAA";
                    self.initials_cursor = 0;
                    self.initials_entry = Some(entry);
                }
                self.hs_your_score = Some(score);
            }
        }
    }

    // ── Helpers ──────────────────────────────────────────────────────

    fn start_game(&mut self, now_ms: u64) {
        let ctx = SessionContext {
            now_ms,
            seed: now_ms,
        };
        self.game = Some(Game2048::new_session(ctx, &()));
        self.page = Page::Play;
        self.hs_your_score = None;
        self.initials_entry = None;
    }
}

// ── Rendering (feature-gated) ────────────────────────────────────────

mod render_impl {
    use super::*;
    use crate::game2048::menu as g2048_menu;
    use crate::game2048::render as page_2048;
    use crate::game2048::theme::{DECOR_H, draw_2048_decor};
    use crate::ui::display::{ACCENT_TITLE, TOKYO_BG};
    use crate::ui::{initials as initials_widget, pause as pause_widget, scores as scores_widget};
    use embedded_graphics::draw_target::DrawTarget;
    use embedded_graphics::pixelcolor::Rgb565;
    use embedded_graphics::prelude::Point;

    impl Game2048Live {
        pub fn draw<D: DrawTarget<Color = Rgb565> + supren_render::RawPixelBytes>(
            &mut self,
            target: &mut D,
            needs_full: bool,
            back_idx: usize,
            p: &Game2048Persisted,
        ) {
            if needs_full || self.last_page[back_idx] != Some(self.page) {
                target.clear(TOKYO_BG).ok();
            }
            self.last_page[back_idx] = Some(self.page);
            match self.page {
                Page::Menu => g2048_menu::render(target, self.menu_nav.sel),
                Page::Play => {
                    if let Some(g) = self.game.as_ref() {
                        let best = p.scores.entries[0].score;
                        page_2048::render(target, g, best);
                    }
                }
                Page::Pause => {
                    pause_widget::render(target, ACCENT_TITLE, self.pause_nav.sel, false);
                    draw_2048_decor(target, Point::new(0, 296 - DECOR_H));
                }
                Page::Scores => {
                    let model = scores_widget::Model::Points {
                        header: "2048",
                        table: &p.scores,
                        your_score: self.hs_your_score,
                        sub_unit: "best",
                        show_level: false,
                    };
                    scores_widget::render(target, ACCENT_TITLE, model, false);
                    draw_2048_decor(target, Point::new(0, 296 - DECOR_H));
                }
                Page::Initials => {
                    let mut value: heapless::String<16> = heapless::String::new();
                    if let Some(score) = self.hs_your_score {
                        use core::fmt::Write;
                        let _ = write!(value, "{score}");
                    }
                    initials_widget::render(
                        target,
                        ACCENT_TITLE,
                        &value,
                        &self.initials,
                        self.initials_cursor,
                    );
                    draw_2048_decor(target, Point::new(0, 296 - DECOR_H));
                }
            }
        }
    }
}
