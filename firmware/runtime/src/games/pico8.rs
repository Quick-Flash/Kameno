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
use alloc::format;
use alloc::string::String;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use log::{info, warn};
use platform::gfx::PsramBuf;
use platform::offload;
use kameno_pico8::audio::SAMPLE_RATE;
use kameno_pico8::machine::WIDTH;
use kameno_pico8::{Cart, Handover, Player};

use crate::chime::EmulatorAudio;
use crate::storage::files::SaveName;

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
pub static PICTURES: crate::media::pictures::Pictures =
    crate::media::pictures::Pictures::new_retaining_pending();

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
/// Time left at the end of a frame that is not for collecting garbage: one
/// step of marking (large tables) can take that long.
const GC_FRAME_RESERVE_US: u64 = 1000;
/// A collection is expected to take at least this long after marking.
const COLLECT_US: u64 = 2000;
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
/// `last` is what the cart that loads this one leaves to it.
#[inline(never)]
fn load(rom: &[u8], last: Option<Handover>) -> Result<Result<Box<Player>, String>, kameno_pico8::CartError> {
    let cart = Cart::load(rom)?;
    Ok(start(cart, last).map(|mut player| {
        // Garbage is collected between frames, unless there is a lot.
        player.vm.collect_garbage();
        player.vm.set_gc_deferred(true);
        Box::new(player)
    }))
}

#[inline(never)]
fn start(cart: Cart, last: Option<Handover>) -> Result<Player, String> {
    // One chunk holds the code of the largest cart; the games before left
    // room, or the cart runs without.
    #[cfg(all(feature = "gba-jit", target_arch = "riscv32"))]
    if let Some(code) = crate::games::jit_code::PsramCode::new(crate::games::jit_code::CHUNK, 4 << 20) {
        return Player::with_jit(cart, last, Box::new(code));
    }
    Player::after(cart, last)
}

/// Read the cart that the game `game` loads. A game's other carts are in
/// `/ROMS/<its name>/`, or in `/ROMS` where the app sends them; it may also go
/// back to its first one.
async fn read_cart(next: &Handover, game: Option<&SaveName>) -> Result<PsramBuf, String> {
    let game = game.map_or("", SaveName::as_str).trim_end_matches(".sav").trim_end_matches(".p8");
    let [png, text] = if next.name.is_empty() { [format!("{game}.p8.png"), format!("{game}.p8")] } else { next.files() };
    for file in [format!("ROMS/{game}/{png}"), format!("ROMS/{game}/{text}"), format!("ROMS/{png}"), format!("ROMS/{text}")] {
        if let Some(rom) = read_file(&file).await {
            info!("pico8: going on with {}", file.as_str());
            return Ok(rom);
        }
    }
    Err(format!("this game needs another cart on the card: /ROMS/{png}"))
}

async fn read_file(name: &str) -> Option<PsramBuf> {
    let mut path = crate::storage::files::Path { bytes: [0; kameno_protocol::file_ops::FILE_PATH_MAX_LEN], len: name.len() };
    path.bytes.get_mut(..name.len())?.copy_from_slice(name.as_bytes());
    let (size, _) = crate::storage::files::read_part(&path, 0, &mut []).await.ok()?;
    if size > crate::storage::files::GameSystem::Pico8.rom_limit() {
        return None;
    }
    let mut rom = PsramBuf::new(size as usize)?;
    let (_, len) = crate::storage::files::read_part(&path, 0, rom.as_mut_slice()).await.ok()?;
    (len == size as usize).then_some(rom)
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
    let mut saver = Saver { image: Box::new([0; 256]), pending: false, failed: false };
    if let Some(name) = &save {
        if crate::storage::files::load_save(name, &mut saver.image[..]).await {
            info!("pico8: loaded {}", name.as_str());
        } else {
            saver.image.fill(0);
        }
    }
    // Parsing the cart and running its top level recurse like a frame does,
    // and the cart is large: both happen on the deep-stack lane.
    let handover = Handover::saved(&saver.image);
    let started = offload::run_on(&offload::DEEP, move || {
        let started = load(rom.as_slice(), Some(handover));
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
            unsafe { clear_zoomed() };
            show_error(message, Screen::new()).await;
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
    if output.set_rate(SAMPLE_RATE).is_err() {
        warn!("pico8: could not configure the audio rate");
    }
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
    // The longest that a collection took, after marking.
    let mut collect_us = COLLECT_US;
    // SAFETY: this is the emulator task, and the last cart's screens were
    // waited for.
    unsafe { clear_zoomed() };
    for _ in 0..SCREENS {
        SCREEN_IDLE.send(Screen::new()).await;
    }
    let mut stats = (0u32, 0u64, 0u32);
    let mut skipped_screens = 0u32;
    let mut total_skipped_screens = 0u32;
    let mut last_slot_drops = 0u32;
    let mut last_pictures_published = 0u32;
    let mut window = (platform::now_us(), 0u32);
    // The player, unless the cart after it did not start.
    let ended = loop {
        if !crate::games::game_visible()
            && let Some(name) = &save
        {
            saver.finish(&mut player.vm.machine, name).await;
        }
        if !crate::games::wait_for_game(output).await {
            break Some(player);
        }
        let fps = player.fps();
        let frame_us = 1_000_000 / u64::from(fps);
        let samples = (SAMPLE_RATE / fps) as usize;
        let start = platform::now_us();
        let mut held = buttons(
            crate::games::gba::BUTTONS.load(Ordering::Relaxed)
                | crate::games::controls::held(),
        );
        if AUTOPLAY {
            held |= kameno_pico8::autoplay::buttons(frame);
        }
        player.vm.machine.set_buttons(1, buttons(crate::games::controller::SECOND.load(Ordering::Relaxed)));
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
            stay_on_error(message, output).await;
            break Some(player);
        }
        if player.asks_for_cart() {
            output.pause();
            if let Some(name) = &save {
                saver.finish(&mut player.vm.machine, name).await;
            }
            match Box::pin(go_on(player, save.as_ref())).await {
                Ok(next) => player = next,
                Err(message) => {
                    stay_on_error(message, output).await;
                    break None;
                }
            }
            collections = player.vm.heap.collections;
            continue;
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
        // The screen task zooms this frame while the next one runs. Frames
        // that catch up after a slow one come faster than it draws: one can
        // wait, and with one waiting already this frame is not shown.
        if let Ok(mut screen) = SCREEN_IDLE.try_receive() {
            screen.capture(&player.vm.machine);
            SCREEN_JOB.send(screen).await;
        } else {
            skipped_screens += 1;
            total_skipped_screens += 1;
        }
        let mono = &mut mono[..samples];
        player.vm.machine.render_audio(mono);
        for (pair, &sample) in pcm.as_chunks_mut::<2>().0.iter_mut().zip(mono.iter()) {
            *pair = [sample, sample];
        }
        // Marking takes longest: do it in the time that frames leave.
        let mut marked = player.vm.prepare_collection();
        while !marked && platform::now_us().wrapping_sub(start) + GC_FRAME_RESERVE_US < frame_us {
            marked = player.vm.prepare_collection();
        }
        // The rest waits for a frame with time for it, unless there is so
        // much garbage that the cart's next allocation collects it.
        let before = platform::now_us();
        if marked && before.wrapping_sub(start) + collect_us < frame_us && player.vm.collect_pending_garbage() {
            collect_us = collect_us.max(platform::now_us().wrapping_sub(before));
        }
        let elapsed = platform::now_us().wrapping_sub(start) as u32;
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
                saver.poll(&mut player.vm.machine, name).await;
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
            break Some(player);
        }
    };
    let mut player = ended;
    if let (Some(name), Some(player)) = (&save, &mut player) {
        saver.finish(&mut player.vm.machine, name).await;
    }
    // The interpreter's values are dropped on the lane that used them last.
    for _ in 0..SCREENS {
        drop(SCREEN_IDLE.receive().await);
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
}

/// Rows of the picture, each pixel ZOOM wide.
type ZoomedRows = [[u32; SIDE as usize / 2]; ZOOMED_ROWS];
const ZOOMED_ROWS: usize = 16;

/// Make the session region [`ZoomedRows`], for [`draw_screen`].
///
/// # Safety
/// The caller is the emulator task, and no [`Screen`] is being drawn.
unsafe fn clear_zoomed() {
    // SAFETY: PICO-8 has no other use for the region.
    unsafe { crate::session::slot::<ZoomedRows>().write_bytes(0, 1) };
}

impl Screen {
    fn new() -> Box<Self> {
        Box::new(Screen {
            rows: [[0; 64]; WIDTH],
            colors: [0; 16],
        })
    }

    fn capture(&mut self, machine: &kameno_pico8::Machine) {
        machine.copy_screen(self.rows.as_flattened_mut());
        self.colors = machine.colors_rgb565();
    }
}

/// Frames travel to the screen task, which zooms them on whichever core
/// the cart is not using, and come back for the next one.
static SCREEN_JOB: Channel<CriticalSectionRawMutex, Box<Screen>, SCREENS> = Channel::new();
static SCREEN_IDLE: Channel<CriticalSectionRawMutex, Box<Screen>, SCREENS> = Channel::new();
const SCREENS: usize = 2;

pub fn spawn_screen_task(spawner: embassy_executor::Spawner) {
    crate::diagnostics::task_stats::spawn(spawner, "pico8_screen", screen_task().unwrap());
}

#[embassy_executor::task]
async fn screen_task() {
    // SAFETY: the job owns its data and the task holds no core-local driver.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    loop {
        let screen = SCREEN_JOB.receive().await;
        draw_screen(&screen).await;
        SCREEN_IDLE.send(screen).await;
    }
}

/// Draw the screen into a free picture, each pixel a ZOOM x ZOOM block. The
/// picture is larger than the caches the running cart shares with this core,
/// so the DMA writes it, from a few zoomed rows at a time.
async fn draw_screen(screen: &Screen) {
    const WORDS_PER_PIXEL: usize = ZOOM / 2;
    let Some(mut drawing) = PICTURES.take_free() else {
        PICTURE_SLOT_DROPS.fetch_add(1, Ordering::Relaxed);
        return;
    };
    let Ok(mut dma) = platform::dma::DmaCopier::new() else { return };
    // SAFETY: `clear_zoomed` was called, and one screen is drawn at a time: by
    // the screen task, or by `show_error` with every screen back.
    let zoomed = unsafe { (*crate::session::slot::<ZoomedRows>()).assume_init_mut() };
    let colors = screen.colors.map(|c| u32::from(c) * 0x0001_0001);
    let bands = drawing
        .image
        .pixel_pairs_mut()
        .chunks_exact_mut(size_of::<ZoomedRows>() / 4 * ZOOM);
    for (band, rows) in bands.zip(screen.rows.chunks_exact(ZOOMED_ROWS)) {
        for (out, row) in zoomed.iter_mut().zip(rows) {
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
                zoomed.as_ptr().cast(),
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

/// Writes the cart's 64 saved numbers when it changes them.
struct Saver {
    /// What the card has, or is writing.
    image: Box<[u8; 256]>,
    pending: bool,
    failed: bool,
}

impl Saver {
    fn written(&mut self, written: bool, name: &SaveName) {
        (self.pending, self.failed) = (false, !written);
        if written {
            info!("pico8: saved {}", name.as_str());
        } else {
            warn!("pico8: could not write {}", name.as_str());
        }
    }

    /// Whether the cart changed its numbers (with `dset` or in memory);
    /// `image` has them then.
    fn changed(&mut self, machine: &mut kameno_pico8::Machine) -> bool {
        if machine.cart_data_id.is_none() || (!self.failed && self.image[..] == *machine.cart_data_bytes()) {
            return false;
        }
        self.image.copy_from_slice(machine.cart_data_bytes());
        true
    }

    /// Advance the save in the background: the card may take longer than a
    /// frame has.
    async fn poll(&mut self, machine: &mut kameno_pico8::Machine, name: &SaveName) {
        if self.pending {
            let Some(written) = crate::storage::files::save_finished() else { return };
            self.written(written, name);
        }
        if self.changed(machine) {
            self.pending = crate::storage::files::store_save_start(name, &self.image[..]).await;
            self.failed = !self.pending;
        }
    }

    /// Leaving the cart: finish the write in the background, then write what
    /// is left and wait for it.
    async fn finish(&mut self, machine: &mut kameno_pico8::Machine, name: &SaveName) {
        while self.pending {
            embassy_time::Timer::after_millis(5).await;
            if let Some(written) = crate::storage::files::save_finished() {
                self.written(written, name);
            }
        }
        if self.changed(machine) {
            let written = crate::storage::files::store_save(name, &self.image[..]).await;
            self.written(written, name);
        }
    }
}

/// Start the cart that `player` asked for in its place.
async fn go_on(mut player: Box<Player>, game: Option<&SaveName>) -> Result<Box<Player>, String> {
    let next = player.take_handover();
    let rom = match &next {
        Some(next) => read_cart(next, game).await,
        None => Err(String::new()),
    };
    let moved = Exclusive((player, next, rom));
    offload::run_on(&offload::DEEP, move || {
        let Exclusive((player, next, rom)) = { moved };
        // Its memory is needed.
        drop(player);
        Exclusive(rom.and_then(|rom| load(rom.as_slice(), next).unwrap_or_else(|error| Err(format!("bad cart: {error:?}")))))
    })
    .await
    .0
}

/// Show an error until another game is asked for.
async fn stay_on_error(message: String, output: &mut EmulatorAudio) {
    warn!("pico8: {}", message.as_str());
    // With all of them here, none is being drawn.
    let mut screens = [const { None }; SCREENS];
    for screen in &mut screens {
        *screen = Some(SCREEN_IDLE.receive().await);
    }
    let mut message = Some(message);
    for mut screen in screens.into_iter().flatten() {
        if let Some(message) = message.take() {
            screen = show_error(message, screen).await;
        }
        SCREEN_IDLE.send(screen).await;
    }
    while crate::games::wait_for_game(output).await {
        embassy_time::Timer::after_millis(100).await;
    }
}

/// Show an error the way PICO-8 does: text on a blank screen. The machine
/// is large, so it is drawn on the deep-stack lane.
async fn show_error(message: String, mut screen: Box<Screen>) -> Box<Screen> {
    let screen = offload::run_on(&offload::DEEP, move || {
        let mut machine = kameno_pico8::Machine::new(&Cart::empty());
        machine.cls(0);
        for (row, line) in message.as_bytes().chunks(31).enumerate() {
            machine.print(line, 2, 2 + 6 * row as i32, 8);
        }
        screen.capture(&machine);
        screen
    })
    .await;
    draw_screen(&screen).await;
    FRAMES.fetch_add(1, Ordering::Relaxed);
    screen
}
