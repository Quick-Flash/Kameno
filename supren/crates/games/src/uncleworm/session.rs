/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Self-contained Uncle Worm lifecycle — menu, options, gameplay, pause,
//! scores, and initials entry.
//!
//! Split into [`UncleWormPersisted`] (options/scores) and [`UncleWormLive`]
//! (gameplay + chrome) — see `snake/session.rs`'s module doc for why.

use crate::host::{HostRequest, Persisted, UpdateOutput};
use crate::input::GameControls;
use crate::plugin::{CoreGame, SessionContext};
use crate::scores::{HighScores, ScoreEntry};
use crate::text_ext::PutField as _;
use crate::ui::MenuNav;
use crate::uncleworm::UncleWorm;
use crate::uncleworm::options::UncleWormOptions;
use supren_no_panic::no_panic;

use super::menu as worm_menu;
use super::options::ITEM_COUNT as OPT_COUNT;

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
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

impl UncleWormPersisted {
    #[no_panic]
    pub fn new() -> Self {
        Self {
            options: Persisted::new(),
            scores: HighScores::default(),
            pending_score: None,
        }
    }

    #[no_panic]
    pub fn set_options(&mut self, opts: UncleWormOptions) {
        self.options.val = opts;
    }

    #[no_panic]
    pub fn set_scores(&mut self, scores: HighScores) {
        self.scores = scores;
    }

    #[no_panic]
    pub fn take_pending_options(&mut self) -> Option<UncleWormOptions> {
        self.options.take_pending()
    }

    #[no_panic]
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
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

impl UncleWormLive {
    #[no_panic]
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

    #[no_panic]
    pub fn is_frozen(&self) -> bool {
        self.game.as_ref().is_some_and(CoreGame::is_frozen)
    }

    #[no_panic]
    pub fn visual_key(&self, now_ms: u64) -> u64 {
        match self.page {
            Page::Play => self
                .game
                .as_ref()
                .map_or(0, |g| CoreGame::visual_key(g, now_ms)),
            _ => 0,
        }
    }

    #[no_panic]
    pub fn is_playing(&self) -> bool {
        self.page == Page::Play
    }

    #[no_panic]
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

    #[no_panic]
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

    #[no_panic]
    fn input_menu(&mut self, c: &GameControls, p: &UncleWormPersisted) -> HostRequest {
        self.menu_nav.step(c, worm_menu::ITEM_COUNT);
        if c.confirm_pressed() {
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
        } else if c.cancel_pressed() {
            return HostRequest::Quit;
        }
        HostRequest::None
    }

    #[no_panic]
    fn input_options(&mut self, c: &GameControls, p: &mut UncleWormPersisted) -> HostRequest {
        if crate::ui::controls::edit_options(
            c,
            &mut self.opt_sel,
            &mut self.opt_editing,
            OPT_COUNT,
            &mut p.options,
            |options, row, increase| options.adjust(row, increase),
        ) {
            self.page = Page::Menu;
        }
        HostRequest::None
    }

    #[no_panic]
    fn input_play(&mut self, c: &GameControls) -> HostRequest {
        if self.is_frozen() {
            if c.confirm_pressed() || c.cancel_pressed() {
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
        if c.pause_pressed() {
            self.pause_nav.reset();
            self.page = Page::Pause;
            return HostRequest::None;
        }
        if let Some(g) = self.game.as_mut() {
            CoreGame::handle_input(g, c);
        }
        HostRequest::None
    }

    #[no_panic]
    fn input_pause(&mut self, c: &GameControls, p: &UncleWormPersisted) -> HostRequest {
        use crate::ui::pause::{PauseAction, handle_input};
        match handle_input(c, &mut self.pause_nav) {
            Some(PauseAction::Resume) => self.page = Page::Play,
            Some(PauseAction::Restart) => self.start_game(c.now_ms, p),
            Some(PauseAction::Quit) => {
                self.page = Page::Menu;
                self.game = None;
            }
            None => {}
        }
        HostRequest::None
    }

    #[no_panic]
    fn input_scores(&mut self, c: &GameControls) -> HostRequest {
        if c.cancel_pressed() || c.confirm_pressed() {
            self.page = Page::Menu;
        }
        HostRequest::None
    }

    #[no_panic]
    fn input_initials(&mut self, c: &GameControls, p: &mut UncleWormPersisted) -> HostRequest {
        if crate::ui::controls::edit_initials(c, &mut self.initials, &mut self.initials_cursor) {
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

    #[no_panic]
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

    // Building the session and moving it into `self.game` needs two
    // session-sized temporaries; a call boundary keeps them out of the
    // host's input dispatcher frame. See docs/stack-budget.md.
    #[inline(never)]
    #[no_panic]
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
        #[no_panic]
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
                        value.field(score);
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

        #[no_panic]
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

    #[no_panic]
    fn new_session(
        _ctx: crate::plugin::SessionContext,
        _data: &crate::plugin::GameData<Self>,
    ) -> Self {
        UncleWormLive::new()
    }

    #[no_panic]
    fn handle_input(
        &mut self,
        c: &crate::input::GameControls,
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

    #[no_panic]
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

    #[no_panic]
    fn is_frozen(&self) -> bool {
        UncleWormLive::is_frozen(self)
    }

    #[no_panic]
    fn visual_key(&self, now_ms: u64) -> u64 {
        UncleWormLive::visual_key(self, now_ms)
    }

    #[no_panic]
    fn stamp(&self) -> u32 {
        self.game.as_ref().map_or(0, |g| g.stamp())
    }

    #[no_panic]
    fn wants_single_buffer(&self) -> bool {
        UncleWormLive::is_playing(self)
    }

    #[no_panic]
    fn dirty_regions(&mut self, _display_h: i32) -> crate::plugin::DirtyRegions {
        UncleWormLive::strip_dirty_regions(self)
    }

    // GamesHost::draw matches over every active game and calls this
    // method; without a real call boundary each game's draw chain inlines
    // together into that one dispatcher — same reasoning as draw_raw's
    // own #[inline(never)] elsewhere in this codebase. See
    // docs/stack-budget.md.
    #[inline(never)]
    #[no_panic]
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
