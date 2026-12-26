/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Model files (GGUF): what they say about the model, and its weights.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Mutex;

use rayon::prelude::*;

use super::maths::{BLOCK, Eight, Four, GROUP, Matrix};

struct Tensor {
    /// Values to a row.
    cols: usize,
    /// All values.
    len: usize,
    kind: u32,
    at: u64,
}

pub struct Gguf {
    file: Mutex<File>,
    numbers: HashMap<String, f64>,
    texts: HashMap<String, Vec<String>>,
    tensors: HashMap<String, Tensor>,
}

struct Reader(BufReader<File>);

impl Reader {
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let mut out = [0; N];
        self.0.read_exact(&mut out).map_err(|e| e.to_string())?;
        Ok(out)
    }

    fn u32(&mut self) -> Result<u32, String> {
        self.bytes().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Result<u64, String> {
        self.bytes().map(u64::from_le_bytes)
    }

    fn text(&mut self) -> Result<String, String> {
        let n = self.u64()?;
        let mut out = Vec::new();
        (&mut self.0).take(n).read_to_end(&mut out).map_err(|e| e.to_string())?;
        String::from_utf8(out).map_err(|e| e.to_string())
    }

    fn number(&mut self, kind: u32) -> Result<f64, String> {
        Ok(match kind {
            0 | 7 => f64::from(self.bytes::<1>()?[0]),
            1 => f64::from(self.bytes::<1>()?[0] as i8),
            2 => f64::from(u16::from_le_bytes(self.bytes()?)),
            3 => f64::from(i16::from_le_bytes(self.bytes()?)),
            4 => f64::from(self.u32()?),
            5 => f64::from(self.u32()? as i32),
            6 => f64::from(f32::from_le_bytes(self.bytes()?)),
            10 => self.u64()? as f64,
            11 => self.u64()? as i64 as f64,
            12 => f64::from_le_bytes(self.bytes()?),
            _ => return Err("unknown kind of value".into()),
        })
    }
}

/// A 16-bit float.
fn half(b: &[u8]) -> f32 {
    let h = u32::from(u16::from_le_bytes([b[0], b[1]]));
    let (sign, exp, part) = ((h & 0x8000) << 16, (h >> 10) & 31, h & 0x3ff);
    if exp == 0 {
        let small = part as f32 / 16_777_216.0;
        return if sign == 0 { small } else { -small };
    }
    f32::from_bits(sign | ((exp + 112) << 23) | (part << 13))
}

fn float(b: &[u8]) -> f32 {
    f32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

impl Tensor {
    /// The size of `n` values in the file.
    fn size(&self, n: usize) -> Result<usize, String> {
        Ok(match self.kind {
            0 => n * 4,
            8 => n / BLOCK * 34,
            12 => n / GROUP * 144,
            13 => n / GROUP * 176,
            14 => n / GROUP * 210,
            _ => return Err("unknown kind of weights".into()),
        })
    }
}

/// The scales and least values of the eight blocks of a group with 4 or 5
/// bits a value.
fn scales(g: &[u8]) -> ([u8; 8], [u8; 8]) {
    let q = &g[4..16];
    let scale = |j: usize| if j < 4 { q[j] & 63 } else { (q[j + 4] & 15) | ((q[j - 4] >> 6) << 4) };
    let least = |j: usize| if j < 4 { q[j + 4] & 63 } else { (q[j + 4] >> 4) | ((q[j] >> 6) << 4) };
    (std::array::from_fn(scale), std::array::from_fn(least))
}

/// The values of `raw`, weights of `kind`.
fn values(kind: u32, raw: &[u8]) -> Vec<f32> {
    let mut out = Vec::new();
    match kind {
        0 => out.extend(raw.chunks_exact(4).map(float)),
        8 => {
            for b in raw.chunks_exact(34) {
                let scale = half(b);
                out.extend(b[2..].iter().map(|&q| scale * f32::from(q as i8)));
            }
        }
        12 | 13 => {
            // The fifth bits come first.
            let (size, low) = if kind == 12 { (144, 16) } else { (176, 48) };
            for g in raw.chunks_exact(size) {
                let (scales, leasts) = scales(g);
                for j in 0..8 {
                    let (scale, offset) = (half(g) * f32::from(scales[j]), -half(&g[2..]) * f32::from(leasts[j]));
                    out.extend((0..32).map(|l| {
                        let q = (g[low + j / 2 * 32 + l] >> (4 * (j % 2))) & 15;
                        let high = if kind == 13 { (g[16 + l] >> j) & 1 } else { 0 };
                        scale * f32::from(q + 16 * high) + offset
                    }));
                }
            }
        }
        _ => {
            for g in raw.chunks_exact(210) {
                let scale = half(&g[208..]);
                out.extend((0..GROUP).map(|i| {
                    let (part, l, quarter) = (i / 128, i % 32, i % 128 / 32);
                    let low = (g[part * 64 + l + quarter % 2 * 32] >> (4 * (quarter / 2))) & 15;
                    let high = (g[128 + part * 32 + l] >> (2 * quarter)) & 3;
                    scale * f32::from(g[192 + i / 16] as i8) * (f32::from(low | (high << 4)) - 32.0)
                }));
            }
        }
    }
    out
}

impl Gguf {
    pub fn open(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| e.to_string())?;
        let mut r = Reader(BufReader::with_capacity(1 << 20, file.try_clone().map_err(|e| e.to_string())?));
        if r.bytes()? != *b"GGUF" || r.u32()? != 3 {
            return Err("not a model file".into());
        }
        let (tensors, values) = (r.u64()?, r.u64()?);
        let mut out = Gguf { file: Mutex::new(file), numbers: HashMap::new(), texts: HashMap::new(), tensors: HashMap::new() };
        for _ in 0..values {
            let name = r.text()?;
            match r.u32()? {
                8 => {
                    r.text()?;
                }
                9 => {
                    let (kind, n) = (r.u32()?, r.u64()?);
                    if kind == 8 {
                        let all = (0..n).map(|_| r.text()).collect::<Result<_, _>>()?;
                        out.texts.insert(name, all);
                    } else {
                        for _ in 0..n {
                            r.number(kind)?;
                        }
                    }
                }
                kind => {
                    // Without the kind of model in front.
                    let short = name.split_once('.').map_or(name.as_str(), |(_, rest)| rest).to_string();
                    out.numbers.insert(short, r.number(kind)?);
                }
            }
        }
        for _ in 0..tensors {
            let name = r.text()?;
            let shape = (0..r.u32()?).map(|_| r.u64().map(|n| n as usize)).collect::<Result<Vec<_>, _>>()?;
            let (kind, at) = (r.u32()?, r.u64()?);
            let cols = *shape.first().ok_or("weights without a shape")?;
            out.tensors.insert(name, Tensor { cols, len: shape.iter().product(), kind, at });
        }
        let start = r.0.stream_position().map_err(|e| e.to_string())?.next_multiple_of(32);
        out.tensors.values_mut().for_each(|t| t.at += start);
        Ok(out)
    }

    pub fn number(&self, name: &str) -> Result<usize, String> {
        self.numbers.get(name).map(|n| *n as usize).ok_or_else(|| format!("the model does not say its {name}"))
    }

    pub fn take_texts(&mut self, name: &str) -> Vec<String> {
        self.texts.remove(name).unwrap_or_default()
    }

    fn raw(&self, name: &str, from: usize, n: Option<usize>) -> Result<(&Tensor, Vec<u8>), String> {
        let t = self.tensors.get(name).ok_or_else(|| format!("the model has no {name}"))?;
        let mut raw = vec![0; t.size(n.unwrap_or(t.len))?];
        let mut file = self.file.lock().map_err(|e| e.to_string())?;
        file.seek(SeekFrom::Start(t.at + t.size(from)? as u64)).and_then(|_| file.read_exact(&mut raw)).map_err(|e| e.to_string())?;
        Ok((t, raw))
    }

    /// All values of `name`.
    pub fn floats(&self, name: &str) -> Result<Vec<f32>, String> {
        self.raw(name, 0, None).map(|(t, raw)| values(t.kind, &raw))
    }

    /// Row `row` of `name`.
    pub fn row(&self, name: &str, row: usize) -> Result<Vec<f32>, String> {
        let t = self.tensors.get(name).ok_or("no such weights")?;
        if (row + 1) * t.cols > t.len {
            return Err("no such row".into());
        }
        self.raw(name, row * t.cols, Some(t.cols)).map(|(t, raw)| values(t.kind, &raw))
    }

    /// `name` for multiplying: 4 bits a value where the file has those,
    /// else 8.
    pub fn matrix(&self, name: &str) -> Result<Matrix, String> {
        let (t, raw) = self.raw(name, 0, None)?;
        if t.kind != 12 {
            return Ok(Matrix::eight(t.cols, raw.par_chunks(t.size(GROUP)?).with_min_len(16).map(|g| Eight::of(&values(t.kind, g))).collect()));
        }
        let four = |g: &[u8]| {
            let (scales, leasts) = scales(g);
            Four { scale: half(g), least: half(&g[2..]), scales, leasts, q: std::array::from_fn(|j| std::array::from_fn(|i| g[16 + j * 32 + i])) }
        };
        Ok(Matrix::four(t.cols, raw.par_chunks(144).with_min_len(64).map(four).collect()))
    }

    /// Only `rows` of `name`, in that order.
    pub fn some_rows(&self, name: &str, rows: &[u32]) -> Result<Matrix, String> {
        let t = self.tensors.get(name).ok_or("no such weights")?;
        let (size, group) = (t.size(t.cols)?, t.size(GROUP)?);
        // Read together what lies together.
        let mut out = Vec::with_capacity(rows.len() * t.cols / GROUP);
        for rows in rows.chunks(1024).flat_map(|rows| rows.chunk_by(|a, b| a < b && b - a < 64)) {
            let (first, last) = (rows[0] as usize, rows[rows.len() - 1] as usize);
            let (_, raw) = self.raw(name, first * t.cols, Some((last + 1 - first) * t.cols))?;
            let row = |row: u32| &raw[(row as usize - first) * size..][..size];
            out.par_extend(rows.par_iter().flat_map_iter(|n| row(*n).chunks(group).map(|g| Eight::of(&values(t.kind, g)))));
        }
        Ok(Matrix::eight(t.cols, out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves() {
        assert_eq!([0x3c00u16, 0xc000, 0x3555, 0x0001].map(|h| half(&h.to_le_bytes())), [1.0, -2.0, 0.333_251_95, 5.960_464_5e-8]);
    }

    #[test]
    fn groups() {
        // Scale 1 and 0.5, all fours; the offsets are 0 and -1 (times 2).
        let mut g = [0u8; 144];
        g[..2].copy_from_slice(&0x3c00u16.to_le_bytes());
        g[2..4].copy_from_slice(&0x3c00u16.to_le_bytes());
        (g[4], g[5], g[9]) = (3, 2, 2);
        g[16..48].fill(0x54);
        let v = values(12, &g);
        assert_eq!((v.len(), v[0], v[31], v[32], v[63], v[64]), (256, 12.0, 12.0, 8.0, 8.0, 0.0));
        // 5 bits: the first 32 have the high one.
        let five = [&g[..16], &[1; 32], &g[16..]].concat();
        let v = values(13, &five);
        assert_eq!((v.len(), v[0], v[32]), (256, 60.0, 8.0));
    }
}
