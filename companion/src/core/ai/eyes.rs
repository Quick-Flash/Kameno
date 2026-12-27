/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The part of the reader that sees: a photo as pieces the language model
//! reads like words.

use std::path::Path;

use image::imageops::FilterType;
use image::{DynamicImage, RgbImage};
use rayon::prelude::*;

use super::gguf::Gguf;
use super::maths::{self, Matrix, gelu, softmax};
use super::model::turn;

/// The photo is cut in squares this large, and four of them are a piece.
const PATCH: usize = 16;
const PIECE: u32 = 2 * PATCH as u32;
/// The most pieces a photo is read as: 750 misread fractions on test cards,
/// 1300 read no better.
const MOST: f32 = 1000.0;
/// How many squares are compared with all others at once.
const ROWS: usize = 128;
/// The photo is made no larger than this many times.
const ENLARGE: f32 = 2.0;

struct Block {
    norm: [Vec<f32>; 2],
    norm2: [Vec<f32>; 2],
    qkv: (Matrix, Vec<f32>),
    out: (Matrix, Vec<f32>),
    up: (Matrix, Vec<f32>),
    down: (Matrix, Vec<f32>),
}

pub struct Eyes {
    width: usize,
    heads: usize,
    /// The weights of a patch: its colours, rows and columns.
    patch: Vec<f32>,
    patch_bias: Vec<f32>,
    /// What each place on a square page looks like.
    places: Vec<f32>,
    blocks: Vec<Block>,
    norm: [Vec<f32>; 2],
    join: (Matrix, Vec<f32>),
    last: (Matrix, Vec<f32>),
}

/// `x` times the weights, moved by the bias.
fn through((m, bias): &(Matrix, Vec<f32>), x: &[f32]) -> Vec<f32> {
    let mut out = m.times(x);
    out.par_chunks_mut(bias.len()).for_each(|o| o.iter_mut().zip(bias).for_each(|(o, b)| *o += b));
    out
}

impl Eyes {
    pub fn load(path: &Path) -> Result<Self, String> {
        let file = Gguf::open(path)?;
        let both = |name: &str| Ok::<_, String>([file.floats(&format!("{name}.weight"))?, file.floats(&format!("{name}.bias"))?]);
        let layer = |name: &str| Ok::<_, String>((file.matrix(&format!("{name}.weight"))?, file.floats(&format!("{name}.bias"))?));
        let mut patch = file.floats("v.patch_embd.weight")?;
        // Made for films: a photo is two equal pictures.
        maths::add(&mut patch, &file.floats("v.patch_embd.weight.1")?);
        let blocks = (0..file.number("vision.block_count")?)
            .map(|n| {
                let at = |name: &str| format!("v.blk.{n}.{name}");
                Ok(Block { norm: both(&at("ln1"))?, norm2: both(&at("ln2"))?, qkv: layer(&at("attn_qkv"))?, out: layer(&at("attn_out"))?, up: layer(&at("ffn_up"))?, down: layer(&at("ffn_down"))? })
            })
            .collect::<Result<_, String>>()?;
        Ok(Eyes {
            width: file.number("vision.embedding_length")?,
            heads: file.number("vision.attention.head_count")?,
            patch,
            patch_bias: file.floats("v.patch_embd.bias")?,
            places: file.floats("v.position_embd.weight")?,
            blocks,
            norm: both("v.post_ln")?,
            join: layer("mm.0")?,
            last: layer("mm.2")?,
        })
    }

    /// `photo` as pieces, and how many are in a row. `progress` gets the
    /// share done and says whether to go on; `None` when not.
    pub fn see(&self, photo: &DynamicImage, progress: impl Fn(f64) -> bool) -> Option<(Vec<f32>, usize)> {
        let (w, h) = (photo.width() as f32 / PIECE as f32, photo.height() as f32 / PIECE as f32);
        let scale = (MOST / (w * h)).sqrt().min(ENLARGE);
        let [w, h] = [w, h].map(|side| ((side * scale).round() as u32).max(1));
        let photo = photo.resize_exact(w * PIECE, h * PIECE, FilterType::CatmullRom).to_rgb8();
        let (w, h) = (w as usize * 2, h as usize * 2);
        // Four neighbours follow each other.
        let at: Vec<(usize, usize)> = (0..w * h).map(|i| { let (piece, k) = (i / 4, i % 4); (piece / (w / 2) * 2 + k / 2, piece % (w / 2) * 2 + k % 2) }).collect();
        let mut x: Vec<f32> = at.par_iter().flat_map_iter(|&(row, col)| self.patch(&photo, row, col, w, h)).collect();
        let head = self.width / self.heads;
        let turns: Vec<Vec<(f32, f32)>> = at
            .iter()
            .map(|&(row, col)| {
                let n = head / 4;
                let angles = |p: usize| (0..n).map(move |i| (p as f32 * 10_000f32.powf(-(i as f32) / n as f32)).sin_cos());
                angles(row).chain(angles(col)).collect()
            })
            .collect();
        for (n, b) in self.blocks.iter().enumerate() {
            let mut y = x.clone();
            maths::layer_norm(&mut y, &b.norm[0], &b.norm[1]);
            maths::add(&mut x, &self.compare(b, &y, &turns));
            let mut y = x.clone();
            maths::layer_norm(&mut y, &b.norm2[0], &b.norm2[1]);
            let mut y = through(&b.up, &y);
            maths::each(&mut y, gelu);
            maths::add(&mut x, &through(&b.down, &y));
            if !progress((n + 1) as f64 / self.blocks.len() as f64) {
                return None;
            }
        }
        maths::layer_norm(&mut x, &self.norm[0], &self.norm[1]);
        let mut y = through(&self.join, &x);
        maths::each(&mut y, gelu);
        Some((through(&self.last, &y), w / 2))
    }

    /// The square at `row` and `col` of `h` and `w`.
    fn patch(&self, photo: &RgbImage, row: usize, col: usize, w: usize, h: usize) -> Vec<f32> {
        let mut dots = Vec::with_capacity(3 * PATCH * PATCH);
        for c in 0..3 {
            for y in 0..PATCH {
                dots.extend((0..PATCH).map(|x| f32::from(photo.get_pixel((col * PATCH + x) as u32, (row * PATCH + y) as u32)[c]) / 127.5 - 1.0));
            }
        }
        // The place, between the four nearest known ones.
        let side = (self.places.len() / self.width).isqrt();
        let along = |i: usize, n: usize| { let p = i as f32 * (side - 1) as f32 / (n.max(2) - 1) as f32; (p as usize, (p as usize + 1).min(side - 1), p.fract()) };
        let ((y0, y1, fy), (x0, x1, fx)) = (along(row, h), along(col, w));
        let known = |y: usize, x: usize| &self.places[(y * side + x) * self.width..][..self.width];
        let (a, b, c, d) = (known(y0, x0), known(y0, x1), known(y1, x0), known(y1, x1));
        self.patch
            .chunks(dots.len())
            .enumerate()
            .map(|(i, w)| maths::dot(&dots, Some(w)) + self.patch_bias[i] + (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy)
            .collect()
    }

    /// Every square looks at every other.
    fn compare(&self, b: &Block, x: &[f32], turns: &[Vec<(f32, f32)>]) -> Vec<f32> {
        let (n, d) = (turns.len(), self.width / self.heads);
        let qkv = through(&b.qkv, x);
        let per = 1.0 / (d as f32).sqrt();
        let part = |h: usize, k: usize| qkv.chunks_exact(3 * self.width).map(move |row| &row[k * self.width + h * d..][..d]);
        let all = |h: usize, k: usize| { let mut out = Vec::with_capacity(n * d); part(h, k).for_each(|x| out.extend_from_slice(x)); out };
        let keys: Vec<(Vec<f32>, Vec<f32>)> = (0..self.heads)
            .into_par_iter()
            .map(|h| {
                let mut k = all(h, 1);
                k.chunks_mut(d).zip(turns).for_each(|(k, by)| turn(k, by));
                (k, all(h, 2))
            })
            .collect();
        // Some rows of one head at a time: all scores of a large photo are
        // 100 MB, and there are more processors than fit the heads.
        let mut y = vec![0.0; n * self.width];
        y.par_chunks_mut(ROWS * self.width).enumerate().for_each(|(chunk, y)| {
            let (first, rows) = (chunk * ROWS, y.len() / self.width);
            for (h, (k, v)) in keys.iter().enumerate() {
                let mut q = Vec::with_capacity(rows * d);
                part(h, 0).skip(first).take(rows).for_each(|x| q.extend_from_slice(x));
                q.chunks_mut(d).zip(&turns[first..]).for_each(|(q, by)| turn(q, by));
                let mut scores = maths::product(&q, k, d, true);
                for row in scores.chunks_mut(n) {
                    row.iter_mut().for_each(|s| *s *= per);
                    softmax(row);
                }
                for (y, out) in y.chunks_mut(self.width).zip(maths::product(&scores, v, n, false).chunks(d)) {
                    y[h * d..][..d].copy_from_slice(out);
                }
            }
        });
        through(&b.out, &y)
    }
}
