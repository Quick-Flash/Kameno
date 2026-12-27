/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Playlists (`.m3u` in `MUSIC`), albums (`.album` in `PHOTOS`) and game
//! groups (`.group` in `ROMS`): text files that name files in their folder,
//! one path a line, so one song, photo or game can be in many. The frame reads them the same way (`read_lines`
//! in `kameno-app`'s `files`).

/// A playlist's extension.
pub const PLAYLIST: &str = ".m3u";
/// An album's extension.
pub const ALBUM: &str = ".album";
/// A game group's extension.
pub const GROUP: &str = ".group";
/// Longest list file name the frame lists (its folder names hold 32).
const NAME_MAX: usize = 32;

/// The paths a list names, in order: blank lines and `#` comments left out.
pub fn parse(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| l.trim_start_matches('\u{feff}').trim())
        .map(|l| l.strip_prefix("./").unwrap_or(l))
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::from)
        .collect()
}

/// As a file.
pub fn text(paths: &[String]) -> String {
    paths.iter().map(|p| format!("{p}\n")).collect()
}

/// `paths` with `names` at its end, or without them (case ignored).
pub fn changed(mut paths: Vec<String>, names: &[String], add: bool) -> Vec<String> {
    paths.retain(|path| !names.iter().any(|n| n.eq_ignore_ascii_case(path)));
    if add {
        paths.extend(names.iter().cloned());
    }
    paths
}

/// The file for a list called `name`: letters, digits, spaces and `-_`
/// kept, cut to fit the frame, then `ext`. `None` when nothing is left.
pub fn file_name(name: &str, ext: &str) -> Option<String> {
    let kept: String = name.trim().chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_')).take(NAME_MAX - ext.len()).collect();
    let kept = kept.trim();
    (!kept.is_empty()).then(|| format!("{kept}{ext}"))
}

/// A list file's name to show: without its extension.
pub fn title(file: &str) -> &str {
    file.rsplit_once('.').map_or(file, |(stem, _)| stem)
}

/// Whether `file` is a list with extension `ext` (case ignored).
pub fn is(file: &str, ext: &str) -> bool {
    file.len() > ext.len() && file.get(file.len() - ext.len()..).is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

/// Whether the frame takes the folder `name` as an album or playlist
/// (`Folder::from_name` in `kameno-app`'s `files`).
pub fn is_folder(name: &str) -> bool {
    name.len() <= NAME_MAX
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ' ' | '.'))
        && !name.starts_with(['.', ' '])
        && !name.ends_with(['.', ' '])
        && !name.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes() {
        let paths = parse("\u{feff}#EXTM3U\r\n#EXTINF:123,Song\r\n./Silent Night.mp3\r\n\r\nChristmas/Jingle.mp3\n");
        assert_eq!(paths, ["Silent Night.mp3", "Christmas/Jingle.mp3"]);
        assert_eq!(parse(&text(&paths)), paths);
    }

    #[test]
    fn puts_in_and_takes_out() {
        let list = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let old = list(&["A.jpg", "b.jpg"]);
        assert_eq!(changed(old.clone(), &list(&["a.JPG", "c.jpg"]), true), ["b.jpg", "a.JPG", "c.jpg"]);
        assert_eq!(changed(old, &list(&["B.jpg"]), false), ["A.jpg"]);
    }

    #[test]
    fn names() {
        assert_eq!(file_name(" Kids & dogs! ", ALBUM).as_deref(), Some("Kids  dogs.album"));
        assert_eq!(file_name("A very long playlist name that goes on", PLAYLIST).as_deref(), Some("A very long playlist name th.m3u"));
        assert_eq!(file_name("!!", PLAYLIST), None);
        assert_eq!(title("Kids.album"), "Kids");
        assert!(is("Road trip.M3U", PLAYLIST));
        assert!(!is(".m3u", PLAYLIST));
        assert!(is_folder("Temples 2025") && !is_folder("..") && !is_folder(""));
    }
}
