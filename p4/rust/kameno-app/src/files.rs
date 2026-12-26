/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SD card file service: directory listings for the protocol
//! (`FileListReq`) and photo uploads from the phone (HTTP, see `upload`).
//! The FAT filesystem is not `Sync`, so its owner (the SD task, see
//! `photo::run`) answers requests between slideshow steps.

use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::mutex::Mutex;
use embassy_time::{Duration, with_timeout};
use kameno_protocol::file_ops::{FILE_LIST_PAGE_MAX, FILE_NAME_MAX_LEN, FILE_PATH_MAX_LEN};

use crate::card::FatFs;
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
}

impl GameSystem {
    pub const fn rom_limit(self) -> u32 {
        match self {
            Self::Gba => 32 * 1024 * 1024,
            // A .p8 text cart with comments can exceed the 32 KiB image.
            Self::Pico8 => 1024 * 1024,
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
    /// An MP3 for the music player, `/MUSIC`.
    Music,
    /// A plain-text recipe, `/RECIPES`.
    Recipe,
    /// A playlist of songs (`.m3u`, one path in `/MUSIC` per line), `/MUSIC`.
    Playlist,
    /// An album of photos (`.album`, one path in `/PHOTOS` per line), `/PHOTOS`.
    Album,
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
            Kind::GameBoy | Kind::Nes | Kind::Gba | Kind::Pico8 | Kind::Snes | Kind::Group => "ROMS",
            Kind::Firmware => crate::update::DIR,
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
    ReadInto { path: LentPath, offset: u32, buf: SaveBuf },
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

/// A save file name: the ROM's name with `.sav` for its extension
/// (`Pokemon Crystal.sav`).
#[derive(Clone, Copy)]
pub struct SaveName {
    buf: [u8; UPLOAD_NAME_MAX],
    len: usize,
}

impl SaveName {
    /// From a ROM file name. Characters a FAT long name cannot hold become `_`.
    pub fn for_rom(rom: &[u8]) -> Option<Self> {
        Self::with_suffix(rom, b".sav")
    }

    /// From a ROM file name; GBA and SNES names include `.gba` or `.sfc` to avoid collisions.
    pub fn for_game(rom: &[u8], system: GameSystem) -> Option<Self> {
        match system {
            GameSystem::Gba | GameSystem::Snes => {
                let stem = rom
                    .iter()
                    .rposition(|&c| c == b'.')
                    .map_or(rom, |dot| rom.get(..dot).unwrap_or(rom));
                Self::from_stem(stem, if system == GameSystem::Gba { b".gba.sav" } else { b".sfc.sav" })
            }
            // Saved numbers (`cartdata`) of `name.p8.png` go to `name.p8.sav`.
            GameSystem::Pico8 => {
                let png = rom.len().checked_sub(4).and_then(|i| rom.get(i..)).is_some_and(|e| e.eq_ignore_ascii_case(b".png"));
                Self::from_stem(if png { rom.get(..rom.len() - 4).unwrap_or(rom) } else { rom }, b".sav")
            }
            GameSystem::Nes | GameSystem::GameBoy => Self::for_rom(rom),
        }
    }

    fn with_suffix(rom: &[u8], suffix: &[u8]) -> Option<Self> {
        let stem = rom
            .iter()
            .rposition(|&c| c == b'.')
            .map_or(rom, |dot| rom.get(..dot).unwrap_or(rom));
        Self::from_stem(stem, suffix)
    }

    fn from_stem(stem: &[u8], suffix: &[u8]) -> Option<Self> {
        if stem.is_empty() {
            return None;
        }
        let mut out = SaveName { buf: [0; UPLOAD_NAME_MAX], len: 0 };
        let room = UPLOAD_NAME_MAX - suffix.len();
        for (d, &c) in out.buf.iter_mut().zip(stem.iter().take(room)) {
            let ok = c.is_ascii_alphanumeric() || b" .-_()[]!&',+".contains(&c);
            *d = if ok { c } else { b'_' };
            out.len += 1;
        }
        out.buf.get_mut(out.len..out.len + suffix.len())?.copy_from_slice(suffix);
        out.len += suffix.len();
        Some(out)
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.buf.get(..self.len).unwrap_or(&[])).unwrap_or("save.sav")
    }

    /// The RTC clock-offset sidecar for a GBA save (`name.gba.rtc`).
    pub fn rtc_sidecar(&self) -> Option<Self> {
        self.gba_sidecar(b".gba.rtc")
    }

    /// The list of code a GBA game has used (`name.gba.jit`).
    pub fn code_sidecar(&self) -> Option<Self> {
        self.gba_sidecar(b".gba.jit")
    }

    fn gba_sidecar(&self, suffix: &[u8; 8]) -> Option<Self> {
        let mut sidecar = *self;
        let suffix_start = self.as_str().strip_suffix(".gba.sav")?.len();
        sidecar.buf.get_mut(suffix_start..self.len)?.copy_from_slice(suffix);
        Some(sidecar)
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

pub const PHOTOS_DIR: &str = "PHOTOS";
pub const MUSIC_DIR: &str = "MUSIC";
/// List files: a playlist in `/MUSIC`, an album in `/PHOTOS`, a group of
/// games in `/ROMS`. Each names
/// files in its folder, one path a line, so a file can be in many.
pub const LIST_EXT: [&[u8]; 3] = [b".m3u", b".album", b".group"];
pub const RECIPES_DIR: &str = "RECIPES";
/// Most tracks the player knows.
pub const MAX_TRACKS: usize = 256;

/// Longest album or playlist (folder) name.
pub const FOLDER_MAX: usize = 32;
/// Most albums or playlists listed.
pub const MAX_FOLDERS: usize = 16;

/// A folder inside `/PHOTOS` or `/MUSIC`: an album or a playlist. Empty is
/// the top folder itself.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Folder {
    bytes: [u8; FOLDER_MAX],
    len: u8,
}

impl Folder {
    pub const TOP: Self = Self { bytes: [0; FOLDER_MAX], len: 0 };

    /// A folder name from an upload: letters, digits, space, `-`, `_` and
    /// `.` kept (not leading spaces or dots), anything else dropped, cut to fit.
    pub fn from_name(name: &[u8]) -> Self {
        let mut f = Self::TOP;
        for &b in name {
            let keep = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_') || (matches!(b, b' ' | b'.') && f.len > 0);
            if let (true, Some(slot)) = (keep, f.bytes.get_mut(usize::from(f.len))) {
                *slot = b;
                f.len += 1;
            }
        }
        // FAT drops trailing spaces and dots.
        while f.len > 0 && matches!(f.bytes.get(usize::from(f.len) - 1), Some(b' ' | b'.')) {
            f.len -= 1;
        }
        f
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.bytes.get(..usize::from(self.len)).unwrap_or(&[])).unwrap_or("")
    }

    pub fn is_top(&self) -> bool {
        self.len == 0
    }

    /// A list file (`.m3u` playlist, `.album`, `.group`), not a folder.
    pub fn is_list(&self) -> bool {
        let b = self.as_str().as_bytes();
        LIST_EXT.iter().any(|ext| b.len() > ext.len() && b.get(b.len() - ext.len()..).is_some_and(|e| e.eq_ignore_ascii_case(ext)))
    }

    /// The name to show: a list file's without its extension.
    pub fn title(&self) -> &str {
        let name = self.as_str();
        match name.rsplit_once('.') {
            Some((stem, _)) if self.is_list() => stem,
            _ => name,
        }
    }

    /// The name zero-padded, as the settings keep it.
    pub fn padded(&self) -> [u8; FOLDER_MAX] {
        self.bytes
    }
}

/// The albums or playlists: the folders inside `/PHOTOS` or `/MUSIC`,
/// sorted by name, after the top folder itself when it holds files.
#[derive(Clone, Copy)]
pub struct Folders {
    pub names: [Folder; MAX_FOLDERS],
    pub count: usize,
}

impl Folders {
    pub const EMPTY: Self = Self { names: [Folder::TOP; MAX_FOLDERS], count: 0 };

    pub fn as_slice(&self) -> &[Folder] {
        self.names.get(..self.count).unwrap_or(&[])
    }

    /// The one after `current` (round), or the first.
    pub fn after(&self, current: &Folder) -> Option<Folder> {
        let all = self.as_slice();
        let next = all.iter().position(|f| f == current).map_or(0, |i| (i + 1) % all.len().max(1));
        all.get(next).copied()
    }

    /// Add `folder` (a new album or playlist) unless it is listed or full.
    pub fn add(&mut self, folder: Folder) {
        if self.as_slice().contains(&folder) {
            return;
        }
        let Some(slot) = self.names.get_mut(self.count) else { return };
        *slot = folder;
        self.count += 1;
        self.sort();
    }

    /// The top folder first, the others by name.
    fn sort(&mut self) {
        let count = self.count;
        self.names.get_mut(..count).unwrap_or(&mut []).sort_unstable_by(|a, b| b.is_top().cmp(&a.is_top()).then(by_name(a.as_str(), b.as_str())));
    }
}

pub fn by_name(a: &str, b: &str) -> core::cmp::Ordering {
    a.bytes().map(|c| c.to_ascii_lowercase()).cmp(b.bytes().map(|c| c.to_ascii_lowercase()))
}

pub type FatDir = embedded_fatfs::Dir<'static, crate::card::FatStorage, embedded_fatfs::DefaultTimeProvider, embedded_fatfs::LossyOemCpConverter>;
type FatFile = embedded_fatfs::File<'static, crate::card::FatStorage, embedded_fatfs::DefaultTimeProvider, embedded_fatfs::LossyOemCpConverter>;
type FatEntry = embedded_fatfs::DirEntry<'static, crate::card::FatStorage, embedded_fatfs::DefaultTimeProvider, embedded_fatfs::LossyOemCpConverter>;

/// An entry's long name when it is ASCII and fits `out`, else its 8.3 name.
/// Returns the length written.
pub fn entry_name(entry: &FatEntry, out: &mut [u8]) -> usize {
    let mut n = 0;
    let mut ascii = true;
    if let Some(units) = entry.long_file_name_as_ucs2_units() {
        ascii = units.len() <= out.len();
        for (slot, &u) in out.iter_mut().zip(units) {
            ascii &= u < 0x80;
            *slot = u as u8;
            n += 1;
        }
    }
    if n == 0 || !ascii {
        let short = entry.short_file_name_as_bytes();
        n = short.len().min(out.len());
        out.get_mut(..n).unwrap_or(&mut []).copy_from_slice(short.get(..n).unwrap_or(&[]));
    }
    n
}

/// The folders and the list files of `kind` in `dir` into `out` (sorted,
/// after the top folder when `top` says it holds files). Hidden and
/// system entries are left out.
pub async fn list_folders(dir: &FatDir, top: bool, kind: Kind, out: &mut Folders) {
    out.count = 0;
    if top && let Some(slot) = out.names.first_mut() {
        *slot = Folder::TOP;
        out.count = 1;
    }
    let mut iter = dir.iter();
    while let Some(entry) = iter.next().await {
        let Ok(entry) = entry else { break };
        if entry.attributes().intersects(embedded_fatfs::FileAttributes::HIDDEN | embedded_fatfs::FileAttributes::SYSTEM) {
            continue;
        }
        let mut name = [0u8; FOLDER_MAX];
        let n = entry_name(&entry, &mut name);
        if !entry.is_dir() && Kind::of(name.get(..n).unwrap_or(&[])) != Some(kind) {
            continue;
        }
        let folder = Folder::from_name(name.get(..n).unwrap_or(&[]));
        // `.`, `..`, and names that do not survive as typed.
        if folder.is_top() || folder.as_str().as_bytes() != name.get(..n).unwrap_or(&[]) {
            continue;
        }
        if let Some(slot) = out.names.get_mut(out.count) {
            *slot = folder;
            out.count += 1;
        }
    }
    out.sort();
}

/// A file's name: a track's in `/MUSIC`, or a game's in `/ROMS`.
#[derive(Clone, Copy)]
pub struct TrackName {
    bytes: [u8; UPLOAD_NAME_MAX],
    len: u8,
}

impl TrackName {
    pub const EMPTY: Self = Self { bytes: [0; UPLOAD_NAME_MAX], len: 0 };

    /// `name`, or `None` when it is too long.
    pub fn new(name: &[u8]) -> Option<Self> {
        let mut out = Self::EMPTY;
        out.bytes.get_mut(..name.len())?.copy_from_slice(name);
        out.len = name.len() as u8;
        Some(out)
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.bytes.get(..usize::from(self.len)).unwrap_or(&[])).unwrap_or("")
    }

    /// The song's name: its file's, without folder or extension.
    pub fn title(&self) -> &str {
        let name = self.as_str();
        let name = name.rsplit_once('/').map_or(name, |(_, file)| file);
        name.rsplit_once('.').map_or(name, |(stem, _)| stem)
    }
}

/// The MP3s of one playlist, sorted by name, and the playlists.
pub struct Tracks {
    pub names: [TrackName; MAX_TRACKS],
    pub count: usize,
    /// The playlist listed: the one asked for, or the first when that one
    /// is gone.
    pub playlist: Folder,
    pub playlists: Folders,
}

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
static REPLIES: Channel<CriticalSectionRawMutex, ListReply, 1> = Channel::new();
static SAVE_DONE: Channel<CriticalSectionRawMutex, bool, 1> = Channel::new();
static TRACKS_DONE: Channel<CriticalSectionRawMutex, bool, 1> = Channel::new();
static READ_INTO_DONE: Channel<CriticalSectionRawMutex, Result<(u32, usize), kameno_protocol::messages::ErrorCode>, 1> = Channel::new();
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

/// Fill `buf` from the save `name`; false if there is none of exactly that
/// size (a new game starts with blank save RAM).
pub async fn load_save(name: &SaveName, buf: &mut [u8]) -> bool {
    save_request(name, buf.as_mut_ptr(), buf.len(), false).await
}

/// Write `data` as the save `name`, replacing it.
pub async fn store_save(name: &SaveName, data: &[u8]) -> bool {
    save_request(name, data.as_ptr().cast_mut(), data.len(), true).await
}

/// Start writing a save and return without waiting for the card (a write
/// takes about a second, too long to stall a game). `data` must stay
/// untouched until [`save_finished`] reports the result.
pub async fn store_save_start(name: &SaveName, data: &[u8]) -> bool {
    if !READY.load(Ordering::Acquire) {
        return false;
    }
    REQUESTS.send(Request::Save { name: *name, buf: SaveBuf { ptr: data.as_ptr().cast_mut(), len: data.len() }, write: true }).await;
    true
}

/// The result of the save from [`store_save_start`], once the card is done.
pub fn save_finished() -> Option<bool> {
    SAVE_DONE.try_receive().ok()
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
    REQUESTS.send(Request::ReadInto { path: LentPath(path), offset, buf }).await;
    READ_INTO_DONE.receive().await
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

async fn save_request(name: &SaveName, ptr: *mut u8, len: usize, write: bool) -> bool {
    if !READY.load(Ordering::Acquire) {
        return false;
    }
    let _guard = CLIENT.lock().await;
    REQUESTS.send(Request::Save { name: *name, buf: SaveBuf { ptr, len }, write }).await;
    SAVE_DONE.receive().await
}

/// An upload in progress: send its data with [`Upload::write`], then
/// [`Upload::finish`].
pub struct Upload {
    _guard: embassy_sync::mutex::MutexGuard<'static, CriticalSectionRawMutex, ()>,
    /// Buffer being filled and its fill level.
    buf: usize,
    len: usize,
    /// It starts once it is stored.
    is_game: bool,
}

/// Start writing `/PHOTOS/<name>` (the folder by the name's kind), inside
/// `folder` there. `None` if no card is being served.
pub async fn upload(folder: Folder, name: &str) -> Option<Upload> {
    start_upload(folder, false, name).await
}

/// Start writing a recipe's picture, `/RECIPES/<name>` (a JPEG).
pub async fn upload_recipe_picture(name: &str) -> Option<Upload> {
    start_upload(Folder::TOP, true, name).await
}

async fn start_upload(folder: Folder, recipe: bool, name: &str) -> Option<Upload> {
    if !READY.load(Ordering::Acquire) || BUFFERS.load(Ordering::Acquire).is_null() {
        return None;
    }
    let guard = UPLOADER.lock().await;
    if !FREE_INIT.swap(true, Ordering::AcqRel) {
        for i in 0..BUFFERS_N {
            let _ = FREE.try_send(i);
        }
    }
    let mut name_buf = [0u8; UPLOAD_NAME_MAX];
    let n = name.len().min(UPLOAD_NAME_MAX);
    name_buf.get_mut(..n)?.copy_from_slice(name.as_bytes().get(..n)?);
    {
        let _one = CLIENT.lock().await;
        with_timeout(Duration::from_secs(3), REQUESTS.send(Request::Upload { name: name_buf, name_len: n, folder, recipe })).await.ok()?;
    }
    // Every buffer returns to FREE after each upload, so one is available.
    let buf = FREE.receive().await;
    let is_game = !recipe && Kind::of(name.as_bytes()).and_then(Kind::game).is_some();
    Some(Upload { _guard: guard, buf, len: 0, is_game })
}

impl Upload {
    /// Append `bytes` to the file.
    pub async fn write(&mut self, mut bytes: &[u8]) {
        while !bytes.is_empty() {
            // SAFETY: we own `self.buf` (taken from FREE).
            let dst = unsafe { buffer(self.buf) };
            let n = (CHUNK - self.len).min(bytes.len());
            if let (Some(d), Some(s)) = (dst.get_mut(self.len..self.len + n), bytes.get(..n)) {
                d.copy_from_slice(s);
            }
            self.len += n;
            bytes = bytes.get(n..).unwrap_or(&[]);
            if self.len == CHUNK {
                CHUNKS.send(Chunk { buf: self.buf, len: CHUNK, last: false }).await;
                self.buf = FREE.receive().await;
                self.len = 0;
            }
        }
    }

    /// Room left in the current buffer: reading straight into it saves a copy.
    pub fn spare(&mut self) -> &mut [u8] {
        // SAFETY: we own `self.buf`.
        unsafe { buffer(self.buf) }.get_mut(self.len..).unwrap_or(&mut [])
    }

    /// Mark `n` bytes of [`Upload::spare`] as written.
    pub async fn commit(&mut self, n: usize) {
        self.len = (self.len + n).min(CHUNK);
        if self.len == CHUNK {
            CHUNKS.send(Chunk { buf: self.buf, len: CHUNK, last: false }).await;
            self.buf = FREE.receive().await;
            self.len = 0;
        }
    }

    /// Finish the file; true if it was stored.
    pub async fn finish(self) -> bool {
        if self.is_game {
            // It may not fit beside the running game. The card's task saves that one, so not after the last piece.
            crate::games::stop().await;
        }
        CHUNKS.send(Chunk { buf: self.buf, len: self.len, last: true }).await;
        UPLOAD_RESULT.receive().await
    }

    /// Abandon the file (connection lost): the owner deletes it.
    pub async fn abort(self) {
        CHUNKS.send(Chunk { buf: self.buf, len: ABORT, last: true }).await;
        let _ = UPLOAD_RESULT.receive().await;
    }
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
        *OPEN_VIDEO.lock().await = None;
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
            crate::music::rescan();
            let in_album = match &op {
                FileOp::Delete(path) | FileOp::Mkdir(path) => path.in_albums(),
                FileOp::Rename(from, to) => from.in_albums() || to.in_albums(),
            };
            OP_DONE.send(serve_op(fs, op).await).await;
            if in_album {
                crate::photo::reindex();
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
        Request::ReadInto { path, offset, buf } => {
            // SAFETY: the requester lent the path and `len` bytes at `ptr`,
            // and waits for READ_INTO_DONE before using them again.
            let (path, data) = unsafe { (&*path.0, core::slice::from_raw_parts_mut(buf.ptr, buf.len)) };
            READ_INTO_DONE
                .send(match busy(path) {
                    true => Err(kameno_protocol::messages::ErrorCode::FileNotFound),
                    false => serve_read_into(fs, path, offset, data).await,
                })
                .await;
            Served::Nothing
        }
    }
}

async fn serve_tracks(fs: &'static FatFs, playlist: Folder, out: &mut Tracks) -> bool {
    out.count = 0;
    out.playlists.count = 0;
    let Ok(music) = fs.root_dir().open_dir(MUSIC_DIR).await else { return true };
    let top = list_tracks(&music, Kind::Music, &mut *out).await > 0;
    list_folders(&music, top, Kind::Playlist, &mut out.playlists).await;
    let playlists = out.playlists.as_slice();
    out.playlist = if playlists.contains(&playlist) { playlist } else { playlists.first().copied().unwrap_or(Folder::TOP) };
    if out.playlist.is_list() {
        out.count = 0;
        let (names, count) = (&mut out.names, &mut out.count);
        read_lines(&music, out.playlist.as_str(), |line| {
            if Kind::of(line) == Some(Kind::Music)
                && line.len() <= UPLOAD_NAME_MAX
                && let Some(slot) = names.get_mut(*count)
            {
                slot.bytes.get_mut(..line.len()).unwrap_or(&mut []).copy_from_slice(line);
                slot.len = line.len() as u8;
                *count += 1;
            }
            *count < MAX_TRACKS
        })
        .await;
    } else if !out.playlist.is_top() {
        out.count = 0;
        if let Ok(dir) = music.open_dir(out.playlist.as_str()).await {
            list_tracks(&dir, Kind::Music, out).await;
        }
    }
    true
}

/// Each path in the list file `name` in `dir`, in order, while `each`
/// returns true: lines trimmed, without blank lines, `#` comments (M3U's
/// `#EXTINF` too), a leading `./` or lines too long to be a path. False
/// when the file cannot be read.
pub async fn read_lines(dir: &FatDir, name: &str, mut each: impl FnMut(&[u8]) -> bool) -> bool {
    use embedded_io_async::Read;
    let Ok(mut file) = dir.open_file(name).await else { return false };
    let mut buf = [0u8; FILE_PATH_MAX_LEN * 2];
    // Bytes held; whether the line being read was too long (dropped).
    let (mut len, mut skip) = (0usize, false);
    loop {
        let n = match file.read(buf.get_mut(len..).unwrap_or(&mut [])).await {
            Ok(n) => n,
            Err(_) => return false,
        };
        len += n;
        let mut start = 0;
        while let Some(nl) = buf.get(start..len).and_then(|b| b.iter().position(|&c| c == b'\n')) {
            let line = buf.get(start..start + nl).unwrap_or(&[]);
            if !core::mem::take(&mut skip) && let Some(path) = list_line(line) && !each(path) {
                return true;
            }
            start += nl + 1;
        }
        if n == 0 {
            if let (false, Some(path)) = (skip, list_line(buf.get(start..len).unwrap_or(&[]))) {
                each(path);
            }
            return true;
        }
        buf.copy_within(start..len, 0);
        len -= start;
        if len == buf.len() {
            (len, skip) = (0, true);
        }
    }
}

/// A list file's line as a path, or `None` for a blank line or a comment.
pub fn list_line(line: &[u8]) -> Option<&[u8]> {
    let line = line.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(line).trim_ascii();
    let line = line.strip_prefix(b"./").unwrap_or(line);
    (!line.is_empty() && !line.starts_with(b"#")).then_some(line)
}

/// The files of `kind` in `dir` into `out`, sorted; returns how many.
async fn list_tracks(dir: &FatDir, kind: Kind, out: &mut Tracks) -> usize {
    out.count = 0;
    let mut iter = dir.iter();
    while let Some(entry) = iter.next().await {
        let Ok(entry) = entry else { break };
        if entry.is_dir() || out.count == MAX_TRACKS {
            continue;
        }
        let mut name = TrackName { bytes: [0; UPLOAD_NAME_MAX], len: 0 };
        let n = entry_name(&entry, &mut name.bytes);
        name.len = n as u8;
        if Kind::of(name.bytes.get(..n).unwrap_or(&[])) == Some(kind)
            && let Some(slot) = out.names.get_mut(out.count)
        {
            *slot = name;
            out.count += 1;
        }
    }
    let count = out.count;
    out.names.get_mut(..count).unwrap_or(&mut []).sort_unstable_by(|a, b| by_name(a.as_str(), b.as_str()));
    count
}

async fn serve_read_into(fs: &'static FatFs, path: &Path, offset: u32, data: &mut [u8]) -> Result<(u32, usize), kameno_protocol::messages::ErrorCode> {
    use embedded_io_async::{Read, Seek, SeekFrom};
    use kameno_protocol::messages::ErrorCode;
    let name = path.as_str().ok_or(ErrorCode::PathTooLong)?;
    let mut kept = OPEN_VIDEO.lock().await;
    let video = Kind::of(name.as_bytes()) == Some(Kind::Video);
    let open = if video { kept.take().filter(|open| open.path.as_str() == Some(name)) } else { None };
    let (mut file, total, at) = match open {
        Some(open) => (open.file, open.total, open.at),
        None => {
            let mut file = fs.root_dir().open_file(name).await.map_err(|_| ErrorCode::FileNotFound)?;
            let total = file.seek(SeekFrom::End(0)).await.map_err(|_| ErrorCode::StorageFailed)? as u32;
            (file, total, total)
        }
    };
    let start = offset.min(total);
    if start != at {
        file.seek(SeekFrom::Start(u64::from(start))).await.map_err(|_| ErrorCode::StorageFailed)?;
    }
    let want = data.len().min((total - start) as usize);
    let mut len = 0;
    while len < want {
        match file.read(data.get_mut(len..want).unwrap_or(&mut [])).await {
            Ok(0) => break,
            Ok(n) => len += n,
            Err(_) => return Err(ErrorCode::StorageFailed),
        }
    }
    if video {
        *kept = Some(OpenVideo { path: *path, file, total, at: start + len as u32 });
    }
    Ok((total, len))
}

/// The video being read, kept open: finding a place in a large file walks
/// its whole cluster chain, too long to do for each block.
struct OpenVideo {
    path: Path,
    file: FatFile,
    total: u32,
    at: u32,
}

// SAFETY: only the SD owner task uses it.
unsafe impl Send for OpenVideo {}

static OPEN_VIDEO: Mutex<CriticalSectionRawMutex, Option<OpenVideo>> = Mutex::new(None);

/// A file being uploaded: the owner writes it piece by piece, between its
/// other work.
pub struct Writing {
    name: [u8; UPLOAD_NAME_MAX],
    name_len: usize,
    folder: Folder,
    kind: Kind,
    recipe: bool,
    dir: Option<FatDir>,
    file: Option<FatFile>,
    image: Option<app_image::Verifier>,
    /// Where it goes: nothing else may touch it meanwhile.
    path: Option<Path>,
    size: u32,
    ok: bool,
}

async fn begin_upload(fs: &'static FatFs, name: [u8; UPLOAD_NAME_MAX], name_len: usize, folder: Folder, recipe: bool) -> Writing {
    let text = core::str::from_utf8(name.get(..name_len).unwrap_or(&[])).unwrap_or("");
    let kind = Kind::of(text.as_bytes()).unwrap_or(Kind::Photo);
    // Firmware is checked as it is written and always staged under one name.
    let image = (kind == Kind::Firmware).then(|| app_image::Verifier::new(platform::ota::update_capacity()));
    let text = if image.is_some() { crate::update::IMAGE } else { text };
    // Albums, playlists and the carts that a PICO-8 game loads: other
    // kinds go to their folder.
    let folder = if matches!(kind, Kind::Photo | Kind::Video | Kind::Music | Kind::Pico8) && !recipe { folder } else { Folder::TOP };
    // A recipe's picture goes next to the recipe.
    let recipe = recipe && kind == Kind::Photo;
    let top = match kind {
        _ if recipe => RECIPES_DIR,
        _ => kind.dir(),
    };
    let mut dir = match fs.root_dir().open_dir(top).await {
        Ok(d) => Some(d),
        Err(_) => fs.root_dir().create_dir(top).await.ok(),
    };
    if !folder.is_top() && let Some(parent) = dir.take() {
        dir = match parent.open_dir(folder.as_str()).await {
            Ok(d) => Some(d),
            Err(_) => parent.create_dir(folder.as_str()).await.ok(),
        };
    }
    let mut file = match dir.as_ref() {
        Some(dir) => dir.create_file(text).await.ok(),
        None => None,
    };
    if let Some(f) = file.as_mut() {
        // An existing file of that name is replaced.
        let _ = f.truncate().await;
    }
    let path = Path::join(&[top, folder.as_str(), text]);
    let ok = file.is_some();
    Writing { name, name_len, folder, kind, recipe, dir, file, image, path, size: 0, ok }
}

impl Writing {
    /// Whether `path` is the file being written: neither the old one nor
    /// yet the new one.
    fn is_at(&self, path: &Path) -> bool {
        self.path.as_ref().and_then(Path::as_str).zip(path.as_str()).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
    }

    /// Write the next piece. The last one finishes the file.
    pub async fn write(&mut self, chunk: Chunk) -> Option<Served> {
        use embedded_io_async::Write;
        if chunk.len == ABORT {
            let _ = FREE.try_send(chunk.buf);
            return Some(self.finish(true).await);
        }
        // SAFETY: the uploader handed `chunk.buf` over and takes it back
        // only from FREE, after this write.
        let data = unsafe { buffer(chunk.buf) }.get(..chunk.len).unwrap_or(&[]);
        if let (true, Some(f)) = (self.ok, self.file.as_mut()) {
            self.ok = f.write_all(data).await.is_ok();
            self.size += chunk.len as u32;
        }
        if let Some(image) = self.image.as_mut() {
            image.update(data);
        }
        let _ = FREE.try_send(chunk.buf);
        if chunk.last { Some(self.finish(false).await) } else { None }
    }

    async fn finish(&mut self, aborted: bool) -> Served {
        use embedded_io_async::Write;
        let Self { name, name_len, folder, kind, recipe, size, .. } = *self;
        let (dir, image, mut ok) = (self.dir.take(), self.image.take(), self.ok);
        let text = if image.is_some() { crate::update::IMAGE } else { core::str::from_utf8(name.get(..name_len).unwrap_or(&[])).unwrap_or("") };
        if let Some(mut f) = self.file.take() {
            ok &= f.flush().await.is_ok();
        }
        if let (Some(image), false, true) = (image, aborted, ok) {
            match image.finish(platform::ota::chip_revision(), &app_image::UPDATE_KEY) {
                Ok(_) => {
                    // The rescue app installs only what this marker announces.
                    ok = match dir.as_ref() {
                        Some(dir) => dir.create_file(crate::update::PENDING).await.is_ok(),
                        None => false,
                    };
                }
                Err(e) => {
                    log::warn!("update: rejected uploaded image: {:?}", e);
                    ok = false;
                }
            }
        }
        if (aborted || !ok) && let Some(dir) = dir.as_ref() {
            let _ = dir.remove(text).await;
        }
        let stored = ok && !aborted && size > 0;
        // What was read ahead may be of the old file.
        *READ_CACHE.lock().await = None;
        UPLOAD_RESULT.send(stored).await;
        if stored && !recipe { Served::Uploaded { name, name_len, folder, size, kind } } else { Served::Nothing }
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

/// Bytes the card is read in for protocol reads: a download asks for
/// `READ_MAX` at a time, and opening and seeking the file for each would
/// walk its cluster chain every time.
const READ_AHEAD: usize = 32 * 1024;

/// The last `READ_AHEAD` block read for the protocol (only the SD owner
/// task uses it).
struct ReadAhead {
    path: Path,
    start: u32,
    total: u32,
    len: usize,
    data: alloc::boxed::Box<ReadBlock>,
}

/// Aligned to PSRAM's 128-byte cache line, so the SD driver reads straight
/// into it in the largest steps.
#[repr(C, align(128))]
pub struct ReadBlock([u8; READ_AHEAD]);

impl ReadBlock {
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

static READ_CACHE: Mutex<CriticalSectionRawMutex, Option<ReadAhead>> = Mutex::new(None);

async fn serve_read(fs: &'static FatFs, path: &Path, offset: u32) -> Result<ReadReply, kameno_protocol::messages::ErrorCode> {
    use embedded_io_async::{Read, Seek, SeekFrom};
    use kameno_protocol::messages::ErrorCode;
    let mut cache = READ_CACHE.lock().await;
    let hit = cache.as_ref().is_some_and(|c| {
        c.path.bytes.get(..c.path.len) == path.bytes.get(..path.len)
            && (offset >= c.total
                || (offset >= c.start && offset + (c.total - offset).min(READ_MAX as u32) <= c.start + c.len as u32))
    });
    if !hit {
        let name = path.as_str().ok_or(ErrorCode::PathTooLong)?;
        let mut file = fs.root_dir().open_file(name).await.map_err(|_| ErrorCode::FileNotFound)?;
        let total = file.seek(SeekFrom::End(0)).await.map_err(|_| ErrorCode::StorageFailed)? as u32;
        // Whole sectors, so the card reads straight into the block.
        let start = offset.min(total) & !511;
        file.seek(SeekFrom::Start(u64::from(start))).await.map_err(|_| ErrorCode::StorageFailed)?;
        let data = match cache.take() {
            Some(old) => old.data,
            // SAFETY: all-zero bytes are a valid `ReadBlock`.
            None => unsafe { alloc::boxed::Box::<ReadBlock>::new_zeroed().assume_init() },
        };
        let mut block = ReadAhead { path: *path, start, total, len: 0, data };
        let want = READ_AHEAD.min((total - start) as usize);
        while block.len < want {
            match file.read(block.data.0.get_mut(block.len..want).unwrap_or(&mut [])).await {
                Ok(0) => break,
                Ok(n) => block.len += n,
                Err(_) => return Err(ErrorCode::StorageFailed),
            }
        }
        *cache = Some(block);
    }
    let block = cache.as_ref().ok_or(ErrorCode::StorageFailed)?;
    let mut reply = ReadReply { total: block.total, len: 0, data: [0; READ_MAX] };
    if offset < block.total {
        let from = (offset - block.start) as usize;
        let part = block.data.0.get(from..block.len).unwrap_or(&[]);
        reply.len = part.len().min(READ_MAX);
        reply.data.get_mut(..reply.len).unwrap_or(&mut []).copy_from_slice(part.get(..reply.len).unwrap_or(&[]));
    }
    Ok(reply)
}

async fn read_save(fs: &'static FatFs, name: &str, data: &mut [u8]) -> bool {
    let Ok(dir) = fs.root_dir().open_dir("ROMS").await else { return false };
    if is_recoverable_save(name) {
        if read_exact_save(&dir, name, data).await {
            return true;
        }
        let Some((_, backup)) = recovery_names(name) else { return false };
        return read_exact_save(&dir, backup.as_str(), data).await;
    }
    read_exact_save(&dir, name, data).await
}

type SaveDir<'a> = embedded_fatfs::Dir<'a, crate::card::FatStorage, embedded_fatfs::DefaultTimeProvider, embedded_fatfs::LossyOemCpConverter>;

async fn read_exact_save(dir: &SaveDir<'_>, name: &str, data: &mut [u8]) -> bool {
    use embedded_io_async::Read;
    let Ok(mut file) = dir.open_file(name).await else { return false };
    let mut pos = 0;
    while pos < data.len() {
        match file.read(data.get_mut(pos..).unwrap_or(&mut [])).await {
            Ok(0) | Err(_) => break,
            Ok(n) => pos += n,
        }
    }
    let mut probe = [0u8; 1];
    pos == data.len() && matches!(file.read(&mut probe).await, Ok(0))
}

async fn write_save(fs: &'static FatFs, name: &str, data: &[u8]) -> bool {
    let Ok(dir) = fs.root_dir().open_dir("ROMS").await else { return false };
    if is_recoverable_save(name) {
        return write_staged_save(&dir, name, data).await;
    }
    write_plain_save(&dir, name, data).await
}

async fn write_plain_save(dir: &SaveDir<'_>, name: &str, data: &[u8]) -> bool {
    use embedded_io_async::Write;
    let Ok(mut file) = dir.create_file(name).await else { return false };
    file.truncate().await.is_ok() && file.write_all(data).await.is_ok() && file.flush().await.is_ok()
}

fn is_recoverable_save(name: &str) -> bool {
    name.ends_with(".gba.sav") || name.ends_with(".gba.rtc")
}

struct SiblingSaveName {
    bytes: [u8; UPLOAD_NAME_MAX],
    len: usize,
}

impl SiblingSaveName {
    fn as_str(&self) -> &str {
        core::str::from_utf8(self.bytes.get(..self.len).unwrap_or(&[])).unwrap_or("")
    }
}

fn sibling_save_name(name: &str, suffix: &[u8]) -> Option<SiblingSaveName> {
    let prefix = name.get(..name.rfind('.')?)?.as_bytes();
    let len = prefix.len().checked_add(suffix.len())?;
    let mut result = SiblingSaveName { bytes: [0; UPLOAD_NAME_MAX], len };
    result.bytes.get_mut(..prefix.len())?.copy_from_slice(prefix);
    result.bytes.get_mut(prefix.len()..len)?.copy_from_slice(suffix);
    Some(result)
}

async fn save_has_exact_len(dir: &SaveDir<'_>, name: &str, expected: usize) -> bool {
    use embedded_io_async::Read;
    let Ok(mut file) = dir.open_file(name).await else { return false };
    let mut total = 0usize;
    let mut scratch = [0u8; 128];
    loop {
        match file.read(&mut scratch).await {
            Ok(0) => return total == expected,
            Ok(n) => {
                total = total.saturating_add(n);
                if total > expected {
                    return false;
                }
            }
            Err(_) => return false,
        }
    }
}

async fn remove_save_if_present(dir: &SaveDir<'_>, name: &str) -> bool {
    if dir.open_file(name).await.is_ok() {
        dir.remove(name).await.is_ok()
    } else {
        true
    }
}

fn recovery_names(name: &str) -> Option<(SiblingSaveName, SiblingSaveName)> {
    let (temp_ext, backup_ext) = if name.ends_with(".gba.sav") {
        (b".tmp" as &[u8], b".bak" as &[u8])
    } else if name.ends_with(".gba.rtc") {
        (b".rtm" as &[u8], b".rbk" as &[u8])
    } else {
        return None;
    };
    Some((sibling_save_name(name, temp_ext)?, sibling_save_name(name, backup_ext)?))
}

async fn write_staged_save(dir: &SaveDir<'_>, name: &str, data: &[u8]) -> bool {
    let Some((temp, backup)) = recovery_names(name) else { return false };

    // Finish an earlier fully flushed stage before replacing it. This also
    // repairs the window after main -> backup if power failed before promotion.
    if save_has_exact_len(dir, temp.as_str(), data.len()).await
        && !promote_gba_stage(dir, name, temp.as_str(), backup.as_str(), data.len()).await
    {
        return false;
    }

    use embedded_io_async::Write;
    let staged = {
        let Ok(mut file) = dir.create_file(temp.as_str()).await else { return false };
        file.truncate().await.is_ok()
            && file.write_all(data).await.is_ok()
            && file.flush().await.is_ok()
    };
    staged && promote_gba_stage(dir, name, temp.as_str(), backup.as_str(), data.len()).await
}

async fn promote_gba_stage(dir: &SaveDir<'_>, name: &str, temp: &str, backup: &str, expected: usize) -> bool {
    if !save_has_exact_len(dir, temp, expected).await {
        return false;
    }
    let main_valid = save_has_exact_len(dir, name, expected).await;
    if main_valid {
        // The main file is verified before it can replace any existing backup.
        if !remove_save_if_present(dir, backup).await
            || dir.rename(name, dir, backup).await.is_err()
        {
            return false;
        }
    } else if !remove_save_if_present(dir, name).await {
        // A valid backup, if present, remains untouched when main is truncated.
        return false;
    }
    dir.rename(temp, dir, name).await.is_ok()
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
