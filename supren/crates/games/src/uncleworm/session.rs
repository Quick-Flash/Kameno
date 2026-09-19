/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Self-contained Uncle Worm lifecycle — menu, options, gameplay, pause,
//! scores, and initials entry.
//!
//! Split into [`UncleWormPersisted`] (options/scores) and [`UncleWormLive`]
//! (gameplay + chrome) — see `snake/session.rs`'s module doc for why.

use crate::host::{HostRequest, Persisted, UpdateOutput};
use crate::input::{ButtonAction, EncoderAction};
use crate::plugin::{CoreGame, GameControls, SessionContext};
use crate::scores::{HighScores, ScoreEntry};
use crate::ui::MenuNav;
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

// ── UncleWormPersisted ───────────────────────────────────────────────

pub struct UncleWormPersisted {
    pub(crate) options: Persisted<UncleWormOptions>,
    pub(crate) scores: HighScores,
    pub(crate) pending_score: Option<(ScoreEntry, bool)>,
}

impl Default for UncleWormPersisted {
    fn default() -> Self {
        Self::new()
    }
}

impl UncleWormPersisted {
    pub fn new() -> Self {
        Self {
            options: Persisted::new(),
            scores: HighScores::default(),
            pending_score: None,
        }
    }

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
}

// ── UncleWormLive ────────────────────────────────────────────────────

#[derive(Clone, Copy)]
struct UncleWormStripSnapshot {
    head: (i16, i16),
    tail: (i16, i16),
    apple: Option<crate::uncleworm::Apple>,
    len: usize,
    level: u16,
    score: u32,
    stamp: u32,
    complete: bool,
    game_over: bool,
}

pub struct UncleWormLive {
    page: Page,
    /// Page last drawn into each ping-pong buffer — see `SnakeLive`'s
    /// field of the same name for why this is needed per buffer.
    last_page: [Option<Page>; 2],
    pub(crate) game: Option<UncleWorm>,
    menu_nav: MenuNav,
    opt_sel: usize,
    opt_editing: bool,
    pause_nav: MenuNav,
    hs_your_score: Option<u32>,
    initials: [u8; 3],
    initials_cursor: usize,
    initials_entry: Option<ScoreEntry>,
    strip_snapshot: Option<UncleWormStripSnapshot>,
}

impl Default for UncleWormLive {
    fn default() -> Self {
        Self::new()
    }
}

impl UncleWormLive {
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

    pub fn is_frozen(&self) -> bool {
        self.game.as_ref().is_some_and(CoreGame::is_frozen)
    }

    pub fn visual_key(&self, now_ms: u64) -> u64 {
        match self.page {
            Page::Play => self
                .game
                .as_ref()
                .map_or(0, |g| CoreGame::visual_key(g, now_ms)),
            _ => 0,
        }
    }

    pub fn is_playing(&self) -> bool {
        self.page == Page::Play
    }

    pub fn strip_dirty_regions(&mut self) -> [Option<(i32, i32)>; 3] {
        let Some(g) = self.game.as_ref().filter(|_| self.page == Page::Play) else {
            self.strip_snapshot = None;
            return [Some((0, 320)), None, None];
        };
        let current = UncleWormStripSnapshot {
            head: g.segment(0),
            tail: g.segment(g.len - 1),
            apple: g.apple(),
            len: g.len,
            level: g.level,
            score: g.score,
            stamp: g.stamp(),
            complete: g.lvl_complete,
            game_over: g.game_over,
        };
        let Some(previous) = self.strip_snapshot.replace(current) else {
            return [Some((0, 320)), None, None];
        };
        if previous.apple != current.apple
            || previous.len != current.len
            || previous.level != current.level
            || previous.score != current.score
            || previous.complete != current.complete
            || previous.game_over != current.game_over
            || previous.stamp == current.stamp
        {
            return [Some((0, 320)), None, None];
        }
        let band = |a, b| crate::uncleworm::render::point_row_band(a, b);
        [
            Some(band(previous.head, current.head)),
            Some(band(previous.tail, current.tail)),
            None,
        ]
    }

    // ── Input ────────────────────────────────────────────────────────

    pub fn handle_input(&mut self, c: &GameControls, p: &mut UncleWormPersisted) -> UpdateOutput {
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

    fn input_menu(&mut self, c: &GameControls, p: &UncleWormPersisted) -> HostRequest {
        self.menu_nav.step(c, worm_menu::ITEM_COUNT);
        if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match self.menu_nav.sel {
                worm_menu::ITEM_START => {
                    self.start_game(c.now_ms, p);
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

    fn input_options(&mut self, c: &GameControls, p: &mut UncleWormPersisted) -> HostRequest {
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

    fn input_pause(&mut self, c: &GameControls, p: &UncleWormPersisted) -> HostRequest {
        self.pause_nav.step(c, 3);
        if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match self.pause_nav.sel {
                0 => self.page = Page::Play,
                1 => self.start_game(c.now_ms, p),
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

    fn input_initials(&mut self, c: &GameControls, p: &mut UncleWormPersisted) -> HostRequest {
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

    pub fn tick(&mut self, now_ms: u64, p: &UncleWormPersisted) {
        if self.page != Page::Play {
            return;
        }
        if let Some(g) = self.game.as_mut() {
            CoreGame::tick(g, now_ms);
            if CoreGame::is_frozen(g)
                && let Some(entry) = CoreGame::take_game_over_score(g)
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

    fn start_game(&mut self, now_ms: u64, p: &UncleWormPersisted) {
        let ctx = SessionContext {
            now_ms,
            seed: now_ms,
        };
        self.game = Some(UncleWorm::new_session(ctx, &p.options.val));
        self.page = Page::Play;
        self.hs_your_score = None;
        self.initials_entry = None;
    }
}

// ── Rendering (feature-gated) ────────────────────────────────────────

mod render_impl {
    use super::*;
    use crate::ui::display::{ACCENT_TITLE, TOKYO_BG};
    use crate::ui::{initials as initials_widget, pause as pause_widget, scores as scores_widget};
    use crate::uncleworm::menu as worm_menu;
    use crate::uncleworm::options_page as worm_options;
    use crate::uncleworm::render as page_worm;
    use crate::uncleworm::theme::{DECOR_H, draw_worm_decor};
    use embedded_graphics::draw_target::DrawTarget;
    use embedded_graphics::pixelcolor::Rgb565;
    use embedded_graphics::prelude::Point;

    impl UncleWormLive {
        pub fn draw<D: DrawTarget<Color = Rgb565> + supren_render::RawPixelBytes>(
            &mut self,
            target: &mut D,
            needs_full: bool,
            back_idx: usize,
            p: &UncleWormPersisted,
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
                Page::Menu => worm_menu::render(target, self.menu_nav.sel),
                Page::Options => {
                    worm_options::render(target, &p.options.val, self.opt_sel, self.opt_editing);
                }
                Page::Play => self.draw_gameplay(target, needs_full, p),
                Page::Pause => {
                    pause_widget::render(target, ACCENT_TITLE, self.pause_nav.sel, false);
                    draw_worm_decor(target, Point::new(24, 296 - DECOR_H));
                }
                Page::Scores => {
                    let model = scores_widget::Model::Points {
                        header: "UNCLE WORM",
                        table: &p.scores,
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

        fn draw_gameplay<D: DrawTarget<Color = Rgb565> + supren_render::RawPixelBytes>(
            &mut self,
            target: &mut D,
            needs_full: bool,
            p: &UncleWormPersisted,
        ) {
            let Some(s) = self.game.as_mut() else {
                return;
            };
            let best = p.scores.entries[0].score;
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

// ── impl GamePlugin for UncleWormLive ─────────────────────────────────

impl crate::plugin::GamePlugin for UncleWormLive {
    const DISPLAY_NAME: &'static str = "Uncle Worm";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"UNCLE WORM",
        sub_unit: "pts",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[
        crate::MenuItemKind::Start,
        crate::MenuItemKind::Options,
        crate::MenuItemKind::Scores,
    ];

    type Options = crate::uncleworm::options::UncleWormOptions;
    type Scores = crate::scores::HighScores;
    type Save = ();

    fn new_session(
        _ctx: crate::plugin::SessionContext,
        _data: &crate::plugin::GameData<Self>,
    ) -> Self {
        UncleWormLive::new()
    }

    fn handle_input(
        &mut self,
        c: &crate::plugin::GameControls,
        data: &mut crate::plugin::GameData<Self>,
    ) -> (bool, crate::plugin::GameRequest) {
        let mut p = UncleWormPersisted {
            options: {
                let mut x = crate::host::Persisted::new();
                x.val = data.options.val;
                x
            },
            scores: data.scores,
            pending_score: None,
        };
        let out = UncleWormLive::handle_input(self, c, &mut p);
        data.options.val = p.options.val;
        if p.take_pending_options().is_some() {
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
        let p = UncleWormPersisted {
            options: {
                let mut x = crate::host::Persisted::new();
                x.val = data.options.val;
                x
            },
            scores: data.scores,
            pending_score: None,
        };
        UncleWormLive::tick(self, now_ms, &p);
        crate::plugin::GameRequest::None
    }

    fn is_frozen(&self) -> bool {
        UncleWormLive::is_frozen(self)
    }

    fn visual_key(&self, now_ms: u64) -> u64 {
        UncleWormLive::visual_key(self, now_ms)
    }

    fn stamp(&self) -> u32 {
        self.game.as_ref().map_or(0, |g| g.stamp())
    }

    fn wants_single_buffer(&self) -> bool {
        UncleWormLive::is_playing(self)
    }

    fn dirty_regions(&mut self, _display_h: i32) -> crate::plugin::DirtyRegions {
        UncleWormLive::strip_dirty_regions(self)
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
        let p = UncleWormPersisted {
            options: {
                let mut x = crate::host::Persisted::new();
                x.val = data.options.val;
                x
            },
            scores: data.scores,
            pending_score: None,
        };
        UncleWormLive::draw(self, target, needs_full, back_idx, &p);
        true
    }
}
