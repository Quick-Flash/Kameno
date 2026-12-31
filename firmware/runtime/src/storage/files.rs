/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SD card file service: directory listings for the protocol
//! (`FileListReq`) and photo uploads from the phone (HTTP, see `upload`).
//! The FAT filesystem is not `Sync`, so its owner (the SD task, see
//! `photo::run`) answers requests between slideshow steps.

mod folders;
mod read;
mod saves;
mod tracks;
mod upload;

pub use folders::*;
pub use read::ReadBlock;
pub use saves::{SaveName, load_save, save_finished, store_save, store_save_start};
pub use tracks::{TrackName, Tracks, list_line, read_lines};
pub use upload::{Upload, Writing, upload, upload_recipe_picture};
use read::{OPEN_VIDEO, READ_CACHE, serve_read, serve_read_into};
use saves::{read_save, write_save};
use tracks::serve_tracks;
use upload::begin_upload;

use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::mutex::Mutex;
use embassy_time::{Duration, with_timeout};
use kameno_protocol::file_ops::{FILE_LIST_PAGE_MAX, FILE_NAME_MAX_LEN, FILE_PATH_MAX_LEN};

use crate::storage::card::FatFs;
use platform::gfx::Image;

pub struct ListRequest {
    pub path: [u8; FILE_PATH_MAX_LEN],
    pub path_len: usize,
    pub start_index: u16,
}

#[derive(Clone, Copy)]
pub struct Entry {
    pub name: [u8; FILE_NAME_MAX_LEN],
    pub name_len: u8,
    pub is_dir: bool,
    pub size: u32,
    /// The 8.3 name, which opens the file whatever characters `name` lost.
    pub short: [u8; 12],
    pub short_len: u8,
}

pub struct ListReply {
    pub entries: [Entry; FILE_LIST_PAGE_MAX],
    pub count: usize,
    pub has_more: bool,
    pub next_start_index: u16,
    /// False: no card, or the directory could not be opened.
    pub ok: bool,
}

const EMPTY: Entry = Entry { name: [0; FILE_NAME_MAX_LEN], name_len: 0, is_dir: false, size: 0, short: [0; 12], short_len: 0 };

/// The emulated system for a ROM file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameSystem {
    Nes,
    GameBoy,
    Gba,
    Pico8,
    Snes,
    /// A `.cue` sheet; its disc image is read while it plays.
    Ps1,
}

impl GameSystem {
    pub const fn rom_limit(self) -> u32 {
        match self {
            Self::Gba => 32 * 1024 * 1024,
            // A .p8 text cart with comments can exceed the 32 KiB image.
            Self::Pico8 => 1024 * 1024,
            // The sheet, not the disc.
            Self::Ps1 => 64 * 1024,
            Self::Nes | Self::GameBoy | Self::Snes => 8 * 1024 * 1024,
        }
    }
}

/// What an uploaded file is, by extension, and where it goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Photo,
    GameBoy,
    Nes,
    Gba,
    /// A Super Nintendo game, `.sfc` or `.smc`.
    Snes,
    /// A PICO-8 cartridge, `.p8.png` or `.p8`.
    Pico8,
    /// A Kameno app image (`.bin`), staged as `/UPDATE/KAMENO.BIN`.
    Firmware,
    /// Firmware for the Wi-Fi radio (`kameno-radio.bin`), `/UPDATE/RADIO.BIN`.
    Radio,
    /// An MP3 for the music player, `/MUSIC`.
    Music,
    /// A plain-text recipe, `/RECIPES`.
    Recipe,
    /// A playlist of songs (`.m3u`, one path in `/MUSIC` per line), `/MUSIC`.
    Playlist,
    /// An album of photos (`.album`, one path in `/PHOTOS` per line), `/PHOTOS`.
    Album,
    /// A PS1 game's sheet, `.cue` (feature `ps1`).
    Ps1,
    /// Its disc image, sent as `.img` (feature `ps1`).
    Ps1Disc,
    /// A group of games (`.group`, one file of `/ROMS` per line), `/ROMS`.
    Group,
    /// A video the app converted (`.avi`, see `frame_video`): in the
    /// albums, as photos are.
    Video,
}

impl Kind {
    pub fn of(name: &[u8]) -> Option<Self> {
        let ends = |ext: &[u8]| name.len() >= ext.len() && name.get(name.len() - ext.len()..).is_some_and(|e| e.eq_ignore_ascii_case(ext));
        if ends(b".p8.png") || ends(b".p8") {
            Some(Kind::Pico8)
        } else if ends(b".jpg") || ends(b".jpeg") {
            Some(Kind::Photo)
        } else if ends(b".gb") || ends(b".gbc") {
            Some(Kind::GameBoy)
        } else if ends(b".nes") {
            Some(Kind::Nes)
        } else if ends(b".gba") {
            Some(Kind::Gba)
        } else if ends(b".sfc") || ends(b".smc") {
            Some(Kind::Snes)
        } else if cfg!(feature = "ps1") && ends(b".cue") {
            Some(Kind::Ps1)
        } else if cfg!(feature = "ps1") && ends(b".img") {
            Some(Kind::Ps1Disc)
        } else if name.eq_ignore_ascii_case(app_image::RADIO_FILE.as_bytes()) {
            Some(Kind::Radio)
        } else if ends(b".bin") {
            Some(Kind::Firmware)
        } else if ends(b".mp3") {
            Some(Kind::Music)
        } else if ends(b".txt") {
            Some(Kind::Recipe)
        } else if ends(LIST_EXT[0]) {
            Some(Kind::Playlist)
        } else if ends(LIST_EXT[1]) {
            Some(Kind::Album)
        } else if ends(LIST_EXT[2]) {
            Some(Kind::Group)
        } else if ends(b".avi") {
            Some(Kind::Video)
        } else {
            None
        }
    }

    pub fn dir(self) -> &'static str {
        match self {
            Kind::Photo | Kind::Video | Kind::Album => PHOTOS_DIR,
            Kind::GameBoy | Kind::Nes | Kind::Gba | Kind::Pico8 | Kind::Snes | Kind::Ps1 | Kind::Ps1Disc | Kind::Group => "ROMS",
            Kind::Firmware | Kind::Radio => crate::update::DIR,
            Kind::Music | Kind::Playlist => MUSIC_DIR,
            Kind::Recipe => RECIPES_DIR,
        }
    }

    pub const fn game(self) -> Option<GameSystem> {
        match self {
            Self::GameBoy => Some(GameSystem::GameBoy),
            Self::Nes => Some(GameSystem::Nes),
            Self::Gba => Some(GameSystem::Gba),
            Self::Pico8 => Some(GameSystem::Pico8),
            Self::Snes => Some(GameSystem::Snes),
            Self::Ps1 => Some(GameSystem::Ps1),
            _ => None,
        }
    }
}

/// Longest uploaded file name kept.
pub const UPLOAD_NAME_MAX: usize = 64;
/// Upload data travels to the SD owner in buffers of this size: a whole
/// number of sectors, so FAT passes them to the card as multi-block writes.
pub const CHUNK: usize = 32 * 1024;

pub enum Request {
    List(ListRequest),
    /// Write `/PHOTOS/<name>` or `/ROMS/<name>` (by extension), or
    /// `/PHOTOS/<folder>/<name>` for an album or playlist, or a recipe's
    /// picture `/RECIPES/<name>`; data follows on the chunk channel.
    Upload { name: [u8; UPLOAD_NAME_MAX], name_len: usize, folder: Folder, recipe: bool },
    /// Load `/ROMS/<short name>` and start it (the game library); `name` is
    /// its long name, which names the save file.
    StartRom { short: [u8; 12], short_len: u8, name: SaveName, size: u32, kind: Kind },
    /// Read or write a battery save, `/ROMS/<name>`. The requester's buffer
    /// stays borrowed until it receives the answer on `SAVE_DONE`.
    Save { name: SaveName, buf: SaveBuf, write: bool },
    /// Delete, make a directory or rename (the protocol's file requests).
    Op(FileOp),
    /// Read part of a file (the protocol's file reads).
    Read { path: Path, offset: u32 },
    /// List the MP3s of a playlist (a folder in `/MUSIC`, or `/MUSIC`
    /// itself) and the playlists into the requester's [`Tracks`], which
    /// stays borrowed until it receives the answer on `TRACKS_DONE`.
    Tracks(LentTracks, Folder),
    /// Read up to a block of a file into the requester's [`ReadBlock`],
    /// which stays borrowed until it receives the answer on `READ_INTO_DONE`.
    ReadInto { path: LentPath, offset: u32, buf: SaveBuf, ahead: bool },
    /// Decode a picture, or a video's first, cropped to fill `size`. The
    /// path stays lent until the answer on `PICTURE_DONE`.
    Picture { path: LentPath, size: (u32, u32) },
}

/// Most bytes one `read` returns: what fits a protocol frame.
pub const READ_MAX: usize = 224;

/// Part of a file: `data[..len]` at the requested offset of a `total`-byte
/// file.
pub struct ReadReply {
    pub total: u32,
    pub len: usize,
    pub data: [u8; READ_MAX],
}

/// A change to the card's files.
pub enum FileOp {
    /// A file or an empty directory.
    Delete(Path),
    Mkdir(Path),
    /// From, to: also into another directory.
    Rename(Path, Path),
}

/// A path from the protocol, root-relative.
#[derive(Clone, Copy)]
pub struct Path {
    pub bytes: [u8; FILE_PATH_MAX_LEN],
    pub len: usize,
}

impl Path {
    /// `parts` with slashes between them; empty ones are left out.
    pub fn join(parts: &[&str]) -> Option<Self> {
        let mut path = Path { bytes: [0; FILE_PATH_MAX_LEN], len: 0 };
        for part in parts.iter().filter(|part| !part.is_empty()) {
            let slash: &[u8] = if path.len > 0 { b"/" } else { b"" };
            for bytes in [slash, part.as_bytes()] {
                path.bytes.get_mut(path.len..path.len + bytes.len())?.copy_from_slice(bytes);
                path.len += bytes.len();
            }
        }
        Some(path)
    }

    pub fn as_str(&self) -> Option<&str> {
        let s = core::str::from_utf8(self.bytes.get(..self.len)?).ok()?;
        Some(s.trim_start_matches('/'))
    }

    /// Whether it is under `/PHOTOS`.
    fn in_albums(&self) -> bool {
        self.as_str().and_then(|p| p.split_once('/')).is_some_and(|(top, _)| top.eq_ignore_ascii_case(PHOTOS_DIR))
    }
}

/// A buffer lent to the SD owner for one save request.
pub struct SaveBuf {
    ptr: *mut u8,
    len: usize,
}

// SAFETY: the requester does not touch the buffer until the owner answers
// (`load_save` / `store_save` await `SAVE_DONE`), so one task uses it at a time.
unsafe impl Send for SaveBuf {}

/// A track list lent to the owner until it answers.
pub struct LentTracks(*mut Tracks);

// SAFETY: `tracks` awaits TRACKS_DONE before touching the list again.
unsafe impl Send for LentTracks {}

/// A path the requester keeps unchanged until the owner answers.
pub struct LentPath(*const Path);

impl LentPath {
    /// # Safety
    /// Only until the requester is answered.
    pub unsafe fn get(&self) -> &Path {
        // SAFETY: lent until then, says the caller.
        unsafe { &*self.0 }
    }
}

// SAFETY: as for `SaveBuf`: `read_into` awaits READ_INTO_DONE, and `picture`
// PICTURE_DONE, before the path may change.
unsafe impl Send for LentPath {}

/// A filled upload buffer handed to the SD owner.
#[derive(Clone, Copy)]
pub struct Chunk {
    /// Index into `BUFFERS`.
    buf: usize,
    /// Bytes used; `ABORT` cancels the file.
    len: usize,
    /// Last chunk of the file (may be empty).
    last: bool,
}

const ABORT: usize = usize::MAX;
/// A power of two. Enough for the network to go on while the card writes.
const BUFFERS_N: usize = 8;

/// Aligned PSRAM pages. The P4 SDMMC driver can DMA directly from them.
/// FREE and CHUNKS hand each page exclusively between uploader and SD owner.
static BUFFERS: AtomicPtr<u8> = AtomicPtr::new(core::ptr::null_mut());

/// # Safety
/// The caller must own index `i`, and the SD owner must have allocated BUFFERS.
unsafe fn buffer(i: usize) -> &'static mut [u8; CHUNK] {
    let base = BUFFERS.load(Ordering::Acquire);
    // SAFETY: one allocated page is exclusively held by the caller.
    unsafe { &mut *base.add((i & (BUFFERS_N - 1)) * CHUNK).cast::<[u8; CHUNK]>() }
}

/// Reuse the first upload buffer for the startup SD benchmark.
///
/// # Safety
/// Only the SD owner may call this, before opening the file service.
pub unsafe fn read_benchmark(card: &mut platform::sd::SdCard, chunks: u32) -> bool {
    if READY.load(Ordering::Acquire) {
        return false;
    }
    let Some(pages) = platform::gfx::PsramBuf::new(CHUNK * BUFFERS_N) else {
        return false;
    };
    BUFFERS.store(pages.leak().as_mut_ptr(), Ordering::Release);
    // SAFETY: the SD owner calls this before publishing READY. Uploads
    // cannot claim a buffer until the owner starts the file service.
    let bytes = unsafe { buffer(0) };
    let sectors = (CHUNK / platform::sd::BLOCK) as u32;
    (0..chunks).all(|i| card.read_raw(i * sectors, bytes).is_ok())
}

/// What the owner did, for the slideshow.
pub enum Served {
    Nothing,
    /// A file was stored: its name, folder, size and kind.
    Uploaded { name: [u8; UPLOAD_NAME_MAX], name_len: usize, folder: Folder, size: u32, kind: Kind },
    /// The slideshow, which decodes, is to answer [`picture`].
    Picture { path: LentPath, size: (u32, u32) },
    /// An upload begins: its pieces come from [`next_chunk`].
    Writing(Writing),
}

static READY: AtomicBool = AtomicBool::new(false);

pub fn mark_ready() {
    READY.store(true, Ordering::Release);
}

static REQUESTS: Channel<CriticalSectionRawMutex, Request, 1> = Channel::new();
static CHUNKS: Channel<CriticalSectionRawMutex, Chunk, BUFFERS_N> = Channel::new();
/// Buffers the SD owner has finished with.
static FREE: Channel<CriticalSectionRawMutex, usize, BUFFERS_N> = Channel::new();
static FREE_INIT: AtomicBool = AtomicBool::new(false);
static UPLOAD_RESULT: Channel<CriticalSectionRawMutex, bool, 1> = Channel::new();
#[unsafe(link_section = ".bss.psram")]
static REPLIES: Channel<CriticalSectionRawMutex, ListReply, 1> = Channel::new();
static SAVE_DONE: Channel<CriticalSectionRawMutex, bool, 1> = Channel::new();
static TRACKS_DONE: Channel<CriticalSectionRawMutex, bool, 1> = Channel::new();
static READ_INTO_DONE: Channel<CriticalSectionRawMutex, Result<(u32, usize), kameno_protocol::messages::ErrorCode>, 1> = Channel::new();
static READ_AHEAD_DONE: Channel<CriticalSectionRawMutex, Result<(u32, usize), kameno_protocol::messages::ErrorCode>, 1> = Channel::new();
static READ_DONE: Channel<CriticalSectionRawMutex, Result<ReadReply, kameno_protocol::messages::ErrorCode>, 1> = Channel::new();
static PICTURE_DONE: Channel<CriticalSectionRawMutex, Option<Image>, 1> = Channel::new();
static OP_DONE: Channel<CriticalSectionRawMutex, Result<(), kameno_protocol::messages::ErrorCode>, 1> = Channel::new();
/// One request in flight at a time (USB and TCP may both ask).
static CLIENT: Mutex<CriticalSectionRawMutex, ()> = Mutex::new(());
/// One upload at a time. Apart from `CLIENT`: other requests go on during
/// one, which takes minutes for a video.
static UPLOADER: Mutex<CriticalSectionRawMutex, ()> = Mutex::new(());

/// A file is being sent (a video takes minutes): saving would wait for it.
pub fn uploading() -> bool {
    UPLOADER.try_lock().is_err()
}

/// Wait for uploads and requests under way; none starts until this is
/// dropped.
pub async fn hold() -> impl Sized {
    (UPLOADER.lock().await, CLIENT.lock().await)
}

/// Ask the SD owner for one page of `path`. `None` if it did not answer.
pub async fn list(request: ListRequest) -> Option<ListReply> {
    if !READY.load(Ordering::Acquire) {
        return None;
    }
    let _guard = CLIENT.lock().await;
    REQUESTS.send(Request::List(request)).await;
    Some(REPLIES.receive().await)
}

/// Ask the SD owner to load and start the ROM `entry` (from a `/ROMS`
/// listing). False if no card is being served.
pub async fn start_rom(entry: &Entry) -> bool {
    let Some(kind) = Kind::of(entry.name.get(..usize::from(entry.name_len)).unwrap_or(&[])) else {
        return false;
    };
    let Some(system) = kind.game() else { return false; };
    if !READY.load(Ordering::Acquire) {
        return false;
    }
    let Some(name) = SaveName::for_game(entry.name.get(..usize::from(entry.name_len)).unwrap_or(&[]), system) else {
        return false;
    };
    crate::games::stop().await;
    crate::games::set_file(entry.name.get(..usize::from(entry.name_len)).unwrap_or(&[]));
    let _guard = CLIENT.lock().await;
    REQUESTS.send(Request::StartRom { short: entry.short, short_len: entry.short_len, name, size: entry.size, kind }).await;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gba_kind_limit_and_save_name() {
        assert_eq!(Kind::of(b"game.GBA"), Some(Kind::Gba));
        assert_eq!(Kind::Gba.game(), Some(GameSystem::Gba));
        assert_eq!(GameSystem::Gba.rom_limit(), 32 * 1024 * 1024);
        assert_eq!(GameSystem::Nes.rom_limit(), 8 * 1024 * 1024);
        assert_eq!(
            SaveName::for_game(b"pokemon.gba", GameSystem::Gba)
                .unwrap()
                .as_str(),
            "pokemon.gba.sav"
        );
        assert_eq!(
            SaveName::for_game(b"pokemon.gbc", GameSystem::GameBoy)
                .unwrap()
                .as_str(),
            "pokemon.sav"
        );
    }
}

/// Carry out a file change on the card.
pub async fn op(op: FileOp) -> Result<(), kameno_protocol::messages::ErrorCode> {
    if !READY.load(Ordering::Acquire) {
        return Err(kameno_protocol::messages::ErrorCode::StorageFailed);
    }
    let _guard = CLIENT.lock().await;
    REQUESTS.send(Request::Op(op)).await;
    OP_DONE.receive().await
}

/// Read up to `READ_MAX` bytes of the file at `path` from `offset`.
/// List the MP3s of `playlist` and the playlists into `out` (none without
/// `/MUSIC`). False: the card is not ready.
pub async fn tracks(playlist: Folder, out: &mut Tracks) -> bool {
    if !READY.load(Ordering::Acquire) {
        return false;
    }
    let _guard = CLIENT.lock().await;
    REQUESTS.send(Request::Tracks(LentTracks(out), playlist)).await;
    TRACKS_DONE.receive().await
}

/// Read the file at `path` from `offset` into `block` (as much as fits):
/// the file's size and the bytes read. For HTTP downloads, which want more
/// than a protocol frame at a time.
pub async fn read_into(path: &Path, offset: u32, block: &mut ReadBlock) -> Result<(u32, usize), kameno_protocol::messages::ErrorCode> {
    read_part(path, offset, &mut block.0).await
}

/// As [`read_into`], into a buffer of any size.
pub async fn read_part(path: &Path, offset: u32, data: &mut [u8]) -> Result<(u32, usize), kameno_protocol::messages::ErrorCode> {
    if !READY.load(Ordering::Acquire) {
        return Err(kameno_protocol::messages::ErrorCode::StorageFailed);
    }
    let _guard = CLIENT.lock().await;
    let buf = SaveBuf { ptr: data.as_mut_ptr(), len: data.len() };
    REQUESTS.send(Request::ReadInto { path: LentPath(path), offset, buf, ahead: false }).await;
    READ_INTO_DONE.receive().await
}

/// Start [`read_part`] and return without waiting for the card, so that a game
/// runs on meanwhile. `path` and `data` must stay untouched until
/// [`read_ahead_done`] reports the result. One at a time.
pub async fn read_ahead_start(path: &Path, offset: u32, data: &mut [u8]) -> bool {
    if !READY.load(Ordering::Acquire) {
        return false;
    }
    let buf = SaveBuf { ptr: data.as_mut_ptr(), len: data.len() };
    REQUESTS.send(Request::ReadInto { path: LentPath(path), offset, buf, ahead: true }).await;
    true
}

/// The result of the read from [`read_ahead_start`] if the card is done.
pub fn try_read_ahead_done() -> Option<Result<(u32, usize), kameno_protocol::messages::ErrorCode>> {
    READ_AHEAD_DONE.try_receive().ok()
}

/// Wait for the result of the read from [`read_ahead_start`].
pub async fn read_ahead_done() -> Result<(u32, usize), kameno_protocol::messages::ErrorCode> {
    READ_AHEAD_DONE.receive().await
}

/// The picture at `path`, or a video's first, upright and cropped to fill
/// `size`.
pub async fn picture(path: &Path, size: (u32, u32)) -> Option<Image> {
    if !READY.load(Ordering::Acquire) {
        return None;
    }
    let _guard = CLIENT.lock().await;
    REQUESTS.send(Request::Picture { path: LentPath(path), size }).await;
    PICTURE_DONE.receive().await
}

/// Answer [`picture`].
pub async fn picture_done(picture: Option<Image>) {
    PICTURE_DONE.send(picture).await;
}

pub async fn read(path: Path, offset: u32) -> Result<ReadReply, kameno_protocol::messages::ErrorCode> {
    if !READY.load(Ordering::Acquire) {
        return Err(kameno_protocol::messages::ErrorCode::StorageFailed);
    }
    let _guard = CLIENT.lock().await;
    REQUESTS.send(Request::Read { path, offset }).await;
    READ_DONE.receive().await
}

/// The owner's side: wait for the next request.
pub async fn next_request() -> Request {
    REQUESTS.receive().await
}

/// A request already waiting, if any.
pub fn try_next_request() -> Option<Request> {
    REQUESTS.try_receive().ok()
}

/// The next piece of the upload that has begun.
pub async fn next_chunk() -> Chunk {
    CHUNKS.receive().await
}

/// One that has arrived, if any.
pub fn try_next_chunk() -> Option<Chunk> {
    CHUNKS.try_receive().ok()
}

/// The owner's side: carry out `request` on `fs`. `writing` is the upload
/// going on meanwhile.
pub async fn serve(fs: &'static FatFs, request: Request, writing: Option<&Writing>) -> Served {
    let busy = |path: &Path| writing.is_some_and(|w| w.is_at(path));
    if !matches!(request, Request::Read { .. } | Request::ReadInto { .. } | Request::Picture { .. }) {
        // Anything else may change the card under the read-ahead block.
        *READ_CACHE.lock().await = None;
    }
    if matches!(request, Request::Op(_) | Request::Upload { .. }) {
        // It may be the file that goes.
        *OPEN_VIDEO.lock().await = [const { None }; read::OPEN_SLOTS];
    }
    match request {
        Request::List(list) => {
            serve_list(fs, &list).await;
            Served::Nothing
        }
        Request::Upload { name, name_len, folder, recipe } => Served::Writing(begin_upload(fs, name, name_len, folder, recipe).await),
        Request::StartRom { short, short_len, name, size, kind } => {
            crate::games::start_rom(fs, short.get(..usize::from(short_len)).unwrap_or(&[]), Some(name), size, kind).await;
            Served::Nothing
        }
        Request::Save { name, buf, write } => {
            // SAFETY: the requester lent `len` bytes at `ptr` and waits for
            // SAVE_DONE before using them again.
            let data = unsafe { core::slice::from_raw_parts_mut(buf.ptr, buf.len) };
            let ok = if write { write_save(fs, name.as_str(), data).await } else { read_save(fs, name.as_str(), data).await };
            SAVE_DONE.send(ok).await;
            Served::Nothing
        }
        Request::Picture { path, size } => Served::Picture { path, size },
        Request::Op(FileOp::Delete(path) | FileOp::Rename(path, _) | FileOp::Rename(_, path)) if busy(&path) => {
            OP_DONE.send(Err(kameno_protocol::messages::ErrorCode::StorageFailed)).await;
            Served::Nothing
        }
        Request::Op(op) => {
            // A track may have been deleted or renamed.
            crate::media::music::rescan();
            let in_album = match &op {
                FileOp::Delete(path) | FileOp::Mkdir(path) => path.in_albums(),
                FileOp::Rename(from, to) => from.in_albums() || to.in_albums(),
            };
            OP_DONE.send(serve_op(fs, op).await).await;
            if in_album {
                crate::media::photo::reindex();
            }
            Served::Nothing
        }
        Request::Read { path, offset } => {
            READ_DONE.send(serve_read(fs, &path, offset).await).await;
            Served::Nothing
        }
        Request::Tracks(out, playlist) => {
            // SAFETY: the requester lent the list and waits for TRACKS_DONE.
            let out = unsafe { &mut *out.0 };
            TRACKS_DONE.send(serve_tracks(fs, playlist, out).await).await;
            Served::Nothing
        }
        Request::ReadInto { path, offset, buf, ahead } => {
            // SAFETY: the requester lent the path and `len` bytes at `ptr`,
            // and waits for the answer before using them again.
            let (path, data) = unsafe { (&*path.0, core::slice::from_raw_parts_mut(buf.ptr, buf.len)) };
            let done = if ahead { &READ_AHEAD_DONE } else { &READ_INTO_DONE };
            done.send(match busy(path) {
                    true => Err(kameno_protocol::messages::ErrorCode::FileNotFound),
                    false => serve_read_into(fs, path, offset, data).await,
                })
                .await;
            Served::Nothing
        }
    }
}

async fn serve_op(fs: &'static FatFs, op: FileOp) -> Result<(), kameno_protocol::messages::ErrorCode> {
    use embedded_fatfs::Error;
    use kameno_protocol::messages::ErrorCode;
    let bad = ErrorCode::PathTooLong;
    let root = fs.root_dir();
    let result = match &op {
        FileOp::Delete(p) => root.remove(p.as_str().ok_or(bad)?).await,
        FileOp::Mkdir(p) => root.create_dir(p.as_str().ok_or(bad)?).await.map(drop),
        FileOp::Rename(from, to) => {
            // `rename` takes the folder apart: one in the new name is ignored,
            // and the file ends up in `root`.
            let to = to.as_str().ok_or(bad)?;
            let (dir, name) = match to.rsplit_once('/') {
                Some((dir, name)) => (root.open_dir(dir).await.map_err(|_| ErrorCode::FileNotFound)?, name),
                None => (fs.root_dir(), to),
            };
            root.rename(from.as_str().ok_or(bad)?, &dir, name).await
        }
    };
    result.map_err(|e| match e {
        Error::NotFound => ErrorCode::FileNotFound,
        Error::AlreadyExists => ErrorCode::AlreadyExists,
        Error::DirectoryIsNotEmpty => ErrorCode::DirectoryNotEmpty,
        Error::NotEnoughSpace => ErrorCode::DiskFull,
        Error::InvalidFileNameLength | Error::UnsupportedFileNameCharacter => ErrorCode::PathTooLong,
        _ => ErrorCode::StorageFailed,
    })
}

async fn serve_list(fs: &'static FatFs, request: &ListRequest) {
    let mut reply = ListReply { entries: [EMPTY; FILE_LIST_PAGE_MAX], count: 0, has_more: false, next_start_index: 0, ok: false };
    let path = core::str::from_utf8(request.path.get(..request.path_len).unwrap_or(&[])).unwrap_or("");
    let path = path.trim_matches('/');
    let dir = if path.is_empty() { Ok(fs.root_dir()) } else { fs.root_dir().open_dir(path).await };
    if let Ok(dir) = dir {
        reply.ok = true;
        let mut iter = dir.iter();
        let mut index = 0u16;
        while let Some(Ok(entry)) = iter.next().await {
            let name = entry.short_file_name_as_bytes();
            if name == b"." || name == b".." {
                continue;
            }
            if index < request.start_index {
                index += 1;
                continue;
            }
            if reply.count == FILE_LIST_PAGE_MAX {
                reply.has_more = true;
                break;
            }
            let mut e = EMPTY;
            let mut n = 0usize;
            match entry.long_file_name_as_ucs2_units() {
                Some(units) => {
                    for &u in units {
                        let Some(slot) = e.name.get_mut(n) else { break };
                        // Non-ASCII becomes '?': the protocol names are bytes.
                        *slot = if u < 0x80 { u as u8 } else { b'?' };
                        n += 1;
                    }
                }
                None => {
                    for &b in name {
                        let Some(slot) = e.name.get_mut(n) else { break };
                        *slot = b;
                        n += 1;
                    }
                }
            }
            e.name_len = n as u8;
            let k = name.len().min(e.short.len());
            if let (Some(d), Some(s)) = (e.short.get_mut(..k), name.get(..k)) {
                d.copy_from_slice(s);
            }
            e.short_len = k as u8;
            e.is_dir = entry.is_dir();
            e.size = entry.len() as u32;
            if let Some(slot) = reply.entries.get_mut(reply.count) {
                *slot = e;
            }
            reply.count += 1;
            index += 1;
        }
        reply.next_start_index = index;
    }
    REPLIES.send(reply).await;
}
