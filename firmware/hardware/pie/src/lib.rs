// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Pixel loops on the ESP32-P4's vector instructions (PIE): 128 bits, eight
//! pixels at once. Every loop is also there in plain Rust (`plain`), for
//! other targets and to check the vector ones against.
//!
//! Colors are RGB555 with red in the low bits; [`CLEAR`] is no color.
//!
//! The SNES's loops are those on [`Wide`] lines. Its pixels have a depth in the upper four bits, bit 11 where
//! they take part in color math, and the color's number in the lower eight.

#![cfg_attr(not(test), no_std)]

pub mod copy;
pub mod plain;
#[cfg(target_arch = "riscv32")]
mod vector;

#[cfg(not(target_arch = "riscv32"))]
pub use plain::*;
#[cfg(target_arch = "riscv32")]
pub use vector::*;

/// Eight pixels, where the vector instructions can load them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C, align(16))]
pub struct Pixels(pub [u16; 8]);

/// Eight samples of sound, where the vector instructions can load them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C, align(16))]
pub struct Eight(pub [i16; 8]);

/// A line of the GBA's screen, 240 pixels.
pub type Line = [Pixels; 30];

/// A line of tiles: one more than fits, as the first may start left of it.
pub type Tiles = [Pixels; 31];

/// A line of the SNES's screen, 256 pixels.
pub type Wide = [Pixels; 32];

/// How many tiles of the SNES reach into a [`Wide`] line.
pub const WIDE_TILES: usize = 33;

/// `N` times eight pixels in a row that the vector instructions can load, used as a slice of pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct Row<const N: usize>(pub [Pixels; N]);

impl<const N: usize> Row<N> {
    pub const ZERO: Self = Self([Pixels([0; 8]); N]);
}

impl<const N: usize> core::ops::Deref for Row<N> {
    type Target = [u16];

    #[inline(always)]
    fn deref(&self) -> &[u16] {
        flat_slice(&self.0)
    }
}

impl<const N: usize> core::ops::DerefMut for Row<N> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut [u16] {
        flat_slice_mut(&mut self.0)
    }
}

/// The pixels of `pixels` one by one.
#[inline(always)]
pub fn flat_slice(pixels: &[Pixels]) -> &[u16] {
    // SAFETY: each `Pixels` is eight `u16`, without padding.
    unsafe { core::slice::from_raw_parts(pixels.as_ptr().cast(), pixels.len() * 8) }
}

/// As [`flat_slice`].
#[inline(always)]
pub fn flat_slice_mut(pixels: &mut [Pixels]) -> &mut [u16] {
    // SAFETY: as in `flat_slice`.
    unsafe { core::slice::from_raw_parts_mut(pixels.as_mut_ptr().cast(), pixels.len() * 8) }
}

/// A line of exactly 256 pixels, if it is where the vector instructions can load it.
pub fn as_wide(pixels: &mut [u16]) -> Option<&mut Wide> {
    // SAFETY: eight `u16` are a `Pixels`, whatever is in them.
    let (before, line, _) = unsafe { pixels.align_to_mut::<Pixels>() };
    line.try_into().ok().filter(|_| before.is_empty())
}

/// The pixels that the vector instructions can load, and those before and behind them.
pub fn split_mut(pixels: &mut [u16]) -> (&mut [u16], &mut [Pixels], &mut [u16]) {
    // SAFETY: eight `u16` are a `Pixels`, whatever is in them.
    unsafe { pixels.align_to_mut() }
}

/// The samples one by one.
#[inline(always)]
pub fn each(samples: &[Eight]) -> &[i16] {
    // SAFETY: each `Eight` is eight `i16`, without padding.
    unsafe { core::slice::from_raw_parts(samples.as_ptr().cast(), samples.len() * 8) }
}

/// As [`each`].
#[inline(always)]
pub fn each_mut(samples: &mut [Eight]) -> &mut [i16] {
    // SAFETY: as in `each`.
    unsafe { core::slice::from_raw_parts_mut(samples.as_mut_ptr().cast(), samples.len() * 8) }
}

/// Memory of `2 * N` halfwords as words, if it is where words can be.
pub fn as_words<const N: usize>(memory: &[u16]) -> Option<&[u32; N]> {
    // SAFETY: two `u16` are a `u32`, whatever is in them.
    let (before, words, _) = unsafe { memory.align_to::<u32>() };
    words.try_into().ok().filter(|_| before.is_empty())
}

/// Whether any pixel of a line has any of these bits.
pub fn has_any(line: &Wide, bits: u16) -> bool {
    let bits = u32::from(bits) * 0x1_0001;
    let words = as_words::<128>(flat_slice(line)).map_or(&[][..], |words| words);
    words.as_chunks::<8>().0.iter().any(|words| words.iter().fold(0, |all, word| all | word) & bits != 0)
}

/// A pixel without a color.
pub const CLEAR: u16 = 0x8000;

/// All pixels zero.
pub static ZERO: Line = [Pixels([0; 8]); 30];
/// All pixels with every bit set.
pub static ONES: Line = [Pixels([0xffff; 8]); 30];
/// All pixels white.
pub static WHITE: Line = [Pixels([0x7fff; 8]); 30];

/// Eight 4-bit pixels, the left one in the low bits, and what color each
/// value has (in the low half; the high half is ignored). Value 0 has none:
/// [`CLEAR`].
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Tile4<'a> {
    pub pixels: u32,
    pub colors: &'a [u32; 16],
}

/// The pixels of `line` one by one.
#[inline(always)]
pub fn flat(line: &Line) -> &[u16; 240] {
    // SAFETY: 30 `Pixels` are 240 `u16`, without padding.
    unsafe { &*core::ptr::from_ref(line).cast() }
}

/// As [`flat`].
#[inline(always)]
pub fn flat_mut(line: &mut Line) -> &mut [u16; 240] {
    // SAFETY: as in `flat`.
    unsafe { &mut *core::ptr::from_mut(line).cast() }
}

/// Compare every vector loop with its plain one on random pixels: how many
/// results differ. Run it on each core after `enable`.
// The parts are not inlined: their lines would stay on the stack of a caller that never ends.
#[cfg(all(target_arch = "riscv32", feature = "selftest"))]
pub fn selftest() -> u32 {
    lines_differ() + wide_lines_differ() + sound_and_turned_differ()
}

#[cfg(all(target_arch = "riscv32", feature = "selftest"))]
#[inline(never)]
fn sound_and_turned_differ() -> u32 {
    let mut seed = 0x9e37_79b9u32;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let mut wrong = 0;
    for round in 0..200usize {
        let mut sound = || -> [Eight; 8] { core::array::from_fn(|_| Eight(core::array::from_fn(|_| next() as i16))) };
        let (samples, sums) = (sound(), sound());
        let levels = sound().map(|level| Pixels(level.0.map(|level| level as u16 & 0x7ff)));
        let (mut c, mut d) = ([sums; 3], [sums; 3]);
        let by = next() as i8;
        vector::scale(&mut c[0], &samples, &levels);
        plain::scale(&mut d[0], &samples, &levels);
        vector::add_scaled::<6>(&mut c[1][round % 8..], &samples, by);
        vector::add_scaled::<7>(&mut c[1][round % 8..], &samples, by);
        plain::add_scaled::<6>(&mut d[1][round % 8..], &samples, by);
        plain::add_scaled::<7>(&mut d[1][round % 8..], &samples, by);
        vector::add_scaled_wrapping(&mut c[2][round % 8..], &samples, by);
        plain::add_scaled_wrapping(&mut d[2][round % 8..], &samples, by);
        wrong += u32::from(c != d);
        // Any numbers are video memory.
        // SAFETY: a page of the chip's ROM, which is always there.
        let memory = unsafe { &*(0x4fc0_0000 as *const [u32; 16384]) };
        let (from, step) = ([next() as i32 >> 8, next() as i32 >> 8], [next() as i32 >> 16, next() as i32 >> 16]);
        let (mut a, mut b) = ([Pixels([0; 8]); 32], [Pixels([0; 8]); 32]);
        vector::turned(&mut a[round % 8..], memory, from, step, 0x1800);
        plain::turned(&mut b[round % 8..], memory, from, step, 0x1800);
        wrong += u32::from(a != b);
    }
    wrong
}

#[cfg(all(target_arch = "riscv32", feature = "selftest"))]
#[inline(never)]
fn lines_differ() -> u32 {
    let mut seed = 0x9e37_79b9u32;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let mut wrong = 0;
    for round in 0..200usize {
        let mut line = |clear: u32| -> Line {
            core::array::from_fn(|_| {
                Pixels(core::array::from_fn(|_| if next() % 4 < clear { CLEAR } else { next() as u16 & 0x7fff }))
            })
        };
        let (upper, lower, colors) = (line(1), line(0), line(1));
        let tiles: Tiles = core::array::from_fn(|i| if i < 30 { line(1)[i] } else { Pixels([7; 8]) });
        let mut mask = || -> Line { core::array::from_fn(|_| Pixels(core::array::from_fn(|_| if next() % 2 == 0 { 0 } else { 0xffff }))) };
        let (some, others) = (mask(), mask());
        let from = round % 8;

        let (mut a, mut b) = ([Pixels([0; 8]); 120], [Pixels([0; 8]); 120]);
        vector::double_line(&mut a, &lower);
        plain::double_line(&mut b, &lower);
        wrong += u32::from(a != b);

        let bank: [[u32; 16]; 16] = core::array::from_fn(|_| core::array::from_fn(|i| if i == 0 { u32::from(CLEAR) } else { next() }));
        let packed: [Tile4; 31] = core::array::from_fn(|i| Tile4 { pixels: if next() % 4 == 0 { 0 } else { next() }, colors: &bank[i % 16] });
        let (mut a, mut b) = (tiles, tiles);
        vector::tiles4(&mut a, &packed);
        plain::tiles4(&mut b, &packed);
        wrong += u32::from(a != b);
        let bytes: [[u32; 2]; 31] = core::array::from_fn(|_| [next(), next()]);
        vector::tiles8(&mut a, &bytes, bank.as_flattened().first_chunk().unwrap_or(&[0; 256]));
        plain::tiles8(&mut b, &bytes, bank.as_flattened().first_chunk().unwrap_or(&[0; 256]));
        wrong += u32::from(a != b);

        let (mut a, mut b) = (upper, upper);
        vector::fill(&mut a, round as u16 * 77);
        plain::fill(&mut b, round as u16 * 77);
        wrong += u32::from(a != b);
        let bits = core::array::from_fn(|_| next());
        vector::hide(&mut a, &bits);
        plain::hide(&mut b, &bits);
        wrong += u32::from(a != b);
        vector::align(&mut a, &tiles, from, &some);
        plain::align(&mut b, &tiles, from, &some);
        wrong += u32::from(a != b);
        (a, b) = (lower, lower);
        vector::over(&mut a, &tiles, from, &some);
        plain::over(&mut b, &tiles, from, &some);
        wrong += u32::from(a != b);
        for (x, y) in [(8, 8), (next() as u16 % 17, next() as u16 % 17), (16, 16), (0, 16)] {
            vector::mix(&mut a, &upper, &lower, &some, &others, x, y);
            plain::mix(&mut b, &upper, &lower, &some, &others, x, y);
            wrong += u32::from(a != b);
        }
        let mut a = [lower, upper, some];
        let mut b = a;
        let [shown, raw, second] = &mut a;
        vector::stack(shown, raw, second, &others, &colors, round % 2 == 0);
        let [shown, raw, second] = &mut b;
        plain::stack(shown, raw, second, &others, &colors, round % 2 == 0);
        wrong += u32::from(a != b);

    }
    wrong
}

#[cfg(all(target_arch = "riscv32", feature = "selftest"))]
#[inline(never)]
fn wide_lines_differ() -> u32 {
    let mut seed = 0x9e37_79b9u32;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let mut wrong = 0;
    for round in 0..200usize {
        let mut wide = |mask: u16| -> Wide {
            core::array::from_fn(|_| Pixels(core::array::from_fn(|_| if next() % 4 == 0 { 0 } else { next() as u16 & mask })))
        };
        let (pixels, layer, below) = (wide(0xf8ff), wide(0xffff), wide(0x7fff));
        let (objects, colors) = (wide(0x03ff), wide(0x7fff));
        let mut mask = || -> Wide { core::array::from_fn(|_| Pixels(core::array::from_fn(|_| if next() % 2 == 0 { 0 } else { 0xffff }))) };
        let (some, others) = (mask(), mask());
        let (mut a, mut b) = (layer, layer);
        vector::nearer(&mut a, &pixels);
        plain::nearer(&mut b, &pixels);
        wrong += u32::from(a != b);
        vector::nearer_shown(&mut a, &below, &some);
        plain::nearer_shown(&mut b, &below, &some);
        wrong += u32::from(a != b);
        let (mut a, mut b) = ([layer, below], [layer, below]);
        let [whole, halved] = &mut a;
        vector::clip(whole, halved, &others, &some);
        let [whole, halved] = &mut b;
        plain::clip(whole, halved, &others, &some);
        wrong += u32::from(a != b);
        let (mut a, mut b) = (a[0], b[0]);
        vector::clear(&mut a, &others, 0x0800);
        plain::clear(&mut b, &others, 0x0800);
        wrong += u32::from(a != b);
        let (mut a, mut b) = (below, below);
        vector::darken(&mut a[round % 4..], round as u16 % 17);
        plain::darken(&mut b[round % 4..], round as u16 % 17);
        wrong += u32::from(a != b);
        let tiles: [u64; WIDE_TILES] =
            core::array::from_fn(|_| u64::from_le_bytes(core::array::from_fn(|_| if next() % 3 == 0 { 0 } else { next() as u8 })));
        let shared: [u16; WIDE_TILES] = core::array::from_fn(|_| next() as u16 & 0xff00);
        vector::fill(&mut a[round % 32..], round as u16);
        plain::fill(&mut b[round % 32..], round as u16);
        wrong += u32::from(a != b);
        vector::tiles_nearer(&mut a, &tiles, &shared, round % 8);
        plain::tiles_nearer(&mut b, &tiles, &shared, round % 8);
        wrong += u32::from(a != b);
        let bits: [u32; 16] = core::array::from_fn(|_| next() & 0xf800);
        vector::mark(&mut a, &objects, &bits);
        plain::mark(&mut b, &objects, &bits);
        wrong += u32::from(a != b);
        let table: [u32; 512] = core::array::from_fn(|_| next());
        for with_math in [false, true] {
            vector::colors(&mut a, &pixels, &table, with_math);
            plain::colors(&mut b, &pixels, &table, with_math);
            wrong += u32::from(a != b);
        }
        let (mut a, mut b) = ([layer; 3], [layer; 3]);
        let fixed = next() as u16 & 0x7fff;
        let [other, math, half] = &mut a;
        vector::plan(other, math, half, &pixels, &layer, &colors, &some, fixed);
        let [other, math, half] = &mut b;
        plain::plan(other, math, half, &pixels, &layer, &colors, &some, fixed);
        wrong += u32::from(a != b);
        for subtract in [false, true] {
            let (mut a, mut b) = (layer, layer);
            vector::blend(&mut a, &below, &colors, &some, &others, subtract);
            plain::blend(&mut b, &below, &colors, &some, &others, subtract);
            wrong += u32::from(a != b);
        }
    }
    wrong
}
