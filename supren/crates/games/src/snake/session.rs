/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Self-contained Snake lifecycle — menu, options, gameplay, pause,
//! scores, and initials entry. `GamesHost` delegates everything here
//! once Snake is the active game.
//!
//! Split into two structs: [`SnakePersisted`] (options/scores — must
//! survive regardless of whether Snake is the active game, since it's
//! loaded once at boot and read/written whenever Snake is next entered)
//! and [`SnakeLive`] (gameplay + chrome/menu state — only resident while
//! Snake actually is the active game, inside `GamesHost`'s `ActiveGame`
//! enum, so it doesn't cost RAM for the other 8 games).

use crate::host::{HostRequest, Persisted, UpdateOutput};
use crate::input::{ButtonAction, EncoderAction};
use crate::plugin::{CoreGame, GameControls, SessionContext};
use crate::scores::{HighScores, ScoreEntry};
use crate::snake::Snake;
use crate::snake::options::SnakeOptions;
use crate::ui::MenuNav;

use super::menu as snake_menu;
use super::options::{ITEM_BACK as OPT_BACK, ITEM_COUNT as OPT_COUNT};

// ── Internal page ────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Menu,
    Options,
    Play,
    Pause,
    /// `your_score` is set when arriving from a finished game.
    Scores,
    Initials,
}

// ── SnakePersisted ───────────────────────────────────────────────────

/// Survives regardless of whether Snake is the active game — loaded once
/// at boot (`set_options`/`set_scores`), read/written on every entry,
/// polled by the display task's flash-write drain (`take_pending_*`).
pub struct SnakePersisted {
    pub(crate) options: Persisted<SnakeOptions>,
    pub(crate) scores: HighScores,
    /// Pending score entry to persist (drained by GamesHost).
    pub(crate) pending_score: Option<(ScoreEntry, bool)>,
}

impl Default for SnakePersisted {
    fn default() -> Self {
        Self::new()
    }
}

impl SnakePersisted {
    pub fn new() -> Self {
        Self {
            options: Persisted::new(),
            scores: HighScores::default(),
            pending_score: None,
        }
    }

    pub fn set_options(&mut self, opts: SnakeOptions) {
        self.options.val = opts;
    }

    pub fn set_scores(&mut self, scores: HighScores) {
        self.scores = scores;
    }

    pub fn take_pending_options(&mut self) -> Option<SnakeOptions> {
        self.options.take_pending()
    }

    pub fn take_pending_score(&mut self) -> Option<(ScoreEntry, bool)> {
        self.pending_score.take()
    }
}

// ── SnakeLive ────────────────────────────────────────────────────────

#[derive(Clone, Copy)]
struct SnakeStripSnapshot {
    head: (i8, i8),
    tail: (i8, i8),
    food: (i8, i8),
    len: usize,
    score: u32,
    stamp: u32,
    game_over: bool,
    width: i8,
    height: i8,
}

/// Only resident while Snake is the active game.
pub struct SnakeLive {
    // ── current page ──
    page: Page,
    /// Page last drawn into each ping-pong buffer — a page change that
    /// leaves the top-level `MenuState` unchanged (e.g. Menu → Play)
    /// wouldn't otherwise trigger the framework's own full-screen clear,
    /// so `draw` clears itself the first time each buffer shows a new
    /// page. Tracked per buffer (not just once) since the two buffers are
    /// drawn on alternating frames — a single flag would clear one and
    /// leave the other stale.
    last_page: [Option<Page>; 2],

    // ── gameplay ──
    pub(crate) game: Option<Snake>,

    // ── menu / chrome selection state ──
    menu_nav: MenuNav,
    opt_sel: usize,
    opt_editing: bool,
    pause_nav: MenuNav,
    hs_your_score: Option<u32>,
    initials: [u8; 3],
    initials_cursor: usize,
    initials_entry: Option<ScoreEntry>,
    strip_snapshot: Option<SnakeStripSnapshot>,
}

impl Default for SnakeLive {
    fn default() -> Self {
        Self::new()
    }
}

impl SnakeLive {
    pub fn new() -> Self {
        Self {
            page: Page::Menu,
            last_page: [None, None],
            game: None,
            menu_nav: MenuNav::new(),
            opt_sel: 0,
            opt_editing: false,
            pause_nav: MenuNav::new(),
            hs_your_score: None,
            initials: *b"AAA",
            initials_cursor: 0,
            initials_entry: None,
            strip_snapshot: None,
        }
    }

    // ── Public queries ───────────────────────────────────────────────

    /// True when the gameplay is in a frozen state (game over).
    pub fn is_frozen(&self) -> bool {
        self.game.as_ref().is_some_and(CoreGame::is_frozen)
    }

    /// Visual fingerprint for render-gating.
    pub fn visual_key(&self, now_ms: u64) -> u64 {
        match self.page {
            Page::Play => self
                .game
                .as_ref()
                .map_or(0, |g| CoreGame::visual_key(g, now_ms)),
            // Chrome pages are static — only change on input.
            _ => 0,
        }
    }

    pub fn strip_dirty_regions(&mut self) -> [Option<(i32, i32)>; 3] {
        let Some(s) = self.game.as_ref().filter(|_| self.page == Page::Play) else {
            self.strip_snapshot = None;
            return [Some((0, 320)), None, None];
        };
        let current = SnakeStripSnapshot {
            head: s.segment(0),
            tail: s.segment(s.len - 1),
            food: s.food,
            len: s.len,
            score: s.score,
            stamp: s.stamp(),
            game_over: s.game_over,
            width: s.width(),
            height: s.height(),
        };
        let Some(previous) = self.strip_snapshot.replace(current) else {
            return [Some((0, 320)), None, None];
        };
        if previous.len != current.len
            || previous.score != current.score
            || previous.food != current.food
            || previous.game_over != current.game_over
            || previous.width != current.width
            || previous.height != current.height
            || previous.stamp == current.stamp
        {
            return [Some((0, 320)), None, None];
        }
        let band = |a, b| crate::snake::render::cell_row_band(s, a, b);
        [
            Some(band(previous.head, current.head)),
            Some(band(previous.tail, current.tail)),
            None,
        ]
    }

    /// Whether gameplay is currently active (for single-buffer check).
    pub fn is_playing(&self) -> bool {
        self.page == Page::Play
    }

    // ── Input ────────────────────────────────────────────────────────

    pub fn handle_input(&mut self, c: &GameControls, p: &mut SnakePersisted) -> UpdateOutput {
        let request = match self.page {
            Page::Menu => self.input_menu(c, p),
            Page::Options => self.input_options(c, p),
            Page::Play => self.input_play(c),
            Page::Pause => self.input_pause(c, p),
            Page::Scores => self.input_scores(c),
            Page::Initials => self.input_initials(c, p),
        };
        UpdateOutput {
            redraw: true,
            request,
        }
    }

    fn input_menu(&mut self, c: &GameControls, p: &SnakePersisted) -> HostRequest {
        self.menu_nav.step(c, snake_menu::ITEM_COUNT);
        if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match self.menu_nav.sel {
                snake_menu::ITEM_START => {
                    self.start_game(c.now_ms, p);
                }
                snake_menu::ITEM_OPTIONS => {
                    self.opt_sel = 0;
                    self.opt_editing = false;
                    self.page = Page::Options;
                }
                snake_menu::ITEM_SCORES => {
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

    fn input_options(&mut self, c: &GameControls, p: &mut SnakePersisted) -> HostRequest {
        if c.up == ButtonAction::Pressed
            || c.up == ButtonAction::HeldRepeating
            || c.encoder == EncoderAction::CounterClockwiseDetent
        {
            if self.opt_editing {
                p.options.val.adjust(self.opt_sel, true);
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
                p.options.val.adjust(self.opt_sel, false);
            } else {
                self.opt_sel = (self.opt_sel + 1) % OPT_COUNT;
            }
        } else if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            if self.opt_editing {
                self.opt_editing = false;
                p.options.persist();
            } else if self.opt_sel == OPT_BACK {
                self.page = Page::Menu;
            } else {
                p.options.snapshot();
                self.opt_editing = true;
            }
        } else if c.back == ButtonAction::Pressed {
            if self.opt_editing {
                p.options.restore();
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
        if c.start == ButtonAction::Pressed {
            self.pause_nav.reset();
            self.page = Page::Pause;
            return HostRequest::None;
        }
        if let Some(g) = self.game.as_mut() {
            CoreGame::handle_input(g, c);
        }
        HostRequest::None
    }

    fn input_pause(&mut self, c: &GameControls, p: &SnakePersisted) -> HostRequest {
        self.pause_nav.step(c, 3);
        if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match self.pause_nav.sel {
                0 => self.page = Page::Play,       // Resume
                1 => self.start_game(c.now_ms, p), // Restart
                _ => {
                    self.page = Page::Menu;
                    self.game = None;
                }
            }
        } else if c.back == ButtonAction::Pressed {
            // Back = resume.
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

    fn input_initials(&mut self, c: &GameControls, p: &mut SnakePersisted) -> HostRequest {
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

    pub fn tick(&mut self, now_ms: u64, p: &SnakePersisted) {
        if self.page != Page::Play {
            return;
        }
        if let Some(g) = self.game.as_mut() {
            CoreGame::tick(g, now_ms);
            // Check for game-over transition.
            if CoreGame::is_frozen(g)
                && let Some(entry) = CoreGame::take_game_over_score(g)
            {
                let score = entry.score;
                if p.scores.would_place(score) {
                    self.initials = *b"AAA";
                    self.initials_cursor = 0;
                    self.initials_entry = Some(entry);
                    self.hs_your_score = Some(score);
                } else {
                    self.hs_your_score = Some(score);
                }
            }
        }
    }

    // ── Helpers ──────────────────────────────────────────────────────

    fn start_game(&mut self, now_ms: u64, p: &SnakePersisted) {
        let ctx = SessionContext {
            now_ms,
            seed: now_ms,
        };
        self.game = Some(Snake::new_session(ctx, &p.options.val));
        self.page = Page::Play;
        self.hs_your_score = None;
        self.initials_entry = None;
    }
}

// ── Rendering (feature-gated) ────────────────────────────────────────

mod render_impl {
    use super::*;
    use crate::snake::menu as snake_menu;
    use crate::snake::options_page as snake_options;
    use crate::snake::render as page_snake;
    use crate::snake::theme as snake_theme;
    use crate::ui::display::{ACCENT_TITLE, TOKYO_BG};
    use crate::ui::game_theme::DECOR_H;
    use crate::ui::{initials as initials_widget, pause as pause_widget, scores as scores_widget};
    use embedded_graphics::draw_target::DrawTarget;
    use embedded_graphics::pixelcolor::Rgb565;
    use embedded_graphics::prelude::Point;

    impl SnakeLive {
        /// Draw the current page.
        pub fn draw<D: DrawTarget<Color = Rgb565> + supren_render::RawPixelBytes>(
            &mut self,
            target: &mut D,
            needs_full: bool,
            back_idx: usize,
            p: &SnakePersisted,
        ) {
            // A page change clears the canvas below, so the freshly-blanked
            // page also needs a *full* draw of its own content — an
            // incremental one (e.g. Play's head/tail-only step) would leave
            // everything else it doesn't touch blank.
            let needs_full = needs_full || self.last_page[back_idx] != Some(self.page);
            if needs_full {
                target.clear(TOKYO_BG).ok();
            }
            self.last_page[back_idx] = Some(self.page);
            match self.page {
                Page::Menu => snake_menu::render(target, self.menu_nav.sel),
                Page::Options => {
                    snake_options::render(target, &p.options.val, self.opt_sel, self.opt_editing)
                }
                Page::Play => self.draw_gameplay(target, needs_full, p),
                Page::Pause => {
                    pause_widget::render(target, ACCENT_TITLE, self.pause_nav.sel, false);
                    snake_theme::draw_snake(target, Point::new(0, 296 - DECOR_H));
                }
                Page::Scores => {
                    let model = scores_widget::Model::Points {
                        header: "SCORES",
                        table: &p.scores,
                        your_score: self.hs_your_score,
                        sub_unit: "food",
                        show_level: false,
                    };
                    scores_widget::render(target, ACCENT_TITLE, model, false);
                    snake_theme::draw_snake(target, Point::new(0, 296 - DECOR_H));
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
                    snake_theme::draw_snake(target, Point::new(0, 296 - DECOR_H));
                }
            }
        }

        fn draw_gameplay<D: DrawTarget<Color = Rgb565> + supren_render::RawPixelBytes>(
            &mut self,
            target: &mut D,
            needs_full: bool,
            p: &SnakePersisted,
        ) {
            let Some(s) = self.game.as_mut() else {
                return;
            };
            let best = p.scores.entries[0].score;
            let stamp = s.stamp();
            let delta = stamp.wrapping_sub(s.redraw.prev_stamp);
            if needs_full || s.redraw.needs_full || delta > 1 {
                page_snake::render(target, s, best);
                s.redraw.needs_full = false;
            } else if delta == 1 {
                let cleared = (s.len == s.redraw.prev_len).then_some(s.redraw.prev_tail);
                page_snake::render_step(target, s, cleared, best);
            }
            s.redraw.prev_tail = s.segment(s.len - 1);
            s.redraw.prev_len = s.len;
            s.redraw.prev_stamp = stamp;
        }
    }
}

// ── impl GamePlugin for SnakeLive ─────────────────────────────────────

impl crate::plugin::GamePlugin for SnakeLive {
    const DISPLAY_NAME: &'static str = "Snake";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"SNAKE",
        sub_unit: "pts",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[
        crate::MenuItemKind::Start,
        crate::MenuItemKind::Options,
        crate::MenuItemKind::Scores,
    ];

    type Options = crate::snake::options::SnakeOptions;
    type Scores = crate::scores::HighScores;
    type Save = ();

    fn new_session(
        _ctx: crate::plugin::SessionContext,
        _data: &crate::plugin::GameData<Self>,
    ) -> Self {
        SnakeLive::new()
    }

    fn handle_input(
        &mut self,
        c: &crate::plugin::GameControls,
        data: &mut crate::plugin::GameData<Self>,
    ) -> (bool, crate::plugin::GameRequest) {
        let mut p = SnakePersisted {
            options: {
                let mut x = crate::host::Persisted::new();
                x.val = data.options.val;
                x
            },
            scores: data.scores,
            pending_score: None,
        };
        let out = SnakeLive::handle_input(self, c, &mut p);
        data.options.val = p.options.val;
        if p.options.take_pending().is_some() {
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
        let p = SnakePersisted {
            options: {
                let mut x = crate::host::Persisted::new();
                x.val = data.options.val;
                x
            },
            scores: data.scores,
            pending_score: None,
        };
        SnakeLive::tick(self, now_ms, &p);
        crate::plugin::GameRequest::None
    }

    fn is_frozen(&self) -> bool {
        SnakeLive::is_frozen(self)
    }

    fn visual_key(&self, now_ms: u64) -> u64 {
        SnakeLive::visual_key(self, now_ms)
    }

    fn stamp(&self) -> u32 {
        self.game.as_ref().map_or(0, |g| g.stamp())
    }

    fn wants_single_buffer(&self) -> bool {
        SnakeLive::is_playing(self)
    }

    fn dirty_regions(&mut self, _display_h: i32) -> crate::plugin::DirtyRegions {
        SnakeLive::strip_dirty_regions(self)
    }

    // GamesHost::draw matches over every active game and calls this
    // method; without a real call boundary each game's draw chain inlines
    // together into that one dispatcher — same reasoning as draw_raw's
    // own #[inline(never)] elsewhere in this codebase. See
    // docs/stack-budget.md.
    #[inline(never)]
    fn draw<D>(
        &mut self,
        target: &mut D,
        needs_full: bool,
        back_idx: usize,
        data: &crate::plugin::GameData<Self>,
    ) -> bool
    where
        D: embedded_graphics::draw_target::DrawTarget<
                Color = embedded_graphics::pixelcolor::Rgb565,
            > + supren_render::RawPixelBytes,
    {
        let p = SnakePersisted {
            options: {
                let mut x = crate::host::Persisted::new();
                x.val = data.options.val;
                x
            },
            scores: data.scores,
            pending_score: None,
        };
        SnakeLive::draw(self, target, needs_full, back_idx, &p);
        true
    }
}
