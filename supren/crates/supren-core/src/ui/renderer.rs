/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

mod arduventure;
mod blockdude;
mod celeste;
mod celeste2;
mod game2048;
mod minesweeper;
mod snake;
mod tetris;
mod uncleworm;

use blockdude::BlockDudeState;
use embassy_time::Instant;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::pixelcolor::raw::{RawData, RawU16};
use embedded_graphics::primitives::Rectangle;
use matrix_gui::prelude::*;
use supren_protocol::entity::{DataType, SettingDescriptor};
use task_runtime::cpu_monitor::CpuStats;

use crate::EncoderAction;
use crate::io::{ButtonAction, UIControls};
use crate::settings::{GlobalSettings, Profile, all_setting_descriptors};
use crate::ui::calibration::{CalibrationResult, CalibrationWizard};
use crate::ui::display::{
    DISPLAY_HEIGHT, DISPLAY_WIDTH, DisplayData, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG,
};
use crate::ui::menu::{MenuAction, MenuState, MenuSystem, handle_ui_controls};
use crate::ui::pages::{
    about, arduventure as page_ardu, blockdude as page_bd, blockdude_levels as page_bd_levels,
    blockdude_menu, calibration as page_cal, celeste as page_celeste, game_initials, game_pause,
    game_scores, game2048 as page_2048, game2048_menu, games as games_menu, main_menu,
    minesweeper as page_ms, minesweeper_menu, minesweeper_options, nav_menu, profile_select,
    settings, settings_group, snake as page_snake, snake_menu, snake_options, startup,
    tetris as page_tetris, tetris_menu, tetris_options, uncleworm as page_worm, uncleworm_menu,
    uncleworm_options,
};
use supren_games::blockdude::NUM_LEVELS as BD_LEVELS;
use supren_games::celeste::renderer::{Pico8Screen, Pico8State};
use supren_games::game2048::Move as Move2048;
use supren_games::uncleworm::Apple as WormApple;
use supren_games::{
    ArduventureGame, ArduventureSaveSlots, BlockDude, BlockDudeProgress, Celeste2Checkpoint,
    Celeste2Game, Celeste2SaveSlots, CelesteCheckpoint, CelesteGame, CelesteSaveSlots, Game2048,
    GameId, GameMode, HighScores, Minesweeper, MinesweeperOptions, MinesweeperPreset, SAVE_SLOTS,
    ScoreEntry, Snake, SnakeOptions, SprintEntry, SprintScores, TetrisOptions, TetrisSession,
    UncleWorm, UncleWormOptions,
};

/// How long the GAME OVER box stays before auto-advancing to the high-score
/// table when the score didn't place (retry still works during the dwell).
const GAME_OVER_DWELL_MS: u64 = 2500;

/// A qualifying result awaiting initials before submission.
enum PendingResult {
    Points { game: GameId, entry: ScoreEntry },
    Sprint { time_ms: u32, level: u8 },
}

/// The running game — one variant per game. All shared flow (pause, scores,
/// initials, dwell) dispatches on this; adding a game adds a variant here
/// plus its input/update arms.
// Variants differ in size (each game's full board lives inline); boxing the
// larger would need an allocator, which this `no_std` firmware doesn't have.
// The renderer holds exactly one of these, so the slack is a fixed one-off.
#[allow(clippy::large_enum_variant)]
enum GameSession {
    Tetris(TetrisSession),
    Snake {
        game: Snake,
        needs_full: bool,
        prev_tail: (i8, i8),
        prev_len: usize,
        prev_stamp: u32,
    },
    Game2048(Game2048),
    UncleWorm {
        game: UncleWorm,
        needs_full: bool,
        prev_tail: (i16, i16),
        prev_len: usize,
        prev_stamp: u32,
        prev_level: u16,
        prev_apple: Option<WormApple>,
        prev_complete: bool,
    },
    BlockDude(BlockDude),
    Celeste {
        game: CelesteGame,
        pico8: Pico8State,
        buttons: u8,
        title_sel: usize,
        pause_sel: usize,
        save_ui: Option<page_celeste::SaveUiMode>,
        save_sel: usize,
    },
    Minesweeper {
        game: Minesweeper,
        needs_full: bool,
        post_game_moved: bool,
        prev_cursor: (u8, u8),
        prev_board_stamp: u32,
        prev_timer_s: u64,
        prev_flag_stamp: u32,
    },
    Arduventure {
        game: ArduventureGame,
        needs_full: bool,
    },
    Celeste2 {
        game: Celeste2Game,
        pico8: Pico8State,
        buttons: u8,
        title_sel: usize,
        pause_sel: usize,
        save_ui: Option<page_celeste::SaveUiMode>,
        save_sel: usize,
    },
}

impl GameSession {
    fn is_over(&self) -> bool {
        match self {
            Self::Tetris(s) => s.game.is_game_over() || s.is_sprint_done(),
            Self::Snake { game, .. } => game.game_over,
            Self::Game2048(s) => s.game_over,
            Self::UncleWorm { game, .. } => game.game_over,
            // Block Dude has no death; level advance / campaign end is handled
            // in its input path, so the shared "frozen" flow never applies.
            Self::BlockDude(_) => false,
            // Celeste loops forever; there's no game-over state.
            Self::Celeste { .. } => false,
            Self::Celeste2 { .. } => false,
            // Minesweeper handles all post-game controls itself (browse mode,
            // zoom, retry) — never enters the shared frozen-state path.
            Self::Minesweeper { .. } => false,
            // Arduventure loops forever (has its own game-over state internally).
            Self::Arduventure { .. } => false,
        }
    }

    /// Compact fingerprint of everything that affects gameplay pixels this
    /// frame — see `tetris_visual_key` for the tetris composition; snake is
    /// purely stamp-driven (no time-based animation).
    fn visual_key(&self) -> u64 {
        match self {
            Self::Tetris(s) => {
                let now_ms = Instant::now().as_millis();
                let blink = s.clear_blink(now_ms).unwrap_or(false) as u64;
                let danger = !s.game.is_game_over()
                    && s.game.board[..4]
                        .iter()
                        .any(|row| row.iter().any(|c| c.is_some()));
                let pulse = if danger { (now_ms / 250) & 1 } else { 0 };
                let clock_ds = if s.mode == GameMode::Sprint && !s.is_sprint_done() {
                    (s.elapsed_ms() / 100) & 0xFF_FFFF
                } else {
                    0
                };
                (s.stamp() as u64) | (blink << 32) | (pulse << 33) | (clock_ds << 34)
            }
            Self::Snake { game, .. } => game.stamp() as u64 | (1 << 62),
            Self::Game2048(s) => s.stamp() as u64 | (1 << 61),
            Self::UncleWorm { game, .. } => game.stamp() as u64 | (1 << 60),
            Self::BlockDude(g) => g.stamp() as u64 | (1 << 59),
            Self::Celeste { game, .. } => game.stamp() as u64 | (1 << 58),
            Self::Minesweeper { game: m, .. } => {
                let now_ms = Instant::now().as_millis();
                let timer_s = if !m.game_over && !m.won {
                    (now_ms / 1000) & 0xFFFF
                } else {
                    0
                };
                (m.stamp as u64 & 0xFFFFF)
                    | (1u64 << 57)
                    | ((m.cursor_stamp as u64 & 0xFFFF) << 20)
                    | (timer_s << 36)
                    | ((m.flag_stamp as u64 & 0xFF) << 52)
            }
            Self::Arduventure { game, .. } => game.visual_dirty_key(),
            Self::Celeste2 { game, .. } => game.stamp() as u64 | (1 << 55),
        }
    }
}

fn extend_dirty_rows(dirty: &mut Option<(i32, i32)>, rect: Rectangle) {
    let y0 = rect.top_left.y;
    let y1 = y0 + rect.size.height as i32;
    *dirty = Some(match *dirty {
        Some((lo, hi)) => (lo.min(y0), hi.max(y1)),
        None => (y0, y1),
    });
}

/// Unions a `(y0, y1)` row band into an accumulating dirty range. A band of
/// `(0, DISPLAY_HEIGHT)` subsumes any other, so coarse changes that pass it
/// always win over a pending precise band for the same buffer.
fn union_band(dst: &mut Option<(i32, i32)>, band: (i32, i32)) {
    *dst = Some(match *dst {
        Some((lo, hi)) => (lo.min(band.0), hi.max(band.1)),
        None => band,
    });
}

/// An in-place recolor of two list rows in the raw framebuffer: un-highlight
/// `clear_top` (selection colors → normal) and highlight `set_top` (normal →
/// selection). Lets an in-view selection move recolor ~2 rows instead of
/// re-rasterizing any text. Produced by `render` and applied by the display
/// task to the back buffer's bytes (see `UiRenderer::take_row_swap`).
#[derive(Clone, Copy)]
pub struct RowSwap {
    clear_top: Option<i32>,
    set_top: Option<i32>,
    row_h: i32,
    /// Recolor x-extent; excludes the scrollbar column when one is present.
    width: i32,
}

impl RowSwap {
    /// Recolors the rows in `buf` — raw big-endian `Rgb565`, `fb_width`×`fb_height`.
    pub fn apply(&self, buf: &mut [u8], fb_width: usize, fb_height: usize) {
        let normal_bg = RawU16::from(TOKYO_BG).into_inner();
        let normal_fg = RawU16::from(TOKYO_FG).into_inner();
        let sel_bg = RawU16::from(TOKYO_COMMENT).into_inner();
        let sel_fg = RawU16::from(TOKYO_BG).into_inner();
        if let Some(top) = self.set_top {
            recolor_row(
                buf, fb_width, fb_height, top, self.row_h, self.width, normal_bg, sel_bg,
                normal_fg, sel_fg,
            );
        }
        if let Some(top) = self.clear_top {
            recolor_row(
                buf, fb_width, fb_height, top, self.row_h, self.width, sel_bg, normal_bg, sel_fg,
                normal_fg,
            );
        }
    }
}

/// Remaps `from_bg → to_bg` and `from_fg → to_fg` over a single full-width row
/// of the raw framebuffer. Single pass, reading each pixel's original value, so
/// it stays unambiguous even though `sel_fg == normal_bg` (`TOKYO_BG`).
#[allow(clippy::too_many_arguments)]
fn recolor_row(
    buf: &mut [u8],
    fb_width: usize,
    fb_height: usize,
    top: i32,
    row_h: i32,
    width: i32,
    from_bg: u16,
    to_bg: u16,
    from_fg: u16,
    to_fg: u16,
) {
    let y0 = top.clamp(0, fb_height as i32) as usize;
    let y1 = (top + row_h).clamp(0, fb_height as i32) as usize;
    let x_end = (width.max(0) as usize).min(fb_width);
    let stride = fb_width * 2;
    for y in y0..y1 {
        let row = y * stride;
        for x in 0..x_end {
            let off = row + x * 2;
            let v = u16::from_be_bytes([buf[off], buf[off + 1]]);
            let nv = if v == from_bg {
                to_bg
            } else if v == from_fg {
                to_fg
            } else {
                continue;
            };
            let b = nv.to_be_bytes();
            buf[off] = b[0];
            buf[off + 1] = b[1];
        }
    }
}

/// Per-region "needs redraw" flags for one page, duplicated across the two
/// ping-ponged framebuffers. matrix_gui's `RenderState`/`WidgetStates` track a
/// single "needs redraw" flag per widget for whatever buffer is currently
/// being drawn into; with two physical framebuffers rendered on alternating
/// frames, each buffer can be at a different point in catching up to the
/// current content, so each needs its own flag set.
struct PageRenderState<const N: usize> {
    buffers: [[RenderState; N]; 2],
}

impl<const N: usize> PageRenderState<N> {
    fn new() -> Self {
        Self {
            buffers: [RenderState::new_array(), RenderState::new_array()],
        }
    }

    /// `WidgetStates` view of the buffer currently being rendered into.
    fn back(&self, back_is_a: bool) -> WidgetStates<'_> {
        WidgetStates::new(&self.buffers[usize::from(!back_is_a)])
    }

    /// Marks a region dirty in both buffers — for content that changes
    /// independent of which buffer is "back" this frame, so the other
    /// buffer also redraws it the next time it's back.
    fn force_redraw_both<ID: WidgetId>(&self, id: ID) {
        WidgetStates::new(&self.buffers[0]).force_redraw(id);
        WidgetStates::new(&self.buffers[1]).force_redraw(id);
    }
}

// ── Per-game persistent state ────────────────────────────────────────────

/// Per-game options: current value, pre-edit backup, and pending persist.
#[derive(Clone, Copy)]
struct OptState<T: Copy> {
    val: T,
    backup: T,
    pending: Option<T>,
}

impl<T: Copy + Default> OptState<T> {
    fn new() -> Self {
        Self {
            val: T::default(),
            backup: T::default(),
            pending: None,
        }
    }
}

impl<T: Copy> OptState<T> {
    fn snapshot(&mut self) {
        self.backup = self.val;
    }
    fn restore(&mut self) {
        self.val = self.backup;
    }
    fn persist(&mut self) {
        self.pending = Some(self.val);
    }
    fn take_pending(&mut self) -> Option<T> {
        self.pending.take()
    }
}

/// All save/load slot state, grouped across games.
struct GameSaves {
    celeste: CelesteSaveSlots,
    celeste2: Celeste2SaveSlots,
    pending_celeste: Option<CelesteSaveSlots>,
    pending_celeste2: Option<Celeste2SaveSlots>,
    pending_celeste_load: Option<CelesteCheckpoint>,
    pending_celeste2_load: Option<Celeste2Checkpoint>,
    pending_ardu_load: Option<ArduventureSaveSlots>,
}

impl GameSaves {
    fn new() -> Self {
        Self {
            celeste: CelesteSaveSlots::const_default(),
            celeste2: Celeste2SaveSlots::const_default(),
            pending_celeste: None,
            pending_celeste2: None,
            pending_celeste_load: None,
            pending_celeste2_load: None,
            pending_ardu_load: None,
        }
    }
}

pub struct UiRenderer<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize> {
    menu_system: MenuSystem,
    calib_wizard: Option<CalibrationWizard>,
    menu_focus: FocusState<8>,
    settings_focus: FocusState<8>,
    games_focus: FocusState<10>,
    /// Custom-drawn tetris menus own their selection (no matrix_gui focus):
    /// selected item index and a pending center-press activation.
    pause_sel: usize,
    pause_go: bool,
    tmenu_sel: usize,
    /// Options page: selected row, whether its value is being edited, and
    /// the pre-edit value for left-button cancel.
    gopt_sel: usize,
    gopt_editing: bool,
    gopt_force: [bool; 2],
    last_status: Option<(u16, ButtonAction)>,
    buffer_page_kind: [Option<u16>; 2],
    focus_force: [bool; 2],
    settings_focus_force: [bool; 2],
    games_focus_force: [bool; 2],
    pause_focus_force: [bool; 2],
    tmenu_focus_force: [bool; 2],
    /// Initials being entered after a qualifying game, with cursor position.
    initials: [u8; 3],
    initials_cursor: usize,
    initials_force: [bool; 2],
    /// The qualifying result awaiting initials before submission.
    pending_initials_entry: Option<PendingResult>,
    pending_calib_result: Option<CalibrationResult>,
    /// Which game the shared flow pages (menu/play/pause/scores/initials)
    /// currently refer to; set when a game is picked on the Games list.
    active_game: GameId,
    /// The live game while on the GamePlay page (or paused behind the pause
    /// or nav menu); dropped when navigating anywhere else.
    session: Option<GameSession>,
    /// Per-game score tables (indexed by `GameId::index`), loaded from flash
    /// by the display task at startup and refreshed after submissions.
    scores: [HighScores; GameId::COUNT],
    /// A finished game's result awaiting merge + persist by the display task.
    pending_score: Option<(GameId, ScoreEntry)>,
    /// A finished sprint awaiting merge + persist by the display task.
    pending_sprint: Option<SprintEntry>,
    /// Sprint best times, loaded/persisted alongside the marathon table.
    sprint_scores: SprintScores,
    /// Which table the high-scores page shows (marathon or sprint).
    hs_view: u8,
    /// Mode the next game starts in (chosen on the start menu).
    game_mode: GameMode,
    /// The just-finished sprint's time, shown under the sprint table.
    last_game_time: Option<u32>,
    /// Per-buffer visual key of the last-rendered tetris frame — unchanged
    /// key means the frame is identical and render+transmit can be skipped.
    tet_key: [u64; 2],
    /// Per-game options (current + backup + pending persist).
    tetris_opts: OptState<TetrisOptions>,
    snake_opts: OptState<SnakeOptions>,
    worm_opts: OptState<UncleWormOptions>,
    ms_opts: OptState<MinesweeperOptions>,
    /// Block Dude persistent state (level select + best moves).
    bd: BlockDudeState,
    /// Save/load slots for Celeste, Celeste 2, and Arduventure.
    saves: GameSaves,
    /// The just-finished game's score, shown under the high-score table.
    /// Cleared when High Scores is opened from the menu instead.
    last_game_score: Option<u32>,
    /// When a non-qualifying game ended — the game-over box dwells briefly,
    /// then the page auto-advances to the high-score table.
    game_over_at_ms: Option<u64>,
    startup_instant: Instant,
    // Per-buffer quetzal Y from each buffer's last startup render (None = never
    // rendered into this buffer yet). Ping-pong requires two independent values.
    startup_buf_quetzal_y: [Option<i32>; 2],

    // Settings data snapshots (fed by display task)
    settings_gs: GlobalSettings,
    settings_profile: Profile,
    descriptor_table: &'static [SettingDescriptor],
    hw_bytes: [u8; 256],
    hw_bytes_len: usize,
    active_profile_idx: u8,

    // SettingsGroup interactive state
    sgrp_selected: usize,
    sgrp_scroll: usize,
    sgrp_editing: bool,
    sgrp_edit_bytes: [u8; settings_group::EDIT_BYTES_LEN],
    sgrp_edit_cursor: usize,
    /// Toggled by a tap of center: while false the cursor blinks (not yet
    /// selected); while true it's shown solid (selected).
    sgrp_edit_char_selected: bool,
    /// Reset whenever the cursor moves or selection is toggled, so the
    /// blink phase always starts "visible" rather than picking up
    /// mid-cycle.
    sgrp_edit_blink_anchor: Instant,
    sgrp_edit_id: u16,
    sgrp_focus_force: [bool; 2],
    /// Per-buffer dirty row band paired with `sgrp_focus_force`: the rows that
    /// actually changed since each buffer was last drawn, so a selection move
    /// transmits only those rows instead of the whole screen. Invariant:
    /// `sgrp_focus_force[i]` is true iff `sgrp_focus_dirty[i]` is `Some`.
    sgrp_focus_dirty: [Option<(i32, i32)>; 2],
    /// The list item index each buffer currently shows highlighted (`None` when
    /// unknown — e.g. just after a full repaint while editing). Its ring slot is
    /// recomputed via `slot_top`, so the in-place row-recolor fast path works
    /// whether or not the list is scrolled.
    sgrp_hl_row: [Option<i32>; 2],
    /// Set during `render` when a selection move was handled by an in-place
    /// row recolor instead of a redraw; taken and applied by the display task.
    pending_row_swap: Option<RowSwap>,
    /// Ring scroll offset (pixels within the VSA) of the current settings-list
    /// scroll, stashed for the display task to convert to a VSCSAD register
    /// write. `None` when not rendering the list page.
    pending_scroll_px: Option<i32>,
    /// Set by `sgrp_mark_nav` for a single-row hardware scroll step: the slot
    /// band of the 3 rows that change. Consumed in the focus branch to redraw
    /// just those rows instead of the whole list.
    sgrp_scroll_step: Option<(i32, i32)>,
    /// Set during `render` when only part of the list was redrawn but the
    /// scrollbar moved (a scroll step), so the display task must also retransmit
    /// the scrollbar column.
    pending_scrollbar: bool,
    /// `Some(category)` while drilled into a category of a bucketed group
    /// (see `settings_group::use_categories`); `None` while browsing the
    /// category list (or the flat list, for groups that aren't bucketed).
    sgrp_category: Option<&'static str>,
    pending_setting: Option<(u16, [u8; settings_group::EDIT_BYTES_LEN])>,

    // ProfileSelect state
    psel_selected: u8,
    psel_scroll: u8,
    psel_focus_force: [bool; 2],
    /// Per-buffer dirty row band paired with `psel_focus_force` — see
    /// `sgrp_focus_dirty`.
    psel_focus_dirty: [Option<(i32, i32)>; 2],
    pending_profile_change: Option<u8>,
    /// Page to return to on `left` — `Settings` when entered via "Switch
    /// Profile", `MainMenu` when entered via the right-hold shortcut.
    psel_return_page: MenuState,
    /// Display names for every profile slot, refreshed (from flash, by the
    /// display task) each time `ProfileSelect` is entered.
    profile_names: [[u8; 16]; crate::settings::NUM_PROFILES],
    /// Set on entering `ProfileSelect` — tells the display task to reload
    /// `profile_names` from flash.
    request_profile_names: bool,

    mm_rs: PageRenderState<{ main_menu::REGIONID_COUNT }>,
    cal_rs: PageRenderState<{ page_cal::REGIONID_COUNT }>,
    set_rs: PageRenderState<{ settings::REGIONID_COUNT }>,
    sgrp_rs: PageRenderState<{ settings_group::REGIONID_COUNT }>,
    psel_rs: PageRenderState<{ profile_select::REGIONID_COUNT }>,
    abt_rs: PageRenderState<{ about::REGIONID_COUNT }>,
    mn_rs: PageRenderState<{ nav_menu::REGIONID_COUNT }>,
    gms_rs: PageRenderState<{ games_menu::REGIONID_COUNT }>,
    tet_rs: PageRenderState<{ page_tetris::REGIONID_COUNT }>,
    gp_rs: PageRenderState<{ game_pause::REGIONID_COUNT }>,
    hs_rs: PageRenderState<{ game_scores::REGIONID_COUNT }>,
    tmn_rs: PageRenderState<{ tetris_menu::REGIONID_COUNT }>,
    gopt_rs: PageRenderState<{ tetris_options::REGIONID_COUNT }>,
    ti_rs: PageRenderState<{ game_initials::REGIONID_COUNT }>,
}

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    pub fn new() -> Self {
        Self {
            menu_system: MenuSystem::new(),
            calib_wizard: None,
            menu_focus: FocusState::new(),
            settings_focus: FocusState::new(),
            games_focus: FocusState::new(),
            pause_sel: 0,
            pause_go: false,
            tmenu_sel: 0,
            gopt_sel: 0,
            gopt_editing: false,
            gopt_force: [false, false],
            last_status: None,
            buffer_page_kind: [None, None],
            focus_force: [false, false],
            settings_focus_force: [false, false],
            games_focus_force: [false, false],
            pause_focus_force: [false, false],
            tmenu_focus_force: [false, false],
            initials: *b"AAA",
            initials_cursor: 0,
            initials_force: [false, false],
            pending_initials_entry: None,
            pending_calib_result: None,
            active_game: GameId::Tetris,
            session: None,
            scores: [HighScores::default(); GameId::COUNT],
            pending_score: None,
            pending_sprint: None,
            sprint_scores: SprintScores::default(),
            hs_view: game_scores::VIEW_MARATHON,
            game_mode: GameMode::Marathon,
            last_game_time: None,
            tet_key: [u64::MAX, u64::MAX],
            tetris_opts: OptState::new(),
            snake_opts: OptState::new(),
            worm_opts: OptState::new(),
            ms_opts: OptState::new(),
            bd: BlockDudeState::new(),
            saves: GameSaves::new(),
            last_game_score: None,
            game_over_at_ms: None,
            startup_instant: Instant::now(),
            startup_buf_quetzal_y: [None, None],

            settings_gs: GlobalSettings::const_default(),
            settings_profile: Profile::const_default(),
            descriptor_table: all_setting_descriptors(),
            hw_bytes: [0; 256],
            hw_bytes_len: 0,
            active_profile_idx: 0,

            sgrp_selected: 0,
            sgrp_scroll: 0,
            sgrp_editing: false,
            sgrp_edit_bytes: [0; settings_group::EDIT_BYTES_LEN],
            sgrp_edit_cursor: 0,
            sgrp_edit_char_selected: false,
            sgrp_edit_blink_anchor: Instant::now(),
            sgrp_edit_id: 0,
            sgrp_focus_force: [false, false],
            sgrp_focus_dirty: [None, None],
            sgrp_hl_row: [None, None],
            pending_row_swap: None,
            pending_scroll_px: None,
            sgrp_scroll_step: None,
            pending_scrollbar: false,
            sgrp_category: None,
            pending_setting: None,

            psel_selected: 0,
            psel_scroll: 0,
            psel_focus_force: [false, false],
            psel_focus_dirty: [None, None],
            pending_profile_change: None,
            psel_return_page: MenuState::Settings,
            profile_names: [[0; 16]; crate::settings::NUM_PROFILES],
            request_profile_names: false,

            mm_rs: PageRenderState::new(),
            cal_rs: PageRenderState::new(),
            set_rs: PageRenderState::new(),
            sgrp_rs: PageRenderState::new(),
            psel_rs: PageRenderState::new(),
            abt_rs: PageRenderState::new(),
            mn_rs: PageRenderState::new(),
            gms_rs: PageRenderState::new(),
            tet_rs: PageRenderState::new(),
            gp_rs: PageRenderState::new(),
            hs_rs: PageRenderState::new(),
            tmn_rs: PageRenderState::new(),
            gopt_rs: PageRenderState::new(),
            ti_rs: PageRenderState::new(),
        }
    }

    /// Fed by the display task: the persisted table at startup, and the
    /// merged table after each submitted score. Forces a repaint if the
    /// high-scores page is currently shown.
    pub fn set_high_scores(&mut self, game: GameId, scores: HighScores) {
        self.scores[game.index()] = scores;
        if matches!(self.menu_system.current_page, MenuState::GameScores) {
            self.buffer_page_kind = [None, None];
        }
    }

    /// A finished game's result for the display task to merge and persist
    /// under the given game's flash key.
    pub fn take_pending_score(&mut self) -> Option<(GameId, ScoreEntry)> {
        self.pending_score.take()
    }

    /// Fed by the display task: sprint bests at startup and after merges.
    pub fn set_sprint_scores(&mut self, scores: SprintScores) {
        self.sprint_scores = scores;
        if matches!(self.menu_system.current_page, MenuState::GameScores) {
            self.buffer_page_kind = [None, None];
        }
    }

    /// A finished sprint for the display task to merge and persist.
    pub fn take_pending_sprint(&mut self) -> Option<SprintEntry> {
        self.pending_sprint.take()
    }

    /// Fed by the display task at startup: the persisted game options.
    pub fn set_tetris_options(&mut self, opts: TetrisOptions) {
        self.tetris_opts.val = opts.sanitized();
        if matches!(self.menu_system.current_page, MenuState::GameMenu) {
            self.buffer_page_kind = [None, None];
        }
    }

    /// A changed options value for the display task to persist.
    pub fn take_pending_tetris_options(&mut self) -> Option<TetrisOptions> {
        self.tetris_opts.take_pending()
    }

    /// Fed by the display task at startup: the persisted snake options.
    pub fn set_snake_options(&mut self, opts: SnakeOptions) {
        self.snake_opts.val = opts;
        if matches!(self.menu_system.current_page, MenuState::GameOptions) {
            self.buffer_page_kind = [None, None];
        }
    }

    /// A changed snake options value for the display task to persist.
    pub fn take_pending_snake_options(&mut self) -> Option<SnakeOptions> {
        self.snake_opts.take_pending()
    }

    /// Fed by the display task at startup: the persisted Minesweeper options.
    pub fn set_minesweeper_options(&mut self, opts: MinesweeperOptions) {
        self.ms_opts.val = opts;
        if matches!(self.menu_system.current_page, MenuState::GameOptions) {
            self.buffer_page_kind = [None, None];
        }
    }

    /// A changed Minesweeper options value for the display task to persist.
    pub fn take_pending_minesweeper_options(&mut self) -> Option<MinesweeperOptions> {
        self.ms_opts.take_pending()
    }

    /// Fed by the display task at startup: the persisted Uncle Worm options.
    pub fn set_uncleworm_options(&mut self, opts: UncleWormOptions) {
        self.worm_opts.val = opts;
        if matches!(self.menu_system.current_page, MenuState::GameOptions) {
            self.buffer_page_kind = [None, None];
        }
    }

    /// A changed Uncle Worm options value for the display task to persist.
    pub fn take_pending_uncleworm_options(&mut self) -> Option<UncleWormOptions> {
        self.worm_opts.take_pending()
    }

    /// Row count of the active game's options page.
    fn game_options_items(&self) -> usize {
        match self.active_game {
            GameId::Tetris => tetris_options::ITEM_COUNT,
            GameId::Snake => snake_options::ITEM_COUNT,
            GameId::UncleWorm => uncleworm_options::ITEM_COUNT,
            GameId::Minesweeper => minesweeper_options::ITEM_COUNT,
            GameId::Game2048
            | GameId::BlockDude
            | GameId::Celeste
            | GameId::Arduventure
            | GameId::Celeste2 => 0, // no options page
        }
    }

    /// Index of the active game's options "back" row.
    fn game_options_back_row(&self) -> usize {
        match self.active_game {
            GameId::Tetris => tetris_options::ITEM_BACK,
            GameId::Snake => snake_options::ITEM_BACK,
            GameId::UncleWorm => uncleworm_options::ITEM_BACK,
            GameId::Minesweeper => minesweeper_options::ITEM_BACK,
            GameId::Game2048
            | GameId::BlockDude
            | GameId::Celeste
            | GameId::Arduventure
            | GameId::Celeste2 => 0,
        }
    }

    /// Adjusts the selected options row's value (while editing). `up` = next.
    fn game_option_adjust(&mut self, up: bool) {
        match self.active_game {
            GameId::Tetris => {
                let (v, max) = self.gopt_tetris_value();
                *v = if up {
                    if *v >= max { 0 } else { *v + 1 }
                } else if *v == 0 {
                    max
                } else {
                    *v - 1
                };
            }
            GameId::Snake => match self.gopt_sel {
                snake_options::ITEM_SIZE => {
                    self.snake_opts.val.size = if up {
                        self.snake_opts.val.size.next()
                    } else {
                        self.snake_opts.val.size.prev()
                    };
                }
                snake_options::ITEM_EDGES => {
                    self.snake_opts.val.wrap = !self.snake_opts.val.wrap;
                }
                _ => {}
            },
            GameId::UncleWorm => {
                if self.gopt_sel == uncleworm_options::ITEM_SPEED {
                    self.worm_opts.val.speed = if up {
                        self.worm_opts.val.speed.next()
                    } else {
                        self.worm_opts.val.speed.prev()
                    };
                }
            }
            GameId::Minesweeper => match self.gopt_sel {
                minesweeper_options::ITEM_PRESET => {
                    self.ms_opts.val.preset = if up {
                        self.ms_opts.val.preset.next()
                    } else {
                        self.ms_opts.val.preset.prev()
                    };
                }
                minesweeper_options::ITEM_COLS => {
                    if self.ms_opts.val.preset != MinesweeperPreset::Custom {
                        self.ms_opts.val.preset = MinesweeperPreset::Custom;
                    }
                    if up && self.ms_opts.val.custom_cols < MinesweeperOptions::MAX_DIM {
                        self.ms_opts.val.custom_cols += 1;
                    } else if !up && self.ms_opts.val.custom_cols > MinesweeperOptions::MIN_DIM {
                        self.ms_opts.val.custom_cols -= 1;
                    }
                }
                minesweeper_options::ITEM_ROWS => {
                    if self.ms_opts.val.preset != MinesweeperPreset::Custom {
                        self.ms_opts.val.preset = MinesweeperPreset::Custom;
                    }
                    if up && self.ms_opts.val.custom_rows < MinesweeperOptions::MAX_DIM {
                        self.ms_opts.val.custom_rows += 1;
                    } else if !up && self.ms_opts.val.custom_rows > MinesweeperOptions::MIN_DIM {
                        self.ms_opts.val.custom_rows -= 1;
                    }
                }
                minesweeper_options::ITEM_MINES => {
                    if self.ms_opts.val.preset != MinesweeperPreset::Custom {
                        self.ms_opts.val.preset = MinesweeperPreset::Custom;
                    }
                    if up {
                        self.ms_opts.val.custom_mine_pct = (self.ms_opts.val.custom_mine_pct + 1)
                            .min(MinesweeperOptions::MAX_MINE_PCT);
                    } else {
                        self.ms_opts.val.custom_mine_pct = self
                            .ms_opts
                            .val
                            .custom_mine_pct
                            .saturating_sub(1)
                            .max(MinesweeperOptions::MIN_MINE_PCT);
                    }
                }
                _ => {}
            },
            GameId::Game2048
            | GameId::BlockDude
            | GameId::Celeste
            | GameId::Arduventure
            | GameId::Celeste2 => {}
        }
    }

    /// Snapshots the active game's options for edit-cancel.
    fn game_option_snapshot(&mut self) {
        self.tetris_opts.snapshot();
        self.snake_opts.snapshot();
        self.worm_opts.snapshot();
        self.ms_opts.snapshot();
    }

    /// Restores the pre-edit options (edit cancelled).
    fn game_option_restore(&mut self) {
        self.tetris_opts.restore();
        self.snake_opts.restore();
        self.worm_opts.restore();
        self.ms_opts.restore();
    }

    /// Persists the active game's options via the pending slot.
    fn game_option_persist(&mut self) {
        match self.active_game {
            GameId::Tetris => self.tetris_opts.persist(),
            GameId::Snake => self.snake_opts.persist(),
            GameId::UncleWorm => self.worm_opts.persist(),
            GameId::Minesweeper => self.ms_opts.persist(),
            GameId::Game2048
            | GameId::BlockDude
            | GameId::Celeste
            | GameId::Arduventure
            | GameId::Celeste2 => {}
        }
    }

    /// Mutable ref + wrap bound for the options row under the cursor.
    fn gopt_tetris_value(&mut self) -> (&mut u8, u8) {
        match self.gopt_sel {
            tetris_options::ITEM_LEVEL => (
                &mut self.tetris_opts.val.start_level,
                supren_games::MAX_START_LEVEL,
            ),
            _ => (
                &mut self.tetris_opts.val.garbage_height,
                supren_games::MAX_GARBAGE_HEIGHT,
            ),
        }
    }

    pub fn set_descriptor_table(&mut self, table: &'static [SettingDescriptor]) {
        self.descriptor_table = table;
    }

    pub fn update_hardware_snapshot(&mut self, bytes: &[u8]) {
        let len = bytes.len().min(self.hw_bytes.len());
        self.hw_bytes[..len].copy_from_slice(&bytes[..len]);
        self.hw_bytes_len = len;
        if matches!(self.menu_system.current_page, MenuState::SettingsGroup(3)) {
            self.buffer_page_kind = [None, None];
        }
    }

    pub fn update_settings_snapshot(
        &mut self,
        gs: GlobalSettings,
        profile: Profile,
        active_profile_idx: u8,
    ) {
        self.settings_gs = gs;
        self.settings_profile = profile;
        self.active_profile_idx = active_profile_idx;
        if matches!(
            self.menu_system.current_page,
            MenuState::SettingsGroup(_) | MenuState::ProfileSelect
        ) {
            self.buffer_page_kind = [None, None];
        }
    }

    pub fn take_pending_setting(&mut self) -> Option<(u16, [u8; settings_group::EDIT_BYTES_LEN])> {
        self.pending_setting.take()
    }

    pub fn take_pending_profile(&mut self) -> Option<u8> {
        self.pending_profile_change.take()
    }

    /// Consumes the "reload profile names from flash" request set on
    /// entering `ProfileSelect`.
    pub fn take_profile_names_request(&mut self) -> bool {
        core::mem::take(&mut self.request_profile_names)
    }

    /// Feeds back the names loaded in response to `take_profile_names_request`.
    pub fn update_profile_names(&mut self, names: &[[u8; 16]; crate::settings::NUM_PROFILES]) {
        self.profile_names = *names;
        if matches!(self.menu_system.current_page, MenuState::ProfileSelect) {
            self.psel_mark((0, DISPLAY_HEIGHT));
        }
    }

    /// Applies a button/encoder event. Returns whether it changed anything that
    /// needs a redraw, so the display task can avoid re-rendering for no-op held
    /// buttons (e.g. holding a button bound to nothing on the current page).
    ///
    /// A "change" is a non-`None` menu action, a page change, or (in text-edit
    /// mode) a change to the edited field/cursor — deliberately not the redraw
    /// flags, which persist across full repaints and so can't tell a fresh input
    /// apart from a stale pending redraw.
    pub fn handle_input(&mut self, controls: UIControls) -> bool {
        let prev_page = self.menu_system.current_page;

        // Text-edit mode handles raw controls directly (including center
        // tap/hold), bypassing `handle_ui_controls` entirely — otherwise a
        // held center button would trigger the global "open menu" shortcut
        // instead of saving the field.
        if let MenuState::SettingsGroup(g) = prev_page
            && self.sgrp_editing
            && self.sgrp_field_is_text(g)
        {
            let before = (
                self.sgrp_edit_bytes,
                self.sgrp_edit_cursor,
                self.sgrp_edit_char_selected,
                self.sgrp_editing,
            );
            self.handle_text_edit_input(g, controls);
            return before
                != (
                    self.sgrp_edit_bytes,
                    self.sgrp_edit_cursor,
                    self.sgrp_edit_char_selected,
                    self.sgrp_editing,
                );
        }

        // The save/load slot picker consumes everything, on whichever page
        // hosts it — Celeste's own title screen for Load, the pause menu
        // for Save (see `ui/pages/celeste.rs`) — checked before the
        // GamePlay/GameInitials short-circuits below since it must win
        // over gameplay's own raw-control handling on the title screen.
        // `handle_ui_controls` would otherwise send a bare "left" straight
        // past it (GamePause navigates away entirely on left, with no
        // `MenuBack` action for this handler to intercept) instead of just
        // closing the overlay.
        if matches!(prev_page, MenuState::GamePause | MenuState::GamePlay)
            && matches!(
                self.session,
                Some(GameSession::Celeste {
                    save_ui: Some(_),
                    ..
                })
            )
        {
            return self.celeste_save_ui_input(controls);
        }
        if matches!(prev_page, MenuState::GamePause | MenuState::GamePlay)
            && matches!(
                self.session,
                Some(GameSession::Celeste2 {
                    save_ui: Some(_),
                    ..
                })
            )
        {
            return self.celeste2_save_ui_input(controls);
        }

        // Celeste's pause screen is fully custom (PICO-8 style, drawn over
        // the still-visible game — see `ui/pages/celeste.rs::
        // render_pause_overlay`), so it bypasses `game_pause`/`handle_ui_
        // controls` entirely too, the same way the save picker does above.
        if matches!(prev_page, MenuState::GamePause) && self.active_game == GameId::Celeste {
            return self.celeste_pause_input(controls);
        }
        if matches!(prev_page, MenuState::GamePause) && self.active_game == GameId::Celeste2 {
            return self.celeste2_pause_input(controls);
        }
        // Gameplay consumes raw controls directly — game moves, not menu
        // navigation. A held center or a Start press still falls through,
        // pausing the game (except Arduventure, which has no pause menu —
        // its own in-game menu, reached via the A button, already covers
        // Save/Exit, so both are just routed into the game like any other
        // input there).
        if matches!(prev_page, MenuState::GamePlay)
            && (controls.center != ButtonAction::Held || self.active_game == GameId::Arduventure)
            && (controls.start != ButtonAction::Pressed || self.active_game == GameId::Arduventure)
        {
            return self.game_input(controls);
        }

        // Initials entry consumes everything: nothing may navigate away until
        // the player confirms.
        if matches!(prev_page, MenuState::GameInitials) {
            return self.initials_input(controls);
        }

        let action = handle_ui_controls(&mut self.menu_system, controls);
        let acted = !matches!(action, MenuAction::None);

        match (prev_page, action) {
            (MenuState::Menu, MenuAction::FocusNext) if self.menu_focus.focus_next() => {
                self.focus_force = [true, true];
            }
            (MenuState::Menu, MenuAction::FocusPrev) if self.menu_focus.focus_prev() => {
                self.focus_force = [true, true];
            }
            (MenuState::Menu, MenuAction::FocusTrigger) => {
                self.menu_focus.trigger_focus();
                self.focus_force = [true, true];
            }
            (MenuState::Settings, MenuAction::FocusNext) if self.settings_focus.focus_next() => {
                self.settings_focus_force = [true, true];
            }
            (MenuState::Settings, MenuAction::FocusPrev) if self.settings_focus.focus_prev() => {
                self.settings_focus_force = [true, true];
            }
            (MenuState::Settings, MenuAction::FocusTrigger) => {
                self.settings_focus.trigger_focus();
                self.settings_focus_force = [true, true];
            }
            (MenuState::Games, MenuAction::FocusNext) if self.games_focus.focus_next() => {
                self.games_focus_force = [true, true];
            }
            (MenuState::Games, MenuAction::FocusPrev) if self.games_focus.focus_prev() => {
                self.games_focus_force = [true, true];
            }
            (MenuState::Games, MenuAction::FocusTrigger) => {
                self.games_focus.trigger_focus();
                self.games_focus_force = [true, true];
            }
            (MenuState::GamePause, MenuAction::FocusNext) => {
                self.pause_sel = (self.pause_sel + 1) % game_pause::ITEM_COUNT;
                self.pause_focus_force = [true, true];
            }
            (MenuState::GamePause, MenuAction::FocusPrev) => {
                self.pause_sel =
                    (self.pause_sel + game_pause::ITEM_COUNT - 1) % game_pause::ITEM_COUNT;
                self.pause_focus_force = [true, true];
            }
            (MenuState::GamePause, MenuAction::FocusTrigger) => {
                self.pause_go = true;
                self.pause_focus_force = [true, true];
            }
            (MenuState::GameMenu, MenuAction::FocusNext) => {
                let n = self.game_menu_items();
                self.tmenu_sel = (self.tmenu_sel + 1) % n;
                self.tmenu_focus_force = [true, true];
            }
            (MenuState::GameMenu, MenuAction::FocusPrev) => {
                let n = self.game_menu_items();
                self.tmenu_sel = (self.tmenu_sel + n - 1) % n;
                self.tmenu_focus_force = [true, true];
            }
            (MenuState::GameMenu, MenuAction::FocusTrigger) => {
                match self.active_game {
                    GameId::Tetris => match self.tmenu_sel {
                        tetris_menu::ITEM_START => {
                            // Fresh game on Start; `update` creates the session.
                            self.game_mode = GameMode::Marathon;
                            self.session = None;
                            self.menu_system.goto_page(MenuState::GamePlay);
                        }
                        tetris_menu::ITEM_SPRINT => {
                            self.game_mode = GameMode::Sprint;
                            self.session = None;
                            self.menu_system.goto_page(MenuState::GamePlay);
                        }
                        tetris_menu::ITEM_OPTIONS => {
                            self.gopt_sel = 0;
                            self.gopt_editing = false;
                            self.menu_system.goto_page(MenuState::GameOptions);
                        }
                        tetris_menu::ITEM_SCORES => {
                            // Browsing from the menu — no "your score" line.
                            self.last_game_score = None;
                            self.hs_view = game_scores::VIEW_MARATHON;
                            self.menu_system.goto_page(MenuState::GameScores);
                        }
                        _ => self.menu_system.goto_page(MenuState::Games),
                    },
                    GameId::Snake => match self.tmenu_sel {
                        snake_menu::ITEM_START => {
                            self.session = None;
                            self.menu_system.goto_page(MenuState::GamePlay);
                        }
                        snake_menu::ITEM_OPTIONS => {
                            self.gopt_sel = 0;
                            self.gopt_editing = false;
                            self.menu_system.goto_page(MenuState::GameOptions);
                        }
                        snake_menu::ITEM_SCORES => {
                            self.last_game_score = None;
                            self.hs_view = game_scores::VIEW_MARATHON;
                            self.menu_system.goto_page(MenuState::GameScores);
                        }
                        _ => self.menu_system.goto_page(MenuState::Games),
                    },
                    GameId::Game2048 => match self.tmenu_sel {
                        game2048_menu::ITEM_START => {
                            self.session = None;
                            self.menu_system.goto_page(MenuState::GamePlay);
                        }
                        game2048_menu::ITEM_SCORES => {
                            self.last_game_score = None;
                            self.hs_view = game_scores::VIEW_MARATHON;
                            self.menu_system.goto_page(MenuState::GameScores);
                        }
                        _ => self.menu_system.goto_page(MenuState::Games),
                    },
                    GameId::UncleWorm => match self.tmenu_sel {
                        uncleworm_menu::ITEM_START => {
                            self.session = None;
                            self.menu_system.goto_page(MenuState::GamePlay);
                        }
                        uncleworm_menu::ITEM_OPTIONS => {
                            self.gopt_sel = 0;
                            self.gopt_editing = false;
                            self.menu_system.goto_page(MenuState::GameOptions);
                        }
                        uncleworm_menu::ITEM_SCORES => {
                            self.last_game_score = None;
                            self.hs_view = game_scores::VIEW_MARATHON;
                            self.menu_system.goto_page(MenuState::GameScores);
                        }
                        _ => self.menu_system.goto_page(MenuState::Games),
                    },
                    GameId::BlockDude => match self.tmenu_sel {
                        blockdude_menu::ITEM_START => {
                            // Start from level 1 (Phase 3.2: resume at the
                            // furthest unlocked level instead).
                            self.bd.level = 0;
                            self.session = None;
                            self.menu_system.goto_page(MenuState::GamePlay);
                        }
                        blockdude_menu::ITEM_LEVELS => {
                            // Reuse the GameScores page slot as the level list.
                            self.bd.sel = self.bd.level.min(BD_LEVELS.saturating_sub(1));
                            self.menu_system.goto_page(MenuState::GameScores);
                        }
                        _ => self.menu_system.goto_page(MenuState::Games),
                    },
                    // GameMenu is never entered with Celeste active (see the
                    // Games-list dispatch above); defensively bounce back
                    // rather than panic if this is ever somehow reached.
                    GameId::Celeste | GameId::Arduventure | GameId::Celeste2 => {
                        self.menu_system.goto_page(MenuState::Games)
                    }
                    GameId::Minesweeper => match self.tmenu_sel {
                        minesweeper_menu::ITEM_START => {
                            self.session = None;
                            self.menu_system.goto_page(MenuState::GamePlay);
                        }
                        minesweeper_menu::ITEM_OPTIONS => {
                            self.gopt_sel = 0;
                            self.gopt_editing = false;
                            self.menu_system.goto_page(MenuState::GameOptions);
                        }
                        _ => self.menu_system.goto_page(MenuState::Games),
                    },
                }
                self.tmenu_focus_force = [true, true];
            }
            // Options page: click-to-edit. Up/down navigates rows, or adjusts
            // the value while editing; center toggles edit (confirm persists);
            // left cancels the edit (restoring the pre-edit value) or leaves.
            (MenuState::GameOptions, MenuAction::FocusPrev) => {
                if self.gopt_editing {
                    self.game_option_adjust(true);
                } else {
                    let n = self.game_options_items();
                    self.gopt_sel = (self.gopt_sel + n - 1) % n;
                }
                self.gopt_force = [true, true];
            }
            (MenuState::GameOptions, MenuAction::FocusNext) => {
                if self.gopt_editing {
                    self.game_option_adjust(false);
                } else {
                    self.gopt_sel = (self.gopt_sel + 1) % self.game_options_items();
                }
                self.gopt_force = [true, true];
            }
            (MenuState::GameOptions, MenuAction::FocusTrigger) => {
                if self.gopt_editing {
                    // Confirm: keep the value, persist.
                    self.gopt_editing = false;
                    self.game_option_persist();
                } else if self.gopt_sel == self.game_options_back_row() {
                    self.menu_system.goto_page(MenuState::GameMenu);
                } else {
                    self.game_option_snapshot();
                    self.gopt_editing = true;
                }
                self.gopt_force = [true, true];
            }
            (MenuState::GameScores, MenuAction::FocusNext) => {
                if self.active_game == GameId::BlockDude {
                    let last = BD_LEVELS.saturating_sub(1);
                    self.bd.sel = (self.bd.sel + 1).min(last);
                    self.buffer_page_kind = [None, None];
                } else if self.active_game == GameId::Tetris {
                    self.hs_view ^= 1;
                    self.buffer_page_kind = [None, None];
                }
            }
            (MenuState::GameScores, MenuAction::FocusPrev) => {
                if self.active_game == GameId::BlockDude {
                    self.bd.sel = self.bd.sel.saturating_sub(1);
                    self.buffer_page_kind = [None, None];
                } else if self.active_game == GameId::Tetris {
                    self.hs_view ^= 1;
                    self.buffer_page_kind = [None, None];
                }
            }
            (MenuState::GameScores, MenuAction::FocusTrigger)
                if self.active_game == GameId::BlockDude =>
            {
                // Play the selected level.
                self.bd.level = self.bd.sel;
                self.session = None;
                self.menu_system.goto_page(MenuState::GamePlay);
            }
            (MenuState::GameOptions, MenuAction::MenuBack) => {
                if self.gopt_editing {
                    // Cancel: restore the pre-edit options.
                    self.game_option_restore();
                    self.gopt_editing = false;
                    self.gopt_force = [true, true];
                } else {
                    self.menu_system.goto_page(MenuState::GameMenu);
                }
            }

            (MenuState::SettingsGroup(g), MenuAction::FocusNext) => {
                if self.sgrp_editing {
                    if let Some(d) = self.sgrp_current_desc(g) {
                        settings_group::adjust(d, &mut self.sgrp_edit_bytes, 1);
                    }
                    self.sgrp_mark((0, DISPLAY_HEIGHT));
                } else {
                    let total = if self.sgrp_in_category_list(g) {
                        settings_group::categories(self.descriptor_table, g).len()
                    } else {
                        self.sgrp_current_total(g)
                    };
                    if total > 0 {
                        let old_sel = self.sgrp_selected;
                        let old_scroll = self.sgrp_scroll;
                        self.sgrp_selected = (self.sgrp_selected + 1) % total;
                        self.update_sgrp_scroll(total);
                        self.sgrp_mark_nav(old_sel, old_scroll);
                    }
                }
            }
            (MenuState::SettingsGroup(g), MenuAction::FocusPrev) => {
                if self.sgrp_editing {
                    if let Some(d) = self.sgrp_current_desc(g) {
                        settings_group::adjust(d, &mut self.sgrp_edit_bytes, -1);
                    }
                    self.sgrp_mark((0, DISPLAY_HEIGHT));
                } else {
                    let total = if self.sgrp_in_category_list(g) {
                        settings_group::categories(self.descriptor_table, g).len()
                    } else {
                        self.sgrp_current_total(g)
                    };
                    if total > 0 {
                        let old_sel = self.sgrp_selected;
                        let old_scroll = self.sgrp_scroll;
                        self.sgrp_selected = if self.sgrp_selected == 0 {
                            total - 1
                        } else {
                            self.sgrp_selected - 1
                        };
                        self.update_sgrp_scroll(total);
                        self.sgrp_mark_nav(old_sel, old_scroll);
                    }
                }
            }
            (MenuState::SettingsGroup(g), MenuAction::FocusTrigger) => {
                if self.sgrp_editing {
                    self.pending_setting = Some((self.sgrp_edit_id, self.sgrp_edit_bytes));
                    self.sgrp_editing = false;
                    self.sgrp_mark((0, DISPLAY_HEIGHT));
                } else if self.sgrp_in_category_list(g) {
                    let cats = settings_group::categories(self.descriptor_table, g);
                    if let Some((cat, _)) = cats.get(self.sgrp_selected) {
                        self.sgrp_category = Some(*cat);
                        self.sgrp_selected = 0;
                        self.sgrp_scroll = 0;
                        self.sgrp_mark((0, DISPLAY_HEIGHT));
                    }
                } else if settings_group::is_editable(g) {
                    // Enter edit mode — copy current field bytes
                    if let Some(d) = self.sgrp_current_desc(g) {
                        let struct_bytes = self.struct_bytes_for_group(g);
                        let (bytes, _len) = settings_group::copy_field(d, struct_bytes);
                        self.sgrp_edit_bytes = bytes;
                        self.sgrp_edit_cursor = 0;
                        self.sgrp_edit_char_selected = false;
                        self.sgrp_edit_blink_anchor = Instant::now();
                        self.sgrp_edit_id = d.id;
                        self.sgrp_editing = true;
                        self.sgrp_mark((0, DISPLAY_HEIGHT));
                    }
                }
            }
            (MenuState::SettingsGroup(_), MenuAction::MenuBack) => {
                if self.sgrp_editing {
                    self.sgrp_editing = false;
                    self.sgrp_mark((0, DISPLAY_HEIGHT));
                } else if self.sgrp_category.is_some() {
                    self.sgrp_category = None;
                    self.sgrp_selected = 0;
                    self.sgrp_scroll = 0;
                    self.sgrp_mark((0, DISPLAY_HEIGHT));
                } else {
                    self.menu_system.goto_page(MenuState::Settings);
                }
            }

            (MenuState::ProfileSelect, MenuAction::FocusNext) => {
                let total = crate::settings::NUM_PROFILES;
                let old_sel = self.psel_selected;
                let old_scroll = self.psel_scroll;
                self.psel_selected = ((self.psel_selected as usize + 1) % total) as u8;
                self.update_psel_scroll();
                self.psel_mark_nav(old_sel, old_scroll);
            }
            (MenuState::ProfileSelect, MenuAction::FocusPrev) => {
                let total = crate::settings::NUM_PROFILES;
                let old_sel = self.psel_selected;
                let old_scroll = self.psel_scroll;
                self.psel_selected = if self.psel_selected == 0 {
                    (total - 1) as u8
                } else {
                    self.psel_selected - 1
                };
                self.update_psel_scroll();
                self.psel_mark_nav(old_sel, old_scroll);
            }
            (MenuState::ProfileSelect, MenuAction::FocusTrigger) => {
                self.pending_profile_change = Some(self.psel_selected);
                self.menu_system.goto_page(MenuState::Settings);
            }
            (MenuState::ProfileSelect, MenuAction::MenuBack) => {
                self.menu_system.goto_page(self.psel_return_page);
            }

            (MenuState::MainMenu | MenuState::Settings, MenuAction::OpenProfileSelect) => {
                self.psel_return_page = prev_page;
                self.psel_selected = self.active_profile_idx;
                self.psel_scroll = self.active_profile_idx.saturating_sub(10);
                self.update_psel_scroll();
                self.psel_mark((0, DISPLAY_HEIGHT));
                self.request_profile_names = true;
                self.menu_system.goto_page(MenuState::ProfileSelect);
            }

            _ => {}
        }

        if matches!(self.menu_system.current_page, MenuState::Menu)
            && !matches!(prev_page, MenuState::Menu)
        {
            self.menu_focus.clear_focus();
        }
        if matches!(self.menu_system.current_page, MenuState::Settings)
            && !matches!(prev_page, MenuState::Settings)
        {
            self.settings_focus.clear_focus();
        }
        if matches!(self.menu_system.current_page, MenuState::Games)
            && !matches!(prev_page, MenuState::Games)
        {
            self.games_focus.clear_focus();
        }
        if matches!(self.menu_system.current_page, MenuState::GamePause)
            && !matches!(prev_page, MenuState::GamePause)
        {
            self.pause_sel = 0;
            self.pause_go = false;
        }
        if matches!(self.menu_system.current_page, MenuState::GameMenu)
            && !matches!(prev_page, MenuState::GameMenu)
        {
            self.tmenu_sel = 0;
        }

        // A non-`None` action always did something; a `None` action still
        // matters if it changed pages (open/close menu, back).
        acted || self.menu_system.current_page != prev_page
    }

    /// Flags the SettingsGroup page for redraw on both buffers, unioning
    /// `band` into each buffer's pending dirty rows. Pass the changed row span
    /// for a selection move, or `(0, DISPLAY_HEIGHT)` for changes that affect
    /// the whole page (entering/leaving edit mode, scrolling, category drilling).
    fn sgrp_mark(&mut self, band: (i32, i32)) {
        // Any full/recolor mark supersedes a queued scroll step (e.g. a second
        // non-scrolling move in the same frame).
        self.sgrp_scroll_step = None;
        self.sgrp_focus_force = [true, true];
        union_band(&mut self.sgrp_focus_dirty[0], band);
        union_band(&mut self.sgrp_focus_dirty[1], band);
    }

    /// Marks a SettingsGroup selection move from `old_sel`/`old_scroll` to the
    /// current `sgrp_selected`/`sgrp_scroll`. Three cases:
    /// - no scroll → recolor the two affected rows (the `sgrp_mark` band);
    /// - a single-row scroll → a hardware scroll step: only the 3 consecutive
    ///   rows around the new selection change (the de-highlighted old selection,
    ///   the new selection, and the newly revealed row), so redraw just those +
    ///   bump VSCSAD (set up in the focus branch);
    /// - anything larger (e.g. wrap-around) → full repaint.
    fn sgrp_mark_nav(&mut self, old_sel: usize, old_scroll: usize) {
        if self.sgrp_scroll == old_scroll {
            // No scroll: recolor the old + new selected rows at their ring
            // slots. Adjacent items give a 2-row band; on the rare ring wrap the
            // union spans the list (still correct, just transmits more).
            let a = settings_group::slot_top(old_sel);
            let b = settings_group::slot_top(self.sgrp_selected);
            self.sgrp_mark((a.min(b), a.max(b) + settings_group::ROW_H));
            return;
        }
        // Single-row scroll: try a 3-row partial. Under MARGIN=1 the new
        // selection sits one row from the edge, so its two neighbours are the
        // other two changed rows. Skip when a neighbour would be off-list or the
        // three rows straddle the ring wrap (those fall back to a full repaint).
        let sel = self.sgrp_selected;
        // `sgrp_scroll_step` already set ⇒ a second scroll step this frame;
        // a single 3-row band can't express two steps, so fall back to full.
        if self.sgrp_scroll.abs_diff(old_scroll) == 1 && sel >= 1 && self.sgrp_scroll_step.is_none()
        {
            let slot_lo = settings_group::slot_top(sel - 1);
            let slot_hi = settings_group::slot_top(sel + 1);
            if slot_hi == slot_lo + 2 * settings_group::ROW_H {
                self.sgrp_scroll_step = Some((slot_lo, slot_hi + settings_group::ROW_H));
                self.sgrp_focus_force = [true, true];
                return;
            }
        }
        self.sgrp_mark((0, DISPLAY_HEIGHT));
    }

    /// `sgrp_mark` for the ProfileSelect page.
    fn psel_mark(&mut self, band: (i32, i32)) {
        self.psel_focus_force = [true, true];
        union_band(&mut self.psel_focus_dirty[0], band);
        union_band(&mut self.psel_focus_dirty[1], band);
    }

    /// `sgrp_mark_nav` for the ProfileSelect page.
    fn psel_mark_nav(&mut self, old_sel: u8, old_scroll: u8) {
        let band = if self.psel_scroll == old_scroll {
            profile_select::row_band(
                (old_sel - old_scroll) as usize,
                (self.psel_selected - self.psel_scroll) as usize,
            )
        } else {
            (0, DISPLAY_HEIGHT)
        };
        self.psel_mark(band);
    }

    /// Consumes the in-place row recolor produced by the last `render`, if any.
    /// The display task applies it to the back buffer's raw bytes.
    pub fn take_row_swap(&mut self) -> Option<RowSwap> {
        self.pending_row_swap.take()
    }

    /// Consumes the settings-list ring scroll offset (px within the VSA) from
    /// the last `render`. The display task converts it to a VSCSAD write so the
    /// panel rotates the circular row storage to the current scroll position.
    pub fn take_scroll_offset(&mut self) -> Option<i32> {
        self.pending_scroll_px.take()
    }

    /// Whether the last `render` was a partial scroll step that moved the
    /// scrollbar, so the display task must retransmit the scrollbar column
    /// (the thumb moved outside the redrawn row band).
    pub fn take_transmit_scrollbar(&mut self) -> bool {
        core::mem::take(&mut self.pending_scrollbar)
    }

    /// Number of rows on the current SettingsGroup view (category list or item
    /// list) — used to decide whether a scrollbar is present.
    fn sgrp_total(&self, g: u8) -> usize {
        if self.sgrp_in_category_list(g) {
            settings_group::categories(self.descriptor_table, g).len()
        } else {
            self.sgrp_current_total(g)
        }
    }

    /// True while the SettingsGroup page is showing a category list (rather
    /// than a flat or category-filtered item list) — see
    /// `settings_group::use_categories`.
    fn sgrp_in_category_list(&self, g: u8) -> bool {
        self.sgrp_category.is_none() && settings_group::use_categories(self.descriptor_table, g)
    }

    /// The descriptor currently selected on a SettingsGroup item list,
    /// filtered to `sgrp_category` if a category has been drilled into.
    fn sgrp_current_desc(&self, g: u8) -> Option<&'static SettingDescriptor> {
        match self.sgrp_category {
            Some(cat) => {
                settings_group::nth_in_category(self.descriptor_table, g, cat, self.sgrp_selected)
            }
            None => settings_group::nth_writable(self.descriptor_table, g, self.sgrp_selected),
        }
    }

    /// Number of items in the current SettingsGroup item list, filtered to
    /// `sgrp_category` if a category has been drilled into.
    fn sgrp_current_total(&self, g: u8) -> usize {
        match self.sgrp_category {
            Some(cat) => settings_group::count_in_category(self.descriptor_table, g, cat),
            None => settings_group::count_writable(self.descriptor_table, g),
        }
    }

    fn sgrp_field_is_text(&self, g: u8) -> bool {
        self.sgrp_current_desc(g)
            .is_some_and(|d| d.data_type() == DataType::Bytes)
    }

    /// True while editing a text field on the SettingsGroup page with the
    /// cursor not yet "selected" — the cursor block blinks during this, so
    /// the page needs continuous redraws to animate it. Once the character
    /// has been selected (its value touched via up/down), the cursor is
    /// shown solid and no longer needs continuous redraws.
    fn sgrp_editing_text(&self) -> bool {
        match self.menu_system.current_page {
            MenuState::SettingsGroup(g) => {
                self.sgrp_editing && self.sgrp_field_is_text(g) && !self.sgrp_edit_char_selected
            }
            _ => false,
        }
    }

    /// Input handling while editing a `DataType::Bytes` (text) field:
    /// `left`/`right` move the cursor (wrapping at the ends); a tap of
    /// center or B toggles the cursor between blinking (not selected) and
    /// solid (selected). Once selected, up/down and the encoder cycle the
    /// character under the cursor — they're no-ops until then. Holding
    /// either center or back exits — center saves, back discards.
    fn handle_text_edit_input(&mut self, g: u8, controls: UIControls) {
        // Hold Back to discard the edit entirely, regardless of cursor
        // position — mirrors the Held=open-menu convention used elsewhere,
        // and avoids having to walk the cursor back to column 0 just to
        // cancel. Left is not checked here — it only moves the cursor in
        // this mode (below), same as everywhere else Left is purely
        // directional now.
        if matches!(
            controls.back,
            ButtonAction::Held | ButtonAction::HeldRepeating
        ) {
            self.sgrp_editing = false;
            self.sgrp_mark((0, DISPLAY_HEIGHT));
            return;
        }

        // Hold center to save and exit.
        if matches!(
            controls.center,
            ButtonAction::Held | ButtonAction::HeldRepeating
        ) {
            self.pending_setting = Some((self.sgrp_edit_id, self.sgrp_edit_bytes));
            self.sgrp_editing = false;
            self.sgrp_mark((0, DISPLAY_HEIGHT));
            return;
        }

        // Tap center (or B) to toggle the cursor between blinking and
        // selected (solid).
        if controls.center == ButtonAction::Pressed || controls.b == ButtonAction::Pressed {
            self.sgrp_edit_char_selected = !self.sgrp_edit_char_selected;
            self.sgrp_edit_blink_anchor = Instant::now();
            self.sgrp_mark((0, DISPLAY_HEIGHT));
        }

        // Once selected, up/down and the encoder cycle the character at the
        // cursor — they're no-ops until the cursor is selected.
        if self.sgrp_edit_char_selected {
            if matches!(
                controls.up,
                ButtonAction::Pressed | ButtonAction::Held | ButtonAction::HeldRepeating
            ) || controls.encoder == EncoderAction::ClockwiseDetent
            {
                settings_group::adjust_text_char(
                    &mut self.sgrp_edit_bytes,
                    self.sgrp_edit_cursor,
                    -1,
                );
                self.sgrp_mark((0, DISPLAY_HEIGHT));
            } else if matches!(
                controls.down,
                ButtonAction::Pressed | ButtonAction::Held | ButtonAction::HeldRepeating
            ) || controls.encoder == EncoderAction::CounterClockwiseDetent
            {
                settings_group::adjust_text_char(
                    &mut self.sgrp_edit_bytes,
                    self.sgrp_edit_cursor,
                    1,
                );
                self.sgrp_mark((0, DISPLAY_HEIGHT));
            }
        }

        let max_len = self
            .sgrp_current_desc(g)
            .map(|d| (d.bytes_len() as usize).min(settings_group::EDIT_BYTES_LEN))
            .unwrap_or(0);
        if max_len == 0 {
            return;
        }

        // Cursor moves with left/right (one-shot, not repeating), or the
        // encoder while not selected (the encoder edits the character once
        // selected, above). Wraps at either end of the field. Moving resets
        // the blink phase so the cursor appears at the new position right
        // away instead of picking up mid-cycle (possibly invisible).
        let cursor_right = controls.right == ButtonAction::Pressed
            || (!self.sgrp_edit_char_selected
                && controls.encoder == EncoderAction::CounterClockwiseDetent);
        let cursor_left = controls.left == ButtonAction::Pressed
            || (!self.sgrp_edit_char_selected
                && controls.encoder == EncoderAction::ClockwiseDetent);

        if cursor_right {
            self.sgrp_edit_cursor = (self.sgrp_edit_cursor + 1) % max_len;
            self.sgrp_edit_blink_anchor = Instant::now();
            self.sgrp_mark((0, DISPLAY_HEIGHT));
        } else if cursor_left {
            self.sgrp_edit_cursor = if self.sgrp_edit_cursor == 0 {
                max_len - 1
            } else {
                self.sgrp_edit_cursor - 1
            };
            self.sgrp_edit_blink_anchor = Instant::now();
            self.sgrp_mark((0, DISPLAY_HEIGHT));
        }
    }

    /// Scrolls so the selected row stays at least `MARGIN` rows from the
    /// top/bottom edge of the visible window — i.e. scrolling starts one
    /// step before the selection would otherwise reach the edge, giving a
    /// preview of the next row. The only exception is the actual start/end
    /// of the list, where there's nothing left to scroll into and the
    /// selection can sit right at the edge.
    fn update_sgrp_scroll(&mut self, total: usize) {
        const MAX_VISIBLE: usize = settings_group::MAX_VISIBLE;
        const MARGIN: usize = 1;

        if total <= MAX_VISIBLE {
            self.sgrp_scroll = 0;
            return;
        }
        let max_scroll = total - MAX_VISIBLE;

        let min_scroll = self.sgrp_selected.saturating_sub(MARGIN);
        let max_scroll_for_sel = (self.sgrp_selected + MARGIN + 1).saturating_sub(MAX_VISIBLE);

        if self.sgrp_scroll > min_scroll {
            self.sgrp_scroll = min_scroll;
        } else if self.sgrp_scroll < max_scroll_for_sel {
            self.sgrp_scroll = max_scroll_for_sel;
        }
        self.sgrp_scroll = self.sgrp_scroll.min(max_scroll);
    }

    /// See `update_sgrp_scroll` — same look-ahead-margin behavior for the
    /// profile list.
    fn update_psel_scroll(&mut self) {
        const MAX_VISIBLE: usize = 22;
        const MARGIN: usize = 1;
        const TOTAL: usize = crate::settings::NUM_PROFILES;

        if TOTAL <= MAX_VISIBLE {
            self.psel_scroll = 0;
            return;
        }
        let max_scroll = TOTAL - MAX_VISIBLE;
        let sel = self.psel_selected as usize;
        let mut scroll = self.psel_scroll as usize;

        let min_scroll = sel.saturating_sub(MARGIN);
        let max_scroll_for_sel = (sel + MARGIN + 1).saturating_sub(MAX_VISIBLE);

        if scroll > min_scroll {
            scroll = min_scroll;
        } else if scroll < max_scroll_for_sel {
            scroll = max_scroll_for_sel;
        }
        self.psel_scroll = scroll.min(max_scroll) as u8;
    }

    fn struct_bytes_for_group(&self, group: u8) -> &[u8] {
        match group {
            0 => unsafe {
                core::slice::from_raw_parts(
                    core::ptr::from_ref(&self.settings_gs) as *const u8,
                    core::mem::size_of::<GlobalSettings>(),
                )
            },
            1 => unsafe {
                core::slice::from_raw_parts(
                    core::ptr::from_ref(&self.settings_profile) as *const u8,
                    core::mem::size_of::<Profile>(),
                )
            },
            _ => &self.hw_bytes[..self.hw_bytes_len],
        }
    }

    /// Gameplay input, dispatched to the active game. Returns whether the
    /// game state changed (so the display task can skip no-op renders).
    fn game_input(&mut self, c: UIControls) -> bool {
        // Shared frozen-state handling: center retries, back leaves.
        if self.session.as_ref().is_some_and(|s| s.is_over()) {
            if c.center == ButtonAction::Pressed {
                // Retry: drop the session; `update` creates a fresh one.
                self.session = None;
                return true;
            }
            if c.back == ButtonAction::Pressed {
                self.menu_system.goto_page(MenuState::GameMenu);
                return true;
            }
            return false;
        }
        match self.session {
            Some(GameSession::Tetris(_)) => self.tetris_input(c),
            Some(GameSession::Snake { .. }) => self.snake_input(c),
            Some(GameSession::Game2048(_)) => self.game2048_input(c),
            Some(GameSession::UncleWorm { .. }) => self.worm_input(c),
            Some(GameSession::BlockDude(_)) => self.blockdude_input(c),
            Some(GameSession::Celeste { .. }) => self.celeste_input(c),
            Some(GameSession::Minesweeper { .. }) => self.minesweeper_input(c),
            Some(GameSession::Arduventure { .. }) => self.arduventure_input(c),
            Some(GameSession::Celeste2 { .. }) => self.celeste2_input(c),
            None => false,
        }
    }

    /// Fed by the display task at startup: the persisted Celeste save slots.
    pub fn set_celeste_saves(&mut self, saves: CelesteSaveSlots) {
        self.saves.celeste = saves;
    }

    /// A changed set of Celeste save slots for the display task to persist.
    pub fn take_pending_celeste_saves(&mut self) -> Option<CelesteSaveSlots> {
        self.saves.pending_celeste.take()
    }

    /// Fed by the display task at startup: the persisted Celeste 2 save slots.
    pub fn set_celeste2_saves(&mut self, saves: Celeste2SaveSlots) {
        self.saves.celeste2 = saves;
    }

    /// A changed set of Celeste 2 save slots for the display task to persist.
    pub fn take_pending_celeste2_saves(&mut self) -> Option<Celeste2SaveSlots> {
        self.saves.pending_celeste2.take()
    }

    /// Fed by the display task at startup: the persisted Arduventure save
    /// slots.
    pub fn set_arduventure_saves(&mut self, data: ArduventureSaveSlots) {
        if let Some(GameSession::Arduventure { game, .. }) = self.session.as_mut() {
            game.set_loaded_saves(data);
        } else {
            // Game not yet created — store for later.
            self.saves.pending_ardu_load = Some(data);
        }
    }

    /// The full save-slots array, updated with a pending save (if one was
    /// triggered by the player) for the display task to persist as one
    /// entity.
    pub fn take_pending_arduventure_saves(&mut self) -> Option<ArduventureSaveSlots> {
        let GameSession::Arduventure { game, .. } = self.session.as_mut()? else {
            return None;
        };
        let (slot, value) = game.take_pending_save()?;
        // Keep pending_ardu_load in sync so a fresh session (e.g. leaving
        // to the games list and coming back without a flash round-trip)
        // sees the new save (or deletion) too. `value` is already the new
        // slot contents — `None` means the player deleted it.
        let mut slots = self.saves.pending_ardu_load.unwrap_or_default();
        slots.slots[slot as usize] = value;
        self.saves.pending_ardu_load = Some(slots);
        Some(slots)
    }

    /// Arcade initials entry: up/down (or encoder) cycles the letter at the
    /// cursor, left/right moves the cursor, center confirms and submits the
    /// pending entry. Returns whether the display changed.
    fn initials_input(&mut self, c: UIControls) -> bool {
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
            match self.pending_initials_entry.take() {
                Some(PendingResult::Points { game, mut entry }) => {
                    entry.initials = self.initials;
                    self.pending_score = Some((game, entry));
                    self.hs_view = game_scores::VIEW_MARATHON;
                }
                Some(PendingResult::Sprint { time_ms, level }) => {
                    self.pending_sprint = Some(SprintEntry {
                        time_ms,
                        level,
                        initials: self.initials,
                    });
                    self.hs_view = game_scores::VIEW_SPRINT;
                }
                None => {}
            }
            self.menu_system.goto_page(MenuState::GameScores);
            return true;
        } else {
            return false;
        }
        self.initials_force = [true, true];
        true
    }

    pub fn feed_raw_io(&mut self, sample: u32, now_ms: u64) {
        if let Some(ref mut w) = self.calib_wizard {
            w.update(sample, now_ms);
        }
    }

    /// Creates (or replaces with the right variant) the session for the
    /// active game.
    fn ensure_session(&mut self, now_ms: u64) {
        let matches_active = matches!(
            (&self.session, self.active_game),
            (Some(GameSession::Tetris(_)), GameId::Tetris)
                | (Some(GameSession::Snake { .. }), GameId::Snake)
                | (Some(GameSession::Game2048(_)), GameId::Game2048)
                | (Some(GameSession::UncleWorm { .. }), GameId::UncleWorm)
                | (Some(GameSession::BlockDude(_)), GameId::BlockDude)
                | (Some(GameSession::Celeste { .. }), GameId::Celeste)
                | (Some(GameSession::Minesweeper { .. }), GameId::Minesweeper)
                | (Some(GameSession::Arduventure { .. }), GameId::Arduventure)
                | (Some(GameSession::Celeste2 { .. }), GameId::Celeste2)
        );
        if !matches_active {
            // Drop old session — all game state lives inside the enum.
            self.session = None;
            match self.active_game {
                GameId::Tetris => {
                    self.session = Some(GameSession::Tetris(TetrisSession::with_options(
                        now_ms,
                        self.tetris_opts.val,
                        self.game_mode,
                    )));
                }
                GameId::Snake => {
                    let (w, h) = self.snake_opts.val.size.dims();
                    self.session = Some(GameSession::Snake {
                        game: Snake::with_size(now_ms, w, h, self.snake_opts.val.wrap),
                        needs_full: true,
                        prev_tail: (0, 0),
                        prev_len: 0,
                        prev_stamp: 0,
                    });
                }
                GameId::Game2048 => {
                    self.session = Some(GameSession::Game2048(Game2048::new(now_ms)));
                }
                GameId::UncleWorm => {
                    self.session = Some(GameSession::UncleWorm {
                        game: UncleWorm::with_speed(now_ms, self.worm_opts.val.speed),
                        needs_full: true,
                        prev_tail: (0, 0),
                        prev_len: 0,
                        prev_stamp: 0,
                        prev_level: 0,
                        prev_apple: None,
                        prev_complete: false,
                    });
                }
                GameId::BlockDude => {
                    self.session = Some(GameSession::BlockDude(BlockDude::new(self.bd.level)));
                }
                GameId::Celeste => {
                    self.init_celeste_session();
                }
                GameId::Minesweeper => {
                    self.session = Some(GameSession::Minesweeper {
                        game: Minesweeper::new(now_ms, self.ms_opts.val),
                        needs_full: true,
                        post_game_moved: false,
                        prev_cursor: (0, 0),
                        prev_board_stamp: u32::MAX,
                        prev_timer_s: u64::MAX,
                        prev_flag_stamp: u32::MAX,
                    });
                }
                GameId::Arduventure => {
                    let mut game = ArduventureGame::new();
                    game.reset();
                    if let Some(slots) = self.saves.pending_ardu_load {
                        game.set_loaded_saves(slots);
                    }
                    self.session = Some(GameSession::Arduventure {
                        game,
                        needs_full: true,
                    });
                }
                GameId::Celeste2 => {
                    self.init_celeste2_session();
                }
            }
        }
    }

    /// Shared end-of-game flow for every game: one-shot results feed the
    /// initials page (when they place) or jump/dwell to the score tables.
    fn handle_game_endings(&mut self, now_ms: u64) {
        match self.session.as_mut() {
            Some(GameSession::Tetris(s)) => {
                // Sprint won: qualify for the time table or dwell on FINISH.
                if let Some(t) = s.take_sprint_result() {
                    self.last_game_time = Some(t);
                    let level = s.game.level() as u8;
                    if self.sprint_scores.would_place(t) {
                        self.initials = *b"AAA";
                        self.initials_cursor = 0;
                        self.pending_initials_entry =
                            Some(PendingResult::Sprint { time_ms: t, level });
                        self.menu_system.goto_page(MenuState::GameInitials);
                    } else {
                        self.game_over_at_ms = Some(now_ms);
                    }
                }
                if let Some(entry) = s.take_game_over_score() {
                    if s.mode == GameMode::Marathon {
                        self.last_game_score = Some(entry.score);
                        if self.scores[GameId::Tetris.index()].would_place(entry.score) {
                            // Qualifies: collect initials before submitting.
                            self.initials = *b"AAA";
                            self.initials_cursor = 0;
                            self.pending_initials_entry = Some(PendingResult::Points {
                                game: GameId::Tetris,
                                entry,
                            });
                            self.menu_system.goto_page(MenuState::GameInitials);
                        } else {
                            // Doesn't place: skip initials, show table immediately.
                            self.hs_view = game_scores::VIEW_MARATHON;
                            self.menu_system.goto_page(MenuState::GameScores);
                        }
                    } else {
                        // Sprint top-out: nothing to submit — dwell, then
                        // show the sprint table.
                        self.last_game_time = None;
                        self.game_over_at_ms = Some(now_ms);
                    }
                }
            }
            Some(GameSession::Snake { game: s, .. }) => {
                if let Some(entry) = s.take_game_over_score() {
                    self.last_game_score = Some(entry.score);
                    if self.scores[GameId::Snake.index()].would_place(entry.score) {
                        self.initials = *b"AAA";
                        self.initials_cursor = 0;
                        self.pending_initials_entry = Some(PendingResult::Points {
                            game: GameId::Snake,
                            entry,
                        });
                        self.menu_system.goto_page(MenuState::GameInitials);
                    } else {
                        self.hs_view = game_scores::VIEW_MARATHON;
                        self.menu_system.goto_page(MenuState::GameScores);
                    }
                }
            }
            Some(GameSession::Game2048(s)) => {
                if let Some(entry) = s.take_game_over_score() {
                    self.last_game_score = Some(entry.score);
                    if self.scores[GameId::Game2048.index()].would_place(entry.score) {
                        self.initials = *b"AAA";
                        self.initials_cursor = 0;
                        self.pending_initials_entry = Some(PendingResult::Points {
                            game: GameId::Game2048,
                            entry,
                        });
                        self.menu_system.goto_page(MenuState::GameInitials);
                    } else {
                        self.hs_view = game_scores::VIEW_MARATHON;
                        self.menu_system.goto_page(MenuState::GameScores);
                    }
                }
            }
            Some(GameSession::UncleWorm { game: s, .. }) => {
                if let Some(entry) = s.take_game_over_score() {
                    self.last_game_score = Some(entry.score);
                    if self.scores[GameId::UncleWorm.index()].would_place(entry.score) {
                        self.initials = *b"AAA";
                        self.initials_cursor = 0;
                        self.pending_initials_entry = Some(PendingResult::Points {
                            game: GameId::UncleWorm,
                            entry,
                        });
                        self.menu_system.goto_page(MenuState::GameInitials);
                    } else {
                        self.hs_view = game_scores::VIEW_MARATHON;
                        self.menu_system.goto_page(MenuState::GameScores);
                    }
                }
            }
            // Block Dude handles level advance / campaign end in its input path.
            Some(GameSession::BlockDude(_)) => {}
            // Celeste has no game-over / score submission flow.
            Some(GameSession::Celeste { .. }) => {}
            // Minesweeper: no automatic navigation. The overlay stays until
            // the player explicitly retries (center) or returns to menu (left).
            Some(GameSession::Minesweeper { .. }) => {}
            // Arduventure handles game-over internally; no score submission.
            Some(GameSession::Arduventure { .. }) => {}
            // Celeste 2 has no game-over state; saves are manual.
            Some(GameSession::Celeste2 { .. }) => {}
            None => {}
        }

        let frozen = self.session.as_ref().is_some_and(|s| s.is_over());
        if !frozen {
            // Fresh/retried game: cancel any pending auto-advance.
            self.game_over_at_ms = None;
        } else if let Some(t) = self.game_over_at_ms
            && now_ms >= t + GAME_OVER_DWELL_MS
        {
            self.game_over_at_ms = None;
            self.hs_view =
                if self.active_game == GameId::Tetris && self.game_mode == GameMode::Sprint {
                    game_scores::VIEW_SPRINT
                } else {
                    game_scores::VIEW_MARATHON
                };
            self.menu_system.goto_page(MenuState::GameScores);
        }
    }

    pub fn update(&mut self, startup_time_ms: u64, now_ms: u64) {
        self.menu_system.transition(startup_time_ms);

        match self.menu_system.current_page {
            MenuState::Calibration => {
                if self.calib_wizard.is_none() {
                    self.calib_wizard = Some(CalibrationWizard::new(now_ms));
                }
            }
            _ => {
                self.calib_wizard = None;
            }
        }

        match self.menu_system.current_page {
            MenuState::GamePlay => {
                self.ensure_session(now_ms);
                match self.session.as_mut() {
                    Some(GameSession::Tetris(s)) => {
                        s.tick(now_ms);
                    }
                    Some(GameSession::Snake { game: s, .. }) => {
                        s.tick(now_ms);
                    }
                    // Turn-based games change only on input.
                    Some(GameSession::Game2048(_)) => {}
                    Some(GameSession::BlockDude(_)) => {}
                    Some(GameSession::Minesweeper { .. }) => {}
                    Some(GameSession::UncleWorm { game: s, .. }) => {
                        s.tick(now_ms);
                    }
                    Some(GameSession::Celeste {
                        game,
                        pico8,
                        buttons,
                        ..
                    }) => {
                        pico8.set_buttons_raw(*buttons);
                        let mut screen = Pico8Screen::state_only(pico8);
                        game.advance(&mut screen, now_ms);
                    }
                    Some(GameSession::Arduventure { game, .. }) => {
                        game.advance(now_ms);
                        let exit = game.take_exit_request();
                        if exit {
                            self.session = None;
                            self.menu_system.goto_page(MenuState::Games);
                        }
                    }
                    Some(GameSession::Celeste2 {
                        game,
                        pico8,
                        buttons,
                        ..
                    }) => {
                        pico8.set_buttons_raw(*buttons);
                        let mut screen = Pico8Screen::state_only(pico8)
                            .with_gfx(supren_games::celeste2::data::gfx_pixel);
                        game.advance(&mut screen, now_ms);
                    }
                    None => {}
                }
                self.handle_game_endings(now_ms);
            }
            // Keep the session while the pause or nav menu overlays the game;
            // the games' tick timers resync on resume. Drop a held tetris
            // soft-drop so resuming doesn't fast-fall unexpectedly (the
            // release edge fires while we're not routing game input).
            MenuState::GamePause | MenuState::Menu => {
                if let Some(GameSession::Tetris(s)) = self.session.as_mut() {
                    s.set_soft_drop(false);
                }
            }
            _ => {
                self.session = None;
            }
        }

        // Drive the settling timer every frame so it finishes on schedule even
        // if the user (correctly) presses nothing during the settling prompt.
        if let Some(w) = self.calib_wizard.as_mut() {
            w.tick(now_ms);
        }

        if let Some(result) = self.calib_wizard.as_ref().and_then(|w| w.final_result()) {
            self.pending_calib_result = Some(result);
            self.calib_wizard = None;
            self.menu_system.goto_main();
        }
    }

    pub fn take_calib_result(&mut self) -> Option<CalibrationResult> {
        self.pending_calib_result.take()
    }

    /// Whether `render` needs to run for the back buffer this frame, absent
    /// any new input or settings change. True while a page animates on its
    /// own (startup, the live counter/CPU stats on the main menu,
    /// calibration), or while the back buffer still shows a stale page after
    /// a navigation (it takes two frames, one per ping-ponged buffer, for a
    /// page change to fully repaint both buffers).
    /// Row count of the active game's start menu.
    fn game_menu_items(&self) -> usize {
        match self.active_game {
            GameId::Tetris => tetris_menu::ITEM_COUNT,
            GameId::Snake => snake_menu::ITEM_COUNT,
            GameId::Game2048 => game2048_menu::ITEM_COUNT,
            GameId::UncleWorm => uncleworm_menu::ITEM_COUNT,
            GameId::BlockDude => blockdude_menu::ITEM_COUNT,
            // GameMenu is never entered with Celeste active — selecting it
            // goes straight to its own title screen (GamePlay). `1` avoids
            // a divide-by-zero if this is ever reached anyway.
            GameId::Celeste | GameId::Arduventure | GameId::Celeste2 => 1,
            GameId::Minesweeper => minesweeper_menu::ITEM_COUNT,
        }
    }

    /// Visual fingerprint of the running game (see `GameSession::visual_key`).
    fn game_visual_key(&self) -> u64 {
        match self.session.as_ref() {
            Some(s) => s.visual_key(),
            None => u64::MAX - 1,
        }
    }

    pub fn should_render(&self, back_is_a: bool) -> bool {
        let continuous = matches!(
            self.menu_system.current_page,
            MenuState::Startup { .. } | MenuState::MainMenu | MenuState::Calibration
        ) || self.sgrp_editing_text();
        let back_idx = usize::from(!back_is_a);
        let stale_buffer =
            self.buffer_page_kind[back_idx] != Some(self.menu_system.current_page.page_id());
        // Tetris renders only when its visual state actually changed for
        // this buffer — idle frames (waiting on gravity) skip entirely.
        let tetris_dirty = matches!(self.menu_system.current_page, MenuState::GamePlay)
            && self.tet_key[back_idx] != self.game_visual_key();
        continuous || stale_buffer || tetris_dirty
    }

    /// True for pages rendered into a single buffer rather than the two
    /// ping-ponged ones — currently the settings list, which uses hardware
    /// vertical scrolling and so treats the panel's GRAM (not a second MCU
    /// frame) as the persistent surface to scroll. Other pages keep the
    /// double-buffered render/transmit overlap. When true, `render` is always
    /// called with `back_is_a = true` (buffer index 0).
    pub fn wants_single_buffer(&self) -> bool {
        // Settings list (hardware scroll), Snake, and Uncle Worm (incremental
        // updates) all want a single persistent surface, not the ping-pong.
        matches!(self.menu_system.current_page, MenuState::SettingsGroup(_))
            || (matches!(self.menu_system.current_page, MenuState::GamePlay)
                && matches!(
                    self.active_game,
                    GameId::Snake | GameId::UncleWorm | GameId::Minesweeper
                ))
    }

    /// Whether the current page uses the panel's hardware vertical scroll
    /// (only the settings list does). Single-buffer alone does *not* imply
    /// this — Snake is single-buffered but must not enable scrolling.
    pub fn wants_hw_scroll(&self) -> bool {
        matches!(self.menu_system.current_page, MenuState::SettingsGroup(_))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render<D: DrawTarget<Color = Rgb565> + page_celeste::RawPixelBytes>(
        &mut self,
        fbuf: &mut D,
        back_is_a: bool,
        data: &DisplayData<N2, N3>,
        cpu_stats: &CpuStats<TASKS, CORES>,
        cpu_stats_updated: bool,
        style: &Style<Rgb565>,
        canvas_color: Rgb565,
        animation_time_ms: u16,
    ) -> Option<(i32, i32)> {
        let back_idx = usize::from(!back_is_a);
        let current_page = self.menu_system.current_page;

        if let MenuState::Startup { .. } = current_page {
            let prev_y = self.startup_buf_quetzal_y[back_idx];
            let (current_y, dirty) = startup::render(
                fbuf,
                Instant::now().as_micros(),
                self.startup_instant.as_micros(),
                animation_time_ms,
                prev_y,
                canvas_color,
            );
            self.startup_buf_quetzal_y[back_idx] = Some(current_y);
            self.buffer_page_kind[back_idx] = Some(current_page.page_id());
            return Some(dirty);
        }

        let page_id = current_page.page_id();
        let needs_full_repaint = self.buffer_page_kind[back_idx] != Some(page_id);

        let status_changed = if let MenuState::MainMenu = current_page {
            let new_status = (data.target_fps, data.io_state.ui.left);
            if self.last_status != Some(new_status) {
                self.last_status = Some(new_status);
                true
            } else {
                false
            }
        } else {
            false
        };

        let back_page_ws: WidgetStates = match current_page {
            MenuState::MainMenu => self.mm_rs.back(back_is_a),
            MenuState::Calibration => self.cal_rs.back(back_is_a),
            MenuState::Settings => self.set_rs.back(back_is_a),
            MenuState::SettingsGroup(_) => self.sgrp_rs.back(back_is_a),
            MenuState::ProfileSelect => self.psel_rs.back(back_is_a),
            MenuState::About => self.abt_rs.back(back_is_a),
            MenuState::Menu => self.mn_rs.back(back_is_a),
            MenuState::Games => self.gms_rs.back(back_is_a),
            MenuState::GamePlay => self.tet_rs.back(back_is_a),
            MenuState::GamePause => self.gp_rs.back(back_is_a),
            MenuState::GameScores => self.hs_rs.back(back_is_a),
            MenuState::GameMenu => self.tmn_rs.back(back_is_a),
            MenuState::GameOptions => self.gopt_rs.back(back_is_a),
            MenuState::GameInitials => self.ti_rs.back(back_is_a),
            MenuState::Startup { .. } => unreachable!(),
        };

        let mut dirty_rows: Option<(i32, i32)> = None;
        // When set, the list page redraws only the rows overlapping this band
        // (a selection move's old + new row) instead of every visible row.
        let mut sgrp_partial: Option<(i32, i32)> = None;
        let mut psel_partial: Option<(i32, i32)> = None;
        // Set when a SettingsGroup selection move was handled by an in-place
        // row recolor (`pending_row_swap`); the page's text render is skipped.
        self.pending_row_swap = None;
        self.pending_scroll_px = None;
        self.pending_scrollbar = false;
        let mut skip_sgrp_render = false;

        if needs_full_repaint {
            fbuf.clear(canvas_color).ok();
            back_page_ws.force_redraw_all();
            dirty_rows = Some((0, DISPLAY_HEIGHT));
        } else {
            match current_page {
                MenuState::MainMenu => {
                    back_page_ws.force_redraw(main_menu::RegionId::Counter);
                    extend_dirty_rows(&mut dirty_rows, main_menu::COUNTER.rectangle());

                    if cpu_stats_updated {
                        self.mm_rs.force_redraw_both(main_menu::RegionId::Values);
                        extend_dirty_rows(&mut dirty_rows, main_menu::VALUES.rectangle());
                    }
                    if status_changed {
                        self.mm_rs.force_redraw_both(main_menu::RegionId::Status);
                        extend_dirty_rows(&mut dirty_rows, main_menu::STATUS.rectangle());
                    }
                }
                MenuState::Calibration => {
                    back_page_ws.force_redraw(page_cal::RegionId::Body);
                    extend_dirty_rows(&mut dirty_rows, page_cal::BODY.rectangle());
                }
                MenuState::GamePlay => match self.active_game {
                    GameId::Tetris => {
                        // Repaint the playfield + score panel each step.
                        back_page_ws.force_redraw(page_tetris::RegionId::Board);
                        back_page_ws.force_redraw(page_tetris::RegionId::Panel);
                        extend_dirty_rows(&mut dirty_rows, page_tetris::BOARD.rectangle());
                        extend_dirty_rows(&mut dirty_rows, page_tetris::PANEL.rectangle());
                    }
                    GameId::Snake => {
                        // Snake repaints its own HUD + board (different regions
                        // than tetris) — mark the whole frame so the top strip
                        // and board actually re-transmit each step.
                        dirty_rows = Some((0, DISPLAY_HEIGHT));
                    }
                    GameId::Game2048 => {
                        // 2048 draws its HUD + board directly (not region-gated,
                        // and GamePlay's WidgetStates is tetris-shaped), so just
                        // mark the frame for re-transmit each move.
                        dirty_rows = Some((0, DISPLAY_HEIGHT));
                    }
                    GameId::UncleWorm => {
                        // Full-frame redraw each worm step (drawn directly, like
                        // 2048); mark the frame for re-transmit.
                        dirty_rows = Some((0, DISPLAY_HEIGHT));
                    }
                    GameId::BlockDude => {
                        // Turn-based; the whole scrolled board is redrawn per
                        // move — mark the frame for re-transmit.
                        dirty_rows = Some((0, DISPLAY_HEIGHT));
                    }
                    GameId::Celeste | GameId::Celeste2 => {
                        // Real-time game; the 128×128 game area redraws every
                        // frame, but the borders around it are static and were
                        // already sent once in the `needs_full_repaint` branch
                        // above — only the game area needs to go out again.
                        dirty_rows =
                            Some((page_celeste::OY, page_celeste::OY + page_celeste::SCALED_H));
                    }
                    GameId::Minesweeper => {
                        // dirty_rows set in the render arm (full vs incremental).
                    }
                    GameId::Arduventure => {
                        // dirty_rows set below, in the raw draw pass — see
                        // ArduventureGame::dirty_native_row_range().
                    }
                },
                MenuState::Games if self.games_focus_force[back_idx] => {
                    self.games_focus_force[back_idx] = false;
                    dirty_rows = Some((0, DISPLAY_HEIGHT));
                }
                MenuState::GamePause if self.pause_focus_force[back_idx] => {
                    self.pause_focus_force[back_idx] = false;
                    dirty_rows = Some((0, DISPLAY_HEIGHT));
                }
                MenuState::GameMenu if self.tmenu_focus_force[back_idx] => {
                    self.tmenu_focus_force[back_idx] = false;
                    dirty_rows = Some((0, DISPLAY_HEIGHT));
                }
                MenuState::GameOptions if self.gopt_force[back_idx] => {
                    self.gopt_force[back_idx] = false;
                    dirty_rows = Some((0, DISPLAY_HEIGHT));
                }
                MenuState::GameInitials if self.initials_force[back_idx] => {
                    self.initials_force[back_idx] = false;
                    extend_dirty_rows(&mut dirty_rows, game_initials::LETTERS.rectangle());
                }
                MenuState::Menu if self.focus_force[back_idx] => {
                    self.focus_force[back_idx] = false;
                    dirty_rows = Some((0, DISPLAY_HEIGHT));
                }
                MenuState::Settings if self.settings_focus_force[back_idx] => {
                    self.settings_focus_force[back_idx] = false;
                    dirty_rows = Some((0, DISPLAY_HEIGHT));
                }
                MenuState::SettingsGroup(_) if self.sgrp_scroll_step.is_some() => {
                    // Single-row hardware scroll step: redraw only the 3 changed
                    // rows at their ring slots and bump VSCSAD (set after the
                    // draw). The scrollbar moved, so flag its column for retransmit.
                    self.sgrp_focus_force[back_idx] = false;
                    self.sgrp_focus_dirty[back_idx] = None;
                    let step = self.sgrp_scroll_step.take().unwrap();
                    back_page_ws.force_redraw(settings_group::RegionId::List);
                    sgrp_partial = Some(step);
                    self.pending_scrollbar = true;
                    dirty_rows = Some(step);
                }
                MenuState::SettingsGroup(g) if self.sgrp_focus_force[back_idx] => {
                    self.sgrp_focus_force[back_idx] = false;
                    let band = self.sgrp_focus_dirty[back_idx]
                        .take()
                        .unwrap_or((0, DISPLAY_HEIGHT));
                    if band != (0, DISPLAY_HEIGHT)
                        && let Some(old_item) = self.sgrp_hl_row[back_idx]
                    {
                        // In-view selection move (scrolled or not): recolor the
                        // old + new selected rows at their ring slots in place —
                        // no text re-rasterization, no LIST redraw. The scrollbar
                        // column is excluded so the full-width highlight swap
                        // can't corrupt it.
                        let row_h = settings_group::ROW_H;
                        let width = if self.sgrp_total(g) > settings_group::MAX_VISIBLE {
                            DISPLAY_WIDTH - settings_group::SCROLLBAR_W
                        } else {
                            DISPLAY_WIDTH
                        };
                        let differs = old_item as usize != self.sgrp_selected;
                        self.pending_row_swap = Some(RowSwap {
                            clear_top: differs
                                .then_some(settings_group::slot_top(old_item as usize)),
                            set_top: differs
                                .then_some(settings_group::slot_top(self.sgrp_selected)),
                            row_h,
                            width,
                        });
                        self.sgrp_hl_row[back_idx] = Some(self.sgrp_selected as i32);
                        skip_sgrp_render = true;
                    } else if band != (0, DISPLAY_HEIGHT) {
                        // Highlighted item unknown (e.g. first move after a
                        // mid-edit repaint): redraw just the changed rows' text.
                        back_page_ws.force_redraw(settings_group::RegionId::List);
                        sgrp_partial = Some(band);
                    } else {
                        // Whole-page change: repaint the full list at its ring
                        // slots and transmit the whole area.
                        back_page_ws.force_redraw_all();
                    }
                    dirty_rows = Some(band);
                }
                MenuState::SettingsGroup(_) if self.sgrp_editing_text() => {
                    // Blinking cursor: redraw the list every tick so the
                    // cursor block can toggle on/off.
                    back_page_ws.force_redraw(settings_group::RegionId::List);
                    extend_dirty_rows(&mut dirty_rows, settings_group::LIST.rectangle());
                }
                MenuState::ProfileSelect if self.psel_focus_force[back_idx] => {
                    self.psel_focus_force[back_idx] = false;
                    let band = self.psel_focus_dirty[back_idx]
                        .take()
                        .unwrap_or((0, DISPLAY_HEIGHT));
                    if band == (0, DISPLAY_HEIGHT) {
                        back_page_ws.force_redraw_all();
                    } else {
                        back_page_ws.force_redraw(profile_select::RegionId::List);
                        psel_partial = Some(band);
                    }
                    dirty_rows = Some(band);
                }
                _ => {}
            }
        }

        {
            let mut ui = Ui::new_fullscreen(fbuf, &back_page_ws, style);
            match current_page {
                MenuState::MainMenu => {
                    main_menu::render::<_, TASKS, CORES, N2, N3>(&mut ui, data, cpu_stats);
                }
                MenuState::Calibration => {
                    page_cal::render(&mut ui, self.calib_wizard.as_ref());
                }
                MenuState::Settings => {
                    let active_name = self.settings_profile.name_str();
                    if let Some(page) = settings::render(
                        &mut ui,
                        &mut self.settings_focus,
                        self.active_profile_idx,
                        active_name,
                    ) {
                        // Reset sub-page state on entry.
                        match page {
                            MenuState::SettingsGroup(_) => {
                                self.sgrp_selected = 0;
                                self.sgrp_scroll = 0;
                                self.sgrp_editing = false;
                                self.sgrp_category = None;
                            }
                            MenuState::ProfileSelect => {
                                self.psel_return_page = MenuState::Settings;
                                self.psel_selected = self.active_profile_idx;
                                self.psel_scroll = self.active_profile_idx.saturating_sub(10);
                                self.update_psel_scroll();
                                self.request_profile_names = true;
                            }
                            _ => {}
                        }
                        self.menu_system.goto_page(page);
                        self.settings_focus.clear_focus();
                    }
                }
                // Skipped when the selection move was handled by an in-place
                // row recolor (`pending_row_swap`) — no text to redraw.
                MenuState::SettingsGroup(_) if skip_sgrp_render => {}
                MenuState::SettingsGroup(g) => {
                    let is_editable = settings_group::is_editable(g);
                    // Blink the text-edit cursor block at ~1Hz unless the
                    // cursor has been selected (center-tapped), in which
                    // case it's shown solid. The blink phase is measured
                    // from `sgrp_edit_blink_anchor`, reset on cursor moves
                    // and selection toggles so it always starts visible.
                    let cursor_blink_on = self.sgrp_edit_char_selected
                        || (self.sgrp_edit_blink_anchor.elapsed().as_millis() / 500)
                            .is_multiple_of(2);
                    settings_group::render(
                        &mut ui,
                        g,
                        self.sgrp_category,
                        self.descriptor_table,
                        &self.settings_gs,
                        &self.settings_profile,
                        &self.hw_bytes[..self.hw_bytes_len],
                        self.sgrp_scroll,
                        self.sgrp_selected,
                        self.sgrp_editing,
                        &self.sgrp_edit_bytes,
                        self.sgrp_edit_cursor,
                        is_editable,
                        cursor_blink_on,
                        self.sgrp_edit_char_selected,
                        sgrp_partial,
                    );
                    // Record which item this buffer now shows highlighted (by
                    // index, so its ring slot can be recomputed) for a later
                    // in-view recolor. Cleared while editing (the selected row
                    // uses the edit color, not the plain selection color the
                    // recolor assumes).
                    self.sgrp_hl_row[back_idx] = if self.sgrp_editing {
                        None
                    } else {
                        Some(self.sgrp_selected as i32)
                    };
                }
                MenuState::ProfileSelect => {
                    let active_name = self.settings_profile.name_str();
                    profile_select::render(
                        &mut ui,
                        self.psel_selected,
                        self.psel_scroll,
                        self.active_profile_idx,
                        active_name,
                        &self.profile_names,
                        psel_partial,
                    );
                }
                MenuState::About => about::render(&mut ui),
                MenuState::Menu => {
                    let from = self.menu_system.from_page();
                    if let Some(page) = nav_menu::render(&mut ui, &mut self.menu_focus, from) {
                        self.menu_system.goto_page(page);
                        self.menu_focus.clear_focus();
                    }
                }
                MenuState::Games => {
                    if let Some(dest) = games_menu::render(&mut ui, &mut self.games_focus) {
                        if let games_menu::Dest::Game(game) = dest {
                            self.active_game = game;
                            if matches!(
                                game,
                                GameId::Celeste | GameId::Arduventure | GameId::Celeste2
                            ) {
                                // No separate "start/back" pre-game screen —
                                // its own title screen (with the START/LOAD
                                // menu) is the entry point.
                                self.session = None;
                                self.menu_system.goto_page(MenuState::GamePlay);
                            } else {
                                self.menu_system.goto_page(MenuState::GameMenu);
                            }
                        } else {
                            self.menu_system.goto_page(MenuState::Menu);
                        }
                        self.games_focus.clear_focus();
                    }
                }
                MenuState::GamePlay => {
                    // Record what this buffer now shows, for render gating.
                    self.tet_key[back_idx] = self.game_visual_key();
                    match self.session.as_mut() {
                        Some(GameSession::Tetris(s)) => page_tetris::render(
                            &mut ui,
                            Some(s),
                            Instant::now().as_millis(),
                            self.scores[GameId::Tetris.index()].entries[0].score,
                            self.sprint_scores.entries[0].time_ms,
                        ),
                        Some(GameSession::Game2048(s)) => {
                            let best = self.scores[GameId::Game2048.index()].entries[0].score;
                            page_2048::render(&mut ui, s, best);
                        }
                        Some(GameSession::UncleWorm {
                            game: s,
                            needs_full: wf,
                            prev_tail: wpt,
                            prev_len: wpl,
                            prev_stamp: wps,
                            prev_level: wpv,
                            prev_apple: wpa,
                            prev_complete: wpc,
                        }) => {
                            let best = self.scores[GameId::UncleWorm.index()].entries[0].score;
                            let stamp = s.stamp();
                            let delta = stamp.wrapping_sub(*wps);
                            if needs_full_repaint || *wf || s.level != *wpv || delta > 1 {
                                page_worm::render(&mut ui, s, best);
                                *wf = false;
                            } else if delta == 1 {
                                let cleared = (s.len == *wpl).then_some(*wpt);
                                page_worm::render_step(&mut ui, s, cleared, *wpa, *wpc, best);
                            }
                            *wpt = s.segment(s.len - 1);
                            *wpl = s.len;
                            *wps = stamp;
                            *wpv = s.level;
                            *wpa = s.apple();
                            *wpc = s.lvl_complete;
                        }
                        Some(GameSession::Snake {
                            game: s,
                            needs_full: sf,
                            prev_tail: spt,
                            prev_len: spl,
                            prev_stamp: sps,
                        }) => {
                            let best = self.scores[GameId::Snake.index()].entries[0].score;
                            let stamp = s.stamp();
                            let delta = stamp.wrapping_sub(*sps);
                            if needs_full_repaint || *sf || delta > 1 {
                                page_snake::render(&mut ui, s, best);
                                *sf = false;
                            } else if delta == 1 {
                                let cleared = (s.len == *spl).then_some(*spt);
                                page_snake::render_step(&mut ui, s, cleared, best);
                            }
                            *spt = s.segment(s.len - 1);
                            *spl = s.len;
                            *sps = stamp;
                        }
                        Some(GameSession::BlockDude(g)) => {
                            let best = self.bd.best_moves.get(g.level).copied().unwrap_or(0);
                            page_bd::render(&mut ui, g, best);
                        }
                        Some(GameSession::Celeste { .. } | GameSession::Celeste2 { .. })
                            if needs_full_repaint =>
                        {
                            page_celeste::render_borders(&mut ui);
                        }
                        Some(GameSession::Celeste { .. } | GameSession::Celeste2 { .. }) => {
                            // The actual game pixels are drawn after this
                            // `ui`-scoped block ends (below), straight into
                            // `fbuf`'s raw bytes — `ui` holds an exclusive
                            // borrow of `fbuf` for this whole block, so it
                            // can't happen here too.
                        }
                        Some(GameSession::Arduventure { .. }) if needs_full_repaint => {
                            page_ardu::render_borders(&mut ui);
                        }
                        Some(GameSession::Arduventure { .. }) => {
                            // Actual game pixels are drawn in the raw pass
                            // below (blit_to_rgb565), after `ui`'s borrow of
                            // `fbuf` ends.
                        }
                        Some(GameSession::Minesweeper {
                            game: m,
                            needs_full: mf,
                            post_game_moved: mpgm,
                            prev_cursor: mpc,
                            prev_board_stamp: mpbs,
                            prev_timer_s: mpts,
                            prev_flag_stamp: mpfs,
                        }) => {
                            let now_ms = Instant::now().as_millis();
                            let timer_s = if !m.game_over && !m.won {
                                now_ms / 1000
                            } else {
                                0
                            };
                            let board_stamp = m.stamp;
                            let flag_stamp = m.flag_stamp;
                            let do_full = needs_full_repaint || *mf || board_stamp != *mpbs;
                            if do_full {
                                page_ms::render(&mut ui, m, now_ms, !*mpgm);
                                *mf = false;
                                *mpts = timer_s;
                                *mpfs = flag_stamp;
                                dirty_rows = Some((0, DISPLAY_HEIGHT));
                            } else {
                                let timer_changed = timer_s != *mpts;
                                let flag_changed = flag_stamp != *mpfs;
                                let cursor_moved = m.cursor != *mpc;

                                if timer_changed || flag_changed {
                                    page_ms::render_hud(&mut ui, m, now_ms, !*mpgm);
                                    union_band(&mut dirty_rows, (0, 22));
                                    *mpts = timer_s;
                                }
                                if flag_changed {
                                    if let Some(fc) = m.last_flagged {
                                        let band = page_ms::render_cells(&mut ui, m, &[fc]);
                                        if band.0 < band.1 {
                                            union_band(&mut dirty_rows, band);
                                        }
                                    }
                                    *mpfs = flag_stamp;
                                }
                                if cursor_moved {
                                    let prev = *mpc;
                                    let band = page_ms::render_cells(&mut ui, m, &[prev, m.cursor]);
                                    if band.0 < band.1 {
                                        union_band(&mut dirty_rows, band);
                                    }
                                }
                            }
                            *mpc = m.cursor;
                            *mpbs = board_stamp;
                        }
                        None => {}
                    }
                }
                MenuState::GamePause
                    if matches!(self.active_game, GameId::Celeste | GameId::Celeste2) =>
                {
                    // Celeste's pause (and the save-slot picker reached from
                    // it) are drawn entirely in PICO-8 style, not through
                    // `game_pause`'s generic widgets — only the static
                    // borders go through `ui` here; the PICO-8 content
                    // (frozen game frame + pause box, or the slot picker)
                    // draws in the raw pass below, after `ui`'s borrow of
                    // `fbuf` ends. See `ui/pages/celeste.rs`.
                    if needs_full_repaint {
                        page_celeste::render_borders(&mut ui);
                    }
                }
                MenuState::GamePause => {
                    let go = core::mem::take(&mut self.pause_go);
                    if let Some(action) =
                        game_pause::render(&mut ui, self.active_game, self.pause_sel, go)
                    {
                        match action {
                            game_pause::PauseAction::Resume => {
                                self.menu_system.goto_page(MenuState::GamePlay);
                            }
                            game_pause::PauseAction::Restart => {
                                self.session = None;
                                self.menu_system.goto_page(MenuState::GamePlay);
                            }
                            game_pause::PauseAction::Quit => {
                                self.menu_system.goto_page(MenuState::GameMenu);
                            }
                        }
                    }
                }
                MenuState::GameScores if self.active_game == GameId::BlockDude => {
                    // Block Dude reuses this page slot for its level select.
                    page_bd_levels::render(&mut ui, self.bd.sel, &self.bd.best_moves, BD_LEVELS);
                }
                MenuState::GameScores => {
                    let model = match (self.active_game, self.hs_view) {
                        (GameId::Tetris, game_scores::VIEW_SPRINT) => game_scores::Model::Times {
                            table: &self.sprint_scores,
                            your_time: self.last_game_time,
                        },
                        (GameId::Tetris, _) => game_scores::Model::Points {
                            header: b"HIGH SCORES",
                            table: &self.scores[GameId::Tetris.index()],
                            your_score: self.last_game_score,
                            sub_unit: "lines",
                            show_level: true,
                        },
                        (GameId::Snake, _) => game_scores::Model::Points {
                            header: b"SNAKE",
                            table: &self.scores[GameId::Snake.index()],
                            your_score: self.last_game_score,
                            sub_unit: "food",
                            show_level: false,
                        },
                        (GameId::Game2048, _) => game_scores::Model::Points {
                            header: b"2048",
                            table: &self.scores[GameId::Game2048.index()],
                            your_score: self.last_game_score,
                            sub_unit: "best",
                            show_level: false,
                        },
                        (GameId::UncleWorm, _) => game_scores::Model::Points {
                            header: b"UNCLE WORM",
                            table: &self.scores[GameId::UncleWorm.index()],
                            your_score: self.last_game_score,
                            sub_unit: "lv",
                            show_level: false,
                        },
                        // Block Dude uses per-level best moves, not this table;
                        // its menu never opens GameScores, so this is unreachable.
                        (GameId::BlockDude, _) => game_scores::Model::Points {
                            header: b"BLOCK DUDE",
                            table: &self.scores[GameId::BlockDude.index()],
                            your_score: None,
                            sub_unit: "",
                            show_level: false,
                        },
                        // Celeste has no score table; menu never opens GameScores.
                        (GameId::Celeste, _) => game_scores::Model::Points {
                            header: b"CELESTE",
                            table: &self.scores[GameId::Celeste.index()],
                            your_score: None,
                            sub_unit: "",
                            show_level: false,
                        },
                        (GameId::Minesweeper, _) => game_scores::Model::Points {
                            header: b"MINESWEEPER",
                            table: &self.scores[GameId::Minesweeper.index()],
                            your_score: self.last_game_score,
                            sub_unit: "sec",
                            show_level: false,
                        },
                        (GameId::Arduventure, _) => game_scores::Model::Points {
                            header: b"ARDUVENTURE",
                            table: &self.scores[GameId::Arduventure.index()],
                            your_score: None,
                            sub_unit: "",
                            show_level: false,
                        },
                        (GameId::Celeste2, _) => game_scores::Model::Points {
                            header: b"CELESTE 2",
                            table: &self.scores[GameId::Celeste2.index()],
                            your_score: None,
                            sub_unit: "",
                            show_level: false,
                        },
                    };
                    // The view toggle hint only applies where two views exist.
                    game_scores::render(
                        &mut ui,
                        self.active_game,
                        model,
                        self.active_game == GameId::Tetris,
                    );
                }
                MenuState::GameMenu => match self.active_game {
                    GameId::Tetris => tetris_menu::render(&mut ui, self.tmenu_sel),
                    GameId::Snake => snake_menu::render(&mut ui, self.tmenu_sel),
                    GameId::Game2048 => game2048_menu::render(&mut ui, self.tmenu_sel),
                    GameId::UncleWorm => uncleworm_menu::render(&mut ui, self.tmenu_sel),
                    GameId::BlockDude => blockdude_menu::render(&mut ui, self.tmenu_sel),
                    // Never entered — see the Games-list dispatch.
                    GameId::Celeste | GameId::Arduventure | GameId::Celeste2 => {}
                    GameId::Minesweeper => minesweeper_menu::render(&mut ui, self.tmenu_sel),
                },
                MenuState::GameOptions => match self.active_game {
                    GameId::Tetris => tetris_options::render(
                        &mut ui,
                        &self.tetris_opts.val,
                        self.gopt_sel,
                        self.gopt_editing,
                    ),
                    GameId::Snake => snake_options::render(
                        &mut ui,
                        &self.snake_opts.val,
                        self.gopt_sel,
                        self.gopt_editing,
                    ),
                    GameId::UncleWorm => uncleworm_options::render(
                        &mut ui,
                        &self.worm_opts.val,
                        self.gopt_sel,
                        self.gopt_editing,
                    ),
                    GameId::Minesweeper => minesweeper_options::render(
                        &mut ui,
                        &self.ms_opts.val,
                        self.gopt_sel,
                        self.gopt_editing,
                    ),
                    // These have no options page; never navigated here.
                    GameId::Game2048
                    | GameId::BlockDude
                    | GameId::Celeste
                    | GameId::Arduventure
                    | GameId::Celeste2 => {}
                },
                MenuState::GameInitials => {
                    let mut value: heapless::String<16> = heapless::String::new();
                    match self.pending_initials_entry.as_ref() {
                        Some(PendingResult::Sprint { time_ms, .. }) => {
                            crate::ui::pages::game_theme::fmt_time(*time_ms, &mut value);
                        }
                        Some(PendingResult::Points { entry, .. }) => {
                            use core::fmt::Write;
                            let _ = write!(value, "{}", entry.score);
                        }
                        None => {}
                    }
                    game_initials::render(
                        &mut ui,
                        self.active_game,
                        &value,
                        &self.initials,
                        self.initials_cursor,
                    );
                }
                MenuState::Startup { .. } => unreachable!(),
            }
        }

        // Celeste draws straight into `fbuf`'s raw RGB565 bytes rather than
        // through `ui` — `ui`'s exclusive borrow of `fbuf` has just ended
        // (the block above), so this is free to reborrow it. See
        // `ui/pages/celeste.rs` for why: no separate 16 KB indexed pixel
        // buffer, no separate scale/convert blit pass.
        if matches!(current_page, MenuState::GamePlay | MenuState::GamePause)
            && let Some(GameSession::Celeste {
                game,
                pico8,
                save_ui,
                save_sel,
                title_sel,
                pause_sel,
                ..
            }) = self.session.as_mut()
        {
            if let Some(mode) = *save_ui {
                let target = page_celeste::game_screen_target(fbuf);
                let mut menu_pico8 = Pico8State::new();
                let mut screen = Pico8Screen::with_target(&mut menu_pico8, target);
                page_celeste::render_save_slots(&mut screen, mode, &self.saves.celeste, *save_sel);
            } else {
                let target = page_celeste::game_screen_target(fbuf);
                let mut screen = Pico8Screen::with_target(pico8, target);
                game.draw(&mut screen);
                if matches!(current_page, MenuState::GamePause) {
                    page_celeste::render_pause_overlay(&mut screen, *pause_sel);
                } else if game.is_title() {
                    page_celeste::render_title_menu(&mut screen, *title_sel);
                }
            }
        }

        // Celeste 2: same raw-draw approach as Celeste 1.
        if matches!(current_page, MenuState::GamePlay | MenuState::GamePause)
            && let Some(GameSession::Celeste2 {
                game,
                pico8,
                save_ui,
                save_sel,
                title_sel,
                pause_sel,
                ..
            }) = self.session.as_mut()
        {
            if let Some(mode) = *save_ui {
                let target = page_celeste::game_screen_target(fbuf);
                let mut menu_pico8 = Pico8State::new();
                let mut screen = Pico8Screen::with_target(&mut menu_pico8, target);
                page_celeste::render_save_slots_c2(
                    &mut screen,
                    mode,
                    &self.saves.celeste2,
                    *save_sel,
                );
            } else {
                let target = page_celeste::game_screen_target(fbuf);
                let mut screen = Pico8Screen::with_target(pico8, target)
                    .with_gfx(supren_games::celeste2::data::gfx_pixel);
                game.draw(&mut screen);
                if matches!(current_page, MenuState::GamePause) {
                    page_celeste::render_pause_overlay(&mut screen, *pause_sel);
                } else if game.is_title() {
                    page_celeste::render_title_menu_c2(&mut screen, *title_sel);
                }
            }
        }

        // Arduventure: blit the 128×64 mono framebuffer into the display's
        // raw RGB565 bytes at 2× scale with 4px crop per side. No pause
        // menu — Arduventure has no GamePause state to draw here at all.
        if matches!(current_page, MenuState::GamePlay)
            && let Some(GameSession::Arduventure { game, needs_full }) = self.session.as_mut()
        {
            game.draw();
            let native_dirty = game.dirty_native_row_range(back_idx);
            let stride_px = fbuf.width_px();
            let dst = fbuf.as_mut_rgb565_bytes();
            let p = page_ardu::blit_params();
            let fg = Rgb565::WHITE.into_storage().to_be_bytes();
            let bg = Rgb565::BLACK.into_storage().to_be_bytes();
            game.blit_to_rgb565(dst, stride_px, p.origin_x, p.origin_y, p.scale, fg, bg);
            *needs_full = false;

            // Shrink the transmitted band to just the rows that actually
            // changed instead of the full game viewport computed above —
            // full-page changes (dialogue opening, entering a menu) still
            // send everything, but the common case (idle animation ticks,
            // a couple of tiles) sends far less, which also shrinks the
            // window during which an in-flight SPI write can race the
            // panel's own scanout and tear.
            if !needs_full_repaint && let Some((r0, r1)) = native_dirty {
                union_band(
                    &mut dirty_rows,
                    (
                        p.origin_y + r0 as i32 * p.scale,
                        p.origin_y + r1 as i32 * p.scale,
                    ),
                );
            }
        }

        self.buffer_page_kind[back_idx] = Some(page_id);

        // Tell the display task where the circular list ring is scrolled to, so
        // it can rotate the panel (VSCSAD) to match the slot-based row storage.
        if let MenuState::SettingsGroup(_) = current_page {
            self.pending_scroll_px = Some(settings_group::ring_offset_px(self.sgrp_scroll));
        }

        dirty_rows
    }
}

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize> Default
    for UiRenderer<TASKS, CORES, N2, N3>
{
    fn default() -> Self {
        Self::new()
    }
}
