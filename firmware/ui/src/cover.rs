/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Small pictures from big ones: averaged, so they stay smooth.

/// A picture as stored: `w x h` RGB565 pixels, rows `stride` apart. Shown
/// upright by turning it `turns_cw` quarter turns clockwise, then mirroring
/// it left-right if `mirror`.
pub struct Source<'a> {
    pub px: &'a [u16],
    pub stride: usize,
    pub w: usize,
    pub h: usize,
    pub turns_cw: u8,
    pub mirror: bool,
}

/// Most source pixels averaged for one, each way.
const SAMPLES: usize = 4;

/// Fill the `dw x dh` picture `dst` with the middle of `src`, upright.
pub fn cover(src: &Source<'_>, dst: &mut [u16], dw: usize, dh: usize) {
    let sideways = src.turns_cw % 2 == 1;
    let (w, h) = if sideways { (src.h, src.w) } else { (src.w, src.h) };
    if w == 0 || h == 0 || dw == 0 || dh == 0 {
        return;
    }
    // The part of the upright picture with the shape of `dst`.
    let (cw, ch) = if w * dh > h * dw { ((h * dw / dh).max(1), h) } else { (w, (w * dh / dw).max(1)) };
    let (x0, y0) = ((w - cw) / 2, (h - ch) / 2);
    let span = |start: usize, i: usize, part: usize, of: usize| {
        let a = start + i * part / of;
        let b = (start + (i + 1) * part / of).max(a + 1);
        (a..b).step_by(((b - a) / SAMPLES).max(1))
    };
    for (dy, row) in dst.chunks_exact_mut(dw).take(dh).enumerate() {
        for (dx, out) in row.iter_mut().enumerate() {
            let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
            for y in span(y0, dy, ch, dh) {
                for x in span(x0, dx, cw, dw) {
                    let x = if src.mirror { w - 1 - x } else { x };
                    let (sx, sy) = match src.turns_cw % 4 {
                        0 => (x, y),
                        1 => (y, src.h - 1 - x),
                        2 => (src.w - 1 - x, src.h - 1 - y),
                        _ => (src.w - 1 - y, x),
                    };
                    let p = u32::from(src.px.get(sy * src.stride + sx).copied().unwrap_or(0));
                    (r, g, b, n) = (r + (p >> 11), g + (p >> 5 & 63), b + (p & 31), n + 1);
                }
            }
            let mean = |sum: u32| ((sum + n / 2) / n.max(1)) as u16;
            *out = mean(r) << 11 | mean(g) << 5 | mean(b);
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    fn covered(px: &[u16], (w, h): (usize, usize), turns_cw: u8, mirror: bool, (dw, dh): (usize, usize)) -> std::vec::Vec<u16> {
        let mut out = std::vec![0; dw * dh];
        cover(&Source { px, stride: w, w, h, turns_cw, mirror }, &mut out, dw, dh);
        out
    }

    #[test]
    fn crops_and_averages() {
        // The middle two of four columns.
        assert_eq!(covered(&[1, 2, 3, 4, 5, 6, 7, 8], (4, 2), 0, false, (2, 2)), [2, 3, 6, 7]);
        assert_eq!(covered(&[10, 20, 10, 20], (2, 2), 0, false, (1, 1)), [15]);
        // Bigger than the source: pixels repeat.
        assert_eq!(covered(&[7], (1, 1), 0, false, (2, 2)), [7; 4]);
    }

    #[test]
    fn turns_upright() {
        // 1 2 3
        // 4 5 6
        let px = [1, 2, 3, 4, 5, 6];
        assert_eq!(covered(&px, (3, 2), 1, false, (2, 3)), [4, 1, 5, 2, 6, 3]);
        assert_eq!(covered(&px, (3, 2), 2, false, (3, 2)), [6, 5, 4, 3, 2, 1]);
        assert_eq!(covered(&px, (3, 2), 3, false, (2, 3)), [3, 6, 2, 5, 1, 4]);
        assert_eq!(covered(&px, (3, 2), 0, true, (3, 2)), [3, 2, 1, 6, 5, 4]);
    }
}
