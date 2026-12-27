/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The arithmetic of the models: products with weights of 4 and 8 bits, and
//! the curves between them.

use rayon::prelude::*;
use rten_gemm::{GemmExecutor, GemmInputA, GemmInputB, GemmOptions};
use rten_tensor::NdTensorView;

/// Weights share a scale in blocks this long, and those a finer one in groups
/// of eight blocks.
pub const BLOCK: usize = 32;
pub const GROUP: usize = 8 * BLOCK;

/// How many rows and vectors are multiplied before the next ones.
const ROWS: usize = 16;
const VECTORS: usize = 16;

/// 256 weights of 4 bits, in a block `scale * scales * q - least * leasts`.
#[derive(Clone)]
pub struct Four {
    pub scale: f32,
    pub least: f32,
    pub scales: [u8; 8],
    pub leasts: [u8; 8],
    /// Two blocks in 32 bytes: the low halves, then the high ones.
    pub q: [[u8; BLOCK]; 4],
}

/// 256 weights of 8 bits, in a block `scales * q`.
#[derive(Clone)]
pub struct Eight {
    scales: [f32; 8],
    q: [[i8; BLOCK]; 8],
}

/// 256 values to multiply weights by, and what each block of them comes to.
/// With one scale for more of them lines got the wrong labels: a few values
/// are far larger than the others.
struct Values {
    of: Eight,
    sums: [f32; 8],
}

fn most(values: &[f32]) -> f32 {
    let mut most = [0.0f32; 8];
    values.as_chunks::<8>().0.iter().for_each(|v| most.iter_mut().zip(v).for_each(|(m, x)| *m = m.max(x.abs())));
    most.into_iter().fold(0.0, f32::max)
}

/// `values` as whole numbers of `1 / per`.
fn whole(values: &[f32], per: f32) -> [i8; BLOCK] {
    // Adding this leaves the nearest whole number in the low bits.
    std::array::from_fn(|i| (values[i] * per + 12_582_912.0).to_bits() as i8)
}

impl Eight {
    /// The first 256 `values`.
    pub fn of(values: &[f32]) -> Self {
        let block = |j: usize| &values[j * BLOCK..][..BLOCK];
        let scales: [f32; 8] = std::array::from_fn(|j| most(block(j)) / 127.0);
        let q: [_; 8] = std::array::from_fn(|j| whole(block(j), if scales[j] > 0.0 { 1.0 / scales[j] } else { 0.0 }));
        Eight { scales, q }
    }
}

impl Values {
    fn of(values: &[f32]) -> Self {
        let of = Eight::of(values);
        Values { sums: std::array::from_fn(|j| of.scales[j] * of.q[j].iter().map(|&q| i32::from(q)).sum::<i32>() as f32), of }
    }
}

enum Groups {
    Four(Vec<Four>),
    Eight(Vec<Eight>),
}

/// Weights to multiply by.
pub struct Matrix {
    rows: usize,
    cols: usize,
    groups: Groups,
}

/// How this processor multiplies bytes.
#[derive(Clone, Copy)]
enum Way {
    #[cfg(target_arch = "aarch64")]
    Dot,
    #[cfg(target_arch = "x86_64")]
    Avx2,
    Plain,
}

fn way() -> Way {
    #[cfg(target_arch = "aarch64")]
    if std::arch::is_aarch64_feature_detected!("dotprod") {
        return Way::Dot;
    }
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma") {
        return Way::Avx2;
    }
    Way::Plain
}

impl Four {
    /// Its scales, and its least values.
    #[inline(always)]
    fn wide(&self) -> ([f32; 8], [f32; 8]) {
        (self.scales.map(|s| self.scale * f32::from(s)), self.leasts.map(|m| self.least * f32::from(m)))
    }
}

#[inline(always)]
fn times(a: &[f32; 8], b: &[f32; 8]) -> [f32; 8] {
    std::array::from_fn(|j| a[j] * b[j])
}

/// The products of the blocks of `a` and those `w` gives.
fn plain(a: &Values, scales: [f32; 8], w: impl Fn(usize, usize) -> i32) -> f32 {
    (0..8).map(|j| scales[j] * (0..BLOCK).map(|i| i32::from(a.of.q[j][i]) * w(j, i)).sum::<i32>() as f32).sum()
}

fn four_plain(row: &[Four], x: &[Values]) -> f32 {
    let one = |(w, a): (&Four, &Values)| {
        let (scales, leasts) = w.wide();
        plain(a, times(&scales, &a.of.scales), |j, i| i32::from((w.q[j / 2][i] >> (j % 2 * 4)) & 15)) - times(&leasts, &a.sums).iter().sum::<f32>()
    };
    row.iter().zip(x).map(one).sum()
}

fn eight_plain(row: &[Eight], x: &[Values]) -> f32 {
    row.iter().zip(x).map(|(w, a)| plain(a, times(&w.scales, &a.of.scales), |j, i| i32::from(w.q[j][i]))).sum()
}

#[cfg(target_arch = "aarch64")]
mod arm {
    use super::{BLOCK, Eight, Four, Values, times};
    use std::arch::aarch64::*;
    use std::arch::asm;

    #[inline]
    #[target_feature(enable = "neon,dotprod")]
    fn load(q: &[i8; BLOCK]) -> (int8x16_t, int8x16_t) {
        // SAFETY: a block is as long as what is read.
        unsafe { (vld1q_s8(q.as_ptr()), vld1q_s8(q.as_ptr().add(16))) }
    }

    /// `sum` with the products of `a` and `w` added, `scale` times, four to a
    /// lane.
    #[inline]
    #[target_feature(enable = "neon,dotprod")]
    fn dot(sum: float32x4_t, a: &[i8; BLOCK], w: (int8x16_t, int8x16_t), scale: f32) -> float32x4_t {
        let a = load(a);
        let mut one = vdupq_n_s32(0);
        // SAFETY: reads and writes only these registers; the processor has
        // `dotprod`.
        unsafe { asm!("sdot {0:v}.4s, {1:v}.16b, {2:v}.16b", "sdot {0:v}.4s, {3:v}.16b, {4:v}.16b", inout(vreg) one, in(vreg) a.0, in(vreg) w.0, in(vreg) a.1, in(vreg) w.1, options(pure, nomem, nostack, preserves_flags)) };
        vfmaq_n_f32(sum, vcvtq_f32_s32(one), scale)
    }

    #[target_feature(enable = "neon,dotprod")]
    pub fn four<const N: usize>(row: &[Four], x: [&[Values]; N]) -> [f32; N] {
        let (mut sums, mut rests, mut scales) = ([vdupq_n_f32(0.0); N], [vdupq_n_f32(0.0); N], [[0.0; 8]; N]);
        for (i, w) in row.iter().enumerate() {
            let (wide, leasts) = w.wide();
            for k in 0..N {
                let a = &x[k][i];
                scales[k] = times(&wide, &a.of.scales);
                // SAFETY: both are as long as what is read.
                let (m, s) = unsafe { (vld1q_f32_x2(leasts.as_ptr()), vld1q_f32_x2(a.sums.as_ptr())) };
                rests[k] = vfmaq_f32(vfmaq_f32(rests[k], m.0, s.0), m.1, s.1);
            }
            for (j, q) in w.q.iter().enumerate() {
                // SAFETY: the blocks are as long as what is read.
                let q = unsafe { (vld1q_u8(q.as_ptr()), vld1q_u8(q.as_ptr().add(16))) };
                let half = vdupq_n_u8(15);
                let low = (vreinterpretq_s8_u8(vandq_u8(q.0, half)), vreinterpretq_s8_u8(vandq_u8(q.1, half)));
                let high = (vreinterpretq_s8_u8(vshrq_n_u8::<4>(q.0)), vreinterpretq_s8_u8(vshrq_n_u8::<4>(q.1)));
                for k in 0..N {
                    let a = &x[k][i].of.q;
                    sums[k] = dot(dot(sums[k], &a[j * 2], low, scales[k][j * 2]), &a[j * 2 + 1], high, scales[k][j * 2 + 1]);
                }
            }
        }
        std::array::from_fn(|k| vaddvq_f32(vsubq_f32(sums[k], rests[k])))
    }

    #[target_feature(enable = "neon,dotprod")]
    pub fn eight<const N: usize>(row: &[Eight], x: [&[Values]; N]) -> [f32; N] {
        let (mut sums, mut scales) = ([vdupq_n_f32(0.0); N], [[0.0; 8]; N]);
        for (i, w) in row.iter().enumerate() {
            for k in 0..N {
                scales[k] = times(&w.scales, &x[k][i].of.scales);
            }
            for (j, q) in w.q.iter().enumerate() {
                let q = load(q);
                for k in 0..N {
                    sums[k] = dot(sums[k], &x[k][i].of.q[j], q, scales[k][j]);
                }
            }
        }
        sums.map(|sum| vaddvq_f32(sum))
    }
}

#[cfg(target_arch = "x86_64")]
mod x86 {
    use super::{BLOCK, Eight, Four, Values, times};
    use std::arch::x86_64::*;

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    fn total(v: __m256) -> f32 {
        let v = _mm_add_ps(_mm256_castps256_ps128(v), _mm256_extractf128_ps::<1>(v));
        let v = _mm_add_ps(v, _mm_movehl_ps(v, v));
        _mm_cvtss_f32(_mm_add_ss(v, _mm_shuffle_ps::<1>(v, v)))
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    fn load(q: &[i8; BLOCK]) -> __m256i {
        // SAFETY: a block is as long as what is read.
        unsafe { _mm256_loadu_si256(q.as_ptr().cast()) }
    }

    /// `sum` with the products of `u` (not negative) and `s` added, `scale`
    /// times, four to a lane.
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    fn dot(sum: __m256, u: __m256i, s: __m256i, scale: f32) -> __m256 {
        let one = _mm256_madd_epi16(_mm256_maddubs_epi16(u, s), _mm256_set1_epi16(1));
        _mm256_fmadd_ps(_mm256_cvtepi32_ps(one), _mm256_set1_ps(scale), sum)
    }

    #[target_feature(enable = "avx2,fma")]
    pub fn four<const N: usize>(row: &[Four], x: [&[Values]; N]) -> [f32; N] {
        let (mut sums, mut rests, mut scales) = ([_mm256_setzero_ps(); N], [_mm256_setzero_ps(); N], [[0.0; 8]; N]);
        let half = _mm256_set1_epi8(15);
        for (i, w) in row.iter().enumerate() {
            let (wide, leasts) = w.wide();
            for k in 0..N {
                let a = &x[k][i];
                scales[k] = times(&wide, &a.of.scales);
                // SAFETY: both are as long as what is read.
                let (m, s) = unsafe { (_mm256_loadu_ps(leasts.as_ptr()), _mm256_loadu_ps(a.sums.as_ptr())) };
                rests[k] = _mm256_fmadd_ps(m, s, rests[k]);
            }
            for (j, q) in w.q.iter().enumerate() {
                // SAFETY: the blocks are as long as what is read.
                let q = unsafe { _mm256_loadu_si256(q.as_ptr().cast()) };
                let (low, high) = (_mm256_and_si256(q, half), _mm256_and_si256(_mm256_srli_epi16::<4>(q), half));
                for k in 0..N {
                    let a = &x[k][i].of.q;
                    sums[k] = dot(dot(sums[k], low, load(&a[j * 2]), scales[k][j * 2]), high, load(&a[j * 2 + 1]), scales[k][j * 2 + 1]);
                }
            }
        }
        std::array::from_fn(|k| total(_mm256_sub_ps(sums[k], rests[k])))
    }

    #[target_feature(enable = "avx2,fma")]
    pub fn eight<const N: usize>(row: &[Eight], x: [&[Values]; N]) -> [f32; N] {
        let (mut sums, mut scales) = ([_mm256_setzero_ps(); N], [[0.0; 8]; N]);
        for (i, w) in row.iter().enumerate() {
            for k in 0..N {
                scales[k] = times(&w.scales, &x[k][i].of.scales);
            }
            for (j, q) in w.q.iter().enumerate() {
                let q = load(q);
                let most = _mm256_abs_epi8(q);
                for k in 0..N {
                    sums[k] = dot(sums[k], most, _mm256_sign_epi8(load(&x[k][i].of.q[j]), q), scales[k][j]);
                }
            }
        }
        sums.map(|sum| total(sum))
    }
}

fn four<const N: usize>(way: Way, row: &[Four], x: [&[Values]; N]) -> [f32; N] {
    match way {
        // SAFETY: `way` found the processor able to.
        #[cfg(target_arch = "aarch64")]
        Way::Dot => unsafe { arm::four(row, x) },
        // SAFETY: as above.
        #[cfg(target_arch = "x86_64")]
        Way::Avx2 => unsafe { x86::four(row, x) },
        Way::Plain => x.map(|x| four_plain(row, x)),
    }
}

fn eight<const N: usize>(way: Way, row: &[Eight], x: [&[Values]; N]) -> [f32; N] {
    match way {
        // SAFETY: `way` found the processor able to.
        #[cfg(target_arch = "aarch64")]
        Way::Dot => unsafe { arm::eight(row, x) },
        // SAFETY: as above.
        #[cfg(target_arch = "x86_64")]
        Way::Avx2 => unsafe { x86::eight(row, x) },
        Way::Plain => x.map(|x| eight_plain(row, x)),
    }
}

impl Matrix {
    pub fn four(cols: usize, groups: Vec<Four>) -> Self {
        Matrix { rows: groups.len() * GROUP / cols, cols, groups: Groups::Four(groups) }
    }

    pub fn eight(cols: usize, groups: Vec<Eight>) -> Self {
        Matrix { rows: groups.len() * GROUP / cols, cols, groups: Groups::Eight(groups) }
    }

    /// Row `row` times the vectors in `x`, which are `per` groups long.
    fn row<const N: usize>(&self, way: Way, row: usize, x: &[Values], per: usize) -> [f32; N] {
        let x = std::array::from_fn(|k| &x[k * per..(k + 1) * per]);
        match &self.groups {
            Groups::Four(g) => four(way, &g[row * per..(row + 1) * per], x),
            Groups::Eight(g) => eight(way, &g[row * per..(row + 1) * per], x),
        }
    }

    /// Each of the vectors in `x` (one after the other) times this.
    pub fn times(&self, x: &[f32]) -> Vec<f32> {
        let (n, per, way) = (x.len() / self.cols, self.cols / GROUP, way());
        let x: Vec<Values> = x.par_chunks(GROUP).with_min_len(16).map(Values::of).collect();
        // Row by row, as the weights lie in memory: some rows with some
        // vectors at a time, which stay in the processor's nearest memory.
        let mut across = vec![0.0; self.rows * n];
        across.par_chunks_mut(n * ROWS).enumerate().for_each(|(chunk, out)| {
            for (v, x) in x.chunks(per * VECTORS).enumerate() {
                for (i, out) in out.chunks_mut(n).enumerate() {
                    let (row, out) = (chunk * ROWS + i, &mut out[v * VECTORS..][..x.len() / per]);
                    let (fours, ones) = out.as_chunks_mut::<4>();
                    let after = fours.len() * 4;
                    for (k, out) in fours.iter_mut().enumerate() {
                        *out = self.row(way, row, &x[k * 4 * per..], per);
                    }
                    for (k, out) in ones.iter_mut().enumerate() {
                        [*out] = self.row(way, row, &x[(after + k) * per..], per);
                    }
                }
            }
        });
        if n == 1 { across } else { turned(&across, n) }
    }
}

/// `m` with its rows (of `cols`) as columns.
fn turned(m: &[f32], cols: usize) -> Vec<f32> {
    let rows = m.len() / cols;
    let mut out = vec![0.0; m.len()];
    out.par_chunks_mut(rows * 16).enumerate().for_each(|(chunk, out)| {
        for (r, row) in m.chunks(cols).enumerate() {
            for (i, out) in out.chunks_mut(rows).enumerate() {
                out[r] = row[chunk * 16 + i];
            }
        }
    });
    out
}

/// The product of `a` (rows of `inner`) and `b` (`cols` to a row), or of `a`
/// and `b` turned (rows of `inner` too).
pub fn product(a: &[f32], b: &[f32], inner: usize, b_turned: bool) -> Vec<f32> {
    let (rows, cols) = (a.len() / inner, b.len() / inner);
    let a = NdTensorView::from_data([rows, inner], a);
    let b = if b_turned { NdTensorView::from_data([cols, inner], b).transposed_view() } else { NdTensorView::from_data([inner, cols], b) };
    let mut out = vec![0.0; rows * cols];
    // The sizes are right by how they are found.
    let _ = GemmExecutor::<f32>::new().gemm(&mut out, GemmInputA::Unpacked(a), GemmInputB::Unpacked(b), GemmOptions::default());
    out
}

trait Transposed<'a> {
    fn transposed_view(self) -> NdTensorView<'a, f32, 2>;
}

impl<'a> Transposed<'a> for NdTensorView<'a, f32, 2> {
    fn transposed_view(self) -> NdTensorView<'a, f32, 2> {
        self.permuted([1, 0])
    }
}

/// `e` to the `x`, to six digits.
#[inline(always)]
pub fn exp(x: f32) -> f32 {
    let x = x.clamp(-87.0, 88.0) * std::f32::consts::LOG2_E;
    // Adding this leaves the nearest whole number in the low bits.
    let whole = x + 12_582_912.0;
    let part = (x - (whole - 12_582_912.0)) * std::f32::consts::LN_2;
    let curve = 1.0 + part * (1.0 + part * (0.5 + part * (0.166_666_67 + part * (0.041_666_67 + part * 0.008_333_334))));
    f32::from_bits(curve.to_bits().wrapping_add(whole.to_bits() << 23))
}

pub fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + exp(-x))
}

pub fn silu(x: f32) -> f32 {
    x * sigmoid(x)
}

pub fn gelu(x: f32) -> f32 {
    // tanh(t) is 2 sigmoid(2t) - 1.
    x * sigmoid(2.0 * 0.797_884_6 * (x + 0.044_715 * x * x * x))
}

/// `x` as shares of one.
pub fn softmax(x: &mut [f32]) {
    let most = x.iter().fold(f32::MIN, |m, v| m.max(*v));
    x.iter_mut().for_each(|v| *v = exp(*v - most));
    let sum = dot(x, None);
    x.iter_mut().for_each(|v| *v /= sum);
}

/// `a` times `b`, or the sum of `a`.
pub fn dot(a: &[f32], b: Option<&[f32]>) -> f32 {
    const LANES: usize = 16;
    let mut sums = [0.0; LANES];
    let (whole, rest) = a.as_chunks::<LANES>();
    match b {
        Some(b) => {
            let (whole_b, rest_b) = b.as_chunks::<LANES>();
            for (a, b) in whole.iter().zip(whole_b) {
                for i in 0..LANES {
                    sums[i] += a[i] * b[i];
                }
            }
            sums.iter().sum::<f32>() + rest.iter().zip(rest_b).map(|(a, b)| a * b).sum::<f32>()
        }
        None => {
            for a in whole {
                for i in 0..LANES {
                    sums[i] += a[i];
                }
            }
            sums.iter().sum::<f32>() + rest.iter().sum::<f32>()
        }
    }
}

/// `x` with every vector as long as `weights` brought to the same size.
pub fn rms_norm(x: &mut [f32], weights: &[f32]) {
    let n = weights.len();
    x.par_chunks_mut(n).with_min_len(16).for_each(|x| {
        let per = 1.0 / (dot(x, Some(x)) / n as f32 + 1e-6).sqrt();
        x.iter_mut().zip(weights).for_each(|(x, w)| *x *= per * w);
    });
}

/// The same around their mean, then moved by `bias`.
pub fn layer_norm(x: &mut [f32], weights: &[f32], bias: &[f32]) {
    let n = weights.len();
    x.par_chunks_mut(n).with_min_len(16).for_each(|x| {
        let mean = dot(x, None) / n as f32;
        x.iter_mut().for_each(|x| *x -= mean);
        let per = 1.0 / (dot(x, Some(x)) / n as f32 + 1e-6).sqrt();
        x.iter_mut().zip(weights).zip(bias).for_each(|((x, w), b)| *x = *x * per * w + b);
    });
}

/// `x + y`, in `x`.
pub fn add(x: &mut [f32], y: &[f32]) {
    x.par_chunks_mut(1 << 14).zip(y.par_chunks(1 << 14)).for_each(|(x, y)| x.iter_mut().zip(y).for_each(|(x, y)| *x += y));
}

/// `curve` of every value.
pub fn each(x: &mut [f32], curve: impl Fn(f32) -> f32 + Sync) {
    x.par_chunks_mut(1 << 14).for_each(|x| x.iter_mut().for_each(|x| *x = curve(*x)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some(n: usize, seed: u32) -> Vec<f32> {
        let mut s = seed;
        (0..n).map(|_| { s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (s >> 8) as f32 / 8_388_608.0 - 1.0 }).collect()
    }

    fn near(a: &[f32], b: &[f32], by: f32) {
        assert_eq!(a.len(), b.len());
        a.iter().zip(b).for_each(|(a, b)| assert!((a - b).abs() < by, "{a} {b}"));
    }

    #[test]
    fn products() {
        let (cols, rows, n) = (512, 20, 23);
        let (w, x) = (some(cols * rows, 1), some(cols * n, 2));
        let right = |w: &[f32]| x.chunks(cols).flat_map(|x| w.chunks(cols).map(|w| w.iter().zip(x).map(|(w, x)| w * x).sum::<f32>()).collect::<Vec<_>>()).collect::<Vec<_>>();
        let eights: Vec<Eight> = w.chunks(GROUP).map(Eight::of).collect();
        near(&Matrix::eight(cols, eights.clone()).times(&x), &right(&w), 0.25);
        near(&product(&x, &w, cols, true), &right(&w), 1e-3);
        near(&product(&x, &turned(&w, cols), cols, false), &right(&w), 1e-3);
        // 4 bits: whole numbers from 0 to 15, some halved, less 3 or 2.
        let q: Vec<u8> = w.iter().map(|w| (w * 7.9 + 8.0) as u8).collect();
        let fours: Vec<Four> = q
            .chunks(GROUP)
            .map(|q| Four { scale: 0.5, least: 1.0, scales: [1, 2, 1, 1, 2, 1, 1, 1], leasts: [3, 3, 2, 3, 3, 3, 3, 2], q: std::array::from_fn(|j| std::array::from_fn(|i| q[j * 64 + i] | (q[j * 64 + 32 + i] << 4))) })
            .collect();
        let w4: Vec<f32> = q.iter().enumerate().map(|(i, q)| { let j = i % GROUP / BLOCK; f32::from(*q) * if j == 1 || j == 4 { 1.0 } else { 0.5 } - if j == 2 || j == 7 { 2.0 } else { 3.0 } }).collect();
        near(&Matrix::four(cols, fours.clone()).times(&x), &right(&w4), 1.0);
        // As the plain way does it.
        let x: Vec<Values> = x.chunks(GROUP).map(Values::of).collect();
        assert!((four_plain(&fours[..2], &x[..2]) - four(way(), &fours[..2], [&x[..2]])[0]).abs() < 1e-2);
        assert!((eight_plain(&eights[..2], &x[..2]) - eight(way(), &eights[..2], [&x[..2]])[0]).abs() < 1e-2);
    }

    #[test]
    fn curves() {
        for x in [-20.0f32, -1.5, -0.01, 0.0, 0.7, 3.0, 40.0] {
            assert!((exp(x) / x.exp() - 1.0).abs() < 2e-5, "{x}");
        }
        assert!((gelu(1.0) - 0.8412).abs() < 1e-3 && (silu(1.0) - 0.7311).abs() < 1e-3);
        let mut x = [1.0, 2.0, 3.0];
        softmax(&mut x);
        near(&x, &[0.0900, 0.2447, 0.6652], 1e-3);
    }
}
