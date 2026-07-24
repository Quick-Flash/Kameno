/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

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
use crate::telemetry::SYSTEM_TELEMETRY;
use crate::ui::calibration::{CalibrationResult, CalibrationWizard};
use crate::ui::display::{
    DISPLAY_HEIGHT, DISPLAY_WIDTH, RawPixelBytes, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG,
    supren_canvas_color,
};
use crate::ui::menu::{MenuAction, MenuState, MenuSystem, handle_ui_controls};
use crate::ui::pages::{
    about, alt_about, alt_common, alt_games, alt_main_menu, alt_nav_menu, alt_profile_select,
    alt_settings, alt_settings_group, calibration as page_cal, games as games_menu, main_menu,
    nav_menu, profile_select, settings, settings_group, startup,
};
use supren_games::plugin::GameControls;
use supren_games::{GameId, GamesHost, HighScores, ScoreEntry, SprintEntry, SprintScores};

/// Convert framework UIControls into the games crate's GameControls.
fn to_game_controls(c: &UIControls, now_ms: u64) -> GameControls {
    GameControls {
        up: c.up,
        down: c.down,
        left: c.left,
        right: c.right,
        a: c.a,
        b: c.b,
        x: c.x,
        y: c.y,
        center: c.center,
        start: c.start,
        back: c.back,
        encoder: c.encoder,
        raw: c.raw,
        now_ms,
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

/// A pending game-data write for the display task to persist to flash —
/// plain per-game data, defined in `games` alongside `GamesHost`.
pub use supren_games::host::PendingGameData;

pub struct UiRenderer<const TASKS: usize, const CORES: usize> {
    menu_system: MenuSystem,
    calib_wizard: Option<CalibrationWizard>,
    /// Selection/scroll-animation state shared by all `alt_main_menu`
    /// pages (`alt_nav_menu`/`alt_settings`/`alt_games`/`alt_profile_select`;
    /// `alt_about` has no item list) — bypasses `FocusState` entirely, see
    /// `alt_common`'s module doc. Only one of these pages is ever active, so
    /// one shared instance is enough; reset on fresh entry to whichever
    /// page is next (see the `MenuState::Menu`-entry reset block below,
    /// mirrored for Settings/Games).
    alt_menu_anim: alt_common::AltMenuAnim,
    /// Shared glyph ink-coverage cache (rendering overhaul Phase 5) for
    /// every alt-UI page that draws text — see `alt_common::AltGlyphCache`'s
    /// doc comment. One instance for the whole renderer, same reasoning as
    /// `alt_menu_anim`: only one alt page is ever on screen at a time, and
    /// cached glyph shapes are valid regardless of which page drew them
    /// (the cache key is just `(font_id, char)`, not page-specific).
    glyph_cache: alt_common::AltGlyphCache,
    /// Rendering overhaul Phase 8: per-frame descriptor-lookup cache for
    /// `alt_settings_group`'s strip-render path — see
    /// `alt_settings_group::SgrpStripCache`'s own doc comment. Rebuilt
    /// once per strip-render frame ([`UiRenderer::prepare_strip_frame`]),
    /// read (not recomputed) by every strip call in that frame.
    sgrp_strip_cache: alt_settings_group::SgrpStripCache,
    menu_focus: FocusState<8>,
    settings_focus: FocusState<8>,
    games_focus: FocusState<14>,
    last_status: Option<u16>,
    buffer_page_kind: [Option<u16>; 2],
    focus_force: [bool; 2],
    settings_focus_force: [bool; 2],
    games_focus_force: [bool; 2],
    pending_calib_result: Option<CalibrationResult>,
    /// Per-buffer visual key of the last-rendered game frame — unchanged
    /// key means the frame is identical and render+transmit can be skipped.
    game_key: [u64; 2],
    /// Games-crate wrapper managing every game's session and rendering.
    games_host: GamesHost,
    last_game_strip_key: u64,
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
    /// Last blink-on/off state seen by the strip path, so we re-render
    /// only on the actual toggle (every 500ms) instead of every frame.
    strip_last_blink: bool,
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
    // Game pages use direct draw (no matrix-gui widgets); empty
    // PageRenderState kept for the back_page_ws match exhaustiveness.
    game_rs: PageRenderState<0>,
}

impl<const TASKS: usize, const CORES: usize> UiRenderer<TASKS, CORES> {
    pub fn new() -> Self {
        Self {
            menu_system: MenuSystem::new(),
            calib_wizard: None,
            alt_menu_anim: alt_common::AltMenuAnim::new(alt_nav_menu::ITEM_COUNT),
            glyph_cache: alt_common::AltGlyphCache::new(),
            sgrp_strip_cache: alt_settings_group::SgrpStripCache::new(),
            menu_focus: FocusState::new(),
            settings_focus: FocusState::new(),
            games_focus: FocusState::new(),
            last_status: None,
            buffer_page_kind: [None, None],
            focus_force: [false, false],
            settings_focus_force: [false, false],
            games_focus_force: [false, false],
            pending_calib_result: None,
            game_key: [u64::MAX, u64::MAX],
            games_host: GamesHost::new(),
            last_game_strip_key: u64::MAX,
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
            strip_last_blink: true,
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
            game_rs: PageRenderState::new(),
        }
    }

    /// Fed by the display task at startup: persisted high scores.
    /// Delegates to GamesHost for managed games.
    pub fn set_high_scores(&mut self, game: GameId, scores: HighScores) {
        self.games_host.set_high_scores(game, scores);
    }

    /// A finished game's result for the display task to merge and persist.
    pub fn take_pending_score(&mut self) -> Option<(GameId, ScoreEntry)> {
        self.games_host.take_pending_score()
    }

    /// Fed by the display task: sprint bests at startup and after merges.
    pub fn set_sprint_scores(&mut self, scores: SprintScores) {
        self.games_host.set_sprint_scores(scores);
    }

    /// A finished sprint for the display task to merge and persist.
    pub fn take_pending_sprint(&mut self) -> Option<SprintEntry> {
        self.games_host.take_pending_sprint()
    }

    /// Fed by the display task at startup: one game's persisted options/
    /// saves/progress, loaded from flash. Which game it belongs to is
    /// encoded in `data` itself — `supren-core` never needs to name it.
    pub fn load_game_data(&mut self, data: PendingGameData) {
        self.games_host.load_game_data(data);
    }

    /// Drains the next pending game-data write, if any. Call in a loop
    /// until `None` to flush all pending options/saves/progress to flash.
    pub fn take_next_pending_game_data(&mut self) -> Option<PendingGameData> {
        self.games_host.take_next_pending_game_data()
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
        // `alt_main_menu` may have just been toggled — force a repaint so
        // the current page switches between its widget-based and alt-UI
        // rendering on the spot rather than waiting for the next
        // navigation away and back.
        if matches!(
            self.menu_system.current_page,
            MenuState::Menu | MenuState::Settings | MenuState::Games | MenuState::About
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
            let changed = before
                != (
                    self.sgrp_edit_bytes,
                    self.sgrp_edit_cursor,
                    self.sgrp_edit_char_selected,
                    self.sgrp_editing,
                );
            if changed && self.settings_gs.alt_main_menu {
                self.buffer_page_kind = [None, None];
            }
            return changed;
        }

        // Self-contained games (managed by GamesHost) handle ALL their own
        // input — menu, options, play, pause, save/load, scores, initials.
        // The renderer only needs to know when they request Quit.
        if self.games_host.active_game_id().is_some() {
            let gc = to_game_controls(&controls, Instant::now().as_millis());
            let out = self.games_host.handle_input(&gc);
            if matches!(out.request, supren_games::host::HostRequest::Quit) {
                self.menu_system.goto_page(MenuState::Games);
            }
            return out.redraw;
        }

        // Calibration owns input entirely via `feed_raw_io` (raw GPIO/
        // MCP23017 samples, unmapped — see `calibration.rs`). `controls`
        // here is built from the *old*, currently-stored button mapping
        // (`RadioIO::update` runs every poll regardless of page), so
        // running it through `handle_ui_controls` would let a physical
        // button the old mapping happens to call `center`/`start` trigger
        // the global "open menu" shortcut mid-calibration — exiting the
        // wizard on an input it's specifically there to relearn. Bypass
        // entirely, same shape as the self-contained-games check above.
        // Calibration's own redraw is already driven independently
        // (`should_render`'s `continuous` set includes it), so no menu
        // action is needed here to keep it live.
        if matches!(prev_page, MenuState::Calibration) {
            return false;
        }

        let action = handle_ui_controls(&mut self.menu_system, controls);
        let acted = !matches!(action, MenuAction::None);

        match (prev_page, action) {
            (MenuState::Menu, MenuAction::FocusNext) if self.settings_gs.alt_main_menu => {
                self.alt_menu_anim.focus_next();
            }
            (MenuState::Menu, MenuAction::FocusPrev) if self.settings_gs.alt_main_menu => {
                self.alt_menu_anim.focus_prev();
            }
            (MenuState::Menu, MenuAction::FocusTrigger) if self.settings_gs.alt_main_menu => {
                let idx = self.alt_menu_anim.selected();
                if idx == alt_nav_menu::ITEM_COUNT - 1 {
                    self.menu_system.exit_menu();
                } else {
                    self.menu_system.goto_page(alt_nav_menu::DESTINATIONS[idx]);
                }
            }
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
            (MenuState::Settings, MenuAction::FocusNext) if self.settings_gs.alt_main_menu => {
                self.alt_menu_anim.focus_next();
            }
            (MenuState::Settings, MenuAction::FocusPrev) if self.settings_gs.alt_main_menu => {
                self.alt_menu_anim.focus_prev();
            }
            (MenuState::Settings, MenuAction::FocusTrigger) if self.settings_gs.alt_main_menu => {
                let idx = self.alt_menu_anim.selected();
                if idx == alt_settings::SWITCH_PROFILE_INDEX {
                    // Same setup as the `OpenProfileSelect` shortcut
                    // (hold-right on the widget-based page) below — this
                    // is a real, visible list item for it instead.
                    self.psel_return_page = MenuState::Settings;
                    self.psel_selected = self.active_profile_idx;
                    self.psel_scroll = self.active_profile_idx.saturating_sub(10);
                    self.update_psel_scroll();
                    self.psel_mark((0, DISPLAY_HEIGHT));
                    self.request_profile_names = true;
                    self.menu_system.goto_page(MenuState::ProfileSelect);
                } else {
                    let dest = alt_settings::DESTINATIONS[idx];
                    if let MenuState::SettingsGroup(g) = dest {
                        // Reset sub-page state on entry — mirrors the
                        // widget-based `MenuState::Settings` arm elsewhere
                        // in this function.
                        self.sgrp_selected = 0;
                        self.sgrp_scroll = 0;
                        self.sgrp_editing = false;
                        self.sgrp_category = None;
                        let total = alt_settings_group::item_count(self.descriptor_table, g, None);
                        self.alt_menu_anim = alt_common::AltMenuAnim::new(total);
                    }
                    self.menu_system.goto_page(dest);
                }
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
            (MenuState::Games, MenuAction::FocusNext) if self.settings_gs.alt_main_menu => {
                self.alt_menu_anim.focus_next();
            }
            (MenuState::Games, MenuAction::FocusPrev) if self.settings_gs.alt_main_menu => {
                self.alt_menu_anim.focus_prev();
            }
            (MenuState::Games, MenuAction::FocusTrigger) if self.settings_gs.alt_main_menu => {
                let idx = self.alt_menu_anim.selected();
                if idx == alt_games::ITEM_COUNT - 1 {
                    self.menu_system.goto_page(MenuState::Menu);
                } else {
                    self.games_host
                        .enter_game(alt_games::DESTINATIONS[idx], Instant::now().as_millis());
                    self.menu_system.goto_page(MenuState::GamePlay);
                    self.games_focus.clear_focus();
                }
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

            (MenuState::SettingsGroup(g), MenuAction::FocusNext)
                if self.settings_gs.alt_main_menu =>
            {
                if self.sgrp_editing {
                    if let Some(d) = self.sgrp_current_desc(g) {
                        settings_group::adjust(d, &mut self.sgrp_edit_bytes, 1);
                    }
                    self.buffer_page_kind = [None, None];
                } else {
                    self.alt_menu_anim.focus_next();
                    self.sgrp_selected = self.alt_menu_anim.selected();
                }
            }
            (MenuState::SettingsGroup(g), MenuAction::FocusPrev)
                if self.settings_gs.alt_main_menu =>
            {
                if self.sgrp_editing {
                    if let Some(d) = self.sgrp_current_desc(g) {
                        settings_group::adjust(d, &mut self.sgrp_edit_bytes, -1);
                    }
                    self.buffer_page_kind = [None, None];
                } else {
                    self.alt_menu_anim.focus_prev();
                    self.sgrp_selected = self.alt_menu_anim.selected();
                }
            }
            (MenuState::SettingsGroup(g), MenuAction::FocusTrigger)
                if self.settings_gs.alt_main_menu =>
            {
                if self.sgrp_editing {
                    self.pending_setting = Some((self.sgrp_edit_id, self.sgrp_edit_bytes));
                    self.sgrp_editing = false;
                    self.buffer_page_kind = [None, None];
                } else {
                    let total = alt_settings_group::item_count(
                        self.descriptor_table,
                        g,
                        self.sgrp_category,
                    );
                    let sel = self.alt_menu_anim.selected();
                    if sel == alt_settings_group::back_index(total) {
                        if self.sgrp_category.is_some() {
                            self.sgrp_category = None;
                            self.sgrp_selected = 0;
                            let new_total =
                                alt_settings_group::item_count(self.descriptor_table, g, None);
                            self.alt_menu_anim = alt_common::AltMenuAnim::new(new_total);
                        } else {
                            self.menu_system.goto_page(MenuState::Settings);
                        }
                    } else if self.sgrp_in_category_list(g) {
                        let cats = settings_group::categories(self.descriptor_table, g);
                        if let Some((cat, _)) = cats.get(sel) {
                            self.sgrp_category = Some(*cat);
                            self.sgrp_selected = 0;
                            let new_total = alt_settings_group::item_count(
                                self.descriptor_table,
                                g,
                                Some(*cat),
                            );
                            self.alt_menu_anim = alt_common::AltMenuAnim::new(new_total);
                        }
                    } else if settings_group::is_editable(g)
                        && let Some(d) = self.sgrp_current_desc(g)
                    {
                        let struct_bytes = self.struct_bytes_for_group(g);
                        let (bytes, _len) = settings_group::copy_field(d, struct_bytes);
                        self.sgrp_edit_bytes = bytes;
                        self.sgrp_edit_cursor = 0;
                        self.sgrp_edit_char_selected = false;
                        self.sgrp_edit_blink_anchor = Instant::now();
                        self.sgrp_edit_id = d.id;
                        self.sgrp_editing = true;
                        self.buffer_page_kind = [None, None];
                    }
                }
            }
            (MenuState::SettingsGroup(_), MenuAction::MenuBack)
                if self.settings_gs.alt_main_menu =>
            {
                if self.sgrp_editing {
                    self.sgrp_editing = false;
                    self.buffer_page_kind = [None, None];
                } else if self.sgrp_category.is_some() {
                    self.sgrp_category = None;
                    self.sgrp_selected = 0;
                    let g = match self.menu_system.current_page {
                        MenuState::SettingsGroup(g) => g,
                        _ => 0,
                    };
                    let new_total = alt_settings_group::item_count(self.descriptor_table, g, None);
                    self.alt_menu_anim = alt_common::AltMenuAnim::new(new_total);
                } else {
                    self.menu_system.goto_page(MenuState::Settings);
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

            (MenuState::ProfileSelect, MenuAction::FocusNext) if self.settings_gs.alt_main_menu => {
                self.alt_menu_anim.focus_next();
            }
            (MenuState::ProfileSelect, MenuAction::FocusPrev) if self.settings_gs.alt_main_menu => {
                self.alt_menu_anim.focus_prev();
            }
            (MenuState::ProfileSelect, MenuAction::FocusTrigger)
                if self.settings_gs.alt_main_menu =>
            {
                let idx = self.alt_menu_anim.selected();
                if idx == alt_profile_select::BACK_INDEX {
                    self.menu_system.goto_page(self.psel_return_page);
                } else {
                    self.pending_profile_change = Some(idx as u8);
                    self.menu_system.goto_page(MenuState::Settings);
                }
            }
            (MenuState::ProfileSelect, MenuAction::MenuBack) if self.settings_gs.alt_main_menu => {
                self.menu_system.goto_page(self.psel_return_page);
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
            self.alt_menu_anim = alt_common::AltMenuAnim::new(alt_nav_menu::ITEM_COUNT);
        }
        if matches!(self.menu_system.current_page, MenuState::Settings)
            && !matches!(prev_page, MenuState::Settings)
        {
            self.settings_focus.clear_focus();
            self.alt_menu_anim = alt_common::AltMenuAnim::new(alt_settings::ITEM_COUNT);
        }
        if matches!(self.menu_system.current_page, MenuState::Games)
            && !matches!(prev_page, MenuState::Games)
        {
            self.games_focus.clear_focus();
            self.alt_menu_anim = alt_common::AltMenuAnim::new(alt_games::ITEM_COUNT);
        }
        if matches!(self.menu_system.current_page, MenuState::ProfileSelect)
            && !matches!(prev_page, MenuState::ProfileSelect)
            && self.settings_gs.alt_main_menu
        {
            self.alt_menu_anim = alt_common::AltMenuAnim::new_at(
                alt_profile_select::ITEM_COUNT,
                self.active_profile_idx as usize,
            );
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

    pub fn feed_raw_io(&mut self, sample: u32, now_ms: u64) {
        if let Some(ref mut w) = self.calib_wizard {
            w.update(sample, now_ms);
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
                if matches!(
                    self.games_host.tick(now_ms),
                    supren_games::host::HostRequest::Quit
                ) {
                    self.menu_system.goto_page(MenuState::Games);
                }
            }
            // Keep the session alive while in the nav menu.
            MenuState::Menu => {}
            _ => {
                self.games_host.leave_game();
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
    /// Visual fingerprint of the running game.
    fn game_visual_key(&self) -> u64 {
        if self.games_host.active_game_id().is_some() {
            return self.games_host.visual_key(Instant::now().as_millis());
        }
        u64::MAX - 1
    }

    /// Passthrough, see `GamesHost::balmung_draw_timings`'s own doc
    /// comment.
    pub fn balmung_draw_timings(&self) -> Option<supren_games::balmung::game::DrawPhaseTimings> {
        self.games_host.balmung_draw_timings()
    }

    pub fn should_render(&self, back_is_a: bool) -> bool {
        let alt_menu_animating = matches!(
            self.menu_system.current_page,
            MenuState::Menu
                | MenuState::Settings
                | MenuState::Games
                | MenuState::ProfileSelect
                | MenuState::SettingsGroup(_)
        ) && self.settings_gs.alt_main_menu
            && self.alt_menu_anim.is_animating();
        let continuous = matches!(
            self.menu_system.current_page,
            MenuState::Startup { .. } | MenuState::MainMenu | MenuState::Calibration
        ) || self.sgrp_editing_text()
            || alt_menu_animating;
        let back_idx = usize::from(!back_is_a);
        let stale_buffer =
            self.buffer_page_kind[back_idx] != Some(self.menu_system.current_page.page_id());
        let game_dirty = matches!(self.menu_system.current_page, MenuState::GamePlay)
            && self.game_key[back_idx] != self.game_visual_key();
        continuous || stale_buffer || game_dirty
    }

    /// True for pages rendered into a single buffer rather than the two
    /// ping-ponged ones — currently the settings list, which uses hardware
    /// vertical scrolling and so treats the panel's GRAM (not a second MCU
    /// frame) as the persistent surface to scroll. Other pages keep the
    /// double-buffered render/transmit overlap. When true, `render` is always
    /// called with `back_is_a = true` (buffer index 0).
    pub fn wants_single_buffer(&self) -> bool {
        (matches!(self.menu_system.current_page, MenuState::SettingsGroup(_))
            && !self.settings_gs.alt_main_menu)
            || self.games_host.wants_single_buffer()
    }

    /// Whether the current page uses the panel's hardware vertical scroll
    /// (only the settings list does). Single-buffer alone does *not* imply
    /// this — games with incremental rendering are single-buffered
    /// but must not enable scrolling.
    pub fn wants_hw_scroll(&self) -> bool {
        matches!(self.menu_system.current_page, MenuState::SettingsGroup(_))
            && !self.settings_gs.alt_main_menu
    }

    /// Rendering overhaul's literal Phase 5 (Sections 5-6): whether the
    /// display task should use the real strip/DMA-window renderer instead
    /// of the whole-framebuffer ping-pong path this frame. All alt-UI pages
    /// are now wired through their own strip-mode entry points.
    ///
    /// Must gate on `alt_main_menu` the same way the normal `render`
    /// dispatch does — without this check, a user on the old widget UI
    /// would get the alt-UI's content instead of their own.
    pub fn wants_strip_render(&self) -> bool {
        matches!(
            self.menu_system.current_page,
            MenuState::Startup { .. } | MenuState::Calibration | MenuState::GamePlay
        ) || (self.settings_gs.alt_main_menu
            && matches!(
                self.menu_system.current_page,
                MenuState::Menu
                    | MenuState::Settings
                    | MenuState::Games
                    | MenuState::About
                    | MenuState::MainMenu
                    | MenuState::ProfileSelect
                    | MenuState::SettingsGroup(_)
            ))
    }

    /// Returns `true` when the current page is `About` — used by the
    /// display task's benchmark mode to force continuous strip rendering
    /// so the defmt log shows raw render+SPI throughput. Intentional,
    /// kept on purpose as a baseline measurement for a near-empty full
    /// screen update — do not remove until told to.
    pub fn is_about_page(&self) -> bool {
        matches!(self.menu_system.current_page, MenuState::About)
    }

    /// Rendering overhaul Phase 8: per-strip-render-frame preparation —
    /// call once, before the display task's per-strip loop starts (i.e.
    /// before the first [`UiRenderer::render_strip_window`] call for this
    /// frame), never once per strip. Currently only `SettingsGroup`
    /// needs this (rebuilds `sgrp_strip_cache` — see
    /// `alt_settings_group::SgrpStripCache`'s own doc comment for why);
    /// every other page is a no-op here.
    pub fn prepare_strip_frame(&mut self) {
        match self.menu_system.current_page {
            MenuState::SettingsGroup(g) => {
                let total =
                    alt_settings_group::item_count(self.descriptor_table, g, self.sgrp_category);
                alt_settings_group::rebuild_strip_cache(
                    &mut self.sgrp_strip_cache,
                    self.descriptor_table,
                    g,
                    self.sgrp_category,
                    total,
                );
            }
            MenuState::GamePlay => {
                self.games_host.prepare_draw();
            }
            _ => {}
        }
    }

    /// Renders one strip/DMA window of the current alt-UI page — dispatches
    /// to each page's own `render_strip` based on `current_page`. Only
    /// meaningful while [`UiRenderer::wants_strip_render`] is true; the
    /// caller (the display task) is expected to check that first. Callers
    /// must call [`UiRenderer::prepare_strip_frame`] once before the
    /// first call for a given frame.
    pub fn render_strip_window<D: RawPixelBytes>(
        &mut self,
        display: &mut D,
        window_y0: i32,
        window_height: i32,
        cpu_stats: &CpuStats<TASKS, CORES>,
    ) {
        match self.menu_system.current_page {
            MenuState::Startup { .. } => {
                startup::render_strip(
                    display,
                    Instant::now().as_micros(),
                    self.startup_instant.as_micros(),
                    self.settings_gs.animation_time_ms,
                    supren_canvas_color(),
                    window_y0,
                    window_height,
                );
            }
            MenuState::Calibration => {
                page_cal::render_strip(
                    display,
                    self.calib_wizard.as_ref(),
                    supren_canvas_color(),
                    window_y0,
                    window_height,
                );
            }
            MenuState::GamePlay => {
                let w = display.width_px();
                let h = window_height as usize;
                let handled = self.games_host.draw_strip(
                    display.as_mut_rgb565_bytes(),
                    w,
                    h,
                    window_y0,
                    DISPLAY_WIDTH,
                    DISPLAY_HEIGHT,
                    0,
                );
                if !handled {
                    self.games_host.draw_raw_strip(
                        display.as_mut_rgb565_bytes(),
                        w,
                        h,
                        window_y0,
                        DISPLAY_WIDTH,
                        DISPLAY_HEIGHT,
                        0,
                    );
                }
            }
            MenuState::Menu => {
                let selected = self.alt_menu_anim.selected();
                let (position, bounce) = self.alt_menu_anim.positions_scaled();
                alt_nav_menu::render_strip(
                    display,
                    &mut self.glyph_cache,
                    position,
                    bounce,
                    selected,
                    window_y0,
                    window_height,
                );
            }
            MenuState::Settings => {
                let selected = self.alt_menu_anim.selected();
                let (position, bounce) = self.alt_menu_anim.positions_scaled();
                let active_name = self.settings_profile.name_str();
                alt_settings::render_strip(
                    display,
                    &mut self.glyph_cache,
                    position,
                    bounce,
                    selected,
                    self.active_profile_idx,
                    active_name,
                    window_y0,
                    window_height,
                );
            }
            MenuState::Games => {
                let selected = self.alt_menu_anim.selected();
                let (position, bounce) = self.alt_menu_anim.positions_scaled();
                alt_games::render_strip(
                    display,
                    &mut self.glyph_cache,
                    position,
                    bounce,
                    selected,
                    window_y0,
                    window_height,
                );
            }
            MenuState::About => {
                alt_about::render_strip(display, &mut self.glyph_cache, window_y0, window_height);
            }
            MenuState::MainMenu => {
                alt_main_menu::render_strip::<_, TASKS, CORES>(
                    display,
                    &mut self.glyph_cache,
                    cpu_stats,
                    window_y0,
                    window_height,
                );
            }
            MenuState::ProfileSelect => {
                let selected = self.alt_menu_anim.selected();
                let (position, bounce) = self.alt_menu_anim.positions_scaled();
                let active_name = self.settings_profile.name_str();
                alt_profile_select::render_strip(
                    display,
                    &mut self.glyph_cache,
                    position,
                    bounce,
                    selected,
                    self.active_profile_idx,
                    active_name,
                    &self.profile_names,
                    window_y0,
                    window_height,
                );
            }
            MenuState::SettingsGroup(g) => {
                let selected = self.alt_menu_anim.selected();
                let (position, bounce) = self.alt_menu_anim.positions_scaled();
                let total =
                    alt_settings_group::item_count(self.descriptor_table, g, self.sgrp_category);
                let cursor_blink_on = self.sgrp_edit_char_selected
                    || (self.sgrp_edit_blink_anchor.elapsed().as_millis() / 500).is_multiple_of(2);
                alt_settings_group::render_strip(
                    display,
                    &mut self.glyph_cache,
                    &self.sgrp_strip_cache,
                    g,
                    self.sgrp_category,
                    self.descriptor_table,
                    &self.settings_gs,
                    &self.settings_profile,
                    &self.hw_bytes[..self.hw_bytes_len],
                    position,
                    bounce,
                    selected,
                    total,
                    self.sgrp_editing,
                    &self.sgrp_edit_bytes,
                    self.sgrp_edit_cursor,
                    cursor_blink_on,
                    window_y0,
                    window_height,
                );
            }
        }
    }

    /// Strip-mode variant of [`should_render`]: returns true only for
    /// animation or stale buffer — **not** for `continuous` pages.
    /// Continuous pages (MainMenu = CPU-stats, SettingsGroup = cursor
    /// blink) are handled by explicit triggers the display task passes
    /// alongside this (`cpu_stats_updated`, `strip_blink_changed`).
    /// This avoids rendering all 20 strips at 60 Hz when data only
    /// changes at 1 Hz or 2 Hz.
    pub fn should_render_strip(&mut self) -> bool {
        // Startup is always continuous (animating quetzal).
        // Calibration is continuous (wizard state changes each step).
        if matches!(
            self.menu_system.current_page,
            MenuState::Startup { .. } | MenuState::Calibration
        ) {
            return true;
        }
        // GamePlay: render when visible state changes. Unlike the mutation
        // stamp, this includes time-driven visuals such as Tetris line-clear
        // blinking and clocks.
        if matches!(self.menu_system.current_page, MenuState::GamePlay) {
            let key = self.game_visual_key();
            if key != self.last_game_strip_key {
                self.last_game_strip_key = key;
                return true;
            }
            return false;
        }
        let animating = matches!(
            self.menu_system.current_page,
            MenuState::Menu
                | MenuState::Settings
                | MenuState::Games
                | MenuState::ProfileSelect
                | MenuState::SettingsGroup(_)
        ) && self.alt_menu_anim.is_animating();
        if animating {
            return true;
        }
        let page_id = self.menu_system.current_page.page_id();
        self.buffer_page_kind[0] != Some(page_id) || self.buffer_page_kind[1] != Some(page_id)
    }

    /// Returns true exactly once per cursor-blink toggle (every 500ms)
    /// while editing a text setting. The display task calls this each
    /// frame and ORs the result into its strip-render condition, so the
    /// cursor blink still works without continuous 60-Hz re-rendering.
    pub fn strip_blink_changed(&mut self) -> bool {
        if !self.sgrp_editing {
            return false;
        }
        let blink_on = self.sgrp_edit_char_selected
            || (self.sgrp_edit_blink_anchor.elapsed().as_millis() / 500).is_multiple_of(2);
        let changed = blink_on != self.strip_last_blink;
        self.strip_last_blink = blink_on;
        changed
    }

    /// Returns the Y-pixel range `(y0, y1)` that is dirty this frame.
    /// The display task uses this to skip strips outside this range,
    /// matching the framebuffer path's partial-update efficiency.
    ///
    /// On a page transition (first frame), returns `(0, DISPLAY_HEIGHT)`
    /// so every strip gets painted.  On static pages (About) after the
    /// first frame, the range is tight (just the title band) — and since
    /// `should_render_strip` already returns false for non-animating
    /// pages, the strip loop is skipped entirely.
    ///
    /// For animating pages the range covers the title plus all items
    /// whose Y falls within one `ROW_HEIGHT` of the screen edges
    /// (same logic as the framebuffer path's `occupied_band`).
    pub fn strip_dirty_regions(&mut self) -> [Option<(i32, i32)>; 3] {
        use crate::ui::display::DISPLAY_HEIGHT;
        use crate::ui::pages::alt_common::{TITLE_MARGIN, TITLE_Y};

        // First frame on this page → full screen.
        let page_id = self.menu_system.current_page.page_id();
        if self.buffer_page_kind[0] != Some(page_id) {
            return [Some((0, DISPLAY_HEIGHT)), None, None];
        }

        // Title band is always included (it can be overwritten by items
        // scrolling past it, so it must be repainted every frame).
        let title_y0 = (TITLE_Y - TITLE_MARGIN).max(0);
        let title_y1 = (TITLE_Y + TITLE_MARGIN).min(DISPLAY_HEIGHT);

        let rows = match self.menu_system.current_page {
            MenuState::Startup { .. } | MenuState::Calibration => (0, DISPLAY_HEIGHT),
            MenuState::GamePlay => {
                if let Some(regions) = self.games_host.dirty_regions(DISPLAY_HEIGHT) {
                    return regions;
                }
                self.games_host
                    .content_rows(crate::ui::display::DISPLAY_WIDTH, DISPLAY_HEIGHT)
                    .unwrap_or((0, DISPLAY_HEIGHT))
            }
            MenuState::About => (title_y0, title_y1),
            MenuState::MainMenu => (0, DISPLAY_HEIGHT),
            MenuState::Menu | MenuState::Settings | MenuState::Games | MenuState::ProfileSelect => {
                let selected = self.alt_menu_anim.selected();
                let (pos, bounce) = self.alt_menu_anim.positions_scaled();
                let item_count = self.alt_menu_anim.item_count();
                let (item_y0, item_y1) =
                    alt_common::occupied_band(item_count, selected, pos, bounce);
                (item_y0.min(title_y0), item_y1.max(title_y1))
            }
            MenuState::SettingsGroup(_) => {
                // Settings group uses the full screen during animation
                // (items can span the whole display).
                (0, DISPLAY_HEIGHT)
            }
        };
        [Some(rows), None, None]
    }

    /// Called by the display task after a full strip render completes.
    /// Marks both `buffer_page_kind` entries so `should_render` returns
    /// false on the next frame if nothing changed — without this, the
    /// strip path re-renders all 20 strips every frame because
    /// `stale_buffer` is always true (the framebuffer `render()` path
    /// that normally sets `buffer_page_kind` is never called).
    pub fn mark_strip_rendered(&mut self) {
        let page_id = self.menu_system.current_page.page_id();
        self.buffer_page_kind[0] = Some(page_id);
        self.buffer_page_kind[1] = Some(page_id);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render<D: DrawTarget<Color = Rgb565> + RawPixelBytes>(
        &mut self,
        fbuf: &mut D,
        back_is_a: bool,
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

        // Direct-draw, like `Startup` above — bypasses the `Ui`/widget
        // machinery entirely (background image + hand-placed text, no
        // `Button`/`Label`), so it never reaches the `back_page_ws`/`Ui`
        // block below. See `alt_common`'s module doc.
        if self.settings_gs.alt_main_menu
            && matches!(
                current_page,
                MenuState::Menu
                    | MenuState::Settings
                    | MenuState::Games
                    | MenuState::About
                    | MenuState::MainMenu
                    | MenuState::ProfileSelect
                    | MenuState::SettingsGroup(_)
            )
        {
            let page_id = current_page.page_id();
            // First time *this* ping-ponged buffer shows the page (it may
            // still hold whatever page was drawn into it before) needs a
            // full repaint; every other animating frame only touches the
            // rows the items actually occupy — see
            // `alt_common::render_list`'s doc comment for why that
            // distinction matters here.
            let force_full = self.buffer_page_kind[back_idx] != Some(page_id);
            let dirty = match current_page {
                MenuState::Menu => {
                    let selected = self.alt_menu_anim.selected();
                    let (position, bounce) = self.alt_menu_anim.positions_scaled();
                    alt_nav_menu::render(
                        fbuf,
                        &mut self.glyph_cache,
                        position,
                        bounce,
                        selected,
                        force_full,
                    )
                }
                MenuState::Settings => {
                    let selected = self.alt_menu_anim.selected();
                    let (position, bounce) = self.alt_menu_anim.positions_scaled();
                    let active_name = self.settings_profile.name_str();
                    alt_settings::render(
                        fbuf,
                        &mut self.glyph_cache,
                        position,
                        bounce,
                        selected,
                        self.active_profile_idx,
                        active_name,
                        force_full,
                    )
                }
                MenuState::Games => {
                    let selected = self.alt_menu_anim.selected();
                    let (position, bounce) = self.alt_menu_anim.positions_scaled();
                    alt_games::render(
                        fbuf,
                        &mut self.glyph_cache,
                        position,
                        bounce,
                        selected,
                        force_full,
                    )
                }
                MenuState::About => alt_about::render(fbuf, &mut self.glyph_cache),
                MenuState::MainMenu => {
                    if force_full || cpu_stats_updated {
                        alt_main_menu::render::<_, TASKS, CORES>(
                            fbuf,
                            &mut self.glyph_cache,
                            cpu_stats,
                            force_full,
                        )
                    } else {
                        (0, 0)
                    }
                }
                MenuState::ProfileSelect => {
                    let selected = self.alt_menu_anim.selected();
                    let (position, bounce) = self.alt_menu_anim.positions_scaled();
                    let active_name = self.settings_profile.name_str();
                    alt_profile_select::render(
                        fbuf,
                        &mut self.glyph_cache,
                        position,
                        bounce,
                        selected,
                        self.active_profile_idx,
                        active_name,
                        &self.profile_names,
                        force_full,
                    )
                }
                MenuState::SettingsGroup(g) => {
                    let selected = self.alt_menu_anim.selected();
                    let (position, bounce) = self.alt_menu_anim.positions_scaled();
                    let total = alt_settings_group::item_count(
                        self.descriptor_table,
                        g,
                        self.sgrp_category,
                    );
                    let cursor_blink_on = self.sgrp_edit_char_selected
                        || (self.sgrp_edit_blink_anchor.elapsed().as_millis() / 500)
                            .is_multiple_of(2);
                    alt_settings_group::render(
                        fbuf,
                        &mut self.glyph_cache,
                        g,
                        self.sgrp_category,
                        self.descriptor_table,
                        &self.settings_gs,
                        &self.settings_profile,
                        &self.hw_bytes[..self.hw_bytes_len],
                        position,
                        bounce,
                        selected,
                        total,
                        self.sgrp_editing,
                        &self.sgrp_edit_bytes,
                        self.sgrp_edit_cursor,
                        cursor_blink_on,
                        force_full,
                    )
                }
                _ => unreachable!(),
            };
            self.buffer_page_kind[back_idx] = Some(page_id);
            return Some(dirty);
        }

        let page_id = current_page.page_id();
        let needs_full_repaint = self.buffer_page_kind[back_idx] != Some(page_id);

        let status_changed = if let MenuState::MainMenu = current_page {
            let new_status = self.settings_gs.target_fps;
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
            MenuState::GamePlay => self.game_rs.back(back_is_a),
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
                        back_page_ws.force_redraw(main_menu::RegionId::Status);
                        extend_dirty_rows(&mut dirty_rows, main_menu::STATUS.rectangle());
                    }
                }
                MenuState::Calibration => {
                    back_page_ws.force_redraw(page_cal::RegionId::Body);
                    extend_dirty_rows(&mut dirty_rows, page_cal::BODY.rectangle());
                }
                // Dirty-row band is resolved where the actual draw happens,
                // below: a fixed full frame for `GamesHost::draw`-handled
                // games (see `game_rendered`), or the exact changed band
                // `GamesHost::draw_raw` reports for the rest.
                MenuState::GamePlay => {}
                MenuState::Games if self.games_focus_force[back_idx] => {
                    self.games_focus_force[back_idx] = false;
                    dirty_rows = Some((0, DISPLAY_HEIGHT));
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

        // -- Game-specific pages: render directly to fbuf (no Ui wrapper). --
        // These functions accept DrawTarget directly (Phase 14 matrix-gui removal).
        let game_rendered = match current_page {
            MenuState::GamePlay => {
                // Record what this buffer now shows, for render gating.
                self.game_key[back_idx] = self.game_visual_key();
                // `draw` handles the games it knows how to draw through
                // `DrawTarget` and reports back whether it did; `false`
                // means the active game (if any) draws raw bytes instead —
                // see the raw-draw pass below, which `GamesHost` resolves
                // entirely on its own (this function never asks which game
                // is active).
                let handled = self.games_host.draw(fbuf, needs_full_repaint, back_idx);
                if handled && !needs_full_repaint {
                    dirty_rows = Some((0, DISPLAY_HEIGHT));
                }
                handled
            }
            _ => false,
        };

        // -- Non-game pages + Celeste/Arduventure borders: Ui wrapper. --
        if !game_rendered {
            let mut ui = Ui::new_fullscreen(fbuf, &back_page_ws, style);
            match current_page {
                MenuState::MainMenu => {
                    main_menu::render::<_, TASKS, CORES>(
                        &mut ui,
                        SYSTEM_TELEMETRY.frame_count(),
                        self.settings_gs.target_fps,
                        cpu_stats,
                    );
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
                            self.games_host.enter_game(game, Instant::now().as_millis());
                            self.menu_system.goto_page(MenuState::GamePlay);
                        } else {
                            self.menu_system.goto_page(MenuState::Menu);
                        }
                        self.games_focus.clear_focus();
                    }
                }
                MenuState::Startup { .. } => unreachable!(),
                // Game-specific pages already handled above.
                _ => {}
            }
        }

        // Games `draw` doesn't handle (raw-framebuffer games) draw straight
        // into `fbuf`'s raw bytes rather than through `ui` — `ui`'s
        // exclusive borrow of `fbuf` has just ended (the block above), so
        // this is free to reborrow it. Which game (if any) that is, its
        // viewport geometry, and its static borders are entirely
        // `GamesHost::draw_raw`'s problem — this function only resolves
        // this display's own resolution and hands over raw bytes + stride.
        if !game_rendered && matches!(current_page, MenuState::GamePlay) {
            let stride_px = fbuf.width_px();
            let band = self.games_host.draw_raw(
                fbuf.as_mut_rgb565_bytes(),
                stride_px,
                DISPLAY_WIDTH,
                DISPLAY_HEIGHT,
                needs_full_repaint,
                back_idx,
            );
            if let Some(band) = band {
                union_band(&mut dirty_rows, band);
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

impl<const TASKS: usize, const CORES: usize> Default for UiRenderer<TASKS, CORES> {
    fn default() -> Self {
        Self::new()
    }
}
