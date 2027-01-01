/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};

use embassy_futures::yield_now;
use embassy_time::{Duration, with_timeout};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use alloc::boxed::Box;
use log::{info, warn};
use platform::gfx::PsramBuf;
use kameno_gba::{AUDIO_FRAME_SAMPLES, AUDIO_RATE, Boot, FrameRenderer, GameBoyAdvance, LoadError, RenderMode, RunResult};

use crate::{chime::EmulatorAudio, storage::files::SaveName};

pub const WIDTH: u32 = 240;
pub const HEIGHT: u32 = 160;
const FRAME_PERIOD_US: u64 = 16_743;
/// Spare time that `jit_prefill` leaves at the end of a frame.
#[cfg(feature = "gba-jit")]
const PREFILL_RESERVE_US: u64 = 2_000;
const SAVE_INTERVAL_FRAMES: u32 = 60;
/// Guest cycles per run slice: a whole frame (280,896 cycles). Yielding
/// mid-frame let other tasks run on this core and evict the emulator's
/// working set from the caches; the executor's other worker runs them
/// instead.
const SLICE_CYCLES: u32 = 280_896;
const MAX_SLICES: u32 = 280_896 / SLICE_CYCLES + 2;
/// Cartridge clock for a game without a stored one: 2026-01-01 12:00 UTC.
const DEFAULT_CLOCK: i64 = 1_767_268_800;
/// Emulated cycles per frame and per second.
const FRAME_CYCLES: i64 = 280_896;
const CYCLES_PER_SECOND: i64 = 16_777_216;

pub static RUNNING: AtomicBool = AtomicBool::new(false);
pub static BUTTONS: AtomicU16 = AtomicU16::new(0);
pub static FRAMES: AtomicU32 = AtomicU32::new(0);
/// Exec ranges of the translator's code chunks, and whether translated code
/// is running (for the PC sampler).
#[cfg(all(feature = "gba-jit", target_arch = "riscv32"))]
pub static JIT_RANGES: [(AtomicU32, AtomicU32); 8] = [const { (AtomicU32::new(0), AtomicU32::new(0)) }; 8];
#[allow(dead_code)] // read only by the pc-profile feature
pub static JIT_ACTIVE: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
pub static FRAME_US_MAX: AtomicU32 = AtomicU32::new(0);
/// Frames over the 16.7 ms budget (bench build only).
#[cfg(feature = "bench")]
pub static OVER_BUDGET: AtomicU32 = AtomicU32::new(0);
/// Emulation time per frame over the last 300 frames (excluding publishing).
pub static EMULATION_US_AVG: AtomicU32 = AtomicU32::new(0);
pub static EMULATION_US_MAX: AtomicU32 = AtomicU32::new(0);

pub fn benchmark_buttons(frame: u32) -> u16 {
    if option_env!("KAMENO_GBA_BENCH_INPUT").is_none() {
        0
    } else if (240..650).contains(&frame) && frame % 90 < 4 {
        1 << 3
    } else if option_env!("KAMENO_BENCH_PLAY").is_some() {
        // Through the introduction (Birch's speech, the name, the truck) as
        // in tools/emulators/gba/README.md: A every 24 frames, then B to
        // close the truck's text, then walk left and right.
        match frame {
            650..6400 if frame % 24 < 4 => 1,
            6400..6600 if frame % 24 < 4 => 1 << 1,
            6600.. if frame % 120 < 24 => {
                if frame % 240 < 120 { 1 << 4 } else { 1 << 5 }
            }
            _ => 0,
        }
    } else if (650..1250).contains(&frame) && frame % 90 < 4 {
        1
    } else {
        0
    }
}

/// Frames travel to the render task, which draws them on whichever core
/// the emulator is not using, and come back for the next hand-off. There
/// are two renderers: a frame handed off while the other is still being
/// drawn waits its turn instead of being dropped, so a frame that takes a
/// little over the refresh interval to draw costs a little, not every
/// other frame.
/// Two render tasks, so that one can start a frame on a free core while the
/// other still draws the one before. Each has its own renderer and jobs: the
/// frame's number and the renderer holding it.
const RENDERERS: usize = 2;
type Job = (u32, Box<FrameRenderer>);
static RENDER_JOB: [Channel<CriticalSectionRawMutex, Job, 1>; RENDERERS] = [const { Channel::new() }; RENDERERS];
static RENDER_DONE: Channel<CriticalSectionRawMutex, (usize, Box<FrameRenderer>), RENDERERS> = Channel::new();
/// Lines drawn per poll, so the render tasks share the cores with the
/// emulator, display and input tasks.
const LINES_PER_POLL: usize = 16;
/// While linked: the emulator waits for its partner several times a frame,
/// and a renderer that took its core meanwhile holds it up.
const LINES_PER_POLL_LINKED: usize = 4;
/// Lines enlarged at a time: the DMA writes them out while the next are drawn.
const LINES_PER_COPY: usize = 4;
/// The renderer's pictures are this many times the GBA's size, each pixel an
/// exact square. The PPA always smooths, which blurs pixel art enlarged
/// 2.6-3.75 times: this way it only softens the squares' edges. Not 3x: that
/// picture (720x480) took the PPA 13 ms a frame, not 9.
pub const ENLARGED: u32 = 2;

/// Draw `lines` lines from `first` into `picture`, enlarged.
#[inline(never)]
fn draw_lines(job: &mut FrameRenderer, first: usize, lines: usize, picture: &mut platform::gfx::Image) {
    const LINE: usize = WIDTH as usize;
    const ENLARGED_LINE: usize = LINE * (ENLARGED * ENLARGED) as usize;
    let last = first + lines;
    let Some(out) = picture.pixels_mut().get_mut(first * ENLARGED_LINE..last * ENLARGED_LINE) else { return };
    let mut doubler = platform::dma::Doubler::new(out);
    let mut rows = [platform::pie::Pixels([0; 8]); LINE / 8 * LINES_PER_COPY];
    for first in (first..last).step_by(LINES_PER_COPY) {
        for (line, row) in (first..).zip(rows.chunks_exact_mut(LINE / 8)) {
            row.copy_from_slice(job.render_row(line));
        }
        doubler.push(&rows, LINE, LINE);
    }
}

pub fn spawn_renderer(spawner: embassy_executor::Spawner) {
    crate::diagnostics::task_stats::spawn(spawner, "gba_renderer_0", renderer(0).unwrap());
    crate::diagnostics::task_stats::spawn(spawner, "gba_renderer_1", renderer(1).unwrap());
    #[cfg(all(feature = "gba-jit", target_arch = "riscv32"))]
    crate::diagnostics::task_stats::spawn(spawner, "gba_jit_worker", jit_worker().unwrap());
}

/// The running machine's background translator (see `jit_worker`).
#[cfg(all(feature = "gba-jit", target_arch = "riscv32"))]
static JIT_WORKER: Channel<CriticalSectionRawMutex, kameno_gba::jit::background::Worker, 1> = Channel::new();

/// Translates ROM code the emulator put off, on whichever core is free
/// (both are about half idle in play): new scenes then interpret less.
#[cfg(all(feature = "gba-jit", target_arch = "riscv32"))]
#[embassy_executor::task]
async fn jit_worker() {
    // SAFETY: the worker owns its data and the task holds no core-local driver.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    loop {
        let mut worker = JIT_WORKER.receive().await;
        while !worker.stopped() {
            // A block takes 0.05-0.3 ms: let other tasks in between.
            if worker.run() {
                // During a scene load the emulator's core is in one long
                // poll and this core always has work queued, so neither
                // runs the audio top-up task (woken on the busy core, and
                // taken over only by an idle one): top up here.
                platform::audio::top_up();
                yield_now().await;
            } else {
                embassy_time::Timer::after_millis(1).await;
            }
        }
    }
}

#[embassy_executor::task(pool_size = RENDERERS)]
async fn renderer(id: usize) {
    // SAFETY: the job owns its data and the task holds no core-local driver.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    let mut stats = (0u32, 0u64, 0u64);
    let mut work = (0u64, 0u64);
    loop {
        let (number, mut job) = RENDER_JOB[id].receive().await;
        let start = platform::now_us();
        // Draw straight into a free display picture, in the panel's format.
        if let Some(mut drawing) = PICTURES.take_free() {
            let lines = if crate::games::link::gba_connected() { LINES_PER_POLL_LINKED } else { LINES_PER_POLL };
            for first in (0..HEIGHT as usize).step_by(lines) {
                let chunk = platform::now_us();
                let (cycles, retired) = counters();
                draw_lines(&mut job, first, lines, &mut drawing.image);
                let (cycles_after, retired_after) = counters();
                work.0 += u64::from(cycles_after.wrapping_sub(cycles));
                work.1 += u64::from(retired_after.wrapping_sub(retired));
                stats.1 += platform::now_us().wrapping_sub(chunk);
                yield_now().await;
            }
            PICTURES.publish_in_order(drawing, number);
        }
        stats.2 += platform::now_us().wrapping_sub(start);
        stats.0 += 1;
        if stats.0 == 300 {
            info!(
                "gba renderer: drawing {} us, elapsed {} us per frame; {} cycles {} instructions",
                stats.1 / 300,
                stats.2 / 300,
                work.0 / 300,
                work.1 / 300
            );
            #[cfg(feature = "gba-render-profile")]
            {
                let stage = |i: usize| kameno_gba::video::STAGE_CYCLES[i].swap(0, Ordering::Relaxed) / 300;
                info!(
                    "gba renderer stages per frame (instructions): objects {} the rest {}",
                    stage(0), stage(1)
                );
            }
            stats = (0, 0, 0);
            work = (0, 0);
        }
        RENDER_DONE.send((id, job)).await;
    }
}

/// The drawn frames the display shows.
pub static PICTURES: crate::media::pictures::Pictures = crate::media::pictures::Pictures::with_count(2 + RENDERERS);

struct Rom(PsramBuf);

/// How long after a frame's start emulation waits for a renderer: less than
/// the 16.7 ms that a frame's sound lasts.
const RENDERER_WAIT_US: u64 = 15_000;

/// The emulator with its internal work RAM in the session region.
type Machine = GameBoyAdvance<Rom, crate::session::GbaIwram>;

/// The emulator reads ROM as words; the PSRAM buffer is word-aligned, so
/// this is a view, not a copy.
impl AsRef<[u32]> for Rom {
    #[inline]
    fn as_ref(&self) -> &[u32] {
        self.0.as_words()
    }
}

#[derive(Debug)]
pub enum StartError {
    NoMemory,
    InvalidRom(LoadError),
}

async fn load_save(machine: &mut Machine, name: &SaveName) {
    let size = machine.save_data().len();
    if size == 0 {
        return;
    }
    let sizes = if machine.save_type() == kameno_gba::SaveType::EepromAuto { [8192, 512] } else { [size, 0] };
    for size in sizes.into_iter().filter(|&size| size != 0) {
        let Some(mut buffer) = PsramBuf::new(size) else { return };
        if crate::storage::files::load_save(name, buffer.as_mut_slice()).await && machine.load_save(buffer.as_slice()) {
            info!("gba: loaded {} ({} bytes)", name.as_str(), size);
            return;
        }
    }
}

/// The frame has no wall clock, so the cartridge clock runs on emulated
/// time and its reading is kept beside the save (`name.gba.rtc`).
struct Clock {
    base: i64,
    frames: i64,
    stored: i64,
}

impl Clock {
    async fn load(save: Option<&SaveName>) -> Self {
        let mut bytes = [0; 8];
        let sidecar = save.and_then(SaveName::rtc_sidecar);
        let base = match sidecar {
            Some(name) if crate::storage::files::load_save(&name, &mut bytes).await => i64::from_le_bytes(bytes),
            _ => DEFAULT_CLOCK,
        };
        Self { base, frames: 0, stored: base }
    }

    fn now(&self) -> i64 {
        self.base + self.frames * FRAME_CYCLES / CYCLES_PER_SECOND
    }

    async fn store(&mut self, save: &SaveName) {
        let now = self.now();
        if now != self.stored
            && let Some(name) = save.rtc_sidecar()
            && crate::storage::files::store_save(&name, &now.to_le_bytes()).await
        {
            self.stored = now;
        }
    }
}

/// Cycle and retired-instruction counters of this core.
fn counters() -> (u32, u32) {
    let (cycles, retired): (u32, u32);
    // SAFETY: reads machine-mode performance counters.
    unsafe {
        core::arch::asm!("csrr {0}, mcycle", "csrr {1}, minstret", out(reg) cycles, out(reg) retired);
    }
    (cycles, retired)
}

/// Development: emulate to `frame`, then draw that frame repeatedly so a
/// profile shows only the renderer.
fn render_bench(machine: &mut Machine, frame: u32) {
    machine.set_render_mode(RenderMode::Deferred);
    let mut job = Box::new(FrameRenderer::new());
    for n in 0..frame {
        // The scripted input, so the bench reaches the scene a play run shows.
        machine.set_keys(benchmark_buttons(n));
        while machine.run(SLICE_CYCLES) != RunResult::FrameReady {}
        machine.hand_off_frame(&mut job);
    }
    // Past the profiler's warm-up, so a `pc-profile` build samples this.
    FRAMES.store(u32::MAX / 2, Ordering::Relaxed);
    for round in 0..15 {
        let start = platform::now_us();
        let (cycles, retired) = counters();
        for _ in 0..100 {
            for line in 0..HEIGHT as usize {
                core::hint::black_box(job.render_row(line));
            }
        }
        let (cycles_after, retired_after) = counters();
        info!(
            "gba render bench: round {} {} us/frame, {} cycles {} instructions",
            round,
            platform::now_us().wrapping_sub(start) / 100,
            cycles_after.wrapping_sub(cycles) / 100,
            retired_after.wrapping_sub(retired) / 100
        );
    }
}

/// Development: time blocks of 100 frames with and without the scheduler
/// suspended on this core, to separate emulation cost from preemption.
fn bench(machine: &mut Machine) {
    for round in 0..8 {
        let suspended = round % 2 == 1;
        let start = platform::now_us();
        let (cycles0, retired0) = counters();
        for _ in 0..100 {
            if suspended {
                // Interrupts masked, the nearest thing to a suspended scheduler.
                critical_section::with(|_| while machine.run(SLICE_CYCLES) != RunResult::FrameReady {});
            } else {
                while machine.run(SLICE_CYCLES) != RunResult::FrameReady {}
            }
        }
        let (cycles1, retired1) = counters();
        let per_frame = platform::now_us().wrapping_sub(start) / 100;
        info!(
            "gba bench: round {} {} {} us/frame, {} cycles {} instructions per frame",
            round,
            if suspended { "suspended" } else { "normal" },
            per_frame,
            cycles1.wrapping_sub(cycles0) / 100,
            retired1.wrapping_sub(retired0) / 100
        );
    }
}

/// Writes the save in the background: a card write takes about a second,
/// and a game saving changes its save over many frames, so waiting for the
/// card stalled the game for seconds. The save is copied, the copy written
/// while the game runs on, and the clock written after it.
struct Saver {
    /// The save as it is being written.
    image: PsramBuf,
    /// The clock reading being written.
    clock: [u8; 8],
    pending: Option<Pending>,
    /// The last write failed: write again even if nothing changed.
    retry: bool,
    #[cfg(feature = "gba-jit")]
    code: CodeList,
}

/// The game's translated code, remembered on the card (`name.gba.jit`):
/// block keys, zeros after the last. The next session translates it in
/// spare time at the start, so that entering a scene never waits for it.
#[cfg(feature = "gba-jit")]
struct CodeList {
    image: PsramBuf,
    /// Keys on the card.
    stored: usize,
    /// When the last write started, in microseconds.
    written: u64,
}

#[cfg(feature = "gba-jit")]
impl CodeList {
    const BYTES: usize = kameno_gba::jit::runtime::LEARNED_MAX * 4;
    /// New blocks that make a write worth it, and the time between two.
    const NEW: usize = 32;
    const INTERVAL_US: u64 = 30_000_000;

    async fn load(machine: &mut Machine, name: Option<&SaveName>) -> Option<Self> {
        let mut list = Self { image: PsramBuf::new(Self::BYTES)?, stored: 0, written: platform::now_us() };
        if let Some(name) = name.and_then(SaveName::code_sidecar)
            && crate::storage::files::load_save(&name, list.image.as_mut_slice()).await
        {
            let keys = list.image.as_slice().as_chunks::<4>().0.iter().map(|key| u32::from_le_bytes(*key));
            machine.jit_learn(keys.take_while(|&key| key != 0));
            list.stored = machine.jit_learned().len();
            info!("gba: {} blocks of code known", list.stored);
        }
        Some(list)
    }

    /// Fill the image if there is enough new to write.
    fn fill(&mut self, machine: &Machine, new: usize) -> bool {
        let keys = machine.jit_learned();
        if keys.len() < self.stored + new {
            return false;
        }
        let image = self.image.as_mut_slice().as_chunks_mut::<4>().0;
        for (i, slot) in image.iter_mut().enumerate() {
            *slot = keys.get(i).copied().unwrap_or(0).to_le_bytes();
        }
        self.stored = keys.len();
        self.written = platform::now_us();
        true
    }
}

enum Pending {
    Save,
    Clock(i64),
    #[cfg(feature = "gba-jit")]
    Code,
}

impl Saver {
    async fn new(machine: &mut Machine, name: Option<&SaveName>) -> Option<Self> {
        let image = PsramBuf::new(machine.save_data().len().max(1))?;
        Some(Self {
            image,
            clock: [0; 8],
            pending: None,
            retry: false,
            #[cfg(feature = "gba-jit")]
            code: CodeList::load(machine, name).await?,
        })
    }

    /// Advance the background save: collect a finished write, then start
    /// the next one (the clock after a save, or a changed save).
    async fn poll(&mut self, machine: &mut Machine, name: &SaveName, clock: &mut Option<Clock>) {
        if let Some(pending) = self.pending.take() {
            let Some(written) = crate::storage::files::save_finished() else {
                self.pending = Some(pending);
                return;
            };
            match pending {
                Pending::Save if written => {
                    info!("gba: saved {}", name.as_str());
                    if let Some(clock) = clock.as_ref()
                        && clock.now() != clock.stored
                        && let Some(sidecar) = name.rtc_sidecar()
                    {
                        let now = clock.now();
                        self.clock = now.to_le_bytes();
                        if crate::storage::files::store_save_start(&sidecar, &self.clock).await {
                            self.pending = Some(Pending::Clock(now));
                        }
                    }
                }
                Pending::Save => {
                    warn!("gba: could not write {}", name.as_str());
                    self.retry = true;
                }
                Pending::Clock(now) => {
                    if let (true, Some(clock)) = (written, clock.as_mut()) {
                        clock.stored = now;
                    }
                }
                #[cfg(feature = "gba-jit")]
                Pending::Code => {
                    if !written {
                        warn!("gba: could not write the code list");
                    }
                }
            }
            return;
        }
        let save = (machine.save_dirty() || self.retry) && option_env!("KAMENO_GBA_BENCH_INPUT").is_none();
        #[cfg(feature = "gba-jit")]
        if !save
            && platform::now_us().wrapping_sub(self.code.written) > CodeList::INTERVAL_US
            && let Some(sidecar) = name.code_sidecar()
            && self.code.fill(machine, CodeList::NEW)
            && crate::storage::files::store_save_start(&sidecar, self.code.image.as_slice()).await
        {
            self.pending = Some(Pending::Code);
            return;
        }
        if !save {
            return;
        }
        let len = machine.save_data().len();
        let Some(image) = self.image.as_mut_slice().get_mut(..len) else { return };
        image.copy_from_slice(machine.save_data());
        machine.mark_save_clean();
        self.retry = false;
        let Some(image) = self.image.as_slice().get(..len) else { return };
        if crate::storage::files::store_save_start(name, image).await {
            self.pending = Some(Pending::Save);
        } else {
            self.retry = true;
        }
    }

    /// Leaving the game: finish the background write, then write what is
    /// left (save and clock) and wait for it.
    async fn finish(&mut self, machine: &mut Machine, name: &SaveName, clock: &mut Option<Clock>) {
        while self.pending.is_some() {
            embassy_time::Timer::after_millis(5).await;
            self.poll(machine, name, clock).await;
        }
        if option_env!("KAMENO_GBA_BENCH_INPUT").is_some() {
            return;
        }
        if (machine.save_dirty() || self.retry) && crate::storage::files::store_save(name, machine.save_data()).await {
            machine.mark_save_clean();
            self.retry = false;
            info!("gba: saved {}", name.as_str());
        }
        if let Some(clock) = clock {
            clock.store(name).await;
        }
        #[cfg(feature = "gba-jit")]
        if let Some(sidecar) = name.code_sidecar()
            && self.code.fill(machine, 1)
        {
            crate::storage::files::store_save(&sidecar, self.code.image.as_slice()).await;
        }
    }
}

pub async fn run(
    rom: PsramBuf,
    tail: Option<kameno_gba::packed::Tail>,
    boot: Boot,
    output: &mut EmulatorAudio,
    show: bool,
    save: Option<SaveName>,
) -> Result<(), StartError> {
    let size = tail.as_ref().map_or(rom.as_slice().len(), |t| t.rom_size());
    let kind = tail.as_ref().map_or_else(|| kameno_gba::SaveType::detect(rom.as_slice()), |t| t.save_type());
    // SAFETY: the emulator task runs one machine at a time, and this one is
    // dropped before `run` returns.
    let iwram = unsafe { crate::session::GbaIwram::take() };
    let mut machine = GameBoyAdvance::with_memory(Rom(rom), boot, kind, iwram).map_err(StartError::InvalidRom)?;
    if let Some(tail) = tail { machine.attach_tail(tail); }
    if !PICTURES.allocate(WIDTH * ENLARGED, HEIGHT * ENLARGED) {
        return Err(StartError::NoMemory);
    }
    if let Some(name) = &save {
        load_save(&mut machine, name).await;
    }
    let mut clock = match machine.has_rtc() {
        true => Some(Clock::load(save.as_ref()).await),
        false => None,
    };
    if output.set_rate(AUDIO_RATE).is_err() {
        warn!("gba: could not configure the audio rate");
    }

    info!("gba: running ({} KiB ROM, {:?} save)", size / 1024, machine.save_type());
    info!("gba: heap free {} KiB", platform::heap_stats().psram_free / 1024);
    RUNNING.store(true, Ordering::Release);
    if show {
        crate::games::SHOW_UPLOADED_GAME.store(true, Ordering::Release);
    }

    let mut pcm = [0i16; AUDIO_FRAME_SAMPLES];
    let benchmark_limit = option_env!("KAMENO_GBA_BENCH_FRAMES")
        .and_then(|limit| limit.parse::<u32>().ok());
    let first_frame = FRAMES.load(Ordering::Relaxed);
    let mut since_save = 0;
    let mut worst = 0;
    let mut window = platform::now_us();
    let mut stats = (0u32, 0u64, 0u32);
    let mut slowest: Option<(u32, u32, u32, u32, u32, u8, u32, u32)> = None;
    let mut handoff_us = 0u64;
    let mut loop_start = platform::now_us();
    let mut waits = (0u64, 0u64);
    let mut work = (0u64, 0u64);
    #[cfg(all(feature = "gba-jit", target_arch = "riscv32"))]
    let mut jit_stats = {
        let (free, largest) = (platform::heap_stats().psram_free as usize, 0usize);
        info!("gba: PSRAM free {} KiB, largest block {} KiB", free / 1024, largest / 1024);
        // 1 MiB chunks up to the limit, as many as leave room for the
        // translator's tables and 1.5 MiB for the session's own allocations:
        // 1 MiB for the last one, as interpreting is far too slow.
        let megabytes = option_env!("KAMENO_GBA_JIT_MB").and_then(|mb| mb.parse::<usize>().ok()).unwrap_or(6);
        let reserve = |arena: usize| kameno_gba::jit::runtime::table_bytes(arena) + if arena > 1 << 20 { 1500 << 10 } else { 1 << 20 };
        let arena = (1..=megabytes).rev().map(|mb| mb << 20).find(|&arena| free >= arena + reserve(arena)).unwrap_or(1 << 20);
        match crate::games::jit_code::PsramCode::new(arena, reserve(arena)) {
            Some(code) => {
                let chunks = kameno_gba::jit::code::CodeMemory::capacity(&code) / crate::games::jit_code::CHUNK;
                for (slot, (start, end)) in JIT_RANGES.iter().zip(code.exec_ranges()) {
                    slot.0.store(start, Ordering::Relaxed);
                    slot.1.store(end, Ordering::Relaxed);
                }
                machine.enable_jit(Box::new(code));
                // New code is translated when first reached: deferring it to
                // the interpreter under a per-frame budget made scene changes
                // slower (BENCH worst frame 74 ms with it, 68 ms without).
                machine.set_jit_clock(platform::now_us);
                // SAFETY: the ROM is a heap buffer that stays put while the
                // machine lives, and dropping the machine stops the worker.
                if let Some(worker) = unsafe { machine.jit_worker() }
                    && JIT_WORKER.try_send(worker).is_err()
                {
                    warn!("gba: background translator busy");
                }
                info!("gba: block translator on, {} MiB code arena", chunks);
            }
            None => warn!("gba: no executable PSRAM for the block translator; interpreting"),
        }
        machine.jit_stats().unwrap_or_default()
    };
    let mut saver = Saver::new(&mut machine, save.as_ref()).await.ok_or(StartError::NoMemory)?;
    // Drawing happens on the render tasks; frames go there at each VBlank.
    let mut idle_renderers = alloc::vec![(0, Box::new(FrameRenderer::new())), (1, Box::new(FrameRenderer::second()))];
    machine.set_render_mode(if option_env!("KAMENO_GBA_NO_RENDER").is_some() {
        RenderMode::Skip
    } else {
        RenderMode::Deferred
    });
    if option_env!("KAMENO_GBA_BENCH").is_some() {
        bench(&mut machine);
    }
    if let Some(frame) = option_env!("KAMENO_GBA_RENDER_BENCH").and_then(|frame| frame.parse().ok()) {
        render_bench(&mut machine, frame);
    }
    let mut paced = None;
    let mut link = crate::games::link::Gba::new();
    loop {
        if !crate::games::game_visible() {
            paced = None;
        }
        if let Some(name) = &save
            && !crate::games::game_visible()
        {
            saver.finish(&mut machine, name, &mut clock).await;
        }
        if !crate::games::wait_for_game(output).await {
            break;
        }
        paced.get_or_insert_with(platform::dma::Paced::new);

        let frame = FRAMES.load(Ordering::Relaxed);
        let keys = BUTTONS.load(Ordering::Relaxed) | crate::games::controls::held()
            | benchmark_buttons(frame.wrapping_sub(first_frame));
        // A/B: from frame 1800, alternate 600 interpreted and 600 translated frames.
        #[cfg(all(feature = "gba-jit", target_arch = "riscv32"))]
        if option_env!("KAMENO_GBA_JIT_AB").is_some() {
            machine.set_jit_paused(frame >= 1800 && frame / 600 % 2 == 1);
        }
        #[cfg(all(feature = "gba-jit", target_arch = "riscv32"))]
        JIT_ACTIVE.store(machine.jit_stats().is_some() && !machine.jit_paused(), Ordering::Relaxed);
        machine.set_keys(keys);
        if let Some(clock) = &mut clock {
            machine.set_rtc_time(clock.now());
            clock.frames += 1;
        }
        // Bench runs repeat: the same cartridge clock as the headless runner,
        // 2004-09-17 12:00 UTC plus emulated time.
        #[cfg(feature = "bench")]
        machine.set_rtc_time(1_095_422_400 + i64::from(frame) * 280_896 / 16_777_216);
        let work_before = machine.work();
        #[cfg(all(feature = "gba-jit", target_arch = "riscv32"))]
        let translated_before = machine.jit_stats().map_or((0, 0), |s| (s.blocks, s.translate_us));
        #[cfg(not(all(feature = "gba-jit", target_arch = "riscv32")))]
        let translated_before = (0u32, 0u32);
        let start = platform::now_us();
        let mut slices = 0;
        let mut emulated = 0;
        let linked = link.connected(&mut machine);
        if linked {
            if !link.run_frame(&mut machine).await {
                continue;
            }
            // With the waits for the partner.
            emulated = platform::now_us().wrapping_sub(start);
        }
        while !linked {
            let slice_start = platform::now_us();
            let (cycles_before, retired_before) = counters();
            let result = machine.run(SLICE_CYCLES);
            let (cycles_after, retired_after) = counters();
            work.0 += u64::from(cycles_after.wrapping_sub(cycles_before));
            work.1 += u64::from(retired_after.wrapping_sub(retired_before));
            emulated += platform::now_us().wrapping_sub(slice_start);
            if result == RunResult::FrameReady {
                break;
            }
            slices += 1;
            if slices >= MAX_SLICES {
                break;
            }
            // Large or slow frames still give touch, USB and SD time to run.
            yield_now().await;
        }
        if slices >= MAX_SLICES {
            warn!("gba: frame interval exceeded guest-cycle budget");
        }
        // A render task draws this frame while the next one is emulated,
        // unless it looks the same as the last one drawn (often more than
        // half the frames): that picture stays on screen.
        if option_env!("KAMENO_GBA_NO_RENDER").is_none() && machine.picture_changed() {
            // If both renderers are busy, wait for one, but not past the time
            // that a slow frame takes: the sound must not run out. Failing
            // that, this frame is not drawn. Video memory written meanwhile
            // reaches them with their next frames.
            let mut idle = idle_renderers.pop().or_else(|| RENDER_DONE.try_receive().ok());
            if idle.is_none() {
                let left = RENDERER_WAIT_US.saturating_sub(platform::now_us().wrapping_sub(start));
                idle = with_timeout(Duration::from_micros(left), RENDER_DONE.receive()).await.ok();
            }
            if let Some((id, mut job)) = idle {
                let handoff_start = platform::now_us();
                machine.hand_off_frame(&mut job);
                handoff_us += platform::now_us().wrapping_sub(handoff_start);
                // Its task waits for it: this never fails.
                let _ = RENDER_JOB[id].try_send((frame, job));
            } else {
                waits.0 += 1;
            }
        }
        let now = platform::now_us();
        let frame_time_us = now.wrapping_sub(start) as u32;
        worst = worst.max(frame_time_us);
        #[cfg(feature = "bench")]
        if frame_time_us > 16_700 {
            OVER_BUDGET.fetch_add(1, Ordering::Relaxed);
        }
        // The slowest frame's work, to see what made it slow.
        let work_now = machine.work();
        #[cfg(all(feature = "gba-jit", target_arch = "riscv32"))]
        let translated_now = machine.jit_stats().map_or((0, 0), |s| (s.blocks, s.translate_us));
        #[cfg(not(all(feature = "gba-jit", target_arch = "riscv32")))]
        let translated_now = (0u32, 0u32);
        if emulated as u32 > stats.2 {
            slowest = Some((
                emulated as u32,
                work_now.interpreted.wrapping_sub(work_before.interpreted),
                work_now.dma_units.wrapping_sub(work_before.dma_units),
                work_now.bios_calls.wrapping_sub(work_before.bios_calls),
                work_now.bios_accesses.wrapping_sub(work_before.bios_accesses),
                work_now.last_bios_call,
                translated_now.0.wrapping_sub(translated_before.0),
                translated_now.1.wrapping_sub(translated_before.1),
            ));
        }
        stats = (stats.0 + 1, stats.1 + emulated, stats.2.max(emulated as u32));
        if stats.0 == 300 {
            {
                use core::sync::atomic::Ordering::Relaxed;
                let gaps = crate::chime::UNDERRUNS.swap(0, Relaxed);
                let gap_us = crate::chime::UNDERRUN_US.swap(0, Relaxed);
                let now = platform::now_us();
                info!(
                    "gba audio: {} gaps, {} ms silent; frame period {} us, handoff {} us",
                    gaps,
                    gap_us / 1000,
                    now.wrapping_sub(loop_start) / 300,
                    handoff_us / 300
                );
                loop_start = now;
                handoff_us = 0;
            }
            info!(
                "gba: 300 frames, emulation avg {} us, worst {} us, {} cycles {} instructions; {} not drawn; audio wait {} us",
                stats.1 / 300,
                stats.2,
                work.0 / 300,
                work.1 / 300,
                waits.0,
                waits.1 / 300
            );
            waits = (0, 0);
            work = (0, 0);
            #[cfg(all(feature = "gba-jit", target_arch = "riscv32"))]
            if let Some(next) = machine.jit_stats() {
                info!(
                    "gba jit: translating {} us/frame, worst frame {} us, {} blocks/frame, installing {} us/frame, {} from the worker",
                    next.translate_us.wrapping_sub(jit_stats.translate_us) / 300,
                    next.translate_frame_max_us,
                    next.blocks.wrapping_sub(jit_stats.blocks) / 300,
                    next.install_us.wrapping_sub(jit_stats.install_us) / 300,
                    next.background.wrapping_sub(jit_stats.background),
                );
                machine.reset_jit_translate_peak();
                info!(
                    "gba jit: {} blocks ({} guest insns, {} KiB), {} entries/frame, exits {:?}, {} flushes, {} invalidated, paused {}",
                    next.blocks,
                    next.guest_insns,
                    next.bytes / 1024,
                    next.entries.wrapping_sub(jit_stats.entries) / 300,
                    core::array::from_fn::<u32, 6, _>(|i| next.exits[i].wrapping_sub(jit_stats.exits[i]) / 300),
                    next.flushes,
                    next.invalidated,
                    machine.jit_paused(),
                );
                jit_stats = next;
            }
            if let Some((us, interpreted, dma, calls, accesses, last, blocks, translate_us)) = slowest.take() {
                info!(
                    "gba slowest frame: {} us; {} interpreted, {} DMA units, {} BIOS calls ({} accesses, last {:#04x}), {} blocks translated in {} us",
                    us, interpreted, dma, calls, accesses, last, blocks, translate_us
                );
            }
            EMULATION_US_AVG.store((stats.1 / 300) as u32, Ordering::Relaxed);
            EMULATION_US_MAX.store(stats.2, Ordering::Relaxed);
            stats = (0, 0, 0);
        }
        FRAMES.fetch_add(1, Ordering::Relaxed);
        if now.wrapping_sub(window) >= 1_000_000 {
            FRAME_US_MAX.store(worst, Ordering::Relaxed);
            worst = 0;
            window = now;
        }

        since_save += 1;
        if since_save >= SAVE_INTERVAL_FRAMES {
            if let Some(name) = &save {
                saver.poll(&mut machine, name, &mut clock).await;
            }
            since_save = 0;
        }

        // Known code gets translated in what is left of the frame.
        #[cfg(feature = "gba-jit")]
        machine.jit_prefill(|| platform::now_us().wrapping_sub(start) + PREFILL_RESERVE_US < FRAME_PERIOD_US);
        let count = machine.copy_audio(&mut pcm);
        let audio_start = platform::now_us();
        if output.play_frame(&mut pcm[..count], start, FRAME_PERIOD_US).await.is_err() {
            warn!("gba: audio write failed");
        }
        waits.1 += platform::now_us().wrapping_sub(audio_start);
        if benchmark_limit == Some(frame.wrapping_add(1)) {
            info!("gba: benchmark finished after {} frames", frame.wrapping_add(1));
            output.pause();
            crate::games::SHOW_LIBRARY.store(true, Ordering::Release);
            break;
        }
    }
    if let Some(name) = &save {
        saver.finish(&mut machine, name, &mut clock).await;
    }
    // Let the frames in flight finish before the renderers are dropped.
    for _ in idle_renderers.len()..RENDERERS {
        drop(RENDER_DONE.receive().await);
    }
    RUNNING.store(false, Ordering::Release);
    Ok(())
}
