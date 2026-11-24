/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! NES on the P4, using Supren's `supren-nes` core unchanged.
//!
//! Same shape as [`crate::gameboy`]: ROM from `/ROMS` in PSRAM, one task
//! paced by the audio DMA (44.1 kHz), frames handed to the renderer through
//! three slots. Here each slot is an RGB565 picture in PSRAM written line by
//! line in `draw_line` (with the line's PPUMASK applied), so the renderer
//! only scales it (2.5x to 640x600).

use core::cell::RefCell;
use core::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicUsize, Ordering};

use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use log::{info, warn};
use platform_idf::audio::Audio;
use platform_idf::gfx::{Image, PsramBuf};
use supren_nes::cartridge::Region;
use supren_nes::instance::{Host, HostContext, NesStorage};

pub const WIDTH: u32 = 256;
pub const HEIGHT: u32 = 240;

/// Pressed buttons, NES serial order from bit 15: A, B, Select, Start, Up,
/// Down, Left, Right.
pub static BUTTONS: AtomicU16 = AtomicU16::new(0);
pub static RUNNING: AtomicBool = AtomicBool::new(false);
pub static FRAMES: AtomicU32 = AtomicU32::new(0);
pub static FRAME_US_MAX: AtomicU32 = AtomicU32::new(0);

/// Map logical buttons to the NES serial order.
pub fn buttons_from(a: bool, b: bool, select: bool, start: bool, up: bool, down: bool, left: bool, right: bool) -> u16 {
    [a, b, select, start, up, down, left, right]
        .iter()
        .enumerate()
        .fold(0u16, |acc, (i, &on)| acc | (u16::from(on) << (15 - i)))
}

/// Three frame pictures; the emulator writes one that is neither the latest
/// published nor the one being read (same protocol as the GB slots).
static SLOTS: Mutex<CriticalSectionRawMutex, RefCell<Option<[Image; 3]>>> = Mutex::new(RefCell::new(None));
/// (latest published, being read; 3 = none)
static SLOT_STATE: Mutex<CriticalSectionRawMutex, core::cell::Cell<(u8, u8)>> = Mutex::new(core::cell::Cell::new((3, 3)));
/// Raw pointers to the three pictures' pixels, for `draw_line`.
static mut SLOT_PIXELS: [*mut u16; 3] = [core::ptr::null_mut(); 3];

fn writer_slot() -> usize {
    SLOT_STATE.lock(|s| {
        let (latest, reading) = s.get();
        (0..3u8).find(|&i| i != latest && i != reading).unwrap_or(0) as usize
    })
}

fn publish(slot: usize) {
    SLOT_STATE.lock(|s| {
        let (_, reading) = s.get();
        s.set((slot as u8, reading));
    });
}

/// Run `f` on the newest frame picture, if any.
pub fn with_latest_frame<R>(f: impl FnOnce(&Image) -> R) -> Option<R> {
    let slot = SLOT_STATE.lock(|s| {
        let (latest, _) = s.get();
        s.set((latest, latest));
        latest
    });
    // Take the pictures out of the mutex while `f` runs (it may wait on the
    // PPA), then put them back.
    let slots = SLOTS.lock(|s| s.borrow_mut().take());
    let result = slots.as_ref().and_then(|imgs| imgs.get(usize::from(slot)).map(f));
    if let Some(slots) = slots {
        SLOTS.lock(|s| *s.borrow_mut() = Some(slots));
    }
    SLOT_STATE.lock(|s| {
        let (latest, _) = s.get();
        s.set((latest, 3));
    });
    result
}

/// Slot the current frame is drawn into (set by the emulator task).
static DRAW_SLOT: AtomicUsize = AtomicUsize::new(0);
/// This frame's audio as stereo i16 (the core hands it over once a frame).
static FRAME_AUDIO: Mutex<CriticalSectionRawMutex, RefCell<([i16; 2048], usize)>> =
    Mutex::new(RefCell::new(([0; 2048], 0)));

struct P4NesHost {
    rom: &'static [u8],
    prg_ram: &'static mut [u8],
    chr_ram: &'static mut [u8],
    /// RGB565 for the 64 colors under the current PPUMASK.
    lut: [u16; 64],
    lut_mask: u16,
}

fn rgb565(argb: u32) -> u16 {
    let (r, g, b) = ((argb >> 16) & 0xff, (argb >> 8) & 0xff, argb & 0xff);
    (((r >> 3) << 11) | ((g >> 2) << 5) | (b >> 3)) as u16
}

impl Host for P4NesHost {
    fn rom_len(&self) -> u32 {
        self.rom.len() as u32
    }

    fn rom_read(&mut self, offset: u32) -> u8 {
        self.rom.get(offset as usize).copied().unwrap_or(0xff)
    }

    fn prg_ram_len(&self) -> u32 {
        self.prg_ram.len() as u32
    }

    fn prg_ram_read(&mut self, offset: u16) -> u8 {
        self.prg_ram.get(usize::from(offset)).copied().unwrap_or(0xff)
    }

    fn prg_ram_write(&mut self, offset: u16, value: u8) {
        if let Some(b) = self.prg_ram.get_mut(usize::from(offset)) {
            *b = value;
        }
    }

    fn chr_ram_len(&self) -> u32 {
        self.chr_ram.len() as u32
    }

    fn chr_ram_read(&mut self, offset: u32) -> u8 {
        self.chr_ram.get(offset as usize).copied().unwrap_or(0)
    }

    fn chr_ram_write(&mut self, offset: u32, value: u8) {
        if let Some(b) = self.chr_ram.get_mut(offset as usize) {
            *b = value;
        }
    }

    fn draw_line(&mut self, y: u16, indices: &[u8; 256], mask: u8) {
        if u32::from(y) >= HEIGHT {
            return;
        }
        if self.lut_mask != u16::from(mask) {
            for (i, c) in self.lut.iter_mut().enumerate() {
                *c = rgb565(supren_nes::output::rgb(i as u8, mask, Region::Ntsc));
            }
            self.lut_mask = u16::from(mask);
        }
        // SAFETY: SLOT_PIXELS is written once before the emulator starts;
        // `slot` is excluded from the renderer until `publish`.
        let base = unsafe { SLOT_PIXELS[DRAW_SLOT.load(Ordering::Relaxed) % 3] };
        if base.is_null() {
            return;
        }
        // SAFETY: each picture holds WIDTH * HEIGHT pixels; y < HEIGHT.
        let row = unsafe { core::slice::from_raw_parts_mut(base.add(usize::from(y) * WIDTH as usize), WIDTH as usize) };
        for (d, &i) in row.iter_mut().zip(indices.iter()) {
            *d = self.lut[usize::from(i & 63)];
        }
    }

    fn audio(&mut self, samples: &[u8]) {
        FRAME_AUDIO.lock(|a| {
            let (buf, len) = &mut *a.borrow_mut();
            for &s in samples {
                let Some(pair) = buf.get_mut(*len..*len + 2) else { break };
                let v = (i16::from(s) - 128) << 7;
                pair[0] = v;
                pair[1] = v;
                *len += 2;
            }
        });
    }
}

/// The machine and its host live for the rest of the program.
static NES_CONTEXT: static_cell::StaticCell<HostContext<P4NesHost>> = static_cell::StaticCell::new();
static NES_STORAGE: static_cell::StaticCell<NesStorage<'static, P4NesHost>> = static_cell::StaticCell::new();

#[derive(Debug)]
pub enum StartError {
    NoMemory,
    Init(supren_nes::instance::InitError),
}

/// Start `rom` and run it forever on `audio`.
pub async fn run(rom: PsramBuf, rom_len: usize, audio: &mut Audio) -> Result<(), StartError> {
    let images = [
        Image::blank(WIDTH, HEIGHT).ok_or(StartError::NoMemory)?,
        Image::blank(WIDTH, HEIGHT).ok_or(StartError::NoMemory)?,
        Image::blank(WIDTH, HEIGHT).ok_or(StartError::NoMemory)?,
    ];
    let mut images = images;
    for (i, img) in images.iter_mut().enumerate() {
        // SAFETY: set before the emulator runs; read only by draw_line.
        unsafe { SLOT_PIXELS[i] = img.pixels_mut().as_mut_ptr() };
    }
    SLOTS.lock(|s| *s.borrow_mut() = Some(images));

    let rom: &'static [u8] = rom.leak().get(..rom_len).ok_or(StartError::NoMemory)?;
    let prg_ram = PsramBuf::new(32 * 1024).ok_or(StartError::NoMemory)?.leak();
    let chr_ram = PsramBuf::new(32 * 1024).ok_or(StartError::NoMemory)?.leak();
    let host = P4NesHost {
        rom,
        prg_ram,
        chr_ram,
        lut: [0; 64],
        lut_mask: u16::MAX,
    };
    let context: &'static HostContext<P4NesHost> = NES_CONTEXT.init(HostContext::new(host));
    let storage: &'static mut NesStorage<'static, P4NesHost> = NES_STORAGE.init(NesStorage::new());
    let nes = storage.initialize(context).map_err(StartError::Init)?;

    if audio.set_rate(supren_nes::nes_apu::NES_APU_SAMPLE_RATE as u32).is_err() {
        warn!("nes: could not set the audio rate");
    }
    info!("nes: running ({} KiB ROM)", rom_len / 1024);
    RUNNING.store(true, Ordering::Release);

    let mut window = platform_idf::now_us();
    let mut worst = 0u32;
    let mut samples = [0i16; 2048];
    loop {
        nes.set_buttons(BUTTONS.load(Ordering::Relaxed));
        let slot = writer_slot();
        DRAW_SLOT.store(slot, Ordering::Relaxed);
        let start = platform_idf::now_us();
        nes.run_frame();
        worst = worst.max(platform_idf::now_us().wrapping_sub(start) as u32);
        publish(slot);
        FRAMES.fetch_add(1, Ordering::Relaxed);

        let n = FRAME_AUDIO.lock(|a| {
            let (buf, len) = &mut *a.borrow_mut();
            let n = *len;
            if let (Some(d), Some(s)) = (samples.get_mut(..n), buf.get(..n)) {
                d.copy_from_slice(s);
            }
            *len = 0;
            n
        });
        if audio.write(samples.get(..n).unwrap_or(&[])).await.is_err() {
            warn!("nes: audio write failed");
        }

        let now = platform_idf::now_us();
        if now.wrapping_sub(window) >= 1_000_000 {
            FRAME_US_MAX.store(worst, Ordering::Relaxed);
            worst = 0;
            window = now;
        }
    }
}
