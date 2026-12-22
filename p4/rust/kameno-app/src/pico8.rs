/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! PICO-8 carts on the P4, with Supren's `kameno-pico8` player.
//!
//! Each frame runs on the deep-stack lane (a large PSRAM stack) rather
//! than an executor worker: natives that call back into the cart
//! (`foreach`, metamethods) nest the interpreter on the Rust stack. The 128x128 screen is converted
//! to RGB565 into one of three pictures that the display scales to 600x600.

use alloc::boxed::Box;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use log::{info, warn};
use platform::gfx::PsramBuf;
use platform::offload;
use kameno_pico8::audio::SAMPLE_RATE;
use kameno_pico8::machine::WIDTH;
use kameno_pico8::{Cart, Player};

use crate::chime::EmulatorAudio;
use crate::files::SaveName;

pub static RUNNING: AtomicBool = AtomicBool::new(false);
pub static FRAMES: AtomicU32 = AtomicU32::new(0);
pub static FRAME_US_MAX: AtomicU32 = AtomicU32::new(0);
/// Frames over the 33.3 ms budget (bench build only).
#[cfg(feature = "bench")]
pub static OVER_BUDGET: AtomicU32 = AtomicU32::new(0);
/// Average time of a frame over the last 300 (interpreter, picture, sound).
pub static FRAME_US_AVG: AtomicU32 = AtomicU32::new(0);
/// PICO screen snapshots that could not acquire a reusable RGB565 picture.
pub static PICTURE_SLOT_DROPS: AtomicU32 = AtomicU32::new(0);
/// PICO screen snapshots successfully converted into RGB565 pictures.
pub static PICTURES_PUBLISHED: AtomicU32 = AtomicU32::new(0);
pub static PICTURES: crate::pictures::Pictures =
    crate::pictures::Pictures::new_retaining_pending();

/// Each PICO-8 pixel becomes a ZOOM x ZOOM block of the picture, drawn
/// here: the PPA filters when it scales, which blurs pixel art.
const ZOOM: usize = 4;
/// The picture's side: 512 px.
pub const SIDE: u32 = (WIDTH * ZOOM) as u32;
/// The PPA scales the zoomed picture the rest of the way, as close to the
/// panel height (600 px) as its 1/16 steps allow: 18/16, 576 px (19/16
/// overhangs, and the PPA then refuses it: the CPU scaled every frame).
/// Filtering a picture already zoomed 4x only softens the edges between
/// its pixels ("sharp bilinear").
pub const SCALE: f32 = 18.0 / 16.0;
/// The picture on the panel: 576 px square.
pub const PICTURE: u32 = SIDE * 18 / 16;
/// Development: play the cart with a scripted player, for timing in play.
const AUTOPLAY: bool = option_env!("KAMENO_PICO8_AUTOPLAY").is_some();
/// Development: Lua run in the cart at frame 300 of autoplay (for example
/// `load_room(3,0)` to time Celeste's fourth stage).
const AUTOPLAY_EXEC: Option<&str> = option_env!("KAMENO_PICO8_EXEC");
const AUTOPLAY_LIMIT: Option<&str> = option_env!("KAMENO_PICO8_AUTOPLAY_FRAMES");
/// Write the saved numbers at most this often (frames).
const SAVE_INTERVAL_FRAMES: u32 = 60;
/// Leave room for scheduling jitter even when a GC cost estimate fits.
const GC_FRAME_RESERVE_US: u64 = 2_000;
/// Padding added to twice the projected collection cost.
const GC_ESTIMATE_PADDING_US: u64 = 500;
/// Mono samples per frame at 30 fps, the most a frame needs.
const MAX_FRAME_SAMPLES: usize = (SAMPLE_RATE / 30) as usize;

#[derive(Debug)]
pub enum StartError {
    NoMemory,
    BadCart(kameno_pico8::CartError),
}

/// The player, moved to the deep-stack lane for each frame. Its values
/// share reference counts that are not atomic, which is sound here: the
/// whole player moves between threads, and only one thread holds it at a
/// time (the emulator task waits while the lane runs it).
struct Exclusive<T>(T);

// SAFETY: see the type's notes; nothing in it is shared with another thread.
unsafe impl<T> Send for Exclusive<T> {}

/// PICO-8 button bits (left, right, up, down, O, X) from GBA-order bits
/// (A, B, Select, Start, Right, Left, Up, Down, R, L), which both the
/// controller and the touch controls produce. A is O (jump), B is X.
const BUTTON_MAP: [(u16, u8); 6] = [(5, 0), (4, 1), (6, 2), (7, 3), (0, 4), (1, 5)];

fn buttons(gba: u16) -> u8 {
    BUTTON_MAP.iter().fold(0, |bits, &(from, to)| {
        bits | (u8::from(gba >> from & 1 != 0) << to)
    })
}

pub fn benchmark_buttons(frame: u32) -> u16 {
    let held = kameno_pico8::autoplay::buttons(frame);
    BUTTON_MAP.iter().fold(0, |bits, &(from, to)| {
        bits | (u16::from(held >> to & 1 != 0) << from)
    })
}

/// Parse a cart and run its top level. Never inlined: its stack frame (the
/// PNG decoder's) would become part of the emulator task's, for every system.
#[inline(never)]
fn load(rom: &[u8]) -> Result<Result<Box<Player>, alloc::string::String>, kameno_pico8::CartError> {
    Ok(Player::new(Cart::load(rom)?).map(Box::new))
}

/// Start a cart and run it until another game replaces it.
pub async fn run(
    rom: PsramBuf,
    output: &mut EmulatorAudio,
    show: bool,
    save: Option<SaveName>,
) -> Result<(), StartError> {
    if !PICTURES.allocate(SIDE, SIDE) {
        return Err(StartError::NoMemory);
    }
    // Parsing the cart and running its top level recurse like a frame does,
    // and the cart is large: both happen on the deep-stack lane.
    let started = offload::run_on(&offload::DEEP, move || {
        let started = load(rom.as_slice());
        drop(rom);
        Exclusive(started)
    })
    .await;
    let started = started.0.map_err(StartError::BadCart)?;
    let mut player = match started {
        Ok(player) => player,
        Err(message) => {
            warn!("pico8: cart did not start: {}", message.as_str());
            // SAFETY: this is the emulator task; no cart runs.
            show_error(message, unsafe { Screen::new() }).await;
            RUNNING.store(true, Ordering::Release);
            if show {
                crate::games::SHOW_UPLOADED_GAME.store(true, Ordering::Release);
            }
            while crate::games::wait_for_game(output).await {
                embassy_time::Timer::after_millis(100).await;
            }
            RUNNING.store(false, Ordering::Release);
            return Ok(());
        }
    };
    if let Some(name) = &save {
        let mut bytes = [0u8; 256];
        if crate::files::load_save(name, &mut bytes).await {
            player.vm.machine.cart_data_bytes().copy_from_slice(&bytes);
            info!("pico8: loaded {}", name.as_str());
        }
    }
    if output.set_rate(SAMPLE_RATE).is_err() {
        warn!("pico8: could not configure the audio rate");
    }
    // Calibrate outside the frame loop, then defer ordinary collections until
    // a frame boundary. Later budgets project high-water measured cost per
    // arena slot to the current heap size.
    let gc_calibration_start = platform::now_us();
    player.vm.collect_garbage();
    let gc_calibration_us = platform::now_us().wrapping_sub(gc_calibration_start);
    let gc_calibration_slots = player
        .vm
        .heap
        .slots()
        .into_iter()
        .map(|slots| slots as u64)
        .sum::<u64>()
        .max(1);
    let mut gc_cost_per_slot_ns = gc_calibration_us
        .saturating_mul(1_000)
        .checked_div(gc_calibration_slots)
        .unwrap_or(0);
    player.vm.set_gc_deferred(true);
    info!(
        "pico8: GC calibration {} us across {} heap slots",
        gc_calibration_us, gc_calibration_slots
    );
    info!("pico8: running at {} fps", player.fps());
    PICTURE_SLOT_DROPS.store(0, Ordering::Relaxed);
    PICTURES_PUBLISHED.store(0, Ordering::Relaxed);
    RUNNING.store(true, Ordering::Release);
    if show {
        crate::games::SHOW_UPLOADED_GAME.store(true, Ordering::Release);
    }

    // On the heap: this future lives in the emulator task's static pool.
    let mut pcm = alloc::vec![0i16; 2 * MAX_FRAME_SAMPLES];
    let mut mono = alloc::vec![0i16; MAX_FRAME_SAMPLES];
    let mut since_save = 0;
    let mut frame = 0u32;
    let autoplay_limit = AUTOPLAY_LIMIT.and_then(|limit| limit.parse::<u32>().ok());
    let mut cart_time = (0u64, 0u32);
    let mut collections = player.vm.heap.collections;
    // SAFETY: this is the emulator task, and the last cart's screen task was
    // waited for.
    let mut idle_screen = Some(unsafe { Screen::new() });
    let mut stats = (0u32, 0u64, 0u32);
    let mut skipped_screens = 0u32;
    let mut total_skipped_screens = 0u32;
    let mut last_slot_drops = 0u32;
    let mut last_pictures_published = 0u32;
    let mut window = (platform::now_us(), 0u32);
    loop {
        if !crate::games::game_visible()
            && let Some(name) = &save
        {
            store_cart_data(&mut player, name).await;
        }
        if !crate::games::wait_for_game(output).await {
            break;
        }
        let fps = player.fps();
        let frame_us = 1_000_000 / u64::from(fps);
        let samples = (SAMPLE_RATE / fps) as usize;
        let start = platform::now_us();
        let mut held = buttons(
            crate::gba::BUTTONS.load(Ordering::Relaxed)
                | crate::game_controls::pressed_with_shoulders(),
        );
        if AUTOPLAY {
            held |= kameno_pico8::autoplay::buttons(frame);
        }
        frame += 1;
        let moved = Exclusive(player);
        let exec = AUTOPLAY_EXEC.filter(|_| AUTOPLAY && frame == 300);
        let (moved, result) = offload::run_on(&offload::DEEP, move || {
            let mut moved = moved;
            if let Some(code) = exec
                && let Ok(chunk) = kameno_pico8::parser::parse(code.as_bytes())
            {
                let (cycles, retired) = counters();
                let result = moved.0.vm.run_main(chunk);
                let (cycles_after, retired_after) = counters();
                info!(
                    "pico8: exec took {} cycles, {} instructions",
                    cycles_after.wrapping_sub(cycles),
                    retired_after.wrapping_sub(retired)
                );
                if let Err(error) = result {
                    return (moved, Exclusive(Err(error.message)));
                }
            }
            let before = counters();
            let result = moved.0.frame(held);
            let after = counters();
            CART_WORK.0.fetch_add(after.0.wrapping_sub(before.0) / 300, Ordering::Relaxed);
            CART_WORK.1.fetch_add(after.1.wrapping_sub(before.1) / 300, Ordering::Relaxed);
            (moved, Exclusive(result))
        })
        .await;
        player = moved.0;
        if let Err(message) = result.0 {
            warn!("pico8: {}", message.as_str());
            let screen = match idle_screen.take() {
                Some(screen) => screen,
                None => SCREEN_DONE.wait().await,
            };
            idle_screen = Some(show_error(message, screen).await);
            while crate::games::wait_for_game(output).await {
                embassy_time::Timer::after_millis(100).await;
            }
            break;
        }
        let interpreted = platform::now_us().wrapping_sub(start) as u32;
        if interpreted > 30_000 {
            let collected = player.vm.heap.collections != collections;
            info!(
                "pico8: slow frame {}: cart {} us{}",
                frame,
                interpreted,
                if collected { ", collected garbage" } else { "" }
            );
        }
        collections = player.vm.heap.collections;
        // The screen task zooms this frame while the next one runs; if it is
        // still busy, this frame is not shown.
        if let Some(mut screen) = idle_screen.take().or_else(|| SCREEN_DONE.try_take()) {
            screen.capture(&player.vm.machine);
            SCREEN_JOB.signal(screen);
        } else {
            skipped_screens += 1;
            total_skipped_screens += 1;
        }
        let mono = &mut mono[..samples];
        player.vm.machine.render_audio(mono);
        for (pair, &sample) in pcm.as_chunks_mut::<2>().0.iter_mut().zip(mono.iter()) {
            *pair = [sample, sample];
        }
        let mut elapsed = platform::now_us().wrapping_sub(start) as u32;
        if player.vm.gc_pending() {
            let remaining = frame_us.saturating_sub(u64::from(elapsed));
            let slots = player
                .vm
                .heap
                .slots()
                .into_iter()
                .map(|slots| slots as u64)
                .sum::<u64>()
                .max(1);
            let projected_gc_ns = gc_cost_per_slot_ns.saturating_mul(slots);
            let gc_estimate_us = projected_gc_ns.saturating_mul(2).saturating_add(999) / 1_000
                + GC_ESTIMATE_PADDING_US;
            // Begin only with room for twice the projected last cost, plus
            // a fixed 2 ms for deadline jitter and frame handoff work.
            let required = gc_estimate_us.saturating_add(GC_FRAME_RESERVE_US);
            if remaining >= required {
                let gc_start = platform::now_us();
                if player.vm.collect_pending_garbage() {
                    let gc_elapsed = platform::now_us().wrapping_sub(gc_start);
                    gc_cost_per_slot_ns = gc_cost_per_slot_ns.max(
                        gc_elapsed
                            .saturating_mul(1_000)
                            .checked_div(slots)
                            .unwrap_or(0),
                    );
                    info!(
                        "pico8: frame-boundary GC {} us (budget {} us, heap {} slots)",
                        gc_elapsed, required, slots
                    );
                    elapsed = platform::now_us().wrapping_sub(start) as u32;
                }
            }
        }
        #[cfg(feature = "bench")]
        if elapsed > 33_300 {
            OVER_BUDGET.fetch_add(1, Ordering::Relaxed);
        }
        stats = (
            stats.0 + 1,
            stats.1 + u64::from(elapsed),
            stats.2.max(elapsed),
        );
        cart_time = (
            cart_time.0 + u64::from(interpreted),
            cart_time.1.max(interpreted),
        );
        if stats.0 == 300 {
            let slot_drops = PICTURE_SLOT_DROPS.load(Ordering::Relaxed);
            let pictures_published = PICTURES_PUBLISHED.load(Ordering::Relaxed);
            info!(
                "pico8: 300 frames, avg {} us (cart {} us, {} cycles {} instructions, worst {} us), worst {} us; {} missed screen handoffs, {} picture-slot drops, {} pictures published",
                stats.1 / 300,
                cart_time.0 / 300,
                CART_WORK.0.swap(0, Ordering::Relaxed),
                CART_WORK.1.swap(0, Ordering::Relaxed),
                cart_time.1,
                stats.2,
                skipped_screens,
                slot_drops.wrapping_sub(last_slot_drops),
                pictures_published.wrapping_sub(last_pictures_published),
            );
            last_slot_drops = slot_drops;
            last_pictures_published = pictures_published;
            cart_time = (0, 0);
            FRAME_US_AVG.store((stats.1 / 300) as u32, Ordering::Relaxed);
            stats = (0, 0, 0);
            skipped_screens = 0;
        }
        window.1 = window.1.max(elapsed);
        if start.wrapping_sub(window.0) >= 1_000_000 {
            FRAME_US_MAX.store(window.1, Ordering::Relaxed);
            window = (start, 0);
        }
        FRAMES.fetch_add(1, Ordering::Relaxed);

        since_save += 1;
        if since_save >= SAVE_INTERVAL_FRAMES {
            if let Some(name) = &save {
                store_cart_data(&mut player, name).await;
            }
            since_save = 0;
        }

        if output
            .play_frame(&mut pcm[..2 * samples], start, frame_us)
            .await
            .is_err()
        {
            warn!("pico8: audio write failed");
        }
        // A late frame never waits on audio: let pinned tasks run.
        embassy_futures::yield_now().await;
        if AUTOPLAY && autoplay_limit == Some(frame) {
            info!("pico8: autoplay finished after {frame} frames");
            output.pause();
            crate::games::SHOW_LIBRARY.store(true, Ordering::Release);
            break;
        }
    }
    if let Some(name) = &save {
        store_cart_data(&mut player, name).await;
    }
    // The interpreter's values are dropped on the lane that used them last.
    if idle_screen.is_none() {
        drop(SCREEN_DONE.wait().await);
    }
    info!(
        "pico8: frame accounting after {} frames: {} missed screen handoffs, {} picture-slot drops, {} pictures published, queue peak {}",
        frame,
        total_skipped_screens,
        PICTURE_SLOT_DROPS.load(Ordering::Relaxed),
        PICTURES_PUBLISHED.load(Ordering::Relaxed),
        PICTURES.pending_peak(),
    );
    let held = Exclusive(player);
    offload::run_on(&offload::DEEP, move || drop(held)).await;
    RUNNING.store(false, Ordering::Release);
    Ok(())
}

/// What the screen task needs to draw a frame: the pixels and the colors.
pub struct Screen {
    rows: [[u8; 64]; WIDTH],
    colors: [u16; 16],
    /// Internal RAM to zoom rows in.
    zoomed: &'static mut ZoomedRows,
}

/// Rows of the picture, each pixel ZOOM wide.
type ZoomedRows = [[u32; SIDE as usize / 2]; ZOOMED_ROWS];
const ZOOMED_ROWS: usize = 16;

impl Screen {
    /// # Safety
    /// The caller is the emulator task, and the last `Screen` is gone.
    unsafe fn new() -> Box<Self> {
        // SAFETY: PICO-8 has no other use for the region, and numbers may
        // hold any bits once written.
        let zoomed = unsafe {
            let zoomed = crate::session::slot::<ZoomedRows>();
            zoomed.write_bytes(0, 1);
            (*zoomed).assume_init_mut()
        };
        Box::new(Screen {
            rows: [[0; 64]; WIDTH],
            colors: [0; 16],
            zoomed,
        })
    }

    fn capture(&mut self, machine: &kameno_pico8::Machine) {
        self.rows
            .as_flattened_mut()
            .copy_from_slice(machine.screen_rows().as_flattened());
        self.colors = machine.colors_rgb565();
    }
}

/// Frames travel to the screen task, which zooms them on whichever core
/// the cart is not using, and come back for the next one.
static SCREEN_JOB: Signal<CriticalSectionRawMutex, Box<Screen>> = Signal::new();
static SCREEN_DONE: Signal<CriticalSectionRawMutex, Box<Screen>> = Signal::new();

pub fn spawn_screen_task(spawner: embassy_executor::Spawner) {
    crate::task_stats::spawn(spawner, "pico8_screen", screen_task().unwrap());
}

#[embassy_executor::task]
async fn screen_task() {
    // SAFETY: the job owns its data and the task holds no core-local driver.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    loop {
        let mut screen = SCREEN_JOB.wait().await;
        draw_screen(&mut screen).await;
        SCREEN_DONE.signal(screen);
    }
}

/// Draw the screen into a free picture, each pixel a ZOOM x ZOOM block. The
/// picture is larger than the caches the running cart shares with this core,
/// so the DMA writes it, from a few zoomed rows at a time.
async fn draw_screen(screen: &mut Screen) {
    const WORDS_PER_PIXEL: usize = ZOOM / 2;
    let Some(mut drawing) = PICTURES.take_free() else {
        PICTURE_SLOT_DROPS.fetch_add(1, Ordering::Relaxed);
        return;
    };
    let Ok(mut dma) = platform::dma::DmaCopier::new() else { return };
    let colors = screen.colors.map(|c| u32::from(c) * 0x0001_0001);
    let bands = drawing
        .image
        .pixel_pairs_mut()
        .chunks_exact_mut(size_of::<ZoomedRows>() / 4 * ZOOM);
    for (band, rows) in bands.zip(screen.rows.chunks_exact(ZOOMED_ROWS)) {
        for (out, row) in screen.zoomed.iter_mut().zip(rows) {
            for (words, &pair) in out
                .as_chunks_mut::<{ 2 * WORDS_PER_PIXEL }>()
                .0
                .iter_mut()
                .zip(row)
            {
                let (left, right) = (
                    colors[usize::from(pair & 15)],
                    colors[usize::from(pair >> 4)],
                );
                *words = [left, left, right, right];
            }
        }
        // SAFETY: `band` is ZOOM times the zoomed rows; both are borrowed
        // until the copy is done, and this task never drops the future.
        unsafe {
            dma.repeat_rows(
                band.as_mut_ptr().cast(),
                screen.zoomed.as_ptr().cast(),
                size_of::<ZoomedRows>(),
                SIDE as usize * 2,
                ZOOM,
            )
        }
        .await;
    }
    PICTURES.publish(drawing);
    PICTURES_PUBLISHED.fetch_add(1, Ordering::Relaxed);
}

/// Cycles and instructions of the cart's frames, averaged over 300.
static CART_WORK: (AtomicU32, AtomicU32) = (AtomicU32::new(0), AtomicU32::new(0));

/// Cycle and retired-instruction counters of this core (development).
fn counters() -> (u32, u32) {
    let (cycles, retired): (u32, u32);
    // SAFETY: reads machine-mode performance counters.
    unsafe {
        core::arch::asm!("csrr {0}, mcycle", "csrr {1}, minstret", out(reg) cycles, out(reg) retired);
    }
    (cycles, retired)
}

/// Persist the cart's 64 saved numbers if it changed them.
async fn store_cart_data(player: &mut Player, name: &SaveName) {
    let machine = &mut player.vm.machine;
    if machine.cart_data_dirty && crate::files::store_save(name, machine.cart_data_bytes()).await {
        machine.cart_data_dirty = false;
        info!("pico8: saved {}", name.as_str());
    }
}

/// Show an error the way PICO-8 does: text on a blank screen. The machine
/// is large, so it is drawn on the deep-stack lane.
async fn show_error(message: alloc::string::String, mut screen: Box<Screen>) -> Box<Screen> {
    let mut screen = offload::run_on(&offload::DEEP, move || {
        let mut machine = kameno_pico8::Machine::new(&Cart::empty());
        machine.cls(0);
        for (row, line) in message.as_bytes().chunks(31).enumerate() {
            machine.print(line, 2, 2 + 6 * row as i32, 8);
        }
        screen.capture(&machine);
        screen
    })
    .await;
    draw_screen(&mut screen).await;
    FRAMES.fetch_add(1, Ordering::Relaxed);
    screen
}
