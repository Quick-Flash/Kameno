/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Live NES cartridge browser, and the display side of play: the machine
//! runs on the emulator task (`runner`), and drawing packs the lines it
//! queued.

use core::mem::MaybeUninit;
use core::sync::atomic::Ordering::SeqCst;
use embedded_graphics::{
    draw_target::DrawTarget, geometry::Point, prelude::*, primitives::Rectangle, text::Alignment,
};
use multi_mono_font::MultiMonoTextStyle;
use supren_nes::{
    cartridge::Region,
    instance::{HostContext, InitError, Nes},
};
use supren_no_panic::{no_panic, panic_boundary};
use supren_render::Rgb444;

use crate::{
    ScoresMeta,
    gameboy::{
        cart::cache::SectorCache,
        store::{self, LIST_MAX, OpenError, RomFolder, RomLayout, RomName, RomStore},
    },
    input::{ButtonAction, GameControls, RawButtons},
    plugin::{GameData, GamePlugin, GameRequest, SessionContext, StripBuf},
    ui::{
        MenuNav,
        display::{
            ACCENT_TITLE, BODY_FONT, DISPLAY_HEIGHT, DISPLAY_WIDTH, TOKYO_BG, TOKYO_COMMENT,
            TOKYO_FG,
        },
        emu_menu::{self, EmuMenuAction, Levels},
        game_theme::{draw_title_text, fill},
    },
};

use super::{
    NesScratch,
    host::{FIRST_LINE, LAST_LINE, NesHost, Palette, pack_row},
    queue::LineQueue,
    runner,
};

const LIST_ROWS: usize = 18;
const VIEW_HEIGHT: i32 = 224;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    WaitCard,
    List,
    Message(&'static str),
    Playing,
    /// The emulator menu is open; the machine is stopped.
    Paused,
}

/// NES page cache: the measured 64 KiB candidate.
const POOL_BYTES: usize = 64 * 1024;

/// The session's buffers. Any byte pattern is valid.
#[repr(C)]
struct Storage {
    scratch: NesScratch,
    pool: [u8; POOL_BYTES],
}

/// The machine, RAM, audio and cache borrow from `storage`, which the
/// session owns; the session is built in place and never moves. A running
/// machine holds `'static` borrows of `storage` from `start_named` until
/// `drop_vm`.
pub struct NesLive {
    store: Option<&'static dyn RomStore>,
    card_held: bool,
    /// The machine and its host context are initialized in `storage`.
    running: bool,
    current: RomName,
    phase: Phase,
    count: usize,
    selected: usize,
    region: Region,
    palette: Palette,
    /// The runner frame this display frame draws; chosen by its first strip.
    draw_frame: Option<u32>,
    first_draws: u8,
    stamp: u32,
    wake_audio: bool,
    audio_live: bool,
    /// Volume and backlight shown by the menu (`GamesHost::set_levels`).
    pub(crate) levels: Levels,
    menu: MenuNav,
    /// Zeroed and reset by `init_empty`; a running machine borrows from it.
    storage: MaybeUninit<Storage>,
}

// SAFETY: every reference into the scratch points into this session's own
// `storage` (or, in tests, leaked allocations). The VM and host context are
// used by this session or, while published, by the runner alone (`revoke`
// waits for it); the line queue is built for one task on each side.
unsafe impl Send for NesLive {}

impl NesLive {
    /// Writes an idle session at `destination` with zeroed, reset storage.
    ///
    /// # Safety
    /// `destination` must be valid for writes and aligned.
    #[no_panic]
    unsafe fn init_empty(destination: *mut Self) {
        // SAFETY: per the caller; `init_fields!` writes every field but
        // `storage`, which is initialized below.
        unsafe {
            crate::plugin::init_fields!(destination, NesLive {
                store: None,
                card_held: false,
                running: false,
                current: RomName::EMPTY,
                phase: Phase::Message("NES needs session scratch"),
                count: 0,
                selected: 0,
                region: Region::Ntsc,
                palette: Palette::new(),
                draw_frame: None,
                first_draws: 0,
                stamp: 0,
                wake_audio: false,
                audio_live: false,
                levels: Levels { volume: 0, backlight: 0 },
                menu: MenuNav::new(),
            } in_place { storage });
            let storage = core::ptr::addr_of_mut!((*destination).storage).cast::<Storage>();
            // SAFETY: zero bytes are valid `Storage` (see its docs); `reset`
            // then sets the empty values.
            storage.write_bytes(0, 1);
            (*storage).scratch.reset();
        }
    }

    /// Whole-session value, for the test harness.
    #[cfg(test)]
    #[no_panic]
    fn empty() -> Self {
        let mut session = MaybeUninit::uninit();
        // SAFETY: `init_empty` initializes every field.
        unsafe {
            Self::init_empty(session.as_mut_ptr());
            session.assume_init()
        }
    }

    /// The machine's slot in `storage`.
    #[no_panic]
    fn vm_slot(&mut self) -> &mut MaybeUninit<Nes<'static, NesHost>> {
        // SAFETY: `init_empty` initialized `storage`. Only this field is
        // borrowed, so the emulator's other borrows stay valid.
        unsafe { &mut *core::ptr::addr_of_mut!((*self.storage.as_mut_ptr()).scratch.vm) }
    }

    /// The host context's slot in `storage`.
    #[no_panic]
    fn host_slot(&mut self) -> &mut MaybeUninit<HostContext<NesHost>> {
        // SAFETY: as for `vm_slot`.
        unsafe { &mut *core::ptr::addr_of_mut!((*self.storage.as_mut_ptr()).scratch.host) }
    }

    /// Lends `storage`, reset, to a new machine for as long as it runs.
    ///
    /// # Safety
    /// No machine may be running: the borrows must have ended (`drop_vm`).
    /// The caller must keep them within the machine's life, and `storage`
    /// must not move (the session is built in place).
    #[no_panic]
    unsafe fn lend(&mut self) -> (&'static mut NesScratch, &'static mut [u8; POOL_BYTES]) {
        let storage = self.storage.as_mut_ptr();
        // SAFETY: `init_empty` initialized `storage`; per the caller, no
        // other borrow of it is live, and the two fields are disjoint.
        let (scratch, pool) = unsafe {
            (
                &mut *core::ptr::addr_of_mut!((*storage).scratch),
                &mut *core::ptr::addr_of_mut!((*storage).pool),
            )
        };
        scratch.reset();
        pool.fill(0);
        (scratch, pool)
    }

    #[no_panic]
    fn refresh_list(&mut self) {
        let Some(store) = self.store else {
            self.phase = Phase::Message("SD card unavailable");
            return;
        };
        let listed = store::list_roms(store, RomFolder::Nes, roms_mut(&mut self.storage));
        super::diag::listed(listed);
        self.phase = match listed {
            None => Phase::Message("No /NES folder on the SD card"),
            Some(0) => Phase::Message("No .nes files in /NES"),
            Some(count) => {
                self.count = count.min(LIST_MAX);
                self.selected = self.selected.min(self.count - 1);
                Phase::List
            }
        };
        self.stamp = self.stamp.wrapping_add(1);
    }

    #[no_panic]
    fn selected_name(&mut self) -> Option<RomName> {
        roms(&self.storage).get(self.selected).copied()
    }

    #[no_panic]
    fn start_named(&mut self, name: RomName) {
        if self.running && !self.save_battery() {
            self.phase = Phase::Message("Battery save failed; retry exit");
            self.stamp = self.stamp.wrapping_add(1);
            return;
        }
        super::diag::starting();
        self.drop_vm();
        let mut name = name;
        let request = super::diag::parse_request(&mut name);
        let Some(store) = self.store else {
            self.phase = Phase::Message("SD card unavailable");
            return;
        };
        let mut layout = RomLayout {
            len: 0,
            extents: [store::Extent::default(); store::EXTENTS_MAX],
            extent_count: 0,
        };
        if let Err(error) = store::open_rom(store, RomFolder::Nes, &name, &mut layout) {
            let message = match error {
                OpenError::NotFound => "ROM file not found",
                OpenError::Fragmented => "ROM file is fragmented: copy it again",
                OpenError::Io => "SD card read failed",
            };
            super::diag::opened(name.as_str(), false, 0);
            super::diag::error(name.as_str(), message);
            self.phase = Phase::Message(message);
            return;
        }
        super::diag::opened(name.as_str(), true, layout.extent_count);
        super::diag::phase(name.as_str(), "session");
        // SAFETY: `drop_vm` above ended every borrow; `storage` is fixed, and
        // `drop_vm` ends the machine before they are lent again.
        let (scratch, pool) = unsafe { self.lend() };
        let NesScratch {
            vm,
            host: host_slot,
            cache_tables,
            prg_ram,
            chr_ram,
            audio_samples,
            audio,
            profiler,
            queue,
            ..
        } = scratch;
        let audio = &*audio;
        let queue = &*queue;
        let (pool, chr_ram) = board_chr_ram(store, &layout, pool, chr_ram);
        let mut cache = SectorCache::new(pool, cache_tables, store, super::diag::card_read);
        cache.configure_rom(layout);
        if cache.configure_ram(0, None).is_err() {
            super::diag::error(name.as_str(), "ROM cache does not fit");
            self.phase = Phase::Message("ROM cache does not fit");
            return;
        }
        super::diag::phase(name.as_str(), "cache-ready");
        let host = NesHost::new(cache, prg_ram, chr_ram, audio_samples, audio, queue);
        let context_ptr = host_slot.as_mut_ptr();
        // SAFETY: host_slot is exclusively leased static scratch and uninitialized.
        unsafe { context_ptr.write(HostContext::new(host)) };
        // SAFETY: scratch lease keeps host context initialized and unmoved until VM drop.
        let context: &'static HostContext<NesHost> = unsafe { &*context_ptr };
        super::diag::phase(name.as_str(), "before-core-init");
        let nes = match unsafe { init_core(vm, context) } {
            Ok(nes) => {
                super::diag::phase(name.as_str(), "core-ready");
                nes
            }
            Err(error) => {
                super::diag::error(name.as_str(), init_error(error));
                // SAFETY: failed init leaves vm uninitialized and host is initialized.
                unsafe { host_slot.assume_init_drop() };
                *host_slot = MaybeUninit::uninit();
                self.phase = Phase::Message(init_error(error));
                return;
            }
        };
        let battery_len = super::battery::battery_len(nes);
        super::diag::phase(name.as_str(), "battery-load");
        if battery_len != 0
            && let Err(error) = super::battery::load(nes, store, &name)
        {
            super::diag::error(name.as_str(), error.message());
            // SAFETY: no VM reference remains; host outlived VM teardown.
            unsafe { vm.assume_init_drop() };
            // SAFETY: initialized host context has no remaining VM borrow.
            unsafe { host_slot.assume_init_drop() };
            *host_slot = MaybeUninit::uninit();
            self.phase = Phase::Message(error.message());
            return;
        }
        let (mapper, region) = cartridge_info(nes);
        self.region = region;
        self.palette.set_region(self.region);
        super::diag::started(
            name.as_str(),
            mapper,
            match self.region {
                Region::Ntsc => "NTSC",
                Region::Pal => "PAL",
            },
            request,
        );
        self.current = name;
        super::diag::phase(name.as_str(), "started");
        let _ = nes;
        self.running = true;
        self.phase = Phase::Playing;
        self.draw_frame = None;
        self.first_draws = 0;
        crate::gameboy::audio::start(audio);
        self.audio_live = true;
        self.wake_audio = true;
        self.stamp = self.stamp.wrapping_add(1);
        runner::publish(vm.as_mut_ptr(), profiler);
    }

    #[no_panic]
    fn save_battery(&mut self) -> bool {
        let Some(store) = self.store else {
            return false;
        };
        if !self.running {
            return false;
        }
        let current = self.current;
        let vm_slot = self.vm_slot();
        runner::RUNNER.revoke(vm_slot.as_mut_ptr());
        // SAFETY: `running` is set only after successful initialization; the
        // session keeps its storage fixed until drop_vm, and the runner has
        // let go of it.
        let nes = unsafe { vm_slot.assume_init_mut() };
        if let Err(error) = super::battery::save(nes, store, &current) {
            super::diag::error(current.as_str(), error.message());
            return false;
        }
        true
    }

    #[no_panic]
    fn drop_vm(&mut self) {
        super::diag::stopping();
        if self.audio_live {
            crate::gameboy::audio::stop();
            self.audio_live = false;
        }
        if self.running {
            let vm_slot = self.vm_slot();
            runner::RUNNER.revoke(vm_slot.as_mut_ptr());
            // SAFETY: `running` means init_in_place initialized this VM,
            // and the runner has let go of it.
            unsafe { vm_slot.assume_init_drop() };
            let host_slot = self.host_slot();
            // SAFETY: VM teardown ended its borrow before HostContext drop.
            unsafe { host_slot.assume_init_drop() };
            *host_slot = MaybeUninit::uninit();
            self.running = false;
        }
    }

    #[no_panic]
    fn release_session(&mut self) {
        self.drop_vm();
        if self.card_held {
            store::release_card();
            self.card_held = false;
        }
    }

    /// The selected level row and the menu's levels, while the menu is
    /// open on a level row.
    #[no_panic]
    pub(crate) fn menu_levels(&self) -> Option<(usize, Levels)> {
        if self.phase != Phase::Paused {
            return None;
        }
        emu_menu::level_row(&self.menu).map(|row| (row, self.levels))
    }

    /// Opens the emulator menu, stopping the machine and its sound.
    #[no_panic]
    fn pause(&mut self) {
        let vm_slot = self.vm_slot();
        runner::RUNNER.revoke(vm_slot.as_mut_ptr());
        if self.audio_live {
            crate::gameboy::audio::stop();
            self.audio_live = false;
        }
        runner::BUTTONS.store(0, SeqCst);
        self.menu.reset();
        self.phase = Phase::Paused;
        self.stamp = self.stamp.wrapping_add(1);
    }

    /// Closes the menu and runs the machine again.
    #[no_panic]
    fn resume(&mut self) {
        let storage = self.storage.as_ptr();
        // SAFETY: `init_empty` initialized `storage`, which stays put for
        // the session's life (built in place); the machine borrows the ring
        // shared too, and `drop_vm` stops the stream before it is lent again.
        let ring = unsafe { &*core::ptr::addr_of!((*storage).scratch.audio) };
        crate::gameboy::audio::start(ring);
        self.audio_live = true;
        self.wake_audio = true;
        self.phase = Phase::Playing;
        self.draw_frame = None;
        self.first_draws = 0;
        self.stamp = self.stamp.wrapping_add(1);
        // The runner keeps the profiler it was first published with.
        let vm_slot = self.vm_slot();
        runner::RUNNER.publish(vm_slot.as_mut_ptr());
    }

    #[no_panic]
    fn leave(&mut self) -> GameRequest {
        if self.running && !self.save_battery() {
            self.phase = Phase::Message("Battery save failed; retry exit");
            self.stamp = self.stamp.wrapping_add(1);
            return GameRequest::None;
        }
        self.release_session();
        GameRequest::Quit
    }

    #[no_panic]
    fn render_menu<D>(&mut self, target: &mut D)
    where
        D: DrawTarget<Color = Rgb444>,
    {
        Rectangle::new(
            Point::zero(),
            Size::new(DISPLAY_WIDTH as u32, DISPLAY_HEIGHT as u32),
        )
        .into_styled(fill(TOKYO_BG))
        .draw(target)
        .ok();
        draw_title_text(target, "NINTENDO NES", 34, TOKYO_FG);
        let body = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
        let dim = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
        let accent = MultiMonoTextStyle::new(BODY_FONT, ACCENT_TITLE);
        let center = |y| Point::new(DISPLAY_WIDTH / 2, y);
        match self.phase {
            Phase::WaitCard => draw_text(
                target,
                "Waiting for the SD card...",
                center(150),
                body,
                Alignment::Center,
            ),
            Phase::Message(message) => {
                draw_text(target, message, center(150), body, Alignment::Center);
                draw_text(
                    target,
                    "Copy ROMs to /NES over USB",
                    center(170),
                    dim,
                    Alignment::Center,
                );
            }
            Phase::List => {
                let selected = self.selected;
                let count = self.count;
                {
                    let roms = roms(&self.storage);
                    let first = selected
                        .saturating_sub(LIST_ROWS / 2)
                        .min(count.saturating_sub(LIST_ROWS));
                    for (row, (index, name)) in roms
                        .iter()
                        .enumerate()
                        .take(count)
                        .skip(first)
                        .take(LIST_ROWS)
                        .enumerate()
                    {
                        let style = if index == selected { accent } else { body };
                        let mut line = NesLine::new();
                        line.push(if index == selected { "> " } else { "  " })
                            .push(name.as_str());
                        draw_text(
                            target,
                            line.as_str(),
                            Point::new(6, 62 + row as i32 * 13),
                            style,
                            Alignment::Left,
                        );
                    }
                }
            }
            Phase::Playing | Phase::Paused => {}
        }
        draw_text(
            target,
            "A: play   back: quit",
            center(312),
            dim,
            Alignment::Center,
        );
    }
}

/// The session's ROM list.
#[no_panic]
fn roms(storage: &MaybeUninit<Storage>) -> &[RomName; LIST_MAX] {
    // SAFETY: `init_empty` initialized `storage`. Only this field is
    // borrowed, so the emulator's borrows of the rest stay valid.
    unsafe { &*core::ptr::addr_of!((*storage.as_ptr()).scratch.roms) }
}

#[no_panic]
fn roms_mut(storage: &mut MaybeUninit<Storage>) -> &mut [RomName; LIST_MAX] {
    // SAFETY: as for `roms`.
    unsafe { &mut *core::ptr::addr_of_mut!((*storage.as_mut_ptr()).scratch.roms) }
}

/// Lines from the runner to `draw_raw`.
#[no_panic]
fn queue(storage: &MaybeUninit<Storage>) -> &LineQueue {
    // SAFETY: as for `roms`; the runner shares the queue through its own
    // `&'static` borrow (it is built for one task on each side).
    unsafe { &*core::ptr::addr_of!((*storage.as_ptr()).scratch.queue) }
}

#[no_panic]
fn init_error(error: InitError) -> &'static str {
    match error {
        InitError::Header(_) => "Bad NES ROM header",
        InitError::UnsupportedMapper(_) | InitError::UnsupportedBoard => "Cartridge not supported",
        InitError::InsufficientRam => "Not enough NES session memory",
        InitError::AlreadyInitialized => "NES storage already initialized",
    }
}

impl GamePlugin for NesLive {
    // In-place construction: the session's buffers are written straight into
    // the session slot and never become a constructor temporary.
    const SESSION_ENTRY_STACK_BYTES: usize = 8 * 1024;
    const DISPLAY_NAME: &'static str = "NES";
    const SCORES_META: ScoresMeta = ScoresMeta {
        header: b"",
        sub_unit: "",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];
    const RAM_CODE: Option<crate::ram_code::RamCode> = Some(crate::ram_code::RamCode::Nes);
    type Options = ();
    type Scores = ();
    type Save = ();

    /// Whole-session value: for host-side construction only.
    #[no_panic]
    fn new_session(ctx: SessionContext, data: &GameData<Self>) -> Self {
        let mut session = MaybeUninit::uninit();
        // SAFETY: `init_session` initializes every field but `storage`,
        // which is `MaybeUninit`.
        unsafe {
            Self::init_session(session.as_mut_ptr(), ctx, data);
            session.assume_init()
        }
    }

    #[inline(never)]
    #[no_panic]
    unsafe fn init_session(destination: *mut Self, _ctx: SessionContext, _data: &GameData<Self>) {
        // SAFETY: the caller provides aligned, writable storage for Self that
        // stays put for the session's life; `init_empty` initializes every
        // field but `storage`, which is `MaybeUninit`.
        let this = unsafe {
            Self::init_empty(destination);
            &mut *destination
        };
        this.store = store::rom_store();
        this.phase = if this.store.is_none() {
            Phase::Message("SD card unavailable")
        } else {
            Phase::WaitCard
        };
    }

    #[no_panic]
    fn handle_input(
        &mut self,
        c: &GameControls,
        _data: &mut GameData<Self>,
    ) -> (bool, GameRequest) {
        match self.phase {
            Phase::Playing => {
                if c.center == ButtonAction::Pressed {
                    self.pause();
                    return (true, GameRequest::None);
                }
                runner::BUTTONS.store(controller_buttons(c.raw), SeqCst);
                (false, GameRequest::None)
            }
            Phase::Paused => {
                let before = self.menu.sel;
                let request = match emu_menu::handle_input(c, &mut self.menu, &mut self.levels) {
                    Some(EmuMenuAction::Resume) => {
                        self.resume();
                        GameRequest::None
                    }
                    Some(EmuMenuAction::Quit) => self.leave(),
                    // `levels` changed; the renderer previews it, and saves
                    // it when the row is left.
                    Some(EmuMenuAction::Volume(_) | EmuMenuAction::Backlight(_)) => {
                        GameRequest::None
                    }
                    None if self.menu.sel == before => return (false, GameRequest::None),
                    None => GameRequest::None,
                };
                self.stamp = self.stamp.wrapping_add(1);
                (true, request)
            }
            Phase::List => {
                if c.cancel_pressed() {
                    return (true, self.leave());
                }
                if c.menu_previous() {
                    self.selected = if self.selected == 0 {
                        self.count.saturating_sub(1)
                    } else {
                        self.selected - 1
                    };
                } else if c.menu_next() {
                    self.selected = if self.selected + 1 >= self.count {
                        0
                    } else {
                        self.selected + 1
                    };
                } else if c.confirm_pressed() || c.a == ButtonAction::Pressed {
                    if let Some(name) = self.selected_name() {
                        self.start_named(name);
                    }
                } else {
                    return (false, GameRequest::None);
                }
                self.stamp = self.stamp.wrapping_add(1);
                (true, GameRequest::None)
            }
            Phase::WaitCard | Phase::Message(_) => {
                if c.cancel_pressed() {
                    return (true, self.leave());
                }
                (false, GameRequest::None)
            }
        }
    }

    #[no_panic]
    fn tick(&mut self, _now_ms: u64, _data: &mut GameData<Self>) -> GameRequest {
        match self.phase {
            Phase::WaitCard => {
                if self.store.is_some_and(store::acquire_card) {
                    self.card_held = true;
                    if let Some(name) = store::take_rom_request(RomFolder::Nes) {
                        super::diag::autostart(name.as_str(), None);
                        self.refresh_list();
                        self.start_named(name);
                    } else {
                        self.refresh_list();
                    }
                }
            }
            Phase::List | Phase::Message(_) => {
                if let Some(name) = store::take_rom_request(RomFolder::Nes) {
                    super::diag::autostart(name.as_str(), None);
                    self.refresh_list();
                    self.start_named(name);
                }
            }
            Phase::Playing => {
                self.stamp = self.stamp.wrapping_add(1);
                super::diag::tick(self.current.as_str());
            }
            Phase::Paused => {}
        }
        GameRequest::None
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        false
    }

    #[no_panic]
    fn visual_key(&self, _now_ms: u64) -> u64 {
        u64::from(self.stamp)
    }

    #[no_panic]
    fn stamp(&self) -> u32 {
        self.stamp
    }

    #[no_panic]
    fn take_audio_event(&mut self) -> Option<crate::GameAudioEvent> {
        core::mem::take(&mut self.wake_audio).then_some(crate::GameAudioEvent::NesStream)
    }

    #[no_panic]
    fn content_rows(&self, display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        if self.phase != Phase::Playing || self.first_draws == 0 {
            return None;
        }
        let top = (display_h - VIEW_HEIGHT) / 2;
        let _ = display_w;
        Some((top, top + VIEW_HEIGHT))
    }

    #[no_panic]
    fn preferred_frame_rate_millihz(&self) -> Option<u32> {
        (self.phase == Phase::Playing).then_some(match self.region {
            Region::Ntsc => 60_099,
            Region::Pal => 50_007,
        })
    }

    #[no_panic]
    fn prepare_draw(&mut self) {
        if self.phase == Phase::Playing {
            self.draw_frame = None;
            self.first_draws = self.first_draws.saturating_add(1);
            // Normally the last line requested the next frame; this restarts
            // the runner when that line never came (dropped, or a stall).
            if runner::idle() && queue(&self.storage).is_empty() {
                runner::request_frame();
            }
        }
    }

    #[no_panic]
    fn draw<D>(
        &mut self,
        target: &mut D,
        _needs_full: bool,
        _back_idx: usize,
        _data: &GameData<Self>,
    ) -> bool
    where
        D: DrawTarget<Color = Rgb444> + supren_render::RawPixelBytes,
    {
        match self.phase {
            Phase::Playing => return false,
            Phase::Paused => emu_menu::render(target, self.menu.sel, self.levels),
            _ => self.render_menu(target),
        }
        true
    }

    /// Composes and packs this strip's rows from the line jobs the runner
    /// queued, oldest first. When a newer frame reaches the head of the
    /// queue, the rest of the current one is gone (dropped while the queue
    /// was full), so drawing moves on to the newer frame: otherwise its lines
    /// would block the queue and every later frame would lose most of its
    /// rows. A row whose line is missing (dropped, or not yet run when the
    /// wait gave up) keeps its previous contents.
    #[no_panic]
    fn draw_raw(&mut self, mut buf: StripBuf<'_>, _data: &GameData<Self>) -> bool {
        if self.phase != Phase::Playing {
            return true;
        }
        let top = (buf.display_h - VIEW_HEIGHT) / 2;
        buf.letterbox(0, top, buf.display_w, VIEW_HEIGHT);
        let queue = queue(&self.storage);
        if self.draw_frame.is_none() {
            queue.draw_begin();
            self.draw_frame = queue.peek().map(|line| line.frame);
            #[cfg(feature = "nes-diagnostics")]
            if let Some(frame) = self.draw_frame {
                super::diag::shown_frame(frame);
            }
        }
        let Some(mut frame) = self.draw_frame else {
            return true;
        };
        #[cfg(feature = "nes-diagnostics")]
        let pack_t0 = embassy_time::Instant::now();
        let first = i32::from(FIRST_LINE) + buf.window_y0 - top;
        for (y, row) in (first..).zip(buf.rows.iter_mut()) {
            if y < i32::from(FIRST_LINE) {
                continue;
            }
            if y >= i32::from(LAST_LINE) {
                break;
            }
            while let Some(line) = queue.peek() {
                let mut age = line.frame.wrapping_sub(frame) as i32;
                if age > 0 {
                    frame = line.frame;
                    self.draw_frame = Some(frame);
                    #[cfg(feature = "nes-diagnostics")]
                    super::diag::shown_frame(frame);
                    age = 0;
                }
                if age < 0 || (age == 0 && i32::from(line.y) < y) {
                    queue.pop();
                    continue;
                }
                #[cfg(feature = "nes-diagnostics")]
                super::diag::row_drawn(age == 0 && i32::from(line.y) == y);
                if age == 0 && i32::from(line.y) == y {
                    if line.y == LAST_LINE - 1 {
                        runner::request_frame();
                    }
                    let mut indices = [0; 256];
                    supren_nes::nes::render_line_job(&line.job, &mut indices);
                    if let Some(visible) = indices[8..].first_chunk() {
                        pack_row(row, self.palette.colors(line.job.mask), visible);
                    }
                    queue.pop();
                }
                break;
            }
        }
        #[cfg(feature = "nes-diagnostics")]
        super::diag::pack_end_time(pack_t0.elapsed().as_micros() as u32);
        true
    }
}

/// The CHR RAM the cartridge's board needs: the session's 8 KiB, or, for
/// boards with more (up to `cartridge::CHR_RAM_MAX`), a zeroed tail of the
/// page pool, which the ROM cache then does without. Falls back to 8 KiB when
/// the header cannot be read; core initialization reports a bad header.
#[no_panic]
fn board_chr_ram(
    store: &'static dyn RomStore,
    layout: &RomLayout,
    pool: &'static mut [u8],
    chr_ram: &'static mut [u8; super::host::CHR_RAM_BYTES],
) -> (&'static mut [u8], &'static mut [u8]) {
    let mut sector = [0u8; store::SECTOR];
    let needed = layout
        .lba(0)
        .filter(|&lba| store::read_card(store, lba, &mut sector))
        .map_or(0, |_| chr_ram_needed(&sector, layout.len as usize));
    if needed <= chr_ram.len() || needed > pool.len() {
        return (pool, chr_ram);
    }
    let split = pool.len() - needed;
    if pool.split_at_mut_checked(split).is_none() {
        return (pool, chr_ram);
    }
    let (pool, tail) = pool.split_at_mut(split);
    tail.fill(0);
    (pool, tail)
}

/// CHR RAM bytes the header in `sector` asks for, 0 when it has CHR ROM or
/// does not parse.
#[no_panic]
fn chr_ram_needed(sector: &[u8], rom_len: usize) -> usize {
    supren_nes::cartridge::parse(sector, rom_len)
        .ok()
        .filter(|info| info.chr_rom_bytes == 0)
        .map_or(0, |info| info.chr_ram_bytes)
}

/// The loaded cartridge's mapper number and region.
#[no_panic]
fn cartridge_info(nes: &Nes<'_, NesHost>) -> (u16, Region) {
    nes.cartridge_info()
        .map_or((0, Region::Ntsc), |info| (info.mapper, info.region))
}

/// Starts the core on `vm`.
///
/// # Safety
/// `vm` is uninitialized and `context` outlives the machine.
#[panic_boundary(reason = "initializes the supren-nes core")]
unsafe fn init_core<'a>(
    vm: &'a mut MaybeUninit<Nes<'static, NesHost>>,
    context: &'static HostContext<NesHost>,
) -> Result<&'a mut Nes<'static, NesHost>, InitError> {
    // SAFETY: the caller's contract.
    unsafe { Nes::init_in_place(vm, context) }
}

/// Core serializes controller 1 from bit 15 (A) through bit 8 (Right).
#[no_panic]
fn controller_buttons(raw: RawButtons) -> u16 {
    (u16::from(raw.a) << 15)
        | (u16::from(raw.b) << 14)
        | (u16::from(raw.back) << 13)
        | (u16::from(raw.center || raw.start) << 12)
        | (u16::from(raw.up) << 11)
        | (u16::from(raw.down) << 10)
        | (u16::from(raw.left) << 9)
        | (u16::from(raw.right) << 8)
}

#[cfg(test)]
mod control_tests {
    use super::*;

    #[test]
    fn center_opens_the_menu_whose_items_resume_adjust_and_quit() {
        let mut live = NesLive::empty();
        live.phase = Phase::Playing;
        live.levels = Levels {
            volume: 25,
            backlight: 80,
        };
        let center = GameControls {
            center: ButtonAction::Pressed,
            raw: RawButtons {
                center: true,
                ..RawButtons::default()
            },
            ..GameControls::default()
        };
        let press = |c: GameControls| GameControls {
            raw: RawButtons::default(),
            ..c
        };
        let down = press(GameControls {
            down: ButtonAction::Pressed,
            ..GameControls::default()
        });
        let right = press(GameControls {
            right: ButtonAction::Pressed,
            ..GameControls::default()
        });
        let mut data = GameData::<NesLive>::default();
        let (changed, request) = live.handle_input(&center, &mut data);
        assert!(changed);
        assert!(matches!(request, GameRequest::None));
        assert!(matches!(live.phase, Phase::Paused));

        live.handle_input(&down, &mut data);
        live.handle_input(&right, &mut data);
        live.handle_input(&down, &mut data);
        live.handle_input(&right, &mut data);
        assert_eq!(
            live.levels,
            Levels {
                volume: 30,
                backlight: 85
            }
        );
        live.handle_input(&down, &mut data);
        let (_, request) = live.handle_input(&center, &mut data);
        assert!(matches!(request, GameRequest::Quit));
    }

    #[test]
    fn radio_buttons_reach_controller_one_in_serial_order() {
        let buttons = [
            RawButtons {
                a: true,
                ..RawButtons::default()
            },
            RawButtons {
                b: true,
                ..RawButtons::default()
            },
            RawButtons {
                back: true,
                ..RawButtons::default()
            },
            RawButtons {
                center: true,
                ..RawButtons::default()
            },
            RawButtons {
                up: true,
                ..RawButtons::default()
            },
            RawButtons {
                down: true,
                ..RawButtons::default()
            },
            RawButtons {
                left: true,
                ..RawButtons::default()
            },
            RawButtons {
                right: true,
                ..RawButtons::default()
            },
        ];
        for (index, raw) in buttons.into_iter().enumerate() {
            assert_eq!(controller_buttons(raw), 0x8000 >> index);
        }
        assert_eq!(controller_buttons(RawButtons::default()), 0);
        assert_eq!(
            controller_buttons(RawButtons {
                start: true,
                ..RawButtons::default()
            }),
            0x1000
        );
    }
}

#[cfg(test)]
mod plugin_bench_tests {
    extern crate std;

    use super::*;
    use core::mem::MaybeUninit;
    use std::{boxed::Box, vec};
    use supren_nes::{
        bench::{self, BenchCase, BenchHost},
        instance::{Host, HostContext},
    };

    use crate::{
        gameboy::audio::{self, GbVoice},
        nes::host::CHR_RAM_BYTES,
        plugin::GameData,
    };

    const CACHE_BYTES: usize = 64 * 1024;
    const STRIP_ROWS: usize = 32;
    const DISPLAY_HEIGHT: i32 = 320;
    const FRAMES: usize = 6;

    struct MemoryStore {
        bytes: &'static [u8],
    }

    impl RomStore for MemoryStore {
        fn acquire(&self) -> bool {
            true
        }
        fn list(&self, _: RomFolder, _: &mut [RomName]) -> Option<usize> {
            Some(0)
        }
        fn open(&self, _: RomFolder, _: &RomName, layout: &mut RomLayout) -> Result<(), OpenError> {
            *layout = layout_for(self.bytes.len());
            Ok(())
        }
        fn read_sectors(&self, lba: u32, out: &mut [u8]) -> bool {
            let start = lba as usize * store::SECTOR;
            for (offset, byte) in out.iter_mut().enumerate() {
                *byte = self.bytes.get(start + offset).copied().unwrap_or(0);
            }
            true
        }
        fn write_sectors(&self, _: u32, _: &[u8]) -> bool {
            false
        }
        fn open_save(
            &self,
            _: RomFolder,
            _: &RomName,
            _: u32,
            _: &mut RomLayout,
        ) -> Result<(), OpenError> {
            Err(OpenError::NotFound)
        }
    }

    fn layout_for(len: usize) -> RomLayout {
        let mut layout = RomLayout {
            len: len as u32,
            extents: [store::Extent::default(); store::EXTENTS_MAX],
            extent_count: 1,
        };
        layout.extents[0] = store::Extent {
            file_sector: 0,
            lba: 0,
            sectors: len.div_ceil(store::SECTOR) as u32,
        };
        layout
    }

    #[test]
    fn boards_with_more_chr_ram_take_it_from_the_pool_tail() {
        for (mapper, expected) in [(0u8, CHR_RAM_BYTES), (13, 16 * 1024)] {
            // iNES 1: one 16 KiB PRG bank, no CHR ROM (so CHR RAM).
            let mut rom = vec![0u8; 16 + 16 * 1024];
            rom[..4].copy_from_slice(b"NES");
            rom[4] = 1;
            rom[6] = mapper << 4;
            let len = rom.len();
            let store: &'static MemoryStore = Box::leak(Box::new(MemoryStore {
                bytes: Box::leak(rom.into_boxed_slice()),
            }));
            let pool = Box::leak(vec![0xa5u8; CACHE_BYTES].into_boxed_slice());
            let session = Box::leak(Box::new([0x5au8; CHR_RAM_BYTES]));
            let (pool, chr_ram) = board_chr_ram(store, &layout_for(len), pool, session);
            assert_eq!(chr_ram.len(), expected, "mapper {mapper}");
            if expected > CHR_RAM_BYTES {
                assert_eq!(pool.len(), CACHE_BYTES - expected, "pool gives up the tail");
                assert!(
                    chr_ram.iter().all(|&byte| byte == 0),
                    "borrowed CHR RAM is zeroed"
                );
            } else {
                assert_eq!(pool.len(), CACHE_BYTES, "8 KiB boards keep the whole pool");
            }
        }
    }

    struct Harness {
        live: Box<NesLive>,
    }

    impl Harness {
        fn new(case: BenchCase) -> Self {
            let mut source = BenchHost::new(case);
            let mut bytes = vec![0; source.rom_len() as usize];
            for (offset, byte) in bytes.iter_mut().enumerate() {
                *byte = source.rom_read(offset as u32);
            }
            let store: &'static MemoryStore = Box::leak(Box::new(MemoryStore {
                bytes: Box::leak(bytes.into_boxed_slice()),
            }));
            // Boxed before the machine starts: it borrows from the session's
            // storage, so the session must not move afterwards.
            let mut live = Box::<NesLive>::new_uninit();
            // SAFETY: `init_empty` initializes every field.
            let mut live = unsafe {
                NesLive::init_empty(live.as_mut_ptr());
                live.assume_init()
            };
            live.store = Some(store);
            live.start_named(RomName::new(b"bench.nes").unwrap());
            assert!(matches!(live.phase, Phase::Playing));
            Self { live }
        }

        fn nes(&mut self) -> &mut Nes<'static, NesHost> {
            let slot = self.live.vm_slot();
            // SAFETY: `start_named` initialized this slot, and the harness
            // keeps the session alive and in place.
            unsafe { slot.assume_init_mut() }
        }
    }

    impl Drop for Harness {
        fn drop(&mut self) {
            self.live.drop_vm();
        }
    }

    fn live_state_digest(vm: &Nes<'_, NesHost>) -> u32 {
        let host_ref = vm.host();
        let host = host_ref.test_trace();
        let context = vm.context();
        let cpu = &context.cpu;
        let mut hash = host.digest();
        for value in [
            host.audio_hash,
            host.audio_samples,
            host.frames,
            host.lines,
            u32::from(cpu.pc),
            u32::from(cpu.cycles),
        ] {
            for byte in value.to_le_bytes() {
                hash = (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
            }
        }
        for byte in [cpu.a, cpu.x, cpu.y, cpu.sp, cpu.status.bits()] {
            hash = (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
        }
        for &byte in &context.cpu_ram[..256] {
            hash = (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
        }
        hash
    }

    #[test]
    fn draw_packs_queued_lines_into_their_rows_and_catches_up_to_newer_frames() {
        // Starting a session resets the shared audio ring.
        let _audio_guard = audio::TEST_AUDIO_LOCK.lock().unwrap();
        let mut plugin = Harness::new(BenchCase::BusyBg);
        // SAFETY: the boxed session outlives this test and does not move.
        let queue: &LineQueue = unsafe { &*(queue(&plugin.live.storage) as *const LineQueue) };
        let data = GameData::<NesLive>::default();
        let colors = *Palette::new().colors(0);
        let line_of = |value: u8| supren_nes::output::LineJob::backdrop(value, 0);
        let expected_row = |value: u8| {
            let mut row: supren_render::PixelRow = [[0; 3]; 120];
            pack_row(&mut row, &colors, &[value & 63; 240]);
            row
        };
        const UNTOUCHED: supren_render::PixelRow = [[0xa5; 3]; 120];
        let top = (DISPLAY_HEIGHT - VIEW_HEIGHT) / 2;
        let draw = |plugin: &mut Harness| {
            let mut rows = [UNTOUCHED; 4];
            plugin.live.prepare_draw();
            let strip = StripBuf {
                rows: &mut rows,
                window_y0: top,
                display_w: 240,
                display_h: DISPLAY_HEIGHT,
                back_idx: 0,
            };
            assert!(plugin.live.draw_raw(strip, &data));
            rows
        };

        queue.frame_begin();
        queue.push(5, 8, &line_of(1));
        queue.push(5, 10, &line_of(2));
        // Frame 5's line 11 was dropped; frame 6 is next in the queue.
        queue.push(6, 8, &line_of(3));
        queue.push(6, 11, &line_of(4));
        let rows = draw(&mut plugin);
        assert_eq!(rows[0], expected_row(1), "line 8 of the oldest frame");
        assert_eq!(rows[1], UNTOUCHED, "missing line 9 keeps its row");
        assert_eq!(rows[2], expected_row(2), "line 10");
        assert_eq!(
            rows[3],
            expected_row(4),
            "frame 6 at the head moves drawing on to it, so the queue drains"
        );
        queue.draw_begin();
        assert!(queue.peek().is_none(), "frame 6's line 8 was passed over");
    }

    #[test]
    fn runner_frames_match_direct_core_and_drawing_never_runs_the_machine() {
        let _audio_guard = audio::TEST_AUDIO_LOCK.lock().unwrap();
        for case in BenchCase::ALL {
            let direct_context = HostContext::new(BenchHost::new(case));
            let mut direct_slot = Box::new(MaybeUninit::<Nes<'_, BenchHost>>::uninit());
            let direct = unsafe { Nes::init_in_place(&mut direct_slot, &direct_context) }.unwrap();
            let mut plugin = Harness::new(case);
            let data = GameData::<NesLive>::default();
            let mut voice = GbVoice::new_nes();
            let mut mix = [0u32; 64];
            let mut samples = super::super::diag::Samples::EMPTY;
            let mut dc_q16 = 0;

            for frame in 0..FRAMES {
                let prior_audio_samples = direct.host().audio_samples;
                direct.run_frame();
                runner::run_frame(plugin.nes(), &mut samples, &mut dc_q16);

                let trace_now = |plugin: &mut Harness| {
                    let vm = plugin.nes();
                    let vm_ref = &*vm;
                    let host = vm_ref.host();
                    let trace = host.test_trace();
                    (
                        trace.digest(),
                        trace.lines,
                        trace.frames,
                        trace.audio_hash,
                        trace.audio_samples,
                    )
                };
                let before = trace_now(&mut plugin);
                plugin.live.prepare_draw();
                for y0 in (0..DISPLAY_HEIGHT).step_by(STRIP_ROWS) {
                    let mut rows: [supren_render::PixelRow; STRIP_ROWS] =
                        [[[0; 3]; 120]; STRIP_ROWS];
                    let strip = StripBuf {
                        rows: &mut rows,
                        window_y0: y0,
                        display_w: 240,
                        display_h: DISPLAY_HEIGHT,
                        back_idx: frame & 1,
                    };
                    assert!(plugin.live.draw_raw(strip, &data));
                }
                assert_eq!(trace_now(&mut plugin), before, "drawing ran the machine");

                let direct_ref = &*direct;
                let direct_host = direct_ref.host();
                let plugin_vm = plugin.nes();
                let plugin_ref = &*plugin_vm;
                let plugin_host = plugin_ref.host();
                let trace = plugin_host.test_trace();
                assert_eq!(
                    trace.digest(),
                    direct_host.digest(),
                    "{case:?} frame {frame} pixels"
                );
                assert_eq!(
                    trace.lines, direct_host.lines,
                    "{case:?} frame {frame} line callbacks"
                );
                assert_eq!(
                    trace.frames, direct_host.frames,
                    "{case:?} frame {frame} frame callbacks"
                );
                assert_eq!(
                    trace.audio_hash, direct_host.audio_hash,
                    "{case:?} frame {frame} audio hash"
                );
                assert_eq!(
                    trace.audio_samples, direct_host.audio_samples,
                    "{case:?} frame {frame} audio sample callbacks"
                );
                assert_eq!(
                    live_state_digest(plugin_vm),
                    bench::state_digest(direct),
                    "{case:?} frame {frame} machine state"
                );

                let mut consumed = (direct_host.audio_samples - prior_audio_samples) as usize;
                while consumed != 0 {
                    let block = consumed.min(mix.len());
                    voice.mix_into(&mut mix[..block], 100);
                    consumed -= block;
                }
                let (written, read) = audio::test_counts();
                assert_eq!(
                    written, trace.audio_samples,
                    "{case:?} audio samples not queued exactly once"
                );
                assert!(
                    written.wrapping_sub(read) <= 2048,
                    "{case:?} audio ring overflow"
                );
            }
            let plugin_vm = plugin.nes();
            let plugin_ref = &*plugin_vm;
            let plugin_host = plugin_ref.host();
            let trace = plugin_host.test_trace();
            assert_eq!(
                trace.frames, FRAMES as u32,
                "{case:?} missed or duplicated frames"
            );
            unsafe { direct_slot.assume_init_drop() };
        }
    }
}

impl Drop for NesLive {
    #[no_panic]
    fn drop(&mut self) {
        self.release_session();
    }
}

#[no_panic]
fn draw_text<D: DrawTarget<Color = Rgb444>>(
    target: &mut D,
    text: &str,
    position: Point,
    style: MultiMonoTextStyle<'_, Rgb444>,
    alignment: Alignment,
) {
    supren_render::text::draw_text(target, text, position, style, alignment);
}

struct NesLine {
    bytes: [u8; 40],
    len: usize,
}

impl NesLine {
    #[no_panic]
    fn new() -> Self {
        Self {
            bytes: [0; 40],
            len: 0,
        }
    }

    #[no_panic]
    fn push(&mut self, text: &str) -> &mut Self {
        for &byte in text.as_bytes() {
            if let Some(slot) = self.bytes.get_mut(self.len) {
                *slot = byte;
                self.len += 1;
            }
        }
        self
    }

    #[no_panic]
    fn as_str(&self) -> &str {
        core::str::from_utf8(self.bytes.get(..self.len).unwrap_or_default()).unwrap_or_default()
    }
}
