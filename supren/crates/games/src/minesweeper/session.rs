/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Self-contained Minesweeper lifecycle — menu, options, gameplay, and
//! pause.  No scores or initials — Minesweeper doesn't have a high-score
//! table.

use crate::host::{HostRequest, Persisted, UpdateOutput};
use crate::input::{ButtonAction, EncoderAction};
use crate::minesweeper::Minesweeper;
use crate::minesweeper::options::MinesweeperOptions;
use crate::plugin::{GameControls, GamePlugin, SessionContext};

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

// ── MinesweeperSession ───────────────────────────────────────────────

pub struct MinesweeperSession {
    pub(crate) options: Persisted<MinesweeperOptions>,

    page: Page,
    pub(crate) game: Option<Minesweeper>,

    menu_sel: usize,
    opt_sel: usize,
    opt_editing: bool,
    pause_sel: usize,
    last_now_ms: u64,
}

impl Default for MinesweeperSession {
    fn default() -> Self {
        Self::new()
    }
}

impl MinesweeperSession {
    pub fn new() -> Self {
        Self {
            options: Persisted::new(),
            page: Page::Menu,
            game: None,
            menu_sel: 0,
            opt_sel: 0,
            opt_editing: false,
            pause_sel: 0,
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
                .map_or(0, |g| GamePlugin::visual_key(g, now_ms)),
            _ => 0,
        }
    }

    pub fn is_playing(&self) -> bool {
        self.page == Page::Play
    }

    // ── Persistence ─────────────────────────────────────────────────

    pub fn set_options(&mut self, opts: MinesweeperOptions) {
        self.options.val = opts;
    }

    pub fn take_pending_options(&mut self) -> Option<MinesweeperOptions> {
        self.options.take_pending()
    }

    // ── Input ────────────────────────────────────────────────────────

    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        self.last_now_ms = c.now_ms;
        let request = match self.page {
            Page::Menu => self.input_menu(c),
            Page::Options => self.input_options(c),
            Page::Play => self.input_play(c),
            Page::Pause => self.input_pause(c),
        };
        UpdateOutput {
            redraw: true,
            request,
        }
    }

    fn input_menu(&mut self, c: &GameControls) -> HostRequest {
        if c.up == ButtonAction::Pressed || c.encoder == EncoderAction::CounterClockwiseDetent {
            self.menu_sel = if self.menu_sel == 0 {
                ms_menu::ITEM_COUNT - 1
            } else {
                self.menu_sel - 1
            };
        } else if c.down == ButtonAction::Pressed
            || c.encoder == EncoderAction::ClockwiseDetent
        {
            self.menu_sel = (self.menu_sel + 1) % ms_menu::ITEM_COUNT;
        } else if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match self.menu_sel {
                ms_menu::ITEM_START => {
                    self.start_game(c.now_ms);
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
        let frozen = self.is_frozen();
        if frozen {
            let pressed = |b: ButtonAction| {
                matches!(b, ButtonAction::Pressed | ButtonAction::HeldRepeating)
            };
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
                self.start_game(c.now_ms);
                return HostRequest::None;
            }
            if c.back == ButtonAction::Pressed {
                self.page = Page::Menu;
                self.game = None;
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

    // ── Tick ─────────────────────────────────────────────────────────

    pub fn tick(&mut self, now_ms: u64) {
        self.last_now_ms = now_ms;
    }

    // ── Helpers ──────────────────────────────────────────────────────

    fn start_game(&mut self, now_ms: u64) {
        let ctx = SessionContext { now_ms };
        self.game = Some(Minesweeper::new_session(ctx, &self.options.val));
        self.page = Page::Play;
    }
}

// ── Rendering (feature-gated) ────────────────────────────────────────

#[cfg(feature = "render")]
mod render_impl {
    use super::*;
    use crate::minesweeper::menu as ms_menu;
    use crate::minesweeper::options_page as ms_options;
    use crate::minesweeper::render as page_ms;
    use crate::minesweeper::theme::draw_ms_decor;
    use crate::ui::display::ACCENT_TITLE;
    use crate::ui::game_theme::DECOR_H;
    use crate::ui::pause as pause_widget;
    use embedded_graphics::draw_target::DrawTarget;
    use embedded_graphics::pixelcolor::Rgb565;
    use embedded_graphics::prelude::Point;

    impl MinesweeperSession {
        pub fn draw<D: DrawTarget<Color = Rgb565>>(
            &mut self,
            target: &mut D,
            needs_full: bool,
        ) {
            match self.page {
                Page::Menu => ms_menu::render(target, self.menu_sel),
                Page::Options => {
                    ms_options::render(
                        target,
                        &self.options.val,
                        self.opt_sel,
                        self.opt_editing,
                    );
                }
                Page::Play => self.draw_gameplay(target, needs_full),
                Page::Pause => {
                    pause_widget::render(target, ACCENT_TITLE, self.pause_sel, false);
                    draw_ms_decor(target, Point::new(0, 296 - DECOR_H));
                }
            }
        }

        fn draw_gameplay<D: DrawTarget<Color = Rgb565>>(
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
