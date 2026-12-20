/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Baseline JPEG to RGB565 at 1/1, 1/2, 1/4 or 1/8 size.
//!
//! For photos too large to decode whole (a 20 MP picture is 40 MB in
//! RGB565). Each 8x8 block keeps only its top-left N x N coefficients
//! (N = 8 / scale) and goes through an N-point inverse DCT, as libjpeg's
//! reduced-size decoding does, so the picture comes out already small.
//! It is decoded MCU by MCU straight into the output: the only memory is
//! [`Decoder`] (about 11 KB, all zeros to start) and the output.
//!
//! Supported: baseline and extended-sequential Huffman (SOF0/SOF1, 8-bit),
//! grayscale or YCbCr with sampling factors of 1 or 2, restart markers.
//! Progressive, arithmetic-coded and 12-bit pictures are refused.

#![no_std]

/// Why a picture was not decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// A JPEG this decoder does not take.
    Unsupported(&'static str),
    /// The data ends early or makes no sense.
    Corrupt(&'static str),
    /// The output buffer is too small for the picture at this scale.
    Output,
}

/// The picture's full size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info {
    pub width: u32,
    pub height: u32,
}

impl Info {
    /// Size at 1/`scale`, rounded up.
    pub fn scaled(&self, scale: u32) -> (u32, u32) {
        let s = scale.max(1);
        (self.width.div_ceil(s), self.height.div_ceil(s))
    }
}

/// Zigzag position to natural (row * 8 + column) order.
const ZIGZAG: [u8; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57,
    50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

// cos(k pi / 16).
const S: f32 = core::f32::consts::FRAC_1_SQRT_2;
const C1: f32 = 0.980_785_3;
const C2: f32 = 0.923_879_5;
const C3: f32 = 0.831_469_6;
const C5: f32 = 0.555_570_2;
const C6: f32 = 0.382_683_43;
const C7: f32 = 0.195_090_32;

/// `C(u) cos((2x + 1) u pi / 2N)` for N = 8, 4, 2, 1: `[x][u]`.
const COS8: [[f32; 8]; 8] = [
    [S, C1, C2, C3, S, C5, C6, C7],
    [S, C3, C6, -C7, -S, -C1, -C2, -C5],
    [S, C5, -C6, -C1, -S, C7, C2, C3],
    [S, C7, -C2, -C5, S, C3, -C6, -C1],
    [S, -C7, -C2, C5, S, -C3, -C6, C1],
    [S, -C5, -C6, C1, -S, -C7, C2, -C3],
    [S, -C3, C6, C7, -S, C1, -C2, C5],
    [S, -C1, C2, -C3, S, -C5, C6, -C7],
];
const COS4: [[f32; 8]; 8] = pad([[S, C2, S, C6], [S, C6, -S, -C2], [S, -C6, -S, C2], [S, -C2, S, -C6]]);
const COS2: [[f32; 8]; 8] = pad([[S, S], [S, -S]]);
const COS1: [[f32; 8]; 8] = pad([[S]]);

const fn pad<const N: usize>(t: [[f32; N]; N]) -> [[f32; 8]; 8] {
    let mut out = [[0.0; 8]; 8];
    let mut x = 0;
    while x < N {
        let mut u = 0;
        while u < N {
            out[x][u] = t[x][u];
            u += 1;
        }
        x += 1;
    }
    out
}

/// A Huffman table: a 9-bit lookahead, then the canonical code by length.
#[derive(Clone, Copy)]
struct Huffman {
    /// For the next 9 bits: `length << 8 | value`, or 0 for a longer code.
    fast: [u16; 512],
    /// Largest code of each length 1..=16 (index 0 unused), -1 if none.
    max_code: [i32; 18],
    /// Value index of the first code of each length, minus that code.
    offset: [i32; 17],
    values: [u8; 256],
    defined: bool,
}

/// One component of the frame.
#[derive(Clone, Copy, Default)]
struct Component {
    id: u8,
    h: u8,
    v: u8,
    quant: u8,
    dc: u8,
    ac: u8,
    /// DC prediction.
    pred: i32,
}

/// The decoder's state: tables and the current MCU. All zeros is a valid
/// start (`Box::new_zeroed`), and one decoder can be reused.
pub struct Decoder {
    /// Quantization tables in zigzag order.
    quant: [[u16; 64]; 4],
    /// DC tables 0-1, then AC tables 0-1.
    huffman: [Huffman; 4],
    components: [Component; 3],
    count: usize,
    restart_interval: u32,
    /// The reduced samples of each component for one MCU: up to 16x16.
    samples: [[u8; 256]; 3],
}

impl Default for Decoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Decoder {
    pub const fn new() -> Self {
        const H: Huffman = Huffman { fast: [0; 512], max_code: [0; 18], offset: [0; 17], values: [0; 256], defined: false };
        const C: Component = Component { id: 0, h: 0, v: 0, quant: 0, dc: 0, ac: 0, pred: 0 };
        Decoder {
            quant: [[0; 64]; 4],
            huffman: [H; 4],
            components: [C; 3],
            count: 0,
            restart_interval: 0,
            samples: [[0; 256]; 3],
        }
    }
}

/// Reads a JPEG's size from its frame header.
pub fn info(data: &[u8]) -> Result<Info, Error> {
    let mut pos = 2;
    if data.get(..2) != Some(&[0xFF, 0xD8]) {
        return Err(Error::Corrupt("not a JPEG"));
    }
    loop {
        let (marker, body, next) = segment(data, pos)?;
        match marker {
            0xC0..=0xCF if !matches!(marker, 0xC4 | 0xC8 | 0xCC) => {
                let height = u32::from(be16(body, 1)?);
                let width = u32::from(be16(body, 3)?);
                return Ok(Info { width, height });
            }
            0xDA | 0xD9 => return Err(Error::Corrupt("no frame header")),
            _ => pos = next,
        }
    }
}

fn be16(data: &[u8], at: usize) -> Result<u16, Error> {
    match data.get(at..at + 2) {
        Some(&[a, b]) => Ok(u16::from_be_bytes([a, b])),
        _ => Err(Error::Corrupt("short segment")),
    }
}

/// The segment at `pos` (a marker): its marker byte, body and the position after it.
fn segment(data: &[u8], mut pos: usize) -> Result<(u8, &[u8], usize), Error> {
    // Fill bytes (0xFF) may come before a marker.
    while data.get(pos) == Some(&0xFF) && data.get(pos + 1) == Some(&0xFF) {
        pos += 1;
    }
    if data.get(pos) != Some(&0xFF) {
        return Err(Error::Corrupt("expected a marker"));
    }
    let marker = *data.get(pos + 1).ok_or(Error::Corrupt("ends early"))?;
    if matches!(marker, 0xD0..=0xD9 | 0x01) {
        return Ok((marker, &[], pos + 2));
    }
    let len = usize::from(be16(data, pos + 2)?);
    let body = data.get(pos + 4..pos + 2 + len).ok_or(Error::Corrupt("ends early"))?;
    Ok((marker, body, pos + 2 + len))
}

/// Reads the entropy-coded data, removing stuffed zeros; stops at a marker.
struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    acc: u32,
    count: u32,
    /// A marker was reached: feed zeros.
    marker: bool,
}

impl<'a> Bits<'a> {
    fn fill(&mut self) {
        while self.count <= 24 {
            let mut byte = 0;
            if !self.marker {
                match (self.data.get(self.pos), self.data.get(self.pos + 1)) {
                    (Some(0xFF), Some(0x00)) => {
                        byte = 0xFF;
                        self.pos += 2;
                    }
                    (Some(0xFF), _) | (None, _) => self.marker = true,
                    (Some(&b), _) => {
                        byte = b;
                        self.pos += 1;
                    }
                }
            }
            self.acc |= u32::from(byte) << (24 - self.count);
            self.count += 8;
        }
    }

    /// The next `n` (1..=16) bits.
    fn take(&mut self, n: u32) -> u32 {
        self.fill();
        let v = self.acc >> (32 - n);
        self.acc <<= n;
        self.count -= n;
        v
    }

    fn huffman(&mut self, t: &Huffman) -> Result<u8, Error> {
        self.fill();
        let fast = t.fast[(self.acc >> 23) as usize];
        if fast != 0 {
            let len = u32::from(fast >> 8);
            self.acc <<= len;
            self.count -= len;
            return Ok(fast as u8);
        }
        let mut code = 0i32;
        for len in 1..=16 {
            code = (code << 1) | (self.acc >> 31) as i32;
            self.acc <<= 1;
            self.count -= 1;
            if code <= t.max_code[len] {
                let index = code + t.offset[len];
                return t.values.get(index as usize).copied().ok_or(Error::Corrupt("bad Huffman code"));
            }
        }
        Err(Error::Corrupt("bad Huffman code"))
    }

    /// Past the RSTn marker that ends a restart interval.
    fn restart(&mut self) {
        self.acc = 0;
        self.count = 0;
        self.marker = false;
        while self.pos + 1 < self.data.len() {
            if self.data[self.pos] == 0xFF && (0xD0..=0xD7).contains(&self.data[self.pos + 1]) {
                self.pos += 2;
                return;
            }
            self.pos += 1;
        }
    }
}

/// A coefficient's value from its category `s` and `s` raw bits.
fn extend(v: u32, s: u32) -> i32 {
    if s == 0 {
        0
    } else if v < 1 << (s - 1) {
        v as i32 - (1 << s) + 1
    } else {
        v as i32
    }
}

fn build_huffman(body: &[u8]) -> Result<(usize, Huffman, usize), Error> {
    let class_id = *body.first().ok_or(Error::Corrupt("short DHT"))?;
    let counts = body.get(1..17).ok_or(Error::Corrupt("short DHT"))?;
    let total: usize = counts.iter().map(|&c| usize::from(c)).sum();
    let values = body.get(17..17 + total).ok_or(Error::Corrupt("short DHT"))?;
    if total > 256 {
        return Err(Error::Corrupt("DHT too long"));
    }
    let slot = match class_id {
        0x00 | 0x01 => usize::from(class_id),
        0x10 | 0x11 => 2 + usize::from(class_id & 1),
        _ => return Err(Error::Unsupported("Huffman table id")),
    };
    let mut t = Huffman { fast: [0; 512], max_code: [-1; 18], offset: [0; 17], values: [0; 256], defined: true };
    t.values[..total].copy_from_slice(values);
    let mut code = 0i32;
    let mut k = 0usize;
    for len in 1..=16usize {
        let n = usize::from(counts[len - 1]);
        t.offset[len] = k as i32 - code;
        for _ in 0..n {
            if len <= 9 {
                let shift = 9 - len;
                let first = (code as usize) << shift;
                for slot in t.fast.iter_mut().skip(first).take(1 << shift) {
                    *slot = (len as u16) << 8 | u16::from(t.values[k]);
                }
            }
            code += 1;
            k += 1;
        }
        t.max_code[len] = if n > 0 { code - 1 } else { -1 };
        code <<= 1;
    }
    t.max_code[17] = i32::MAX;
    Ok((slot, t, 17 + total))
}

impl Decoder {
    /// Decode `data` at 1/`scale` (1, 2, 4 or 8) into `out`: RGB565 rows of
    /// `stride` pixels, [`Info::scaled`] of them used.
    pub fn decode(&mut self, data: &[u8], scale: u32, out: &mut [u16], stride: usize) -> Result<Info, Error> {
        let n: usize = match scale {
            1 => 8,
            2 => 4,
            4 => 2,
            8 => 1,
            _ => return Err(Error::Unsupported("scale")),
        };
        if data.get(..2) != Some(&[0xFF, 0xD8]) {
            return Err(Error::Corrupt("not a JPEG"));
        }
        self.restart_interval = 0;
        self.count = 0;
        for t in &mut self.huffman {
            t.defined = false;
        }
        let mut info = None;
        let mut pos = 2;
        loop {
            let (marker, body, next) = segment(data, pos)?;
            match marker {
                0xDB => self.read_quant(body)?,
                0xC4 => {
                    let mut rest = body;
                    while !rest.is_empty() {
                        let (slot, table, used) = build_huffman(rest)?;
                        self.huffman[slot] = table;
                        rest = rest.get(used..).unwrap_or(&[]);
                    }
                }
                0xDD => self.restart_interval = u32::from(be16(body, 0)?),
                0xC0 | 0xC1 => info = Some(self.read_frame(body)?),
                0xC2 => return Err(Error::Unsupported("progressive")),
                0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => return Err(Error::Unsupported("not baseline")),
                0xDA => {
                    let info = info.ok_or(Error::Corrupt("scan before frame"))?;
                    self.read_scan(body)?;
                    let (w, h) = info.scaled(scale);
                    if stride < w as usize || out.len() < stride * (h as usize - 1) + w as usize {
                        return Err(Error::Output);
                    }
                    self.scan(data.get(next..).unwrap_or(&[]), info, n, scale, out, stride)?;
                    return Ok(info);
                }
                0xD9 => return Err(Error::Corrupt("no scan")),
                _ => {}
            }
            pos = next;
        }
    }

    fn read_quant(&mut self, mut body: &[u8]) -> Result<(), Error> {
        while let Some(&pq_tq) = body.first() {
            let wide = pq_tq >> 4 != 0;
            let table = self.quant.get_mut(usize::from(pq_tq & 3)).ok_or(Error::Corrupt("DQT"))?;
            let len = if wide { 128 } else { 64 };
            let values = body.get(1..1 + len).ok_or(Error::Corrupt("short DQT"))?;
            for (k, q) in table.iter_mut().enumerate() {
                *q = if wide { u16::from_be_bytes([values[2 * k], values[2 * k + 1]]) } else { u16::from(values[k]) };
            }
            body = body.get(1 + len..).unwrap_or(&[]);
        }
        Ok(())
    }

    fn read_frame(&mut self, body: &[u8]) -> Result<Info, Error> {
        if body.first() != Some(&8) {
            return Err(Error::Unsupported("not 8-bit"));
        }
        let height = u32::from(be16(body, 1)?);
        let width = u32::from(be16(body, 3)?);
        let count = usize::from(*body.get(5).ok_or(Error::Corrupt("short SOF"))?);
        if !(count == 1 || count == 3) || width == 0 || height == 0 {
            return Err(Error::Unsupported("components"));
        }
        for (i, slot) in self.components.iter_mut().take(count).enumerate() {
            let c = body.get(6 + 3 * i..9 + 3 * i).ok_or(Error::Corrupt("short SOF"))?;
            let (h, v) = (c[1] >> 4, c[1] & 15);
            if !(1..=2).contains(&h) || !(1..=2).contains(&v) || c[2] > 3 {
                return Err(Error::Unsupported("sampling"));
            }
            *slot = Component { id: c[0], h, v, quant: c[2], ..Component::default() };
        }
        self.count = count;
        Ok(Info { width, height })
    }

    fn read_scan(&mut self, body: &[u8]) -> Result<(), Error> {
        let ns = usize::from(*body.first().ok_or(Error::Corrupt("short SOS"))?);
        if ns != self.count {
            return Err(Error::Unsupported("non-interleaved scan"));
        }
        for i in 0..ns {
            let s = body.get(1 + 2 * i..3 + 2 * i).ok_or(Error::Corrupt("short SOS"))?;
            let c = self.components[..self.count].iter_mut().find(|c| c.id == s[0]).ok_or(Error::Corrupt("SOS component"))?;
            c.dc = s[1] >> 4 & 1;
            c.ac = s[1] & 1;
            c.pred = 0;
        }
        for c in &self.components[..self.count] {
            if !self.huffman[usize::from(c.dc)].defined || !self.huffman[2 + usize::from(c.ac)].defined {
                return Err(Error::Corrupt("missing Huffman table"));
            }
        }
        Ok(())
    }

    fn scan(&mut self, data: &[u8], info: Info, n: usize, scale: u32, out: &mut [u16], stride: usize) -> Result<(), Error> {
        let comps = self.count;
        let hmax = self.components[..comps].iter().map(|c| c.h).max().unwrap_or(1) as usize;
        let vmax = self.components[..comps].iter().map(|c| c.v).max().unwrap_or(1) as usize;
        let (mcu_w, mcu_h) = (8 * hmax, 8 * vmax);
        let mcus_x = (info.width as usize).div_ceil(mcu_w);
        let mcus_y = (info.height as usize).div_ceil(mcu_h);
        let (out_w, out_h) = info.scaled(scale);
        let (out_w, out_h) = (out_w as usize, out_h as usize);
        let cos = match n {
            8 => &COS8,
            4 => &COS4,
            2 => &COS2,
            _ => &COS1,
        };
        let mut bits = Bits { data, pos: 0, acc: 0, count: 0, marker: false };
        let mut left = self.restart_interval;
        let mut coef = [0f32; 64];
        for my in 0..mcus_y {
            for mx in 0..mcus_x {
                if self.restart_interval != 0 {
                    if left == 0 {
                        bits.restart();
                        for c in &mut self.components[..comps] {
                            c.pred = 0;
                        }
                        left = self.restart_interval;
                    }
                    left -= 1;
                }
                for ci in 0..comps {
                    let c = self.components[ci];
                    // This component's samples for the MCU are (h * n) wide.
                    let row = usize::from(c.h) * n;
                    for by in 0..usize::from(c.v) {
                        for bx in 0..usize::from(c.h) {
                            self.block(&mut bits, ci, n, &mut coef)?;
                            let samples = &mut self.samples[ci];
                            idct(&coef, n, cos, |x, y, v| {
                                if let Some(s) = samples.get_mut((by * n + y) * row + bx * n + x) {
                                    *s = v;
                                }
                            });
                        }
                    }
                }
                // Colour-convert the MCU into the output. Sampling factors
                // are 1 or 2, so each component's sample is at the pixel's
                // position or half of it (shifts, not divisions).
                let (ox, oy) = (mx * hmax * n, my * vmax * n);
                let shift = |ci: usize| {
                    let c = &self.components[ci];
                    (usize::from(c.h) < hmax, usize::from(c.v) < vmax, usize::from(c.h) * n)
                };
                let (luma, cb, cr) = (shift(0), shift(1.min(comps - 1)), shift(2.min(comps - 1)));
                let at = |s: (bool, bool, usize), x: usize, y: usize| (y >> s.1 as usize) * s.2 + (x >> s.0 as usize);
                let [ys, cbs, crs] = &self.samples;
                for y in 0..(vmax * n).min(out_h.saturating_sub(oy)) {
                    let start = (oy + y) * stride + ox;
                    let width = (hmax * n).min(out_w.saturating_sub(ox));
                    let Some(line) = out.get_mut(start..start + width) else { break };
                    for (x, dst) in line.iter_mut().enumerate() {
                        let yv = i32::from(ys[at(luma, x, y) & 255]);
                        *dst = if comps == 1 {
                            rgb565(yv, yv, yv)
                        } else {
                            ycbcr(yv, i32::from(cbs[at(cb, x, y) & 255]) - 128, i32::from(crs[at(cr, x, y) & 255]) - 128)
                        };
                    }
                }
            }
        }
        Ok(())
    }

    /// One 8x8 block: its first `n x n` coefficients, dequantized, into `coef`
    /// (rows of 8).
    fn block(&mut self, bits: &mut Bits<'_>, ci: usize, n: usize, coef: &mut [f32; 64]) -> Result<(), Error> {
        let c = self.components[ci];
        let q = &self.quant[usize::from(c.quant)];
        let dc_table = &self.huffman[usize::from(c.dc)];
        let ac_table = &self.huffman[2 + usize::from(c.ac)];
        for y in 0..n {
            coef[y * 8..y * 8 + n].fill(0.0);
        }
        let s = u32::from(bits.huffman(dc_table)?);
        if s > 11 {
            return Err(Error::Corrupt("DC"));
        }
        let pred = c.pred + extend(if s == 0 { 0 } else { bits.take(s) }, s);
        self.components[ci].pred = pred;
        coef[0] = (pred * i32::from(q[0])) as f32;
        let mut k = 1;
        while k < 64 {
            let rs = bits.huffman(ac_table)?;
            let (r, s) = (usize::from(rs >> 4), u32::from(rs & 15));
            if s == 0 {
                if r == 15 {
                    k += 16;
                    continue;
                }
                break;
            }
            k += r;
            let v = extend(bits.take(s), s);
            if let (Some(&z), Some(&qk)) = (ZIGZAG.get(k), q.get(k)) {
                let (row, col) = (usize::from(z) / 8, usize::from(z) % 8);
                if row < n && col < n {
                    coef[usize::from(z)] = (v * i32::from(qk)) as f32;
                }
            }
            k += 1;
        }
        Ok(())
    }
}

/// The N-point inverse DCT of the top-left `n x n` of `coef`:
/// `f(x, y) = 1/4 sum C(u) C(v) F(v, u) cos(..x..u) cos(..y..v)`, plus 128.
fn idct(coef: &[f32; 64], n: usize, cos: &[[f32; 8]; 8], mut put: impl FnMut(usize, usize, u8)) {
    // Rows first: tmp[v][x] = sum over u of F(v, u) C(u) cos.
    let mut tmp = [0f32; 64];
    for v in 0..n {
        for x in 0..n {
            let mut sum = 0.0;
            for u in 0..n {
                sum += coef[v * 8 + u] * cos[x][u];
            }
            tmp[v * 8 + x] = sum;
        }
    }
    for (y, cos_y) in cos.iter().take(n).enumerate() {
        for x in 0..n {
            let mut sum = 0.0;
            for v in 0..n {
                sum += tmp[v * 8 + x] * cos_y[v];
            }
            let value = sum * 0.25 + 128.5;
            put(x, y, if value <= 0.0 { 0 } else if value >= 255.0 { 255 } else { value as u8 });
        }
    }
}

fn rgb565(r: i32, g: i32, b: i32) -> u16 {
    let c = |v: i32| v.clamp(0, 255) as u16;
    (c(r) & 0xF8) << 8 | (c(g) & 0xFC) << 3 | c(b) >> 3
}

/// JFIF YCbCr (chroma centred on 0) to RGB565, in 16.16 fixed point.
fn ycbcr(y: i32, cb: i32, cr: i32) -> u16 {
    let r = y + ((91881 * cr + 32768) >> 16);
    let g = y - ((22554 * cb + 46802 * cr - 32768) >> 16);
    let b = y + ((116130 * cb + 32768) >> 16);
    rgb565(r, g, b)
}

#[cfg(test)]
mod tests;
