/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Reading a photographed recipe on this device: PaddleOCR's PP-OCRv6
//! models (Apache-2.0), one finding the lines, one reading them. They are
//! downloaded once (86 MB); the photo goes nowhere.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use image::imageops::FilterType;
use image::{DynamicImage, RgbImage};
use rten::Model;
use rten_tensor::prelude::*;
use rten_tensor::NdTensor;

use super::sort;

struct File {
    name: &'static str,
    url: &'static str,
    size: u64,
}

const FINDER: File = File {
    name: "ocr-lines-v6.onnx",
    url: "https://huggingface.co/PaddlePaddle/PP-OCRv6_small_det_onnx/resolve/28fe5895c24fd108c19eb3e8479f4ab385fbfc62/inference.onnx",
    size: 9_880_512,
};
const READER: File = File {
    name: "ocr-text-v6.onnx",
    url: "https://huggingface.co/PaddlePaddle/PP-OCRv6_medium_rec_onnx/resolve/50c7eacafc52fa7bcf4194e8cd08e46f8558504b/inference.onnx",
    size: 76_554_979,
};
/// To download, MB.
pub const DOWNLOAD_MB: u64 = (FINDER.size + READER.size) / 1_000_000;

/// The longer side of the picture lines are looked for in.
const FIND_SIDE: u32 = 1216;
/// The longer side of the picture they are read from.
const READ_SIDE: u32 = 2600;
/// The reader takes lines this high, at most this wide.
const LINE_H: usize = 48;
const LINE_W: usize = 2400;

/// The reader's characters 1 to 94; it knows 18,710, most of them Chinese.
const CHARACTERS: &str = "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const MORE_CHARACTERS: [(usize, char); 12] =
    [(0, '\0'), (108, '°'), (120, '¼'), (121, '½'), (122, '¾'), (156, 'à'), (163, 'ç'), (164, 'è'), (165, 'é'), (173, 'ñ'), (703, '’'), (18709, ' ')];

fn path(dir: &Path, file: &File) -> PathBuf {
    dir.join(file.name)
}

fn have(dir: &Path, file: &File) -> bool {
    std::fs::metadata(path(dir, file)).is_ok_and(|m| m.len() == file.size)
}

/// Whether the models are on this device.
pub fn ready(dir: &Path) -> bool {
    have(dir, &FINDER) && have(dir, &READER)
}

/// Download the models into `dir`, those not there yet. `progress` gets the
/// share done.
pub fn download(dir: &Path, progress: impl Fn(f64)) -> Result<(), String> {
    let total = (FINDER.size + READER.size) as f64;
    let mut done = 0;
    for file in [&FINDER, &READER] {
        if !have(dir, file) {
            fetch(dir, file, |got| progress((done + got) as f64 / total)).map_err(|e| format!("Could not download the reader: {e}"))?;
        }
        done += file.size;
    }
    Ok(())
}

fn fetch(dir: &Path, file: &File, progress: impl Fn(u64)) -> Result<(), String> {
    let mut from = ureq::get(file.url).call().map_err(|e| e.to_string())?.into_body().into_reader().take(file.size + 1);
    // Written beside, then renamed: a cut-off download never looks complete.
    let part = dir.join(format!("{}.part", file.name));
    let mut to = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut buf = vec![0; 256 * 1024];
    let mut got = 0;
    loop {
        let n = from.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        to.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        got += n as u64;
        progress(got);
    }
    drop(to);
    if got != file.size {
        return Err("the file is not complete".into());
    }
    std::fs::rename(part, path(dir, file)).map_err(|e| e.to_string())
}

/// A line read off a photo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub text: String,
    /// The words in it that may be misread.
    pub unsure: Vec<String>,
    /// Where it is, as parts of the photo's height.
    pub top: f32,
    pub bottom: f32,
}

/// How sure the reader is of a letter it most likely has right.
const SURE: f32 = 0.7;

/// The lines on `photo` from top to bottom, read with the models in `dir`,
/// and the photo turned upright.
pub fn read(dir: &Path, photo: &DynamicImage) -> Result<(Vec<Row>, DynamicImage), String> {
    let load = |file| Model::load_file(path(dir, file)).map_err(|e| format!("Cannot open the reader: {e}"));
    let (finder, reader) = (load(&FINDER)?, load(&READER)?);
    let mut photo = photo.resize(READ_SIDE.min(photo.width().max(FIND_SIDE)), READ_SIDE.min(photo.height().max(FIND_SIDE)), FilterType::Triangle);
    let mut lines = find(&finder, &photo)?;
    let upright = lines.iter().filter(|l| l.lying()).count();
    let mut read = read_lines(&reader, &photo.to_rgb8(), &lines)?;
    if upright * 2 < lines.len() {
        // The photo lies on its side: which one reads better?
        let right = photo.rotate90();
        photo = photo.rotate270();
        lines = find(&finder, &photo)?;
        read = read_lines(&reader, &photo.to_rgb8(), &lines)?;
        let other = find(&finder, &right)?;
        let other_read = read_lines(&reader, &right.to_rgb8(), &other)?;
        let sure = |r: &[Text]| r.iter().flatten().map(|(_, s)| s).sum::<f32>();
        if sure(&other_read) > sure(&read) {
            (lines, read) = (other, other_read);
            photo = right;
        }
    }
    let mut rows = in_order(&lines, read);
    for row in &mut rows {
        row.top /= photo.height() as f32;
        row.bottom /= photo.height() as f32;
    }
    Ok((rows, photo))
}

/// Letters, and how sure each is (0 to 1).
type Text = Vec<(char, f32)>;

/// The words of `text` with a letter that is not [`SURE`].
fn unsure(text: &Text) -> Vec<String> {
    text.split(|(c, _)| c.is_whitespace())
        .filter(|word| word.iter().any(|(c, sure)| c.is_alphanumeric() && *sure < SURE))
        .map(|word| word.iter().map(|(c, _)| c).collect())
        .collect()
}

/// Where a line of text is: its middle, half its length along the text and
/// half its height across it (vectors, in the photo's pixels).
#[derive(Clone, Copy, Debug)]
struct Line {
    middle: (f32, f32),
    along: (f32, f32),
    across: (f32, f32),
}

fn length(v: (f32, f32)) -> f32 {
    v.0.hypot(v.1)
}

impl Line {
    /// Runs left to right, not up or down.
    fn lying(&self) -> bool {
        self.along.0.abs() >= self.along.1.abs()
    }
}

fn find(finder: &Model, photo: &DynamicImage) -> Result<Vec<Line>, String> {
    let scale = FIND_SIDE as f32 / photo.width().max(photo.height()) as f32;
    let whole = |side: u32| ((side as f32 * scale / 32.0).round() as u32).max(1) * 32;
    let (w, h) = (whole(photo.width()), whole(photo.height()));
    let small = photo.resize_exact(w, h, FilterType::Triangle).to_rgb8();
    // Blue first, as the model was taught.
    let (mean, spread) = ([0.485, 0.456, 0.406], [0.229, 0.224, 0.225]);
    let input = NdTensor::<f32, 4>::from_fn([1, 3, h as usize, w as usize], |[_, c, y, x]| {
        (f32::from(small.get_pixel(x as u32, y as u32)[2 - c]) / 255.0 - mean[c]) / spread[c]
    });
    let map: NdTensor<f32, 4> = finder.run_one(input.into(), None).map_err(|e| e.to_string())?.try_into().map_err(|_| "unexpected result")?;
    let ink: Vec<bool> = (0..h * w).map(|i| map[[0, 0, (i / w) as usize, (i % w) as usize]] > 0.2).collect();
    let (sx, sy) = (photo.width() as f32 / w as f32, photo.height() as f32 / h as f32);
    let to_photo = |v: (f32, f32)| (v.0 * sx, v.1 * sy);
    Ok(blobs(ink, w as usize)
        .into_iter()
        .filter(|blob| {
            let sure: f32 = blob.iter().map(|&(x, y)| map[[0, 0, y as usize, x as usize]]).sum();
            blob.len() >= 24 && sure >= 0.45 * blob.len() as f32
        })
        .map(|blob| {
            let l = fit(&blob);
            // The model marks a line's core: grow it to the whole letters.
            let (a, b) = (length(l.along), length(l.across));
            let grow = 1.4 * a * b / (a + b);
            let longer = |v: (f32, f32), n: f32| (v.0 * (n + grow) / n, v.1 * (n + grow) / n);
            Line { middle: to_photo(l.middle), along: to_photo(longer(l.along, a)), across: to_photo(longer(l.across, b)) }
        })
        .collect())
}

/// The points of each connected patch in `ink`, `w` to a row.
fn blobs(mut ink: Vec<bool>, w: usize) -> Vec<Vec<(f32, f32)>> {
    let mut out = Vec::new();
    for start in 0..ink.len() {
        if !std::mem::take(&mut ink[start]) {
            continue;
        }
        let (mut blob, mut next) = (Vec::new(), vec![start]);
        while let Some(i) = next.pop() {
            blob.push(((i % w) as f32, (i / w) as f32));
            let near = [(i % w > 0).then(|| i - 1), (i % w + 1 < w).then_some(i + 1), i.checked_sub(w), Some(i + w)];
            next.extend(near.into_iter().flatten().filter(|&n| ink.get_mut(n).is_some_and(std::mem::take)));
        }
        out.push(blob);
    }
    out
}

/// The box around `blob`, along its longer axis.
fn fit(blob: &[(f32, f32)]) -> Line {
    let n = blob.len() as f32;
    let (mx, my) = (blob.iter().map(|p| p.0).sum::<f32>() / n, blob.iter().map(|p| p.1).sum::<f32>() / n);
    let spread = |f: &dyn Fn(f32, f32) -> f32| blob.iter().map(|p| f(p.0 - mx, p.1 - my)).sum::<f32>() / n;
    let (xx, yy, xy) = (spread(&|x, _| x * x), spread(&|_, y| y * y), spread(&|x, y| x * y));
    // A short word's own axis says little of how the page is turned.
    let long = (xx - yy).hypot(2.0 * xy) > 0.6 * (xx + yy);
    let angle = if long { (2.0 * xy).atan2(xx - yy) / 2.0 } else { 0.0 };
    let (sin, cos) = angle.sin_cos();
    let reach = |ux: f32, uy: f32| {
        let at = blob.iter().map(|p| (p.0 - mx) * ux + (p.1 - my) * uy);
        let (low, high) = at.fold((f32::MAX, f32::MIN), |(l, h), d| (l.min(d), h.max(d)));
        ((low + high) / 2.0, (high - low + 1.0) / 2.0)
    };
    // `angle` is within a quarter turn, so this runs rightwards.
    let ((da, a), (db, b)) = (reach(cos, sin), reach(-sin, cos));
    Line { middle: (mx + da * cos - db * sin + 0.5, my + da * sin + db * cos + 0.5), along: (a * cos, a * sin), across: (-b * sin, b * cos) }
}

fn read_lines(reader: &Model, photo: &RgbImage, lines: &[Line]) -> Result<Vec<Text>, String> {
    lines.iter().map(|line| read_line(reader, photo, line)).collect()
}

/// The text in `line`.
fn read_line(reader: &Model, photo: &RgbImage, line: &Line) -> Result<Text, String> {
    let w = ((length(line.along) / length(line.across).max(1.0) * LINE_H as f32) as usize).clamp(LINE_H, LINE_W);
    // The model expects at least this width; the rest stays grey.
    let mut input = NdTensor::<f32, 4>::zeros([1, 3, LINE_H, w.max(320)]);
    for y in 0..LINE_H {
        for x in 0..w {
            let (s, t) = ((x as f32 + 0.5) / w as f32 * 2.0 - 1.0, (y as f32 + 0.5) / LINE_H as f32 * 2.0 - 1.0);
            let rgb = sample(
                photo,
                line.middle.0 + line.along.0 * s + line.across.0 * t,
                line.middle.1 + line.along.1 * s + line.across.1 * t,
            );
            for c in 0..3 {
                input[[0, c, y, x]] = rgb[2 - c] / 127.5 - 1.0;
            }
        }
    }
    let out: NdTensor<f32, 3> = reader.run_one(input.into(), None).map_err(|e| e.to_string())?.try_into().map_err(|_| "unexpected result")?;
    let known: Vec<(usize, char)> = MORE_CHARACTERS.into_iter().chain((1..).zip(CHARACTERS.chars())).collect();
    let (mut text, mut last) = (Text::new(), 0);
    for t in 0..out.size(1) {
        let (mut best, mut most) = ((0, '\0'), f32::MIN);
        for &(i, c) in &known {
            let p = out[[0, t, i]];
            if p > most {
                (best, most) = ((i, c), p);
            }
        }
        // Slot 0 is "no character"; a character held is written once.
        if best.0 != 0 && best.0 != last {
            text.push((best.1, most));
        }
        last = best.0;
    }
    Ok(text)
}

/// The photo's colour at a point between its pixels.
fn sample(photo: &RgbImage, x: f32, y: f32) -> [f32; 3] {
    let (x, y) = ((x - 0.5).clamp(0.0, photo.width() as f32 - 1.0), (y - 0.5).clamp(0.0, photo.height() as f32 - 1.0));
    let (x0, y0) = (x as u32, y as u32);
    let (x1, y1) = ((x0 + 1).min(photo.width() - 1), (y0 + 1).min(photo.height() - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let at = |x, y, c: usize| f32::from(photo.get_pixel(x, y)[c]);
    [0, 1, 2].map(|c| (at(x0, y0, c) * (1.0 - fx) + at(x1, y0, c) * fx) * (1.0 - fy) + (at(x0, y1, c) * (1.0 - fx) + at(x1, y1, c) * fx) * fy)
}

/// The texts from top to bottom: pieces of one line joined, columns kept
/// apart. Their places are in the photo's pixels.
fn in_order(lines: &[Line], texts: Vec<Text>) -> Vec<Row> {
    // How the page is tilted: the middle one of its lines' slopes.
    let mut slopes: Vec<f32> = lines.iter().filter(|l| length(l.along) > 3.0 * length(l.across)).map(|l| l.along.1 / l.along.0.max(1.0)).collect();
    slopes.sort_by(f32::total_cmp);
    let slope = slopes.get(slopes.len() / 2).copied().unwrap_or(0.0);
    let mut pieces: Vec<(f32, &Line, Text)> =
        lines.iter().zip(texts).filter(|(_, t)| t.iter().any(|(c, _)| !c.is_whitespace())).map(|(l, t)| (l.middle.1 - slope * l.middle.0, l, t)).collect();
    pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Row> = Vec::new();
    while !pieces.is_empty() {
        let (y, h) = (pieces[0].0, length(pieces[0].1.across));
        let n = pieces.iter().take_while(|p| p.0 - y < 0.8 * h.min(length(p.1.across))).count();
        let mut row: Vec<_> = pieces.drain(..n).collect();
        row.sort_by(|a, b| a.1.middle.0.total_cmp(&b.1.middle.0));
        let mut end = f32::MIN;
        for (_, line, read) in row {
            let text = sort::mend(&read.iter().map(|(c, _)| c).collect::<String>());
            let unsure = unsure(&read);
            let half = length(line.across) + line.along.1.abs();
            let (top, bottom) = (line.middle.1 - half, line.middle.1 + half);
            let gap = line.middle.0 - line.along.0 - end;
            let amount = text.starts_with(|c: char| c.is_ascii_digit());
            match out.last_mut() {
                Some(before) if end > f32::MIN && gap < 4.0 * h && !amount => {
                    before.text = format!("{} {text}", before.text);
                    before.unsure.extend(unsure);
                    (before.top, before.bottom) = (before.top.min(top), before.bottom.max(bottom));
                }
                _ => out.push(Row { text, unsure, top, bottom }),
            }
            end = line.middle.0 + line.along.0;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(x: f32, y: f32, half: f32) -> Line {
        Line { middle: (x, y), along: (half, 0.0), across: (0.0, 10.0) }
    }

    #[test]
    fn boxes() {
        // A bar 101 long and 11 high, a fifth down for each step right.
        let w = 200;
        let ink = (0..w * 100).map(|i| { let (x, y) = ((i % w) as f32 - 100.0, (i / w) as f32 - 50.0); (x + 0.2 * y).abs() <= 51.0 && (y - 0.2 * x).abs() <= 5.6 }).collect();
        let found = blobs(ink, w);
        assert_eq!(found.len(), 1);
        let l = fit(&found[0]);
        assert!((l.along.1 / l.along.0 - 0.2).abs() < 0.02 && (length(l.along) - 50.0).abs() < 2.0 && (length(l.across) - 6.0).abs() < 1.0, "{l:?}");
        assert!(l.lying() && l.across.1 > 0.0);
    }

    #[test]
    fn order() {
        let lines = [line(300.0, 52.0, 50.0), line(60.0, 50.0, 40.0), line(60.0, 10.0, 50.0), line(60.0, 90.0, 50.0), line(170.0, 91.0, 50.0)];
        let texts = ["1 cup milk", "2 eggs", "Cake", "Mix it", "all well"].map(|t| t.chars().map(|c| (c, if c == 'k' { 0.4 } else { 0.9 })).collect()).to_vec();
        let rows = in_order(&lines, texts);
        assert_eq!(rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["Cake", "2 eggs", "1 cup milk", "Mix it all well"]);
        assert_eq!((rows[2].unsure.as_slice(), rows[1].unsure.len()), (["milk".to_string()].as_slice(), 0));
        assert_eq!((rows[3].top, rows[3].bottom), (80.0, 101.0));
    }
}
