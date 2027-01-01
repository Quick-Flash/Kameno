/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! NES on the P4, using Supren's `kameno-nes` core unchanged.
//!
//! Same shape as [`crate::games::gameboy`]: ROM from `/ROMS` in PSRAM, one task
//! paced by the audio DMA (44.1 kHz), frames handed to the renderer through
//! three slots. Here each slot is an RGB565 picture in PSRAM written line by
//! line by a separate scanline worker, with PPUMASK applied. The display
//! renderer only scales the completed frame (2.5x to 640x600).

use core::cell::{Cell, RefCell, UnsafeCell};
use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};

use embassy_executor::Spawner;
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::signal::Signal;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use log::{info, warn};
use crate::chime::EmulatorAudio;
use platform::gfx::{Image, PsramBuf};
use kameno_nes::cartridge::Region;
use kameno_nes::instance::{Host, HostContext, Nes};
use kameno_nes::output::LineJob;

pub const WIDTH: u32 = 256;
pub const HEIGHT: u32 = 240;

/// What is shown of the 256x240 picture, decided by the game itself.
///
/// The top and bottom 8 lines are always hidden: NTSC TVs never showed them
/// and games leave scroll garbage there.
///
/// The left and right 8 columns are hidden once the game blanks its left
/// background column through PPUMASK (bit 1 clear while the background is
/// on). Games do that to hide the tile updates of horizontal scrolling, and those
/// same games (SMB3 is the classic case) show wrong attribute colors at the
/// right edge, which is real hardware behavior that TVs cut off. A game that
/// never blanks the column keeps its full 256 px width. The choice holds for
/// the rest of the ROM's session so the picture does not jump.
pub fn visible_region() -> platform::gfx::Region {
    if LEFT_BLANKED.load(Ordering::Relaxed) {
        platform::gfx::Region { x: 8, y: 8, width: 240, height: 224 }
    } else {
        platform::gfx::Region { x: 0, y: 8, width: 256, height: 224 }
    }
}

/// Display scale for a region: the largest 1/16 step that fits 640x600,
/// the area between the touch controls (240 px: 2.625, 256 px: 2.5).
pub fn display_scale(region: platform::gfx::Region) -> f32 {
    let fit = (640.0 / region.width as f32).min(600.0 / region.height as f32);
    (fit * 16.0) as u32 as f32 / 16.0
}

/// The running game has blanked its left column at least once.
static LEFT_BLANKED: AtomicBool = AtomicBool::new(false);
/// PPUMASK: show the background in the leftmost 8 px; show the background.
/// (Hiding only sprites there, against sprite pop-in, does not count.)
const MASK_BG_LEFT: u8 = 0x02;
const MASK_BG: u8 = 0x08;

/// Pressed buttons, NES serial order from bit 15: A, B, Select, Start, Up,
/// Down, Left, Right; the second player's from bit 7.
pub static BUTTONS: AtomicU16 = AtomicU16::new(0);
pub static RUNNING: AtomicBool = AtomicBool::new(false);
pub static FRAMES: AtomicU32 = AtomicU32::new(0);
pub static FRAME_US_MAX: AtomicU32 = AtomicU32::new(0);
/// Frames over the 16.7 ms budget (bench build only).
#[cfg(feature = "bench")]
pub static OVER_BUDGET: AtomicU32 = AtomicU32::new(0);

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

/// The newest frame picture, held (the emulator cannot write its slot) until
/// dropped, so it can be kept across an await. The pictures are out of the
/// shared mutex meanwhile (a reader may wait on the PPA), so another reader
/// finds none.
pub struct LatestFrame {
    slot: u8,
    slots: Option<[Image; 3]>,
}

impl LatestFrame {
    pub fn image(&self) -> Option<&Image> {
        self.slots.as_ref()?.get(usize::from(self.slot))
    }
}

impl Drop for LatestFrame {
    fn drop(&mut self) {
        if let Some(slots) = self.slots.take() {
            SLOTS.lock(|s| *s.borrow_mut() = Some(slots));
        }
        SLOT_STATE.lock(|s| {
            let (latest, _) = s.get();
            s.set((latest, 3));
        });
    }
}

/// The game has ended: free its pictures. PS1 and large GBA games need all memory.
pub async fn release_pictures() {
    for _ in 0..100 {
        let drawn = LINE_HEAD.load(Ordering::Relaxed) == LINE_TAIL.load(Ordering::Acquire);
        // `None` while the display reads one.
        if drawn && let Some(pictures) = SLOTS.lock(|s| s.borrow_mut().take()) {
            FRAMES_ALLOCATED.store(false, Ordering::Relaxed);
            SLOT_STATE.lock(|s| s.set((3, 3)));
            drop(pictures);
            return;
        }
        embassy_time::Timer::after_millis(1).await;
    }
}

/// Hold the newest frame picture until the result is dropped.
pub fn acquire_latest_frame() -> LatestFrame {
    let slot = SLOT_STATE.lock(|s| {
        let (latest, _) = s.get();
        s.set((latest, latest));
        latest
    });
    LatestFrame { slot, slots: SLOTS.lock(|s| s.borrow_mut().take()) }
}

const RING: usize = 8;
struct LineSlot {
    y: u16,
    /// `job` holds the line (else `pixels` and `mask`).
    is_job: bool,
    mask: u8,
    job: MaybeUninit<LineJob>,
    pixels: [u8; WIDTH as usize],
}
struct LineRing([UnsafeCell<LineSlot>; RING]);
// SAFETY: a slot is written only by the emulator while it is outside
// `LINE_TAIL..LINE_HEAD`, and read only by the worker while inside it; the
// indices are published with Release and read with Acquire.
unsafe impl Sync for LineRing {}
#[unsafe(link_section = ".bss.psram")]
static LINES: LineRing = LineRing(
    [const { UnsafeCell::new(LineSlot { y: 0, is_job: false, mask: 0, job: MaybeUninit::uninit(), pixels: [0; WIDTH as usize] }) }; RING],
);
/// Lines written (emulator) and lines drawn (worker), counted up and wrapping.
static LINE_HEAD: AtomicU32 = AtomicU32::new(0);
static LINE_TAIL: AtomicU32 = AtomicU32::new(0);
/// A line was written / a slot was freed.
static LINE_READY: Signal<CriticalSectionRawMutex, ()> = Signal::new();
static LINE_FREED: Signal<CriticalSectionRawMutex, ()> = Signal::new();
/// The picture slot and region of the frame being drawn. Set by the emulator
/// only while the ring is empty.
static FRAME_TARGET: Mutex<CriticalSectionRawMutex, Cell<(usize, Region)>> = Mutex::new(Cell::new((0, Region::Ntsc)));

/// The next free ring slot (the emulator made sure there is one).
fn free_slot() -> Option<*mut LineSlot> {
    let head = LINE_HEAD.load(Ordering::Relaxed);
    if head.wrapping_sub(LINE_TAIL.load(Ordering::Acquire)) as usize >= RING {
        // Cannot happen: `run` waits for a free slot before each scanline.
        warn!("nes: line ring full, line dropped");
        return None;
    }
    LINES.0.get(head as usize % RING).map(UnsafeCell::get)
}

/// Hand the slot from [`free_slot`] to the worker.
fn publish_line() {
    LINE_HEAD.store(LINE_HEAD.load(Ordering::Relaxed).wrapping_add(1), Ordering::Release);
    LINE_READY.signal(());
}

pub fn spawn_scanline_worker(spawner: Spawner) {
    crate::diagnostics::task_stats::spawn(spawner, "scanline_worker", scanline_worker().unwrap());
}

#[embassy_executor::task]
async fn scanline_worker() {
    // SAFETY: requests own their data and the worker holds no core-local driver.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    let mut region = Region::Ntsc;
    let mut lut = [0; 64];
    let mut lut_mask = None;
    let mut indices = [0; WIDTH as usize];
    loop {
        let tail = LINE_TAIL.load(Ordering::Relaxed);
        if tail == LINE_HEAD.load(Ordering::Acquire) {
            LINE_READY.wait().await;
            continue;
        }
        {
            let (slot, next_region) = FRAME_TARGET.lock(Cell::get);
            if next_region != region {
                region = next_region;
                lut_mask = None;
            }
            let Some(cell) = LINES.0.get(tail as usize % RING) else { continue };
            // SAFETY: the slot is inside TAIL..HEAD: filled and published
            // by the emulator, and not touched again until TAIL moves past it.
            let line = unsafe { &*cell.get() };
            let y = line.y;
            if u32::from(y) < HEIGHT {
                let (indices, mask) = if line.is_job {
                    // SAFETY: `is_job` is set only once `job` is written.
                    let job = unsafe { line.job.assume_init_ref() };
                    kameno_nes::nes::render_line_job(job, &mut indices);
                    (&indices, job.mask)
                } else {
                    (&line.pixels, line.mask)
                };
                if mask & (MASK_BG | MASK_BG_LEFT) == MASK_BG {
                    LEFT_BLANKED.store(true, Ordering::Relaxed);
                }
                if lut_mask != Some(mask) {
                    for (i, c) in lut.iter_mut().enumerate() {
                        *c = rgb565(kameno_nes::output::rgb(i as u8, mask, region));
                    }
                    lut_mask = Some(mask);
                }
                // SAFETY: the emulator owns this writer slot until Finish.
                // The renderer excludes it and each y is within the picture.
                let row = unsafe {
                    let base = SLOT_PIXELS[slot];
                    core::slice::from_raw_parts_mut(base.add(usize::from(y) * WIDTH as usize), WIDTH as usize)
                };
                for (dst, &index) in row.iter_mut().zip(indices) {
                    *dst = lut[usize::from(index & 63)];
                }
            }
        }
        LINE_TAIL.store(tail.wrapping_add(1), Ordering::Release);
        LINE_FREED.signal(());
    }
}

/// This frame's audio, 8-bit mono (the core hands it over once a frame).
static FRAME_AUDIO: Mutex<CriticalSectionRawMutex, RefCell<([u8; 1024], usize)>> =
    Mutex::new(RefCell::new(([0; 1024], 0)));

struct P4NesHost {
    rom: PsramBuf,
    prg_ram: PsramBuf,
    chr_ram: PsramBuf,
    /// PRG RAM was written since the last check (save timing).
    ram_written: bool,
}

fn rgb565(argb: u32) -> u16 {
    let (r, g, b) = ((argb >> 16) & 0xff, (argb >> 8) & 0xff, argb & 0xff);
    (((r >> 3) << 11) | ((g >> 2) << 5) | (b >> 3)) as u16
}

impl Host for P4NesHost {
    const ROM_PREFETCH: bool = true;
    const LINE_JOBS: bool = true;

    #[inline(always)]
    fn rom_prefetch(&mut self, offset: u32, out: &mut [u8; 16]) -> bool {
        let Some(source) = self.rom.as_slice().get(offset as usize..).and_then(|bytes| bytes.first_chunk::<16>()) else {
            return false;
        };
        *out = *source;
        true
    }

    fn rom_len(&self) -> u32 {
        self.rom.as_slice().len() as u32
    }

    fn rom_read(&mut self, offset: u32) -> u8 {
        self.rom.as_slice().get(offset as usize).copied().unwrap_or(0xff)
    }

    fn prg_ram_len(&self) -> u32 {
        self.prg_ram.as_slice().len() as u32
    }

    fn prg_ram_read(&mut self, offset: u16) -> u8 {
        self.prg_ram.as_slice().get(usize::from(offset)).copied().unwrap_or(0xff)
    }

    fn prg_ram_write(&mut self, offset: u16, value: u8) {
        if let Some(b) = self.prg_ram.as_mut_slice().get_mut(usize::from(offset)) {
            *b = value;
            self.ram_written = true;
        }
    }

    fn chr_ram_len(&self) -> u32 {
        self.chr_ram.as_slice().len() as u32
    }

    fn chr_ram_read(&mut self, offset: u32) -> u8 {
        self.chr_ram.as_slice().get(offset as usize).copied().unwrap_or(0)
    }

    fn chr_ram_write(&mut self, offset: u32, value: u8) {
        if let Some(b) = self.chr_ram.as_mut_slice().get_mut(offset as usize) {
            *b = value;
        }
    }

    /// The core builds each job straight in its ring slot: a job is ~1 KB,
    /// and copying it cost ~14% of the emulator's time (ROM memcpy).
    fn line_job_slot(&mut self, _y: u16) -> Option<core::ptr::NonNull<LineJob>> {
        // SAFETY: the free slot is the emulator's until `publish_line`.
        free_slot().and_then(|slot| core::ptr::NonNull::new(unsafe { (*slot).job.as_mut_ptr() }))
    }

    fn commit_line_job(&mut self, y: u16) {
        if let Some(slot) = free_slot() {
            // SAFETY: as above; the core finished writing `job`.
            unsafe {
                (*slot).y = y;
                (*slot).is_job = true;
            }
            publish_line();
        }
    }

    fn draw_line_job(&mut self, y: u16, job: &LineJob) -> bool {
        if let Some(slot) = free_slot() {
            // SAFETY: the free slot is the emulator's until `publish_line`.
            unsafe {
                (*slot).job.write(*job);
                (*slot).y = y;
                (*slot).is_job = true;
            }
            publish_line();
        }
        true
    }

    fn draw_line(&mut self, y: u16, indices: &[u8; 256], mask: u8) {
        if let Some(slot) = free_slot() {
            // SAFETY: the free slot is the emulator's until `publish_line`.
            unsafe {
                (*slot).pixels = *indices;
                (*slot).mask = mask;
                (*slot).y = y;
                (*slot).is_job = false;
            }
            publish_line();
        }
    }

    fn audio(&mut self, samples: &[u8]) {
        FRAME_AUDIO.lock(|a| {
            let (buf, len) = &mut *a.borrow_mut();
            for (to, from) in buf.iter_mut().skip(*len).zip(samples) {
                *to = *from;
                *len += 1;
            }
        });
    }
}

/// The machine and its host live for the rest of the program.
/// The machine lives in the shared session region (see `session`).
pub(crate) const MACHINE_BYTES: usize = core::mem::size_of::<Nes<'static, P4NesHost>>();
static FRAMES_ALLOCATED: AtomicBool = AtomicBool::new(false);

pub enum StartError {
    NoMemory,
    Init(kameno_nes::instance::InitError),
}

/// Run this cartridge until a replacement is queued.
pub async fn run(
    rom: PsramBuf,
    audio: &mut EmulatorAudio,
    show: bool,
    save_name: Option<crate::storage::files::SaveName>,
) -> Result<(), StartError> {
    if !FRAMES_ALLOCATED.load(Ordering::Relaxed) {
        let mut images = [
            Image::blank(WIDTH, HEIGHT).ok_or(StartError::NoMemory)?,
            Image::blank(WIDTH, HEIGHT).ok_or(StartError::NoMemory)?,
            Image::blank(WIDTH, HEIGHT).ok_or(StartError::NoMemory)?,
        ];
        for (i, img) in images.iter_mut().enumerate() {
            // SAFETY: set once, before the first frame is rendered.
            unsafe { SLOT_PIXELS[i] = img.pixels_mut().as_mut_ptr() };
        }
        SLOTS.lock(|s| *s.borrow_mut() = Some(images));
        FRAMES_ALLOCATED.store(true, Ordering::Relaxed);
    }

    let rom_len = rom.as_slice().len();
    let host = P4NesHost {
        rom,
        prg_ram: PsramBuf::new(32 * 1024).ok_or(StartError::NoMemory)?,
        chr_ram: PsramBuf::new(32 * 1024).ok_or(StartError::NoMemory)?,
        ram_written: false,
    };
    let context = HostContext::new(host);
    // SAFETY: the emulator task exclusively owns this uninitialized slot.
    // It holds the machine only until it is dropped below, before context
    // goes out of scope. The cast gives the slot that shorter lifetime.
    // The machine, 22 KB, starts on the stack: core 0's has no room for it.
    let nes = platform::offload::on_deep_stack(|| unsafe {
        Nes::init_in_place(&mut *crate::session::slot::<Nes<'static, P4NesHost>>().cast(), &context)
    })
    .map_err(StartError::Init)?;

    // NTSC games run at 60.1 fps: locked to the 60 Hz panel (`locked_rate`).
    // PAL games keep their 50 fps.
    let pal = nes.cartridge().region == Region::Pal;
    let rate = if pal {
        kameno_nes::nes_apu::NES_APU_SAMPLE_RATE as u32
    } else {
        EmulatorAudio::locked_rate(kameno_nes::nes_apu::NES_APU_SAMPLE_RATE as u32, 60.0988)
    };
    if audio.set_rate(rate).is_err() {
        warn!("nes: could not set the audio rate");
    }
    info!("nes: running ({} KiB ROM)", rom_len / 1024);
    // Battery save: `<rom>.sav` in /ROMS.
    let battery_len = nes.battery_len();
    let mut save = match save_name {
        Some(name) if battery_len > 0 => PsramBuf::new(battery_len).map(|image| (name, image)),
        _ => None,
    };
    if let Some((name, image)) = save.as_mut() {
        if crate::storage::files::load_save(name, image.as_mut_slice()).await {
            let ok = image.as_slice().chunks(512).enumerate().all(|(i, chunk)| nes.load_battery_chunk(i * 512, chunk).is_ok());
            nes.finish_battery_load();
            info!("nes: {} save {}", if ok { "loaded" } else { "rejected" }, name.as_str());
        } else {
            info!("nes: no save {} yet", name.as_str());
        }
    }
    nes.host_mut().ram_written = false;
    let mut quiet = 0u32;
    LEFT_BLANKED.store(false, Ordering::Relaxed);
    RUNNING.store(true, Ordering::Release);
    if show {
        crate::games::SHOW_UPLOADED_GAME.store(true, Ordering::Release);
    }

    let mut window = platform::now_us();
    let mut worst = 0u32;
    let mut samples = [0i16; 2048];
    let region = nes.cartridge().region;
    let frame_us = if region == Region::Pal { 19_997 } else { crate::chime::DISPLAY_FRAME_US };
    loop {
        // Leaving the game screen pauses it: save first.
        if !crate::games::game_visible() && nes.battery_dirty() && let Some((name, image)) = save.as_mut() {
            store_battery(nes, name, image).await;
        }
        if !crate::games::wait_for_game(audio).await {
            break;
        }
        let touch = crate::games::controls::pressed();
        let touch = buttons_from(touch & 1 != 0, touch & 2 != 0, touch & 4 != 0, touch & 8 != 0,
                                 touch & 64 != 0, touch & 128 != 0, touch & 32 != 0, touch & 16 != 0);
        nes.set_buttons(BUTTONS.load(Ordering::Relaxed) | touch);
        let slot = writer_slot();
        let start = platform::now_us();
        // The ring is empty here (drained at the end of the last frame).
        FRAME_TARGET.lock(|t| t.set((slot, region)));
        loop {
            // step_scanline emits at most one visible scanline: make room
            // for it first.
            while LINE_HEAD.load(Ordering::Relaxed).wrapping_sub(LINE_TAIL.load(Ordering::Acquire)) as usize >= RING {
                LINE_FREED.wait().await;
            }
            if nes.step_scanline() {
                break;
            }
        }
        while LINE_TAIL.load(Ordering::Acquire) != LINE_HEAD.load(Ordering::Relaxed) {
            LINE_FREED.wait().await;
        }
        let frame_time_us = platform::now_us().wrapping_sub(start) as u32;
        worst = worst.max(frame_time_us);
        #[cfg(feature = "bench")]
        if frame_time_us > 16_700 {
            OVER_BUDGET.fetch_add(1, Ordering::Relaxed);
        }
        publish(slot);
        FRAMES.fetch_add(1, Ordering::Relaxed);

        // Save once PRG RAM has been quiet for a second after a write.
        if core::mem::take(&mut nes.host_mut().ram_written) {
            quiet = 0;
        } else {
            quiet = quiet.saturating_add(1);
        }
        if quiet >= 60 && nes.battery_dirty() && let Some((name, image)) = save.as_mut() {
            store_battery(nes, name, image).await;
            quiet = 0;
        }

        let n = FRAME_AUDIO.lock(|a| {
            let (buf, len) = &mut *a.borrow_mut();
            // As stereo.
            for (pair, &s) in samples.as_chunks_mut::<2>().0.iter_mut().zip(buf.iter().take(*len)) {
                *pair = [(i16::from(s) - 128) << 7; 2];
            }
            core::mem::take(len) * 2
        });
        if audio.play_frame(samples.get_mut(..n).unwrap_or(&mut []), start, frame_us).await.is_err() {
            warn!("nes: audio write failed");
        }
        // A frame running late never waits on audio or the ring, so let the
        // core's other tasks (those still pinned to it) run once a frame.
        embassy_futures::yield_now().await;

        let now = platform::now_us();
        if now.wrapping_sub(window) >= 1_000_000 {
            FRAME_US_MAX.store(worst, Ordering::Relaxed);
            worst = 0;
            window = now;
        }
    }
    // Another game was asked for: keep this one's progress.
    if nes.battery_dirty() && let Some((name, image)) = save.as_mut() {
        store_battery(nes, name, image).await;
    }
    RUNNING.store(false, Ordering::Release);
    // SAFETY: the initialized machine is exclusive to this task and its
    // host context remains alive until after the machine is dropped.
    unsafe { core::ptr::drop_in_place(nes) };
    Ok(())
}

/// Write the cartridge's battery RAM to its save file.
async fn store_battery(nes: &mut Nes<'_, P4NesHost>, name: &crate::storage::files::SaveName, image: &mut PsramBuf) {
    let ok = image.as_mut_slice().chunks_mut(512).enumerate().all(|(i, chunk)| nes.save_battery_chunk(i * 512, chunk).is_ok());
    if ok && crate::storage::files::store_save(name, image.as_slice()).await {
        nes.mark_battery_saved();
        info!("nes: saved {}", name.as_str());
    } else {
        warn!("nes: could not write {}", name.as_str());
    }
}
