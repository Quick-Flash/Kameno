/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Self-contained Block Dude lifecycle — menu, level select, gameplay,
//! and pause. No high-score table — Block Dude tracks per-level best
//! move counts via `BlockDudeProgress`.
//!
//! Split into [`BlockDudePersisted`] (progress) and [`BlockDudeLive`]
//! (gameplay + chrome) — see `snake/session.rs`'s module doc for why.

use crate::blockdude::plugin::BlockDudeOptions;
use crate::blockdude::{BlockDude, BlockDudeProgress, NUM_LEVELS};
use crate::host::{HostRequest, Persisted, UpdateOutput};
use crate::input::{ButtonAction, EncoderAction};
use crate::plugin::{GameControls, GamePlugin, GameRequest, SessionContext};

use super::menu as bd_menu;

// ── Internal page ────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Menu,
    Levels,
    Play,
    Pause,
}

// ── BlockDudePersisted ───────────────────────────────────────────────

pub struct BlockDudePersisted {
    pub(crate) progress: Persisted<BlockDudeProgress>,
}

impl Default for BlockDudePersisted {
    fn default() -> Self {
        Self::new()
    }
}

impl BlockDudePersisted {
    pub fn new() -> Self {
        Self {
            progress: Persisted::new(),
        }
    }

    pub fn set_progress(&mut self, p: BlockDudeProgress) {
        self.progress.val = p;
    }

    pub fn take_pending_progress(&mut self) -> Option<BlockDudeProgress> {
        self.progress.take_pending()
    }
}

// ── BlockDudeLive ────────────────────────────────────────────────────

pub struct BlockDudeLive {
    page: Page,
    /// Page last drawn into each ping-pong buffer — see `SnakeLive`'s
    /// field of the same name for why this is needed per buffer.
    last_page: [Option<Page>; 2],
    pub(crate) game: Option<BlockDude>,

    /// Current level (session-scoped — resets to 0 on game launch).
    level: usize,

    menu_sel: usize,
    /// Selected row in the level-select list.
    level_sel: usize,
    pause_sel: usize,
    strip_snapshot: Option<(i16, i16, bool, bool, u32, i32, i32)>,
}

impl Default for BlockDudeLive {
    fn default() -> Self {
        Self::new()
    }
}

impl BlockDudeLive {
    pub fn new() -> Self {
        Self {
            page: Page::Menu,
            last_page: [None, None],
            game: None,
            level: 0,
            menu_sel: 0,
            level_sel: 0,
            pause_sel: 0,
            strip_snapshot: None,
        }
    }

    pub fn is_frozen(&self) -> bool {
        false // Block Dude never freezes — won state is handled inline.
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

    pub fn strip_dirty_regions(&mut self) -> [Option<(i32, i32)>; 3] {
        const TILE: i32 = 16;
        const BOARD_Y: i32 = 28;
        const BOARD_H: i32 = 292;
        let Some(g) = self.game.as_ref().filter(|_| self.page == Page::Play) else {
            self.strip_snapshot = None;
            return [Some((0, 320)), None, None];
        };
        let level_w = g.width() as i32 * TILE;
        let level_h = g.height() as i32 * TILE;
        let cam_axis = |follow: i32, level_px: i32, view_px: i32| {
            let max = level_px - view_px;
            if max <= 0 { max } else { follow.clamp(0, max) }
        };
        let cam_x = cam_axis(g.x as i32 * TILE + TILE / 2 - 120, level_w, 240);
        let cam_y = cam_axis(g.y as i32 * TILE + TILE / 2 - BOARD_H / 2, level_h, BOARD_H);
        let current = (g.x, g.y, g.holding, g.started(), g.stamp(), cam_x, cam_y);
        let Some(previous) = self.strip_snapshot.replace(current) else {
            return [Some((0, 320)), None, None];
        };
        if previous.5 != cam_x
            || previous.6 != cam_y
            || previous.3 != current.3
            || previous.4 == current.4
            || g.won
        {
            return [Some((0, 320)), None, None];
        }
        let mut y0 = BOARD_Y + (previous.1 as i32 * TILE - cam_y).min(g.y as i32 * TILE - cam_y)
            - if previous.2 || g.holding { TILE } else { 0 };
        let mut y1 =
            BOARD_Y + (previous.1 as i32 * TILE - cam_y).max(g.y as i32 * TILE - cam_y) + TILE;
        if let Some((_, row)) = g.changed_cell() {
            let cell_y = BOARD_Y + row as i32 * TILE - cam_y;
            y0 = y0.min(cell_y);
            y1 = y1.max(cell_y + TILE);
        }
        [
            Some((0, BOARD_Y)),
            Some((y0.clamp(BOARD_Y, 320), y1.clamp(BOARD_Y, 320))),
            None,
        ]

        // ── Input ────────────────────────────────────────────────────────
    }

    pub fn handle_input(&mut self, c: &GameControls, p: &mut BlockDudePersisted) -> UpdateOutput {
        let request = match self.page {
            Page::Menu => self.input_menu(c),
            Page::Levels => self.input_levels(c),
            Page::Play => self.input_play(c, p),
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
                bd_menu::ITEM_COUNT - 1
            } else {
                self.menu_sel - 1
            };
        } else if c.down == ButtonAction::Pressed || c.encoder == EncoderAction::ClockwiseDetent {
            self.menu_sel = (self.menu_sel + 1) % bd_menu::ITEM_COUNT;
        } else if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            match self.menu_sel {
                bd_menu::ITEM_START => {
                    self.level = 0;
                    self.start_game(c.now_ms);
                }
                bd_menu::ITEM_LEVELS => {
                    self.level_sel = self.level.min(NUM_LEVELS.saturating_sub(1));
                    self.page = Page::Levels;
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

    fn input_levels(&mut self, c: &GameControls) -> HostRequest {
        let last = NUM_LEVELS.saturating_sub(1);
        if c.up == ButtonAction::Pressed
            || c.up == ButtonAction::HeldRepeating
            || c.encoder == EncoderAction::CounterClockwiseDetent
        {
            self.level_sel = self.level_sel.saturating_sub(1);
        } else if c.down == ButtonAction::Pressed
            || c.down == ButtonAction::HeldRepeating
            || c.encoder == EncoderAction::ClockwiseDetent
        {
            self.level_sel = (self.level_sel + 1).min(last);
        } else if c.center == ButtonAction::Pressed || c.b == ButtonAction::Pressed {
            self.level = self.level_sel;
            self.start_game(c.now_ms);
        } else if c.back == ButtonAction::Pressed {
            self.page = Page::Menu;
        }
        HostRequest::None
    }

    fn input_play(&mut self, c: &GameControls, p: &mut BlockDudePersisted) -> HostRequest {
        if c.start == ButtonAction::Pressed {
            self.pause_sel = 0;
            self.page = Page::Pause;
            return HostRequest::None;
        }
        if let Some(g) = self.game.as_mut() {
            let was_won = g.won;
            let (_changed, req) = GamePlugin::handle_input(g, c);
            if was_won {
                if matches!(req, GameRequest::OpenMenu) {
                    // All levels complete — return to menu.
                    self.page = Page::Menu;
                    self.game = None;
                } else {
                    self.level = g.level;
                }
            } else if g.won {
                let (level, moves) = (g.level, g.moves);
                self.level = level;
                self.record_best(level, moves, p);
            }
        }
        HostRequest::None
    }

    fn input_pause(&mut self, c: &GameControls) -> HostRequest {
        if c.up == ButtonAction::Pressed || c.encoder == EncoderAction::CounterClockwiseDetent {
            self.pause_sel = if self.pause_sel == 0 {
                2
            } else {
                self.pause_sel - 1
            };
        } else if c.down == ButtonAction::Pressed || c.encoder == EncoderAction::ClockwiseDetent {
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

    pub fn tick(&mut self, _now_ms: u64) {
        // Block Dude is turn-based; nothing to advance on tick.
    }

    // ── Helpers ──────────────────────────────────────────────────────

    fn start_game(&mut self, now_ms: u64) {
        let ctx = SessionContext { now_ms };
        let opts = BlockDudeOptions { level: self.level };
        self.game = Some(BlockDude::new_session(ctx, &opts));
        self.page = Page::Play;
    }

    fn record_best(&mut self, level: usize, moves: u16, p: &mut BlockDudePersisted) {
        if p.progress.val.record_best(level, moves) {
            p.progress.persist();
        }
    }
}

// ── Rendering (feature-gated) ────────────────────────────────────────

#[cfg(feature = "render")]
mod render_impl {
    use super::*;
    use crate::blockdude::levels_page as page_levels;
    use crate::blockdude::menu as bd_menu;
    use crate::blockdude::render as page_bd;
    use crate::blockdude::theme::{ACCENT, draw_pause_controls};
    use crate::ui::display::TOKYO_BG;
    use crate::ui::pause as pause_widget;
    use embedded_graphics::draw_target::DrawTarget;
    use embedded_graphics::pixelcolor::Rgb565;
    use embedded_graphics::prelude::Point;

    impl BlockDudeLive {
        pub fn draw<D: DrawTarget<Color = Rgb565> + supren_render::RawPixelBytes>(
            &mut self,
            target: &mut D,
            needs_full: bool,
            back_idx: usize,
            p: &BlockDudePersisted,
        ) {
            if needs_full || self.last_page[back_idx] != Some(self.page) {
                target.clear(TOKYO_BG).ok();
            }
            self.last_page[back_idx] = Some(self.page);
            match self.page {
                Page::Menu => bd_menu::render(target, self.menu_sel),
                Page::Levels => {
                    page_levels::render(
                        target,
                        self.level_sel,
                        &p.progress.val.best_moves,
                        NUM_LEVELS,
                    );
                }
                Page::Play => {
                    if let Some(g) = self.game.as_ref() {
                        let best = p.progress.val.best_moves.get(g.level).copied().unwrap_or(0);
                        page_bd::render(target, g, best);
                    }
                }
                Page::Pause => {
                    pause_widget::render(target, ACCENT, self.pause_sel, false);
                    draw_pause_controls(target, Point::new(0, 248));
                }
            }
        }
    }
}
