/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Self-contained Tetris lifecycle — menu, options, gameplay (marathon
//! & sprint), pause, scores (points + sprint times), and initials entry.
//!
//! Split into [`TetrisPersisted`] (options + both score tables) and
//! [`TetrisLive`] (gameplay + chrome) — see `snake/session.rs`'s module
//! doc for why.

use crate::host::{HostRequest, Persisted, UpdateOutput};
use crate::input::{ButtonAction, EncoderAction};
use crate::plugin::{CoreGame, GameControls, SessionContext};
use crate::scores::{HighScores, ScoreEntry, SprintEntry, SprintScores};
use crate::tetris::options::TetrisOptions;
use crate::tetris::plugin::TetrisSessionOptions;
use crate::tetris::session::{GameMode, TetrisSession};
use crate::ui::MenuNav;

use super::menu as tetris_menu;
use super::options::{ITEM_BACK as OPT_BACK, ITEM_COUNT as OPT_COUNT};

// ── Internal page ────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Menu,
    Options,
    Play,
    Pause,
    /// `view`: 0 = marathon, 1 = sprint.
    Scores,
    Initials,
}

/// Pending initials submission (marathon score or sprint time).
enum PendingResult {
    Marathon(ScoreEntry),
    Sprint { time_ms: u32, level: u8 },
}

/// Milliseconds to dwell on the frozen board before auto-advancing to scores.
const GAME_OVER_DWELL_MS: u64 = 3000;

// ── TetrisScores — aggregate for GamePlugin::Scores ─────────────────

/// Combined high-score entity for Tetris: marathon ([`HighScores`]) and
/// sprint times ([`SprintScores`]) persisted together as one entity.
#[derive(
    Clone,
    Copy,
    Default,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
)]
pub struct TetrisScores {
    pub marathon: crate::scores::HighScores,
    pub sprint: crate::scores::SprintScores,
}

// ── TetrisPersisted ──────────────────────────────────────────────────

pub struct TetrisPersisted {
    pub(crate) options: Persisted<TetrisOptions>,
    pub(crate) marathon_scores: HighScores,
    pub(crate) sprint_scores: SprintScores,
    pub(crate) pending_marathon_score: Option<(ScoreEntry, bool)>,
    pub(crate) pending_sprint_score: Option<(SprintEntry, bool)>,
}

impl Default for TetrisPersisted {
    fn default() -> Self {
        Self::new()
    }
}

impl TetrisPersisted {
    pub fn new() -> Self {
        Self {
            options: Persisted::new(),
            marathon_scores: HighScores::default(),
            sprint_scores: SprintScores::default(),
            pending_marathon_score: None,
            pending_sprint_score: None,
        }
    }

    pub fn set_options(&mut self, opts: TetrisOptions) {
        self.options.val = opts;
    }

    pub fn set_marathon_scores(&mut self, scores: HighScores) {
        self.marathon_scores = scores;
    }

    pub fn set_sprint_scores(&mut self, scores: SprintScores) {
        self.sprint_scores = scores;
    }

    pub fn take_pending_options(&mut self) -> Option<TetrisOptions> {
        self.options.take_pending()
    }

    pub fn take_pending_marathon_score(&mut self) -> Option<(ScoreEntry, bool)> {
        self.pending_marathon_score.take()
    }

    pub fn take_pending_sprint_score(&mut self) -> Option<(SprintEntry, bool)> {
        self.pending_sprint_score.take()
    }
}

// ── TetrisLive ───────────────────────────────────────────────────────

pub struct TetrisLive {
    // ── current page ──
    page: Page,
    /// Page last drawn into each ping-pong buffer — see `SnakeLive`'s
    /// field of the same name for why this is needed per buffer.
    last_page: [Option<Page>; 2],
    /// `hs_view` last drawn into each ping-pong buffer — the marathon/
    /// sprint high-score toggle changes the on-screen layout (different
    /// row count/labels) without `page` itself changing away from
    /// `Page::Scores`, so it needs its own change-tracking to trigger a
    /// clear.
    last_hs_view: [Option<u8>; 2],
    mode: GameMode,

    // ── gameplay ──
    pub(crate) game: Option<TetrisSession>,

    // ── chrome state ──
    menu_nav: MenuNav,
    opt_sel: usize,
    opt_editing: bool,
    pause_nav: MenuNav,
    /// 0 = marathon view, 1 = sprint view.
    hs_view: u8,
    hs_your_score: Option<u32>,
    hs_your_time: Option<u32>,
    initials: [u8; 3],
    initials_cursor: usize,
    pending_initials: Option<PendingResult>,
    /// Auto-advance timer after game over (if score didn't place).
    game_over_at_ms: Option<u64>,
    last_now_ms: u64,
    strip_snapshot: Option<TetrisStripSnapshot>,
}

#[derive(Clone, Copy)]
struct TetrisStripSnapshot {
    board: [[Option<crate::Color>; crate::tetris::BOARD_WIDTH]; crate::tetris::BOARD_HEIGHT],
    shape: [(u8, u8); 4],
    piece_pos: (i8, i8),
    ghost: i8,
    stamp: u32,
    clearing: u32,
    score: u32,
    lines: u32,
    game_over: bool,
}

impl Default for TetrisLive {
    fn default() -> Self {
        Self::new()
    }
}

impl TetrisLive {
    pub fn new() -> Self {
        Self {
            page: Page::Menu,
            last_page: [None, None],
            last_hs_view: [None, None],
            mode: GameMode::Marathon,
            game: None,
            menu_nav: MenuNav::new(),
            opt_sel: 0,
            opt_editing: false,
            pause_nav: MenuNav::new(),
            hs_view: 0,
            hs_your_score: None,
            hs_your_time: None,
            initials: *b"AAA",
            initials_cursor: 0,
            pending_initials: None,
            game_over_at_ms: None,
            last_now_ms: 0,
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

    /// Screen rows needing repaint for strip mode. Panel GRAM preserves all
    /// rows outside this band; renderer still produces complete pixels inside
    /// it. Piece-only movement uses old/new piece and ghost bounds. Structural
    /// changes remain conservative.
    pub fn strip_dirty_regions(&mut self) -> [Option<(i32, i32)>; 3] {
        const BOARD_Y: i32 = 46;
        const CELL: i32 = 13;
        const BOARD_END: i32 = BOARD_Y + crate::tetris::BOARD_HEIGHT as i32 * CELL;

        let Some(session) = self.game.as_ref().filter(|_| self.page == Page::Play) else {
            self.strip_snapshot = None;
            return [Some((0, crate::ui::display::DISPLAY_HEIGHT)), None, None];
        };
        let game = &session.game;
        let current = TetrisStripSnapshot {
            board: game.board,
            shape: game.current_piece.shape,
            piece_pos: game.piece_pos,
            ghost: game.drop_distance(),
            stamp: session.stamp(),
            clearing: game.clearing_rows(),
            score: game.score,
            lines: game.lines,
            game_over: game.game_over,
        };
        let previous = self.strip_snapshot.replace(current);
        let Some(previous) = previous else {
            return [Some((0, crate::ui::display::DISPLAY_HEIGHT)), None, None];
        };

        if previous.board != current.board
            || previous.clearing != current.clearing
            || previous.score != current.score
            || previous.lines != current.lines
            || previous.game_over != current.game_over
            || previous.stamp == current.stamp
        {
            return [Some((0, crate::ui::display::DISPLAY_HEIGHT)), None, None];
        }

        let bounds = |ghost: bool| {
            let mut min_row = crate::tetris::BOARD_HEIGHT as i32;
            let mut max_row = 0;
            for snapshot in [previous, current] {
                let offset = if ghost { snapshot.ghost as i32 } else { 0 };
                for &(_, dy) in &snapshot.shape {
                    let row = snapshot.piece_pos.1 as i32 + dy as i32 + offset;
                    min_row = min_row.min(row);
                    max_row = max_row.max(row + 1);
                }
            }
            let y0 = (BOARD_Y + min_row.max(0) * CELL).clamp(BOARD_Y, BOARD_END);
            let y1 = (BOARD_Y + max_row.min(crate::tetris::BOARD_HEIGHT as i32) * CELL)
                .clamp(y0, BOARD_END);
            (y0, y1)
        };
        let piece = bounds(false);
        let ghost = bounds(true);
        if piece.1 >= ghost.0 && ghost.1 >= piece.0 {
            [
                Some((piece.0.min(ghost.0), piece.1.max(ghost.1))),
                None,
                None,
            ]
        } else {
            [Some(piece), Some(ghost), None]
        }
    }

    // ── Input ────────────────────────────────────────────────────────

    pub fn handle_input(&mut self, c: &GameControls, p: &mut TetrisPersisted) -> UpdateOutput {
        self.last_now_ms = c.now_ms;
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

    fn input_menu(&mut self, c: &GameControls, p: &TetrisPersisted) -> HostRequest {
        self.menu_nav.step(c, tetris_menu::ITEM_COUNT);
        if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match self.menu_nav.sel {
                tetris_menu::ITEM_START => {
                    self.mode = GameMode::Marathon;
                    self.start_game(c.now_ms, p);
                }
                tetris_menu::ITEM_SPRINT => {
                    self.mode = GameMode::Sprint;
                    self.start_game(c.now_ms, p);
                }
                tetris_menu::ITEM_OPTIONS => {
                    self.opt_sel = 0;
                    self.opt_editing = false;
                    self.page = Page::Options;
                }
                tetris_menu::ITEM_SCORES => {
                    self.hs_your_score = None;
                    self.hs_your_time = None;
                    self.hs_view = 0;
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

    fn input_options(&mut self, c: &GameControls, p: &mut TetrisPersisted) -> HostRequest {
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
                self.advance_after_game_over();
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

    fn input_pause(&mut self, c: &GameControls, p: &TetrisPersisted) -> HostRequest {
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
        if c.up == ButtonAction::Pressed
            || c.down == ButtonAction::Pressed
            || c.encoder == EncoderAction::ClockwiseDetent
            || c.encoder == EncoderAction::CounterClockwiseDetent
        {
            self.hs_view ^= 1;
        } else if c.back == ButtonAction::Pressed
            || c.center == ButtonAction::Pressed
            || c.b == ButtonAction::Pressed
        {
            self.page = Page::Menu;
        }
        HostRequest::None
    }

    fn input_initials(&mut self, c: &GameControls, p: &mut TetrisPersisted) -> HostRequest {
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
            if let Some(pending) = self.pending_initials.take() {
                match pending {
                    PendingResult::Marathon(mut entry) => {
                        entry.initials = self.initials;
                        let changed = p.marathon_scores.submit(entry);
                        p.pending_marathon_score = Some((entry, changed));
                        self.hs_view = 0;
                    }
                    PendingResult::Sprint { time_ms, level } => {
                        let entry = SprintEntry {
                            time_ms,
                            level,
                            initials: self.initials,
                        };
                        let changed = p.sprint_scores.submit(entry);
                        p.pending_sprint_score = Some((entry, changed));
                        self.hs_view = 1;
                    }
                }
            }
            self.page = Page::Scores;
        }
        HostRequest::None
    }

    // ── Tick ─────────────────────────────────────────────────────────

    pub fn tick(&mut self, now_ms: u64, p: &mut TetrisPersisted) {
        self.last_now_ms = now_ms;
        if self.page != Page::Play {
            return;
        }
        if let Some(g) = self.game.as_mut() {
            CoreGame::tick(g, now_ms);

            // Sprint completion — extract the sprint time.
            if let Some(time_ms) = g.take_sprint_result() {
                let level = g.game.level() as u8;
                self.hs_your_time = Some(time_ms);
                if p.sprint_scores.would_place(time_ms) {
                    self.initials = *b"AAA";
                    self.initials_cursor = 0;
                    self.pending_initials = Some(PendingResult::Sprint { time_ms, level });
                }
                // The board is frozen — the dwell timer starts.
                self.game_over_at_ms = Some(now_ms);
            }

            // Marathon game over — extract the score.
            if let Some(entry) = g.take_game_over_score() {
                if g.mode == GameMode::Marathon {
                    let score = entry.score;
                    self.hs_your_score = Some(score);
                    if p.marathon_scores.would_place(score) {
                        self.initials = *b"AAA";
                        self.initials_cursor = 0;
                        self.pending_initials = Some(PendingResult::Marathon(entry));
                    }
                }
                // For sprint top-out: no score/time to record, just dwell.
                if self.game_over_at_ms.is_none() {
                    self.game_over_at_ms = Some(now_ms);
                }
            }

            // Auto-advance after dwell.
            if self.is_frozen()
                && let Some(t) = self.game_over_at_ms
                && now_ms >= t + GAME_OVER_DWELL_MS
            {
                self.advance_after_game_over();
            }
        }
    }

    // ── Helpers ──────────────────────────────────────────────────────

    fn start_game(&mut self, now_ms: u64, p: &TetrisPersisted) {
        let ctx = SessionContext {
            now_ms,
            seed: now_ms,
        };
        let opts = TetrisSessionOptions {
            opts: p.options.val,
            mode: self.mode,
        };
        self.game = Some(TetrisSession::new_session(ctx, &opts));
        self.page = Page::Play;
        self.hs_your_score = None;
        self.hs_your_time = None;
        self.game_over_at_ms = None;
        self.pending_initials = None;
    }

    /// Navigate away from the frozen gameplay screen — either to initials
    /// entry (if the result placed) or straight to scores.
    fn advance_after_game_over(&mut self) {
        self.game_over_at_ms = None;
        if self.pending_initials.is_some() {
            self.page = Page::Initials;
        } else {
            self.hs_view = if self.mode == GameMode::Sprint { 1 } else { 0 };
            self.page = Page::Scores;
        }
    }
}

// ── Rendering (feature-gated) ────────────────────────────────────────

mod render_impl {
    use super::*;
    use crate::tetris::menu as tetris_menu;
    use crate::tetris::options_page as tetris_options;
    use crate::tetris::render as page_tetris;
    use crate::tetris::theme::draw_stack;
    use crate::ui::display::ACCENT_TITLE;
    use crate::ui::display::DISPLAY_WIDTH;
    use crate::ui::display::TOKYO_BG;
    use crate::ui::game_theme::{DECOR_H, draw_block_word, word_width};
    use crate::ui::{initials as initials_widget, pause as pause_widget, scores as scores_widget};
    use embedded_graphics::draw_target::DrawTarget;
    use embedded_graphics::pixelcolor::Rgb565;
    use embedded_graphics::prelude::Point;

    const LOGO_WORD: &[u8] = b"PAUSED";
    const LOGO_BLOCK: i32 = 8;
    const LOGO_Y: i32 = 16;

    impl TetrisLive {
        pub fn draw<D: DrawTarget<Color = Rgb565> + supren_render::RawPixelBytes>(
            &mut self,
            target: &mut D,
            needs_full: bool,
            back_idx: usize,
            p: &TetrisPersisted,
        ) {
            let view_changed =
                self.page == Page::Scores && self.last_hs_view[back_idx] != Some(self.hs_view);
            let needs_full =
                needs_full || self.last_page[back_idx] != Some(self.page) || view_changed;
            if needs_full {
                target.clear(TOKYO_BG).ok();
            }
            self.last_page[back_idx] = Some(self.page);
            self.last_hs_view[back_idx] = Some(self.hs_view);
            match self.page {
                Page::Menu => tetris_menu::render(target, self.menu_nav.sel),
                Page::Options => {
                    tetris_options::render(target, &p.options.val, self.opt_sel, self.opt_editing);
                }
                Page::Play => {
                    let now_ms = self.last_now_ms;
                    let best_score = p.marathon_scores.entries[0].score;
                    let best_sprint = p.sprint_scores.entries[0].time_ms;
                    page_tetris::render(
                        target,
                        self.game.as_ref(),
                        now_ms,
                        best_score,
                        best_sprint,
                    );
                }
                Page::Pause => {
                    // Tetris uses block-letter "PAUSED" instead of plain text.
                    let logo_x = (DISPLAY_WIDTH - word_width(LOGO_WORD, LOGO_BLOCK)) / 2;
                    draw_block_word(target, LOGO_WORD, Point::new(logo_x, LOGO_Y), LOGO_BLOCK);
                    pause_widget::render(target, ACCENT_TITLE, self.pause_nav.sel, false);
                    // Overwrite the plain-text title with block letters again
                    // (pause_widget draws its own title first).
                    draw_block_word(target, LOGO_WORD, Point::new(logo_x, LOGO_Y), LOGO_BLOCK);
                    draw_stack(target, Point::new(0, 296 - DECOR_H));
                }
                Page::Scores => {
                    let model = if self.hs_view == 1 {
                        scores_widget::Model::Times {
                            table: &p.sprint_scores,
                            your_time: self.hs_your_time,
                        }
                    } else {
                        scores_widget::Model::Points {
                            header: "HIGH SCORES",
                            table: &p.marathon_scores,
                            your_score: self.hs_your_score,
                            sub_unit: "lines",
                            show_level: true,
                        }
                    };
                    scores_widget::render(target, ACCENT_TITLE, model, true);
                    draw_stack(target, Point::new(0, 296 - DECOR_H));
                }
                Page::Initials => {
                    let mut value: heapless::String<16> = heapless::String::new();
                    match &self.pending_initials {
                        Some(PendingResult::Marathon(entry)) => {
                            use core::fmt::Write;
                            let _ = write!(value, "{}", entry.score);
                        }
                        Some(PendingResult::Sprint { time_ms, .. }) => {
                            use crate::ui::game_theme::fmt_time;
                            fmt_time(*time_ms, &mut value);
                        }
                        None => {}
                    }
                    initials_widget::render(
                        target,
                        ACCENT_TITLE,
                        &value,
                        &self.initials,
                        self.initials_cursor,
                    );
                    draw_stack(target, Point::new(0, 296 - DECOR_H));
                }
            }
        }
    }
}

// ── impl GamePlugin for TetrisLive ────────────────────────────────────

impl crate::plugin::GamePlugin for TetrisLive {
    const DISPLAY_NAME: &'static str = "Tetris";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"TETRIS",
        sub_unit: "pts",
        show_level: true,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[
        crate::MenuItemKind::Start,
        crate::MenuItemKind::Sprint,
        crate::MenuItemKind::Options,
        crate::MenuItemKind::Scores,
    ];

    type Options = crate::tetris::options::TetrisOptions;
    type Scores = TetrisScores;
    type Save = ();

    fn new_session(
        _ctx: crate::plugin::SessionContext,
        _data: &crate::plugin::GameData<Self>,
    ) -> Self {
        TetrisLive::new()
    }

    fn handle_input(
        &mut self,
        c: &crate::plugin::GameControls,
        data: &mut crate::plugin::GameData<Self>,
    ) -> (bool, crate::plugin::GameRequest) {
        let mut p = TetrisPersisted {
            options: {
                let mut x = crate::host::Persisted::new();
                x.val = data.options.val;
                x
            },
            marathon_scores: data.scores.marathon,
            sprint_scores: data.scores.sprint,
            pending_marathon_score: None,
            pending_sprint_score: None,
        };
        let out = TetrisLive::handle_input(self, c, &mut p);
        data.options.val = p.options.val;
        if p.take_pending_options().is_some() {
            data.options.persist();
        }
        if p.pending_marathon_score.map(|(_, c)| c).unwrap_or(false)
            || p.pending_sprint_score.map(|(_, c)| c).unwrap_or(false)
        {
            data.scores.marathon = p.marathon_scores;
            data.scores.sprint = p.sprint_scores;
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
        let mut p = TetrisPersisted {
            options: {
                let mut x = crate::host::Persisted::new();
                x.val = data.options.val;
                x
            },
            marathon_scores: data.scores.marathon,
            sprint_scores: data.scores.sprint,
            pending_marathon_score: None,
            pending_sprint_score: None,
        };
        TetrisLive::tick(self, now_ms, &mut p);
        crate::plugin::GameRequest::None
    }

    fn is_frozen(&self) -> bool {
        TetrisLive::is_frozen(self)
    }

    fn visual_key(&self, now_ms: u64) -> u64 {
        TetrisLive::visual_key(self, now_ms)
    }

    fn stamp(&self) -> u32 {
        self.game.as_ref().map_or(0, |g| g.stamp())
    }

    fn dirty_regions(&mut self, _display_h: i32) -> crate::plugin::DirtyRegions {
        TetrisLive::strip_dirty_regions(self)
    }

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
        let p = TetrisPersisted {
            options: {
                let mut x = crate::host::Persisted::new();
                x.val = data.options.val;
                x
            },
            marathon_scores: data.scores.marathon,
            sprint_scores: data.scores.sprint,
            pending_marathon_score: None,
            pending_sprint_score: None,
        };
        TetrisLive::draw(self, target, needs_full, back_idx, &p);
        true
    }
}
