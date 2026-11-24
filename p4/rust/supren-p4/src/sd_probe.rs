/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Phase 0 SD smoke test: card detect, raw read throughput, then the same
//! MBR -> FAT mount as the RP2350 firmware (`supren/src/tasks/sd_card.rs`)
//! and a root directory listing.

use core::fmt::Write;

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
/// Raw-read benchmark buffer (internal RAM, DMA-capable).
static BENCH_BUF: StaticCell<[u8; 32 * 1024]> = StaticCell::new();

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
    let buf = BENCH_BUF.init([0; 32 * 1024]);
    let chunk = (buf.len() / BLOCK) as u32;
    let total_chunks = 128u32;
    let start = platform_idf::now_us();
    let mut ok = true;
    for i in 0..total_chunks {
        if card.read_raw(i * chunk, buf).is_err() {
            ok = false;
            break;
        }
    }
    let us = platform_idf::now_us().wrapping_sub(start).max(1);
    let kib_s = if ok { (u64::from(total_chunks) * 32 * 1_000_000 / us) as u32 } else { 0 };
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
    if let Some((rom, len, is_nes)) = load_first_rom(fs).await {
        // SAFETY: awaited directly inside an Embassy task.
        let spawner = unsafe { embassy_executor::Spawner::for_current_executor() }.await;
        if is_nes {
            spawner.spawn(nes_task(rom, len).unwrap());
        } else {
            spawner.spawn(gb_task(rom, len).unwrap());
        }
    }
    crate::photo::run(fs).await;
}

/// Largest ROM loaded (MBC5 maximum).
const MAX_ROM: u32 = 8 * 1024 * 1024;

/// Load the first `/ROMS/*.GB`, `*.GBC` or `*.NES` into PSRAM; the flag is
/// true for NES.
async fn load_first_rom(fs: &'static FatFs) -> Option<(platform_idf::gfx::PsramBuf, usize, bool)> {
    use embedded_io_async::Read;
    let dir = fs.root_dir().open_dir("ROMS").await.ok()?;
    let mut iter = dir.iter();
    let mut found: Option<([u8; 12], usize, u32, bool)> = None;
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
            found = Some((name, n, entry.len() as u32, is_nes));
            break;
        }
    }
    let (name, n, len, is_nes) = found?;
    let name = core::str::from_utf8(name.get(..n)?).ok()?;
    let mut file = dir.open_file(name).await.ok()?;
    let mut buf = platform_idf::gfx::PsramBuf::new(len as usize)?;
    let start = platform_idf::now_us();
    let mut pos = 0usize;
    while pos < len as usize {
        match file.read(buf.as_mut_slice().get_mut(pos..len as usize)?).await {
            Ok(0) | Err(_) => break,
            Ok(k) => pos += k,
        }
    }
    info!("rom: loaded /ROMS/{} ({} KiB) in {} ms", name, pos / 1024, platform_idf::now_us().wrapping_sub(start) / 1000);
    Some((buf, pos, is_nes))
}

#[embassy_executor::task]
async fn gb_task(rom: platform_idf::gfx::PsramBuf, len: usize) {
    // SAFETY: the future holds only Send data (PSRAM buffers, statics).
    unsafe { embassy_executor::raw::release_boot_pin().await };
    let mut audio = crate::chime::take_audio().await;
    if let Err(e) = crate::gameboy::run(rom, len, &mut audio).await {
        warn!("gb: not started: {:?}", e);
    }
}

#[embassy_executor::task]
async fn nes_task(rom: platform_idf::gfx::PsramBuf, len: usize) {
    // SAFETY: the future holds only Send data (PSRAM buffers, statics).
    unsafe { embassy_executor::raw::release_boot_pin().await };
    let mut audio = crate::chime::take_audio().await;
    match crate::nes::run(rom, len, &mut audio).await {
        Ok(()) => {}
        Err(crate::nes::StartError::NoMemory) => warn!("nes: not started: out of memory"),
        Err(crate::nes::StartError::Init(e)) => warn!("nes: cartridge rejected: {:?}", e),
    }
}
