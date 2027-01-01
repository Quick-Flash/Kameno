/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use chd::{Chd, metadata::Metadata};
use std::fs::File;
use std::io::{self, Read};

const SECTOR: usize = 2352;
const FRAME: usize = 2448;

pub struct Disc {
    chd: Chd<File>,
    compressed: Vec<u8>,
    hunk: Vec<u8>,
    next: u32,
    offset: usize,
    remaining: usize,
}

impl Read for Disc {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let mut written = 0;
        while written < out.len() && self.remaining > 0 {
            if self.offset == self.hunk.len() {
                self.chd.hunk(self.next).and_then(|mut h| h.read_hunk_in(&mut self.compressed, &mut self.hunk))
                    .map_err(io::Error::other)?;
                self.next += 1;
                self.offset = 0;
            }
            let count = (SECTOR - self.offset % FRAME).min(out.len() - written).min(self.remaining);
            out[written..written + count].copy_from_slice(&self.hunk[self.offset..self.offset + count]);
            self.offset += count;
            if self.offset % FRAME == SECTOR {
                self.offset += FRAME - SECTOR;
            }
            written += count;
            self.remaining -= count;
        }
        Ok(written)
    }
}

pub struct Game {
    pub disc: Disc,
    pub size: u64,
    pub image: String,
    pub cue: String,
    pub sheet: String,
}

pub fn disc(file: File, name: &str) -> Result<Game, String> {
    let mut chd = Chd::open(file, None).map_err(|e| format!("Cannot open CHD: {e}"))?;
    let header = chd.header();
    let hunk_size = header.hunk_size() as usize;
    if header.unit_bytes() as usize != FRAME || hunk_size == 0 || hunk_size > 1024 * 1024 || !hunk_size.is_multiple_of(FRAME) {
        return Err("Invalid CD hunk size".into());
    }
    let units = header.unit_count();
    let metadata = Vec::<Metadata>::try_from(chd.metadata_refs()).map_err(|e| e.to_string())?;
    let mut tracks = metadata.iter().filter(|m| matches!(&m.metatag.to_be_bytes(), b"CHT2" | b"CHTR"));
    let track = tracks.next().ok_or("Missing CD track")?;
    let text = std::str::from_utf8(&track.value).map_err(|e| e.to_string())?.trim_end_matches('\0');
    if tracks.next().is_some() || !text.starts_with("TRACK:1 TYPE:MODE2_RAW ") ||
        text.split_whitespace().any(|s| s.starts_with("PREGAP:") && s != "PREGAP:0") {
        return Err("Choose a single-track MODE2/2352 PS1 CHD without pregap".into());
    }
    let frames = text.split_whitespace().find_map(|s| s.strip_prefix("FRAMES:")?.parse::<usize>().ok()).ok_or("Missing sector count")?;
    if frames == 0 || frames > 850 * 1024 * 1024 / SECTOR || (frames as u64).next_multiple_of(4) != units {
        return Err("Invalid CD sector count".into());
    }
    let stem: String = name.rsplit_once('.').ok_or("Missing extension")?.0.chars()
        .filter(|c| c.is_ascii_alphanumeric() || ".-_ ".contains(*c)).take(60).collect();
    let stem = stem.trim_matches([' ', '.']);
    if stem.is_empty() {
        return Err("Choose a game name".into());
    }
    let image = format!("{stem}.img");
    let cue = format!("{stem}.cue");
    let sheet = format!("FILE \"{image}\" BINARY\n  TRACK 01 MODE2/2352\n    INDEX 01 00:00:00\n");
    let remaining = frames * SECTOR;
    let disc = Disc { chd, compressed: Vec::new(), hunk: vec![0; hunk_size], next: 0, offset: hunk_size, remaining };
    Ok(Game { disc, size: remaining as u64, image, cue, sheet })
}
