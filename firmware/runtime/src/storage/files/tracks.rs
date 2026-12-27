/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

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

pub(super) async fn serve_tracks(fs: &'static FatFs, playlist: Folder, out: &mut Tracks) -> bool {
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
