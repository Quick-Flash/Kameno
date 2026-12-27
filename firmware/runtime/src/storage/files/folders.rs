/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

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

pub type FatDir = embedded_fatfs::Dir<'static, crate::storage::card::FatStorage, embedded_fatfs::DefaultTimeProvider, embedded_fatfs::LossyOemCpConverter>;
pub(super) type FatFile = embedded_fatfs::File<'static, crate::storage::card::FatStorage, embedded_fatfs::DefaultTimeProvider, embedded_fatfs::LossyOemCpConverter>;
type FatEntry = embedded_fatfs::DirEntry<'static, crate::storage::card::FatStorage, embedded_fatfs::DefaultTimeProvider, embedded_fatfs::LossyOemCpConverter>;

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
