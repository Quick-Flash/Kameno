/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ZIPs stay on the phone or computer. Only extracted ROMs go to the frame.

mod disc;
pub use disc::disc;

use super::FileKind;
use std::io::{Cursor, Read};

pub fn is_zip(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("zip"))
}

/// MiB, matching GameSystem::rom_limit on the frame.
pub fn limit(name: &str) -> usize {
    match name.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "gba" => 32,
        "p8" | "png" => 1,
        _ => 8,
    }
}

/// Send each game before expanding the next. Never write archive paths to disk.
pub fn unpack(bytes: &[u8], mut send: impl FnMut(&str, &[u8], usize, usize) -> Result<(), String>) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("Cannot open ZIP: {e}"))?;
    let mut games = Vec::new();
    let mut names = std::collections::HashSet::new();
    for (index, path) in zip.file_names().enumerate() {
        let mut parts = path.rsplit(['/', '\\']);
        let Some(name) = parts.next() else { continue };
        if name.starts_with('.') || parts.any(|p| p == "__MACOSX") || FileKind::of(name) != Some(FileKind::Rom) || name.to_ascii_lowercase().ends_with(".cue") {
            continue;
        }
        // Match the frame's 64-byte FAT names before checking for collisions
        // and adding the files to a game group. Keep the whole cart suffix.
        let suffix = if name.to_ascii_lowercase().ends_with(".p8.png") { 7 } else { name.len() - name.rfind('.').ok_or("Missing extension")? };
        let (stem, ext) = name.split_at(name.len() - suffix);
        let stem: String = stem.bytes().take(64 - suffix).map(|b| {
            if b.is_ascii_alphanumeric() || b".-_ ',!".contains(&b) { char::from(b) } else { '_' }
        }).collect();
        let name = format!("{}{ext}", stem.trim_start_matches([' ', '.']));
        if !names.insert(name.to_ascii_lowercase()) {
            return Err(format!("Duplicate game name in ZIP: {name}"));
        }
        games.push((index, name));
    }
    if games.is_empty() {
        return Err("No supported games in ZIP".into());
    }
    for (n, (index, name)) in games.iter().enumerate() {
        let err = |e| format!("{name}: {e}");
        let file = zip.by_index(*index).map_err(|e| err(e.to_string()))?;
        let size = file.size();
        if !file.is_file() || size == 0 || size > (limit(name) * 1024 * 1024) as u64 {
            return Err(format!("{name}: empty or invalid ROM (maximum {} MB)", limit(name)));
        }
        let mut data = Vec::with_capacity(size as usize);
        file.take(size + 1).read_to_end(&mut data).map_err(|e| err(e.to_string()))?;
        if data.len() as u64 != size {
            return Err(format!("{name}: wrong size in ZIP"));
        }
        send(name, &data, n, games.len()).map_err(err)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

    fn archive(names: &[&str]) -> Vec<u8> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (i, name) in names.iter().enumerate() {
            let method = if i == 0 { CompressionMethod::Stored } else { CompressionMethod::Deflated };
            zip.start_file(*name, SimpleFileOptions::default().compression_method(method)).unwrap();
            zip.write_all(b"test ROM").unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn games_only() {
        let bytes = archive(&["games/One.SFC", "Two.smc", "note.txt", "cover.png", "__MACOSX/._One.SFC", "sub/Three.p8.png", "Four.nes"]);
        let mut games = Vec::new();
        unpack(&bytes, |name, data, n, count| {
            assert_eq!((n, count), (games.len(), 4));
            assert_eq!(data, b"test ROM");
            games.push(name.to_owned());
            Ok(())
        }).unwrap();
        assert_eq!(games, ["One.SFC", "Two.smc", "Three.p8.png", "Four.nes"]);
        assert!(is_zip("Games.ZIP"));
        assert_eq!(limit("game.GBA"), 32);
        assert_eq!(limit("game.SMC"), 8);
    }

    #[test]
    fn rejected_before_upload() {
        let mut corrupt = archive(&["one.sfc"]);
        let start = corrupt.windows(8).position(|w| w == b"test ROM").unwrap();
        corrupt[start] ^= 1;
        let mut huge = archive(&["huge.smc"]);
        let dir = huge.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        huge[dir + 24..dir + 28].copy_from_slice(&9_000_000u32.to_le_bytes());
        for bytes in [corrupt, huge, archive(&["README.txt"]), archive(&["a/x.nes", "b/X.NES"]), archive(&["a+.sfc", "a_.sfc"]), vec![0; 32]] {
            assert!(unpack(&bytes, |_, _, _, _| panic!("invalid game")).is_err());
        }
    }
}
