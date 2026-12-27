/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A decoded picture onto the frame's screen: turned, scaled, and in JPEG's
//! colours.

use frame_video::{HEIGHT, WIDTH};

/// Where a plane's samples are in the picture's bytes: the first, from one
/// to the next, and from row to row.
#[derive(Clone, Copy, Debug, Default)]
pub struct Plane {
    pub first: usize,
    pub step: usize,
    pub stride: usize,
}

/// A decoded picture, 4:2:0.
pub struct Picture {
    pub width: usize,
    pub height: usize,
    /// Y, Cb, Cr.
    pub planes: [Plane; 3],
    pub data: Vec<u8>,
    /// Quarter turns clockwise to see it upright.
    pub turns: u8,
    /// Values of 0 to 255, not 16 to 235.
    pub full_range: bool,
    /// The colours of HD video (BT.709), not of JPEG (BT.601).
    pub hd: bool,
}

const W: usize = WIDTH as usize;
const H: usize = HEIGHT as usize;

/// The picture as the frame stores it: Y whole, Cb and Cr halved both ways.
pub struct Screen {
    pub y: Vec<u8>,
    pub cb: Vec<u8>,
    pub cr: Vec<u8>,
}

/// For each of `out` places, the samples it is made of: the first, and
/// their weights in 1/4096. The `out` places span `len` samples from
/// `from`, of `max` there are.
fn weights(out: usize, from: f64, len: f64, max: usize) -> Vec<(usize, Vec<u32>)> {
    let scale = len / out as f64;
    let reach = scale.max(1.0);
    (0..out)
        .map(|i| {
            let center = from + (i as f64 + 0.5) * scale - 0.5;
            let first = (center - reach).ceil().max(0.0) as usize;
            let last = ((center + reach).floor().max(0.0) as usize).min(max - 1);
            let first = first.min(last);
            let raw: Vec<f64> = (first..=last).map(|s| (1.0 - (s as f64 - center).abs() / reach).max(1e-6)).collect();
            let sum: f64 = raw.iter().sum();
            let mut w: Vec<u32> = raw.iter().map(|v| (v / sum * 4096.0) as u32).collect();
            // What rounding lost.
            let rest = 4096 - w.iter().sum::<u32>();
            if let Some(most) = w.iter_mut().max() {
                *most += rest;
            }
            (first, w)
        })
        .collect()
}

/// Scale a plane (`half`: of colour) onto a screen of `w` x `h`, `empty`
/// around it.
fn plane(p: &Picture, which: usize, half: usize, empty: u8) -> Vec<u8> {
    let (w, h) = (W / half, H / half);
    let (sw, sh) = (p.width.div_ceil(half), p.height.div_ceil(half));
    let Plane { first, step, stride } = p.planes[which];
    let (step, stride) = (step as isize, stride as isize);
    let (right, down) = ((sw as isize - 1) * step, (sh as isize - 1) * stride);
    // Upright, and another half turn as the panel sits. `across` and
    // `along` lead to the next sample and row of the turned picture.
    let (start, across, along, tw, th) = match (p.turns + 2) % 4 {
        0 => (0, step, stride, sw, sh),
        1 => (down, -stride, step, sh, sw),
        2 => (right + down, -step, -stride, sw, sh),
        _ => (right, stride, -step, sh, sw),
    };
    let start = first as isize + start;
    let (fw, fh) = (tw as f64, th as f64);
    let (kx, ky) = (w as f64 / fw, h as f64 / fh);
    let covers = super::covers(tw as u32, th as u32);
    let k = if covers { kx.max(ky) } else { kx.min(ky) };
    // Of the picture, what is seen; and how much of the screen it takes.
    let (seen_w, seen_h) = ((w as f64 / k).min(fw), (h as f64 / k).min(fh));
    let on = |seen: f64, all: usize| ((seen * k / 2.0).round() as usize * 2).clamp(2, all);
    let (ow, oh) = (on(seen_w, w), on(seen_h, h));
    let columns = weights(ow, (fw - seen_w) / 2.0, seen_w, tw);
    let rows = weights(oh, (fh - seen_h) / 2.0, seen_h, th);
    let top = rows.first().map_or(0, |r| r.0);
    let bottom = rows.last().map_or(0, |r| r.0 + r.1.len());
    let mut wide = vec![0u32; ow * (bottom - top)];
    for (y, line) in wide.chunks_exact_mut(ow).enumerate() {
        let row = start + (top + y) as isize * along;
        for (out, (x, weights)) in line.iter_mut().zip(&columns) {
            let mut at = row + *x as isize * across;
            let mut sum = 0;
            for w in weights {
                sum += u32::from(p.data[at as usize]) * w;
                at += across;
            }
            // 4 bits more than a byte: enough, and no overflow below.
            *out = sum >> 8;
        }
    }
    let mut out = vec![empty; w * h];
    let (left, above) = ((w - ow) / 2, (h - oh) / 2);
    let mut sums = vec![0u32; ow];
    for (y, (first, weights)) in rows.iter().enumerate() {
        sums.fill(1 << 15);
        for (i, weight) in weights.iter().enumerate() {
            let line = &wide[(first + i - top) * ow..][..ow];
            for (sum, v) in sums.iter_mut().zip(line) {
                *sum += v * weight;
            }
        }
        for (out, sum) in out[(above + y) * w + left..].iter_mut().zip(&sums) {
            *out = (sum >> 16) as u8;
        }
    }
    out
}

/// `p` for the frame.
pub fn screen(p: &Picture) -> Screen {
    let black = if p.full_range { 0 } else { 16 };
    let mut s = Screen { y: plane(p, 0, 1, black), cb: plane(p, 1, 2, 128), cr: plane(p, 2, 2, 128) };
    if p.full_range && !p.hd {
        return s;
    }
    let (low, y_gain, c_gain) = if p.full_range { (0.0, 1.0, 1.0) } else { (16.0, 255.0 / 219.0, 255.0 / 224.0) };
    // BT.709 to BT.601: what Y takes from Cb and Cr, and they from each other.
    let m: [f32; 6] = if p.hd { [0.101_579, 0.196_076, 0.989_854, -0.110_653, -0.072_453, 0.983_398] } else { [0.0, 0.0, 1.0, 0.0, 0.0, 1.0] };
    for (row, y) in s.y.chunks_exact_mut(W).enumerate() {
        let from = row / 2 * (W / 2);
        let (cb, cr) = (&s.cb[from..from + W / 2], &s.cr[from..from + W / 2]);
        for ((pair, cb), cr) in y.chunks_exact_mut(2).zip(cb).zip(cr) {
            let tint = ((f32::from(*cb) - 128.0) * m[0] + (f32::from(*cr) - 128.0) * m[1]) * c_gain + 0.5;
            for y in pair {
                *y = ((f32::from(*y) - low) * y_gain + tint) as u8;
            }
        }
    }
    for (cb, cr) in s.cb.iter_mut().zip(&mut s.cr) {
        let (b, r) = ((f32::from(*cb) - 128.0) * c_gain, (f32::from(*cr) - 128.0) * c_gain);
        *cb = (b * m[2] + r * m[3] + 128.5) as u8;
        *cr = (b * m[4] + r * m[5] + 128.5) as u8;
    }
    s
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A picture whose top left quarter, as seen upright, is white, the
    /// rest black, stored needing `turns`.
    pub fn quarter(width: usize, height: usize, turns: u8) -> Picture {
        let (w, h) = if turns % 2 == 1 { (height, width) } else { (width, height) };
        let mut data = vec![128; w * h * 3 / 2];
        for y in 0..h {
            for x in 0..w {
                // The stored quarter that comes to the top left.
                let (left, top) = (x < w / 2, y < h / 2);
                let white = match turns {
                    0 => left && top,
                    1 => left && !top,
                    2 => !left && !top,
                    _ => !left && top,
                };
                data[y * w + x] = if white { 235 } else { 16 };
            }
        }
        let chroma = |at| Plane { first: at, step: 2, stride: w };
        Picture { width: w, height: h, planes: [Plane { first: 0, step: 1, stride: w }, chroma(w * h), chroma(w * h + 1)], data, turns, full_range: false, hd: true }
    }

    #[test]
    fn turned_and_scaled() {
        for size in [(1920, 1080), (640, 480), (1024, 600)] {
            for turns in 0..4 {
                let s = screen(&quarter(size.0, size.1, turns));
                let at = |x: usize, y: usize| s.y[y * W + x];
                // Stored upside down: the top left is at the bottom right.
                assert_eq!([at(3, 3), at(1020, 3), at(3, 596), at(1020, 596)], [0, 0, 0, 255], "{size:?} {turns}");
                assert!(s.cb.iter().chain(&s.cr).all(|&c| c == 128));
            }
        }
    }

    #[test]
    fn upright_ones_are_whole() {
        for turns in 0..4 {
            let mut p = quarter(720, 1280, turns);
            let n = p.width * p.height;
            p.data[..n].fill(235);
            let s = screen(&p);
            // 600 high, so 338 wide in the middle.
            let row: Vec<usize> = (0..W).filter(|x| s.y[300 * W + x] > 128).collect();
            assert_eq!((row[0], row.len()), (343, 338), "{turns}");
            assert!((0..H).all(|y| s.y[y * W + 512] == 255));
        }
    }
}
