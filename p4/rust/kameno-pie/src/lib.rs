// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Pixel loops on the ESP32-P4's vector instructions (PIE): 128 bits, eight
//! pixels at once. Every loop is also there in plain Rust (`plain`), for
//! other targets and to check the vector ones against.
//!
//! Colors are RGB555 with red in the low bits; [`CLEAR`] is no color.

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
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C, align(16))]
pub struct Pixels(pub [u16; 8]);

/// A line of the GBA's screen, 240 pixels.
pub type Line = [Pixels; 30];

/// A line of tiles: one more than fits, as the first may start left of it.
pub type Tiles = [Pixels; 31];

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
// Not inlined: its lines would stay on the stack of a caller that never ends.
#[cfg(all(target_arch = "riscv32", feature = "selftest"))]
#[inline(never)]
pub fn selftest() -> u32 {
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
