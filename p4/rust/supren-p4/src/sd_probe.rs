/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Phase 0 SD smoke test: card detect, raw read throughput, then the same
//! MBR -> FAT mount as the RP2350 firmware (`supren/src/tasks/sd_card.rs`)
//! and a root directory listing.

use core::fmt::Write;
use core::sync::atomic::{AtomicBool, Ordering};

use embassy_executor::Spawner;
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use log::{info, warn};
use platform_idf::sd::{BLOCK, SdCard};
use static_cell::StaticCell;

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
    spawner.spawn(sd_probe().unwrap());
    spawner.spawn(emulator().unwrap());
    crate::nes::spawn_scanline_worker(spawner);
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
    let start = platform_idf::now_us();
    // SAFETY: this task owns the card and has not started the file service.
    let ok = unsafe { crate::files::read_benchmark(&mut card, total_chunks) };
    let us = platform_idf::now_us().wrapping_sub(start).max(1);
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
    if let Some((rom, is_nes, save)) = load_first_rom(fs).await {
        ROM_REQUEST.signal(RomRequest { rom, is_nes, show: false, save });
    }
    crate::photo::run(fs).await;
}

/// Largest ROM loaded (MBC5 maximum).
pub const MAX_ROM: u32 = 8 * 1024 * 1024;
pub static SHOW_UPLOADED_GAME: AtomicBool = AtomicBool::new(false);
struct RomRequest {
    rom: platform_idf::gfx::PsramBuf,
    is_nes: bool,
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
    while !ROM_REQUEST.signaled() {
        if GAME_VISIBLE.load(Ordering::Acquire) {
            return true;
        }
        audio.pause();
        GAME_CHANGED.wait().await;
    }
    audio.pause();
    false
}

/// Act on an upload that is not a photo: start a ROM, or install firmware.
pub async fn start_uploaded_rom(fs: &'static FatFs, name: &[u8], len: u32, kind: crate::files::Kind) {
    if kind == crate::files::Kind::Firmware {
        crate::update::install_staged().await;
        return;
    }
    start_rom(fs, name, crate::files::SaveName::for_rom(name), len, kind).await;
}

/// Load `/ROMS/<open_name>` and hand it to the emulator, shown.
pub async fn start_rom(fs: &'static FatFs, open_name: &[u8], save: Option<crate::files::SaveName>, len: u32, kind: crate::files::Kind) {
    let Ok(name) = core::str::from_utf8(open_name) else { return };
    if let Some(rom) = load_rom(fs, name, len).await {
        ROM_REQUEST.signal(RomRequest { rom, is_nes: kind == crate::files::Kind::Nes, show: true, save });
        GAME_CHANGED.signal(());
    } else {
        warn!("rom: could not load /ROMS/{}", name);
    }
}

/// Load the first supported ROM in /ROMS at boot.
async fn load_first_rom(fs: &'static FatFs) -> Option<(platform_idf::gfx::PsramBuf, bool, Option<crate::files::SaveName>)> {
    let dir = fs.root_dir().open_dir("ROMS").await.ok()?;
    let mut iter = dir.iter();
    let mut found: Option<([u8; 12], usize, u32, bool, Option<crate::files::SaveName>)> = None;
    while let Some(Ok(entry)) = iter.next().await {
        let short = entry.short_file_name_as_bytes();
        let upper = |s: &[u8], ext: &[u8]| {
            s.len() >= ext.len() && s.iter().rev().zip(ext.iter().rev()).all(|(a, b)| a.to_ascii_uppercase() == *b)
        };
        let is_nes = upper(short, b".NES");
        if !entry.is_dir() && (upper(short, b".GB") || upper(short, b".GBC") || is_nes) && entry.len() <= u64::from(MAX_ROM) {
            let mut name = [0u8; 12];
            let n = short.len().min(12);
            name.get_mut(..n)?.copy_from_slice(short.get(..n)?);
            // The save is named after the long name, as from the library.
            let mut long = [0u8; 64];
            let mut k = 0;
            for &u in entry.long_file_name_as_ucs2_units().unwrap_or(&[]) {
                let Some(slot) = long.get_mut(k) else { break };
                *slot = if u < 0x80 { u as u8 } else { b'?' };
                k += 1;
            }
            let save = crate::files::SaveName::for_rom(if k > 0 { long.get(..k)? } else { short });
            found = Some((name, n, entry.len() as u32, is_nes, save));
            break;
        }
    }
    let (name, n, len, is_nes, save) = found?;
    let name = core::str::from_utf8(name.get(..n)?).ok()?;
    Some((load_rom(fs, name, len).await?, is_nes, save))
}

async fn load_rom(fs: &'static FatFs, name: &str, len: u32) -> Option<platform_idf::gfx::PsramBuf> {
    use embedded_io_async::Read;
    if len == 0 || len > MAX_ROM {
        return None;
    }
    let dir = fs.root_dir().open_dir("ROMS").await.ok()?;
    let mut file = dir.open_file(name).await.ok()?;
    let mut buf = platform_idf::gfx::PsramBuf::new(len as usize)?;
    let start = platform_idf::now_us();
    let mut pos = 0usize;
    while pos < len as usize {
        match file.read(buf.as_mut_slice().get_mut(pos..len as usize)?).await {
            Ok(0) | Err(_) => return None,
            Ok(k) => pos += k,
        }
    }
    info!("rom: loaded /ROMS/{} ({} KiB) in {} ms", name, pos / 1024, platform_idf::now_us().wrapping_sub(start) / 1000);
    Some(buf)
}

#[embassy_executor::task]
async fn emulator() {
    // SAFETY: this is the sole owner of emulator state. The driver and
    // framebuffer handles may move with the task.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    let mut audio = crate::chime::EmulatorAudio::new(crate::chime::take_audio().await);
    loop {
        let RomRequest { rom, is_nes, show, save } = ROM_REQUEST.wait().await;
        if is_nes {
            match crate::nes::run(rom, &mut audio, show, save).await {
                Ok(()) => {}
                Err(crate::nes::StartError::NoMemory) => warn!("nes: not started: out of memory"),
                Err(crate::nes::StartError::Init(e)) => warn!("nes: cartridge rejected: {:?}", e),
            }
        } else if let Err(e) = crate::gameboy::run(rom, &mut audio, show, save).await {
            warn!("gb: not started: {:?}", e);
        }
    }
}
