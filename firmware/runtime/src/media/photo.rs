/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Photo frame: cycles through the photos and videos of one album, JPEGs decoded by the P4's
//! hardware JPEG engine. An album is a folder in `/PHOTOS` (photos directly
//! in `/PHOTOS` are one too, listed first), or an `.album` file there that
//! names photos in `/PHOTOS`, one path a line (so a photo can be in many).
//! While a recipe's pictures are asked for ([`show_recipe`]) they are
//! shown instead. The renderer scales the current picture to fit with the
//! PPA (`FrameBuffer::blit_fit`).

use core::cell::RefCell;

use embassy_futures::select::{Either3, select3};
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embedded_io_async::Read;
use log::{info, warn};
use platform::gfx::{Image, PsramBuf, decode_jpeg};

use crate::storage::files::{Folder, Folders, Kind, Path, TrackName};
use crate::storage::card::{FatFs, Summary};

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
    pub prev_index: usize,
    pub next_index: usize,
    /// File index of `current`.
    pub index: usize,
    /// Photos indexed.
    pub count: usize,
    /// Show this file index next (set by the service, applied by the renderer).
    pub jump_to: Option<usize>,
}

pub static GALLERY: Mutex<CriticalSectionRawMutex, RefCell<Gallery>> =
    Mutex::new(RefCell::new(Gallery { prev: None, current: None, next: None, prev_index: 0, next_index: 0, index: 0, count: 0, jump_to: None }));
/// The renderer rotated or cleared slots: the service refills them.
pub static GALLERY_CHANGED: embassy_sync::signal::Signal<CriticalSectionRawMutex, ()> = embassy_sync::signal::Signal::new();
/// Set while an emulator needs the memory: the renderer frees the decoded
/// photos and the service does not refill them until `resume`.
static RELEASE: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

pub fn releasing() -> bool {
    RELEASE.load(core::sync::atomic::Ordering::Acquire)
}

/// Before an emulator allocates its ROM: have the renderer free the three
/// screen-sized photos (about 1.2 MiB each) and close a video (0.9 MiB),
/// and wait until it has.
pub async fn release_for_game() {
    RELEASE.store(true, core::sync::atomic::Ordering::Release);
    for _ in 0..100 {
        let empty = GALLERY.lock(|g| {
            let g = g.borrow();
            g.prev.is_none() && g.current.is_none() && g.next.is_none()
        });
        if empty && !crate::media::video::has_memory() {
            return;
        }
        embassy_time::Timer::after(embassy_time::Duration::from_millis(10)).await;
    }
    warn!("photo: pictures still held after 1 s");
}

/// Photos that did not load may only have lacked the memory a game held:
/// try them again.
static RETRY_FAILED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// The emulator is done, or waits off screen: photos may load again.
pub fn resume() {
    RETRY_FAILED.store(true, core::sync::atomic::Ordering::Release);
    RELEASE.store(false, core::sync::atomic::Ordering::Release);
    GALLERY_CHANGED.signal(());
}

/// The albums and the one shown.
pub struct Albums {
    pub list: Folders,
    pub current: Folder,
}

pub static ALBUMS: Mutex<CriticalSectionRawMutex, RefCell<Albums>> = Mutex::new(RefCell::new(Albums { list: Folders::EMPTY, current: Folder::TOP }));
/// The album asked for by name.
static WANT_ALBUM: Mutex<CriticalSectionRawMutex, core::cell::Cell<Option<Folder>>> = Mutex::new(core::cell::Cell::new(None));
/// The phone turns the photo: 1 to the next, -1 to the previous one.
pub static STEP: Mutex<CriticalSectionRawMutex, core::cell::Cell<Option<i8>>> = Mutex::new(core::cell::Cell::new(None));
/// The photo or video in front: its path in `/PHOTOS` (empty: none, or a
/// recipe's).
static SHOWING: Mutex<CriticalSectionRawMutex, core::cell::Cell<TrackName>> = Mutex::new(core::cell::Cell::new(TrackName::EMPTY));

fn note_showing(names: &[PhotoName]) {
    let index = GALLERY.lock(|g| g.borrow().index);
    let album = ALBUMS.lock(|a| a.borrow().current);
    let path = names.get(index).filter(|_| !showing_recipe()).and_then(|name| Path::join(&[if album.is_list() { "" } else { album.as_str() }, name.as_str()]));
    let name = path.as_ref().and_then(|p| TrackName::new(p.as_str()?.as_bytes()));
    SHOWING.lock(|s| s.set(name.unwrap_or(TrackName::EMPTY)));
}

/// The photo in front and its album, for the phone.
pub fn showing<R>(f: impl FnOnce(&str, &str) -> R) -> R {
    let album = ALBUMS.lock(|a| a.borrow().current);
    f(SHOWING.lock(|s| s.get()).as_str(), album.as_str())
}

/// Bring up `album` from its first photo.
pub fn show_album(album: Folder) {
    if showing_recipe() {
        end_recipe();
    }
    WANT_ALBUM.lock(|w| w.set(Some(album)));
    GALLERY_CHANGED.signal(());
    SHOW.store(true, core::sync::atomic::Ordering::Release);
}

/// Bring up the photo after (1) or before (-1) the one in front.
pub fn step(by: i8) {
    if GALLERY.lock(|g| g.borrow().count) > 1 {
        STEP.lock(|s| s.set(Some(by)));
    }
    SHOW.store(true, core::sync::atomic::Ordering::Release);
}

/// Asked for the next album; the service switches between decodes.
static NEXT_ALBUM: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// The recipe whose pictures are shown instead of the album (its file
/// name; empty: none), and a request to list the photos again.
static RECIPE: Mutex<CriticalSectionRawMutex, RefCell<([u8; frame_ui::screens::recipes::NAME_MAX], usize)>> =
    Mutex::new(RefCell::new(([0; frame_ui::screens::recipes::NAME_MAX], 0)));
static REINDEX: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Show the pictures of the recipe in file `name` (`/RECIPES`), from the first.
pub fn show_recipe(name: &[u8]) {
    RECIPE.lock(|r| {
        let mut r = r.borrow_mut();
        let n = name.len().min(r.0.len());
        r.0[..n].copy_from_slice(&name[..n]);
        r.1 = n;
    });
    reindex();
}

/// Back to the album.
pub fn end_recipe() {
    RECIPE.lock(|r| r.borrow_mut().1 = 0);
    reindex();
}

/// The photo or video to bring up: its album and its name there (a path
/// in `/PHOTOS`, in an album file); and whether it was there.
static SHOW_FILE: Mutex<CriticalSectionRawMutex, RefCell<Option<(Folder, TrackName)>>> = Mutex::new(RefCell::new(None));
static SHOWN: embassy_sync::signal::Signal<CriticalSectionRawMutex, bool> = embassy_sync::signal::Signal::new();
/// Asked to bring the photos to the front.
pub static SHOW: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Bring up the photo or video at `path` in `/PHOTOS`, in the folder it is
/// in. False if there is none.
pub async fn show(path: &str) -> bool {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    show_in(Folder::from_name(folder.as_bytes()), name).await
}

/// Bring up the photo or video called `name` in `album`.
pub async fn show_in(album: Folder, name: &str) -> bool {
    let Some(name) = TrackName::new(name.as_bytes()) else { return false };
    if showing_recipe() {
        end_recipe();
    }
    SHOWN.reset();
    SHOW_FILE.lock(|f| *f.borrow_mut() = Some((album, name)));
    GALLERY_CHANGED.signal(());
    let found = embassy_time::with_timeout(embassy_time::Duration::from_secs(4), SHOWN.wait()).await == Ok(true);
    if found {
        SHOW.store(true, core::sync::atomic::Ordering::Release);
    }
    found
}

/// Nothing of the old list is shown or loaded until the service has
/// listed the new one.
pub fn reindex() {
    GALLERY.lock(|g| {
        let mut g = g.borrow_mut();
        g.count = 0;
        g.jump_to = Some(0);
    });
    REINDEX.store(true, core::sync::atomic::Ordering::Release);
    GALLERY_CHANGED.signal(());
}

fn showing_recipe() -> bool {
    RECIPE.lock(|r| r.borrow().1 > 0)
}

/// Say something on the photo screen until there are photos.
pub fn show_message(args: core::fmt::Arguments<'_>) {
    CAPTION.lock(|c| c.borrow_mut().set(args));
    GENERATION.fetch_add(1, core::sync::atomic::Ordering::Release);
}

/// Show the next album, from its first photo.
pub fn next_album() {
    NEXT_ALBUM.store(true, core::sync::atomic::Ordering::Release);
    GALLERY_CHANGED.signal(());
}

/// The album's name ("Photos" for `/PHOTOS` itself) and how many albums
/// there are to switch between.
pub fn album<R>(f: impl FnOnce(&str, usize) -> R) -> R {
    if showing_recipe() {
        return f("Recipe photos", 1);
    }
    ALBUMS.lock(|a| {
        let a = a.borrow();
        f(if a.current.is_top() { "Photos" } else { a.current.title() }, a.list.count)
    })
}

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

/// The current photo is the first picture of this video: its index, and
/// where the video is.
pub static VIDEO: Mutex<CriticalSectionRawMutex, RefCell<Option<(usize, Path)>>> = Mutex::new(RefCell::new(None));

/// Name (long name when present) and size of an indexed photo.
#[derive(Clone, Copy)]
struct PhotoName {
    bytes: [u8; crate::storage::files::UPLOAD_NAME_MAX],
    len: u8,
    file_len: u32,
    failed: bool,
}

fn neighbor(names: &[PhotoName], index: usize, forward: bool) -> Option<usize> {
    let count = names.len();
    (1..count)
        .map(|distance| (index + if forward { distance } else { count - distance }) % count)
        .find(|&i| names.get(i).is_some_and(|name| !name.failed))
}

impl PhotoName {
    const EMPTY: Self = Self { bytes: [0; crate::storage::files::UPLOAD_NAME_MAX], len: 0, file_len: 0, failed: false };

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
    ends(b".JPG") || ends(b".JPE") || ends(b".JPEG") || ends(b".PNG")
}

fn is_video(name: &[u8]) -> bool {
    Kind::of(name) == Some(Kind::Video)
}

/// Where the video `name` of `album` is. An album file has paths in
/// `/PHOTOS`.
fn video_path(album: &Folder, name: &str) -> Option<Path> {
    let folder = if album.is_list() { "" } else { album.as_str() };
    Path::join(&[crate::storage::files::PHOTOS_DIR, folder, name])
}

/// Largest PNG decoded (in software, through PSRAM): 4 MP. Bigger ones are
/// for `frame-cli prepare` or the companion app.
const PNG_MAX_PIXELS: usize = 4_000_000;

/// Decode a PNG to an RGB565 picture (CPU; run it on the I/O thread).
fn decode_png(data: &[u8]) -> Result<Image, &'static str> {
    use zune_core::bytestream::ZCursor;
    use zune_core::colorspace::ColorSpace;
    use zune_core::options::DecoderOptions;
    let options = DecoderOptions::default().png_set_strip_to_8bit(true).set_max_width(8192).set_max_height(8192);
    let mut decoder = zune_png::PngDecoder::new_with_options(ZCursor::new(data), options);
    decoder.decode_headers().map_err(|_| "not a PNG")?;
    let (w, h) = decoder.dimensions().ok_or("not a PNG")?;
    if w.saturating_mul(h) > PNG_MAX_PIXELS {
        return Err("PNG too large: prepare it with the Kameno app or frame-cli");
    }
    let colorspace = decoder.colorspace().ok_or("not a PNG")?;
    let pixels = decoder.decode_raw().map_err(|_| "PNG decode error")?;
    let channels = colorspace.num_components();
    let mut image = Image::blank(w as u32, h as u32).ok_or("no memory for PNG")?;
    let rgb565 = |r: u8, g: u8, b: u8| (u16::from(r >> 3) << 11) | (u16::from(g >> 2) << 5) | u16::from(b >> 3);
    for (dst, src) in image.pixels_mut().iter_mut().zip(pixels.chunks_exact(channels)) {
        *dst = match (colorspace, src) {
            (ColorSpace::Luma | ColorSpace::LumaA, [y, ..]) => rgb565(*y, *y, *y),
            (_, [r, g, b, ..]) => rgb565(*r, *g, *b),
            _ => 0,
        };
    }
    Ok(image)
}

/// Shuffle `names` if asked to (Fisher-Yates, xorshift from the time).
fn shuffle(names: &mut [PhotoName]) {
    if showing_recipe() || crate::settings::storage::read_cached(|c| c.slideshow_settings.photo_shuffle) == 0 {
        return;
    }
    let mut x = (platform::now_us() as u32) | 1;
    for i in (1..names.len()).rev() {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        names.swap(i, x as usize % (i + 1));
    }
}

/// List the photos of `album` (or of the first album, when it is gone)
/// into `names` and the albums into [`ALBUMS`]. Returns the album's folder
/// and how many photos it holds.
async fn index(fs: &'static FatFs, album: Folder, names: &mut [PhotoName]) -> (crate::storage::files::FatDir, usize) {
    let (recipe, recipe_len) = RECIPE.lock(|r| *r.borrow());
    if let Some(recipe) = recipe.get(..recipe_len).filter(|r| !r.is_empty()) {
        let Ok(dir) = fs.root_dir().open_dir(crate::storage::files::RECIPES_DIR).await else { return (fs.root_dir(), 0) };
        let count = list_photos(&dir, names, |name| frame_ui::screens::recipes::picture_of(recipe, name)).await;
        info!("photo: {} pictures of a recipe", count);
        return (dir, count);
    }
    let top = match fs.root_dir().open_dir(crate::storage::files::PHOTOS_DIR).await {
        Ok(d) => d,
        Err(_) => match fs.root_dir().create_dir(crate::storage::files::PHOTOS_DIR).await {
            Ok(d) => d,
            Err(_) => {
                warn!("photo: no /PHOTOS");
                fs.root_dir()
            }
        },
    };
    let top_count = list_photos(&top, names, |_| true).await;
    let mut albums = Folders::EMPTY;
    crate::storage::files::list_folders(&top, top_count > 0, crate::storage::files::Kind::Album, &mut albums).await;
    let album = if albums.as_slice().contains(&album) { album } else { albums.as_slice().first().copied().unwrap_or(Folder::TOP) };
    let (dir, count) = match (album.is_top(), album.is_list()) {
        (true, _) => (top, top_count),
        (false, true) => {
            // Paths in `/PHOTOS`; their size is found when they are opened.
            let mut count = 0;
            crate::storage::files::read_lines(&top, album.as_str(), |line| {
                if (is_jpeg(line) || is_video(line)) && let Some(slot) = names.get_mut(count) {
                    *slot = PhotoName::new(line, 0);
                    count += 1;
                }
                count < names.len()
            })
            .await;
            (top, count)
        }
        (false, false) => match top.open_dir(album.as_str()).await {
            Ok(dir) => {
                let count = list_photos(&dir, names, |_| true).await;
                (dir, count)
            }
            Err(_) => (top, 0),
        },
    };
    info!("photo: {} photos and videos in {:?}, {} albums", count, album.as_str(), albums.count);
    ALBUMS.lock(|a| *a.borrow_mut() = Albums { list: albums, current: album });
    shuffle(names.get_mut(..count).unwrap_or(&mut []));
    (dir, count)
}

/// The photos in `dir` whose names `keep` takes into `names`; returns how many.
async fn list_photos(dir: &crate::storage::files::FatDir, names: &mut [PhotoName], keep: impl Fn(&[u8]) -> bool) -> usize {
    let mut count = 0usize;
    let mut iter = dir.iter();
    while let Some(entry) = iter.next().await {
        let Ok(entry) = entry else { break };
        let short = entry.short_file_name_as_bytes();
        if entry.is_dir() || !(is_video(short) || is_jpeg(short) && entry.len() <= u64::from(MAX_FILE)) || count == names.len() {
            continue;
        }
        let mut name = [0u8; crate::storage::files::UPLOAD_NAME_MAX];
        let n = crate::storage::files::entry_name(&entry, &mut name);
        if !keep(name.get(..n).unwrap_or(&[])) {
            continue;
        }
        if let Some(slot) = names.get_mut(count) {
            *slot = PhotoName::new(name.get(..n).unwrap_or(&[]), entry.len() as u32);
            count += 1;
        }
    }
    count
}

/// The renderer clears the slots, and starts from photo `index` of `count`.
fn start_from(index: usize, count: usize) {
    GALLERY.lock(|g| {
        let mut g = g.borrow_mut();
        g.count = count;
        g.jump_to = Some(index);
    });
    GENERATION.fetch_add(1, core::sync::atomic::Ordering::Release);
}

/// The album shown is the one after a restart too.
async fn save_album() {
    let album = ALBUMS.lock(|a| a.borrow().current);
    if crate::board_settings::update_and_queue_player_settings(|p| p.photo_album = album.padded()).await.is_err() {
        warn!("photo: album not saved");
    }
}

/// Run the photo service forever on the mounted card.
pub async fn run(fs: &'static FatFs) {
    // In PSRAM, once (`run` runs once per boot): ~9 KiB kept out of this
    // task's future and its poll frame, which share core 0's small stack.
    let names: &'static mut [PhotoName] = alloc::vec![PhotoName::EMPTY; MAX_PHOTOS].leak();
    // The album shown before the restart.
    let album = crate::settings::storage::read_cached(|c| Folder::from_name(&c.player_settings.photo_album));
    let (mut dir, mut count) = index(fs, album, names).await;
    crate::update::after_boot(fs).await;
    crate::storage::files::mark_ready();

    GALLERY.lock(|g| g.borrow_mut().count = count);
    // The upload going on.
    let mut writing = None;
    loop {
        // A piece of it each time round, between two photos.
        if writing.is_some() && let Some(chunk) = crate::storage::files::try_next_chunk() {
            write(fs, chunk, &mut writing, names, &mut count).await;
        }
        if REINDEX.swap(false, core::sync::atomic::Ordering::AcqRel) {
            let album = ALBUMS.lock(|a| a.borrow().current);
            (dir, count) = index(fs, album, names).await;
            start_from(0, count);
            continue;
        }
        if let Some((album, name)) = SHOW_FILE.lock(|f| f.borrow_mut().take()) {
            let other = ALBUMS.lock(|a| a.borrow().current != album);
            if other {
                (dir, count) = index(fs, album, names).await;
                save_album().await;
            }
            let found = names.iter().take(count).position(|n| n.as_str() == name.as_str());
            if other || found.is_some() {
                start_from(found.unwrap_or(0), count);
            }
            SHOWN.signal(found.is_some());
            continue;
        }
        if let Some(album) = WANT_ALBUM.lock(|w| w.take()) {
            (dir, count) = index(fs, album, names).await;
            save_album().await;
            start_from(0, count);
            continue;
        }
        if NEXT_ALBUM.swap(false, core::sync::atomic::Ordering::AcqRel) {
            let next = ALBUMS.lock(|a| {
                let a = a.borrow();
                a.list.after(&a.current).filter(|n| *n != a.current)
            });
            if let Some(next) = next {
                (dir, count) = index(fs, next, names).await;
                save_album().await;
                start_from(0, count);
                continue;
            }
        }
        if RETRY_FAILED.swap(false, core::sync::atomic::Ordering::AcqRel) {
            for name in names.iter_mut().take(count) {
                name.failed = false;
            }
        }
        note_showing(names.get(..count).unwrap_or(&[]));
        // Round to the first photo: another order for the rest. The two
        // held already, the last and the first, keep their places.
        let round = GALLERY.lock(|g| {
            let g = g.borrow();
            g.index == 0 && g.current.is_some() && g.next.is_none() && g.prev.is_some() && g.prev_index + 1 == count
        });
        if round && let Some(rest) = names.get_mut(1..count - 1) {
            shuffle(rest);
        }
        // Fill the most useful empty slot: current, then next, then prev.
        let want = GALLERY.lock(|g| {
            let g = g.borrow();
            let indexed = names.get(..count).unwrap_or(&[]);
            if g.count == 0 || g.jump_to.is_some() || releasing() {
                return None;
            }
            if g.current.is_none() && names.get(g.index).is_some_and(|name| !name.failed) {
                return Some((Slot::Current, g.index));
            }
            if g.next.is_none() && let Some(index) = neighbor(indexed, g.index, true) {
                return Some((Slot::Next, index));
            }
            if g.prev.is_none() {
                return neighbor(indexed, g.index, false).map(|index| (Slot::Prev, index));
            }
            None
        });
        // A ROM load or save waiting on the card goes before a decode
        // (each takes ~1.5 s, and a new game waits for its save file).
        if let Some(request) = crate::storage::files::try_next_request() {
            serve_request(fs, request, &mut writing).await;
            continue;
        }
        if let Some((slot, index)) = want {
            let Some(name) = names.get(index).copied() else { continue };
            let start = platform::now_us();
            // Polled in a frame of its own: decoding needs ~30 KiB of stack, which
            // must not sit under every card request this loop serves.
            let loaded = match is_video(name.as_str().as_bytes()) {
                true => match video_path(&ALBUMS.lock(|a| a.borrow().current), name.as_str()) {
                    Some(path) => first_picture(fs, &path).await,
                    None => Err("path too long"),
                },
                false => crate::storage::card::apart(load(&dir, name.as_str(), name.file_len)).await,
            };
            let image = match loaded {
                // Scaling blocks on the PPA: run it on the I/O thread.
                // Two more quarter turns: stored turned, like the screen
                // (see `platform::board::FrameBuffer`).
                Ok((image, orientation)) => {
                    let turns = orientation.turns_cw.wrapping_add(2) % 4;
                    platform::offload::run(move || image.fitted_turned(SCREEN_W, SCREEN_H, turns, orientation.mirror)).await
                }
                Err(e) => {
                    warn!("photo: {} skipped: {}", name.as_str(), e);
                    None
                }
            };
            if image.is_none() {
                if let Some(name) = names.get_mut(index) {
                    name.failed = true;
                }
                if slot == Slot::Current {
                    GALLERY.lock(|g| {
                        let mut g = g.borrow_mut();
                        if g.index == index && g.current.is_none() && g.jump_to.is_none() {
                            g.jump_to = neighbor(names.get(..count).unwrap_or(&[]), index, true);
                        }
                    });
                    GENERATION.fetch_add(1, core::sync::atomic::Ordering::Release);
                }
                continue;
            }
            let ms = platform::now_us().wrapping_sub(start) / 1000;
            let placed = GALLERY.lock(|g| {
                let mut g = g.borrow_mut();
                let indexed = names.get(..count).unwrap_or(&[]);
                let (expected, empty) = match slot {
                    Slot::Current => (Some(g.index), g.current.is_none()),
                    Slot::Next => (neighbor(indexed, g.index, true), g.next.is_none()),
                    Slot::Prev => (neighbor(indexed, g.index, false), g.prev.is_none()),
                };
                if expected != Some(index) || g.jump_to.is_some() || !empty || releasing() {
                    return image;
                }
                match slot {
                    Slot::Prev => {
                        g.prev_index = index;
                        g.prev = image;
                    }
                    Slot::Current => g.current = image,
                    Slot::Next => {
                        g.next_index = index;
                        g.next = image;
                    }
                }
                None
            });
            drop(placed);
            GENERATION.fetch_add(1, core::sync::atomic::Ordering::Release);
            if slot == Slot::Current {
                info!("photo: {} ready in {} ms", name.as_str(), ms);
            }
            continue;
        }
        // Everything loaded: caption the current photo, then wait.
        let (index, count_now, jumps) = GALLERY.lock(|g| (g.borrow().index, g.borrow().count, g.borrow().jump_to.is_some()));
        match names.get(index).filter(|_| count_now > 0) {
            Some(name) => CAPTION.lock(|c| c.borrow_mut().set(format_args!("{}/{}  {}", index + 1, count_now, name.as_str()))),
            None => CAPTION.lock(|c| c.borrow_mut().set(format_args!("No photos yet: send some with the Kameno app"))),
        }
        let video = names.get(index).filter(|n| count_now > 0 && !jumps && !showing_recipe() && is_video(n.as_str().as_bytes()));
        let video = video.and_then(|n| Some((index, video_path(&ALBUMS.lock(|a| a.borrow().current), n.as_str())?)));
        VIDEO.lock(|v| *v.borrow_mut() = video);
        let chunk = async {
            match writing.is_some() {
                true => crate::storage::files::next_chunk().await,
                false => core::future::pending().await,
            }
        };
        match select3(GALLERY_CHANGED.wait(), crate::storage::files::next_request(), chunk).await {
            Either3::First(()) => {}
            Either3::Second(request) => serve_request(fs, request, &mut writing).await,
            Either3::Third(chunk) => write(fs, chunk, &mut writing, names, &mut count).await,
        }
    }
}

/// The first picture of the video at `path`. It is stored turned, as the
/// screen is, so it is given as one to turn back.
async fn first_picture(fs: &'static FatFs, path: &Path) -> Result<(Image, image_meta::Orientation), &'static str> {
    use frame_video::{Demux, Event, FRAME_MAX};
    const BLOCK: usize = 64 * 1024;
    let mut file = fs.root_dir().open_file(path.as_str().unwrap_or("")).await.map_err(|_| "open failed")?;
    let (mut data, mut block) = (PsramBuf::new(FRAME_MAX).ok_or("no memory")?, PsramBuf::new(BLOCK).ok_or("no memory")?);
    let mut demux = Demux::new(data.as_mut_slice());
    let len = 'found: loop {
        let n = file.read(block.as_mut_slice()).await.map_err(|_| "read failed")?;
        if n == 0 {
            return Err("no picture in it");
        }
        let mut input = block.as_slice().get(..n).unwrap_or(&[]);
        loop {
            match demux.feed(&mut input) {
                Event::More => break,
                Event::Frame(len) if len > 0 => break 'found len,
                Event::Frame(_) | Event::Sound(_) => {}
                Event::Bad(why) => return Err(why),
            }
        }
    };
    let image = platform::offload::run_on(&platform::offload::DEEP, move || decode_jpeg(&data, len)).await.map_err(|_| "decode error")?;
    Ok((image, image_meta::Orientation { turns_cw: 2, mirror: false }))
}

async fn load(
    dir: &crate::storage::files::FatDir,
    name: &str,
    len: u32,
) -> Result<(Image, image_meta::Orientation), &'static str> {
    let mut file = dir.open_file(name).await.map_err(|_| "open failed")?;
    // Listed by an album file: not measured yet.
    let len = match len {
        0 => {
            use embedded_io_async::{Seek, SeekFrom};
            let len = file.seek(SeekFrom::End(0)).await.map_err(|_| "seek failed")?;
            file.seek(SeekFrom::Start(0)).await.map_err(|_| "seek failed")?;
            u32::try_from(len).unwrap_or(u32::MAX)
        }
        len => len,
    };
    if len == 0 || len > MAX_FILE {
        return Err("bad size");
    }
    let mut input = PsramBuf::for_jpeg_input(len as usize).ok_or("no memory for file")?;
    let start = platform::now_us();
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
    let _read_us = platform::now_us().wrapping_sub(start);
    if input.as_slice().starts_with(b"\x89PNG") {
        let image = platform::offload::run_on(&platform::offload::DEEP, move || decode_png(input.as_slice().get(..pos).unwrap_or(&[]))).await?;
        return Ok((image, image_meta::Orientation::default()));
    }
    // Cameras store photos sideways and say so in EXIF: turn them when scaling.
    let orientation = image_meta::jpeg_orientation(input.as_slice().get(..pos).unwrap_or(&[]));
    // Decoding blocks on the JPEG engine: run it on the I/O thread.
    let image = platform::offload::run_on(&platform::offload::DEEP, move || decode_jpeg(&input, pos)).await.map_err(|e| match e {
        platform::gfx::JpegError::Header(_) => "not a baseline JPEG",
        platform::gfx::JpegError::TooLarge { .. } => "too large",
        platform::gfx::JpegError::Decode(_) => "decode error",
    })?;
    Ok((image, orientation))
}

/// The picture at `path`, or a video's first, upright and cropped to fill
/// `size`.
async fn picture(fs: &'static FatFs, path: &Path, (w, h): (u32, u32)) -> Option<Image> {
    let name = path.as_str()?;
    let start = platform::now_us();
    let loaded = match is_video(name.as_bytes()) {
        true => first_picture(fs, path).await,
        false => crate::storage::card::apart(load(&fs.root_dir(), name, 0)).await,
    };
    let (image, orientation) = match loaded {
        Ok(loaded) => loaded,
        Err(e) => {
            warn!("photo: {} skipped: {}", name, e);
            return None;
        }
    };
    let small = platform::offload::run(move || {
        let mut small = Image::blank(w, h)?;
        let source = frame_ui::cover::Source {
            px: image.pixels(),
            stride: image.pic_w as usize,
            w: image.width as usize,
            h: image.height as usize,
            turns_cw: orientation.turns_cw,
            mirror: orientation.mirror,
        };
        frame_ui::cover::cover(&source, small.pixels_mut(), w as usize, h as usize);
        Some(small)
    })
    .await;
    info!("photo: {} at {}x{} in {} ms", name, w, h, platform::now_us().wrapping_sub(start) / 1000);
    small
}

/// Act on a card request from inside the slideshow loop.
async fn serve_request(fs: &'static FatFs, request: crate::storage::files::Request, writing: &mut Option<crate::storage::files::Writing>) {
    match crate::storage::files::serve(fs, request, writing.as_ref()).await {
        crate::storage::files::Served::Picture { path, size } => {
            // SAFETY: the requester waits for the answer below.
            let path = unsafe { path.get() };
            crate::storage::files::picture_done(picture(fs, path, size).await).await;
        }
        crate::storage::files::Served::Writing(begun) => *writing = Some(begun),
        crate::storage::files::Served::Nothing | crate::storage::files::Served::Uploaded { .. } => {}
    }
}

/// Write a piece of the upload; the last one brings the file up.
async fn write(fs: &'static FatFs, chunk: crate::storage::files::Chunk, writing: &mut Option<crate::storage::files::Writing>, names: &mut [PhotoName], count_out: &mut usize) {
    let mut count = *count_out;
    let Some(served) = (match writing.as_mut() {
        Some(w) => w.write(chunk).await,
        None => None,
    }) else {
        return;
    };
    *writing = None;
    if let crate::storage::files::Served::Uploaded { name, name_len, folder, size, kind } = served {
        let name = name.get(..name_len).unwrap_or(&[]);
        if kind == crate::storage::files::Kind::Album {
            // A new album, or the one shown changed.
            let album = Folder::from_name(name);
            let shown = ALBUMS.lock(|a| {
                let mut a = a.borrow_mut();
                a.list.add(album);
                a.current == album
            });
            if shown && !showing_recipe() {
                reindex();
            }
            return;
        }
        if !matches!(kind, Kind::Photo | Kind::Video) {
            crate::games::start_uploaded_rom(fs, name, size, kind).await;
            return;
        }
        // Into another album: only the list of albums may change.
        let shown = ALBUMS.lock(|a| {
            let mut a = a.borrow_mut();
            a.list.add(folder);
            a.current == folder
        }) && !showing_recipe();
        if !shown {
            if count == 0 && !showing_recipe() {
                // Nothing to show here: go to the album that has some.
                next_album();
            }
            return;
        }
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
                p.failed = false;
            }
            start_from(i, count);
        }
    }
    *count_out = count;
}
