/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The SD card: waits for one, mounts its FAT partition and serves its
//! files (`photo::run`, `files`).

use core::fmt::Write;

use embassy_executor::Spawner;
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_time::{Duration, Timer};
use log::{info, warn};
use platform::sd::{BLOCK, SdCard};
use static_cell::StaticCell;

type SdStream = block_device_adapters::BufStream<SdCard, BLOCK>;
pub type FatStorage = block_device_adapters::StreamSlice<&'static mut SdStream>;
pub type FatFs = embedded_fatfs::FileSystem<
    FatStorage,
    embedded_fatfs::DefaultTimeProvider,
    embedded_fatfs::LossyOemCpConverter,
>;

#[unsafe(link_section = ".bss.psram")]
static SD_STREAM: StaticCell<SdStream> = StaticCell::new();
#[unsafe(link_section = ".bss.psram")]
static FILESYSTEM: StaticCell<FatFs> = StaticCell::new();


/// How often to look for a missing card.
const RETRY: Duration = Duration::from_secs(2);

/// One-line summary for the status screen.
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
    crate::diagnostics::task_stats::spawn(spawner, "card", card_task().unwrap());
    crate::diagnostics::task_stats::spawn(spawner, "music_reader", crate::media::music::reader().unwrap());
    crate::diagnostics::task_stats::spawn(spawner, "video_reader", crate::media::video::reader().unwrap());
}

#[embassy_executor::task]
async fn card_task() {
    alloc::boxed::Box::pin(card_task_body()).await;
}

async fn card_task_body() {
    set_summary(format_args!("SD: looking for a card..."));
    let mut card = match SdCard::slot() {
        Ok(slot) => slot,
        Err(e) => {
            warn!("SD: no card slot ({:?})", e);
            set_summary(format_args!("SD: card slot failed"));
            return;
        }
    };
    // Without a card, look again: one may be put in later.
    let mut missing = false;
    while let Err(e) = card.connect().await {
        if !missing {
            missing = true;
            warn!("SD: no card ({:?}); waiting for one", e);
            set_summary(format_args!("SD: no card"));
            crate::media::photo::show_message(format_args!("Put in an SD card"));
        }
        Timer::after(RETRY).await;
    }
    let mb = card.sectors() / 2048;
    info!("SD: {} sectors ({} MiB)", card.sectors(), mb);

    // Raw sequential read: 4 MiB in 32 KiB transfers.
    let total_chunks = 128u32;
    let start = platform::now_us();
    // SAFETY: this task owns the card and has not started the file service.
    let ok = unsafe { crate::storage::files::read_benchmark(&mut card, total_chunks) };
    let us = platform::now_us().wrapping_sub(start).max(1);
    let kib_s = if ok { (u64::from(total_chunks) * (crate::storage::files::CHUNK / 1024) as u64 * 1_000_000 / us) as u32 } else { 0 };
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
    #[cfg(not(feature = "gba-probe"))]
    crate::games::start_boot_rom(fs).await;
    // From here on this task serves every file, a playing PS1 game's disc
    // among them. That game holds core 0 for most of each frame, and a read
    // waits for this task several times: it must be able to run on either core,
    // and be next in turn.
    // SAFETY: the file system is this task's alone, and the card's interrupt
    // wakes it from any core.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    embassy_executor::raw::make_urgent().await;
    crate::media::photo::run(fs).await;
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
