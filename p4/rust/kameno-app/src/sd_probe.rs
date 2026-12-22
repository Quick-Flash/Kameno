/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Phase 0 SD smoke test: card detect, raw read throughput, then the same
//! MBR -> FAT mount as the RP2350 firmware (`kameno/src/tasks/sd_card.rs`)
//! and a root directory listing.

use core::fmt::Write;
use core::sync::atomic::{AtomicBool, Ordering};

use embassy_executor::Spawner;
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use log::{info, warn};
use platform::sd::{BLOCK, SdCard};
use static_cell::StaticCell;

use crate::files::{GameSystem, Kind, SaveName};

type SdStream = block_device_adapters::BufStream<SdCard, BLOCK>;
pub type FatStorage = block_device_adapters::StreamSlice<&'static mut SdStream>;
pub type FatFs = embedded_fatfs::FileSystem<
    FatStorage,
    embedded_fatfs::DefaultTimeProvider,
    embedded_fatfs::LossyOemCpConverter,
>;

static SD_STREAM: StaticCell<SdStream> = StaticCell::new();
static FILESYSTEM: StaticCell<FatFs> = StaticCell::new();


/// One-line summary for the bring-up screen.
pub static SUMMARY: Mutex<CriticalSectionRawMutex, core::cell::RefCell<Summary>> =
    Mutex::new(core::cell::RefCell::new(Summary::new()));

#[derive(Clone, Copy)]
pub struct Summary {
    buf: [u8; 96],
    len: usize,
}

impl Summary {
    pub const fn new() -> Self {
        Self { buf: [0; 96], len: 0 }
    }

    pub fn set(&mut self, args: core::fmt::Arguments<'_>) {
        self.len = 0;
        let _ = self.write_fmt(args);
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.buf.get(..self.len).unwrap_or(&[])).unwrap_or("")
    }
}

impl Write for Summary {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let take = s.len().min(self.buf.len() - self.len);
        if let (Some(dst), Some(src)) = (self.buf.get_mut(self.len..self.len + take), s.as_bytes().get(..take)) {
            dst.copy_from_slice(src);
            self.len += take;
        }
        Ok(())
    }
}

fn set_summary(args: core::fmt::Arguments<'_>) {
    SUMMARY.lock(|s| s.borrow_mut().set(args));
}

pub fn spawn(spawner: Spawner) {
    crate::task_stats::spawn(spawner, "sd_probe", sd_probe().unwrap());
    crate::task_stats::spawn(spawner, "emulator", emulator().unwrap());
    crate::task_stats::spawn(spawner, "music_reader", crate::music::reader().unwrap());
    crate::nes::spawn_scanline_worker(spawner);
    crate::gba::spawn_renderer(spawner);
    crate::pico8::spawn_screen_task(spawner);
}

#[embassy_executor::task]
async fn sd_probe() {
    set_summary(format_args!("SD: probing..."));
    let mut card = match SdCard::init() {
        Ok(card) => card,
        Err(e) => {
            warn!("SD: no card ({:?})", e);
            set_summary(format_args!("SD: no card"));
            return;
        }
    };
    let mb = card.sectors() / 2048;
    info!("SD: {} sectors ({} MiB)", card.sectors(), mb);

    // Raw sequential read: 4 MiB in 32 KiB transfers.
    let total_chunks = 128u32;
    let start = platform::now_us();
    // SAFETY: this task owns the card and has not started the file service.
    let ok = unsafe { crate::files::read_benchmark(&mut card, total_chunks) };
    let us = platform::now_us().wrapping_sub(start).max(1);
    let kib_s = if ok { (u64::from(total_chunks) * (crate::files::CHUNK / 1024) as u64 * 1_000_000 / us) as u32 } else { 0 };
    info!("SD: raw read {} KiB/s", kib_s);

    let stream = SD_STREAM.init(SdStream::new(card));
    let Ok(mbr) = embedded_partitions::mbr::Mbr::new(stream).await else {
        warn!("SD: no MBR");
        set_summary(format_args!("SD: {} MiB, {} KiB/s, no MBR", mb, kib_s));
        return;
    };
    let Some((index, _)) = mbr.iter_used().find(|(_, p)| p.is_fat()) else {
        warn!("SD: no FAT partition");
        set_summary(format_args!("SD: {} MiB, {} KiB/s, no FAT partition", mb, kib_s));
        return;
    };
    let Ok(storage) = mbr.into_partition(index).await else {
        warn!("SD: partition open failed");
        return;
    };
    let fs = match embedded_fatfs::FileSystem::new(storage, embedded_fatfs::FsOptions::new()).await {
        Ok(fs) => FILESYSTEM.init(fs),
        Err(e) => {
            warn!("SD: FAT mount failed: {:?}", e);
            set_summary(format_args!("SD: {} MiB, {} KiB/s, FAT mount failed", mb, kib_s));
            return;
        }
    };

    let root = fs.root_dir();
    let mut iter = root.iter();
    let mut entries = 0u32;
    while let Some(entry) = iter.next().await {
        let Ok(entry) = entry else { break };
        entries += 1;
        if entries <= 25 {
            let mut name = Summary::new();
            match entry.long_file_name_as_ucs2_units() {
                Some(units) => {
                    for &u in units {
                        let _ = name.write_char(char::from_u32(u32::from(u)).unwrap_or('?'));
                    }
                }
                None => {
                    let _ = name.write_str(core::str::from_utf8(entry.short_file_name_as_bytes()).unwrap_or("?"));
                }
            }
            info!(
                "SD:   {}{} {}",
                name.as_str(),
                if entry.is_dir() { "/" } else { "" },
                entry.len()
            );
        }
    }
    info!("SD: root has {} entries", entries);
    set_summary(format_args!("SD: {} MiB, raw {} KiB/s, FAT mounted, {} root entries", mb, kib_s, entries));
    // Development builds can boot straight into a game. Otherwise games load
    // when started: a hidden preloaded game would keep the slideshow's
    // memory, so no photo would ever show.
    #[cfg(not(feature = "gba-probe"))]
    if option_env!("KAMENO_BOOT_ROM").is_some()
        && let Some((rom, system, save)) = load_first_rom(fs).await
    {
        let bios = load_bios(fs, system).await;
        ROM_REQUEST.signal(RomRequest { rom, system, show: true, save, bios });
    }
    crate::photo::run(fs).await;
}

/// Await `f`, polling it in a stack frame of its own rather than inlined
/// into the caller's poll function (whose frame then stays small).
pub async fn apart<F: core::future::Future>(f: F) -> F::Output {
    let mut f = core::pin::pin!(f);
    core::future::poll_fn(|cx| poll_apart(f.as_mut(), cx)).await
}

#[inline(never)]
fn poll_apart<F: core::future::Future>(f: core::pin::Pin<&mut F>, cx: &mut core::task::Context<'_>) -> core::task::Poll<F::Output> {
    f.poll(cx)
}

pub static SHOW_UPLOADED_GAME: AtomicBool = AtomicBool::new(false);
pub static SHOW_LIBRARY: AtomicBool = AtomicBool::new(false);
struct RomRequest {
    rom: platform::gfx::PsramBuf,
    system: GameSystem,
    bios: kameno_gba::Boot,
    show: bool,
    /// Where its battery save lives.
    save: Option<crate::files::SaveName>,
}

/// Whether the game screen is in front (emulators save when it is not).
pub fn game_visible() -> bool {
    GAME_VISIBLE.load(Ordering::Acquire)
}

static ROM_REQUEST: embassy_sync::signal::Signal<CriticalSectionRawMutex, RomRequest> =
    embassy_sync::signal::Signal::new();

static GAME_VISIBLE: AtomicBool = AtomicBool::new(false);
static GAME_CHANGED: embassy_sync::signal::Signal<CriticalSectionRawMutex, ()> =
    embassy_sync::signal::Signal::new();

pub fn set_game_visible(visible: bool) {
    GAME_VISIBLE.store(visible, Ordering::Release);
    GAME_CHANGED.signal(());
}

pub async fn wait_for_game(audio: &mut crate::chime::EmulatorAudio) -> bool {
    // Called every frame: nothing to do while the game is on screen.
    if GAME_VISIBLE.load(Ordering::Acquire) && !ROM_REQUEST.signaled() {
        return true;
    }
    // The game waits off screen: the slideshow may have its pictures back
    // (the game's own memory stays put), and music may play.
    crate::photo::resume();
    while !ROM_REQUEST.signaled() {
        if GAME_VISIBLE.load(Ordering::Acquire) {
            crate::photo::release_for_game().await;
            return true;
        }
        audio.pause();
        embassy_futures::select::select(GAME_CHANGED.wait(), crate::music::play(audio)).await;
    }
    audio.pause();
    // A new game is asked for: loading it frees the pictures first.
    false
}

/// Act on an upload that is not a photo: start a ROM, or install firmware.
pub async fn start_uploaded_rom(fs: &'static FatFs, name: &[u8], len: u32, kind: crate::files::Kind) {
    if kind == crate::files::Kind::Firmware {
        crate::update::install_staged().await;
        return;
    }
    if matches!(kind, crate::files::Kind::Music | crate::files::Kind::Playlist) {
        crate::music::rescan();
        return;
    }
    if let Some(system) = kind.game() {
        start_rom(fs, name, SaveName::for_game(name, system), len, kind).await;
    }
}

/// Load `/ROMS/<open_name>` and hand it to the emulator, shown.
pub async fn start_rom(fs: &'static FatFs, open_name: &[u8], save: Option<crate::files::SaveName>, len: u32, kind: crate::files::Kind) {
    let Ok(name) = core::str::from_utf8(open_name) else { return };
    let Some(system) = kind.game() else { return };
    if let Some(rom) = load_rom(fs, name, len, system).await {
        let bios = load_bios(fs, system).await;
        ROM_REQUEST.signal(RomRequest { rom, system, show: true, save, bios });
        GAME_CHANGED.signal(());
    } else {
        warn!("rom: could not load /ROMS/{}", name);
    }
}

/// Load the first supported ROM in /ROMS at boot.
#[cfg(not(feature = "gba-probe"))]
async fn load_first_rom(fs: &'static FatFs) -> Option<(platform::gfx::PsramBuf, GameSystem, Option<SaveName>)> {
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

async fn load_rom(fs: &'static FatFs, name: &str, len: u32, system: GameSystem) -> Option<platform::gfx::PsramBuf> {
    let rom = read_rom(fs, name, len, system).await;
    if rom.is_none() {
        // No game will start: give the slideshow its memory back.
        crate::photo::resume();
    }
    rom
}

async fn read_rom(fs: &'static FatFs, name: &str, len: u32, system: GameSystem) -> Option<platform::gfx::PsramBuf> {
    use embedded_io_async::Read;
    if len == 0 || len > system.rom_limit() {
        return None;
    }
    let dir = fs.root_dir().open_dir("ROMS").await.ok()?;
    let mut file = dir.open_file(name).await.ok()?;
    // The ROM needs one large block: free the slideshow's pictures first.
    crate::photo::release_for_game().await;
    let Some(mut buf) = platform::gfx::PsramBuf::new(len as usize) else {
        let (free, largest) = (platform::heap_stats().psram_free as usize, 0usize);
        warn!("rom: no {} KiB block for /ROMS/{}: PSRAM free {} KiB, largest {} KiB", len / 1024, name, free / 1024, largest / 1024);
        return None;
    };
    let start = platform::now_us();
    let mut pos = 0usize;
    while pos < len as usize {
        match file.read(buf.as_mut_slice().get_mut(pos..len as usize)?).await {
            Ok(0) | Err(_) => return None,
            Ok(k) => pos += k,
        }
    }
    info!("rom: loaded /ROMS/{} ({} KiB) in {} ms", name, pos / 1024, platform::now_us().wrapping_sub(start) / 1000);
    Some(buf)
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

static ROM_NAME: Mutex<CriticalSectionRawMutex, core::cell::Cell<Option<(GameSystem, SaveName)>>> =
    Mutex::new(core::cell::Cell::new(None));

pub fn running_rom() -> Option<(GameSystem, SaveName)> {
    ROM_NAME.lock(|name| {
        crate::screen_demo::game_running().then(|| name.get()).flatten()
    })
}

#[embassy_executor::task]
async fn emulator() {
    // SAFETY: this is the sole owner of emulator state. The driver and
    // framebuffer handles may move with the task.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    let mut audio = crate::chime::EmulatorAudio::new(crate::chime::take_audio().await);
    #[cfg(feature = "gba-probe")]
    {
        let fixture = include_bytes!(env!("KAMENO_GBA_PROBE_ROM"));
        if let Some(mut rom) = platform::gfx::PsramBuf::new(fixture.len()) {
            rom.as_mut_slice().copy_from_slice(fixture);
            crate::gba::run(rom, kameno_gba::Boot::Cartridge, &mut audio, true, None)
                .await
                .unwrap_or_else(|error| warn!("gba probe: {:?}", error));
        }
    }
    loop {
        // No game: music may play until one is asked for.
        let request = embassy_futures::select::select(ROM_REQUEST.wait(), crate::music::play(&mut audio)).await;
        let RomRequest { rom, system, show, save, bios } = match request {
            embassy_futures::select::Either::First(request) => request,
            embassy_futures::select::Either::Second(never) => match never {},
        };
        ROM_NAME.lock(|name| name.set(save.map(|save| (system, save))));
        match system {
            GameSystem::Nes => {
                if let Err(error) = crate::nes::run(rom, &mut audio, show, save).await {
                    match error {
                        crate::nes::StartError::NoMemory => warn!("nes: not started: out of memory"),
                        crate::nes::StartError::Init(e) => warn!("nes: cartridge rejected: {:?}", e),
                    }
                }
            }
            GameSystem::GameBoy => {
                if let Err(e) = crate::gameboy::run(rom, &mut audio, show, save).await {
                    warn!("gb: not started: {:?}", e);
                }
            }
            GameSystem::Pico8 => {
                if let Err(e) = crate::pico8::run(rom, &mut audio, show, save).await {
                    match e {
                        crate::pico8::StartError::NoMemory => warn!("pico8: not started: out of memory"),
                        crate::pico8::StartError::BadCart(reason) => warn!("pico8: cartridge rejected: {:?}", reason),
                    }
                }
            }
            GameSystem::Gba => {
                if let Err(e) = crate::gba::run(rom, bios, &mut audio, show, save).await {
                    match e {
                        crate::gba::StartError::NoMemory => warn!("gba: not started: out of memory"),
                        crate::gba::StartError::InvalidRom(reason) => warn!("gba: cartridge rejected: {:?}", reason),
                    }
                }
            }
        }
        // Back from the game (or it never started): photos may load again.
        crate::photo::resume();
    }
}
