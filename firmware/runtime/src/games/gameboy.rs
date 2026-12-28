/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Game Boy / Game Boy Color on the P4, using Supren's `kameno-gb` core
//! unchanged.
//!
//! - The ROM is read from the SD card (`/ROMS/*.GB` or `*.GBC`) into PSRAM.
//! - The emulator task runs one frame, then pushes its audio to I2S; the
//!   audio DMA's back-pressure paces emulation at the console's 59.7 Hz.
//! - Frames (palette indices + palettes) are handed to the renderer through
//!   a triple buffer, which converts them to RGB565 and lets the PPA scale
//!   them 4x (640x576) onto the panel.
//! - Input comes from [`JOYPAD`] (external controllers; see `hid-gamepad`).

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::blocking_mutex::Mutex;
use log::{info, warn};
use crate::chime::EmulatorAudio;
use platform::gfx::PsramBuf;
use kameno_gb::core::{CgbState, Gb, GbInitError, GbSerialRxRet, Host};
use kameno_gb::link::Endpoint;

pub const WIDTH: usize = 160;
pub const HEIGHT: usize = 144;

/// Pressed buttons, active low as the core expects: bit 0 A, 1 B, 2 Select,
/// 3 Start, 4 Right, 5 Left, 6 Up, 7 Down.
pub static JOYPAD: AtomicU8 = AtomicU8::new(0xff);
/// Frames emulated since the game started.
pub static FRAMES: AtomicU32 = AtomicU32::new(0);
/// Worst `run_frame` time in the last second, microseconds.
pub static FRAME_US_MAX: AtomicU32 = AtomicU32::new(0);
/// Frames over the 16.7 ms budget (bench build only).
#[cfg(feature = "bench")]
pub static OVER_BUDGET: AtomicU32 = AtomicU32::new(0);
/// A game is running (the renderer shows it).
pub static RUNNING: AtomicBool = AtomicBool::new(false);

/// One finished frame.
pub struct GbFrame {
    /// Per pixel: palette index 0..63 (CGB: 0..31 background, 32..63
    /// objects; DMG: low two bits are the shade).
    pub pixels: [[u8; WIDTH]; HEIGHT],
    /// CGB palette RAM at line 0: background then objects, BGR555 LE.
    pub palettes: [[u8; 64]; 2],
    pub cgb: bool,
}

/// Triple buffer: the emulator writes a slot that is neither the latest
/// published frame nor the one the renderer is reading. Only slot indices
/// change hands under the lock; frame data is never copied inside it.
struct FrameSlots {
    /// (latest published slot, slot being read; 3 = none)
    state: Mutex<CriticalSectionRawMutex, core::cell::Cell<(u8, u8)>>,
}

// SAFETY: slot ownership is arbitrated through `state` (see above).
unsafe impl Sync for FrameSlots {}

type SlotFrames = [UnsafeCell<GbFrame>; 3];

/// The three frames (69 KB), allocated zeroed in PSRAM on first use: only
/// the Game Boy needs them, and internal RAM is short (the core stacks).
static SLOT_FRAMES: core::sync::atomic::AtomicPtr<SlotFrames> = core::sync::atomic::AtomicPtr::new(core::ptr::null_mut());

fn slot_frames() -> Option<&'static SlotFrames> {
    critical_section::with(|_| {
        let mut ptr = SLOT_FRAMES.load(core::sync::atomic::Ordering::Acquire);
        if ptr.is_null() {
            let layout = core::alloc::Layout::new::<SlotFrames>();
            // SAFETY: non-zero size layout; all-zero bytes are a valid
            // `GbFrame` (byte arrays and `false`).
            ptr = unsafe { alloc::alloc::alloc_zeroed(layout) }.cast();
            SLOT_FRAMES.store(ptr, core::sync::atomic::Ordering::Release);
        }
        // SAFETY: allocated once, never freed; slot ownership is arbitrated
        // through `FrameSlots::state`.
        unsafe { ptr.as_ref() }
    })
}

static SLOTS: FrameSlots = FrameSlots {
    state: Mutex::new(core::cell::Cell::new((3, 3))),
};

impl FrameSlots {
    fn writer_slot(&self) -> usize {
        self.state.lock(|s| {
            let (latest, reading) = s.get();
            (0..3u8).find(|&i| i != latest && i != reading).unwrap_or(0) as usize
        })
    }

    fn publish(&self, slot: usize) {
        self.state.lock(|s| {
            let (_, reading) = s.get();
            s.set((slot as u8, reading));
        });
    }
}

/// Run `f` on the newest frame, if any. The emulator cannot write that slot
/// until `f` returns.
pub fn with_latest_frame<R>(f: impl FnOnce(&GbFrame) -> R) -> Option<R> {
    let slot = SLOTS.state.lock(|s| {
        let (latest, _) = s.get();
        s.set((latest, latest));
        latest
    });
    let result = slot_frames().and_then(|slots| slots.get(usize::from(slot))).map(|cell| {
        // SAFETY: `reading` == `slot`, so the writer never picks it.
        f(unsafe { &*cell.get() })
    });
    SLOTS.state.lock(|s| {
        let (latest, _) = s.get();
        s.set((latest, 3));
    });
    result
}

/// Whether the running game has no colours of its own.
pub fn takes_palette() -> bool {
    with_latest_frame(|frame| !frame.cgb).unwrap_or(false)
}

/// Convert a frame's palette state to 64 RGB565 colors; `shades` are those
/// of a game without its own, light to dark.
pub fn frame_colors(frame: &GbFrame, shades: [u16; 4]) -> [u16; 64] {
    let mut colors = [0u16; 64];
    if !frame.cgb {
        for (i, c) in colors.iter_mut().enumerate() {
            *c = shades[i & 3];
        }
        return colors;
    }
    let entries = frame.palettes[0].chunks_exact(2).chain(frame.palettes[1].chunks_exact(2));
    for (c, e) in colors.iter_mut().zip(entries) {
        let bgr = u16::from_le_bytes([e[0], e[1]]);
        let (r, g, b) = (bgr & 31, (bgr >> 5) & 31, (bgr >> 10) & 31);
        *c = (r << 11) | (g << 6) | (g >> 4) | b;
    }
    colors
}

/// Cartridge storage for the core: ROM and battery RAM in PSRAM.
struct P4Host {
    rom: PsramBuf,
    ram: PsramBuf,
    /// Slot the current frame is drawn into.
    slot: usize,
    /// Cartridge RAM was written since the last check (save tracking).
    ram_written: bool,
    link: Endpoint,
}

impl Host for P4Host {
    fn rom_read(&mut self, addr: u32) -> u8 {
        self.rom.as_slice().get(addr as usize).copied().unwrap_or(0xff)
    }

    fn rom_len(&self) -> u32 {
        self.rom.as_slice().len() as u32
    }

    fn cart_ram_read(&mut self, addr: u32) -> u8 {
        self.ram.as_slice().get(addr as usize).copied().unwrap_or(0xff)
    }

    fn cart_ram_write(&mut self, addr: u32, value: u8) {
        if let Some(b) = self.ram.as_mut_slice().get_mut(addr as usize) {
            *b = value;
            self.ram_written = true;
        }
    }

    fn draws_lines(&self) -> bool {
        true
    }

    fn serial_tx(&mut self, byte: u8) {
        self.link.tx(byte);
    }

    fn serial_rx(&mut self, byte: &mut u8) -> GbSerialRxRet {
        self.link.rx(byte)
    }

    fn serial_regs(&mut self, sb: u8, sc: u8) {
        self.link.regs(sb, sc);
    }

    fn draw_line(&mut self, cgb: &CgbState, pixels: &[u8; 160], line: u8) {
        let Some(cell) = slot_frames().and_then(|slots| slots.get(self.slot)) else { return };
        // SAFETY: the writer slot is excluded from the renderer until
        // `publish` (see `FrameSlots`); only this host writes it.
        let frame = unsafe { &mut *cell.get() };
        if let Some(row) = frame.pixels.get_mut(usize::from(line)) {
            for (d, s) in row.iter_mut().zip(pixels) {
                *d = s & 63;
            }
        }
        if line == 0 {
            frame.palettes = [cgb.bg_palette, cgb.oam_palette];
            frame.cgb = cgb.cgb_mode;
        }
    }
}

/// The machine is ~50 KB plus 48 KB of RAM arrays; keep it out of task
/// stacks and futures.
/// The machine lives in the shared session region (see `session`).
pub(crate) const MACHINE_BYTES: usize = core::mem::size_of::<Gb<P4Host>>();

/// Cartridge battery RAM size reserved (largest MBC5 / MBC3 size).
const CART_RAM: usize = 128 * 1024;

/// Save after cartridge RAM has been quiet this many frames (1 s):
/// games write a save in bursts.
const SAVE_AFTER_FRAMES: u32 = 60;

/// MBC3 clock after the RAM in a `.sav`, as VBA-M and mGBA write it:
/// the five registers, then the five latched ones, each a
/// little-endian `u32`, then 8 bytes of timestamp (unused: no wall clock).
const RTC_FOOTER: usize = 48;

fn rtc_footer(real: &[u8; 5], latched: &[u8; 5]) -> [u8; RTC_FOOTER] {
    let mut footer = [0u8; RTC_FOOTER];
    for (slot, &value) in footer.chunks_exact_mut(4).zip(real.iter().chain(latched)) {
        slot.copy_from_slice(&u32::from(value).to_le_bytes());
    }
    footer
}

fn rtc_from_footer(footer: &[u8]) -> ([u8; 5], [u8; 5]) {
    let mut values = [0u8; 10];
    for (value, word) in values.iter_mut().zip(footer.chunks_exact(4)) {
        *value = word.first().copied().unwrap_or(0);
    }
    let [a, b, c, d, e, f, g, h, i, j] = values;
    ([a, b, c, d, e], [f, g, h, i, j])
}

/// Where a cartridge's battery save goes, and its shape.
struct Save {
    name: crate::storage::files::SaveName,
    ram_len: usize,
    has_rtc: bool,
    /// The file image: RAM, then the clock footer.
    image: PsramBuf,
    /// A write started by `start_store` is still with the card.
    pending: bool,
}

impl Save {
    fn len(&self) -> usize {
        self.ram_len + if self.has_rtc { RTC_FOOTER } else { 0 }
    }

    async fn load(&mut self, gb: &mut Gb<P4Host>) {
        let len = self.len();
        let Some(image) = self.image.as_mut_slice().get_mut(..len) else { return };
        if !crate::storage::files::load_save(&self.name, image).await {
            info!("gb: no save {} yet", self.name.as_str());
            return;
        }
        if let (Some(dst), Some(src)) = (gb.host.ram.as_mut_slice().get_mut(..self.ram_len), image.get(..self.ram_len)) {
            dst.copy_from_slice(src);
        }
        if self.has_rtc {
            let (real, latched) = rtc_from_footer(image.get(self.ram_len..).unwrap_or(&[]));
            gb.cart.rtc_real = real;
            gb.cart.rtc_latched = latched;
        }
        info!("gb: loaded save {}", self.name.as_str());
    }

    /// Copy the cartridge RAM into the image and hand it to the card
    /// without waiting; [`Save::poll`] reports the result.
    async fn start_store(&mut self, gb: &mut Gb<P4Host>) -> bool {
        if self.pending {
            return false;
        }
        if !self.fill(gb) {
            return false;
        }
        let Some(image) = self.image.as_slice().get(..self.len()) else { return false };
        self.pending = crate::storage::files::store_save_start(&self.name, image).await;
        self.pending
    }

    /// `Some(written)` once a started write is done.
    fn poll(&mut self) -> Option<bool> {
        if !self.pending {
            return None;
        }
        let done = crate::storage::files::save_finished()?;
        self.pending = false;
        if done {
            info!("gb: saved {}", self.name.as_str());
        } else {
            warn!("gb: could not write {}", self.name.as_str());
        }
        Some(done)
    }

    /// Wait for a started write, if any.
    async fn finish(&mut self) {
        while self.pending && self.poll().is_none() {
            embassy_time::Timer::after_millis(5).await;
        }
    }

    /// Fill the image from the cartridge.
    fn fill(&mut self, gb: &mut Gb<P4Host>) -> bool {
        let len = self.len();
        let Some(image) = self.image.as_mut_slice().get_mut(..len) else { return false };
        let (ram, footer) = image.split_at_mut(self.ram_len);
        if let Some(src) = gb.host.ram.as_slice().get(..self.ram_len) {
            ram.copy_from_slice(src);
        }
        if self.has_rtc {
            footer.copy_from_slice(&rtc_footer(&gb.cart.rtc_real, &gb.cart.rtc_latched));
        }
        true
    }

    /// Write the image now and wait for the card.
    async fn store(&mut self, gb: &mut Gb<P4Host>) -> bool {
        self.finish().await;
        if !self.fill(gb) {
            return false;
        }
        let Some(image) = self.image.as_slice().get(..self.len()) else { return false };
        let ok = crate::storage::files::store_save(&self.name, image).await;
        if ok {
            info!("gb: saved {}", self.name.as_str());
        } else {
            warn!("gb: could not write {}", self.name.as_str());
        }
        ok
    }
}

/// Run a frame spread over most of the time it lasts, so that the other
/// frame's bytes are taken and answered within about 1 ms, not at the next
/// frame. Waits while the partner is behind. Returns the time emulation took,
/// microseconds.
async fn run_linked_frame(gb: &mut Gb<P4Host>, start: u64) -> u32 {
    /// Lines run at a time, of a frame's 154.
    const LINES: u32 = 9;
    /// Real time for them: a frame takes 15.3 ms, and the sound paces it.
    const LINES_US: u64 = 850;
    gb.flags.gb_frame = false;
    let (mut due, mut busy) = (start, 0);
    loop {
        while !crate::games::link::GB.ready() && !crate::games::interrupted() {
            embassy_time::Timer::after_micros(300).await;
        }
        let slice = platform::now_us();
        let done = gb.run_lines(LINES);
        busy += platform::now_us().wrapping_sub(slice) as u32;
        if done {
            return busy;
        }
        // Time lost waiting is not made up.
        due = (due + LINES_US).max(slice);
        embassy_time::Timer::at(embassy_time::Instant::from_micros(due)).await;
    }
}

/// Why a ROM could not start.
#[derive(Debug)]
pub enum StartError {
    NoMemory,
    Unsupported,
}

/// Run this cartridge until a replacement is queued.
pub async fn run(
    rom: PsramBuf,
    audio: &mut EmulatorAudio,
    show: bool,
    save_name: Option<crate::storage::files::SaveName>,
) -> Result<(), StartError> {
    let rom_len = rom.as_slice().len();
    let ram = PsramBuf::new(CART_RAM).ok_or(StartError::NoMemory)?;
    let host = P4Host { rom, ram, slot: SLOTS.writer_slot(), ram_written: false, link: Endpoint::on(&crate::games::link::GB) };
    // SAFETY: this is called only by the emulator task, which runs one
    // machine at a time. The previous machine was dropped before returning.
    let gb = Gb::init_in_place(unsafe { &mut *crate::session::slot::<Gb<P4Host>>() }, host);
    let e = gb.init();
    if !matches!(e, GbInitError::NoError) {
        warn!("gb: cartridge rejected: {:?}", e as u8);
        // SAFETY: initialization wrote a live Gb into the session region.
        unsafe { core::ptr::drop_in_place(gb) };
        return Err(StartError::Unsupported);
    }
    // 59.73 fps natively; locked to the 60 Hz panel (see `locked_rate`).
    let gb_fps = 4_194_304.0 / 70_224.0;
    let rate = EmulatorAudio::locked_rate(kameno_gb::apu::AUDIO_SAMPLE_RATE as u32, gb_fps);
    if audio.set_rate(rate).is_err() {
        warn!("gb: could not set the audio rate");
    }
    let mut title = [0u8; 16];
    let n = gb.rom_name(&mut title);
    info!(
        "gb: running \"{}\" ({} KiB, {})",
        core::str::from_utf8(title.get(..n).unwrap_or(&[])).unwrap_or("?"),
        rom_len / 1024,
        if gb.cgb.cgb_mode { "CGB" } else { "DMG" }
    );
    // Battery save: `<rom>.sav` in /ROMS, as the header declares it.
    let ram_len = (gb.save_size() as usize).min(CART_RAM);
    let has_rtc = matches!(gb.host.rom_read(0x147), 0x0f | 0x10);
    let mut save = match save_name {
        Some(name) if ram_len > 0 => {
            PsramBuf::new(ram_len + RTC_FOOTER).map(|image| Save { name, ram_len, has_rtc, image, pending: false })
        }
        _ => None,
    };
    if let Some(save) = save.as_mut() {
        save.load(gb).await;
    }
    gb.host.ram_written = false;
    let mut dirty = false;
    let mut quiet = 0u32;

    RUNNING.store(true, Ordering::Release);
    if show {
        crate::games::SHOW_UPLOADED_GAME.store(true, Ordering::Release);
    }

    let mut samples = [0i16; kameno_gb::apu::AUDIO_NSAMPLES as usize];
    let mut window = platform::now_us();
    let mut worst = 0u32;
    loop {
        // Leaving the game screen pauses it: save first.
        if dirty && !crate::games::game_visible() && let Some(save) = save.as_mut() {
            dirty = !save.store(gb).await;
        }
        if !crate::games::wait_for_game(audio).await {
            break;
        }
        gb.direct.joypad = JOYPAD.load(Ordering::Relaxed) & !crate::games::controls::pressed();
        gb.host.slot = SLOTS.writer_slot();
        let start = platform::now_us();
        let frame_time_us = if crate::games::link::GB.connected() {
            run_linked_frame(gb, start).await
        } else {
            gb.run_frame();
            platform::now_us().wrapping_sub(start) as u32
        };
        crate::games::link::GB.frame();
        worst = worst.max(frame_time_us);
        #[cfg(feature = "bench")]
        if frame_time_us > 16_700 {
            OVER_BUDGET.fetch_add(1, Ordering::Relaxed);
        }
        SLOTS.publish(gb.host.slot);
        FRAMES.fetch_add(1, Ordering::Relaxed);

        if core::mem::take(&mut gb.host.ram_written) {
            dirty = true;
            quiet = 0;
        } else {
            quiet = quiet.saturating_add(1);
        }
        if let Some(save) = save.as_mut() {
            // A failed write waits for the next quiet spell.
            if save.poll() == Some(false) {
                dirty = true;
            }
            if dirty && quiet >= SAVE_AFTER_FRAMES && save.start_store(gb).await {
                dirty = false;
                quiet = 0;
            }
        }

        kameno_gb::apu::mix_audio(&mut gb.apu, &mut samples);
        if audio.play_frame(&mut samples, start, crate::chime::DISPLAY_FRAME_US).await.is_err() {
            warn!("gb: audio write failed");
        }
        // A late frame never waits on audio: let pinned tasks run.
        embassy_futures::yield_now().await;

        let now = platform::now_us();
        if now.wrapping_sub(window) >= 1_000_000 {
            FRAME_US_MAX.store(worst, Ordering::Relaxed);
            worst = 0;
            window = now;
        }
    }
    // Another game was asked for: keep this one's progress.
    if let Some(save) = save.as_mut() {
        save.finish().await;
        if dirty {
            save.store(gb).await;
        }
    }
    RUNNING.store(false, Ordering::Release);
    // SAFETY: no renderer borrows the machine. Frame slots are separate.
    unsafe { core::ptr::drop_in_place(gb) };
    Ok(())
}
