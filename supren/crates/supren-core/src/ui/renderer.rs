/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_time::Instant;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::primitives::Rectangle;
use matrix_gui::prelude::*;
use supren_protocol::entity::{DataType, SettingDescriptor};
use task_runtime::cpu_monitor::CpuStats;

use crate::EncoderAction;
use crate::io::{ButtonAction, UIControls};
use crate::settings::{GlobalSettings, Profile, all_setting_descriptors};
use crate::ui::calibration::{CalibrationResult, CalibrationWizard};
use crate::ui::display::{DISPLAY_HEIGHT, DisplayData};
use crate::ui::menu::{MenuAction, MenuState, MenuSystem, handle_ui_controls};
use crate::ui::pages::{
    about, calibration as page_cal, main_menu, nav_menu, profile_select, settings, settings_group,
    startup,
};

fn extend_dirty_rows(dirty: &mut Option<(i32, i32)>, rect: Rectangle) {
    let y0 = rect.top_left.y;
    let y1 = y0 + rect.size.height as i32;
    *dirty = Some(match *dirty {
        Some((lo, hi)) => (lo.min(y0), hi.max(y1)),
        None => (y0, y1),
    });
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

pub struct UiRenderer<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize> {
    menu_system: MenuSystem,
    calib_wizard: Option<CalibrationWizard>,
    menu_focus: FocusState<8>,
    settings_focus: FocusState<8>,
    last_status: Option<(u16, ButtonAction)>,
    buffer_page_kind: [Option<u16>; 2],
    focus_force: [bool; 2],
    settings_focus_force: [bool; 2],
    pending_calib_result: Option<CalibrationResult>,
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
    /// `Some(category)` while drilled into a category of a bucketed group
    /// (see `settings_group::use_categories`); `None` while browsing the
    /// category list (or the flat list, for groups that aren't bucketed).
    sgrp_category: Option<&'static str>,
    pending_setting: Option<(u16, [u8; settings_group::EDIT_BYTES_LEN])>,

    // ProfileSelect state
    psel_selected: u8,
    psel_scroll: u8,
    psel_focus_force: [bool; 2],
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
            last_status: None,
            buffer_page_kind: [None, None],
            focus_force: [false, false],
            settings_focus_force: [false, false],
            pending_calib_result: None,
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
            sgrp_category: None,
            pending_setting: None,

            psel_selected: 0,
            psel_scroll: 0,
            psel_focus_force: [false, false],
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
            self.psel_focus_force = [true, true];
        }
    }

    pub fn handle_input(&mut self, controls: UIControls) {
        let prev_page = self.menu_system.current_page;

        // Text-edit mode handles raw controls directly (including center
        // tap/hold), bypassing `handle_ui_controls` entirely — otherwise a
        // held center button would trigger the global "open menu" shortcut
        // instead of saving the field.
        if let MenuState::SettingsGroup(g) = prev_page
            && self.sgrp_editing
            && self.sgrp_field_is_text(g)
        {
            self.handle_text_edit_input(g, controls);
            return;
        }

        let action = handle_ui_controls(&mut self.menu_system, controls);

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

            (MenuState::SettingsGroup(g), MenuAction::FocusNext) => {
                if self.sgrp_editing {
                    if let Some(d) = self.sgrp_current_desc(g) {
                        settings_group::adjust(d, &mut self.sgrp_edit_bytes, 1);
                    }
                    self.sgrp_focus_force = [true, true];
                } else if self.sgrp_in_category_list(g) {
                    let total = settings_group::categories(self.descriptor_table, g).len();
                    if total > 0 {
                        self.sgrp_selected = (self.sgrp_selected + 1) % total;
                        self.update_sgrp_scroll(total);
                        self.sgrp_focus_force = [true, true];
                    }
                } else {
                    let total = self.sgrp_current_total(g);
                    if total > 0 {
                        self.sgrp_selected = (self.sgrp_selected + 1) % total;
                        self.update_sgrp_scroll(total);
                        self.sgrp_focus_force = [true, true];
                    }
                }
            }
            (MenuState::SettingsGroup(g), MenuAction::FocusPrev) => {
                if self.sgrp_editing {
                    if let Some(d) = self.sgrp_current_desc(g) {
                        settings_group::adjust(d, &mut self.sgrp_edit_bytes, -1);
                    }
                    self.sgrp_focus_force = [true, true];
                } else if self.sgrp_in_category_list(g) {
                    let total = settings_group::categories(self.descriptor_table, g).len();
                    if total > 0 {
                        self.sgrp_selected = if self.sgrp_selected == 0 {
                            total - 1
                        } else {
                            self.sgrp_selected - 1
                        };
                        self.update_sgrp_scroll(total);
                        self.sgrp_focus_force = [true, true];
                    }
                } else {
                    let total = self.sgrp_current_total(g);
                    if total > 0 {
                        self.sgrp_selected = if self.sgrp_selected == 0 {
                            total - 1
                        } else {
                            self.sgrp_selected - 1
                        };
                        self.update_sgrp_scroll(total);
                        self.sgrp_focus_force = [true, true];
                    }
                }
            }
            (MenuState::SettingsGroup(g), MenuAction::FocusTrigger) => {
                if self.sgrp_editing {
                    self.pending_setting = Some((self.sgrp_edit_id, self.sgrp_edit_bytes));
                    self.sgrp_editing = false;
                    self.sgrp_focus_force = [true, true];
                } else if self.sgrp_in_category_list(g) {
                    let cats = settings_group::categories(self.descriptor_table, g);
                    if let Some((cat, _)) = cats.get(self.sgrp_selected) {
                        self.sgrp_category = Some(*cat);
                        self.sgrp_selected = 0;
                        self.sgrp_scroll = 0;
                        self.sgrp_focus_force = [true, true];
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
                        self.sgrp_focus_force = [true, true];
                    }
                }
            }
            (MenuState::SettingsGroup(_), MenuAction::MenuBack) => {
                if self.sgrp_editing {
                    self.sgrp_editing = false;
                    self.sgrp_focus_force = [true, true];
                } else if self.sgrp_category.is_some() {
                    self.sgrp_category = None;
                    self.sgrp_selected = 0;
                    self.sgrp_scroll = 0;
                    self.sgrp_focus_force = [true, true];
                } else {
                    self.menu_system.goto_page(MenuState::Settings);
                }
            }

            (MenuState::ProfileSelect, MenuAction::FocusNext) => {
                let total = crate::settings::NUM_PROFILES;
                self.psel_selected = ((self.psel_selected as usize + 1) % total) as u8;
                self.update_psel_scroll();
                self.psel_focus_force = [true, true];
            }
            (MenuState::ProfileSelect, MenuAction::FocusPrev) => {
                let total = crate::settings::NUM_PROFILES;
                self.psel_selected = if self.psel_selected == 0 {
                    (total - 1) as u8
                } else {
                    self.psel_selected - 1
                };
                self.update_psel_scroll();
                self.psel_focus_force = [true, true];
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
                self.psel_focus_force = [true, true];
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
    /// center toggles the cursor between blinking (not selected) and solid
    /// (selected). Once selected, up/down and the encoder cycle the
    /// character under the cursor — they're no-ops until then. Holding
    /// either center or left exits — center saves, left discards.
    fn handle_text_edit_input(&mut self, g: u8, controls: UIControls) {
        // Hold "left" (back) to discard the edit entirely, regardless of
        // cursor position — mirrors the Held=open-menu convention used
        // elsewhere, and avoids having to walk the cursor back to column 0
        // just to cancel.
        if matches!(
            controls.left,
            ButtonAction::Held | ButtonAction::HeldRepeating
        ) {
            self.sgrp_editing = false;
            self.sgrp_focus_force = [true, true];
            return;
        }

        // Hold center to save and exit.
        if matches!(
            controls.center,
            ButtonAction::Held | ButtonAction::HeldRepeating
        ) {
            self.pending_setting = Some((self.sgrp_edit_id, self.sgrp_edit_bytes));
            self.sgrp_editing = false;
            self.sgrp_focus_force = [true, true];
            return;
        }

        // Tap center to toggle the cursor between blinking and selected
        // (solid).
        if controls.center == ButtonAction::Pressed {
            self.sgrp_edit_char_selected = !self.sgrp_edit_char_selected;
            self.sgrp_edit_blink_anchor = Instant::now();
            self.sgrp_focus_force = [true, true];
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
                self.sgrp_focus_force = [true, true];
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
                self.sgrp_focus_force = [true, true];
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
            self.sgrp_focus_force = [true, true];
        } else if cursor_left {
            self.sgrp_edit_cursor = if self.sgrp_edit_cursor == 0 {
                max_len - 1
            } else {
                self.sgrp_edit_cursor - 1
            };
            self.sgrp_edit_blink_anchor = Instant::now();
            self.sgrp_focus_force = [true, true];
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

    pub fn feed_raw_io(&mut self, sample: u32) {
        if let Some(ref mut w) = self.calib_wizard {
            w.update(sample);
        }
    }

    pub fn update(&mut self, startup_time_ms: u64) {
        self.menu_system.transition(startup_time_ms);

        match self.menu_system.current_page {
            MenuState::Calibration => {
                if self.calib_wizard.is_none() {
                    self.calib_wizard = Some(CalibrationWizard::new());
                }
            }
            _ => {
                self.calib_wizard = None;
            }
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
    pub fn should_render(&self, back_is_a: bool) -> bool {
        let continuous = matches!(
            self.menu_system.current_page,
            MenuState::Startup { .. } | MenuState::MainMenu | MenuState::Calibration
        ) || self.sgrp_editing_text();
        let back_idx = usize::from(!back_is_a);
        let stale_buffer =
            self.buffer_page_kind[back_idx] != Some(self.menu_system.current_page.page_id());
        continuous || stale_buffer
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render<D: DrawTarget<Color = Rgb565>>(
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
            MenuState::Startup { .. } => unreachable!(),
        };

        let mut dirty_rows: Option<(i32, i32)> = None;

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
                MenuState::Menu if self.focus_force[back_idx] => {
                    self.focus_force[back_idx] = false;
                    dirty_rows = Some((0, DISPLAY_HEIGHT));
                }
                MenuState::Settings if self.settings_focus_force[back_idx] => {
                    self.settings_focus_force[back_idx] = false;
                    dirty_rows = Some((0, DISPLAY_HEIGHT));
                }
                MenuState::SettingsGroup(_) if self.sgrp_focus_force[back_idx] => {
                    self.sgrp_focus_force[back_idx] = false;
                    back_page_ws.force_redraw_all();
                    dirty_rows = Some((0, DISPLAY_HEIGHT));
                }
                MenuState::SettingsGroup(_) if self.sgrp_editing_text() => {
                    // Blinking cursor: redraw the list every tick so the
                    // cursor block can toggle on/off.
                    back_page_ws.force_redraw(settings_group::RegionId::List);
                    extend_dirty_rows(&mut dirty_rows, settings_group::LIST.rectangle());
                }
                MenuState::ProfileSelect if self.psel_focus_force[back_idx] => {
                    self.psel_focus_force[back_idx] = false;
                    back_page_ws.force_redraw_all();
                    dirty_rows = Some((0, DISPLAY_HEIGHT));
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
                    );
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
                MenuState::Startup { .. } => unreachable!(),
            }
        }

        self.buffer_page_kind[back_idx] = Some(page_id);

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
