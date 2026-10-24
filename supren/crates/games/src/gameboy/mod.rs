/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! "Game Boy": plays `.gb`/`.gbc` files from the SD card's `/GB` folder
//! (docs/emulators/gb-supren-integration.md).
//!
//! Entering takes the SD card from the firmware for the whole session
//! ([`store::RomStore`]), lists `/GB`, and runs the picked ROM with its
//! battery RAM loaded from `<name>.sav`. The picture is scaled 1.5× to
//! 240×216. Buttons map one to one; Select is `back`, and center saves
//! battery RAM and returns to the games list (entering again resumes).

pub mod audio;
mod beam;
pub mod cart;
#[cfg_attr(not(feature = "gb-diagnostics"), path = "diag_off.rs")]
pub mod diag;
pub mod runner;
pub mod store;

use core::cell::UnsafeCell;
#[cfg(test)]
use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicBool, Ordering};

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::Alignment;
use multi_mono_font::MultiMonoTextStyle;
use supren_gb::core::GbInitError;
use supren_no_panic::{no_panic, panic_unproven};
use supren_render::Rgb444;
use supren_render::raw_pixels::PixelRow;
use supren_render::text::draw_text;

use crate::input::GameControls;
use crate::plugin::{GameData, GamePlugin, GameRequest, SessionContext, StripBuf};
use crate::ui::display::{
    ACCENT_TITLE, BODY_FONT, DISPLAY_HEIGHT, DISPLAY_WIDTH, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG,
};
use crate::ui::game_theme::{draw_title_text, fill};
use cart::{HEIGHT, Machine, ROW_BYTES};
use store::{LIST_MAX, OpenError, RomLayout, RomName, RomStore};

/// Scaled picture: 240×216, centered vertically.
const OUT_H: i32 = HEIGHT as i32 * 3 / 2;
/// Battery RAM is saved once it has been unchanged for this many frames.
const SAVE_AFTER_FRAMES: u32 = 60;
/// Rows of the ROM list on screen.
const LIST_ROWS: usize = 18;
/// ROM file to open on entry instead of picking from the list.
struct Autostart {
    /// Set by `request_rom` after writing `name`; cleared by the session
    /// after reading it. Each side touches `name` only on its own side of
    /// the flag.
    ready: AtomicBool,
    name: UnsafeCell<RomName>,
}
// SAFETY: access to `name` alternates through `ready`, as described there.
unsafe impl Sync for Autostart {}
static AUTOSTART: Autostart = Autostart {
    ready: AtomicBool::new(false),
    name: UnsafeCell::new(RomName::EMPTY),
};

/// Asks the Game Boy session to open ROM file `name` from `/GB` when it
/// next runs (USB `StartGame`). False while an earlier request is pending
/// or `name` is too long.
#[no_panic]
pub fn request_rom(name: &[u8]) -> bool {
    let Some(name) = RomName::new(name) else {
        return false;
    };
    if AUTOSTART.ready.load(Ordering::Acquire) {
        return false;
    }
    // SAFETY: `ready` is false, so the session is not reading `name`.
    unsafe { *AUTOSTART.name.get() = name };
    AUTOSTART.ready.store(true, Ordering::Release);
    true
}

#[no_panic]
fn take_autostart() -> Option<RomName> {
    if !AUTOSTART.ready.load(Ordering::Acquire) {
        return None;
    }
    // SAFETY: `ready` is true, so `request_rom` is not writing `name`.
    let name = unsafe { *AUTOSTART.name.get() };
    AUTOSTART.ready.store(false, Ordering::Release);
    Some(name)
}

/// MBC3 clock after the RAM in a `.sav`, as VBA-M and mGBA write it: the
/// five registers, the five latched registers (each a little-endian
/// `u32`), and a 64-bit Unix time (written as 0: the radio has no clock).
const RTC_FOOTER: usize = 48;

#[no_panic]
fn rtc_footer(real: &[u8; 5], latched: &[u8; 5]) -> [u8; RTC_FOOTER] {
    let mut footer = [0u8; RTC_FOOTER];
    for (slot, &value) in footer
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(real.iter().chain(latched))
    {
        *slot = u32::from(value).to_le_bytes();
    }
    footer
}

#[no_panic]
fn rtc_from_footer(footer: &[u8; RTC_FOOTER]) -> ([u8; 5], [u8; 5]) {
    let mut values = [0u8; 10];
    for (value, word) in values.iter_mut().zip(footer.as_chunks::<4>().0) {
        *value = word[0];
    }
    let [a, b, c, d, e, f, g, h, i, j] = values;
    ([a, b, c, d, e], [f, g, h, i, j])
}

/// DMG shades, lightest first, as RGB444.
const DMG_SHADES: [u16; 4] = [0xeee, 0xaaa, 0x555, 0x111];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Waiting for the firmware to hand over the card; then list, or go
    /// back to the running game when `resume`.
    WaitCard {
        resume: bool,
    },
    List,
    Message(&'static str),
    Playing,
}

pub struct GameBoyLive {
    /// The machine; absent only if the scratch or the card was unavailable
    /// when the session started.
    gb: Machine,
    store: Option<&'static dyn RomStore>,
    /// The machine's frame, shared with the runner (`beam`).
    frame: Option<&'static cart::Frame>,
    /// The machine's sound ring, shared with the mixer.
    audio_ring: Option<&'static audio::AudioRing>,
    phase: Phase,
    count: usize,
    selected: usize,
    /// The cartridge has an MBC3 clock, saved after its RAM.
    has_rtc: bool,
    /// The stream (re)started; the mixer is told once.
    wake_audio: bool,
    /// RGB444 for each PPU palette index of `draw_seq`, once `colors_ready`.
    colors: [u16; 64],
    /// The frame being drawn (runner frame index).
    draw_seq: u32,
    colors_ready: bool,
    stamp: u32,
    /// Frames drawn since `play_stamp` was taken, for the letterbox.
    first_draws: u8,
}

impl GameBoyLive {
    #[no_panic]
    fn store(&self) -> Option<&'static dyn RomStore> {
        self.store
    }

    /// Takes the machine back from the runner.
    #[no_panic]
    fn revoke(&mut self) {
        if let Some(gb) = self.gb.as_mut_ptr() {
            runner::revoke(gb);
        }
    }

    /// Lets the runner run the machine.
    #[panic_unproven(reason = "calls the firmware's waker, outside the panic policy")]
    fn publish(&mut self) {
        if let Some(gb) = self.gb.as_mut_ptr() {
            runner::publish(gb);
        }
    }

    /// Starts sound from an empty queue and tells the mixer.
    #[no_panic]
    fn start_audio(&mut self) {
        if let Some(ring) = self.audio_ring {
            audio::start(ring);
            self.wake_audio = true;
        }
    }

    /// Listed ROM `index`.
    #[no_panic]
    fn name(&self, index: usize) -> Option<RomName> {
        self.gb.get()?.host.names()?.get(index).copied()
    }

    #[panic_unproven(reason = "calls the firmware's RomStore, outside the panic policy")]
    fn refresh_list(&mut self) {
        let Some(store) = self.store() else {
            return;
        };
        self.revoke();
        // The list takes the pool: the ROM's changed RAM pages go first.
        if self.gb.get().is_some_and(|gb| gb.host.loaded()) {
            self.save();
        }
        let Some(gb) = self.gb.get_mut() else {
            return;
        };
        let Some(names) = gb.host.names_mut() else {
            return;
        };
        let listed = store.list(names);
        diag::listed(listed);
        self.phase = match listed {
            None => Phase::Message("No /GB folder on the SD card"),
            Some(0) => Phase::Message("No .gb or .gbc files in /GB"),
            Some(count) => {
                self.count = count.min(LIST_MAX);
                self.selected = self.selected.min(self.count - 1);
                Phase::List
            }
        };
        self.stamp = self.stamp.wrapping_add(1);
    }

    #[panic_unproven(
        reason = "calls into supren-gb and the firmware's RomStore, outside the panic policy"
    )]
    fn start(&mut self, request: diag::Request) {
        self.revoke();
        diag::starting();
        let Some(name) = self.name(self.selected) else {
            return;
        };
        // Nothing of the previous ROM may show or play.
        audio::stop();
        beam::draw_end();
        if let Some(frame) = self.frame {
            // SAFETY: the runner is revoked and the display reads the frame
            // only while drawing, which this same task is not doing.
            unsafe { frame.clear() };
        }
        let Some(gb) = self.gb.get_mut() else {
            return;
        };
        let store = gb.host.store();
        let mut layout = RomLayout {
            len: 0,
            extents: [store::Extent::default(); store::EXTENTS_MAX],
            extent_count: 0,
        };
        self.stamp = self.stamp.wrapping_add(1);
        let opened = store.open(&name, &mut layout);
        diag::opened(name.as_str(), opened.is_ok(), layout.extent_count);
        if let Err(error) = opened {
            self.phase = Phase::Message(match error {
                OpenError::NotFound => "ROM file not found",
                OpenError::Fragmented => "ROM file is fragmented: copy it again",
                OpenError::Io => "SD card read failed",
            });
            return;
        }
        gb.reinit();
        supren_gb::apu::minigb_apu_audio_init(&mut gb.apu);
        if gb.host.load(layout, name).is_err() {
            self.phase = Phase::Message("ROM too large");
            return;
        }
        match gb.init() {
            GbInitError::NoError => {}
            GbInitError::CartridgeUnsupported => {
                self.phase = Phase::Message("Cartridge type not supported");
                return;
            }
            GbInitError::InvalidChecksum => {
                self.phase = Phase::Message("Bad ROM header checksum");
                return;
            }
        }
        let ram_len = gb.get_save_size() as usize;
        let has_rtc = matches!(
            supren_gb::core::Host::rom_read(&mut gb.host, 0x147),
            0x0f | 0x10
        );
        // Cartridge RAM lives in `<rom>.sav` (then the clock, if any).
        let save_len = ram_len + if has_rtc { RTC_FOOTER } else { 0 };
        let mut save = None;
        if save_len > 0 {
            let mut layout = RomLayout {
                len: 0,
                extents: [store::Extent::default(); store::EXTENTS_MAX],
                extent_count: 0,
            };
            let opened = name
                .save_name()
                .map(|file| store.open_save(&file, save_len as u32, &mut layout));
            if opened != Some(Ok(())) {
                self.phase = Phase::Message("Could not open the save file");
                return;
            }
            save = Some(layout);
        }
        if gb.host.fit_ram(ram_len, save).is_err() {
            self.phase = Phase::Message("Cartridge does not fit in memory");
            return;
        }
        let mut sector = [0u8; store::SECTOR];
        if has_rtc
            && let Some(lba) = gb.host.save_lba(ram_len)
            && store.read_sectors(lba, &mut sector)
            && let Some(footer) = sector.first_chunk::<RTC_FOOTER>()
        {
            let (real, latched) = rtc_from_footer(footer);
            gb.rtc_real = real;
            gb.rtc_latched = latched;
        }
        self.has_rtc = has_rtc;
        gb.host.ram_dirty = false;
        gb.host.ram_written = false;
        runner::RAM_DIRTY.store(false, Ordering::SeqCst);
        gb.init_lcd();
        runner::JOYPAD.store(0xff, Ordering::SeqCst);
        runner::RAM_QUIET_FRAMES.store(0, Ordering::SeqCst);
        self.first_draws = 0;
        diag::started(
            name.as_str(),
            ram_len,
            runner::FRAME_SEQ.load(Ordering::SeqCst),
            request,
        );
        self.phase = Phase::Playing;
        self.start_audio();
        self.publish();
    }

    /// Starts the listed ROM called `name`, if there is one (with the
    /// device tools' `#input`/`#profile` suffixes, see `diag`).
    #[panic_unproven(
        reason = "calls into supren-gb and the firmware's RomStore, outside the panic policy"
    )]
    fn start_named(&mut self, name: &RomName) {
        let mut name = *name;
        let request = diag::parse_request(&mut name);
        let name = &name;
        let found = (0..self.count).position(|index| {
            self.name(index)
                .is_some_and(|listed| listed.as_bytes() == name.as_bytes())
        });
        diag::autostart(name.as_str(), found);
        match found {
            Some(index) => {
                self.selected = index;
                self.start(request);
            }
            None if self.phase == Phase::List => self.phase = Phase::Message("ROM file not found"),
            None => {}
        }
    }

    /// Writes battery RAM to `<rom>.sav` if it changed. The runner must
    /// not be running the machine.
    #[panic_unproven(reason = "calls the firmware's RomStore, outside the panic policy")]
    fn save(&mut self) {
        let Some(gb) = self.gb.get_mut() else {
            return;
        };
        let mut saved = gb.host.flush();
        if self.has_rtc {
            // The footer's sector; the bytes after it are past the file's end.
            let ram_len = gb.get_save_size() as usize;
            let mut sector = [0u8; store::SECTOR];
            if let (Some(lba), Some(footer)) = (
                gb.host.save_lba(ram_len),
                sector.first_chunk_mut::<RTC_FOOTER>(),
            ) {
                *footer = rtc_footer(&gb.rtc_real, &gb.rtc_latched);
                saved &= gb.host.store().write_sectors(lba, &sector);
            }
        }
        if saved {
            runner::RAM_DIRTY.store(false, Ordering::SeqCst);
        }
    }

    /// Saves, hands the card back, and leaves; entering again resumes.
    #[panic_unproven(reason = "calls the firmware's RomStore, outside the panic policy")]
    fn leave(&mut self) -> GameRequest {
        let resume = self.phase == Phase::Playing;
        if resume {
            self.revoke();
            beam::draw_end();
            audio::stop();
            self.save();
        }
        store::release_card();
        self.phase = Phase::WaitCard { resume };
        GameRequest::Quit
    }

    /// Recomputes `colors` for frame `draw_seq`, once its line 0 exists.
    #[no_panic]
    fn update_colors(&mut self) {
        let Some(frame) = self.frame else {
            return;
        };
        beam::before_read(self.draw_seq, 0);
        // SAFETY: line 0 of `draw_seq` is written, and the next frame's
        // line 0 is not, until this draw reads it (`beam`).
        let (palettes, cgb) = unsafe { frame.palettes() };
        self.colors_ready = true;
        if !cgb {
            for (index, color) in self.colors.iter_mut().enumerate() {
                *color = DMG_SHADES.get(index & 3).copied().unwrap_or(0);
            }
            return;
        }
        let [bg, obj] = palettes;
        let entries = bg.as_chunks::<2>().0.iter().chain(obj.as_chunks::<2>().0);
        let mut colors = [0u16; 64];
        for (color, &[lo, hi]) in colors.iter_mut().zip(entries) {
            let bgr = u16::from_le_bytes([lo, hi]);
            let [r, g, b] = [bgr & 31, (bgr >> 5) & 31, (bgr >> 10) & 31];
            *color = (r >> 1) << 8 | (g >> 1) << 4 | (b >> 1);
        }
        self.colors = colors;
    }

    #[no_panic]
    fn draw_menu<D>(&self, target: &mut D)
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
        draw_title_text(target, "GAME BOY", 34, TOKYO_FG);
        let body = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
        let dim = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
        let accent = MultiMonoTextStyle::new(BODY_FONT, ACCENT_TITLE);
        let center = |y| Point::new(DISPLAY_WIDTH / 2, y);
        match self.phase {
            Phase::WaitCard { .. } => {
                draw_text(
                    target,
                    "Waiting for the SD card...",
                    center(150),
                    body,
                    Alignment::Center,
                );
            }
            Phase::Message(text) => {
                draw_text(target, text, center(150), body, Alignment::Center);
                draw_text(
                    target,
                    "Copy ROMs to /GB over USB",
                    center(170),
                    dim,
                    Alignment::Center,
                );
            }
            Phase::List => {
                let first = self
                    .selected
                    .saturating_sub(LIST_ROWS / 2)
                    .min(self.count.saturating_sub(LIST_ROWS));
                let names = self.gb.get().and_then(|gb| gb.host.names());
                let rows = names
                    .into_iter()
                    .flatten()
                    .enumerate()
                    .take(self.count)
                    .skip(first)
                    .take(LIST_ROWS);
                for (row, (index, name)) in rows.enumerate() {
                    let style = if index == self.selected { accent } else { body };
                    let mut line = Line::new();
                    line.push(if index == self.selected { "> " } else { "  " })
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
            Phase::Playing => {}
        }
        let hint = match self.phase {
            Phase::List => "A: play   back: quit",
            _ => "back: quit",
        };
        draw_text(target, hint, center(312), dim, Alignment::Center);
    }

    /// Writes the scaled picture rows that fall in `rows` (screen rows from
    /// `window_y0`), the picture's top at `origin_y`.
    #[inline(never)]
    #[no_panic]
    fn blit(&mut self, rows: &mut [PixelRow], window_y0: i32, origin_y: i32) {
        let Some(frame) = self.frame else {
            return;
        };
        if !self.colors_ready {
            self.update_colors();
        }
        let mut previous: Option<(usize, usize)> = None;
        for index in 0..rows.len() {
            let y = window_y0 + index as i32 - origin_y;
            if !(0..OUT_H).contains(&y) {
                continue;
            }
            let line = y as usize * 2 / 3;
            let (done, rest) = rows.split_at_mut(index);
            let Some(row) = rest.first_mut() else {
                break;
            };
            match previous {
                // Rows repeated by the 1.5x scale copy the row above.
                Some((above_line, above)) if above_line == line => {
                    if let Some(copy) = done.get(above) {
                        *row = *copy;
                    }
                }
                _ => {
                    beam::before_read(self.draw_seq, line as u32);
                    // SAFETY: `beam` keeps the PPU off this line until the
                    // display has read it.
                    if let Some(pixels) = unsafe { frame.row(line) } {
                        expand_line(pixels, &self.colors, row);
                    }
                    beam::after_read(line as u32);
                }
            }
            previous = Some((line, index));
        }
    }
}

/// Fills `row` with `pixels` scaled 1.5× (each pair of source pixels
/// becomes three: a, a, b).
#[inline(always)]
#[no_panic]
fn expand_line(pixels: &[u8; ROW_BYTES], colors: &[u16; 64], row: &mut PixelRow) {
    let color = |packed: u32, shift: u32| {
        colors
            .get((packed >> shift) as usize & 63)
            .copied()
            .unwrap_or(0)
    };
    let pair = |a: u16, b: u16| [(a >> 4) as u8, ((a & 15) << 4 | b >> 8) as u8, b as u8];
    // Four 6-bit indices in three bytes (`cart::pack_row`).
    let (quads, _) = pixels.as_chunks::<3>();
    let (out, _) = row.as_chunks_mut::<3>();
    for (&[x, y, z], out) in quads.iter().zip(out) {
        let packed = u32::from_le_bytes([x, y, z, 0]);
        let [c0, c1, c2, c3] = [
            color(packed, 0),
            color(packed, 6),
            color(packed, 12),
            color(packed, 18),
        ];
        *out = [pair(c0, c0), pair(c1, c2), pair(c2, c3)];
    }
}

impl GamePlugin for GameBoyLive {
    // In-place construction: the ~51 KB machine is written straight into the
    // session slot and never becomes a constructor temporary.
    const SESSION_ENTRY_STACK_BYTES: usize = 8 * 1024;
    const DISPLAY_NAME: &'static str = "Game Boy";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"GAME BOY",
        sub_unit: "",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];

    type Options = ();
    type Scores = ();
    type Save = ();

    #[no_panic]
    fn new_session(_ctx: SessionContext, _data: &GameData<Self>) -> Self {
        GameBoyLive {
            gb: Machine::absent(),
            store: None,
            frame: None,
            audio_ring: None,
            phase: Phase::Message("Game Boy needs init_session"),
            count: 0,
            selected: 0,
            has_rtc: false,
            wake_audio: false,
            colors: [0; 64],
            draw_seq: 0,
            colors_ready: false,
            stamp: 0,
            first_draws: 0,
        }
    }

    #[panic_unproven(reason = "calls into supren-gb, which is not yet under the panic policy")]
    unsafe fn init_session(destination: *mut Self, _ctx: SessionContext, _data: &GameData<Self>) {
        let store = store::rom_store();
        // SAFETY: the caller provides aligned, writable storage for Self.
        // Every field is written before a reference to the session is made.
        unsafe {
            let gb = core::ptr::addr_of_mut!((*destination).gb);
            match store {
                Some(store) => Machine::init_in_place(gb, store),
                None => gb.write(Machine::absent()),
            }
            let frame = (*gb).get().map(|gb| gb.host.frame());
            let has_gb = frame.is_some();
            core::ptr::addr_of_mut!((*destination).store).write(store.filter(|_| has_gb));
            core::ptr::addr_of_mut!((*destination).frame).write(frame);
            let audio_ring = (*gb).get().map(|gb| gb.host.audio());
            core::ptr::addr_of_mut!((*destination).audio_ring).write(audio_ring);
            core::ptr::addr_of_mut!((*destination).phase).write(if has_gb {
                Phase::WaitCard { resume: false }
            } else {
                Phase::Message("SD card unavailable")
            });
            core::ptr::addr_of_mut!((*destination).count).write(0);
            core::ptr::addr_of_mut!((*destination).selected).write(0);
            core::ptr::addr_of_mut!((*destination).has_rtc).write(false);
            core::ptr::addr_of_mut!((*destination).wake_audio).write(false);
            core::ptr::addr_of_mut!((*destination).colors).write([0; 64]);
            core::ptr::addr_of_mut!((*destination).draw_seq).write(0);
            core::ptr::addr_of_mut!((*destination).colors_ready).write(false);
            core::ptr::addr_of_mut!((*destination).stamp).write(0);
            core::ptr::addr_of_mut!((*destination).first_draws).write(0);
        }
    }

    #[panic_unproven(reason = "calls the firmware's RomStore, outside the panic policy")]
    fn handle_input(
        &mut self,
        c: &GameControls,
        _data: &mut GameData<Self>,
    ) -> (bool, GameRequest) {
        match self.phase {
            Phase::Playing => {
                if c.center == crate::input::ButtonAction::Pressed {
                    return (true, self.leave());
                }
                let r = c.raw;
                let bits = [r.a, r.b, r.back, r.start, r.right, r.left, r.up, r.down];
                let pressed = bits
                    .iter()
                    .enumerate()
                    .fold(0u8, |acc, (bit, &down)| acc | (u8::from(down) << bit));
                runner::JOYPAD.store(!pressed, Ordering::SeqCst);
                (false, GameRequest::None)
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
                } else if c.confirm_pressed() || c.a == crate::input::ButtonAction::Pressed {
                    self.start(diag::Request::default());
                } else {
                    return (false, GameRequest::None);
                }
                self.stamp = self.stamp.wrapping_add(1);
                (true, GameRequest::None)
            }
            Phase::WaitCard { .. } | Phase::Message(_) => {
                if c.cancel_pressed() {
                    return (true, self.leave());
                }
                (false, GameRequest::None)
            }
        }
    }

    #[inline(never)]
    #[panic_unproven(
        reason = "calls into supren-gb and the firmware's RomStore, outside the panic policy"
    )]
    fn tick(&mut self, _now_ms: u64, _data: &mut GameData<Self>) -> GameRequest {
        match self.phase {
            Phase::WaitCard { resume } => {
                if self.store().is_some_and(|store| store.acquire()) {
                    if let Some(name) = take_autostart() {
                        self.refresh_list();
                        self.start_named(&name);
                    } else if resume && self.gb.get().is_some_and(|gb| gb.host.loaded()) {
                        self.phase = Phase::Playing;
                        self.first_draws = 0;
                        self.stamp = self.stamp.wrapping_add(1);
                        self.start_audio();
                        self.publish();
                    } else {
                        self.refresh_list();
                    }
                }
            }
            Phase::Playing => {
                // The last render has finished with its frame.
                beam::draw_end();
                if let Some(name) = take_autostart() {
                    self.revoke();
                    self.save();
                    self.refresh_list();
                    self.start_named(&name);
                    return GameRequest::None;
                }
                if runner::RAM_QUIET_FRAMES.load(Ordering::SeqCst) >= SAVE_AFTER_FRAMES
                    && runner::RAM_DIRTY.load(Ordering::SeqCst)
                {
                    // One page per tick, so the runner waits for one card
                    // write at a time; then the RTC footer. A failed write
                    // waits for the next quiet spell.
                    self.revoke();
                    match self.gb.get_mut().and_then(|gb| gb.host.flush_one()) {
                        Some(true) => {}
                        Some(false) => runner::RAM_QUIET_FRAMES.store(0, Ordering::SeqCst),
                        None => {
                            self.save();
                            runner::RAM_QUIET_FRAMES.store(0, Ordering::SeqCst);
                        }
                    }
                    self.publish();
                }
                diag::tick(
                    self.gb.get().map_or("", |gb| gb.host.rom().as_str()),
                    runner::FRAME_SEQ.load(Ordering::SeqCst),
                );
            }
            Phase::List | Phase::Message(_) => {
                if let Some(name) = take_autostart() {
                    self.refresh_list();
                    self.start_named(&name);
                }
            }
        }
        GameRequest::None
    }

    #[no_panic]
    fn take_audio_event(&mut self) -> Option<crate::GameAudioEvent> {
        core::mem::take(&mut self.wake_audio).then_some(crate::GameAudioEvent::GameBoyStream)
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        false
    }

    #[no_panic]
    fn visual_key(&self, _now_ms: u64) -> u64 {
        // A new frame from the runner redraws.
        // A frame starting redraws: the display draws it as it is written.
        u64::from(self.stamp) | u64::from(beam::current()) << 32
    }

    #[no_panic]
    fn stamp(&self) -> u32 {
        self.stamp
    }

    #[no_panic]
    fn content_rows(&self, _display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        // The letterbox is painted by the first full draws after starting.
        if self.phase != Phase::Playing || self.first_draws < 2 {
            return None;
        }
        let top = (display_h - OUT_H) / 2;
        Some((top, top + OUT_H))
    }

    #[no_panic]
    fn prepare_draw(&mut self) {
        if self.phase == Phase::Playing {
            self.draw_seq = beam::draw_begin();
            self.colors_ready = false;
            self.first_draws = self.first_draws.saturating_add(1);
            diag::drawn();
        }
    }

    #[inline(never)]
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
        if self.phase == Phase::Playing {
            return false;
        }
        self.draw_menu(target);
        true
    }

    #[inline(never)]
    #[no_panic]
    fn draw_raw(&mut self, mut buf: StripBuf<'_>, _data: &GameData<Self>) -> bool {
        let top = (buf.display_h - OUT_H) / 2;
        buf.letterbox(0, top, buf.display_w, OUT_H);
        self.blit(buf.rows, buf.window_y0, top);
        true
    }
}

impl Drop for GameBoyLive {
    #[no_panic]
    fn drop(&mut self) {
        // Sessions without a machine never streamed or took the card.
        if self.gb.get().is_some() {
            self.revoke();
            beam::draw_end();
            audio::stop();
            store::release_card();
        }
    }
}

/// One line of on-screen ASCII text, built without allocation or
/// `core::fmt`. Text past the end is cut off.
struct Line {
    bytes: [u8; 40],
    len: usize,
}

impl Line {
    #[no_panic]
    fn new() -> Self {
        Line {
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
        let bytes = self.bytes.get(..self.len).unwrap_or_default();
        core::str::from_utf8(bytes).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn line_joins_and_truncates() {
        let mut line = Line::new();
        line.push("> ").push("Tetris.gb");
        assert_eq!(line.as_str(), "> Tetris.gb");
        let mut long = Line::new();
        long.push("0123456789012345678901234567890123456789")
            .push("cut");
        assert_eq!(long.as_str().len(), 40);
    }
    use store::{EXTENTS_MAX, Extent, SECTOR};

    const NAMES: [&str; 3] = ["A.gb", "B.gb", "C.gbc"];

    /// A card listing `NAMES`, each opening the same bench cartridge.
    struct Card {
        opened: Mutex<std::vec::Vec<std::string::String>>,
    }

    impl RomStore for Card {
        fn acquire(&self) -> bool {
            true
        }
        fn list(&self, names: &mut [RomName]) -> Option<usize> {
            for (slot, name) in names.iter_mut().zip(NAMES) {
                *slot = RomName::new(name.as_bytes())?;
            }
            Some(NAMES.len())
        }
        fn open(&self, name: &RomName, layout: &mut RomLayout) -> Result<(), OpenError> {
            self.opened.lock().unwrap().push(name.as_str().into());
            *layout = RomLayout {
                len: 0x8000,
                extents: [Extent::default(); EXTENTS_MAX],
                extent_count: 1,
            };
            layout.extents[0] = Extent {
                file_sector: 0,
                lba: 0,
                sectors: 0x8000 / SECTOR as u32,
            };
            Ok(())
        }
        fn read_sectors(&self, lba: u32, out: &mut [u8]) -> bool {
            let image = supren_gb::bench::CASES[1].image();
            for (index, byte) in out.iter_mut().enumerate() {
                *byte = image
                    .get(lba as usize * SECTOR + index)
                    .copied()
                    .unwrap_or(0);
            }
            true
        }
        fn write_sectors(&self, _lba: u32, _data: &[u8]) -> bool {
            true
        }
        fn open_save(
            &self,
            _name: &RomName,
            len: u32,
            layout: &mut RomLayout,
        ) -> Result<(), OpenError> {
            *layout = RomLayout {
                len,
                extents: [Extent::default(); EXTENTS_MAX],
                extent_count: 1,
            };
            layout.extents[0] = Extent {
                file_sector: 0,
                lba: 1000,
                sectors: len.div_ceil(SECTOR as u32),
            };
            Ok(())
        }
    }

    #[test]
    fn rtc_footer_round_trips() {
        let footer = rtc_footer(&[1, 2, 3, 4, 0xc1], &[6, 7, 8, 9, 10]);
        assert_eq!(&footer[16..20], &[0xc1, 0, 0, 0]);
        assert_eq!(
            rtc_from_footer(&footer),
            ([1, 2, 3, 4, 0xc1], [6, 7, 8, 9, 10])
        );
    }

    #[test]
    fn autostart_opens_the_named_rom_and_the_runner_plays_it() {
        let card: &'static Card = std::boxed::Box::leak(std::boxed::Box::new(Card {
            opened: Mutex::new(std::vec::Vec::new()),
        }));
        let store: &'static &'static dyn RomStore =
            std::boxed::Box::leak(std::boxed::Box::new(card as &dyn RomStore));
        store::set_rom_store(store);
        let mut slot = std::boxed::Box::new(MaybeUninit::<GameBoyLive>::uninit());
        let ctx = SessionContext { now_ms: 0, seed: 0 };
        let mut data = GameData::default();
        // SAFETY: the box is aligned, writable storage for one session.
        let live = unsafe {
            GameBoyLive::init_session(slot.as_mut_ptr(), ctx, &data);
            slot.assume_init_mut()
        };
        if live.gb.get().is_none() {
            // Another test holds the shared scratch.
            return;
        }
        assert!(request_rom(b"B.gb"));
        live.tick(0, &mut data);
        assert_eq!(card.opened.lock().unwrap().as_slice(), ["B.gb"]);
        assert!(live.phase == Phase::Playing);
        assert_eq!(live.gb.get().unwrap().host.rom().as_str(), "B.gb");
        let before = runner::FRAME_SEQ.load(Ordering::SeqCst);
        let mut now = 1_000_000;
        for _ in 0..10 {
            live.prepare_draw();
            live.tick(0, &mut data);
            runner::step(now);
            now += runner::FRAME_US;
        }
        assert!(runner::FRAME_SEQ.load(Ordering::SeqCst) - before >= 9);
        // SAFETY: initialized above.
        unsafe { slot.assume_init_drop() };
    }
}
