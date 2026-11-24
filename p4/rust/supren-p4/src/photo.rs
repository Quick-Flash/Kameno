/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Photo frame: cycles through the JPEGs in `/PHOTOS` (or the card root),
//! decoded by the P4's hardware JPEG engine. The renderer scales the current
//! picture to fit with the PPA (`FrameBuffer::blit_fit`).

use core::cell::RefCell;

use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embedded_io_async::{Read, Write};
use log::{info, warn};
use platform_idf::gfx::{Image, PsramBuf, decode_jpeg};

use crate::sd_probe::{FatFs, Summary};

/// Seconds each photo stays on screen (from settings).
pub static SLIDE_SECONDS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(8);
/// Screen size the slideshow pre-scales to.
const SCREEN_W: u32 = 1024;
const SCREEN_H: u32 = 600;
/// Most photos indexed.
const MAX_PHOTOS: usize = 128;
/// Largest JPEG file accepted.
const MAX_FILE: u32 = 16 * 1024 * 1024;

/// Decoded, screen-sized photos around the one on screen.
///
/// Ownership rule: the photo service only fills empty slots and requests
/// jumps; the renderer rotates slots after a swipe, applies jumps and is
/// the only code that frees a picture, so pictures it is copying from are
/// never freed under it.
pub struct Gallery {
    pub prev: Option<Image>,
    pub current: Option<Image>,
    pub next: Option<Image>,
    /// File index of `current`.
    pub index: usize,
    /// Photos indexed.
    pub count: usize,
    /// Show this file index next (set by the service, applied by the renderer).
    pub jump_to: Option<usize>,
}

pub static GALLERY: Mutex<CriticalSectionRawMutex, RefCell<Gallery>> =
    Mutex::new(RefCell::new(Gallery { prev: None, current: None, next: None, index: 0, count: 0, jump_to: None }));
/// The renderer rotated or cleared slots: the service refills them.
pub static GALLERY_CHANGED: embassy_sync::signal::Signal<CriticalSectionRawMutex, ()> = embassy_sync::signal::Signal::new();
/// Bumped whenever a slot is filled, so a still screen redraws only then.
pub static GENERATION: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Slot {
    Prev,
    Current,
    Next,
}
/// Name and position of the current photo, for the overlay.
pub static CAPTION: Mutex<CriticalSectionRawMutex, RefCell<Summary>> = Mutex::new(RefCell::new(Summary::new()));

/// Name (long name when present) and size of an indexed photo.
#[derive(Clone, Copy)]
struct PhotoName {
    bytes: [u8; crate::files::UPLOAD_NAME_MAX],
    len: u8,
    file_len: u32,
}

impl PhotoName {
    const EMPTY: Self = Self { bytes: [0; crate::files::UPLOAD_NAME_MAX], len: 0, file_len: 0 };

    fn new(name: &[u8], file_len: u32) -> Self {
        let mut p = Self::EMPTY;
        let n = name.len().min(p.bytes.len());
        if let (Some(d), Some(s)) = (p.bytes.get_mut(..n), name.get(..n)) {
            d.copy_from_slice(s);
        }
        p.len = n as u8;
        p.file_len = file_len;
        p
    }

    fn as_str(&self) -> &str {
        core::str::from_utf8(self.bytes.get(..usize::from(self.len)).unwrap_or(&[])).unwrap_or("")
    }
}

fn is_jpeg(short: &[u8]) -> bool {
    let upper = |b: &u8| b.to_ascii_uppercase();
    let ends = |ext: &[u8]| short.len() >= ext.len() && short.iter().rev().zip(ext.iter().rev()).all(|(a, b)| upper(a) == *b);
    ends(b".JPG") || ends(b".JPE") || ends(b".JPEG")
}

/// Built-in test cards (baseline JPEGs, 1600x1200 and 1920x1080), written
/// to `/PHOTOS` when missing so the viewer has something to swipe between.
const TEST_CARDS: [(&str, &[u8]); 2] =
    [("TESTCARD.JPG", include_bytes!("testcard.jpg")), ("TESTCRD2.JPG", include_bytes!("testcard2.jpg"))];

/// Make sure `/PHOTOS` exists and holds the test cards.
async fn ensure_photo_folder(fs: &'static FatFs) -> Result<(), &'static str> {
    let dir = match fs.root_dir().open_dir("PHOTOS").await {
        Ok(d) => d,
        Err(_) => fs.root_dir().create_dir("PHOTOS").await.map_err(|_| "mkdir failed")?,
    };
    for (name, data) in TEST_CARDS {
        if dir.open_file(name).await.is_ok() {
            continue;
        }
        let mut file = dir.create_file(name).await.map_err(|_| "create failed")?;
        file.write_all(data).await.map_err(|_| "write failed")?;
        file.flush().await.map_err(|_| "flush failed")?;
        info!("photo: created /PHOTOS/{} ({} bytes)", name, data.len());
    }
    Ok(())
}

/// Run the photo service forever on the mounted card.
pub async fn run(fs: &'static FatFs) {
    let root = fs.root_dir();
    if let Err(e) = ensure_photo_folder(fs).await {
        warn!("photo: {}", e);
    }
    let (dir, dir_name) = match root.open_dir("PHOTOS").await {
        Ok(d) => (d, "/PHOTOS"),
        Err(_) => (fs.root_dir(), "/"),
    };

    let mut names = [PhotoName::EMPTY; MAX_PHOTOS];
    let mut count = 0usize;
    let mut iter = dir.iter();
    while let Some(entry) = iter.next().await {
        let Ok(entry) = entry else { break };
        let short = entry.short_file_name_as_bytes();
        if entry.is_dir() || !is_jpeg(short) || entry.len() > u64::from(MAX_FILE) || count == MAX_PHOTOS {
            continue;
        }
        // Prefer the long name (ASCII); fall back to 8.3.
        let mut long = [0u8; crate::files::UPLOAD_NAME_MAX];
        let mut n = 0usize;
        let mut ascii = true;
        if let Some(units) = entry.long_file_name_as_ucs2_units() {
            for &u in units {
                let Some(slot) = long.get_mut(n) else { break };
                ascii &= u < 0x80;
                *slot = u as u8;
                n += 1;
            }
        }
        let name = if n > 0 && ascii { long.get(..n).unwrap_or(short) } else { short };
        if let Some(slot) = names.get_mut(count) {
            *slot = PhotoName::new(name, entry.len() as u32);
            count += 1;
        }
    }
    info!("photo: {} JPEGs in {}", count, dir_name);
    if count == 0 {
        CAPTION.lock(|c| c.borrow_mut().set(format_args!("No photos yet: upload from your phone, or copy JPEGs to /PHOTOS")));
        // Still the card's owner: serve requests until a photo arrives.
        loop {
            let request = crate::files::next_request().await;
            if let crate::files::Served::Uploaded { name, name_len, size } = crate::files::serve(fs, request).await {
                if let Some(slot) = names.get_mut(0) {
                    *slot = PhotoName::new(name.get(..name_len).unwrap_or(&[]), size);
                    count = 1;
                    break;
                }
            }
        }
    }

    GALLERY.lock(|g| g.borrow_mut().count = count);
    loop {
        // Fill the most useful empty slot: current, then next, then prev.
        let want = GALLERY.lock(|g| {
            let g = g.borrow();
            let n = g.count.max(1);
            if g.count == 0 || g.jump_to.is_some() {
                None
            } else if g.current.is_none() {
                Some((Slot::Current, g.index))
            } else if g.count > 1 && g.next.is_none() {
                Some((Slot::Next, (g.index + 1) % n))
            } else if g.count > 1 && g.prev.is_none() {
                Some((Slot::Prev, (g.index + n - 1) % n))
            } else {
                None
            }
        });
        if let Some((slot, index)) = want {
            let Some(name) = names.get(index).copied() else { continue };
            let start = platform_idf::now_us();
            let image = match load(&dir, name.as_str(), name.file_len).await {
                // Scaling blocks on the PPA: run it on the I/O thread.
                Ok((image, _, _)) => platform_idf::offload::run(move || image.fitted(SCREEN_W, SCREEN_H)).await,
                Err(e) => {
                    warn!("photo: {} skipped: {}", name.as_str(), e);
                    None
                }
            };
            let ms = platform_idf::now_us().wrapping_sub(start) / 1000;
            // Keep it only if the gallery still wants that photo there.
            let placed = GALLERY.lock(|g| {
                let mut g = g.borrow_mut();
                let n = g.count.max(1);
                let expected = match slot {
                    Slot::Current => g.index,
                    Slot::Next => (g.index + 1) % n,
                    Slot::Prev => (g.index + n - 1) % n,
                };
                if expected != index || g.jump_to.is_some() {
                    return image;
                }
                let target = match slot {
                    Slot::Prev => &mut g.prev,
                    Slot::Current => &mut g.current,
                    Slot::Next => &mut g.next,
                };
                if target.is_none() {
                    *target = image;
                    None
                } else {
                    image
                }
            });
            // An unwanted picture is freed here, outside the lock.
            drop(placed);
            GENERATION.fetch_add(1, core::sync::atomic::Ordering::Release);
            if slot == Slot::Current {
                info!("photo: {} ready in {} ms", name.as_str(), ms);
            }
            continue;
        }
        // Everything loaded: caption the current photo, then wait.
        let (index, count_now) = GALLERY.lock(|g| (g.borrow().index, g.borrow().count));
        if let Some(name) = names.get(index) {
            CAPTION.lock(|c| c.borrow_mut().set(format_args!("{}/{}  {}", index + 1, count_now, name.as_str())));
        }
        match embassy_futures::select::select(GALLERY_CHANGED.wait(), crate::files::next_request()).await {
            embassy_futures::select::Either::First(()) => {}
            embassy_futures::select::Either::Second(request) => {
                if let crate::files::Served::Uploaded { name, name_len, size } = crate::files::serve(fs, request).await {
                    let name = name.get(..name_len).unwrap_or(&[]);
                    let found = names.iter().take(count).position(|p| p.bytes.get(..usize::from(p.len)) == Some(name));
                    let target = match found {
                        Some(i) => Some(i),
                        None if count < MAX_PHOTOS => {
                            if let Some(slot) = names.get_mut(count) {
                                *slot = PhotoName::new(name, size);
                            }
                            count += 1;
                            Some(count - 1)
                        }
                        None => None,
                    };
                    if let Some(i) = target {
                        if let Some(p) = names.get_mut(i) {
                            p.file_len = size;
                        }
                        // The renderer clears the slots and jumps there.
                        GALLERY.lock(|g| {
                            let mut g = g.borrow_mut();
                            g.count = count;
                            g.jump_to = Some(i);
                        });
                        GENERATION.fetch_add(1, core::sync::atomic::Ordering::Release);
                    }
                }
            }
        }
    }
}

async fn load(
    dir: &embedded_fatfs::Dir<'static, crate::sd_probe::FatStorage, embedded_fatfs::DefaultTimeProvider, embedded_fatfs::LossyOemCpConverter>,
    name: &str,
    len: u32,
) -> Result<(Image, u32, u64), &'static str> {
    let mut file = dir.open_file(name).await.map_err(|_| "open failed")?;
    if len == 0 || len > MAX_FILE {
        return Err("bad size");
    }
    let mut input = PsramBuf::for_jpeg_input(len as usize).ok_or("no memory for file")?;
    let start = platform_idf::now_us();
    let buf = input.as_mut_slice();
    let mut pos = 0usize;
    while pos < len as usize {
        let Some(dst) = buf.get_mut(pos..len as usize) else { break };
        match file.read(dst).await {
            Ok(0) => break,
            Ok(n) => pos += n,
            Err(_) => return Err("read failed"),
        }
    }
    let read_us = platform_idf::now_us().wrapping_sub(start);
    // Decoding blocks on the JPEG engine: run it on the I/O thread.
    let image = platform_idf::offload::run(move || decode_jpeg(&input, pos)).await.map_err(|e| match e {
        platform_idf::gfx::JpegError::Header(_) => "not a baseline JPEG",
        platform_idf::gfx::JpegError::TooLarge { .. } => "too large",
        platform_idf::gfx::JpegError::Decode(_) => "decode error",
    })?;
    Ok((image, len, read_us))
}
