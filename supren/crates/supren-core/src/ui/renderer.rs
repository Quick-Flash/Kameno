/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_time::Instant;
use supren_no_panic::no_panic;
use supren_protocol::entity::{DataType, SettingDescriptor};
use supren_protocol::file_ops::{FILE_LIST_PAGE_MAX, FILE_NAME_MAX_LEN};

pub use super::session::ScreenSession;
use crate::EncoderAction;
use crate::cpu_stats::CpuStats;
use crate::crsf::{LinkState, TxFrame};
use crate::elrs_menu::{ElrsMenu, MenuPage};
use crate::io::{Active, ButtonAction, InputConfig, UIControls};
use crate::playback::{NowPlaying, PlaybackCommand, PlaybackStatus};
use crate::settings::{
    CHANNEL_SETTING_NAMES, ChannelSource, GLOBAL_SETTINGS_BACKLIGHT_SETTING_ID,
    GLOBAL_SETTINGS_VOLUME_SETTING_ID, GlobalSettings, PROFILES_ENTITY_GROUP, Profile,
    all_setting_descriptors,
};
use crate::time::InstantExt as _;
use crate::ui::ListFolder;
use crate::ui::calibration::{CalibrationResult, CalibrationWizard};
use crate::ui::display::{DISPLAY_HEIGHT, DISPLAY_WIDTH, RawPixelBytes, supren_canvas_color};
use crate::ui::menu::{MenuAction, MenuState, MenuSystem, handle_ui_controls};
pub use crate::ui::pages::common::GlyphCache;
use crate::ui::pages::{
    about, calibration as page_cal, channels, common, elrs, games, hid_outputs, main_menu, music,
    nav_menu, profile_select, raw_inputs, roms, settings, settings_group, settings_group_data,
    startup, stick_inputs, widgets,
};
use crate::ui::text;
use supren_games::GameDataStore;
use supren_games::GameId;
use supren_games::gameboy::store::{RomFolder, request_rom};
use supren_games::input::GameControls;
use supren_games::ui::emu_menu::Levels;

/// A one-byte setting write for the display task.
#[no_panic]
fn setting_bytes(id: u16, value: u8) -> (u16, [u8; settings_group_data::EDIT_BYTES_LEN]) {
    let mut bytes = [0; settings_group_data::EDIT_BYTES_LEN];
    bytes[0] = value;
    (id, bytes)
}

/// Convert framework UIControls into the games crate's GameControls.
#[no_panic]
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

/// A pending game-data write for the display task to persist to flash —
/// plain per-game data, defined in `games` alongside `GamesHost`.
pub use supren_games::host::PendingGameData;

enum TextEditOutcome {
    Idle,
    Changed,
    Cancelled,
    Committed((u16, [u8; settings_group_data::EDIT_BYTES_LEN])),
}

struct SgrpState {
    /// Per-frame descriptor-lookup cache for `settings_group`'s
    /// strip-render path — see `settings_group::SgrpStripCache`'s own doc
    /// comment. Rebuilt once per strip-render frame
    /// ([`UiRenderer::prepare_strip_frame`]), read (not recomputed) by
    /// every strip call in that frame.
    strip_cache: settings_group::SgrpStripCache,
    selected: usize,
    editing: bool,
    edit_bytes: [u8; settings_group_data::EDIT_BYTES_LEN],
    edit_cursor: usize,
    /// Toggled by a tap of center: while false the cursor blinks (not yet
    /// selected); while true it's shown solid (selected).
    edit_char_selected: bool,
    /// Reset whenever the cursor moves or selection is toggled, so the
    /// blink phase always starts "visible" rather than picking up
    /// mid-cycle.
    edit_blink_anchor: Instant,
    edit_id: u16,
    /// `Some(category)` while drilled into a category of a bucketed group
    /// (see `settings_group_data::use_categories`); `None` while browsing
    /// the category list (or the flat list, for groups that aren't bucketed).
    category: Option<&'static str>,
}

/// Converts a millihertz frame rate into an exact sequence of microsecond
/// intervals. Remainder accumulation distributes fractional microseconds
/// across frames without long-term drift.
pub struct FrameCadence {
    rate_millihz: core::num::NonZeroU32,
    remainder: u64,
}

impl FrameCadence {
    #[no_panic]
    pub fn new(rate_millihz: u32) -> Self {
        Self {
            rate_millihz: core::num::NonZeroU32::new(rate_millihz)
                .unwrap_or(core::num::NonZeroU32::MIN),
            remainder: 0,
        }
    }

    #[no_panic]
    pub fn rate_millihz(&self) -> u32 {
        self.rate_millihz.get()
    }

    #[no_panic]
    pub fn set_rate_millihz(&mut self, rate_millihz: u32) {
        let rate_millihz =
            core::num::NonZeroU32::new(rate_millihz).unwrap_or(core::num::NonZeroU32::MIN);
        if self.rate_millihz != rate_millihz {
            self.rate_millihz = rate_millihz;
            self.remainder = 0;
        }
    }

    #[no_panic]
    pub fn next_interval_us(&mut self) -> u64 {
        const MICROS_PER_SECOND_MILLI: u64 = 1_000_000_000;

        let rate = core::num::NonZeroU64::from(self.rate_millihz);
        let interval = MICROS_PER_SECOND_MILLI / rate;
        self.remainder += MICROS_PER_SECOND_MILLI % rate;
        if self.remainder >= rate.get() {
            self.remainder -= rate.get();
            interval + 1
        } else {
            interval
        }
    }
}

impl SgrpState {
    #[no_panic]
    fn new() -> Self {
        Self {
            strip_cache: settings_group::SgrpStripCache::new(),
            selected: 0,
            editing: false,
            edit_bytes: [0; settings_group_data::EDIT_BYTES_LEN],
            edit_cursor: 0,
            edit_char_selected: false,
            edit_blink_anchor: Instant::now(),
            edit_id: 0,
            category: None,
        }
    }

    #[no_panic]
    fn enter_edit(&mut self, id: u16, bytes: [u8; settings_group_data::EDIT_BYTES_LEN]) {
        self.edit_bytes = bytes;
        self.edit_cursor = 0;
        self.edit_char_selected = false;
        self.edit_blink_anchor = Instant::now();
        self.edit_id = id;
        self.editing = true;
    }

    #[no_panic]
    fn commit_edit(&mut self) -> (u16, [u8; settings_group_data::EDIT_BYTES_LEN]) {
        self.editing = false;
        (self.edit_id, self.edit_bytes)
    }

    #[no_panic]
    fn cancel_edit(&mut self) {
        self.editing = false;
    }

    #[no_panic]
    fn reset_category(&mut self) {
        self.category = None;
        self.selected = 0;
    }

    #[no_panic]
    fn current_desc(
        &self,
        g: u8,
        descs: &'static [SettingDescriptor],
    ) -> Option<&'static SettingDescriptor> {
        match self.category {
            Some(cat) => settings_group_data::nth_in_category(descs, g, cat, self.selected),
            None => settings_group_data::nth_writable(descs, g, self.selected),
        }
    }

    #[no_panic]
    fn in_category_list(&self, g: u8, descs: &'static [SettingDescriptor]) -> bool {
        self.category.is_none() && settings_group_data::use_categories(descs, g)
    }

    #[no_panic]
    fn field_is_text(&self, g: u8, descs: &'static [SettingDescriptor]) -> bool {
        self.current_desc(g, descs)
            .is_some_and(|d| d.data_type() == DataType::Bytes)
    }

    #[no_panic]
    fn enter_category(&mut self, cat: &'static str) {
        self.category = Some(cat);
        self.selected = 0;
    }

    /// Input handling while editing a `DataType::Bytes` (text) field:
    /// `left`/`right` move the cursor (wrapping at the ends); a tap of
    /// center or B toggles the cursor between blinking (not selected) and
    /// solid (selected). Once selected, up/down and the encoder cycle the
    /// character under the cursor — they're no-ops until then. Holding
    /// either center or back exits — center saves, back discards.
    #[no_panic]
    fn handle_text_edit_input(
        &mut self,
        g: u8,
        descs: &'static [SettingDescriptor],
        controls: UIControls,
    ) -> TextEditOutcome {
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
            self.cancel_edit();
            return TextEditOutcome::Cancelled;
        }

        // Hold center to save and exit.
        if matches!(
            controls.center,
            ButtonAction::Held | ButtonAction::HeldRepeating
        ) {
            return TextEditOutcome::Committed(self.commit_edit());
        }

        let mut changed = false;

        // Tap center (or B) to toggle the cursor between blinking and
        // selected (solid).
        if controls.center == ButtonAction::Pressed || controls.b == ButtonAction::Pressed {
            self.edit_char_selected = !self.edit_char_selected;
            self.edit_blink_anchor = Instant::now();
            changed = true;
        }

        // Once selected, up/down and the encoder cycle the character at the
        // cursor — they're no-ops until the cursor is selected.
        if self.edit_char_selected {
            if matches!(
                controls.up,
                ButtonAction::Pressed | ButtonAction::Held | ButtonAction::HeldRepeating
            ) || controls.encoder == EncoderAction::ClockwiseDetent
            {
                settings_group_data::adjust_text_char(&mut self.edit_bytes, self.edit_cursor, -1);
                changed = true;
            } else if matches!(
                controls.down,
                ButtonAction::Pressed | ButtonAction::Held | ButtonAction::HeldRepeating
            ) || controls.encoder == EncoderAction::CounterClockwiseDetent
            {
                settings_group_data::adjust_text_char(&mut self.edit_bytes, self.edit_cursor, 1);
                changed = true;
            }
        }

        let max_len = self
            .current_desc(g, descs)
            .map(|d| (d.bytes_len() as usize).min(settings_group_data::EDIT_BYTES_LEN))
            .unwrap_or(0);
        if max_len == 0 {
            return if changed {
                TextEditOutcome::Changed
            } else {
                TextEditOutcome::Idle
            };
        }

        // Cursor moves with left/right (one-shot, not repeating), or the
        // encoder while not selected (the encoder edits the character once
        // selected, above). Wraps at either end of the field. Moving resets
        // the blink phase so the cursor appears at the new position right
        // away instead of picking up mid-cycle (possibly invisible).
        let cursor_right = controls.right == ButtonAction::Pressed
            || (!self.edit_char_selected
                && controls.encoder == EncoderAction::CounterClockwiseDetent);
        let cursor_left = controls.left == ButtonAction::Pressed
            || (!self.edit_char_selected && controls.encoder == EncoderAction::ClockwiseDetent);

        if cursor_right {
            self.edit_cursor = (self.edit_cursor + 1) % max_len;
            self.edit_blink_anchor = Instant::now();
            changed = true;
        } else if cursor_left {
            self.edit_cursor = if self.edit_cursor == 0 {
                max_len - 1
            } else {
                self.edit_cursor - 1
            };
            self.edit_blink_anchor = Instant::now();
            changed = true;
        }

        if changed {
            TextEditOutcome::Changed
        } else {
            TextEditOutcome::Idle
        }
    }
}

pub struct UiRenderer<const TASKS: usize, const CORES: usize> {
    menu_system: MenuSystem,
    calib_wizard: Option<CalibrationWizard>,
    raw_io: u64,
    stick_values: [u16; 4],
    stick_normalized: [f32; 4],
    hid_axes: [i16; 4],
    hid_buttons: u32,
    /// Switch positions, `crsf::SWITCH_SLOTS` packing.
    switches: u32,
    /// Channels page: the channel being learned.
    chan_learn: Option<channels::Learn>,
    /// Channels page: a channel's source picked by hand, saved when the
    /// row is left.
    chan_edit: Option<(usize, ChannelSource)>,
    /// Center (or B) is down on the focused list item; it opens on release.
    confirm_held: bool,
    /// Focused item and when it gained focus: long names scroll from then.
    scroll_focus: (usize, Instant),
    /// Scroll step of the last frame drawn.
    scroll_drawn: u32,
    /// Seconds played and length of the open track, for the music page.
    track_time: (u32, u32),
    stick_trails: [stick_inputs::Trail; 2],
    stick_plot_dirty: bool,
    stick_text_dirty: bool,
    /// Rows the stick trails covered when last drawn.
    stick_plot_rows: (i32, i32),
    last_stick_text_ms: u64,
    /// Time of the last ink step; `None` until the stick page renders.
    ink_last_step: Option<Instant>,
    /// Selection/scroll-animation state shared by all menu
    /// pages (`nav_menu`/`settings`/`games`/`profile_select`;
    /// `about` has no item list) — bypasses `FocusState` entirely, see
    /// `common`'s module doc. Only one of these pages is ever active, so
    /// one shared instance is enough; reset on fresh entry to whichever
    /// page is next (see the `MenuState::Menu`-entry reset block below,
    /// mirrored for Settings/Games).
    menu_anim: common::MenuAnim,
    /// Shared glyph bitmap cache for every UI page that draws text — see
    /// `common::GlyphCache`'s doc comment. Glyph shapes are valid regardless
    /// of which page drew them. Lives in a static owned by the display task:
    /// constructing it inside `new()` would put its bitmap arrays on task stack.
    glyph_cache: &'static mut common::GlyphCache,
    buffer_page_kind: Option<u16>,
    pending_calib_result: Option<CalibrationResult>,
    /// Persisted options, scores, saves and queued writes survive screen switches.
    game_data: GameDataStore,
    /// Mutually exclusive live game session or Ink background. Lives in a
    /// static owned by the display task, so the largest screen state is never
    /// built by value or held inside the task's future.
    screen_session: &'static mut ScreenSession,
    /// One audio control event emitted after a game requests exit. This must
    /// survive `GamesHost::leave_game()`, which drops its game-local queue.
    pending_game_audio: Option<supren_games::GameAudioEvent>,
    last_game_strip_key: u64,
    startup_instant: Instant,

    // Settings data snapshots (fed by display task)
    settings_gs: GlobalSettings,
    settings_profile: Profile,
    descriptor_table: &'static [SettingDescriptor],
    hw_bytes: [u8; 256],
    hw_bytes_len: usize,
    active_profile_idx: u8,
    calibration_center: InputConfig,

    // SettingsGroup interactive state
    sgrp: SgrpState,
    /// Last blink-on/off state seen by the strip path, so we re-render
    /// only on the actual toggle (every 500ms) instead of every frame.
    strip_last_blink: bool,
    pending_setting: Option<(u16, [u8; settings_group_data::EDIT_BYTES_LEN])>,
    /// Level row selected on an open emulator menu, and the volume and
    /// backlight it shows live; not saved.
    level_preview: Option<(usize, Levels)>,
    /// Levels from an emulator menu row that was left, saved one setting at a time by
    /// `take_pending_setting`.
    level_save: Option<Levels>,

    // Music page state
    music_track_names: [[u8; FILE_NAME_MAX_LEN]; FILE_LIST_PAGE_MAX],
    music_track_lens: [u8; FILE_LIST_PAGE_MAX],
    music_track_count: usize,
    /// Length of each listed track in seconds.
    music_track_secs: [u32; FILE_LIST_PAGE_MAX],
    /// A folder page for the display task to load (folder, first index),
    /// same pattern as `request_profile_names`. The music page and the
    /// ROM list share the listing buffers above: one is shown at a time.
    list_request: Option<(ListFolder, u16)>,
    /// The folder the listing buffers hold, its first index, how many
    /// files it has in all, and whether it loaded.
    list_folder: ListFolder,
    list_start: u16,
    list_total: u16,
    /// Focus the last ROM when the requested page arrives (paging back).
    list_focus_last: bool,
    list_status: roms::ListStatus,
    /// The running game was started from the ROM list: quitting returns there.
    rom_launch: bool,
    now_playing: NowPlaying,
    /// Last confirmed track. Kept after Stop so Restart and transport controls
    /// remain useful from the player page.
    last_played_name: [u8; FILE_NAME_MAX_LEN],
    last_played_name_len: usize,
    /// Set whenever `update_now_playing` sees an actual change, so the
    /// NowPlaying sub-view (which has no list animation to key a redraw
    /// off) still updates promptly — drained once per frame, same idiom
    /// as `strip_blink_changed`.
    now_playing_dirty: bool,
    /// Set when a track/"Shuffle All" is selected or shuffle/skip is
    /// pressed — drained by the display task (which, unlike this crate,
    /// can reach the audio task) via `take_pending_playback_command`.
    pending_playback_command: Option<PlaybackCommand>,

    // ProfileSelect state
    psel_selected: u8,
    psel_scroll: u8,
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

    // ELRS pages. The menu lives in a static owned by the display task: it
    // holds a 4 KB field arena that must not pass through the task stack.
    elrs: &'static mut ElrsMenu,
    elrs_link: LinkState,
    /// Open folder field id; 0 = root.
    elrs_folder: u8,
    /// Field being edited and its pending value.
    elrs_edit: Option<(u8, i32)>,
    elrs_revision: u32,
    elrs_bytes: [u8; 16],
    elrs_bytes_len: usize,
    battery_bytes: [u8; 8],
    battery_bytes_len: usize,
    /// Shown battery voltage in 0.01 V, 0 = no reading.
    battery_centivolts: u16,
    /// Readout changed since the last strip render.
    battery_dirty: bool,
}

impl<const TASKS: usize, const CORES: usize> UiRenderer<TASKS, CORES> {
    #[no_panic]
    pub fn new(
        glyph_cache: &'static mut GlyphCache,
        elrs: &'static mut ElrsMenu,
        screen_session: &'static mut ScreenSession,
    ) -> Self {
        common::warm_glyph_cache(glyph_cache);
        Self {
            menu_system: MenuSystem::new(),
            calib_wizard: None,
            raw_io: 0,
            stick_values: [0; 4],
            stick_normalized: [0.0; 4],
            hid_axes: [0; 4],
            hid_buttons: 0,
            switches: 0,
            chan_learn: None,
            chan_edit: None,
            confirm_held: false,
            scroll_focus: (0, Instant::from_ticks(0)),
            scroll_drawn: 0,
            track_time: (0, 0),
            stick_trails: [stick_inputs::Trail::new(), stick_inputs::Trail::new()],
            stick_plot_dirty: false,
            stick_text_dirty: false,
            stick_plot_rows: stick_inputs::PLOT_ROWS,
            last_stick_text_ms: 0,
            ink_last_step: None,
            menu_anim: common::MenuAnim::new(nav_menu::ITEM_COUNT),
            glyph_cache,
            buffer_page_kind: None,
            pending_calib_result: None,
            game_data: GameDataStore::new(),
            screen_session,
            pending_game_audio: None,
            last_game_strip_key: u64::MAX,
            startup_instant: Instant::now(),

            settings_gs: GlobalSettings::const_default(),
            settings_profile: Profile::const_default(),
            descriptor_table: all_setting_descriptors(),
            hw_bytes: [0; 256],
            hw_bytes_len: 0,
            active_profile_idx: 0,
            calibration_center: InputConfig {
                pin: 4,
                active: Active::Low,
            },

            sgrp: SgrpState::new(),
            strip_last_blink: true,
            pending_setting: None,
            level_preview: None,
            level_save: None,

            music_track_names: [[0u8; FILE_NAME_MAX_LEN]; FILE_LIST_PAGE_MAX],
            music_track_lens: [0u8; FILE_LIST_PAGE_MAX],
            music_track_count: 0,
            music_track_secs: [0; FILE_LIST_PAGE_MAX],
            list_request: None,
            list_folder: ListFolder::Music,
            list_start: 0,
            list_total: 0,
            list_focus_last: false,
            list_status: roms::ListStatus::Loading,
            rom_launch: false,
            now_playing: NowPlaying::stopped(false),
            last_played_name: [0u8; FILE_NAME_MAX_LEN],
            last_played_name_len: 0,
            now_playing_dirty: false,
            pending_playback_command: None,

            psel_selected: 0,
            psel_scroll: 0,
            pending_profile_change: None,
            psel_return_page: MenuState::Settings,
            profile_names: [[0; 16]; crate::settings::NUM_PROFILES],
            request_profile_names: false,

            elrs,
            elrs_link: LinkState::default(),
            elrs_folder: 0,
            elrs_edit: None,
            elrs_revision: 0,
            elrs_bytes: [0; 16],
            elrs_bytes_len: 0,
            battery_bytes: [0; 8],
            battery_bytes_len: 0,
            battery_centivolts: 0,
            battery_dirty: false,
        }
    }

    #[no_panic]
    fn on_elrs_page(&self) -> bool {
        matches!(
            self.menu_system.current_page,
            MenuState::Elrs | MenuState::ElrsConfig
        )
    }

    #[no_panic]
    pub fn update_battery_settings_snapshot(&mut self, bytes: &[u8]) {
        let len = bytes.len().min(self.battery_bytes.len());
        if let (Some(dst), Some(src)) = (self.battery_bytes.get_mut(..len), bytes.get(..len)) {
            dst.copy_from_slice(src);
        }
        self.battery_bytes_len = len;
        if matches!(self.menu_system.current_page, MenuState::SettingsGroup(5)) {
            self.buffer_page_kind = None;
        }
    }

    /// Feeds the latest battery voltage. Returns true when the shown
    /// readout changes, so the caller renders its corner.
    #[no_panic]
    pub fn update_battery_mv(&mut self, mv: u32) -> bool {
        let centivolts = (mv.saturating_add(5) / 10).min(u32::from(u16::MAX)) as u16;
        if centivolts == self.battery_centivolts {
            return false;
        }
        self.battery_centivolts = centivolts;
        self.battery_dirty = true;
        true
    }

    #[no_panic]
    pub fn update_elrs_settings_snapshot(&mut self, bytes: &[u8]) {
        let len = bytes.len().min(self.elrs_bytes.len());
        if let (Some(dst), Some(src)) = (self.elrs_bytes.get_mut(..len), bytes.get(..len)) {
            dst.copy_from_slice(src);
        }
        self.elrs_bytes_len = len;
        if matches!(self.menu_system.current_page, MenuState::SettingsGroup(4)) {
            self.buffer_page_kind = None;
        }
    }

    #[no_panic]
    pub fn update_elrs_link(&mut self, link: LinkState) {
        if link.session != self.elrs_link.session {
            self.elrs.reset_connection(Instant::now().as_millis());
            self.elrs_folder = 0;
            self.elrs_edit = None;
        }
        if link.arm == crate::crsf::ArmState::Armed && self.elrs_link.arm != link.arm {
            self.elrs.reset_connection(Instant::now().as_millis());
            self.elrs_folder = 0;
            self.elrs_edit = None;
        }
        if link != self.elrs_link {
            // The channels page only shows the arm lock.
            let arm_changed = link.arm != self.elrs_link.arm;
            self.elrs_link = link;
            if self.on_elrs_page()
                || (arm_changed && self.menu_system.current_page == MenuState::ElrsChannels)
            {
                self.buffer_page_kind = None;
            }
        }
    }

    /// One CRC-valid frame from the module (device info, parameters, status).
    #[no_panic]
    pub fn elrs_frame(&mut self, frame: &[u8], now_ms: u64) {
        self.elrs.on_frame(frame, now_ms);
    }

    /// Next ELRS request for the module, while an ELRS page is open.
    #[no_panic]
    pub fn elrs_request(&mut self, now_ms: u64) -> Option<TxFrame> {
        self.elrs.request(now_ms)
    }
    #[no_panic]
    pub fn elrs_accepted(&mut self, now_ms: u64, frame: TxFrame) {
        self.elrs.accepted(now_ms, frame);
    }

    #[no_panic]
    fn elrs_item_count(&self) -> usize {
        elrs::item_count(self.elrs, self.elrs_folder, &self.elrs_link)
    }

    /// Up one folder, or out to the status page from the root.
    #[no_panic]
    fn elrs_back(&mut self) {
        if self.elrs_folder == 0 {
            self.menu_system.goto_page(MenuState::Elrs);
            return;
        }
        self.elrs_folder = self.elrs.parent(self.elrs_folder);
        self.elrs
            .open_folder(self.elrs_folder, Instant::now().as_millis());
        self.menu_anim = common::MenuAnim::new(self.elrs_item_count());
    }

    #[no_panic]
    fn elrs_config_input(&mut self, action: MenuAction) {
        let now = Instant::now().as_millis();
        self.buffer_page_kind = None;
        if self.elrs_link.arm == crate::crsf::ArmState::Armed || !self.elrs_link.ready {
            if matches!(action, MenuAction::MenuBack) {
                self.elrs_back();
            }
            return;
        }
        if self.elrs.command().is_some() {
            match action {
                MenuAction::FocusTrigger => self.elrs.confirm(now),
                MenuAction::MenuBack => self.elrs.cancel(now),
                _ => {}
            }
            return;
        }
        if let Some((id, value)) = self.elrs_edit {
            match action {
                MenuAction::FocusNext | MenuAction::FocusPrev => {
                    let direction = if matches!(action, MenuAction::FocusNext) {
                        1
                    } else {
                        -1
                    };
                    let value = if matches!(
                        self.elrs.field(id).map(|f| f.kind),
                        Some(crate::crsf::FieldKind::Selection { .. })
                    ) {
                        self.elrs
                            .step_selection(id, direction, now)
                            .unwrap_or(value)
                    } else {
                        self.elrs
                            .field(id)
                            .map_or(value, |f| elrs::step_value(&f.kind, value, direction))
                    };
                    self.elrs_edit = Some((id, value));
                }
                MenuAction::FocusTrigger if self.elrs.loading().is_none() => {
                    self.elrs.write_value(id, value, now);
                    self.elrs_edit = None;
                }
                MenuAction::MenuBack => {
                    self.elrs_edit = None;
                    self.elrs.open_folder(self.elrs_folder, now);
                }
                _ => {}
            }
            return;
        }
        enum Target {
            Open(u8),
            Click(u8),
            Edit(u8, i32),
            Other,
        }
        match action {
            MenuAction::FocusNext => self.menu_anim.focus_next(),
            MenuAction::FocusPrev => self.menu_anim.focus_prev(),
            MenuAction::MenuBack => self.elrs_back(),
            MenuAction::FocusTrigger => {
                let selected = self.menu_anim.selected();
                let target = self.elrs.visible(self.elrs_folder).nth(selected).map(
                    |(id, field)| match field.kind {
                        crate::crsf::FieldKind::Folder => Target::Open(id),
                        crate::crsf::FieldKind::Command { .. } => Target::Click(id),
                        kind => match elrs::edit_start(&kind) {
                            Some(value) => Target::Edit(id, value),
                            None => Target::Other,
                        },
                    },
                );
                match target {
                    Some(Target::Open(id)) => {
                        self.elrs_folder = id;
                        self.elrs.open_folder(id, now);
                        self.menu_anim = common::MenuAnim::new(self.elrs_item_count());
                    }
                    Some(Target::Click(id)) => self.elrs.click(id, now),
                    Some(Target::Edit(id, value)) => self.elrs_edit = Some((id, value)),
                    Some(Target::Other) => {}
                    None => {
                        let fields = self.elrs.visible(self.elrs_folder).count();
                        let previous = usize::from(self.elrs.has_previous());
                        if self.elrs.has_previous() && selected == fields {
                            self.elrs.turn_page(false, now);
                            self.menu_anim = common::MenuAnim::new(self.elrs_item_count());
                        } else if self.elrs.has_next() && selected == fields + previous {
                            self.elrs.turn_page(true, now);
                            self.menu_anim = common::MenuAnim::new(self.elrs_item_count());
                        } else if selected + 1 == self.elrs_item_count() {
                            self.elrs_back();
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// Apply raw flash bytes to the matching game-data persisted slot,
    /// identified by `key`. Called by the display task for each entry in
    /// `ALL_GAME_DATA_KEY_SLOTS` at startup, bypassing `PendingGameData`
    /// on the load path (mirrors how `apply_*_setting` works for settings).
    #[no_panic]
    pub fn apply_game_data_bytes(&mut self, key: u16, bytes: &[u8]) {
        self.game_data.apply_game_data_bytes(key, bytes);
    }

    /// Drains the next pending game-data write, if any. Call in a loop
    /// until `None` to flush all pending options/saves/progress to flash.
    #[no_panic]
    pub fn take_next_pending_game_data(&mut self) -> Option<PendingGameData> {
        self.game_data.take_next_pending_game_data()
    }

    /// Drains one simulation-produced game audio event.
    #[no_panic]
    pub fn take_game_audio_event(&mut self) -> Option<supren_games::GameAudioEvent> {
        self.pending_game_audio.take().or_else(|| {
            self.screen_session
                .game_mut()
                .and_then(|game| game.take_audio_event())
        })
    }

    #[no_panic]
    pub fn set_descriptor_table(&mut self, table: &'static [SettingDescriptor]) {
        self.descriptor_table = table;
    }

    #[no_panic]
    pub fn update_hardware_snapshot(&mut self, bytes: &[u8]) {
        let len = bytes.len().min(self.hw_bytes.len());
        self.hw_bytes[..len].copy_from_slice(&bytes[..len]);
        self.hw_bytes_len = len;
        if matches!(self.menu_system.current_page, MenuState::SettingsGroup(3)) {
            self.buffer_page_kind = None;
        }
    }

    /// Opens `game` as if picked from the games page (USB `StartGame`).
    #[no_panic]
    pub fn start_game(&mut self, game: supren_games::GameId) {
        self.buffer_page_kind = None;
        self.screen_session
            .enter_game(game, Instant::now().as_millis(), &self.game_data);
        self.menu_system.goto_page(MenuState::GamePlay);
    }

    #[no_panic]
    pub fn set_calibration_center(&mut self, center: InputConfig) {
        self.calibration_center = center;
    }

    #[no_panic]
    pub fn start_button_calibration(&mut self) {
        self.calib_wizard = None;
        self.buffer_page_kind = None;
        self.menu_system.goto_page(MenuState::ButtonCalibration);
    }

    #[no_panic]
    pub fn start_stick_calibration(&mut self) {
        self.calib_wizard = None;
        self.buffer_page_kind = None;
        self.menu_system.goto_page(MenuState::StickCalibration);
    }

    #[no_panic]
    pub fn update_settings_snapshot(
        &mut self,
        gs: GlobalSettings,
        profile: Profile,
        active_profile_idx: u8,
    ) {
        crate::ui::theme::set_theme(gs.theme);
        self.settings_gs = gs;
        self.settings_profile = profile;
        self.active_profile_idx = active_profile_idx;
        if matches!(
            self.menu_system.current_page,
            MenuState::SettingsGroup(_) | MenuState::ProfileSelect | MenuState::ElrsChannels
        ) {
            self.buffer_page_kind = None;
        }
        // Menu snapshots can change visible values; repaint current page.
        if matches!(
            self.menu_system.current_page,
            MenuState::Menu | MenuState::Settings | MenuState::Games | MenuState::About
        ) {
            self.buffer_page_kind = None;
        }
    }

    #[no_panic]
    pub fn take_pending_setting(
        &mut self,
    ) -> Option<(u16, [u8; settings_group_data::EDIT_BYTES_LEN])> {
        if let Some(setting) = self.pending_setting.take() {
            return Some(setting);
        }
        let levels = self.level_save?;
        if levels.volume != self.settings_gs.volume {
            self.settings_gs.volume = levels.volume;
            return Some(setting_bytes(
                GLOBAL_SETTINGS_VOLUME_SETTING_ID,
                levels.volume,
            ));
        }
        if levels.backlight != self.settings_gs.backlight {
            self.settings_gs.backlight = levels.backlight;
            return Some(setting_bytes(
                GLOBAL_SETTINGS_BACKLIGHT_SETTING_ID,
                levels.backlight,
            ));
        }
        self.level_save = None;
        None
    }

    /// Volume and backlight to apply instead of the saved settings: an open
    /// emulator menu's preview, or levels still being saved.
    #[no_panic]
    pub fn level_override(&self) -> Option<Levels> {
        self.level_preview
            .map(|(_, levels)| levels)
            .or(self.level_save)
    }

    /// Ends an emulator menu's preview, queuing its levels to be saved.
    #[no_panic]
    fn end_level_preview(&mut self) {
        if let Some((_, levels)) = self.level_preview.take() {
            self.level_save = Some(levels);
        }
    }

    #[no_panic]
    pub fn take_pending_profile(&mut self) -> Option<u8> {
        self.pending_profile_change.take()
    }

    /// Consumes the pending folder-page request (folder, first index).
    #[no_panic]
    pub fn take_list_request(&mut self) -> Option<(ListFolder, u16)> {
        self.list_request.take()
    }

    /// Asks the display task for a page of `folder` from index `start`.
    #[no_panic]
    fn request_list(&mut self, folder: ListFolder, start: u16) {
        self.list_folder = folder;
        self.list_start = start;
        self.list_total = 0;
        self.list_focus_last = false;
        self.list_status = roms::ListStatus::Loading;
        self.music_track_count = 0;
        self.list_request = Some((folder, start));
    }

    /// Feeds back the page asked for by `take_list_request`, already
    /// filtered by the caller: (name, name length, track seconds) per
    /// entry. `loaded` is false when the folder could not be read.
    #[no_panic]
    pub fn update_list<'a>(
        &mut self,
        entries: impl Iterator<Item = (&'a [u8; FILE_NAME_MAX_LEN], u8, u32)>,
        total: u16,
        loaded: bool,
    ) {
        let mut count = 0;
        let slots = self
            .music_track_names
            .iter_mut()
            .zip(self.music_track_lens.iter_mut());
        for (((slot_name, slot_len), slot_secs), (name, len, secs)) in
            slots.zip(self.music_track_secs.iter_mut()).zip(entries)
        {
            *slot_name = *name;
            *slot_len = len;
            *slot_secs = secs;
            count += 1;
        }
        for name in self.music_track_names.iter_mut().skip(count) {
            *name = [0; FILE_NAME_MAX_LEN];
        }
        for len in self.music_track_lens.iter_mut().skip(count) {
            *len = 0;
        }
        self.music_track_count = count;
        self.list_total = total;
        self.list_status = if loaded {
            roms::ListStatus::Ready
        } else {
            roms::ListStatus::Failed
        };
        match self.menu_system.current_page {
            // Shuffle all and Back (the header) follow the tracks.
            MenuState::Music => self.menu_anim = common::MenuAnim::new(count + 2),
            MenuState::RomList => {
                let focus = if self.list_focus_last {
                    count.saturating_sub(1)
                } else {
                    0
                };
                self.menu_anim = common::MenuAnim::new_at(count + 1, focus);
            }
            _ => {}
        }
        self.buffer_page_kind = None;
    }

    /// Moves the ROM focus, loading the neighbouring 32 past either end.
    #[no_panic]
    fn rom_move(&mut self, mv: roms::Move) {
        let page = FILE_LIST_PAGE_MAX as u16;
        match mv {
            roms::Move::Focus(i) => self.menu_anim.focus(i),
            roms::Move::NextPage => {
                let start = self.list_start.saturating_add(page);
                self.request_list(self.list_folder, start);
                self.menu_anim = common::MenuAnim::new(1);
            }
            roms::Move::PreviousPage => {
                let start = self.list_start.saturating_sub(page);
                self.request_list(self.list_folder, start);
                self.list_focus_last = true;
                self.menu_anim = common::MenuAnim::new(1);
            }
        }
    }

    /// The ROM list's current page.
    #[no_panic]
    fn rom_page(&self) -> roms::RomPage<'_> {
        roms::RomPage {
            folder: self.list_folder,
            names: &self.music_track_names,
            lens: &self.music_track_lens,
            count: self.music_track_count,
            start: self.list_start,
            total: self.list_total,
            status: self.list_status,
        }
    }

    /// Where quitting a game goes: its ROM list, or the games page.
    #[no_panic]
    fn page_after_game(&self) -> MenuState {
        if self.rom_launch {
            MenuState::RomList
        } else {
            MenuState::Games
        }
    }

    #[no_panic]
    pub fn take_pending_playback_command(&mut self) -> Option<PlaybackCommand> {
        self.pending_playback_command.take()
    }

    #[no_panic]
    pub fn update_now_playing(&mut self, now_playing: NowPlaying) {
        let changed = now_playing.status != self.now_playing.status
            || now_playing.shuffle != self.now_playing.shuffle
            || now_playing.name_len != self.now_playing.name_len
            || now_playing.name_bytes() != self.now_playing.name_bytes();
        if now_playing.status == PlaybackStatus::Playing {
            self.last_played_name = now_playing.name;
            self.last_played_name_len = now_playing.name_len;
        }
        self.now_playing = now_playing;
        if changed {
            self.now_playing_dirty = true;
        }
    }

    /// Returns true exactly once per actual `NowPlaying` change — same
    /// drain-once-per-frame idiom as `strip_blink_changed`, needed because
    /// the NowPlaying sub-view has no list animation to key a redraw off.
    #[no_panic]
    pub fn now_playing_changed(&mut self) -> bool {
        core::mem::take(&mut self.now_playing_dirty)
    }

    /// Consumes the "reload profile names from flash" request set on
    /// entering `ProfileSelect`.
    #[no_panic]
    pub fn take_profile_names_request(&mut self) -> bool {
        core::mem::take(&mut self.request_profile_names)
    }

    /// Feeds one name directly into renderer storage during profile refresh.
    #[no_panic]
    pub fn update_profile_name(&mut self, index: usize, bytes: &[u8]) {
        let Some(name) = self.profile_names.get_mut(index) else {
            return;
        };
        name.fill(0);
        let len = bytes.len().min(name.len());
        name[..len].copy_from_slice(&bytes[..len]);
        if matches!(self.menu_system.current_page, MenuState::ProfileSelect) {
            self.psel_mark();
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
    #[no_panic]
    pub fn handle_input(&mut self, controls: UIControls) -> bool {
        let prev_page = self.menu_system.current_page;

        // Text-edit mode handles raw controls directly (including center
        // tap/hold), bypassing `handle_ui_controls` entirely — otherwise a
        // held center button would trigger the global "open menu" shortcut
        // instead of saving the field.
        if let MenuState::SettingsGroup(g) = prev_page
            && self.sgrp.editing
            && self.sgrp_field_is_text(g)
        {
            return match self
                .sgrp
                .handle_text_edit_input(g, self.descriptor_table, controls)
            {
                TextEditOutcome::Idle => false,
                TextEditOutcome::Committed(val) => {
                    self.pending_setting = Some(val);
                    self.buffer_page_kind = None;
                    true
                }
                _ => {
                    self.buffer_page_kind = None;
                    true
                }
            };
        }

        // Self-contained games (managed by GamesHost) handle ALL their own
        // input — menu, options, play, pause, save/load, scores, initials.
        // The renderer only needs to know when they request Quit.
        // The emulator menu starts from the live levels; once open it keeps
        // its own.
        let levels = self.level_preview.is_none().then(|| {
            self.level_save.unwrap_or(Levels {
                volume: self.settings_gs.volume,
                backlight: self.settings_gs.backlight,
            })
        });
        if let Some(game) = self.screen_session.game_mut()
            && game.active_game_id().is_some()
        {
            let gc = to_game_controls(&controls, Instant::now().as_millis());
            if let Some(levels) = levels {
                game.set_levels(levels);
            }
            let out = game.handle_input(&gc, &mut self.game_data);
            // A level row of the emulator menu previews its levels; leaving
            // the row (or the menu) saves them.
            let preview = game.menu_levels();
            if preview.map(|(row, _)| row) != self.level_preview.map(|(row, _)| row) {
                self.end_level_preview();
            }
            self.level_preview = preview;
            if matches!(out.request, supren_games::host::HostRequest::Quit) {
                self.pending_game_audio = Some(supren_games::GameAudioEvent::StopGameAudio);
                self.menu_system.goto_page(self.page_after_game());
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
        if matches!(
            prev_page,
            MenuState::ButtonCalibration | MenuState::StickCalibration
        ) {
            return false;
        }

        let mut action = handle_ui_controls(&mut self.menu_system, controls);
        // List items open on release: the press only draws the item
        // pressed. Uses the raw level, not a `Released` event, so a tap
        // merged into one `Pressed` poll still opens.
        let confirm_down = controls.raw.center || controls.raw.b;
        if self.confirm_held {
            if self.menu_system.current_page != prev_page || !matches!(action, MenuAction::None) {
                self.confirm_held = false;
                self.buffer_page_kind = None;
            } else if !confirm_down {
                self.confirm_held = false;
                self.buffer_page_kind = None;
                action = MenuAction::FocusTrigger;
            }
        } else if matches!(action, MenuAction::FocusTrigger)
            && confirm_down
            && matches!(
                prev_page,
                MenuState::Menu
                    | MenuState::Settings
                    | MenuState::Games
                    | MenuState::ProfileSelect
                    | MenuState::Music
                    | MenuState::SettingsGroup(_)
                    | MenuState::Elrs
                    | MenuState::ElrsConfig
                    | MenuState::ElrsChannels
                    | MenuState::RomList
            )
        {
            self.confirm_held = true;
            self.buffer_page_kind = None;
            return true;
        }
        let acted = !matches!(action, MenuAction::None);
        let had_pending_playback_command = self.pending_playback_command.is_some();

        match (prev_page, action) {
            (MenuState::Menu, MenuAction::FocusNext) => self
                .menu_anim
                .focus(nav_menu::below(self.menu_anim.selected())),
            (MenuState::Menu, MenuAction::FocusPrev) => self
                .menu_anim
                .focus(nav_menu::above(self.menu_anim.selected())),
            (MenuState::Settings | MenuState::ProfileSelect, MenuAction::FocusNext) => {
                self.menu_anim.focus_next()
            }
            (MenuState::Settings | MenuState::ProfileSelect, MenuAction::FocusPrev) => {
                self.menu_anim.focus_prev()
            }
            (MenuState::Games, MenuAction::FocusNext) => self
                .menu_anim
                .focus(games::below(self.menu_anim.selected())),
            (MenuState::Games, MenuAction::FocusPrev) => self
                .menu_anim
                .focus(games::above(self.menu_anim.selected())),
            (MenuState::Games, MenuAction::FocusLeft) => {
                if let Some(i) = games::left(self.menu_anim.selected()) {
                    self.menu_anim.focus(i);
                }
            }
            (MenuState::Games, MenuAction::FocusRight) => {
                if let Some(i) = games::right(self.menu_anim.selected()) {
                    self.menu_anim.focus(i);
                }
            }
            (MenuState::Music, MenuAction::FocusNext) => self.menu_anim.focus_next(),
            (MenuState::Music, MenuAction::FocusPrev) => self.menu_anim.focus_prev(),

            (MenuState::Menu, MenuAction::FocusLeft) => {
                if let Some(i) = nav_menu::tile_left(self.menu_anim.selected()) {
                    self.menu_anim.focus(i);
                }
            }
            (MenuState::Menu, MenuAction::FocusRight) => {
                if let Some(i) = nav_menu::tile_right(self.menu_anim.selected()) {
                    self.menu_anim.focus(i);
                }
            }
            (MenuState::Menu, MenuAction::FocusTrigger) => {
                let idx = self.menu_anim.selected();
                if idx == nav_menu::ITEM_COUNT - 1 {
                    self.menu_system.exit_menu();
                } else if let Some(&dest) = nav_menu::DESTINATIONS.get(idx) {
                    self.menu_system.goto_page(dest);
                }
            }
            (MenuState::Settings, MenuAction::FocusTrigger) => {
                let idx = self.menu_anim.selected();
                if idx == settings::SWITCH_PROFILE_INDEX {
                    // Same setup as the `OpenProfileSelect` shortcut
                    // (hold-right on the widget-based page) below — this
                    // is a real, visible list item for it instead.
                    self.psel_return_page = MenuState::Settings;
                    self.psel_selected = self.active_profile_idx;
                    self.psel_scroll = self.active_profile_idx.saturating_sub(10);
                    self.update_psel_scroll();
                    self.psel_mark();
                    self.request_profile_names = true;
                    self.menu_system.goto_page(MenuState::ProfileSelect);
                } else if let Some(&dest) = settings::DESTINATIONS.get(idx) {
                    if let MenuState::SettingsGroup(g) = dest {
                        // Reset sub-page state on entry — mirrors the
                        // widget-based `MenuState::Settings` arm elsewhere
                        // in this function.
                        self.sgrp.cancel_edit();
                        self.sgrp.reset_category();
                        let total = settings_group::item_count(self.descriptor_table, g, None);
                        self.menu_anim = common::MenuAnim::new(total);
                    }
                    self.menu_system.goto_page(dest);
                }
            }
            (MenuState::Games, MenuAction::FocusTrigger) => {
                let idx = self.menu_anim.selected();
                if idx == games::BACK {
                    self.menu_system.goto_page(MenuState::Menu);
                } else if idx == games::GAME_BOY || idx == games::NES {
                    self.list_folder = if idx == games::NES {
                        ListFolder::Nes
                    } else {
                        ListFolder::GameBoy
                    };
                    self.list_start = 0;
                    self.menu_system.goto_page(MenuState::RomList);
                } else if let Some(game) = games::game_at(idx) {
                    self.rom_launch = false;
                    self.screen_session.enter_game(
                        game,
                        Instant::now().as_millis(),
                        &self.game_data,
                    );
                    self.menu_system.goto_page(MenuState::GamePlay);
                }
            }
            (MenuState::RomList, MenuAction::FocusNext) => {
                let mv = self.rom_page().below(self.menu_anim.selected());
                self.rom_move(mv);
            }
            (MenuState::RomList, MenuAction::FocusPrev) => {
                let mv = self.rom_page().above(self.menu_anim.selected());
                self.rom_move(mv);
            }
            (MenuState::RomList, MenuAction::FocusLeft) => {
                if let Some(i) = self.rom_page().left(self.menu_anim.selected()) {
                    self.menu_anim.focus(i);
                }
            }
            (MenuState::RomList, MenuAction::FocusRight) => {
                if let Some(i) = self.rom_page().right(self.menu_anim.selected()) {
                    self.menu_anim.focus(i);
                }
            }
            (MenuState::RomList, MenuAction::MenuBack) => {
                self.menu_system.goto_page(MenuState::Games)
            }
            (MenuState::RomList, MenuAction::FocusTrigger) => {
                let k = self.menu_anim.selected();
                if k >= self.music_track_count {
                    self.menu_system.goto_page(MenuState::Games);
                } else {
                    let (folder, game) = match self.list_folder {
                        ListFolder::Nes => (RomFolder::Nes, GameId::NES),
                        _ => (RomFolder::GameBoy, GameId::GameBoy),
                    };
                    // The emulator opens the requested ROM instead of
                    // showing its own list.
                    if request_rom(folder, self.rom_page().name(k)) {
                        self.rom_launch = true;
                        self.screen_session.enter_game(
                            game,
                            Instant::now().as_millis(),
                            &self.game_data,
                        );
                        self.menu_system.goto_page(MenuState::GamePlay);
                    }
                }
            }
            (MenuState::Music, MenuAction::FocusTrigger) => {
                let idx = self.menu_anim.selected();
                let shuffle_all_idx = self.music_track_count;
                if idx < shuffle_all_idx {
                    let name = self.music_track_name(idx);
                    self.pending_playback_command =
                        Some(Self::play_name_command(name, self.now_playing.shuffle));
                } else if idx == shuffle_all_idx {
                    self.pending_playback_command = Some(PlaybackCommand::ShuffleNext);
                } else {
                    self.menu_system.goto_page(MenuState::Menu);
                }
            }
            (MenuState::Music, MenuAction::MenuBack) => self.menu_system.goto_page(MenuState::Menu),
            (MenuState::Music, MenuAction::None) => {
                let has_track = !self.music_reference_name().is_empty();
                if controls.left == ButtonAction::Pressed {
                    if has_track {
                        self.pending_playback_command =
                            Some(self.previous_track_command_wrapping());
                    }
                } else if (controls.right == ButtonAction::Pressed
                    || controls.x == ButtonAction::Pressed)
                    && has_track
                {
                    self.pending_playback_command = Some(if self.now_playing.shuffle {
                        PlaybackCommand::ShuffleNext
                    } else {
                        self.next_track_command_wrapping()
                    });
                } else if controls.a == ButtonAction::Pressed {
                    self.pending_playback_command =
                        if self.now_playing.status == PlaybackStatus::Playing {
                            Some(PlaybackCommand::Stop)
                        } else if self.music_reference_name().is_empty() {
                            None
                        } else {
                            Some(PlaybackCommand::Resume)
                        };
                } else if controls.y == ButtonAction::Pressed {
                    self.pending_playback_command =
                        Some(PlaybackCommand::SetShuffle(!self.now_playing.shuffle));
                }
            }

            (MenuState::SettingsGroup(g), MenuAction::FocusNext) => {
                if self.sgrp.editing {
                    if let Some(d) = self.sgrp_current_desc(g) {
                        settings_group_data::adjust(d, &mut self.sgrp.edit_bytes, 1);
                    }
                    self.buffer_page_kind = None;
                } else {
                    self.menu_anim.focus_next();
                    self.sgrp.selected = self.menu_anim.selected();
                }
            }
            (MenuState::SettingsGroup(g), MenuAction::FocusPrev) => {
                if self.sgrp.editing {
                    if let Some(d) = self.sgrp_current_desc(g) {
                        settings_group_data::adjust(d, &mut self.sgrp.edit_bytes, -1);
                    }
                    self.buffer_page_kind = None;
                } else {
                    self.menu_anim.focus_prev();
                    self.sgrp.selected = self.menu_anim.selected();
                }
            }
            (MenuState::SettingsGroup(g), MenuAction::FocusTrigger) => {
                if self.sgrp.editing {
                    self.pending_setting = Some(self.sgrp.commit_edit());
                    self.sgrp_mark();
                } else {
                    let total =
                        settings_group::item_count(self.descriptor_table, g, self.sgrp.category);
                    let sel = self.menu_anim.selected();
                    if sel == settings_group::back_index(total) {
                        if self.sgrp.category.is_some() {
                            self.sgrp.reset_category();
                            let new_total =
                                settings_group::item_count(self.descriptor_table, g, None);
                            self.menu_anim = common::MenuAnim::new(new_total);
                        } else {
                            self.menu_system.goto_page(MenuState::Settings);
                        }
                    } else if self.sgrp_in_category_list(g) {
                        let cats = settings_group_data::categories(self.descriptor_table, g);
                        if let Some((cat, _)) = cats.get(sel) {
                            self.sgrp.enter_category(cat);
                            let new_total =
                                settings_group::item_count(self.descriptor_table, g, Some(cat));
                            self.menu_anim = common::MenuAnim::new(new_total);
                        }
                    } else if settings_group_data::is_editable(g)
                        && let Some(d) = self.sgrp_current_desc(g)
                    {
                        let (bytes, _) =
                            settings_group_data::copy_field(d, self.struct_bytes_for_group(g));
                        self.sgrp.enter_edit(d.id, bytes);
                        self.sgrp_mark();
                    }
                }
            }
            (MenuState::SettingsGroup(_), MenuAction::MenuBack) => {
                if self.sgrp.editing {
                    self.sgrp.cancel_edit();
                    self.sgrp_mark();
                } else if self.sgrp.category.is_some() {
                    self.sgrp.reset_category();
                    let g = match self.menu_system.current_page {
                        MenuState::SettingsGroup(g) => g,
                        _ => 0,
                    };
                    let new_total = settings_group::item_count(self.descriptor_table, g, None);
                    self.menu_anim = common::MenuAnim::new(new_total);
                } else {
                    self.menu_system.goto_page(MenuState::Settings);
                }
            }

            (MenuState::ProfileSelect, MenuAction::FocusTrigger) => {
                let idx = self.menu_anim.selected();
                if idx == profile_select::BACK_INDEX {
                    self.menu_system.goto_page(self.psel_return_page);
                } else {
                    self.pending_profile_change = Some(idx as u8);
                    self.menu_system.goto_page(MenuState::Settings);
                }
            }
            (MenuState::ProfileSelect, MenuAction::MenuBack) => {
                self.menu_system.goto_page(self.psel_return_page);
            }

            (MenuState::Elrs, MenuAction::MenuBack) => self.menu_system.goto_page(MenuState::Menu),
            (MenuState::Elrs, MenuAction::FocusNext) => self.menu_anim.focus_next(),
            (MenuState::Elrs, MenuAction::FocusPrev) => self.menu_anim.focus_prev(),
            (MenuState::Elrs, MenuAction::FocusTrigger) => {
                if self.menu_anim.selected() == elrs::STATUS_BACK {
                    self.menu_system.goto_page(MenuState::Menu);
                } else if self.menu_anim.selected() == elrs::STATUS_CHANNELS {
                    self.menu_system.goto_page(MenuState::ElrsChannels);
                } else {
                    self.elrs_folder = 0;
                    self.elrs_edit = None;
                    self.menu_system.goto_page(MenuState::ElrsConfig);
                }
            }
            (MenuState::ElrsConfig, action) => self.elrs_config_input(action),
            (MenuState::ElrsChannels, action) => self.channels_input(action),

            (MenuState::MainMenu | MenuState::Settings, MenuAction::OpenProfileSelect) => {
                self.psel_return_page = prev_page;
                self.psel_selected = self.active_profile_idx;
                self.psel_scroll = self.active_profile_idx.saturating_sub(10);
                self.update_psel_scroll();
                self.psel_mark();
                self.request_profile_names = true;
                self.menu_system.goto_page(MenuState::ProfileSelect);
            }

            _ => {}
        }

        if self.menu_system.current_page != prev_page {
            if prev_page == MenuState::ElrsChannels {
                self.chan_learn = None;
                self.chan_save_edit();
            }
            match self.menu_system.current_page {
                MenuState::Menu => self.menu_anim = common::MenuAnim::new(nav_menu::ITEM_COUNT),
                MenuState::Settings => self.menu_anim = common::MenuAnim::new(settings::ITEM_COUNT),
                MenuState::Games => self.menu_anim = common::MenuAnim::new(games::ITEM_COUNT),
                MenuState::RomList => {
                    // Reloads on every entry, also back from a game: only
                    // Back is selectable until the page arrives.
                    self.request_list(self.list_folder, self.list_start);
                    self.menu_anim = common::MenuAnim::new(1);
                }
                MenuState::Music => {
                    self.request_list(ListFolder::Music, 0);
                    // Reset to empty rather than leaving a stale count from
                    // a previous visit — `menu_anim` below only supports
                    // indices 0/1 (Shuffle all/Back) until the real list
                    // arrives via `update_music_list`, so `music_track_count`
                    // must agree with that placeholder in the meantime.
                    self.menu_anim = common::MenuAnim::new(2);
                }
                MenuState::ProfileSelect => {
                    self.menu_anim = common::MenuAnim::new_at(
                        profile_select::ITEM_COUNT,
                        self.active_profile_idx as usize,
                    )
                }
                MenuState::Elrs => self.menu_anim = common::MenuAnim::new(elrs::STATUS_ITEMS),
                MenuState::ElrsChannels => {
                    self.chan_learn = None;
                    self.chan_edit = None;
                    self.menu_anim = common::MenuAnim::new(channels::ITEM_COUNT);
                }
                MenuState::ElrsConfig => {
                    self.menu_anim = common::MenuAnim::new(self.elrs_item_count())
                }
                _ => {}
            }
        }
        // A non-`None` action always did something; a `None` action still
        // matters if it changed pages (open/close menu, back) or queued player
        // control for the display task.
        acted
            || self.menu_system.current_page != prev_page
            || (!had_pending_playback_command && self.pending_playback_command.is_some())
    }

    /// Flags the SettingsGroup page for a full redraw on the next frame.
    #[no_panic]
    fn sgrp_mark(&mut self) {
        self.buffer_page_kind = None;
    }

    #[no_panic]
    fn psel_mark(&mut self) {
        self.buffer_page_kind = None;
    }

    /// True while the SettingsGroup page is showing a category list (rather
    /// than a flat or category-filtered item list) — see
    /// `settings_group_data::use_categories`.
    #[no_panic]
    fn sgrp_in_category_list(&self, g: u8) -> bool {
        self.sgrp.in_category_list(g, self.descriptor_table)
    }

    /// The descriptor currently selected on a SettingsGroup item list,
    /// filtered to `sgrp_category` if a category has been drilled into.
    #[no_panic]
    fn sgrp_current_desc(&self, g: u8) -> Option<&'static SettingDescriptor> {
        self.sgrp.current_desc(g, self.descriptor_table)
    }

    #[no_panic]
    fn sgrp_field_is_text(&self, g: u8) -> bool {
        self.sgrp.field_is_text(g, self.descriptor_table)
    }

    #[no_panic]
    fn music_reference_name(&self) -> &[u8] {
        if self.now_playing.status == PlaybackStatus::Playing {
            self.now_playing.name_bytes()
        } else {
            text::prefix(&self.last_played_name, self.last_played_name_len)
        }
    }

    /// Name of listed track `index`; empty when there is no such track.
    #[no_panic]
    fn music_track_name(&self, index: usize) -> &[u8] {
        match (
            self.music_track_names.get(index),
            self.music_track_lens.get(index),
        ) {
            (Some(name), Some(&len)) => text::prefix(name, usize::from(len)),
            _ => &[],
        }
    }

    #[no_panic]
    fn play_name_command(name: &[u8], shuffle: bool) -> PlaybackCommand {
        let mut path = [0u8; supren_protocol::file_ops::FILE_PATH_MAX_LEN];
        let prefix = b"MUSIC/";
        let (head, tail) = path.split_at_mut(prefix.len());
        head.copy_from_slice(prefix);
        let name_len = name.len().min(tail.len());
        tail[..name_len].copy_from_slice(&name[..name_len]);
        let path_len = prefix.len() + name_len;
        PlaybackCommand::Play {
            path,
            path_len,
            shuffle,
        }
    }

    /// Computes an explicit `Play{...}` for "the track after whatever's
    /// currently playing" (by name-match against the already-fetched
    /// `/MUSIC` list), wrapping to the first track past the end — used for
    /// "skip next" while shuffle is off. If the currently-playing name
    /// isn't found (e.g. the list was refreshed), falls back to playing the
    /// first track rather than silently switching into shuffle mode, which
    /// the user didn't ask for. Falls back to `ShuffleNext` only when there
    /// are no tracks at all.
    #[no_panic]
    fn next_track_command_wrapping(&self) -> PlaybackCommand {
        let current = self.music_reference_name();
        let count = self.music_track_count;
        if count == 0 {
            return PlaybackCommand::ShuffleNext;
        }
        let current_idx = (0..count).find(|&i| self.music_track_name(i) == current);
        // Wrap by comparison; no division.
        let next_idx = match current_idx {
            Some(i) if i + 1 < count => i + 1,
            _ => 0,
        };
        Self::play_name_command(self.music_track_name(next_idx), false)
    }

    /// Plays preceding listed track, wrapping from first to last. Shuffle
    /// remains enabled for natural end-of-track continuation.
    #[no_panic]
    fn previous_track_command_wrapping(&self) -> PlaybackCommand {
        let current = self.music_reference_name();
        let count = self.music_track_count;
        if count == 0 {
            return Self::play_name_command(current, self.now_playing.shuffle);
        }
        let current_idx = (0..count).find(|&i| self.music_track_name(i) == current);
        let previous_idx = match current_idx {
            Some(0) | None => count - 1,
            Some(i) => i - 1,
        };
        Self::play_name_command(
            self.music_track_name(previous_idx),
            self.now_playing.shuffle,
        )
    }

    /// Scrolls so the selected row stays at least `MARGIN` rows from the
    /// top/bottom edge of the visible window — i.e. scrolling starts one
    /// step before the selection would otherwise reach the edge, giving a
    /// preview of the next row. The only exception is the actual start/end
    /// of the list, where there's nothing left to scroll into and the
    /// selection can sit right at the edge.
    /// See `update_sgrp_scroll` — same look-ahead-margin behavior for the
    /// profile list.
    #[no_panic]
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

    #[no_panic]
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
            4 => text::prefix(&self.elrs_bytes, self.elrs_bytes_len),
            5 => text::prefix(&self.battery_bytes, self.battery_bytes_len),
            _ => text::prefix(&self.hw_bytes, self.hw_bytes_len),
        }
    }

    #[no_panic]
    pub fn feed_raw_io(&mut self, sample: u64, now_ms: u64) {
        self.raw_io = sample;
        if matches!(self.menu_system.current_page, MenuState::RawInputs) {
            self.buffer_page_kind = None;
        }
        if let Some(ref mut w) = self.calib_wizard {
            w.update(sample, now_ms);
        }
    }

    /// Feeds one 1kHz stick sample (HID axis scale) to the stick page's
    /// trails, so they follow the real path between display frames.
    #[no_panic]
    pub fn push_stick_sample(&mut self, sequence: u32, axes: [i16; 4]) {
        let [first, second] = &mut self.stick_trails;
        self.stick_plot_dirty |= first.push(sequence, axes[0], axes[1]);
        self.stick_plot_dirty |= second.push(sequence, axes[2], axes[3]);
    }

    #[no_panic]
    pub fn update_stick_values(
        &mut self,
        values: [u16; 4],
        normalized: [f32; 4],
        now_ms: u64,
    ) -> bool {
        // Readouts change with every bit of ADC noise; 30Hz keeps the bars
        // live without re-rendering the readout card every frame.
        if now_ms.saturating_sub(self.last_stick_text_ms) >= 33
            && (values != self.stick_values || normalized != self.stick_normalized)
        {
            self.stick_values = values;
            self.stick_normalized = normalized;
            self.stick_text_dirty = true;
            self.last_stick_text_ms = now_ms;
        }
        self.stick_plot_dirty |= self.stick_trails.iter().any(stick_inputs::Trail::is_fading);
        if let Some(ref mut wizard) = self.calib_wizard {
            wizard.update_sticks(values, now_ms);
        }

        matches!(self.menu_system.current_page, MenuState::StickInputs)
            && (self.stick_plot_dirty || self.stick_text_dirty)
    }

    /// Seconds played and length of the open track. Returns whether the
    /// music page needs a redraw.
    #[no_panic]
    pub fn update_track_time(&mut self, elapsed_s: u32, length_s: u32) -> bool {
        let changed = self.track_time != (elapsed_s, length_s);
        self.track_time = (elapsed_s, length_s);
        changed && matches!(self.menu_system.current_page, MenuState::Music)
    }

    #[no_panic]
    pub fn update_switches(&mut self, switches: u32) {
        self.switches = switches;
    }

    /// Stick channel values as the ELRS link sends them.
    #[no_panic]
    fn stick_channels(&self) -> [u16; 4] {
        crate::crsf::stick_channels(self.settings_gs.stick_mode, self.hid_axes)
    }

    #[no_panic]
    fn elrs_armed(&self) -> bool {
        self.elrs_link.arm == crate::crsf::ArmState::Armed
    }

    /// Sets channel `channel`'s source in the active profile and queues it
    /// for saving.
    #[no_panic]
    fn set_channel_source(&mut self, channel: usize, source: ChannelSource) {
        self.buffer_page_kind = None;
        if self.settings_profile.channels.sources().get(channel) == Some(&source) {
            return;
        }
        let Some(&name) = CHANNEL_SETTING_NAMES.get(channel) else {
            return;
        };
        let Some(id) = self
            .descriptor_table
            .iter()
            .find(|d| d.entity_group == PROFILES_ENTITY_GROUP && d.name == name)
            .map(|d| d.id)
        else {
            return;
        };
        self.settings_profile.channels.set(channel, source);
        self.pending_setting = Some(setting_bytes(id, source as u8));
    }

    /// Saves a source picked by hand.
    #[no_panic]
    fn chan_save_edit(&mut self) {
        if let Some((channel, source)) = self.chan_edit.take() {
            self.set_channel_source(channel, source);
        }
    }

    #[no_panic]
    fn channels_input(&mut self, action: MenuAction) {
        let selected = self.menu_anim.selected();
        match action {
            MenuAction::MenuBack if self.chan_learn.is_some() => {
                self.chan_learn = None;
                self.buffer_page_kind = None;
            }
            MenuAction::MenuBack => {
                self.chan_save_edit();
                self.menu_system.goto_page(MenuState::Elrs);
            }
            MenuAction::FocusNext | MenuAction::FocusPrev => {
                self.chan_learn = None;
                self.chan_save_edit();
                if matches!(action, MenuAction::FocusNext) {
                    self.menu_anim.focus_next();
                } else {
                    self.menu_anim.focus_prev();
                }
            }
            MenuAction::FocusTrigger if selected == channels::BACK_INDEX => {
                self.chan_save_edit();
                self.menu_system.goto_page(MenuState::Elrs);
            }
            MenuAction::FocusTrigger if self.elrs_armed() => {}
            // Center on a picked source saves it; otherwise it learns.
            MenuAction::FocusTrigger if self.chan_edit.is_some() => self.chan_save_edit(),
            MenuAction::FocusTrigger => {
                self.chan_learn = Some(channels::Learn::new(
                    selected,
                    self.stick_channels(),
                    self.switches,
                ));
                self.buffer_page_kind = None;
            }
            MenuAction::FocusLeft | MenuAction::FocusRight
                if selected < channels::BACK_INDEX && !self.elrs_armed() =>
            {
                self.chan_learn = None;
                let current = match self.chan_edit {
                    Some((channel, source)) if channel == selected => source,
                    _ => self
                        .settings_profile
                        .channels
                        .sources()
                        .get(selected)
                        .copied()
                        .unwrap_or(ChannelSource::None),
                };
                let forward = matches!(action, MenuAction::FocusRight);
                self.chan_edit =
                    Some((selected, channels::step_source(selected, current, forward)));
                self.buffer_page_kind = None;
            }
            _ => {}
        }
    }

    /// Channels page, each frame: assigns the control the player moved
    /// to the channel being learned.
    #[no_panic]
    fn channels_tick(&mut self) {
        let Some(learn) = self.chan_learn else {
            return;
        };
        if self.elrs_armed() {
            self.chan_learn = None;
            self.buffer_page_kind = None;
            return;
        }
        if let Some(source) = learn.detect(self.stick_channels(), self.switches) {
            self.chan_learn = None;
            self.set_channel_source(learn.channel, source);
        }
    }

    #[no_panic]
    pub fn update_hid_outputs(&mut self, axes: [i16; 4], buttons: u32) -> bool {
        let changed = self.hid_axes != axes || self.hid_buttons != buttons;
        self.hid_axes = axes;
        self.hid_buttons = buttons;
        changed && matches!(self.menu_system.current_page, MenuState::HidOutputs)
    }

    #[no_panic]
    pub fn update(&mut self, startup_time_ms: u64, now_ms: u64) {
        self.menu_system.transition(startup_time_ms);

        let page = match self.menu_system.current_page {
            MenuState::Elrs => MenuPage::Status,
            MenuState::ElrsConfig => MenuPage::Config,
            _ => MenuPage::Off,
        };
        self.elrs.set_page(page, now_ms);
        if self.elrs.revision() != self.elrs_revision {
            self.elrs_revision = self.elrs.revision();
            if self.on_elrs_page() {
                self.buffer_page_kind = None;
            }
        }
        if page == MenuPage::Config {
            let count = self.elrs_item_count();
            if count != self.menu_anim.item_count() {
                let selected = self.menu_anim.selected().min(count.saturating_sub(1));
                self.menu_anim = common::MenuAnim::new_at(count, selected);
            }
        }

        match self.menu_system.current_page {
            MenuState::ButtonCalibration | MenuState::StickCalibration => {
                if self.calib_wizard.is_none() {
                    let wizard = if self.menu_system.current_page == MenuState::ButtonCalibration {
                        CalibrationWizard::new_buttons(now_ms)
                    } else {
                        CalibrationWizard::new_sticks(now_ms, self.calibration_center)
                    };
                    self.calib_wizard = Some(wizard);
                }
            }
            _ => {
                self.calib_wizard = None;
            }
        }

        if self.menu_system.current_page == MenuState::ElrsChannels {
            self.channels_tick();
        }

        match self.menu_system.current_page {
            MenuState::GamePlay => {
                if let Some(game) = self.screen_session.game_mut() {
                    game.set_sticks(self.settings_gs.stick_mode.sticks(self.hid_axes));
                }
                if let Some(game) = self.screen_session.game_mut()
                    && matches!(
                        game.tick(now_ms, &mut self.game_data),
                        supren_games::host::HostRequest::Quit
                    )
                {
                    self.pending_game_audio = Some(supren_games::GameAudioEvent::StopGameAudio);
                    self.menu_system.goto_page(self.page_after_game());
                }
            }
            // Keep the session alive while in the nav menu.
            MenuState::Menu => {}
            _ => {
                self.screen_session.leave_game();
                self.end_level_preview();
            }
        }

        // Drive the settling timer every frame so it finishes on schedule even
        // if the user (correctly) presses nothing during the settling prompt.
        if let Some(w) = self.calib_wizard.as_mut() {
            w.tick(now_ms);
        }
        if let Some(wizard) = self.calib_wizard.as_mut()
            && wizard.take_restart_requested()
        {
            wizard.restart(now_ms);
        }

        if let Some(result) = self.calib_wizard.as_ref().and_then(|w| w.final_result()) {
            self.pending_calib_result = Some(result);
            self.calib_wizard = None;
            self.menu_system.goto_main();
        }
    }

    /// Preferred game frame interval, exposed only while gameplay page is
    /// current. Other pages follow configured target FPS.
    #[no_panic]
    pub fn preferred_game_frame_rate_millihz(&self) -> Option<u32> {
        if matches!(self.menu_system.current_page, MenuState::GamePlay) {
            self.screen_session
                .game()
                .and_then(supren_games::GamesHost::preferred_frame_rate_millihz)
        } else {
            None
        }
    }

    #[no_panic]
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
    #[no_panic]
    fn game_visual_key(&self) -> u64 {
        if self.screen_session.active_game_id().is_some() {
            return self
                .screen_session
                .game()
                .unwrap()
                .visual_key(Instant::now().as_millis());
        }
        u64::MAX - 1
    }

    /// Drone City benchmark frame counters and CPU timings.
    #[no_panic]
    pub fn drone_frame_stats(&self) -> Option<supren_games::drone_sim::renderer::FrameStats> {
        self.screen_session
            .game()
            .and_then(|game| game.drone_frame_stats())
    }

    /// Passthrough, see `GamesHost::balmung_draw_timings`'s own doc
    /// comment.
    #[no_panic]
    pub fn balmung_draw_timings(&self) -> Option<supren_games::balmung::game::DrawPhaseTimings> {
        self.screen_session
            .game()
            .and_then(|game| game.balmung_draw_timings())
    }

    /// Returns `true` when the current page is `About` — used by the
    /// display task's benchmark mode to force continuous strip rendering
    /// so the defmt log shows raw render+SPI throughput. Intentional,
    /// kept on purpose as a baseline measurement for a near-empty full
    /// screen update — do not remove until told to.
    #[no_panic]
    pub fn is_about_page(&self) -> bool {
        matches!(self.menu_system.current_page, MenuState::About)
    }

    #[no_panic]
    pub fn is_stick_inputs_page(&self) -> bool {
        matches!(self.menu_system.current_page, MenuState::StickInputs)
    }

    /// Rendering overhaul Phase 8: per-strip-render-frame preparation —
    /// call once, before the display task's per-strip loop starts (i.e.
    /// before the first [`UiRenderer::render_strip_window`] call for this
    /// frame), never once per strip. Currently only `SettingsGroup`
    /// needs this (rebuilds `sgrp.strip_cache` — see
    /// `settings_group::SgrpStripCache`'s own doc comment for why);
    /// every other page is a no-op here.
    #[no_panic]
    pub fn prepare_strip_frame(&mut self) {
        if self.menu_system.current_page != MenuState::StickInputs {
            self.ink_last_step = None;
        }
        match self.menu_system.current_page {
            MenuState::SettingsGroup(g) => {
                let total =
                    settings_group::item_count(self.descriptor_table, g, self.sgrp.category);
                settings_group::rebuild_strip_cache(
                    &mut self.sgrp.strip_cache,
                    self.descriptor_table,
                    g,
                    self.sgrp.category,
                    total,
                );
            }
            MenuState::GamePlay => {
                if let Some(game) = self.screen_session.game_mut() {
                    game.prepare_draw();
                }
            }
            // Fresh ink on page entry; stepping happens in `advance_background`.
            MenuState::StickInputs if self.ink_last_step.is_none() => {
                self.screen_session.enter_ink();
                if let Some(ink) = self.screen_session.ink_mut() {
                    ink.reset();
                    self.ink_last_step = Some(Instant::now());
                }
            }
            _ => {}
        }
    }

    /// Advances animated backgrounds for the NEXT frame. The display task
    /// runs this alongside the frame's final SPI send, so the work overlaps
    /// DMA instead of delaying the next frame's first strip.
    #[no_panic]
    pub fn advance_background(&mut self) {
        if self.menu_system.current_page != MenuState::StickInputs {
            return;
        }
        let (Some(ink), Some(last)) = (self.screen_session.ink_mut(), self.ink_last_step) else {
            return;
        };
        let now = Instant::now();
        // Clamped so a stalled frame can't destabilize the solver.
        let dt = (now.wrapping_duration_since(last).as_micros() as f32 / 1e6).min(0.05);
        self.ink_last_step = Some(now);
        ink.step(dt, stick_inputs::ink_nozzles(&self.stick_trails));
    }

    /// Renders one strip/DMA window of the current UI page — dispatches
    /// to each page's own `render_strip` based on `current_page`. Only
    /// meaningful while [`UiRenderer::wants_strip_render`] is true; the
    /// caller (the display task) is expected to check that first. Callers
    /// must call [`UiRenderer::prepare_strip_frame`] once before the
    /// first call for a given frame.
    // One shared copy: inlined into the display task it would also grow that
    // task's future and stack frame.
    #[inline(never)]
    #[no_panic]
    pub fn render_strip_window<D: RawPixelBytes>(
        &mut self,
        display: &mut D,
        window_y0: i32,
        window_height: i32,
        cpu_stats: &CpuStats<TASKS, CORES>,
    ) {
        widgets::set_pressed(self.confirm_held);
        let step = self.scroll_step();
        self.scroll_drawn = step;
        widgets::set_scroll_step(step, window_y0 <= 0);
        self.render_page_strip(display, window_y0, window_height, cpu_stats);
        common::render_battery_strip(
            display,
            &*self.glyph_cache,
            self.battery_centivolts,
            window_y0,
            window_height,
        );
    }

    #[no_panic]
    fn render_page_strip<D: RawPixelBytes>(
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
            MenuState::ButtonCalibration | MenuState::StickCalibration => {
                page_cal::render_strip(
                    display,
                    &*self.glyph_cache,
                    self.calib_wizard.as_ref(),
                    window_y0,
                    window_height,
                );
            }
            MenuState::RawInputs => {
                raw_inputs::render_strip(
                    display,
                    &mut *self.glyph_cache,
                    self.raw_io,
                    window_y0,
                    window_height,
                );
            }
            MenuState::HidOutputs => {
                hid_outputs::render_strip(
                    display,
                    &mut *self.glyph_cache,
                    self.hid_axes,
                    self.hid_buttons,
                    window_y0,
                    window_height,
                );
            }
            MenuState::StickInputs => {
                stick_inputs::render_strip(
                    display,
                    &mut *self.glyph_cache,
                    self.stick_values,
                    self.stick_normalized,
                    &self.stick_trails,
                    self.screen_session.ink(),
                    window_y0,
                    window_height,
                );
            }
            MenuState::GamePlay => {
                let w = display.width_px();
                let h = window_height as usize;
                let Some(game) = self.screen_session.game_mut() else {
                    return;
                };
                let handled = game.draw_strip(
                    display.as_mut_rgb444_bytes(),
                    (w, h),
                    window_y0,
                    (DISPLAY_WIDTH, DISPLAY_HEIGHT),
                    0,
                    &self.game_data,
                );
                if !handled {
                    let rows = display.pixel_rows();
                    let rows = rows.get_mut(..h.min(rows.len())).unwrap_or_default();
                    game.draw_raw_strip(
                        rows,
                        window_y0,
                        DISPLAY_WIDTH,
                        DISPLAY_HEIGHT,
                        0,
                        &self.game_data,
                    );
                }
            }
            MenuState::Menu => {
                let selected = self.menu_anim.selected();
                nav_menu::render_strip(
                    display,
                    &mut *self.glyph_cache,
                    selected,
                    self.settings_profile.name_str(),
                    window_y0,
                    window_height,
                );
            }
            MenuState::Settings => {
                let selected = self.menu_anim.selected();
                let active_name = self.settings_profile.name_str();
                settings::render_strip(
                    display,
                    &mut *self.glyph_cache,
                    selected,
                    self.active_profile_idx,
                    active_name,
                    window_y0,
                    window_height,
                );
            }
            MenuState::Games => {
                let selected = self.menu_anim.selected();
                games::render_strip(
                    display,
                    &mut *self.glyph_cache,
                    selected,
                    window_y0,
                    window_height,
                );
            }
            MenuState::RomList => {
                let selected = self.menu_anim.selected();
                roms::render_strip(
                    display,
                    &mut *self.glyph_cache,
                    &roms::RomPage {
                        folder: self.list_folder,
                        names: &self.music_track_names,
                        lens: &self.music_track_lens,
                        count: self.music_track_count,
                        start: self.list_start,
                        total: self.list_total,
                        status: self.list_status,
                    },
                    selected,
                    window_y0,
                    window_height,
                );
            }
            MenuState::Music => {
                music::render_strip(
                    display,
                    &mut *self.glyph_cache,
                    &music::MusicView {
                        selected: self.menu_anim.selected(),
                        track_names: &self.music_track_names,
                        track_lens: &self.music_track_lens,
                        track_secs: &self.music_track_secs,
                        track_count: self.music_track_count,
                        now_playing: if self.now_playing.status == PlaybackStatus::Playing {
                            self.now_playing.name_bytes()
                        } else {
                            text::prefix(&self.last_played_name, self.last_played_name_len)
                        },
                        playing: self.now_playing.status == PlaybackStatus::Playing,
                        shuffle: self.now_playing.shuffle,
                        elapsed_s: self.track_time.0,
                        length_s: self.track_time.1,
                    },
                    window_y0,
                    window_height,
                );
            }
            MenuState::About => {
                about::render_strip(display, &mut *self.glyph_cache, window_y0, window_height);
            }
            MenuState::Elrs => {
                let selected = self.menu_anim.selected();
                elrs::render_status(
                    display,
                    &mut *self.glyph_cache,
                    self.elrs,
                    &self.elrs_link,
                    selected,
                    window_y0,
                    window_height,
                );
            }
            MenuState::ElrsChannels => {
                let view = channels::View {
                    selected: self.menu_anim.selected(),
                    learning: self.chan_learn.map(|learn| learn.channel),
                    editing: self.chan_edit,
                    locked: self.elrs_armed(),
                };
                channels::render_strip(
                    display,
                    &mut *self.glyph_cache,
                    &self.settings_profile.channels.sources(),
                    view,
                    window_y0,
                    window_height,
                );
            }
            MenuState::ElrsConfig => {
                let selected = self.menu_anim.selected();
                elrs::render_config(
                    display,
                    &mut *self.glyph_cache,
                    self.elrs,
                    &self.elrs_link,
                    (self.elrs_folder, self.elrs_edit),
                    selected,
                    (window_y0, window_height),
                );
            }
            MenuState::MainMenu => {
                main_menu::render_strip::<_, TASKS, CORES>(
                    display,
                    &mut *self.glyph_cache,
                    cpu_stats,
                    window_y0,
                    window_height,
                );
            }
            MenuState::ProfileSelect => {
                let selected = self.menu_anim.selected();
                let active_name = self.settings_profile.name_str();
                profile_select::render_strip(
                    display,
                    &mut *self.glyph_cache,
                    selected,
                    self.active_profile_idx,
                    active_name,
                    &self.profile_names,
                    window_y0,
                    window_height,
                );
            }
            MenuState::SettingsGroup(g) => {
                let selected = self.menu_anim.selected();
                let total =
                    settings_group::item_count(self.descriptor_table, g, self.sgrp.category);
                let cursor_blink_on = self.sgrp.edit_char_selected
                    || (Instant::now()
                        .wrapping_duration_since(self.sgrp.edit_blink_anchor)
                        .as_millis()
                        / 500)
                        .is_multiple_of(2);
                let ctx = settings_group::SgrpRenderCtx {
                    strip_cache: &self.sgrp.strip_cache,
                    group_id: g,
                    category: self.sgrp.category,
                    descs: self.descriptor_table,
                    gs: &self.settings_gs,
                    profile: &self.settings_profile,
                    hw_bytes: match g {
                        4 => text::prefix(&self.elrs_bytes, self.elrs_bytes_len),
                        5 => text::prefix(&self.battery_bytes, self.battery_bytes_len),
                        _ => text::prefix(&self.hw_bytes, self.hw_bytes_len),
                    },
                    selected,
                    total_items: total,
                    editing: self.sgrp.editing,
                    edit_bytes: &self.sgrp.edit_bytes,
                    edit_cursor: self.sgrp.edit_cursor,
                    cursor_blink_on,
                };
                settings_group::render_strip(
                    display,
                    &mut *self.glyph_cache,
                    &ctx,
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
    #[no_panic]
    pub fn should_render_strip(&mut self) -> bool {
        // Startup is always continuous (animating quetzal).
        // Calibration is continuous (wizard state changes each step).
        if matches!(
            self.menu_system.current_page,
            MenuState::Startup { .. }
                | MenuState::ButtonCalibration
                | MenuState::StickCalibration
                | MenuState::HidOutputs
        ) {
            return true;
        }
        // Stick page's ink background moves every frame.
        if self.menu_system.current_page == MenuState::StickInputs
            && self.screen_session.ink().is_some()
        {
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
                | MenuState::Elrs
                | MenuState::ElrsConfig
                | MenuState::ElrsChannels
                | MenuState::RomList
        ) && self.menu_anim.changed();
        if animating {
            return true;
        }
        if self.menu_system.current_page == MenuState::Music {
            // Both checked: `now_playing_changed` clears its flag.
            let moved = self.menu_anim.changed();
            if self.now_playing_changed() || moved {
                return true;
            }
        }
        // A focused name too long to fit scrolls one character per step.
        if matches!(
            self.menu_system.current_page,
            MenuState::Music | MenuState::Games | MenuState::RomList
        ) && widgets::scrolled()
            && self.scroll_step() != self.scroll_drawn
        {
            return true;
        }
        let page_id = self.menu_system.current_page.page_id();
        self.buffer_page_kind != Some(page_id)
    }

    /// Steps of 250 ms since the focused item gained focus.
    #[no_panic]
    fn scroll_step(&mut self) -> u32 {
        let selected = self.menu_anim.selected();
        if self.scroll_focus.0 != selected {
            self.scroll_focus = (selected, Instant::now());
        }
        let ms = Instant::now()
            .wrapping_duration_since(self.scroll_focus.1)
            .as_millis();
        (ms / 250) as u32
    }

    /// Returns true exactly once per cursor-blink toggle (every 500ms)
    /// while editing a text setting. The display task calls this each
    /// frame and ORs the result into its strip-render condition, so the
    /// cursor blink still works without continuous 60-Hz re-rendering.
    #[no_panic]
    pub fn strip_blink_changed(&mut self) -> bool {
        if !self.sgrp.editing {
            return false;
        }
        let blink_on = self.sgrp.edit_char_selected
            || (Instant::now()
                .wrapping_duration_since(self.sgrp.edit_blink_anchor)
                .as_millis()
                / 500)
                .is_multiple_of(2);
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
    #[no_panic]
    pub fn strip_dirty_regions(&mut self) -> [Option<(i32, i32)>; 3] {
        let mut regions = self.page_dirty_regions();
        if core::mem::take(&mut self.battery_dirty) {
            add_dirty_band(&mut regions, (common::BATTERY_Y0, DISPLAY_HEIGHT));
        }
        regions
    }

    #[no_panic]
    fn page_dirty_regions(&mut self) -> [Option<(i32, i32)>; 3] {
        use crate::ui::display::DISPLAY_HEIGHT;
        use crate::ui::pages::common::{TITLE_MARGIN, TITLE_Y};

        // First frame on this page → full screen.
        let page_id = self.menu_system.current_page.page_id();
        if self.buffer_page_kind != Some(page_id) {
            self.stick_plot_rows = stick_inputs::PLOT_ROWS;
            return [Some((0, DISPLAY_HEIGHT)), None, None];
        }

        // Title band is always included (it can be overwritten by items
        // scrolling past it, so it must be repainted every frame).
        let title_y0 = (TITLE_Y - TITLE_MARGIN).max(0);
        let title_y1 = (TITLE_Y + TITLE_MARGIN).min(DISPLAY_HEIGHT);

        let rows = match self.menu_system.current_page {
            MenuState::Startup { .. }
            | MenuState::ButtonCalibration
            | MenuState::StickCalibration
            | MenuState::HidOutputs => (0, DISPLAY_HEIGHT),
            MenuState::GamePlay => {
                let Some(game) = self.screen_session.game_mut() else {
                    return [Some((0, DISPLAY_HEIGHT)), None, None];
                };
                if let Some(regions) = game.dirty_regions(DISPLAY_HEIGHT) {
                    return regions;
                }
                game.content_rows(crate::ui::display::DISPLAY_WIDTH, DISPLAY_HEIGHT)
                    .unwrap_or((0, DISPLAY_HEIGHT))
            }
            MenuState::About => (title_y0, title_y1),
            MenuState::StickInputs if self.screen_session.ink().is_some() => (0, DISPLAY_HEIGHT),
            MenuState::StickInputs => {
                // Repaint rows the trails cover now plus rows they covered
                // last frame, so faded or moved-away pixels get erased.
                let plot = self.stick_plot_dirty.then(|| {
                    let rows = stick_inputs::content_rows(&self.stick_trails);
                    let previous = self.stick_plot_rows;
                    self.stick_plot_rows = rows;
                    (rows.0.min(previous.0), rows.1.max(previous.1))
                });
                let regions = stick_inputs::dirty_regions(plot, self.stick_text_dirty);
                self.stick_plot_dirty = false;
                self.stick_text_dirty = false;
                return regions;
            }
            MenuState::MainMenu
            | MenuState::RawInputs
            | MenuState::Elrs
            | MenuState::ElrsConfig
            | MenuState::ElrsChannels
            | MenuState::Menu
            | MenuState::Settings
            | MenuState::Games
            | MenuState::ProfileSelect => (0, DISPLAY_HEIGHT),
            MenuState::Music | MenuState::RomList => (0, DISPLAY_HEIGHT),
            MenuState::SettingsGroup(_) => {
                // Settings group uses the full screen during animation
                // (items can span the whole display).
                (0, DISPLAY_HEIGHT)
            }
        };
        [Some(rows), None, None]
    }

    /// Called by the display task after a full strip render completes.
    /// Sets `buffer_page_kind` so `stale_buffer` returns false on the
    /// next frame if nothing changed.
    #[no_panic]
    pub fn mark_strip_rendered(&mut self) {
        self.menu_anim.mark_drawn();
        let page_id = self.menu_system.current_page.page_id();
        self.buffer_page_kind = Some(page_id);
    }
}

/// Adds `band` to `regions`: widens an overlapping region, else fills a free
/// slot, else widens the last region to cover it.
#[no_panic]
fn add_dirty_band(regions: &mut [Option<(i32, i32)>; 3], band: (i32, i32)) {
    let widen = |region: &mut (i32, i32)| {
        region.0 = region.0.min(band.0);
        region.1 = region.1.max(band.1);
    };
    if let Some(region) = regions
        .iter_mut()
        .flatten()
        .find(|region| region.0 <= band.1 && band.0 <= region.1)
    {
        widen(region);
    } else if let Some(slot) = regions.iter_mut().find(|slot| slot.is_none()) {
        *slot = Some(band);
    } else if let [.., Some(last)] = regions {
        widen(last);
    }
}

#[cfg(test)]
mod sgrp_state_tests {
    use super::*;
    use crate::io::RawButtons;
    use crate::settings::all_setting_descriptors;

    fn idle_controls() -> UIControls {
        UIControls {
            left: ButtonAction::None,
            up: ButtonAction::None,
            right: ButtonAction::None,
            down: ButtonAction::None,
            center: ButtonAction::None,
            a: ButtonAction::None,
            b: ButtonAction::None,
            x: ButtonAction::None,
            y: ButtonAction::None,
            start: ButtonAction::None,
            back: ButtonAction::None,
            encoder: EncoderAction::None,
            raw: RawButtons::default(),
        }
    }

    #[test]
    fn enter_edit_sets_all_fields() {
        let mut s = SgrpState::new();
        let bytes = [b'A'; settings_group_data::EDIT_BYTES_LEN];
        s.enter_edit(42, bytes);
        assert!(s.editing);
        assert_eq!(s.edit_id, 42);
        assert_eq!(s.edit_bytes, bytes);
        assert_eq!(s.edit_cursor, 0);
        assert!(!s.edit_char_selected);
    }

    #[test]
    fn commit_edit_returns_data_and_clears_editing() {
        let mut s = SgrpState::new();
        let bytes = [b'Z'; settings_group_data::EDIT_BYTES_LEN];
        s.enter_edit(7, bytes);
        let (id, out) = s.commit_edit();
        assert!(!s.editing);
        assert_eq!(id, 7);
        assert_eq!(out, bytes);
    }

    #[test]
    fn cancel_edit_clears_editing() {
        let mut s = SgrpState::new();
        s.enter_edit(1, [0; settings_group_data::EDIT_BYTES_LEN]);
        s.cancel_edit();
        assert!(!s.editing);
    }

    #[test]
    fn reset_category_clears_category_and_selected() {
        let mut s = SgrpState::new();
        s.category = Some("foo");
        s.selected = 5;
        s.reset_category();
        assert!(s.category.is_none());
        assert_eq!(s.selected, 0);
    }

    #[test]
    fn enter_category_sets_category_and_resets_selected() {
        let mut s = SgrpState::new();
        s.selected = 3;
        s.enter_category("bar");
        assert_eq!(s.category, Some("bar"));
        assert_eq!(s.selected, 0);
    }

    #[test]
    fn handle_text_edit_back_held_returns_cancelled() {
        let mut s = SgrpState::new();
        s.enter_edit(1, [0; settings_group_data::EDIT_BYTES_LEN]);
        let mut c = idle_controls();
        c.back = ButtonAction::Held;
        let outcome = s.handle_text_edit_input(0, all_setting_descriptors(), c);
        assert!(matches!(outcome, TextEditOutcome::Cancelled));
        assert!(!s.editing);
    }

    #[test]
    fn handle_text_edit_center_held_returns_committed() {
        let mut s = SgrpState::new();
        let bytes = [b'X'; settings_group_data::EDIT_BYTES_LEN];
        s.enter_edit(99, bytes);
        let mut c = idle_controls();
        c.center = ButtonAction::Held;
        let outcome = s.handle_text_edit_input(0, all_setting_descriptors(), c);
        assert!(matches!(outcome, TextEditOutcome::Committed((99, _))));
        assert!(!s.editing);
    }

    #[test]
    fn handle_text_edit_idle_controls_returns_idle() {
        let mut s = SgrpState::new();
        s.enter_edit(0, [0; settings_group_data::EDIT_BYTES_LEN]);
        let outcome = s.handle_text_edit_input(255, all_setting_descriptors(), idle_controls());
        assert!(matches!(outcome, TextEditOutcome::Idle));
    }
}

#[cfg(test)]
mod music_tests {
    use super::*;

    fn track_name(s: &str) -> [u8; FILE_NAME_MAX_LEN] {
        let mut buf = [0u8; FILE_NAME_MAX_LEN];
        buf[..s.len()].copy_from_slice(s.as_bytes());
        buf
    }

    fn renderer_with_tracks(names: &[&str]) -> UiRenderer<1, 1> {
        extern crate std;
        let mut r = UiRenderer::<1, 1>::new(
            std::boxed::Box::leak(std::boxed::Box::default()),
            std::boxed::Box::leak(std::boxed::Box::default()),
            std::boxed::Box::leak(std::boxed::Box::new(ScreenSession::Empty)),
        );
        for (i, name) in names.iter().enumerate() {
            r.music_track_names[i] = track_name(name);
            r.music_track_lens[i] = name.len() as u8;
        }
        r.music_track_count = names.len();
        r
    }

    fn music_controls() -> UIControls {
        crate::io::RadioIOState::<0, 0>::empty().ui
    }

    fn assert_cadence(rate_millihz: u32, frames: u64, low: u64, high_count: u64) {
        let mut cadence = FrameCadence::new(rate_millihz);
        let mut elapsed = 0;
        let mut high_intervals = 0;
        for frame in 0..frames {
            let interval = cadence.next_interval_us();
            let expected_elapsed = (frame + 1) * 1_000_000_000 / u64::from(rate_millihz);
            assert_eq!(interval, expected_elapsed - elapsed);
            assert!(interval == low || interval == low + 1);
            high_intervals += u64::from(interval == low + 1);
            elapsed = expected_elapsed;
        }
        assert_eq!(high_intervals, high_count);
    }

    #[test]
    fn emulator_menu_levels_preview_then_save_once_row_is_left() {
        let mut r = renderer_with_tracks(&[]);
        r.settings_gs.volume = 25;
        r.settings_gs.backlight = 80;
        let menu = Levels {
            volume: 40,
            backlight: 60,
        };
        r.level_preview = Some((1, menu));
        assert_eq!(r.level_override(), Some(menu));
        assert!(
            r.take_pending_setting().is_none(),
            "nothing saved while open"
        );

        r.end_level_preview();
        let (id, bytes) = r.take_pending_setting().unwrap();
        assert_eq!((id, bytes[0]), (GLOBAL_SETTINGS_VOLUME_SETTING_ID, 40));
        let (id, bytes) = r.take_pending_setting().unwrap();
        assert_eq!((id, bytes[0]), (GLOBAL_SETTINGS_BACKLIGHT_SETTING_ID, 60));
        assert_eq!(r.level_override(), Some(menu), "live until saved");
        assert!(r.take_pending_setting().is_none());
        assert_eq!(r.level_override(), None);
    }

    #[test]
    fn fractional_game_cadence_has_exact_pattern_and_resets_on_rate_change() {
        // 60.099 Hz: 48 intervals of 16,639 us and 12 of 16,640 us.
        assert_cadence(60_099, 60, 16_639, 12);

        // PAL 50.007 Hz: 40 intervals of 19,997 us and 10 of 19,998 us.
        let mut cadence = FrameCadence::new(60_099);
        for _ in 0..3 {
            cadence.next_interval_us();
        }
        cadence.set_rate_millihz(50_007);
        assert_eq!(cadence.rate_millihz(), 50_007);
        let mut fresh = FrameCadence::new(50_007);
        for _ in 0..50 {
            assert_eq!(cadence.next_interval_us(), fresh.next_interval_us());
        }
        assert_cadence(50_007, 50, 19_997, 10);
    }

    #[test]
    fn game_frame_interval_defaults_to_none_and_is_page_scoped() {
        let mut r = renderer_with_tracks(&[]);
        for id in supren_games::GameId::ALL {
            r.screen_session.enter_game(id, 0, &r.game_data);
            r.menu_system.current_page = MenuState::GamePlay;
            assert_eq!(r.preferred_game_frame_rate_millihz(), None);
            r.menu_system.current_page = MenuState::Menu;
            assert_eq!(r.preferred_game_frame_rate_millihz(), None);
        }
    }

    #[test]
    fn ink_storage_survives_frames_and_resets_when_stick_page_reopens() {
        let mut r = renderer_with_tracks(&[]);
        r.screen_session
            .enter_game(supren_games::GameId::Snake, 0, &r.game_data);
        r.menu_system.current_page = MenuState::Menu;
        r.update(0, 1);
        assert_eq!(
            r.screen_session.active_game_id(),
            Some(supren_games::GameId::Snake)
        );
        r.menu_system.current_page = MenuState::StickInputs;
        r.update(0, 2);
        r.prepare_strip_frame();
        assert_eq!(r.screen_session.active_game_id(), None);
        let address = r.screen_session.ink().unwrap() as *const _;
        r.screen_session
            .ink_mut()
            .unwrap()
            .step(0.016, [(40.0, 80.0), (200.0, 240.0)]);
        r.update(0, 3);
        r.prepare_strip_frame();
        assert_eq!(r.screen_session.ink().unwrap() as *const _, address);
        let mut pixels = [[[0; 3]; (240) / 2]; 16];
        r.screen_session
            .ink()
            .unwrap()
            .render_rows(&mut pixels, 64, 16);
        let stepped_pixels = pixels;
        r.menu_system.current_page = MenuState::Menu;
        r.update(0, 4);
        r.prepare_strip_frame();
        assert!(r.ink_last_step.is_none());
        r.menu_system.current_page = MenuState::StickInputs;
        r.update(0, 5);
        r.prepare_strip_frame();
        r.screen_session
            .ink()
            .unwrap()
            .render_rows(&mut pixels, 64, 16);
        assert_ne!(pixels, stepped_pixels);
        let mut baseline = crate::ui::ink::Ink::new();
        baseline.reset();
        let mut expected = [[[0; 3]; (240) / 2]; 16];
        baseline.render_rows(&mut expected, 64, 16);
        assert_eq!(pixels, expected);
        r.screen_session
            .enter_game(supren_games::GameId::Mario, 6, &r.game_data);
        r.menu_system.current_page = MenuState::GamePlay;
        r.update(0, 6);
        r.prepare_strip_frame();
        assert!(r.screen_session.ink().is_none());
        assert_eq!(
            r.screen_session.active_game_id(),
            Some(supren_games::GameId::Mario)
        );
        r.menu_system.current_page = MenuState::Menu;
        r.update(0, 7);
        assert_eq!(
            r.screen_session.active_game_id(),
            Some(supren_games::GameId::Mario)
        );
    }

    #[test]
    fn music_list_iterator_caps_entries_and_clears_stale_tracks() {
        let mut r = renderer_with_tracks(&["old.wav"]);
        r.menu_system.current_page = MenuState::Music;
        let name = track_name("new.wav");
        r.update_list(
            core::iter::repeat((&name, 7, 0)).take(FILE_LIST_PAGE_MAX + 1),
            0,
            true,
        );
        assert_eq!(r.music_track_count, FILE_LIST_PAGE_MAX);
        assert!(r.music_track_names.iter().all(|entry| *entry == name));
        assert!(r.music_track_lens.iter().all(|len| *len == 7));
        r.update_list(core::iter::once((&name, 7, 0)), 1, true);
        assert_eq!(r.music_track_count, 1);
        assert_eq!(r.music_track_names[0], name);
        assert!(
            r.music_track_names[1..]
                .iter()
                .all(|entry| *entry == [0; FILE_NAME_MAX_LEN])
        );
        assert!(r.music_track_lens[1..].iter().all(|len| *len == 0));
        r.update_list(core::iter::empty(), 0, true);
        assert_eq!(r.music_track_count, 0);
        assert!(
            r.music_track_names
                .iter()
                .all(|entry| *entry == [0; FILE_NAME_MAX_LEN])
        );
        assert!(r.music_track_lens.iter().all(|len| *len == 0));
    }

    #[test]
    fn profile_name_refresh_matches_zero_padded_table_without_staging() {
        let mut r = renderer_with_tracks(&[]);
        r.profile_names.fill([0xff; 16]);
        let mut expected = [[0; 16]; crate::settings::NUM_PROFILES];
        let bytes = *b"long profile name ignored suffix";
        for (index, name) in expected.iter_mut().enumerate() {
            let source = &bytes[..index % (bytes.len() + 1)];
            let len = source.len().min(name.len());
            name[..len].copy_from_slice(&source[..len]);
            r.update_profile_name(index, source);
        }
        assert_eq!(r.profile_names, expected);
    }

    fn play_path(
        command: PlaybackCommand,
    ) -> ([u8; supren_protocol::file_ops::FILE_PATH_MAX_LEN], usize) {
        match command {
            PlaybackCommand::Play { path, path_len, .. } => (path, path_len),
            _ => panic!("expected Play"),
        }
    }

    #[test]
    fn next_track_wraps_to_first_after_last() {
        let mut r = renderer_with_tracks(&["a.wav", "b.wav", "c.wav"]);
        r.now_playing = NowPlaying::playing(b"c.wav", false);
        let (path, len) = play_path(r.next_track_command_wrapping());
        assert_eq!(&path[..len], b"MUSIC/a.wav");
    }

    #[test]
    fn next_track_advances_by_one() {
        let mut r = renderer_with_tracks(&["a.wav", "b.wav", "c.wav"]);
        r.now_playing = NowPlaying::playing(b"a.wav", false);
        let (path, len) = play_path(r.next_track_command_wrapping());
        assert_eq!(&path[..len], b"MUSIC/b.wav");
    }

    #[test]
    fn next_track_falls_back_to_first_when_current_not_found() {
        let mut r = renderer_with_tracks(&["a.wav", "b.wav"]);
        r.now_playing = NowPlaying::playing(b"missing.wav", false);
        let (path, len) = play_path(r.next_track_command_wrapping());
        assert_eq!(&path[..len], b"MUSIC/a.wav");
    }

    #[test]
    fn next_track_with_no_tracks_falls_back_to_shuffle() {
        let r = renderer_with_tracks(&[]);
        assert!(matches!(
            r.next_track_command_wrapping(),
            PlaybackCommand::ShuffleNext
        ));
    }

    #[test]
    fn previous_track_wraps_from_first_to_last() {
        let mut r = renderer_with_tracks(&["a.wav", "b.wav", "c.wav"]);
        r.now_playing = NowPlaying::playing(b"a.wav", false);
        let (path, len) = play_path(r.previous_track_command_wrapping());
        assert_eq!(&path[..len], b"MUSIC/c.wav");
    }

    #[test]
    fn music_a_resumes_after_stop() {
        let mut r = renderer_with_tracks(&["a.wav"]);
        r.menu_system.goto_page(MenuState::Music);
        r.update_now_playing(NowPlaying::playing(b"a.wav", false));
        r.update_now_playing(NowPlaying::stopped(false));
        let mut controls = music_controls();
        controls.a = ButtonAction::Pressed;

        assert!(r.handle_input(controls));
        assert!(matches!(
            r.take_pending_playback_command(),
            Some(PlaybackCommand::Resume)
        ));
    }

    #[test]
    fn shuffle_all_follows_the_tracks() {
        let mut r = renderer_with_tracks(&["a.wav"]);
        r.menu_system.goto_page(MenuState::Music);
        r.menu_anim = common::MenuAnim::new_at(3, 1);
        let mut controls = music_controls();
        controls.center = ButtonAction::Pressed;

        assert!(r.handle_input(controls));
        assert!(matches!(
            r.take_pending_playback_command(),
            Some(PlaybackCommand::ShuffleNext)
        ));
    }

    #[test]
    fn music_a_stops_a_playing_track() {
        let mut r = renderer_with_tracks(&["a.wav"]);
        r.menu_system.goto_page(MenuState::Music);
        r.update_now_playing(NowPlaying::playing(b"a.wav", false));
        let mut controls = music_controls();
        controls.a = ButtonAction::Pressed;

        assert!(r.handle_input(controls));
        assert!(matches!(
            r.take_pending_playback_command(),
            Some(PlaybackCommand::Stop)
        ));
    }

    #[test]
    fn list_items_open_on_release() {
        let mut r = renderer_with_tracks(&["a.wav"]);
        r.menu_system.goto_page(MenuState::Music);
        r.menu_anim = common::MenuAnim::new_at(3, 0);
        let mut press = music_controls();
        press.center = ButtonAction::Pressed;
        press.raw.center = true;
        assert!(r.handle_input(press));
        assert!(r.confirm_held);
        assert!(r.take_pending_playback_command().is_none());

        let release = music_controls();
        assert!(r.handle_input(release));
        assert!(!r.confirm_held);
        let (path, len) = play_path(r.take_pending_playback_command().unwrap());
        assert_eq!(&path[..len], b"MUSIC/a.wav");
    }

    #[test]
    fn first_row_plays_the_first_track() {
        let mut r = renderer_with_tracks(&["a.wav"]);
        r.menu_system.goto_page(MenuState::Music);
        r.menu_anim = common::MenuAnim::new_at(3, 0);
        let mut controls = music_controls();
        controls.center = ButtonAction::Pressed;

        assert!(r.handle_input(controls));
        let (path, len) = play_path(r.take_pending_playback_command().unwrap());
        assert_eq!(&path[..len], b"MUSIC/a.wav");
    }
}
