/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Self-contained Minesweeper lifecycle — menu, options, gameplay, and
//! pause. No scores or initials — Minesweeper doesn't have a high-score
//! table.
//!
//! Split into [`MinesweeperPersisted`] (options) and [`MinesweeperLive`]
//! (gameplay + chrome) — see `snake/session.rs`'s module doc for why.

use crate::host::{HostRequest, Persisted, UpdateOutput};
use crate::input::{ButtonAction, EncoderAction};
use crate::minesweeper::Minesweeper;
use crate::minesweeper::options::MinesweeperOptions;
use crate::plugin::{CoreGame, GameControls, SessionContext};
use crate::ui::MenuNav;

use super::menu as ms_menu;
use super::options::{ITEM_BACK as OPT_BACK, ITEM_COUNT as OPT_COUNT};

// ── Internal page ────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Menu,
    Options,
    Play,
    Pause,
}

// ── MinesweeperPersisted ─────────────────────────────────────────────

pub struct MinesweeperPersisted {
    pub(crate) options: Persisted<MinesweeperOptions>,
}

impl Default for MinesweeperPersisted {
    fn default() -> Self {
        Self::new()
    }
}

impl MinesweeperPersisted {
    pub fn new() -> Self {
        Self {
            options: Persisted::new(),
        }
    }

    pub fn set_options(&mut self, opts: MinesweeperOptions) {
        self.options.val = opts;
    }

    pub fn take_pending_options(&mut self) -> Option<MinesweeperOptions> {
        self.options.take_pending()
    }
}

// ── MinesweeperLive ──────────────────────────────────────────────────

pub struct MinesweeperLive {
    page: Page,
    /// Page last drawn into each ping-pong buffer — see `SnakeLive`'s
    /// field of the same name for why this is needed per buffer.
    last_page: [Option<Page>; 2],
    pub(crate) game: Option<Minesweeper>,
    menu_nav: MenuNav,
    opt_sel: usize,
    opt_editing: bool,
    pause_nav: MenuNav,
    last_now_ms: u64,
}

impl Default for MinesweeperLive {
    fn default() -> Self {
        Self::new()
    }
}

impl MinesweeperLive {
    pub fn new() -> Self {
        Self {
            page: Page::Menu,
            last_page: [None, None],
            game: None,
            menu_nav: MenuNav::new(),
            opt_sel: 0,
            opt_editing: false,
            pause_nav: MenuNav::new(),
            last_now_ms: 0,
        }
    }

    pub fn is_frozen(&self) -> bool {
        self.game.as_ref().is_some_and(|m| m.game_over || m.won)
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

    // ── Input ────────────────────────────────────────────────────────

    pub fn handle_input(&mut self, c: &GameControls, p: &mut MinesweeperPersisted) -> UpdateOutput {
        self.last_now_ms = c.now_ms;
        let play_key_before = if self.page == Page::Play {
            Some(self.visual_key(c.now_ms))
        } else {
            None
        };
        let request = match self.page {
            Page::Menu => self.input_menu(c, p),
            Page::Options => self.input_options(c, p),
            Page::Play => self.input_play(c, p),
            Page::Pause => self.input_pause(c, p),
        };
        UpdateOutput {
            // Bounded zoom/pan input can be a visual no-op. Do not force an
            // expensive board render when its visual key stayed unchanged.
            redraw: play_key_before.is_none() || play_key_before != Some(self.visual_key(c.now_ms)),
            request,
        }
    }

    fn input_menu(&mut self, c: &GameControls, p: &MinesweeperPersisted) -> HostRequest {
        self.menu_nav.step(c, ms_menu::ITEM_COUNT);
        if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match self.menu_nav.sel {
                ms_menu::ITEM_START => {
                    self.start_game(c.now_ms, p);
                }
                ms_menu::ITEM_OPTIONS => {
                    self.opt_sel = 0;
                    self.opt_editing = false;
                    self.page = Page::Options;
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

    fn input_options(&mut self, c: &GameControls, p: &mut MinesweeperPersisted) -> HostRequest {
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

    fn input_play(&mut self, c: &GameControls, p: &MinesweeperPersisted) -> HostRequest {
        let frozen = self.is_frozen();
        if frozen {
            let pressed =
                |b: ButtonAction| matches!(b, ButtonAction::Pressed | ButtonAction::HeldRepeating);
            // Encoder always zooms in post-game.
            if let Some(m) = self.game.as_mut() {
                if c.encoder == EncoderAction::ClockwiseDetent {
                    m.zoom_in();
                    return HostRequest::None;
                }
                if c.encoder == EncoderAction::CounterClockwiseDetent {
                    m.zoom_out();
                    return HostRequest::None;
                }
                // D-pad pans the board; first move dismisses the overlay.
                let moved = if pressed(c.up) {
                    m.move_cursor(0, -1)
                } else if pressed(c.down) {
                    m.move_cursor(0, 1)
                } else if pressed(c.left) {
                    m.move_cursor(-1, 0)
                } else if pressed(c.right) {
                    m.move_cursor(1, 0)
                } else {
                    false
                };
                if moved {
                    if !m.post_game_moved {
                        m.needs_full = true;
                    }
                    m.post_game_moved = true;
                    return HostRequest::None;
                }
            }
            // Center = new game.
            if c.center == ButtonAction::Pressed {
                self.start_game(c.now_ms, p);
                return HostRequest::None;
            }
            if c.back == ButtonAction::Pressed {
                self.page = Page::Menu;
                self.game = None;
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

    fn input_pause(&mut self, c: &GameControls, p: &MinesweeperPersisted) -> HostRequest {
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

    // ── Tick ─────────────────────────────────────────────────────────

    pub fn tick(&mut self, now_ms: u64) {
        self.last_now_ms = now_ms;
    }

    // ── Helpers ──────────────────────────────────────────────────────

    fn start_game(&mut self, now_ms: u64, p: &MinesweeperPersisted) {
        let ctx = SessionContext {
            now_ms,
            seed: now_ms,
        };
        self.game = Some(Minesweeper::new_session(ctx, &p.options.val));
        self.page = Page::Play;
    }
}

// ── Rendering (feature-gated) ────────────────────────────────────────

mod render_impl {
    use super::*;
    use crate::minesweeper::menu as ms_menu;
    use crate::minesweeper::options_page as ms_options;
    use crate::minesweeper::render as page_ms;
    use crate::minesweeper::theme::draw_ms_decor;
    use crate::ui::display::{ACCENT_TITLE, TOKYO_BG};
    use crate::ui::game_theme::DECOR_H;
    use crate::ui::pause as pause_widget;
    use embedded_graphics::draw_target::DrawTarget;
    use embedded_graphics::pixelcolor::Rgb565;
    use embedded_graphics::prelude::Point;

    impl MinesweeperLive {
        #[inline(never)]
        pub fn draw<D: DrawTarget<Color = Rgb565> + supren_render::RawPixelBytes>(
            &mut self,
            target: &mut D,
            needs_full: bool,
            back_idx: usize,
            p: &MinesweeperPersisted,
        ) {
            // A page change clears the canvas below, so the freshly-blanked
            // page also needs a *full* draw of its own content — an
            // incremental one would leave everything else it doesn't touch
            // blank.
            let needs_full = needs_full || self.last_page[back_idx] != Some(self.page);
            if needs_full {
                target.clear(TOKYO_BG).ok();
            }
            self.last_page[back_idx] = Some(self.page);
            match self.page {
                Page::Menu => ms_menu::render(target, self.menu_nav.sel),
                Page::Options => {
                    ms_options::render(target, &p.options.val, self.opt_sel, self.opt_editing);
                }
                Page::Play => self.draw_gameplay(target, needs_full),
                Page::Pause => {
                    pause_widget::render(target, ACCENT_TITLE, self.pause_nav.sel, false);
                    draw_ms_decor(target, Point::new(0, 296 - DECOR_H));
                }
            }
        }

        #[inline(never)]
        fn draw_gameplay<D: DrawTarget<Color = Rgb565> + supren_render::RawPixelBytes>(
            &mut self,
            target: &mut D,
            needs_full: bool,
        ) {
            let Some(m) = self.game.as_mut() else {
                return;
            };
            let now_ms = self.last_now_ms;
            let timer_s = if !m.game_over && !m.won {
                now_ms / 1000
            } else {
                0
            };
            let board_stamp = m.stamp;
            let flag_stamp = m.flag_stamp;
            let do_full = needs_full || m.needs_full || board_stamp != m.prev_board_stamp;
            if do_full {
                page_ms::render(target, m, now_ms, !m.post_game_moved);
                m.needs_full = false;
                m.prev_timer_s = timer_s;
                m.prev_flag_stamp = flag_stamp;
            } else {
                let timer_changed = timer_s != m.prev_timer_s;
                let flag_changed = flag_stamp != m.prev_flag_stamp;
                let cursor_moved = m.cursor != m.prev_cursor;

                if timer_changed || flag_changed {
                    page_ms::render_hud(target, m, now_ms, !m.post_game_moved);
                    m.prev_timer_s = timer_s;
                }
                if flag_changed {
                    if let Some(fc) = m.last_flagged {
                        page_ms::render_cells(target, m, &[fc]);
                    }
                    m.prev_flag_stamp = flag_stamp;
                }
                if cursor_moved {
                    let prev = m.prev_cursor;
                    page_ms::render_cells(target, m, &[prev, m.cursor]);
                }
            }
            m.prev_cursor = m.cursor;
            m.prev_board_stamp = board_stamp;
        }
    }
}

// ── impl GamePlugin for MinesweeperLive ───────────────────────────────

impl crate::plugin::GamePlugin for MinesweeperLive {
    const DISPLAY_NAME: &'static str = "Minesweeper";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"MINESWEEPER",
        sub_unit: "",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] =
        &[crate::MenuItemKind::Start, crate::MenuItemKind::Options];

    type Options = crate::minesweeper::options::MinesweeperOptions;
    type Scores = ();
    type Save = ();

    fn new_session(
        _ctx: crate::plugin::SessionContext,
        _data: &crate::plugin::GameData<Self>,
    ) -> Self {
        MinesweeperLive::new()
    }

    fn handle_input(
        &mut self,
        c: &crate::plugin::GameControls,
        data: &mut crate::plugin::GameData<Self>,
    ) -> (bool, crate::plugin::GameRequest) {
        let mut p = MinesweeperPersisted {
            options: {
                let mut x = crate::host::Persisted::new();
                x.val = data.options.val;
                x
            },
        };
        let out = MinesweeperLive::handle_input(self, c, &mut p);
        data.options.val = p.options.val;
        if p.take_pending_options().is_some() {
            data.options.persist();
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
        _data: &mut crate::plugin::GameData<Self>,
    ) -> crate::plugin::GameRequest {
        MinesweeperLive::tick(self, now_ms);
        crate::plugin::GameRequest::None
    }

    fn is_frozen(&self) -> bool {
        MinesweeperLive::is_frozen(self)
    }

    fn visual_key(&self, now_ms: u64) -> u64 {
        MinesweeperLive::visual_key(self, now_ms)
    }

    fn stamp(&self) -> u32 {
        self.game.as_ref().map_or(0, |g| g.stamp())
    }

    fn wants_single_buffer(&self) -> bool {
        MinesweeperLive::is_playing(self)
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
        let p = MinesweeperPersisted {
            options: {
                let mut x = crate::host::Persisted::new();
                x.val = data.options.val;
                x
            },
        };
        MinesweeperLive::draw(self, target, needs_full, back_idx, &p);
        true
    }
}
