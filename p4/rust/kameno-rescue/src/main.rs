/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The rescue app, in the factory slot. Blank otadata boots it: after a USB
//! flash, or when Kameno staged an update (`kameno-app` `update`,
//! `platform_p4::ota::restart_into_rescue`).
//!
//! With `/UPDATE/PENDING` on the card, `/UPDATE/KAMENO.BIN` is checked
//! (signature included, [`app_image`]), written to `ota_0`, read back and
//! compared, then `PENDING` becomes `DONE` (Kameno deletes the staged files
//! once it boots) or `FAILED`. Then `ota_0` is selected and booted if it
//! holds a whole image. Same logic as the ESP-IDF rescue had (branch crowpanel-idf).
//!
//! A power cut while writing leaves otadata blank, so this app runs again
//! and, `PENDING` still there, starts over; `TRIES` stops a bad card or a
//! crash from retrying forever.

#![no_std]
#![no_main]

extern crate alloc;

use alloc::boxed::Box;

use app_image::{DIGEST_LEN, Verifier};
use embassy_futures::block_on;
use embedded_io_async::{Read, Seek, SeekFrom, Write};
use esp_backtrace as _;
use esp_bootloader_esp_idf::partitions::{AppPartitionSubType, PartitionEntry};
use esp_hal::clock::CpuClock;
use log::{info, warn};
use platform_p4::ota;
use platform_p4::sd::{BLOCK, SdCard};
use sha2::{Digest, Sha256};
use static_cell::StaticCell;

esp_bootloader_esp_idf::esp_app_desc!();

/// Send buffered log lines before esp-backtrace prints a panic.
#[unsafe(no_mangle)]
fn custom_pre_backtrace() {
    platform_p4::logger::flush();
}

/// The update directory and its files (8.3 names, as `kameno-app` `update`).
const DIR: &str = "UPDATE";
const IMAGE: &str = "KAMENO.BIN";
const PENDING: &str = "PENDING";
const DONE: &str = "DONE";
const FAILED: &str = "FAILED";
/// Install attempts so far (one byte).
const TRIES: &str = "TRIES";
const MAX_TRIES: u8 = 3;

/// Flash sector.
const SECTOR: u32 = 4096;
const CHUNK: usize = 32 * 1024;

type SdStream = block_device_adapters::BufStream<SdCard, BLOCK>;
type FatFs = embedded_fatfs::FileSystem<
    block_device_adapters::StreamSlice<&'static mut SdStream>,
    embedded_fatfs::DefaultTimeProvider,
    embedded_fatfs::LossyOemCpConverter,
>;

static SD_STREAM: StaticCell<SdStream> = StaticCell::new();

#[esp_hal::main]
fn main() -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    platform_p4::init(peripherals);
    let chip = ota::chip_revision();
    info!("rescue: chip v{}.{}", chip / 100, chip % 100);

    let Some(slot) = ota::update_slot() else {
        halt("no ota_0 partition: wrong partition table");
    };
    let mut buf = Box::new([0u8; CHUNK]);
    match block_on(mount()) {
        Some(fs) => {
            block_on(install_pending(&fs, &slot, chip, &mut buf));
            if block_on(fs.flush()).is_err() {
                warn!("rescue: SD flush failed");
            }
        }
        None => warn!("rescue: no SD card; nothing to install"),
    }

    match slot_image(&slot, &mut buf) {
        Some(_) if ota::select(AppPartitionSubType::Ota0) => {
            info!("rescue: booting Kameno");
            ota::reset()
        }
        Some(_) => halt("cannot write otadata"),
        None => halt("no valid Kameno image in ota_0; stage KAMENO.BIN and PENDING in /UPDATE, or flash over USB"),
    }
}

fn halt(why: &str) -> ! {
    warn!("rescue: {}", why);
    loop {
        platform_p4::logger::flush();
    }
}

async fn mount() -> Option<FatFs> {
    let card = SdCard::init().ok()?;
    let stream = SD_STREAM.init(SdStream::new(card));
    let mbr = embedded_partitions::mbr::Mbr::new(stream).await.ok()?;
    let (index, _) = mbr.iter_used().find(|(_, p)| p.is_fat())?;
    let storage = mbr.into_partition(index).await.ok()?;
    embedded_fatfs::FileSystem::new(storage, embedded_fatfs::FsOptions::new()).await.ok()
}

async fn exists(fs: &FatFs, name: &str) -> bool {
    match fs.root_dir().open_dir(DIR).await {
        Ok(dir) => dir.open_file(name).await.is_ok(),
        Err(_) => false,
    }
}

/// Write `bytes` as `/UPDATE/<name>`, replacing it.
async fn put(fs: &FatFs, name: &str, bytes: &[u8]) -> bool {
    let Ok(dir) = fs.root_dir().open_dir(DIR).await else { return false };
    let Ok(mut file) = dir.create_file(name).await else { return false };
    file.truncate().await.is_ok() && file.write_all(bytes).await.is_ok() && file.flush().await.is_ok()
}

async fn remove(fs: &FatFs, name: &str) {
    if let Ok(dir) = fs.root_dir().open_dir(DIR).await {
        let _ = dir.remove(name).await;
    }
}

/// `PENDING` becomes `to`.
async fn finish(fs: &FatFs, to: &str) {
    put(fs, to, &[]).await;
    remove(fs, PENDING).await;
}

/// Count this attempt; false once [`MAX_TRIES`] attempts have been made.
async fn count_attempt(fs: &FatFs) -> bool {
    let mut tries = [0u8; 1];
    if let Ok(dir) = fs.root_dir().open_dir(DIR).await
        && let Ok(mut file) = dir.open_file(TRIES).await
    {
        let _ = file.read(&mut tries).await;
    }
    if tries[0] >= MAX_TRIES {
        return false;
    }
    tries[0] += 1;
    put(fs, TRIES, &tries).await;
    true
}

async fn install_pending(fs: &FatFs, slot: &PartitionEntry, chip: u16, buf: &mut [u8; CHUNK]) {
    if !exists(fs, PENDING).await {
        return;
    }
    let attempt = if count_attempt(fs).await { install(fs, slot, chip, buf).await } else { Err("gave up after 3 attempts") };
    remove(fs, TRIES).await;
    match attempt {
        Ok(()) => {
            info!("rescue: update installed and verified");
            finish(fs, DONE).await;
        }
        Err(e) => {
            warn!("rescue: update not installed: {}", e);
            finish(fs, FAILED).await;
        }
    }
}

async fn install(fs: &FatFs, slot: &PartitionEntry, chip: u16, buf: &mut [u8; CHUNK]) -> Result<(), &'static str> {
    let dir = fs.root_dir().open_dir(DIR).await.map_err(|_| "no /UPDATE")?;
    let mut file = dir.open_file(IMAGE).await.map_err(|_| "no KAMENO.BIN")?;
    let len = file.seek(SeekFrom::End(0)).await.map_err(|_| "cannot size KAMENO.BIN")?;
    let len = u32::try_from(len).map_err(|_| "KAMENO.BIN too large")?;
    let capacity = slot.len();

    // 1. The staged file must be a whole, signed image for this chip.
    if len > capacity.saturating_add(app_image::TRAILER_LEN as u32) {
        return Err(describe(app_image::Error::TooLarge));
    }
    let mut check = Verifier::new(capacity);
    file.seek(SeekFrom::Start(0)).await.map_err(|_| "seek failed")?;
    let mut at = 0;
    while at < len {
        let n = read_chunk(&mut file, buf, len - at).await?;
        check.update(&buf[..n]);
        at += n as u32;
    }
    let checked = check.finish(chip, &app_image::UPDATE_KEY).map_err(describe)?;
    // Only the image goes to flash, not the signature trailer.
    let len = checked.image_len;
    info!(
        "rescue: staged image {} bytes for v{}.{}..v{}.{}, signature good; writing",
        len,
        checked.header.min_rev / 100,
        checked.header.min_rev % 100,
        checked.header.max_rev / 100,
        checked.header.max_rev % 100
    );

    // 2. Write it.
    if !ota::erase(slot, 0, len.div_ceil(SECTOR) * SECTOR) {
        return Err("flash erase failed");
    }
    file.seek(SeekFrom::Start(0)).await.map_err(|_| "seek failed")?;
    let mut at = 0;
    while at < len {
        let n = read_chunk(&mut file, buf, len - at).await?;
        if !ota::write(slot, at, &buf[..n]) {
            return Err("flash write failed");
        }
        at += n as u32;
    }

    // 3. The slot now holds exactly the staged image.
    match slot_image(slot, buf) {
        Some(digest) if digest == checked.digest => Ok(()),
        _ => Err("written image differs from the staged one"),
    }
}

/// Fill up to `left` bytes of `buf` from `file`.
async fn read_chunk<F: Read>(file: &mut F, buf: &mut [u8; CHUNK], left: u32) -> Result<usize, &'static str> {
    let want = (left as usize).min(CHUNK);
    let mut got = 0;
    while got < want {
        match file.read(&mut buf[got..want]).await {
            Ok(0) | Err(_) => return Err("SD read failed"),
            Ok(n) => got += n,
        }
    }
    Ok(got)
}

/// The digest of the image in `slot` if it is whole: its appended SHA-256
/// matches its contents.
fn slot_image(slot: &PartitionEntry, buf: &mut [u8; CHUNK]) -> Option<[u8; DIGEST_LEN]> {
    let len = app_image::image_len(|at, b| ota::read(slot, at, b))?;
    let body = len.checked_sub(DIGEST_LEN as u32)?;
    if len > slot.len() {
        return None;
    }
    let mut sha = Sha256::new();
    let mut at = 0;
    while at < body {
        let n = ((body - at) as usize).min(CHUNK);
        if !ota::read(slot, at, &mut buf[..n]) {
            return None;
        }
        sha.update(&buf[..n]);
        at += n as u32;
    }
    let mut stored = [0u8; DIGEST_LEN];
    if !ota::read(slot, body, &mut stored) {
        return None;
    }
    let digest: [u8; DIGEST_LEN] = sha.finalize().into();
    (digest == stored).then_some(stored)
}

fn describe(e: app_image::Error) -> &'static str {
    use app_image::Error::*;
    match e {
        TooShort => "staged image is truncated",
        TooLarge => "staged image does not fit ota_0",
        Magic => "staged file is not an app image",
        Chip(_) => "staged image is for another chip",
        Revision { .. } => "staged image is for another chip revision",
        NoDigest => "staged image has no appended SHA-256",
        Digest => "staged image is corrupt (SHA-256 mismatch)",
        Unsigned => "staged image is not signed",
        BadSignature => "staged image is not signed with this frame's update key",
    }
}
