/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Lends the SD card to the Game Boy session
//! (`supren_games::gameboy::store`).
//!
//! The card and the FAT filesystem stay owned by `sd_card_task`. A session
//! asks for them with a ticket; the task, between requests, parks until the
//! same ticket comes back. While parked it touches neither, so the session
//! uses both directly, blocking (`block_on`), on whichever core runs it.
//! ROM sectors are read raw, by card address: opening a ROM reads one byte
//! per cluster through the filesystem and records which card block each read
//! loaded (`SharedCard`), which maps the file without filesystem internals.

use aligned::{A4, Aligned};
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use embassy_futures::block_on;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embedded_io_async::{Read, Seek, SeekFrom, Write};
use supren_games::gameboy::store::{
    CARD_WANTED, EXTENTS_MAX, Extent, LIST_MAX, NAME_MAX, OpenError, RomFolder, RomLayout, RomName,
    RomStore, SECTOR,
};

use super::sd_card::FatFs;
use super::sd_service::{ReplySender, RequestReceiver, reject_unavailable_request};
use crate::driver::sd_init::SdCard;
use embassy_futures::select::select;
use embassy_time::Timer;

/// The card, set once by `sd_card_task`.
static CARD: AtomicPtr<SdCard> = AtomicPtr::new(core::ptr::null_mut());
static FS: AtomicPtr<FatFs> = AtomicPtr::new(core::ptr::null_mut());
/// Card block of the latest read through the filesystem.
static LAST_READ: AtomicU32 = AtomicU32::new(u32::MAX);

/// Ticket of the latest request; the session wants the card while
/// `CARD_WANTED`.
static TICKET: AtomicU32 = AtomicU32::new(0);
/// Ticket the card is lent to; 0 when not lent.
static LENT: AtomicU32 = AtomicU32::new(0);
pub static LEND_REQUEST: Signal<CriticalSectionRawMutex, u32> = Signal::new();

/// The card as the filesystem's block device: the card `sd_card_task`
/// owns, recording each read's address.
pub struct SharedCard;

impl SharedCard {
    /// Registers `card` and `fs`; the Game Boy session can use them from now.
    pub fn publish(card: &'static mut SdCard) -> Self {
        CARD.store(card, Ordering::Release);
        SharedCard
    }
}

pub fn publish_fs(fs: &'static FatFs) {
    FS.store(core::ptr::from_ref(fs).cast_mut(), Ordering::Release);
    supren_games::gameboy::store::set_rom_store(&STORE);
}

/// The card. Callers are `sd_card_task`, or the session while lent.
fn card() -> &'static mut SdCard {
    // SAFETY: set before any block device or store use; exclusive per the
    // module invariant (one user at a time: the task, or the borrower).
    unsafe { &mut *CARD.load(Ordering::Acquire) }
}

impl block_device_driver::BlockDevice<512> for SharedCard {
    type Error = sdspi::Error;
    type Align = A4;

    // The card's own futures, returned as they are: with an `async`
    // wrapper around each, the filesystem's futures inlined into
    // `sd_card_task` took its stack frame past the 8 KB goal (8,256 B,
    // 8,192 B without).
    fn read(
        &mut self,
        block_address: u32,
        data: &mut [Aligned<A4, [u8; 512]>],
    ) -> impl core::future::Future<Output = Result<(), Self::Error>> {
        LAST_READ.store(block_address, Ordering::Relaxed);
        card().read(block_address, data)
    }

    fn write(
        &mut self,
        block_address: u32,
        data: &[Aligned<A4, [u8; 512]>],
    ) -> impl core::future::Future<Output = Result<(), Self::Error>> {
        card().write(block_address, data)
    }

    fn size(&mut self) -> impl core::future::Future<Output = Result<u64, Self::Error>> {
        card().size()
    }
}

/// `sd_card_task`, between requests: lends the card for `ticket` until the
/// session lets go of it (`CARD_WANTED`) or asks again. Meanwhile music reads and file operations fail,
/// so music stops and nothing waits on the card.
pub async fn lend(ticket: u32, requests: &mut RequestReceiver, replies: &mut ReplySender) {
    crate::driver::sd_init::CARD_DELAY_POLLS.store(true, Ordering::Release);
    LENT.store(ticket, Ordering::Release);
    while CARD_WANTED.load(Ordering::Acquire) && TICKET.load(Ordering::Acquire) == ticket {
        let _ = select(
            Timer::after_millis(5),
            reject_unavailable_request(requests, replies),
        )
        .await;
    }
    LENT.store(0, Ordering::Release);
    crate::driver::sd_init::CARD_DELAY_POLLS.store(false, Ordering::Release);
}

struct Store;
static STORE_IMPL: Store = Store;
static STORE: &dyn RomStore = &STORE_IMPL;

fn fs() -> &'static FatFs {
    // SAFETY: published by `publish_fs`, which runs before the store is
    // registered; used only while lent.
    unsafe { &*FS.load(Ordering::Acquire) }
}

fn as_str(name: &RomName) -> Option<&str> {
    core::str::from_utf8(name.as_bytes()).ok()
}

impl RomStore for Store {
    fn acquire(&self) -> bool {
        if !CARD_WANTED.swap(true, Ordering::AcqRel) {
            // Only the session calls this; 0 means "not lent".
            let ticket = TICKET.load(Ordering::Relaxed).wrapping_add(1).max(1);
            TICKET.store(ticket, Ordering::Release);
            LEND_REQUEST.signal(ticket);
        }
        LENT.load(Ordering::Acquire) == TICKET.load(Ordering::Acquire)
    }

    fn list(&self, folder: RomFolder, names: &mut [RomName]) -> Option<usize> {
        block_on(async {
            let dir = fs().root_dir().open_dir(folder.name()).await.ok()?;
            let mut iter = dir.iter();
            let mut count = 0;
            while let Some(entry) = iter.next().await {
                let Ok(entry) = entry else { break };
                if entry.is_dir() || count >= names.len().min(LIST_MAX) {
                    continue;
                }
                let mut name = [0u8; NAME_MAX + 1];
                let len = super::sd_card::entry_name_into(&entry, &mut name);
                // A name filling the buffer may be cut off; skip it.
                if len > NAME_MAX || !folder.accepts_rom(&name[..len]) {
                    continue;
                }
                if let (Some(slot), Some(rom)) = (names.get_mut(count), RomName::new(&name[..len]))
                {
                    *slot = rom;
                    count += 1;
                }
            }
            names[..count].sort_unstable_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
            Some(count)
        })
    }

    fn open(
        &self,
        folder: RomFolder,
        name: &RomName,
        layout: &mut RomLayout,
    ) -> Result<(), OpenError> {
        let name = as_str(name).ok_or(OpenError::NotFound)?;
        block_on(async {
            let dir =
                fs().root_dir()
                    .open_dir(folder.name())
                    .await
                    .map_err(|error| match error {
                        embedded_fatfs::Error::NotFound => OpenError::NotFound,
                        _ => OpenError::Io,
                    })?;
            let mut file = dir.open_file(name).await.map_err(|error| match error {
                embedded_fatfs::Error::NotFound => OpenError::NotFound,
                _ => OpenError::Io,
            })?;
            map_file(&mut file, layout).await
        })
    }

    fn read_sectors(&self, lba: u32, out: &mut [u8]) -> bool {
        block_on(async {
            for (index, chunk) in out.chunks_mut(SECTOR).enumerate() {
                let mut block = [0u8; SECTOR];
                if !read_raw(lba + index as u32, &mut block).await {
                    return false;
                }
                chunk.copy_from_slice(&block[..chunk.len()]);
            }
            true
        })
    }

    fn write_sectors(&self, lba: u32, data: &[u8]) -> bool {
        block_on(async {
            for (index, chunk) in data.chunks(SECTOR).enumerate() {
                let mut block = [Aligned::<A4, _>([0u8; SECTOR])];
                block[0][..chunk.len()].copy_from_slice(chunk);
                if card().write(lba + index as u32, &block).await.is_err() {
                    return false;
                }
            }
            true
        })
    }

    fn open_save(
        &self,
        folder: RomFolder,
        name: &RomName,
        len: u32,
        layout: &mut RomLayout,
    ) -> Result<(), OpenError> {
        let name = as_str(name).ok_or(OpenError::NotFound)?;
        block_on(async {
            let dir = fs()
                .root_dir()
                .open_dir(folder.name())
                .await
                .map_err(|_| OpenError::NotFound)?;
            let mut file = match dir.open_file(name).await {
                Ok(file) => file,
                Err(embedded_fatfs::Error::NotFound) => {
                    dir.create_file(name).await.map_err(|_| OpenError::Io)?
                }
                Err(_) => return Err(OpenError::Io),
            };
            // Grow it to `len` with zeros; it is never shrunk.
            let mut size = file
                .seek(SeekFrom::End(0))
                .await
                .map_err(|_| OpenError::Io)? as u32;
            let zeros = [0u8; SECTOR];
            while size < len {
                let chunk = (len - size).min(SECTOR as u32) as usize;
                file.write_all(&zeros[..chunk])
                    .await
                    .map_err(|_| OpenError::Io)?;
                size += chunk as u32;
            }
            file.flush().await.map_err(|_| OpenError::Io)?;
            map_file(&mut file, layout).await
        })
    }
}

/// Maps `file` to its card sectors: reads one byte per cluster through the
/// filesystem, recording the card block each read loads (`SharedCard`), then
/// checks the first sector read raw against the filesystem's.
async fn map_file(
    file: &mut super::sd_card::FatFile,
    layout: &mut RomLayout,
) -> Result<(), OpenError> {
    let len = file
        .seek(SeekFrom::End(0))
        .await
        .map_err(|_| OpenError::Io)? as u32;
    let cluster = fs().cluster_size();
    layout.len = len;
    layout.extent_count = 0;
    let mut offset = 0u32;
    while offset < len {
        file.seek(SeekFrom::Start(u64::from(offset)))
            .await
            .map_err(|_| OpenError::Io)?;
        LAST_READ.store(u32::MAX, Ordering::Relaxed);
        let mut byte = [0u8; 1];
        file.read(&mut byte).await.map_err(|_| OpenError::Io)?;
        let lba = LAST_READ.load(Ordering::Relaxed);
        if lba == u32::MAX {
            return Err(OpenError::Io);
        }
        let sectors = (len - offset).min(cluster).div_ceil(SECTOR as u32);
        let file_sector = offset / SECTOR as u32;
        match layout
            .extents
            .get_mut(..layout.extent_count)
            .and_then(|e| e.last_mut())
        {
            Some(last)
                if last.lba + last.sectors == lba
                    && last.file_sector + last.sectors == file_sector =>
            {
                last.sectors += sectors;
            }
            _ => {
                if layout.extent_count >= EXTENTS_MAX {
                    return Err(OpenError::Fragmented);
                }
                layout.extents[layout.extent_count] = Extent {
                    file_sector,
                    lba,
                    sectors,
                };
                layout.extent_count += 1;
            }
        }
        offset = offset.saturating_add(cluster);
    }
    // Check the mapping: the header sector read raw must match.
    let mut through_fs = [0u8; SECTOR];
    file.seek(SeekFrom::Start(0))
        .await
        .map_err(|_| OpenError::Io)?;
    file.read_exact(&mut through_fs[..len.min(SECTOR as u32) as usize])
        .await
        .map_err(|_| OpenError::Io)?;
    let mut raw = [0u8; SECTOR];
    let lba = layout.lba(0).ok_or(OpenError::Io)?;
    if !read_raw(lba, &mut raw).await || raw != through_fs {
        return Err(OpenError::Io);
    }
    Ok(())
}

async fn read_raw(lba: u32, out: &mut [u8; SECTOR]) -> bool {
    let mut block = [Aligned::<A4, _>([0u8; SECTOR])];
    if card().read(lba, &mut block).await.is_err() {
        return false;
    }
    *out = *block[0];
    true
}
