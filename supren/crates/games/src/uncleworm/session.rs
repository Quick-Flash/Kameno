/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Self-contained Uncle Worm lifecycle — menu, options, gameplay, pause,
//! scores, and initials entry.

use crate::host::{HostRequest, Persisted, UpdateOutput};
use crate::input::{ButtonAction, EncoderAction};
use crate::plugin::{GameControls, GamePlugin, SessionContext};
use crate::scores::{HighScores, ScoreEntry};
use crate::uncleworm::UncleWorm;
use crate::uncleworm::options::UncleWormOptions;

use super::menu as worm_menu;
use super::options::{ITEM_BACK as OPT_BACK, ITEM_COUNT as OPT_COUNT};

// ── Internal page ────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Menu,
    Options,
    Play,
    Pause,
    Scores,
    Initials,
}

// ── UncleWormSession ─────────────────────────────────────────────────

pub struct UncleWormSession {
    pub(crate) options: Persisted<UncleWormOptions>,
    pub(crate) scores: HighScores,
    pub(crate) pending_score: Option<(ScoreEntry, bool)>,

    page: Page,
    pub(crate) game: Option<UncleWorm>,

    menu_sel: usize,
    opt_sel: usize,
    opt_editing: bool,
    pause_sel: usize,
    hs_your_score: Option<u32>,
    initials: [u8; 3],
    initials_cursor: usize,
    initials_entry: Option<ScoreEntry>,
}

impl Default for UncleWormSession {
    fn default() -> Self {
        Self::new()
    }
}

impl UncleWormSession {
    pub fn new() -> Self {
        Self {
            options: Persisted::new(),
            scores: HighScores::default(),
            pending_score: None,
            page: Page::Menu,
            game: None,
            menu_sel: 0,
            opt_sel: 0,
            opt_editing: false,
            pause_sel: 0,
            hs_your_score: None,
            initials: *b"AAA",
            initials_cursor: 0,
            initials_entry: None,
        }
    }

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

    // ── Persistence ─────────────────────────────────────────────────

    pub fn set_options(&mut self, opts: UncleWormOptions) {
        self.options.val = opts;
    }

    pub fn set_scores(&mut self, scores: HighScores) {
        self.scores = scores;
    }

    pub fn take_pending_options(&mut self) -> Option<UncleWormOptions> {
        self.options.take_pending()
    }

    pub fn take_pending_score(&mut self) -> Option<(ScoreEntry, bool)> {
        self.pending_score.take()
    }

    // ── Input ────────────────────────────────────────────────────────

    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        let request = match self.page {
            Page::Menu => self.input_menu(c),
            Page::Options => self.input_options(c),
            Page::Play => self.input_play(c),
            Page::Pause => self.input_pause(c),
            Page::Scores => self.input_scores(c),
            Page::Initials => self.input_initials(c),
        };
        UpdateOutput {
            redraw: true,
            request,
        }
    }

    fn input_menu(&mut self, c: &GameControls) -> HostRequest {
        if c.up == ButtonAction::Pressed || c.encoder == EncoderAction::CounterClockwiseDetent {
            self.menu_sel = if self.menu_sel == 0 {
                worm_menu::ITEM_COUNT - 1
            } else {
                self.menu_sel - 1
            };
        } else if c.down == ButtonAction::Pressed
            || c.encoder == EncoderAction::ClockwiseDetent
        {
            self.menu_sel = (self.menu_sel + 1) % worm_menu::ITEM_COUNT;
        } else if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match self.menu_sel {
                worm_menu::ITEM_START => {
                    self.start_game(c.now_ms);
                }
                worm_menu::ITEM_OPTIONS => {
                    self.opt_sel = 0;
                    self.opt_editing = false;
                    self.page = Page::Options;
                }
                worm_menu::ITEM_SCORES => {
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

    fn input_options(&mut self, c: &GameControls) -> HostRequest {
        if c.up == ButtonAction::Pressed
            || c.up == ButtonAction::HeldRepeating
            || c.encoder == EncoderAction::CounterClockwiseDetent
        {
            if self.opt_editing {
                self.options.val.adjust(self.opt_sel, true);
            } else {
                self.opt_sel = if self.opt_sel == 0 {
                    OPT_COUNT - 1
                } else {
                    self.opt_sel - 1
                };
            }
        } else if c.down == ButtonAction::Pressed
            || c.down == ButtonAction::HeldRepeating
            || c.encoder == EncoderAction::ClockwiseDetent
        {
            if self.opt_editing {
                self.options.val.adjust(self.opt_sel, false);
            } else {
                self.opt_sel = (self.opt_sel + 1) % OPT_COUNT;
            }
        } else if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            if self.opt_editing {
                self.opt_editing = false;
                self.options.persist();
            } else if self.opt_sel == OPT_BACK {
                self.page = Page::Menu;
            } else {
                self.options.snapshot();
                self.opt_editing = true;
            }
        } else if c.back == ButtonAction::Pressed {
            if self.opt_editing {
                self.options.restore();
                self.opt_editing = false;
            } else {
                self.page = Page::Menu;
            }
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
        if c.back == ButtonAction::Pressed {
            self.pause_sel = 0;
            self.page = Page::Pause;
            return HostRequest::None;
        }
        if let Some(g) = self.game.as_mut() {
            GamePlugin::handle_input(g, c);
        }
        HostRequest::None
    }

    fn input_pause(&mut self, c: &GameControls) -> HostRequest {
        if c.up == ButtonAction::Pressed || c.encoder == EncoderAction::CounterClockwiseDetent {
            self.pause_sel = if self.pause_sel == 0 { 2 } else { self.pause_sel - 1 };
        } else if c.down == ButtonAction::Pressed
            || c.encoder == EncoderAction::ClockwiseDetent
        {
            self.pause_sel = (self.pause_sel + 1) % 3;
        } else if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match self.pause_sel {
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

    fn input_initials(&mut self, c: &GameControls) -> HostRequest {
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
                let changed = self.scores.submit(entry);
                self.pending_score = Some((entry, changed));
            }
            self.page = Page::Scores;
        }
        HostRequest::None
    }

    // ── Tick ─────────────────────────────────────────────────────────

    pub fn tick(&mut self, now_ms: u64) {
        if self.page != Page::Play {
            return;
        }
        if let Some(g) = self.game.as_mut() {
            GamePlugin::tick(g, now_ms);
            if GamePlugin::is_frozen(g)
                && let Some(entry) = GamePlugin::take_game_over_score(g)
            {
                let score = entry.score;
                if self.scores.would_place(score) {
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
        let ctx = SessionContext { now_ms };
        self.game = Some(UncleWorm::new_session(ctx, &self.options.val));
        self.page = Page::Play;
        self.hs_your_score = None;
        self.initials_entry = None;
    }
}

// ── Rendering (feature-gated) ────────────────────────────────────────

#[cfg(feature = "render")]
mod render_impl {
    use super::*;
    use crate::uncleworm::menu as worm_menu;
    use crate::uncleworm::options_page as worm_options;
    use crate::uncleworm::render as page_worm;
    use crate::uncleworm::theme::{DECOR_H, draw_worm_decor};
    use crate::ui::display::ACCENT_TITLE;
    use crate::ui::{initials as initials_widget, pause as pause_widget, scores as scores_widget};
    use embedded_graphics::draw_target::DrawTarget;
    use embedded_graphics::pixelcolor::Rgb565;
    use embedded_graphics::prelude::Point;

    impl UncleWormSession {
        pub fn draw<D: DrawTarget<Color = Rgb565>>(
            &mut self,
            target: &mut D,
            needs_full: bool,
        ) {
            match self.page {
                Page::Menu => worm_menu::render(target, self.menu_sel),
                Page::Options => {
                    worm_options::render(
                        target,
                        &self.options.val,
                        self.opt_sel,
                        self.opt_editing,
                    );
                }
                Page::Play => self.draw_gameplay(target, needs_full),
                Page::Pause => {
                    pause_widget::render(target, ACCENT_TITLE, self.pause_sel, false);
                    draw_worm_decor(target, Point::new(24, 296 - DECOR_H));
                }
                Page::Scores => {
                    let model = scores_widget::Model::Points {
                        header: "UNCLE WORM",
                        table: &self.scores,
                        your_score: self.hs_your_score,
                        sub_unit: "lv",
                        show_level: false,
                    };
                    scores_widget::render(target, ACCENT_TITLE, model, false);
                    draw_worm_decor(target, Point::new(24, 296 - DECOR_H));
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
                    draw_worm_decor(target, Point::new(24, 296 - DECOR_H));
                }
            }
        }

        fn draw_gameplay<D: DrawTarget<Color = Rgb565>>(
            &mut self,
            target: &mut D,
            needs_full: bool,
        ) {
            let Some(s) = self.game.as_mut() else {
                return;
            };
            let best = self.scores.entries[0].score;
            let stamp = s.stamp();
            let delta = stamp.wrapping_sub(s.redraw.prev_stamp);
            if needs_full || s.redraw.needs_full || s.level != s.prev_level || delta > 1 {
                page_worm::render(target, s, best);
                s.redraw.needs_full = false;
            } else if delta == 1 {
                let cleared = (s.len == s.redraw.prev_len).then_some(s.redraw.prev_tail);
                page_worm::render_step(target, s, cleared, s.prev_apple, s.prev_complete, best);
            }
            s.redraw.prev_tail = s.segment(s.len - 1);
            s.redraw.prev_len = s.len;
            s.redraw.prev_stamp = stamp;
            s.prev_level = s.level;
            s.prev_apple = s.apple();
            s.prev_complete = s.lvl_complete;
        }
    }
}
