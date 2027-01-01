/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Starting games: loads a ROM from the card and hands it to the emulator
//! task, which plays music between games.

pub(crate) mod controller;
pub(crate) mod controls;
pub(crate) mod gameboy;
pub(crate) mod gba;
#[cfg(all(feature = "gba-jit", target_arch = "riscv32"))]
pub(crate) mod jit_code;
pub(crate) mod link;
pub(crate) mod nes;
pub(crate) mod pico8;
#[cfg(feature = "ps1")]
pub(crate) mod ps1;
pub(crate) mod snes;

use core::sync::atomic::{AtomicBool, Ordering};

use embassy_executor::Spawner;
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use log::{info, warn};

use crate::storage::card::FatFs;
#[cfg(not(feature = "gba-probe"))]
use crate::storage::files::Kind;
use crate::storage::files::{GameSystem, SaveName};

pub fn spawn(spawner: Spawner) {
    crate::diagnostics::task_stats::spawn(spawner, "emulator", emulator().unwrap());
    crate::games::nes::spawn_scanline_worker(spawner);
    crate::games::gba::spawn_renderer(spawner);
    crate::games::pico8::spawn_screen_task(spawner);
    crate::games::snes::spawn_painter(spawner);
}

/// Development builds can boot straight into a game (`KAMENO_BOOT_ROM`).
/// Otherwise games load when started: a hidden preloaded game would keep the
/// slideshow's memory, so no photo would ever show.
#[cfg(not(feature = "gba-probe"))]
pub async fn start_boot_rom(fs: &'static FatFs) {
    if option_env!("KAMENO_BOOT_ROM").is_some()
        && let Some((rom, system, save)) = load_first_rom(fs).await
    {
        let bios = load_bios(fs, system).await;
        ROM_REQUEST.signal(RomRequest { rom, system, show: true, save, bios });
    }
}

pub static SHOW_UPLOADED_GAME: AtomicBool = AtomicBool::new(false);
pub static SHOW_LIBRARY: AtomicBool = AtomicBool::new(false);
struct LoadedRom {
    bytes: platform::gfx::PsramBuf,
    tail: Option<kameno_gba::packed::Tail>,
}

struct RomRequest {
    rom: LoadedRom,
    system: GameSystem,
    bios: kameno_gba::Boot,
    show: bool,
    /// Where its battery save lives.
    save: Option<crate::storage::files::SaveName>,
}

/// Whether the game screen is in front (emulators save when it is not).
pub fn game_visible() -> bool {
    GAME_VISIBLE.load(Ordering::Acquire)
}

static ROM_REQUEST: embassy_sync::signal::Signal<CriticalSectionRawMutex, RomRequest> =
    embassy_sync::signal::Signal::new();

static GAME_VISIBLE: AtomicBool = AtomicBool::new(false);
/// Its menu is in front: it waits, and keeps the memory and the speaker.
static PAUSED: AtomicBool = AtomicBool::new(false);
/// The emulator task has a game, and it is asked to end it ([`stop`]).
static PLAYING: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
/// A game did not start: the library says so and takes taps again.
pub static START_FAILED: AtomicBool = AtomicBool::new(false);
static GAME_CHANGED: embassy_sync::signal::Signal<CriticalSectionRawMutex, ()> =
    embassy_sync::signal::Signal::new();

/// The game comes to the front or leaves it; `paused`: for its menu.
pub fn set_game_visible(visible: bool, paused: bool) {
    // Never neither on the way between the two: that is leaving the game.
    if paused {
        PAUSED.store(true, Ordering::Release);
    }
    GAME_VISIBLE.store(visible, Ordering::Release);
    PAUSED.store(paused, Ordering::Release);
    GAME_CHANGED.signal(());
}

/// End the running game, which saves first, and wait until its memory is
/// free: beside a small game there may be no room for a large ROM in one
/// piece. Not for the card's task, which does the saving.
pub async fn stop() {
    STOP.store(true, Ordering::Release);
    GAME_CHANGED.signal(());
    while PLAYING.load(Ordering::Acquire) || ROM_REQUEST.signaled() {
        embassy_time::Timer::after_millis(5).await;
    }
    STOP.store(false, Ordering::Release);
}

/// Whether [`wait_for_game`] has something to do: a game that waits for its
/// link partner goes on to there.
pub fn interrupted() -> bool {
    !GAME_VISIBLE.load(Ordering::Acquire) || ROM_REQUEST.signaled() || STOP.load(Ordering::Acquire)
}

pub async fn wait_for_game(audio: &mut crate::chime::EmulatorAudio) -> bool {
    let ending = || ROM_REQUEST.signaled() || STOP.load(Ordering::Acquire);
    // Called every frame: nothing to do while the game is on screen.
    if GAME_VISIBLE.load(Ordering::Acquire) && !ending() {
        return true;
    }
    while PAUSED.load(Ordering::Acquire) && !ending() {
        audio.pause();
        GAME_CHANGED.wait().await;
    }
    if GAME_VISIBLE.load(Ordering::Acquire) && !ending() {
        return true;
    }
    // One that just started is about to be shown: loading photos now would
    // slow its first frames.
    for _ in 0..50 {
        embassy_time::Timer::after_millis(5).await;
        if ending() {
            break;
        }
        if GAME_VISIBLE.load(Ordering::Acquire) {
            return true;
        }
    }
    // The game waits off screen: the slideshow may have its pictures back
    // (the game's own memory stays put), and music may play.
    log::info!("games: waiting off screen, {} KiB PSRAM free", platform::heap_stats().psram_free / 1024);
    crate::media::photo::resume();
    while !ending() {
        if GAME_VISIBLE.load(Ordering::Acquire) {
            crate::media::photo::release_for_game().await;
            return true;
        }
        audio.pause();
        embassy_futures::select::select(GAME_CHANGED.wait(), crate::media::music::play(audio)).await;
    }
    audio.pause();
    // A new game is asked for: loading it frees the pictures first.
    false
}

/// Act on an upload that is not a photo: start a ROM, or install firmware.
pub async fn start_uploaded_rom(fs: &'static FatFs, name: &[u8], len: u32, kind: crate::storage::files::Kind) {
    if kind == crate::storage::files::Kind::Radio {
        crate::update::radio_staged();
        return;
    }
    if kind == crate::storage::files::Kind::Firmware {
        crate::update::install_staged().await;
        return;
    }
    if matches!(kind, crate::storage::files::Kind::Music | crate::storage::files::Kind::Playlist) {
        crate::media::music::rescan();
        return;
    }
    if kind == crate::storage::files::Kind::Group {
        crate::storage::library::GROUPS_CHANGED.store(true, Ordering::Release);
        return;
    }
    if let Some(system) = kind.game() {
        set_file(name);
        start_rom(fs, name, SaveName::for_game(name, system), len, kind).await;
    }
}

/// Load `/ROMS/<open_name>` and hand it to the emulator, shown.
pub async fn start_rom(fs: &'static FatFs, open_name: &[u8], save: Option<crate::storage::files::SaveName>, len: u32, kind: crate::storage::files::Kind) {
    let Ok(name) = core::str::from_utf8(open_name) else { return };
    let Some(system) = kind.game() else { return };
    if let Some(rom) = load_rom(fs, name, len, system).await {
        let bios = load_bios(fs, system).await;
        ROM_REQUEST.signal(RomRequest { rom, system, show: true, save, bios });
        GAME_CHANGED.signal(());
    } else {
        warn!("rom: could not load /ROMS/{}", name);
        START_FAILED.store(true, Ordering::Release);
    }
}

/// Load the first supported ROM in /ROMS at boot.
#[cfg(not(feature = "gba-probe"))]
async fn load_first_rom(fs: &'static FatFs) -> Option<(LoadedRom, GameSystem, Option<SaveName>)> {
    let dir = fs.root_dir().open_dir("ROMS").await.ok()?;
    let mut iter = dir.iter();
    let mut found: Option<([u8; 12], usize, u32, GameSystem, Option<SaveName>)> = None;
    while let Some(Ok(entry)) = iter.next().await {
        let short = entry.short_file_name_as_bytes();
        // FAT aliases lose the `.p8` part of a PICO-8 PNG's extension.
        let mut long = [0u8; 64];
        let mut k = 0;
        for &u in entry.long_file_name_as_ucs2_units().unwrap_or(&[]) {
            let Some(slot) = long.get_mut(k) else { break };
            *slot = if u < 0x80 { u as u8 } else { b'?' };
            k += 1;
        }
        let name = if k > 0 { long.get(..k)? } else { short };
        if let Some(system) = Kind::of(name).and_then(Kind::game)
            && !entry.is_dir() && entry.len() <= u64::from(system.rom_limit())
            && match option_env!("KAMENO_BOOT_ROM") {
                Some("pico8") => system == GameSystem::Pico8,
                Some(file) => short.eq_ignore_ascii_case(file.as_bytes()),
                None => true,
            }
        {
            let mut name = [0u8; 12];
            let n = short.len().min(12);
            name.get_mut(..n)?.copy_from_slice(short.get(..n)?);
            let save = SaveName::for_game(if k > 0 { long.get(..k)? } else { short }, system);
            found = Some((name, n, entry.len() as u32, system, save));
            break;
        }
    }
    let (name, n, len, system, save) = found?;
    let name = core::str::from_utf8(name.get(..n)?).ok()?;
    Some((load_rom(fs, name, len, system).await?, system, save))
}

async fn load_rom(fs: &'static FatFs, name: &str, len: u32, system: GameSystem) -> Option<LoadedRom> {
    let rom = read_rom(fs, name, len, system).await;
    if rom.is_none() {
        // No game will start: give the slideshow its memory back.
        crate::media::photo::resume();
    }
    rom
}

async fn read_rom(fs: &'static FatFs, name: &str, len: u32, system: GameSystem) -> Option<LoadedRom> {
    use embedded_io_async::Read;
    if len == 0 || len > system.rom_limit() {
        return None;
    }
    let dir = fs.root_dir().open_dir("ROMS").await.ok()?;
    let mut file = dir.open_file(name).await.ok()?;
    // The ROM needs one large block: free the slideshow's pictures first.
    crate::media::photo::release_for_game().await;
    use kameno_gba::packed::{PAGE, PREFIX, Packer, Tail};
    use platform::{gfx::PsramBuf, offload};
    let len = len as usize;
    let large = system == GameSystem::Gba && len > 16 * 1024 * 1024;
    let whole = if large { None } else { PsramBuf::new(len) };
    // Rarely is 16 MB free in one piece.
    let paged = || if system == GameSystem::Gba && len > PREFIX { PsramBuf::new(PREFIX) } else { None };
    let Some(mut buf) = whole.or_else(paged) else {
        warn!("rom: no {} KiB block for /ROMS/{}: PSRAM free {} KiB", len / 1024, name, platform::heap_stats().psram_free / 1024);
        return None;
    };
    let direct = buf.as_slice().len();
    let start = platform::now_us();
    file.read_exact(buf.as_mut_slice()).await.ok()?;
    let tail = if direct < len {
        // Deflate has 80 KB of state, which starts on the stack.
        let prefix = buf.as_slice();
        let (mut packer, tail) = offload::run_on(&offload::DEEP, || {
            let packer = Packer::new(large);
            let tail = Tail::new(prefix, &packer);
            (packer, tail)
        })
        .await;
        let mut tail = tail?;
        let mut input = PsramBuf::new(PAGE + 16)?;
        let input = input.as_mut_slice();
        input.get_mut(..16)?.copy_from_slice(buf.as_slice().get(direct - 16..)?);
        for pos in (direct..len).step_by(PAGE) {
            let size = PAGE.min(len - pos);
            file.read_exact(input.get_mut(16..16 + size)?).await.ok()?;
            // Leave room for emulator state and frame buffers.
            if platform::heap_stats().psram_free < 3 * 1024 * 1024 {
                warn!("gba: compressed cartridge exceeds available PSRAM");
                return None;
            }
            let page = input.get(..16 + size)?;
            offload::run_on(&offload::DEEP, || tail.push(page, &mut packer)).await?;
            input.copy_within(size..size + 16, 0);
        }
        Some(tail)
    } else {
        None
    };
    info!("rom: loaded /ROMS/{} ({} KiB) in {} ms", name, len / 1024, platform::now_us().wrapping_sub(start) / 1000);
    Some(LoadedRom { bytes: buf, tail })
}

async fn load_bios(fs: &'static FatFs, system: GameSystem) -> kameno_gba::Boot {
    use embedded_io_async::Read;
    if system == GameSystem::Gba
        && let Ok(dir) = fs.root_dir().open_dir("BIOS").await
        && let Ok(mut file) = dir.open_file("GBA.BIN").await
    {
        let mut bytes = alloc::vec![0; kameno_gba::BIOS_SIZE].into_boxed_slice();
        if file.read_exact(&mut bytes).await.is_ok()
            && matches!(file.read(&mut [0]).await, Ok(0))
            && let Ok(bytes) = bytes.try_into()
        {
            return kameno_gba::Boot::Bios(bytes);
        }
        warn!("gba: /BIOS/GBA.BIN must be exactly 16 KiB");
    }
    kameno_gba::Boot::Cartridge
}

/// The system of the emulator that is running, if any (the game screen has
/// something to show).
pub fn running_system() -> Option<GameSystem> {
    if crate::games::gba::RUNNING.load(Ordering::Acquire) {
        Some(GameSystem::Gba)
    } else if crate::games::nes::RUNNING.load(Ordering::Acquire) {
        Some(GameSystem::Nes)
    } else if crate::games::gameboy::RUNNING.load(Ordering::Acquire) {
        Some(GameSystem::GameBoy)
    } else if crate::games::pico8::RUNNING.load(Ordering::Acquire) {
        Some(GameSystem::Pico8)
    } else if crate::games::snes::RUNNING.load(Ordering::Acquire) {
        Some(GameSystem::Snes)
    } else if ps1_running() {
        Some(GameSystem::Ps1)
    } else {
        None
    }
}

fn ps1_running() -> bool {
    #[cfg(feature = "ps1")]
    return ps1::RUNNING.load(Ordering::Acquire);
    #[cfg(not(feature = "ps1"))]
    false
}

/// The file last started, by its full name.
static FILE: Mutex<CriticalSectionRawMutex, core::cell::Cell<crate::storage::files::TrackName>> =
    Mutex::new(core::cell::Cell::new(crate::storage::files::TrackName::EMPTY));

pub fn set_file(name: &[u8]) {
    FILE.lock(|file| file.set(crate::storage::files::TrackName::new(name).unwrap_or(crate::storage::files::TrackName::EMPTY)));
}

/// The file of the game that is running.
pub fn running_file() -> Option<crate::storage::files::TrackName> {
    running_system().map(|_| FILE.lock(|file| file.get()))
}

static ROM_NAME: Mutex<CriticalSectionRawMutex, core::cell::Cell<Option<(GameSystem, SaveName)>>> =
    Mutex::new(core::cell::Cell::new(None));

pub fn running_rom() -> Option<(GameSystem, SaveName)> {
    ROM_NAME.lock(|name| {
        running_system().and(name.get())
    })
}

/// Await a future in a stack frame of its own. Inlined into the task, all the
/// emulators' frames add up to 20 KB, most of core 0's stack, for each poll.
macro_rules! apart {
    ($future:expr) => {{
        let mut future = core::pin::pin!($future);
        core::future::poll_fn(|cx| poll_apart(future.as_mut(), cx)).await
    }};
}

#[inline(never)]
fn poll_apart<F: Future>(future: core::pin::Pin<&mut F>, cx: &mut core::task::Context<'_>) -> core::task::Poll<F::Output> {
    future.poll(cx)
}

#[embassy_executor::task]
async fn emulator() {
    // SAFETY: this is the sole owner of emulator state. The driver and
    // framebuffer handles may move with the task.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    alloc::boxed::Box::pin(emulator_body()).await;
}

async fn emulator_body() {
    let mut audio = crate::chime::EmulatorAudio::new(crate::chime::take_audio().await);
    #[cfg(feature = "gba-probe")]
    {
        let fixture = include_bytes!(env!("KAMENO_GBA_PROBE_ROM"));
        if let Some(mut rom) = platform::gfx::PsramBuf::new(fixture.len()) {
            rom.as_mut_slice().copy_from_slice(fixture);
            // SAFETY: this is the emulator task, before its first machine.
            unsafe { crate::session::load_code(GameSystem::Gba) };
            crate::games::gba::run(rom, None, kameno_gba::Boot::Cartridge, &mut audio, true, None)
                .await
                .unwrap_or_else(|error| warn!("gba probe: {:?}", error));
        }
    }
    loop {
        // No game: music may play until one is asked for.
        let request = embassy_futures::select::select(ROM_REQUEST.wait(), crate::media::music::play(&mut audio)).await;
        let RomRequest { rom: LoadedRom { bytes: rom, tail }, system, show, save, bios } = match request {
            embassy_futures::select::Either::First(request) => request,
            embassy_futures::select::Either::Second(never) => match never {},
        };
        PLAYING.store(true, Ordering::Release);
        // Scripted benchmarks start with blank saves and never write user data.
        let save = if cfg!(feature = "bench") { None } else { save };
        ROM_NAME.lock(|name| name.set(save.map(|save| (system, save))));
        // SAFETY: this is the emulator task, and the last machine is gone.
        unsafe { crate::session::load_code(system) };
        let started = match system {
            GameSystem::Nes => apart!(crate::games::nes::run(rom, &mut audio, show, save)).map_err(|error| match error {
                crate::games::nes::StartError::NoMemory => warn!("nes: not started: out of memory"),
                crate::games::nes::StartError::Init(e) => warn!("nes: cartridge rejected: {:?}", e),
            }),
            GameSystem::GameBoy => apart!(crate::games::gameboy::run(rom, &mut audio, show, save)).map_err(|e| warn!("gb: not started: {:?}", e)),
            GameSystem::Pico8 => apart!(crate::games::pico8::run(rom, &mut audio, show, save)).map_err(|error| match error {
                crate::games::pico8::StartError::NoMemory => warn!("pico8: not started: out of memory"),
                crate::games::pico8::StartError::BadCart(reason) => warn!("pico8: cartridge rejected: {:?}", reason),
            }),
            GameSystem::Snes => apart!(crate::games::snes::run(rom, &mut audio, show, save)).map_err(|error| match error {
                crate::games::snes::StartError::NoMemory => warn!("snes: not started: out of memory"),
                crate::games::snes::StartError::BadRom(reason) => warn!("snes: cartridge rejected: {:?}", reason),
            }),
            GameSystem::Gba => apart!(crate::games::gba::run(rom, tail, bios, &mut audio, show, save)).map_err(|error| match error {
                crate::games::gba::StartError::NoMemory => warn!("gba: not started: out of memory"),
                crate::games::gba::StartError::InvalidRom(reason) => warn!("gba: cartridge rejected: {:?}", reason),
            }),
            #[cfg(feature = "ps1")]
            GameSystem::Ps1 => {
                // Its translated code runs on the core that wrote it, and the
                // other one draws: it stays on core 0 while it runs.
                embassy_executor::raw::restore_boot_pin().await;
                let result = apart!(crate::games::ps1::run(rom, &mut audio, show, save));
                // Also after a failure.
                crate::games::ps1::RUNNING.store(false, Ordering::Release);
                // The next console's memory may still hold the last picture's lines.
                for _ in 0..100 {
                    if !platform::board::uses_line_memory() {
                        break;
                    }
                    embassy_time::Timer::after_millis(3).await;
                }
                // SAFETY: as at the start of the task.
                unsafe { embassy_executor::raw::release_boot_pin().await };
                result.map_err(|e| warn!("ps1: not started: {:?}", e))
            }
            #[cfg(not(feature = "ps1"))]
            GameSystem::Ps1 => Err(()),
        };
        #[cfg(feature = "ps1")]
        crate::games::ps1::PICTURES.release().await;
        crate::games::gba::PICTURES.release().await;
        crate::games::pico8::PICTURES.release().await;
        crate::games::snes::PICTURES.release().await;
        if system == GameSystem::Nes {
            crate::games::nes::release_pictures().await;
        }
        PLAYING.store(false, Ordering::Release);
        if started.is_err() {
            START_FAILED.store(true, Ordering::Release);
        }
        // Back from the game (or it never started): photos may load again.
        crate::media::photo::resume();
    }
}
