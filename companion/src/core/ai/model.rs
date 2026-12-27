/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The language model (Qwen3.5): three of four layers remember what they
//! read in a small state, the fourth looks back at all of it.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use rayon::prelude::*;

use super::gguf::Gguf;
use super::maths::{self, Matrix, dot, exp, sigmoid, silu, softmax};
use super::words::Words;

const EMBEDDING: &str = "token_embd.weight";

/// Looks back: queries and their gates, keys, values.
struct Full {
    q: Matrix,
    k: Matrix,
    v: Matrix,
    out: Matrix,
    q_norm: Vec<f32>,
    k_norm: Vec<f32>,
}

/// Remembers: a gated delta net.
struct Linear {
    qkv: Matrix,
    gate: Matrix,
    alpha: Matrix,
    beta: Matrix,
    /// How fast each head forgets.
    a: Vec<f32>,
    dt: Vec<f32>,
    conv: Vec<f32>,
    norm: Vec<f32>,
    out: Matrix,
}

enum Mix {
    Full(Full),
    Linear(Linear),
}

struct Layer {
    norm: Vec<f32>,
    mix: Mix,
    post_norm: Vec<f32>,
    gate: Matrix,
    up: Matrix,
    down: Matrix,
}

/// What a layer keeps of the text so far.
#[derive(Clone)]
enum Kept {
    /// Keys and values, for each head that has its own.
    Full(Vec<(Vec<f32>, Vec<f32>)>),
    /// The last inputs, and each head's square of numbers.
    Linear(Vec<f32>, Vec<f32>),
}

/// A text read so far.
#[derive(Clone)]
pub struct Text {
    layers: Vec<Kept>,
    /// The place of the next word.
    next: i32,
}

impl Text {
    /// The numbers it consists of.
    fn parts(&mut self) -> Vec<&mut Vec<f32>> {
        let of = self.layers.iter_mut().flat_map(|kept| match kept {
            Kept::Full(heads) => heads.iter_mut().flat_map(|(k, v)| [k, v]).collect::<Vec<_>>(),
            Kept::Linear(last, state) => vec![last, state],
        });
        of.collect()
    }

    /// Write it to `path`, for [`Model::saved`].
    pub fn save(&mut self, path: &Path) -> std::io::Result<()> {
        let part = path.with_extension("part");
        let mut to = BufWriter::new(File::create(&part)?);
        to.write_all(&self.next.to_le_bytes())?;
        for numbers in self.parts() {
            to.write_all(&(numbers.len() as u64).to_le_bytes())?;
            for x in numbers {
                to.write_all(&x.to_le_bytes())?;
            }
        }
        to.into_inner()?.sync_all()?;
        std::fs::rename(part, path)
    }
}

pub struct Model {
    file: Gguf,
    pub words: Words,
    width: usize,
    layers: Vec<Layer>,
    norm: Vec<f32>,
    /// The words it can say, and their weights.
    pub says: Vec<u32>,
    head: Matrix,
    heads: usize,
    kv_heads: usize,
    head_dim: usize,
    rope: usize,
    base: f32,
}

/// The size of a remembering head.
const SIDE: usize = 128;

impl Model {
    /// The model in `path`, which will say only what `says` picks from its
    /// words.
    pub fn load(path: &Path, says: impl FnOnce(&Words) -> Vec<u32>) -> Result<Self, String> {
        let mut file = Gguf::open(path)?;
        let words = Words::new(file.take_texts("tokenizer.ggml.tokens"), file.take_texts("tokenizer.ggml.merges"));
        let says = says(&words);
        let every = file.number("full_attention_interval")?;
        let layers = (0..file.number("block_count")?)
            .into_par_iter()
            .map(|n| {
                let m = |name: &str| file.matrix(&format!("blk.{n}.{name}.weight"));
                let f = |name: &str| file.floats(&format!("blk.{n}.{name}"));
                let mix = if (n + 1) % every == 0 {
                    Mix::Full(Full { q: m("attn_q")?, k: m("attn_k")?, v: m("attn_v")?, out: m("attn_output")?, q_norm: f("attn_q_norm.weight")?, k_norm: f("attn_k_norm.weight")? })
                } else {
                    Mix::Linear(Linear {
                        qkv: m("attn_qkv")?,
                        gate: m("attn_gate")?,
                        alpha: m("ssm_alpha")?,
                        beta: m("ssm_beta")?,
                        a: f("ssm_a")?,
                        dt: f("ssm_dt.bias")?,
                        conv: f("ssm_conv1d.weight")?,
                        norm: f("ssm_norm.weight")?,
                        out: m("ssm_out")?,
                    })
                };
                Ok(Layer { norm: f("attn_norm.weight")?, mix, post_norm: f("post_attention_norm.weight")?, gate: m("ffn_gate")?, up: m("ffn_up")?, down: m("ffn_down")? })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Model {
            width: file.number("embedding_length")?,
            layers,
            norm: file.floats("output_norm.weight")?,
            head: file.some_rows(EMBEDDING, &says)?,
            says,
            heads: file.number("attention.head_count")?,
            kv_heads: file.number("attention.head_count_kv")?,
            head_dim: file.number("attention.key_length")?,
            rope: file.number("rope.dimension_count")?,
            base: file.number("rope.freq_base")? as f32,
            file,
            words,
        })
    }

    pub fn start(&self) -> Text {
        let kept = |l: &Layer| match &l.mix {
            Mix::Full(_) => Kept::Full(vec![(Vec::new(), Vec::new()); self.kv_heads]),
            Mix::Linear(l) => Kept::Linear(vec![0.0; 3 * l.conv.len() / 4], vec![0.0; l.a.len() * SIDE * SIDE]),
        };
        Text { layers: self.layers.iter().map(kept).collect(), next: 0 }
    }

    /// The text of this model in `path`, if it is there and whole.
    pub fn saved(&self, path: &Path) -> Option<Text> {
        let raw = std::fs::read(path).ok()?;
        let mut rest = raw.as_slice();
        let mut text = self.start();
        text.next = i32::from_le_bytes(*rest.split_off(..4)?.as_array()?);
        for numbers in text.parts() {
            let len = usize::try_from(u64::from_le_bytes(*rest.split_off(..8)?.as_array()?)).ok()?;
            let bytes = rest.split_off(..len.checked_mul(4)?)?;
            *numbers = bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
        }
        rest.is_empty().then_some(text)
    }

    /// Read `words` on; how likely each of [`Model::says`] comes next.
    pub fn read(&self, text: &mut Text, words: &[u32]) -> Result<Vec<f32>, String> {
        let x = self.think(text, words)?;
        Ok(self.tell(&x[x.len() - self.width..]))
    }

    /// What it makes of each of `words`, read on.
    fn think(&self, text: &mut Text, words: &[u32]) -> Result<Vec<f32>, String> {
        let mut x = Vec::with_capacity(words.len() * self.width);
        for &word in words {
            x.extend(self.file.row(EMBEDDING, word as usize)?);
        }
        let places: Vec<_> = (text.next..).take(words.len()).map(|p| [p; 3]).collect();
        text.next += words.len() as i32;
        Ok(self.run(text, x, &places))
    }

    /// How likely `words` follow `text`, whose last [`Model::read`] gave
    /// `next`: a logarithm.
    pub fn follows(&self, text: &Text, next: &[f32], words: &[u32]) -> Result<f32, String> {
        let mut text = text.clone();
        let every = self.tell(&self.think(&mut text, words)?);
        let chance = |(word, next): (&u32, &[f32])| self.says.iter().position(|w| w == word).map_or(0.0, |i| next[i]).max(1e-6).ln();
        Ok(words.iter().zip(std::iter::once(next).chain(every.chunks(self.says.len()))).map(chance).sum())
    }

    /// Look at a picture, `cols` pieces to a row.
    pub fn look(&self, text: &mut Text, pieces: Vec<f32>, cols: usize) {
        let n = pieces.len() / self.width;
        let at = |i: usize| [0, (i / cols) as i32, (i % cols) as i32].map(|p| text.next + p);
        let places: Vec<_> = (0..n).map(at).collect();
        text.next += cols.max(n / cols) as i32;
        self.run(text, pieces, &places);
    }

    fn run(&self, text: &mut Text, mut x: Vec<f32>, places: &[[i32; 3]]) -> Vec<f32> {
        for (layer, kept) in self.layers.iter().zip(&mut text.layers) {
            let mut y = x.clone();
            maths::rms_norm(&mut y, &layer.norm);
            let y = match (&layer.mix, kept) {
                (Mix::Full(l), Kept::Full(kv)) => self.look_back(l, kv, &y, places),
                (Mix::Linear(l), Kept::Linear(last, state)) => remember(l, last, state, &y, places.len()),
                _ => continue,
            };
            maths::add(&mut x, &y);
            let mut y = x.clone();
            maths::rms_norm(&mut y, &layer.post_norm);
            let mut gate = layer.gate.times(&y);
            let up = layer.up.times(&y);
            gate.par_chunks_mut(1 << 14).zip(up.par_chunks(1 << 14)).for_each(|(g, u)| g.iter_mut().zip(u).for_each(|(g, u)| *g = silu(*g) * u));
            maths::add(&mut x, &layer.down.times(&gate));
        }
        x
    }

    /// How likely each of [`Model::says`] comes after each word it made `x`
    /// of.
    fn tell(&self, x: &[f32]) -> Vec<f32> {
        let mut x = x.to_vec();
        maths::rms_norm(&mut x, &self.norm);
        let mut out = self.head.times(&x);
        out.chunks_mut(self.says.len()).for_each(softmax);
        out
    }

    fn look_back(&self, l: &Full, kept: &mut [(Vec<f32>, Vec<f32>)], x: &[f32], places: &[[i32; 3]]) -> Vec<f32> {
        let (n, d) = (places.len(), self.head_dim);
        let (q, mut k, v) = (l.q.times(x), l.k.times(x), l.v.times(x));
        maths::rms_norm(&mut k, &l.k_norm);
        let turns: Vec<Vec<(f32, f32)>> = places.iter().map(|p| self.turns(p)).collect();
        for (h, (keys, values)) in kept.iter_mut().enumerate() {
            for (t, by) in turns.iter().enumerate() {
                let at = (t * self.kv_heads + h) * d..(t * self.kv_heads + h + 1) * d;
                turn(&mut k[at.clone()], by);
                keys.extend(&k[at.clone()]);
                values.extend(&v[at]);
            }
        }
        // Each head's queries, then their gates.
        let heads: Vec<Vec<f32>> = (0..self.heads)
            .into_par_iter()
            .map(|h| {
                let mut mine: Vec<f32> = q.chunks(2 * d).skip(h).step_by(self.heads).flat_map(|q| &q[..d]).copied().collect();
                maths::rms_norm(&mut mine, &l.q_norm);
                mine.chunks_mut(d).zip(&turns).for_each(|(q, by)| turn(q, by));
                let (keys, values) = &kept[h * self.kv_heads / self.heads];
                let mut scores = maths::product(&mine, keys, d, true);
                let all = keys.len() / d;
                let per = 1.0 / (d as f32).sqrt();
                for (t, row) in scores.chunks_mut(all).enumerate() {
                    // Only at what came before.
                    let (seen, later) = row.split_at_mut(all - n + t + 1);
                    seen.iter_mut().for_each(|s| *s *= per);
                    softmax(seen);
                    later.fill(0.0);
                }
                maths::product(&scores, values, all, false)
            })
            .collect();
        let mut y = q;
        let mut out = Vec::with_capacity(n * self.heads * d);
        for (i, q) in y.chunks_mut(2 * d).enumerate() {
            let (t, h) = (i / self.heads, i % self.heads);
            out.extend(heads[h][t * d..(t + 1) * d].iter().zip(&q[d..]).map(|(y, g)| y * sigmoid(*g)));
        }
        l.out.times(&out)
    }

    /// How far each pair of numbers turns at a place in the text, or in a
    /// picture's rows and columns.
    fn turns(&self, place: &[i32; 3]) -> Vec<(f32, f32)> {
        let n = self.rope / 2;
        let axis = |i: usize| if i % 3 == 1 { 1 } else if i % 3 == 2 && i < 30 { 2 } else { 0 };
        (0..n).map(|i| (place[axis(i)] as f32 * self.base.powf(-(i as f32) / n as f32)).sin_cos()).collect()
    }
}

/// Turn the pairs of `x` that lie as far apart as `by` is long.
pub fn turn(x: &mut [f32], by: &[(f32, f32)]) {
    let (a, b) = x.split_at_mut(by.len());
    for ((a, b), (sin, cos)) in a.iter_mut().zip(b).zip(by) {
        (*a, *b) = (*a * cos - *b * sin, *a * sin + *b * cos);
    }
}

fn remember(l: &Linear, last: &mut Vec<f32>, state: &mut [f32], x: &[f32], n: usize) -> Vec<f32> {
    let (heads, wide) = (l.a.len(), l.conv.len() / 4);
    // Each number mixed with itself in the three words before.
    let mut raw = std::mem::take(last);
    raw.extend(l.qkv.times(x));
    let mut qkv = vec![0.0; n * wide];
    qkv.par_chunks_mut(wide).enumerate().for_each(|(t, out)| {
        let rows: [&[f32]; 4] = std::array::from_fn(|k| &raw[(t + k) * wide..(t + k + 1) * wide]);
        for (i, (out, w)) in out.iter_mut().zip(l.conv.as_chunks::<4>().0).enumerate() {
            *out = silu(rows[0][i] * w[0] + rows[1][i] * w[1] + rows[2][i] * w[2] + rows[3][i] * w[3]);
        }
    });
    *last = raw.split_off(n * wide);
    let (alpha, beta, gate) = (l.alpha.times(x), l.beta.times(x), l.gate.times(x));
    let per = 1.0 / (SIDE as f32).sqrt();
    let outs: Vec<Vec<f32>> = state
        .par_chunks_mut(SIDE * SIDE)
        .enumerate()
        .map(|(h, s)| {
            let mut out = vec![0.0; n * SIDE];
            for (t, out) in out.chunks_mut(SIDE).enumerate() {
                let part = |k: usize| &qkv[t * wide + (k * heads + h) * SIDE..][..SIDE];
                let unit = |x: &[f32]| -> [f32; SIDE] { let per = 1.0 / dot(x, Some(x)).max(1e-6).sqrt(); std::array::from_fn(|i| x[i] * per) };
                let (q, k, v) = (unit(part(0)), unit(part(1)), part(2));
                let keep = exp((alpha[t * heads + h] + l.dt[h]).exp().ln_1p() * l.a[h]);
                let new = sigmoid(beta[t * heads + h]);
                for ((s, v), out) in s.chunks_mut(SIDE).zip(v).zip(out) {
                    s.iter_mut().for_each(|s| *s *= keep);
                    let by = (v - dot(s, Some(&k))) * new;
                    s.iter_mut().zip(&k).for_each(|(s, k)| *s += by * k);
                    *out = dot(s, Some(&q)) * per;
                }
            }
            maths::rms_norm(&mut out, &l.norm);
            out
        })
        .collect();
    let mut y = Vec::with_capacity(n * heads * SIDE);
    for (i, gate) in gate.chunks(SIDE).enumerate() {
        let (t, h) = (i / heads, i % heads);
        y.extend(outs[h][t * SIDE..(t + 1) * SIDE].iter().zip(gate).map(|(y, g)| y * silu(*g)));
    }
    l.out.times(&y)
}
