/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A photographed recipe, read and sorted on this device by two language
//! models (both Apache-2.0): LightOnOCR-3 writes down what is on each photo,
//! Qwen3.5 says what each line is. They are downloaded once; the photos go
//! nowhere.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use image::DynamicImage;
use sha2::{Digest, Sha256};

use super::ai::{self, Eyes, Model, Text, Words};
use super::recipe::{Recipe, unmarked};
use super::sort::{self, Doubt, Kind, Unsure, mark, marks, plain};

struct File {
    name: &'static str,
    url: &'static str,
    size: u64,
    sha256: &'static str,
}

const EYES: File = File {
    name: "recipe-eyes-1.gguf",
    url: "https://huggingface.co/prithivMLmods/LightOnOCR-3-0.8B-GGUF/resolve/f611481b26ba00d786491c9681c33d14a21c4835/LightOnOCR-3-0.8B.mmproj-q8_0.gguf",
    size: 115_923_776,
    sha256: "a8b9b3b01b6c780747b48e0807ef5b753c54f27aa4c23962c3c7d5ace2ed0233",
};
const READER: File = File {
    name: "recipe-reader-1.gguf",
    url: "https://huggingface.co/prithivMLmods/LightOnOCR-3-0.8B-GGUF/resolve/f611481b26ba00d786491c9681c33d14a21c4835/LightOnOCR-3-0.8B.Q4_K_M.gguf",
    size: 529_297_504,
    sha256: "290ba9b31716a00dc1cbe1555a2776109f21ae3f4f5c177a2b543c9bc3eab12a",
};
const SORTER: File = File {
    name: "recipe-sorter-1.gguf",
    url: "https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve/f6d5376be1edb4d416d56da11e5397a961aca8ae/Qwen3.5-2B-Q4_K_M.gguf",
    size: 1_280_835_840,
    sha256: "aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223",
};
const FILES: [&File; 3] = [&EYES, &READER, &SORTER];
const DOWNLOAD: u64 = EYES.size + READER.size + SORTER.size;
/// To download, GB.
pub const DOWNLOAD_GB: f64 = DOWNLOAD as f64 / 1e9;

fn path(dir: &Path, file: &File) -> PathBuf {
    dir.join(file.name)
}

fn have(dir: &Path, file: &File) -> bool {
    std::fs::metadata(path(dir, file)).is_ok_and(|m| m.len() == file.size)
}

/// Whether the models are on this device.
pub fn ready(dir: &Path) -> bool {
    FILES.iter().all(|f| have(dir, f))
}

/// Download the models into `dir`, those not there yet. `progress` gets the
/// share done and says whether to go on.
pub fn download(dir: &Path, progress: impl Fn(f64) -> bool) -> Result<(), String> {
    // The reader of earlier versions.
    for old in ["ocr-lines-v6.onnx", "ocr-text-v6.onnx"] {
        let _ = std::fs::remove_file(dir.join(old));
    }
    let mut done = 0;
    for file in FILES {
        if !have(dir, file) {
            fetch(dir, file, |got| progress((done + got) as f64 / DOWNLOAD as f64)).map_err(|e| format!("Could not download the reader: {e}. Try again to go on with it"))?;
        }
        done += file.size;
    }
    Ok(())
}

/// Download `file`, from where an earlier try ended.
fn fetch(dir: &Path, file: &File, progress: impl Fn(u64) -> bool) -> Result<(), String> {
    let text = |e: std::io::Error| e.to_string();
    // Written beside, then renamed: a cut-off download never looks complete.
    let part = dir.join(format!("{}.part", file.name));
    let mut to = std::fs::File::options().create(true).append(true).open(&part).map_err(text)?;
    let mut got = to.metadata().map_err(text)?.len();
    if got < file.size {
        let answer = ureq::get(file.url).header("Range", format!("bytes={got}-")).call().map_err(|e| e.to_string())?;
        if answer.status() != 206 {
            to.set_len(0).map_err(text)?;
            got = 0;
        }
        let mut from = answer.into_body().into_reader().take(file.size - got + 1);
        let mut buf = vec![0; 256 * 1024];
        loop {
            let n = from.read(&mut buf).map_err(text)?;
            if n == 0 {
                break;
            }
            to.write_all(&buf[..n]).map_err(text)?;
            got += n as u64;
            if !progress(got) {
                return Err(STOPPED.into());
            }
        }
    }
    drop(to);
    if got < file.size {
        return Err("the connection ended".into());
    }
    let mut hash = Sha256::new();
    std::io::copy(&mut std::fs::File::open(&part).map_err(text)?, &mut hash).map_err(text)?;
    if hex(&hash.finalize()) != file.sha256 {
        let _ = std::fs::remove_file(&part);
        return Err("the file arrived damaged".into());
    }
    std::fs::rename(part, path(dir, file)).map_err(text)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

const STOPPED: &str = "stopped";

/// What reading is at.
#[derive(Clone, Debug, PartialEq)]
pub enum Progress {
    /// Looking at a photo (counted from 0), and the share of it done.
    Looking(usize, f64),
    /// Writing down a photo, with the latest line.
    Reading(usize, String),
    /// Sorting the lines, and the share done.
    Sorting(f64),
}

/// The most words written down of a photo.
const MOST_WORDS: usize = 1500;
/// How sure the reader is of what it most likely has right.
const SURE: f32 = 0.6;
/// The most doubtful words of a photo to find other readings for, how many
/// for each, and how likely the least of them.
const MOST_GUESSED: usize = 12;
const GUESSES: usize = 6;
const LIKELY: f32 = 0.03;
/// A photo with this share of doubtful words may have to be turned.
const ODD: f32 = 0.12;

/// The recipe on `photos`, all sides of it, read with the models in `dir`,
/// and its lines that may be misread. `progress` says whether to go on.
pub fn read(dir: &Path, photos: &[DynamicImage], progress: impl Fn(Progress) -> bool) -> Result<(Recipe, Vec<Unsure>), String> {
    let open = |e| format!("Cannot open the reader: {e}");
    let (mut lines, mut doubts) = (Vec::new(), Vec::new());
    {
        let eyes = Eyes::load(&path(dir, &EYES)).map_err(open)?;
        let reader = Model::load(&path(dir, &READER), latin).map_err(open)?;
        for (n, photo) in photos.iter().enumerate() {
            let photo = &clear(written(photo));
            let report = |p| progress(match p { Ok(line) => Progress::Reading(n, line), Err(share) => Progress::Looking(n, share) });
            let start = doubts.len();
            let mut chosen = Vec::new();
            let (mut best, mut odd) = (Vec::new(), f32::INFINITY);
            for turn in turns(photo) {
                let (other, other_odd) = write_down(&eyes, &reader, &turn(photo), &mut doubts, report)?;
                if other_odd < odd {
                    let candidate = flat(&other);
                    if !candidate.is_empty() {
                        (best, odd) = (candidate, other_odd);
                        chosen = doubts.split_off(start);
                    }
                }
                doubts.truncate(start);
                if odd <= ODD {
                    break;
                }
            }
            doubts.extend(chosen);
            lines.extend(best);
        }
    }
    if lines.is_empty() {
        return Err("There is no text on the photo".into());
    }
    // It says the labels, first, and the words that may be on the photos.
    let says = |words: &Words| {
        let labels = Kind::ALL.iter().filter_map(|k| words.write(&format!(" {}", k.name())).first().copied());
        let read = lines.iter().map(|l| l.replace(marks, "") + "\n").chain(doubts.iter().flat_map(|d| &d.others).map(|(_, w)| format!(" {w}")));
        let mut read: Vec<u32> = read.flat_map(|text| words.write(&text)).collect();
        read.sort_unstable();
        read.dedup();
        labels.chain(read).collect()
    };
    let sorter = Model::load(&path(dir, &SORTER), says).map_err(open)?;
    settle(&sorter, &mut lines, &mut doubts, || progress(Progress::Sorting(0.0)))?;
    let kinds = label(&sorter, dir, &lines, |share| progress(Progress::Sorting(share)))?;
    Ok(sort::assemble(&lines, &kinds, &doubts))
}

/// The part of `photo` with something on it, all of it if that is most: a
/// card on a table is read better without the table.
fn written(photo: &DynamicImage) -> DynamicImage {
    const SIDE: u32 = 1024;
    const CELL: usize = 16;
    let small = photo.thumbnail(SIDE, SIDE).to_luma8();
    let (w, h) = (small.width() as usize / CELL, small.height() as usize / CELL);
    // How much each square of it changes from dot to dot: squared, so that a
    // few strokes of a pen count for more than the grain of a table.
    let change = |i: usize| {
        let (x0, y0) = ((i % w * CELL) as u32, (i / w * CELL) as u32);
        let at = |x: u32, y: u32| i32::from(small.get_pixel(x0 + x, y0 + y)[0]);
        let dots = (1..CELL as u32).flat_map(|y| (1..CELL as u32).map(move |x| (x, y)));
        dots.map(|(x, y)| (at(x, y) - at(x - 1, y)).pow(2) + (at(x, y) - at(x, y - 1)).pow(2)).sum::<i32>()
    };
    let changes: Vec<i32> = (0..w * h).map(change).collect();
    let mut sorted = changes.clone();
    sorted.sort_unstable();
    let least = sorted.get(sorted.len() * 19 / 20).map_or(0, |c| c / 16);
    // From the first to the last row or column with more than a speck.
    let ends = |n: usize, busy: &dyn Fn(usize) -> usize| {
        let mut found = (0..n).filter(|i| busy(*i) > 1);
        let first = found.next()?;
        Some((first.saturating_sub(1), (found.last().unwrap_or(first) + 2).min(n)))
    };
    let rows = ends(h, &|y| (0..w).filter(|x| changes[y * w + x] > least).count());
    let cols = ends(w, &|x| (0..h).filter(|y| changes[y * w + x] > least).count());
    let (Some((top, bottom)), Some((left, right))) = (rows, cols) else { return photo.clone() };
    if (bottom - top) * (right - left) * 4 > w * h * 3 {
        return photo.clone();
    }
    // Scale cell boundaries, including the partial cell at the far edge.
    let x = |i| (i * CELL * photo.width() as usize / small.width() as usize) as u32;
    let y = |i| (i * CELL * photo.height() as usize / small.height() as usize) as u32;
    let right = if right == w { photo.width() } else { x(right) };
    let bottom = if bottom == h { photo.height() } else { y(bottom) };
    photo.crop_imm(x(left), y(top), right - x(left), bottom - y(top))
}

/// `photo` with its paper light and its ink dark: pencil is read better.
fn clear(photo: DynamicImage) -> DynamicImage {
    let mut light = photo.thumbnail(1024, 1024).to_luma8().into_raw();
    light.sort_unstable();
    let at = |percent: usize| light.get(light.len() * percent / 100).map_or(0.0, |l| f32::from(*l));
    let (ink, paper) = (at(1), at(95));
    let map: [u8; 256] = std::array::from_fn(|l| ((l as f32 - ink) / (paper - ink).max(1.0) * 225.0 + 15.0) as u8);
    let mut photo = photo.into_rgb8();
    photo.iter_mut().for_each(|c| *c = map[usize::from(*c)]);
    photo.into()
}

type Turn = fn(&DynamicImage) -> DynamicImage;

/// How to turn `photo` to read it, the likeliest first: lines of text make it
/// change more from row to row than from column to column.
fn turns(photo: &DynamicImage) -> &'static [Turn] {
    const STRIP: u32 = 64;
    const APART: u32 = 10;
    const ALL: [Turn; 4] = [DynamicImage::clone, DynamicImage::rotate180, DynamicImage::rotate90, DynamicImage::rotate270];
    const TURNED: [Turn; 3] = [DynamicImage::rotate90, DynamicImage::rotate270, DynamicImage::clone];
    let small = photo.thumbnail(1024, 1024).to_luma8();
    // In strips: the lines may be a little askew.
    let change = |rows: u32, across: u32, at: &dyn Fn(u32, u32) -> u8| {
        let row = |strip: u32, row: u32| (0..STRIP).map(|i| i64::from(at(row, strip * STRIP + i))).sum::<i64>();
        let strip = |strip: u32| (APART..rows).map(|r| (row(strip, r) - row(strip, r - APART)).abs()).sum::<i64>();
        (0..across / STRIP).map(strip).sum::<i64>()
    };
    let (w, h) = small.dimensions();
    let rows = change(h, w, &|y, x| small.get_pixel(x, y)[0]);
    let cols = change(w, h, &|x, y| small.get_pixel(x, y)[0]);
    // Of 37 upright cards the least was 1.06 times as much.
    if rows * 9 > cols * 10 {
        &ALL[..2]
    } else if cols * 9 > rows * 10 {
        &TURNED
    } else {
        &ALL
    }
}

/// The words with letters that recipes here use, and the end mark: others
/// need not be considered.
fn latin(words: &Words) -> Vec<u32> {
    let known = |id: &u32| *id == ai::END || *id < ai::START - 100 && String::from_utf8_lossy(&words.bytes(*id)).chars().all(|c| matches!(c, '\n' | ' '..='\u{24f}' | '\u{2010}'..='\u{218f}' | '\u{fffd}'));
    (0..words.count()).filter(known).collect()
}

/// Whether a new word begins with `bytes`.
fn begins(bytes: &[u8]) -> bool {
    bytes.first().is_none_or(|b| !(b.is_ascii_alphanumeric() || *b > 127 || *b == b'/'))
}

/// The first word or amount in `text`: "400" of "400 degrees", "1 1/2".
fn first_word(text: &str) -> String {
    let text = text.trim_start_matches(|c: char| !c.is_alphanumeric());
    let goes_on = |at: usize, c: char| c.is_alphanumeric() || c == '/' || c == ' ' && text[at + 1..].starts_with(|c: char| c.is_ascii_digit());
    let end = text.char_indices().find(|(at, c)| !goes_on(*at, *c)).map_or(text.len(), |(at, _)| at);
    text[..end].trim_end_matches('/').to_string()
}

/// What the word may be that has `begun` at the end of `text`, by what is
/// likely `next`: the one written first.
fn guess(reader: &Model, text: &Text, next: &[f32], begun: &[u8]) -> Result<Vec<(f32, String)>, String> {
    let mut first: Vec<usize> = (0..next.len()).filter(|&i| next[i] > LIKELY).collect();
    first.sort_unstable_by(|a, b| next[*b].total_cmp(&next[*a]));
    let mut out: Vec<(f32, String)> = Vec::new();
    for i in first.into_iter().take(GUESSES) {
        let (mut text, mut id) = (text.clone(), reader.says[i]);
        let mut word = if begins(&reader.words.bytes(id)) { Vec::new() } else { begun.to_vec() };
        for _ in 0..8 {
            word.extend(reader.words.bytes(id));
            let next = reader.read(&mut text, &[id])?;
            id = next.iter().zip(&reader.says).max_by(|a, b| a.0.total_cmp(b.0)).map_or(ai::END, |(_, id)| *id);
            if id == ai::END || begins(&reader.words.bytes(id)) {
                break;
            }
        }
        let word = first_word(&plain(&String::from_utf8_lossy(&word)));
        match out.iter_mut().find(|(_, w)| sort::same(w, &word)) {
            Some((sure, _)) => *sure += next[i],
            None => out.push((next[i], word)),
        }
    }
    Ok(out)
}

/// The text on `photo`, with [`mark`]s of the `doubts` it adds, and the share
/// of its words that are doubtful. `progress` gets each line, before that the share looked at.
fn write_down(eyes: &Eyes, reader: &Model, photo: &DynamicImage, doubts: &mut Vec<Doubt>, progress: impl Fn(Result<String, f64>) -> bool) -> Result<(String, f32), String> {
    let (pieces, cols) = eyes.see(photo, |share| progress(Err(share))).ok_or(STOPPED)?;
    let mut text = reader.start();
    let words = |text: &str| reader.words.write(text);
    reader.read(&mut text, &[&[ai::START][..], &words("user\n"), &[ai::PICTURE]].concat())?;
    reader.look(&mut text, pieces, cols);
    let answer = [&[ai::PICTURE_END, ai::END][..], &words("\n"), &[ai::START], &words("assistant\n"), &[ai::THINK], &words("\n\n"), &[ai::THINK_END], &words("\n\n")].concat();
    let mut next = reader.read(&mut text, &answer)?;
    let (mut out, mut line) = (String::new(), Vec::new());
    // The word being written, which doubt it has, and whether that is to be
    // marked.
    let (mut word, mut doubt, mut due) = (Vec::new(), None::<usize>, false);
    // How likely the word is so far.
    let mut chance = 1.0;
    let (mut written, mut doubtful, mut guessed) = (0, 0, 0);
    for _ in 0..MOST_WORDS {
        let Some((i, sure)) = next.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)) else { break };
        let id = reader.says[i];
        if id == ai::END {
            break;
        }
        let bytes = reader.words.bytes(id);
        if begins(&bytes) {
            word.clear();
            doubt = None;
            chance = 1.0;
        }
        if bytes.iter().any(|b| b.is_ascii_alphanumeric() || *b > 127) {
            written += 1;
            let mut guesses = Vec::new();
            if *sure < SURE && guessed < MOST_GUESSED {
                guessed += 1;
                guesses = guess(reader, &text, &next, &word)?;
            }
            // "Juice" or "juice", "tsp" or "teaspoon" is no doubt.
            if guesses.first().map_or(*sure, |(sure, _)| *sure) < SURE {
                doubtful += 1;
                due = true;
                let n = *doubt.get_or_insert_with(|| {
                    doubts.push(Doubt::default());
                    doubts.len() - 1
                });
                let mut guesses = guesses.into_iter().map(|(sure, word)| (sure * chance, word));
                if let Some(read) = guesses.next() {
                    (doubts[n].chance, doubts[n].read) = read;
                }
                doubts[n].others.extend(guesses.filter(|(_, w)| !w.is_empty()));
            }
        }
        chance *= *sure;
        word.extend(&bytes);
        line.extend(bytes);
        if let Some(n) = doubt.filter(|_| due && std::str::from_utf8(&line).is_ok()) {
            line.extend(mark(n).to_string().bytes());
            due = false;
        }
        if line.contains(&b'\n') {
            let new = String::from_utf8_lossy(&std::mem::take(&mut line)).into_owned();
            // Different uncertainty marks can hide a repeated line.
            if repeats(&out, &new) {
                break;
            }
            out += &new;
            if !progress(Ok(flat(&new).pop().unwrap_or_default().replace(marks, ""))) {
                return Err(STOPPED.into());
            }
        }
        next = reader.read(&mut text, &[id])?;
    }
    out += &String::from_utf8_lossy(&line);
    Ok((out, doubtful as f32 / written.max(1) as f32))
}

/// Stop a decoding loop before appending a third copy.
fn repeats(out: &str, new: &str) -> bool {
    let long = |line: &&str| line.chars().filter(|c| c.is_alphanumeric()).count() > 3;
    let Some(line) = new.lines().rev().find(long) else { return false };
    let mut last = out.lines().rev().filter(long);
    let same = |old: &str| old.chars().filter(|c| !marks(*c)).eq(line.chars().filter(|c| !marks(*c)));
    last.next().is_some_and(same) && last.next().is_some_and(same)
}

/// `text` with fractions and degrees written as formulas in plain letters.
fn formulas(text: &str) -> String {
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        if !line.contains('\\') {
            out += line;
            continue;
        }
        let mut line = line.replace('$', "").replace("^{\\circ}", "°").replace("^\\circ", "°").replace("\\dfrac", "\\frac");
        while let Some((before, rest)) = line.split_once("\\frac{") {
            let Some((over, (under, rest))) = rest.split_once("}{").and_then(|(over, rest)| Some((over, rest.split_once('}')?))) else { break };
            let space = if before.ends_with(|c: char| c.is_ascii_digit()) { " " } else { "" };
            line = format!("{before}{space}{over}/{under}{rest}");
        }
        out += &line;
    }
    out
}

/// The lines of the reader's `text`, without its marks for headings, bold
/// words and pictures.
fn flat(text: &str) -> Vec<String> {
    let mut text = formulas(text);
    // What it says of a drawing.
    while let Some((from, to)) = text.find("<!--").and_then(|from| Some((from, from + text[from..].find("-->")? + 3))) {
        text.replace_range(from..to, "");
    }
    // Tables as lines with bars: "| 1 c | sugar |". In them "\r" ends a line,
    // and "|-|" comes after the names of the columns.
    let mut lines = String::new();
    let (mut row, mut names) = (false, false);
    let mut rest = text.as_str();
    let put = |lines: &mut String, text: &str, row: bool| *lines += &if row { text.replace('\n', " ") } else { text.into() };
    while let Some(at) = rest.find('<') {
        let tag = rest[at + 1..].trim_start_matches(marks).trim_start_matches('/').starts_with(|c: char| c.is_ascii_alphabetic());
        let Some(end) = rest[at..].find('>').filter(|_| tag) else {
            put(&mut lines, &rest[..=at], row);
            rest = &rest[at + 1..];
            continue;
        };
        put(&mut lines, &rest[..at], row);
        let name: String = rest[at..at + end].split(' ').next().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric() || *c == '/').collect();
        match name.as_str() {
            "b" | "/b" | "i" | "/i" | "u" | "/u" | "sup" | "/sup" | "sub" | "/sub" => {}
            "td" | "th" => {
                lines += if row { "|" } else { "\n|" };
                names = name == "th";
                row = true;
            }
            "/td" | "/th" => {}
            _ if row && !name.contains("t") => lines.push('\r'),
            _ => {
                lines += if row && names { "|\n|-|\n" } else { "\n" };
                (row, names) = (false, false);
            }
        }
        rest = &rest[at + end + 1..];
    }
    put(&mut lines, rest, row);
    let mut out: Vec<String> = Vec::new();
    let mut table: Vec<Vec<&str>> = Vec::new();
    for line in lines.split('\n').chain(["."]) {
        if let Some(row) = line.trim_start().strip_prefix('|') {
            let row: Vec<&str> = row.trim_end().trim_end_matches('|').split('|').collect();
            if row.iter().all(|c| c.contains('-') && !c.contains(char::is_alphanumeric)) {
                table.pop_if(|names| names.iter().all(|n| sort::column(n)));
            } else {
                table.push(row);
            }
        } else if !line.trim().is_empty() {
            out.extend(rows(&std::mem::take(&mut table)));
            out.extend(clean(line).filter(|_| !line.trim_start().starts_with("![")));
        }
    }
    out.iter().flat_map(|l| sort::apart(&sort::spoons(l))).collect()
}

/// The lines of a table: a row is one if amounts have a column of their own,
/// else one column goes after the other.
fn rows(table: &[Vec<&str>]) -> Vec<String> {
    let rows: Vec<Vec<String>> = table.iter().map(|row| row.iter().filter_map(|c| clean(&c.replace('\r', " "))).collect()).collect();
    if rows.iter().filter(|row| row.len() > 1 && row.iter().any(|c| sort::only_amount(c))).count() * 2 <= rows.len() {
        let columns = table.iter().map(Vec::len).max().unwrap_or(0);
        let mut out: Vec<String> = Vec::new();
        for cell in (0..columns).flat_map(|n| table.iter().filter_map(move |row| row.get(n))).flat_map(|c| c.split('\r')).filter_map(clean) {
            // "- more if needed", "from the mill".
            let first = unmarked(&cell).split(' ').next().unwrap_or("");
            match out.last_mut().filter(|_| ["or", "and", "with", "from", "more", "if", "for", "to", "in", "plus", "of"].contains(&first)) {
                Some(last) => *last += &format!(" {cell}"),
                None => out.push(cell),
            }
        }
        return out;
    }
    let mut out = Vec::new();
    for row in rows {
        match &row[..] {
            [name, amount] if !sort::only_amount(name) => out.push(if sort::only_amount(amount) { format!("{amount} {name}") } else { format!("{name}, {amount}") }),
            row => {
                let mut amount = None::<&str>;
                for cell in row {
                    match amount.take() {
                        Some(amount) => out.push(format!("{amount} {cell}")),
                        None if sort::only_amount(cell) => amount = Some(cell),
                        None => out.push(cell.clone()),
                    }
                }
                out.extend(amount.map(String::from));
            }
        }
    }
    out
}

/// `line` without marks for headings and bold words, if it says anything.
fn clean(line: &str) -> Option<String> {
    let bare = |c: char| marks(c) || matches!(c, '#' | '}' | '{' | '*' | '_' | '>' | ' ');
    let clean = plain(line.replace("**", "").trim_start_matches(bare).trim_end_matches(['*', '_', '\\', ' ']));
    clean.contains(char::is_alphanumeric).then(|| at_ends(&clean))
}

/// `line` with each [`mark`] at the end of its word, and none on the number
/// of a step.
fn at_ends(line: &str) -> String {
    let mut out = String::new();
    let mut doubt = None;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if marks(c) {
            doubt = Some(c);
            continue;
        }
        // A mark inside 1/2 or 2.5 belongs after the entire amount.
        let inside = matches!(c, '/' | '.') && out.ends_with(|c: char| c.is_ascii_digit()) && chars.peek().is_some_and(char::is_ascii_digit);
        if doubt.is_some() && !c.is_alphanumeric() && !inside {
            let number = matches!(c, '.' | ')') && out.chars().all(|c| c.is_ascii_digit());
            out.extend(doubt.take().filter(|_| !number));
        }
        out.push(c);
    }
    out.extend(doubt);
    out
}

/// How much what makes sense counts, next to what it looks like.
const SENSE: f32 = 0.15;
/// How many words after a doubtful one tell what makes sense.
const AFTER: usize = 5;

/// Put for each doubtful word in `lines` the reading that is likeliest by
/// its looks and by what makes sense there. Amounts go by their looks only.
fn settle(sorter: &Model, lines: &mut [String], doubts: &mut [Doubt], go_on: impl Fn() -> bool) -> Result<(), String> {
    let word = |w: &str| w.contains(char::is_alphabetic) && !w.contains(|c: char| c.is_ascii_digit());
    let mut text = sorter.start();
    let mut before = "A recipe card, copied exactly:\n\n".to_string();
    for line in lines {
        // Up to where it is in `before`.
        let (mut done, mut from) = (0, 0);
        while let Some(at) = line[from..].find(marks).map(|at| from + at) {
            let mark = line[at..].chars().next().map_or(1, char::len_utf8);
            from = at + mark;
            let Some(doubt) = sort::marked(&line[at..]).and_then(|n| doubts.get_mut(n)) else { continue };
            let Some(start) = at.checked_sub(doubt.read.len()).filter(|start| *start >= done && line.get(*start..at) == Some(&doubt.read)) else { continue };
            if !word(&doubt.read) || sort::unit(&doubt.read) || !doubt.others.iter().any(|(_, w)| word(w) && !sort::same(w, &doubt.read)) {
                continue;
            }
            if !go_on() {
                return Err(STOPPED.into());
            }
            // A space belongs to the word after it.
            let gap = line[..start].trim_end_matches(' ').len().max(done);
            before += &line[done..gap].replace(marks, "");
            let next = sorter.read(&mut text, &sorter.words.write(&std::mem::take(&mut before)))?;
            let after = line[from..].replace(marks, "").split_inclusive(' ').take(AFTER + 1).collect::<String>();
            let fits = |chance: f32, w: &str| Ok::<_, String>(chance.ln() + SENSE * sorter.follows(&text, &next, &sorter.words.write(&format!("{}{w}{after}\n", &line[gap..start])))?);
            let (mut best, mut most) = (None, fits(doubt.chance, &doubt.read)?);
            for (n, (chance, w)) in doubt.others.iter().enumerate().filter(|(_, (_, w))| word(w)) {
                let fit = fits(*chance, w)?;
                if fit > most {
                    (best, most) = (Some(n), fit);
                }
            }
            if let Some(n) = best {
                let (chance, w) = doubt.others.remove(n);
                line.replace_range(start..at, &w);
                from = start + w.len() + mark;
                doubt.others.insert(0, (std::mem::replace(&mut doubt.chance, chance), std::mem::replace(&mut doubt.read, w)));
            }
            before += &line[gap..from].replace(marks, "");
            done = from;
        }
        before += &line[done..].replace(marks, "");
        before.push('\n');
    }
    Ok(())
}

const ASK: &str = "A cook copies a recipe from photos to a clean card. Label each numbered line:
TITLE: the name of the dish
NOTE: how many it serves, how long it takes, who it is from, how to store it
PART: heading of a part of the dish, such as \"For the dough\" or \"Frosting\"
INGREDIENT: food that goes in, with or without an amount
STEP: what to do, also a few words like \"cream\" or \"sift together\"
JUNK: anything a cook does not need: stars, ratings and votes, calories and nutrition, memories and stories, buttons, unit switches, \"did you make this?\", social media, ads, dates, page numbers, web addresses, and the headings Ingredients, Directions and Notes

Example:
1 4.8 stars (212 reviews)
2 Lemon Bars
3 My aunt brought these to every picnic and we loved them.
4 Makes 16
5 Crust
6 1 c flour
7 butter, softened
8 3 eggs beaten
9 water to thin
10 Jump to video
11 Blend until crumbly.
12 Glaze - 1 c sugar - lemon juice
13 Per serving: 210 kcal
Labels: 1 JUNK, 2 TITLE, 3 JUNK, 4 NOTE, 5 PART, 6 INGREDIENT, 7 INGREDIENT, 8 INGREDIENT, 9 INGREDIENT, 10 JUNK, 11 STEP, 12 INGREDIENT, 13 JUNK

Now label these, one line for each number, like \"1 TITLE\":

";

/// The file in the models' folder that keeps the sorter's state after [`ASK`].
const ASKED: &str = "recipe-asked-";

/// How likely each of `lines` is each of [`Kind::ALL`]; nothing for those
/// that are [`sort::certain`].
fn label(sorter: &Model, dir: &Path, lines: &[String], progress: impl Fn(f64) -> bool) -> Result<Vec<Vec<f32>>, String> {
    let words = |text: &str| sorter.words.write(text);
    let listed: String = lines.iter().zip(1..).map(|(l, n)| format!("\n{n} {}", unmarked(l).replace(marks, ""))).collect();
    let ask = [&words(listed.trim_start())[..], &[ai::END], &words("\n"), &[ai::START], &words("assistant\n"), &[ai::THINK], &words("\n\n"), &[ai::THINK_END], &words("\n\n")].concat();
    // What is asked is the same each time: read once, then kept.
    let asked = dir.join(format!("{ASKED}{}", &hex(&Sha256::digest([ASK, SORTER.sha256].concat()))[..8]));
    let (mut text, fixed) = match sorter.saved(&asked) {
        Some(text) => (text, Vec::new()),
        None => (sorter.start(), [&[ai::START][..], &words(&format!("user\n{ASK}"))].concat()),
    };
    // In parts, to tell how far it is.
    const PART: usize = 64;
    let steps = fixed.len().div_ceil(PART) + ask.len().div_ceil(PART) + lines.len();
    let mut step = 0;
    let mut go_on = || {
        step += 1;
        if progress(step as f64 / steps as f64) { Ok(()) } else { Err(STOPPED) }
    };
    for part in fixed.chunks(PART) {
        sorter.read(&mut text, part)?;
        go_on()?;
    }
    if !fixed.is_empty() {
        for old in std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with(ASKED)) {
            let _ = std::fs::remove_file(old.path());
        }
        // If not, it is read again the next time.
        let _ = text.save(&asked);
    }
    for part in ask.chunks(PART) {
        sorter.read(&mut text, part)?;
        go_on()?;
    }
    let mut out: Vec<Vec<f32>> = Vec::new();
    // The labels of lines without a doubt are given, which guides the rest.
    let mut before = String::new();
    for (line, n) in lines.iter().zip(1..) {
        before += &n.to_string();
        let kind = match sort::certain(&line.replace(marks, "")) {
            Some(kind) => {
                out.push(Vec::new());
                kind
            }
            None => {
                let mut likely = sorter.read(&mut text, &words(&std::mem::take(&mut before)))?;
                likely.truncate(Kind::ALL.len());
                let all: f32 = likely.iter().sum();
                likely.iter_mut().for_each(|l| *l /= all);
                let best = likely.iter().zip(Kind::ALL).max_by(|a, b| a.0.total_cmp(b.0)).map_or(Kind::Junk, |(_, k)| k);
                out.push(likely);
                best
            }
        };
        before += &format!(" {}\n", kind.name());
        go_on()?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_on_a_table() {
        let lines = |x: u32, y: u32| (1000..2000).contains(&x) && (900..1500).contains(&y) && (y / 20).is_multiple_of(2) && (x / 10).is_multiple_of(2);
        let photo = |lines: &dyn Fn(u32, u32) -> bool| DynamicImage::from(image::GrayImage::from_fn(3000, 2000, |x, y| image::Luma([if lines(x, y) { 20 } else { 200 }])));
        let card = written(&photo(&lines));
        assert!((1000..1300).contains(&card.width()) && (600..900).contains(&card.height()), "{} {}", card.width(), card.height());
        // Rounding the scale before multiplying used to clip the last strokes.
        let edge = photo(&|x, y| x > 2200 && y > 1300 && (x / 10 + y / 10).is_multiple_of(2));
        let edge = written(&edge);
        assert!(edge.width() >= 800 && edge.height() >= 700);
        // All of it, or nothing at all.
        for photo in [photo(&|x, y| (x / 30 + y / 30).is_multiple_of(2)), photo(&|_, _| false)] {
            assert_eq!(written(&photo).width(), 3000);
        }
    }

    #[test]
    fn pencil() {
        let faint = DynamicImage::from(image::GrayImage::from_fn(200, 200, |x, y| image::Luma([if x % 10 == 0 && y % 10 < 5 { 150 } else { 180 }])));
        let clear = clear(faint).into_luma8();
        assert!(clear.get_pixel(0, 0)[0] < 20 && clear.get_pixel(5, 5)[0] > 230);
    }

    #[test]
    fn sideways() {
        let lines = DynamicImage::from(image::GrayImage::from_fn(900, 1200, |x, y| image::Luma([if (y / 14).is_multiple_of(3) && x / 9 % 4 != 0 { 30 } else { 220 }])));
        assert_eq!([&lines, &lines.rotate90(), &DynamicImage::new_luma8(900, 1200)].map(|p| (turns(p).len(), turns(p)[0](&lines).width())), [(2, 900), (3, 1200), (4, 900)]);
    }

    #[test]
    fn repetition() {
        let out = format!("Stir{} well.\nStir{} well.\n", mark(0), mark(1));
        assert!(repeats(&out, "Stir well.\n"));
        assert!(!repeats(&out, "Bake.\n"));
        assert!(!repeats(&out, "\n"));
    }

    #[test]
    fn words() {
        assert_eq!(["400 degrees", " (some", "1 1/2", "don't", "r/", "*", "Crisco."].map(first_word), ["400", "some", "1 1/2", "don", "r", "", "Crisco"]);
    }

    #[test]
    fn flattened() {
        let lines = |t: &str| flat(&t.replace('\u{1}', &mark(0).to_string())).into_iter().map(|l| l.replace(marks, "?")).collect::<Vec<_>>();
        assert_eq!(lines("1\u{1}/2 cup sugar\n2\u{1}.5 g salt"), ["1/2? cup sugar", "2.5? g salt"]);
        assert!(lines("<!-- drawing -->![image](image_1.png)").is_empty());
        assert_eq!(lines("# Apple **Cake**\n\n- 1½\u{1} c fl\u{1}our  \n*} sift together*\n---\n1\u{1}. Mix.\n"), ["Apple Cake", "- 1 1/2? c flour?", "sift together", "1. Mix."]);
        assert_eq!(lines("<table>\n <\u{1}thead><tr><th colspan=\"2\">POUND</th></tr>\n<td>1 lb. butter</td><td></td><td>salt < 3 kg</td></table>"), ["POUND", "1 lb. butter", "salt < 3 kg"]);
        assert_eq!(lines("| Amount | What |\n|---|---|\n| 1½ c | flour |\n| 2 | eggs |"), ["1 1/2 c flour", "2 eggs"]);
        // A name with its amount after it, columns, and what is no table.
        assert_eq!(lines("<table><tr><td>SALT</td><td>1 TEASPOON</td></tr>\n<tr><td>FLOUR</td>\n<td>5 & 1/3 CUPS</td></tr><tr><td>WATER</td><td>AS NEEDED</td></tr></table>"), ["1 TEASPOON SALT", "5 & 1/3 CUPS FLOUR", "WATER, AS NEEDED"]);
        assert_eq!(lines("<table><tr><th>PIE</th><th>B. Tate</th></tr><tr><td>1 egg</td></tr></table>"), ["PIE", "1 egg", "B. Tate"]);
        assert_eq!(lines("<table><tr><th>Left Column</th><th>Right Column</th></tr><tr><td>1 onion<br>2 eggs</td><td>6 t chili</td></tr><tr><td></td><td>- more if needed</td></tr></table>Mix."), ["1 onion", "2 eggs", "6 t chili - more if needed", "Mix."]);
        assert_eq!(lines("<!-- A <b>house</b> -->![image](image_1.png)\n1$\\frac{1}{2}$ c lard\nBake at $350^\\circ$"), ["1 1/2 c lard", "Bake at 350 degrees"]);
    }
}
