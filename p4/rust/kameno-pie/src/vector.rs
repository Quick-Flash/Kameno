// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The loops on the vector instructions.
//!
//! The compiler does not know them, so they are written as numbers: those of
//! chip v3 (xespv 2.2; older chips use others). It does not know the
//! registers q0-q7 either: each `asm!` block loads all it uses, and leaves
//! nothing in them for another. Tasks only switch between blocks, and no
//! interrupt handler may use them, as nothing saves them.

use core::arch::asm;

use crate::{CLEAR, Eight, Line, Pixels, Tile4, WIDE_TILES, Tiles, Wide};

/// A base register's bits: only x8-x15 and x24-x31 can be one.
const fn base(x: u32) -> u32 {
    assert!(matches!(x, 8..=15 | 24..=31));
    (x >> 4) << 18 | (x & 7) << 15
}

/// The bits of `bytes`, added to the base register afterwards.
const fn step(bytes: i32) -> u32 {
    assert!(bytes % 16 == 0 && bytes >= -2048 && bytes < 2048);
    let step = (bytes / 16) as u32 & 0xff;
    (step >> 3) << 26 | (step & 7) << 7
}

/// `esp.vld.128.ip q, x, bytes`
const fn load(q: u32, x: u32, bytes: i32) -> u32 {
    0x0310_001f | q << 10 | base(x) | step(bytes)
}

/// `esp.vst.128.ip q, x, bytes`
const fn store(q: u32, x: u32, bytes: i32) -> u32 {
    0x8310_001f | q << 10 | base(x) | step(bytes)
}

/// `esp.andq z, x, y`
const fn and(z: u32, x: u32, y: u32) -> u32 {
    0x0180_001f | z << 7 | x << 29 | y << 26
}

/// `esp.orq z, x, y`
const fn or(z: u32, x: u32, y: u32) -> u32 {
    0x0100_001f | z << 7 | x << 29 | y << 26
}

/// `esp.vadd.u16 z, x, y`
const fn add16(z: u32, x: u32, y: u32) -> u32 {
    0x0284_231b | z << 20 | x << 29 | y << 26
}

/// `esp.movx.w.sar x`: the shift count.
const fn shift_by(x: u32) -> u32 {
    0x90c0_201b | base(x)
}

/// `esp.vsr.u32 z, y`
const fn right32(z: u32, y: u32) -> u32 {
    0x8014_201b | z << 10 | y << 26
}

/// `esp.vsl.u32 z, y`
const fn left32(z: u32, y: u32) -> u32 {
    0x8004_201b | z << 10 | y << 26
}

/// `esp.vzip.16 x, y`: their halfwords in turn, the first eight in `x`.
const fn zip16(x: u32, y: u32) -> u32 {
    0x0282_201b | x << 29 | y << 26
}

/// `esp.notq z, x`
const fn not(z: u32, x: u32) -> u32 {
    0x0184_001f | z << 7 | x << 29
}

/// `esp.xorq z, x, y`
const fn xor(z: u32, x: u32, y: u32) -> u32 {
    0x0104_001f | z << 7 | x << 29 | y << 26
}

/// `esp.vcmp.eq.s16 z, x, y`: all bits set where equal.
const fn equal16(z: u32, x: u32, y: u32) -> u32 {
    0x0341_801f | z << 7 | x << 29 | y << 26
}

/// `esp.vmin.u16 z, x, y`
const fn min16(z: u32, x: u32, y: u32) -> u32 {
    0x0344_981f | z << 7 | x << 29 | y << 26
}

/// `esp.vmax.u16 z, x, y`
const fn max16(z: u32, x: u32, y: u32) -> u32 {
    0x0344_181f | z << 7 | x << 29 | y << 26
}

/// `esp.vcmp.gt.u16 z, x, y`: all bits set where `x` is larger.
const fn larger16(z: u32, x: u32, y: u32) -> u32 {
    0x0345_001f | z << 7 | x << 29 | y << 26
}

/// `esp.vsub.u16 z, x, y`: it stays at 0 if it would be less.
const fn sub16(z: u32, x: u32, y: u32) -> u32 {
    0x0285_271b | z << 20 | x << 29 | y << 26
}

/// `esp.vmul.u16 z, x, y`: the products, shifted right by the shift count.
const fn mul16(z: u32, x: u32, y: u32) -> u32 {
    0x03c4_001f | z << 7 | x << 29 | y << 26
}

/// `esp.vadd.s16 z, x, y, sat`: it stays at the smallest or largest if it would be beyond.
const fn add_signed16(z: u32, x: u32, y: u32) -> u32 {
    0x0287_231b | z << 20 | x << 29 | y << 26
}

/// `esp.vmul.s16 z, x, y`: the products, shifted right by the shift count.
const fn mul_signed16(z: u32, x: u32, y: u32) -> u32 {
    0x03c6_001f | z << 7 | x << 29 | y << 26
}

/// `esp.vunzip.16 x, y`: their even halfwords in `x`, the odd ones in `y`.
const fn unzip16(x: u32, y: u32) -> u32 {
    0x0286_201b | x << 29 | y << 26
}

/// `esp.vzip.8 x, y`: their bytes in turn, the first sixteen in `x`.
const fn zip8(x: u32, y: u32) -> u32 {
    0x0280_201b | x << 29 | y << 26
}

/// `esp.zero.q z`
const fn zero(z: u32) -> u32 {
    0x101b | z << 7
}

/// `esp.vldbc.16.ip q, x, halves * 2`: a halfword to all lanes, and then `x` moves on.
const fn load_same16(q: u32, x: u32, halves: u32) -> u32 {
    assert!(halves < 16);
    0x0390_001f | q << 10 | base(x) | (halves & 3) << 8 | (halves >> 2) << 26
}

/// `esp.vldbc.32.ip q, x, 0`: a word to all lanes.
const fn load_same32(q: u32, x: u32) -> u32 {
    0x0350_001f | q << 10 | base(x)
}

/// `esp.vld.l.64.ip q, x, 8`: the low half.
const fn load_low(q: u32, x: u32) -> u32 {
    0x0360_009f | q << 10 | base(x)
}

/// `esp.movx.w.sar.bytes x`: the byte count of [`join`].
const fn join_at(x: u32) -> u32 {
    0x98c0_201b | base(x)
}

/// `esp.src.q.qup z, x, y`: `y` above `x`, shifted right by the byte count;
/// then `x = y`.
const fn join(z: u32, x: u32, y: u32) -> u32 {
    0x8004_401b | z << 7 | y << 26 | (x >> 2) << 19 | (x & 3) << 24
}

/// `esp.ldxq.32 z, y, x, to, from`: into word `to` of `z`, the word of the
/// table at `x` whose index is halfword `from` of `y`.
const fn look_up(z: u32, y: u32, x: u32, to: u32, from: u32) -> u32 {
    0x4000_609b | z << 10 | (y >> 2) << 19 | (y & 3) << 24 | base(x) | to << 21 | (from >> 2) << 20 | (from & 3) << 8
}

// Espressif's own examples: llvm/test/MC/RISCV/xespv2p2-valid.s in its LLVM
// (branch release/esp_22.x). Bits added here: some of theirs saturate, round
// or step.
const _: () = {
    assert!(load(0, 13, 1920) == 0x3f12_801f);
    assert!(store(6, 10, -1088) == 0xdf11_1a1f);
    assert!(and(4, 0, 4) == 0x1180_021f);
    assert!(or(1, 0, 0) == 0x0100_009f);
    assert!(not(5, 2) == 0x4184_029f);
    assert!(xor(3, 6, 2) == 0xc904_019f);
    assert!(equal16(6, 0, 3) == 0x0f41_831f);
    assert!(min16(3, 3, 6) == 0x7b44_999f);
    assert!(load_same16(2, 11, 8) == 0x0b91_881f);
    assert!(max16(1, 2, 3) == 0x4f44_189f);
    assert!(larger16(1, 2, 3) == 0x4f45_009f);
    assert!(sub16(1, 2, 3) == 0x4e95_271b);
    assert!(mul16(6, 4, 5) | 0x1_8800 == 0x97c5_8b1f);
    assert!(add_signed16(2, 4, 5) == 0x96a7_231b);
    assert!(mul_signed16(0, 2, 5) | 0x1000 == 0x57c6_101f);
    assert!(add16(1, 5, 0) | 1 << 16 == 0xa295_231b);
    assert!(shift_by(10) == 0x90c1_201b);
    assert!(right32(1, 1) | 1 << 24 == 0x8514_241b);
    assert!(left32(0, 4) | 1 << 24 == 0x9104_201b);
    assert!(zip16(0, 4) == 0x1282_201b);
    assert!(unzip16(4, 6) == 0x9a86_201b);
    assert!(zip8(2, 4) == 0x5280_201b);
    assert!(zero(5) == 0x129b);
    assert!(load_same16(1, 12, 2) == 0x0392_061f);
    assert!(load_same32(5, 11) | 0x5000_0200 == 0x5351_961f);
    assert!(load_low(5, 14) | 0x3c80_0200 == 0x3fe3_169f);
    assert!(join_at(14) == 0x98c3_201b);
    assert!(join(5, 6, 0) == 0x820c_429b);
    assert!(look_up(2, 1, 13, 1, 7) == 0x4132_eb9b);
};

/// Turn the vector instructions on for this core.
pub fn enable() {
    // SAFETY: as ESP-IDF does (CSR_PIE_STATE_REG in csr_pie.h).
    unsafe { asm!("csrwi 0x7f2, 1", options(nomem, nostack)) };
}

/// As [`plain::double_line`](crate::plain::double_line).
pub fn double_line(rows: &mut [Pixels], line: &[Pixels]) {
    static MASKS: [Pixels; 4] = [Pixels([0x001f; 8]), Pixels([0x0020; 8]), Pixels([0xf800; 8]), Pixels([0x07c0; 8])];
    assert!(!line.is_empty() && rows.len() == line.len() * 4);
    let first = rows.as_mut_ptr();
    // SAFETY: reads the four `MASKS` and `line`, and writes two halves of
    // `rows`, each twice as long as `line`; all are aligned.
    unsafe {
        asm!(
            ".4byte {m4}", ".4byte {m5}", ".4byte {m6}", ".4byte {m7}",
            "2:",
            ".4byte {pixels}",
            // Blue, then green's lowest bit, red and green.
            ".4byte {by10}", ".4byte {blue}", ".4byte {blue_mask}",
            ".4byte {by4}", ".4byte {low}", ".4byte {low_mask}", ".4byte {merge}",
            ".4byte {by11}", ".4byte {red}", ".4byte {red_mask}", ".4byte {merge}",
            ".4byte {green}", ".4byte {green_mask}", ".4byte {merge}",
            ".4byte {copy}", ".4byte {zip}",
            ".4byte {a0}", ".4byte {a1}", ".4byte {b0}", ".4byte {b1}",
            "addi {left}, {left}, -1",
            "bnez {left}, 2b",
            m4 = const load(4, 13, 16), m5 = const load(5, 13, 16),
            m6 = const load(6, 13, 16), m7 = const load(7, 13, 16),
            pixels = const load(0, 10, 16),
            by10 = const shift_by(14), blue = const right32(1, 0), blue_mask = const and(1, 1, 4),
            by4 = const shift_by(15), low = const right32(2, 0), low_mask = const and(2, 2, 5),
            by11 = const shift_by(28), red = const left32(2, 0), red_mask = const and(2, 2, 6),
            green = const add16(2, 0, 0), green_mask = const and(2, 2, 7),
            merge = const or(1, 1, 2),
            copy = const or(3, 1, 1), zip = const zip16(1, 3),
            a0 = const store(1, 11, 16), a1 = const store(3, 11, 16),
            b0 = const store(1, 12, 16), b1 = const store(3, 12, 16),
            left = inout(reg) line.len() => _,
            inout("a0") line.as_ptr() => _,
            inout("a1") first => _,
            inout("a2") first.add(line.len() * 2) => _,
            inout("a3") MASKS.as_ptr() => _,
            in("a4") 10, in("a5") 4, in("t3") 11,
            options(nostack),
        );
    }
}

/// As [`plain::tiles4`](crate::plain::tiles4).
pub fn tiles4(out: &mut Tiles, tiles: &[Tile4; 31]) {
    // Each pair of lanes moves another of the halves' four pixels to bit 12.
    static MASKS: [Pixels; 2] = [Pixels([1 << 12, 1 << 12, 1 << 8, 1 << 8, 1 << 4, 1 << 4, 1, 1]), Pixels([15; 8])];
    // SAFETY: reads `MASKS`, `tiles` and one of each tile's 16 colors a
    // pixel, and writes `out`; all are aligned.
    unsafe {
        asm!(
            ".4byte {m6}", ".4byte {m7}", ".4byte {by12}",
            // The colors of a tile's empty pixels, for whole empty tiles.
            ".4byte {clear}",
            "2:",
            "lw {word}, 0(a1)", ".4byte {pixels}", "lw a4, 4(a1)", "addi a1, a1, 8", "addi {left}, {left}, -1",
            "beqz {word}, 3f",
            ".4byte {spread}", ".4byte {mask}",
            ".4byte {c0}", ".4byte {c4}", ".4byte {c1}", ".4byte {c5}",
            ".4byte {c2}", ".4byte {c6}", ".4byte {c3}", ".4byte {c7}",
            ".4byte {halves}", ".4byte {out}",
            "bnez {left}, 2b", "j 4f",
            "3:", ".4byte {out_clear}", "bnez {left}, 2b",
            "4:",
            m6 = const load(6, 13, 16), m7 = const load(7, 13, 16), by12 = const shift_by(28),
            pixels = const load_same32(0, 11), spread = const mul16(0, 0, 6), mask = const and(0, 0, 7),
            c0 = const look_up(1, 0, 14, 0, 0), c1 = const look_up(1, 0, 14, 1, 2),
            c2 = const look_up(1, 0, 14, 2, 4), c3 = const look_up(1, 0, 14, 3, 6),
            c4 = const look_up(2, 0, 14, 0, 1), c5 = const look_up(2, 0, 14, 1, 3),
            c6 = const look_up(2, 0, 14, 2, 5), c7 = const look_up(2, 0, 14, 3, 7),
            halves = const unzip16(1, 2), out = const store(1, 10, 16),
            clear = const load_same16(5, 29, 0), out_clear = const store(5, 10, 16),
            word = out(reg) _, left = inout(reg) out.len() => _,
            inout("a0") out.as_mut_ptr() => _, inout("a1") tiles.as_ptr() => _,
            inout("a3") MASKS.as_ptr() => _, out("a4") _, in("t3") 12, in("t4") &CLEAR,
            options(nostack),
        );
    }
}

/// As [`plain::tiles8`](crate::plain::tiles8).
pub fn tiles8(out: &mut Tiles, tiles: &[[u32; 2]; 31], colors: &[u32; 256]) {
    #[repr(align(16))]
    struct Aligned([[u32; 2]; 32]);
    let mut from = Aligned([[0; 2]; 32]);
    for (to, tile) in from.0.iter_mut().zip(tiles) {
        *to = *tile;
    }
    // SAFETY: reads `from` and one of the 256 colors a pixel, and writes
    // `out`; all are aligned.
    unsafe {
        asm!(
            "2:",
            ".4byte {pixels}", ".4byte {zero}", "addi {left}, {left}, -1", ".4byte {spread}",
            ".4byte {c0}", ".4byte {c4}", ".4byte {c1}", ".4byte {c5}",
            ".4byte {c2}", ".4byte {c6}", ".4byte {c3}", ".4byte {c7}",
            ".4byte {halves}", ".4byte {out}",
            "bnez {left}, 2b",
            pixels = const load_low(0, 11), zero = const zero(5), spread = const zip8(0, 5),
            c0 = const look_up(1, 0, 14, 0, 0), c1 = const look_up(1, 0, 14, 1, 1),
            c2 = const look_up(1, 0, 14, 2, 2), c3 = const look_up(1, 0, 14, 3, 3),
            c4 = const look_up(2, 0, 14, 0, 4), c5 = const look_up(2, 0, 14, 1, 5),
            c6 = const look_up(2, 0, 14, 2, 6), c7 = const look_up(2, 0, 14, 3, 7),
            halves = const unzip16(1, 2), out = const store(1, 10, 16),
            left = inout(reg) out.len() => _,
            inout("a0") out.as_mut_ptr() => _, inout("a1") from.0.as_ptr() => _,
            in("a4") colors.as_ptr(),
            options(nostack),
        );
    }
}

/// As [`plain::hide`](crate::plain::hide).
pub fn hide(out: &mut Line, shown: &[u32; 8]) {
    static BITS: [Pixels; 2] = [
        Pixels([1, 1 << 1, 1 << 2, 1 << 3, 1 << 4, 1 << 5, 1 << 6, 1 << 7]),
        Pixels([1 << 8, 1 << 9, 1 << 10, 1 << 11, 1 << 12, 1 << 13, 1 << 14, 1 << 15]),
    ];
    // SAFETY: reads `BITS` and 15 halfwords of `shown`, and writes two
    // `Pixels` of `out` for each; all are aligned.
    unsafe {
        asm!(
            ".4byte {b6}", ".4byte {b7}", ".4byte {zero}",
            "2:",
            ".4byte {bits}", ".4byte {low}", ".4byte {high}", ".4byte {no_low}", ".4byte {no_high}",
            "addi {left}, {left}, -1", ".4byte {out_low}", ".4byte {out_high}",
            "bnez {left}, 2b",
            b6 = const load(6, 13, 16), b7 = const load(7, 13, 16), zero = const zero(5),
            bits = const load_same16(0, 11, 1), low = const and(1, 0, 6), high = const and(2, 0, 7),
            no_low = const equal16(1, 1, 5), no_high = const equal16(2, 2, 5),
            out_low = const store(1, 10, 16), out_high = const store(2, 10, 16),
            left = inout(reg) out.len() / 2 => _,
            inout("a0") out.as_mut_ptr() => _, inout("a1") shown.as_ptr() => _, inout("a3") BITS.as_ptr() => _,
            options(nostack),
        );
    }
}

/// As [`plain::align`](crate::plain::align).
pub fn align(out: &mut Line, tiles: &Tiles, from: usize, hidden: &Line) {
    assert!(from < 8);
    // SAFETY: reads `CLEAR`, the 31 of `tiles` and the 30 of `hidden`, and
    // writes `out`; all are aligned.
    unsafe {
        asm!(
            ".4byte {clear}", ".4byte {at}", ".4byte {first}",
            "2:",
            ".4byte {next}", ".4byte {hidden}", ".4byte {pixels}", ".4byte {shown}", ".4byte {none}",
            "addi {left}, {left}, -1", ".4byte {keep}", ".4byte {merge}", ".4byte {out}",
            "bnez {left}, 2b",
            clear = const load_same16(7, 13, 0), at = const join_at(14), first = const load(0, 11, 16),
            next = const load(1, 11, 16), hidden = const load(3, 12, 16), pixels = const join(2, 0, 1),
            shown = const not(4, 3), none = const and(3, 3, 7), keep = const and(2, 2, 4),
            merge = const or(2, 2, 3), out = const store(2, 10, 16),
            left = inout(reg) out.len() => _,
            inout("a0") out.as_mut_ptr() => _, inout("a1") tiles.as_ptr() => _, inout("a2") hidden.as_ptr() => _,
            in("a3") &CLEAR, in("a4") from * 2,
            options(nostack),
        );
    }
}

/// As [`plain::over`](crate::plain::over).
pub fn over(shown: &mut Line, tiles: &Tiles, from: usize, hidden: &Line) {
    assert!(from < 8);
    // SAFETY: as in `align`; reads `shown` too.
    unsafe {
        asm!(
            ".4byte {clear}", ".4byte {at}", ".4byte {first}",
            "2:",
            ".4byte {next}", ".4byte {hidden}", ".4byte {pixels}", ".4byte {old}", ".4byte {none}",
            "addi {left}, {left}, -1", ".4byte {under}", ".4byte {opaque}", ".4byte {keep}",
            ".4byte {new}", ".4byte {merge}", ".4byte {out}",
            "bnez {left}, 2b",
            clear = const load_same16(7, 13, 0), at = const join_at(14), first = const load(0, 11, 16),
            next = const load(1, 11, 16), hidden = const load(5, 12, 16), pixels = const join(2, 0, 1),
            old = const load(4, 10, 0), none = const equal16(3, 2, 7), under = const or(3, 3, 5),
            opaque = const not(5, 3), keep = const and(4, 4, 3), new = const and(2, 2, 5),
            merge = const or(4, 4, 2), out = const store(4, 10, 16),
            left = inout(reg) shown.len() => _,
            inout("a0") shown.as_mut_ptr() => _, inout("a1") tiles.as_ptr() => _, inout("a2") hidden.as_ptr() => _,
            in("a3") &CLEAR, in("a4") from * 2,
            options(nostack),
        );
    }
}

/// As [`plain::mix`](crate::plain::mix).
pub fn mix(out: &mut Line, upper: &Line, lower: &Line, mixed: &Line, except: &Line, upper_weight: u16, lower_weight: u16) {
    if (upper_weight, lower_weight) == (8, 8) {
        return mix_halves(out, upper, lower, mixed, except);
    }
    // In the order of use. Products are over 16: red moves up 4 bits first,
    // to lose nothing; green and blue are high enough as they are.
    let constants = [
        256, 0x1f0, 0x3f, 0x1f, 0x3e0, 0x3ff, 0x7c00, 0x7fff,
    ]
    .map(|value| Pixels([value; 8]));
    let weights = [upper_weight, lower_weight];
    // SAFETY: reads `weights`, `constants` (back at the first after each
    // turn) and the four lines, and writes `out`; all are aligned.
    unsafe {
        asm!(
            ".4byte {w6}", "addi t3, t3, 2", ".4byte {w7}", ".4byte {by4}",
            "2:",
            ".4byte {upper}", ".4byte {lower}", ".4byte {k}",
            // Red.
            ".4byte {up2}", ".4byte {up3}", ".4byte {k}", ".4byte {and2}", ".4byte {and3}",
            ".4byte {mul2}", ".4byte {mul_lower}", ".4byte {k}", ".4byte {sum2}", ".4byte {down2}",
            ".4byte {and2}", ".4byte {k}", ".4byte {min2}",
            // Green, then blue.
            ".4byte {k}", ".4byte {of_upper}", ".4byte {of_lower}", ".4byte {mul3}", ".4byte {mul4}",
            ".4byte {sum3}", ".4byte {k4}", ".4byte {min3}", ".4byte {and3}", ".4byte {merge}",
            ".4byte {k}", ".4byte {of_upper}", ".4byte {of_lower}", ".4byte {mul3}", ".4byte {mul4}",
            ".4byte {sum3}", ".4byte {k4_last}", ".4byte {min3}", ".4byte {and3}", ".4byte {merge}",
            // Only the mixed pixels.
            ".4byte {mixed}", ".4byte {except}", "addi {left}, {left}, -1", ".4byte {not4}", ".4byte {both}",
            ".4byte {new}", ".4byte {others}", ".4byte {old}", ".4byte {merge_old}", ".4byte {out}",
            "bnez {left}, 2b",
            w6 = const load_same16(6, 28, 0), w7 = const load_same16(7, 28, 0), by4 = const shift_by(29),
            upper = const load(0, 11, 16), lower = const load(1, 12, 16),
            k = const load(5, 15, 16), k4 = const load(4, 15, 16), k4_last = const load(4, 15, -7 * 16),
            up2 = const mul16(2, 0, 5), up3 = const mul16(3, 1, 5),
            and2 = const and(2, 2, 5), and3 = const and(3, 3, 5),
            mul2 = const mul16(2, 2, 6), mul_lower = const mul16(3, 3, 7), mul3 = const mul16(3, 3, 6),
            sum2 = const add16(2, 2, 3), down2 = const right32(2, 2), min2 = const min16(2, 2, 5),
            of_upper = const and(3, 0, 5), of_lower = const and(4, 1, 5), mul4 = const mul16(4, 4, 7),
            sum3 = const add16(3, 3, 4), min3 = const min16(3, 3, 4), merge = const or(2, 2, 3),
            mixed = const load(3, 13, 16), except = const load(4, 14, 16), not4 = const not(4, 4), both = const and(3, 3, 4),
            new = const and(2, 2, 3), others = const not(3, 3), old = const and(0, 0, 3), merge_old = const or(2, 2, 0),
            out = const store(2, 10, 16),
            left = inout(reg) out.len() => _,
            inout("a0") out.as_mut_ptr() => _, inout("a1") upper.as_ptr() => _, inout("a2") lower.as_ptr() => _,
            inout("a3") mixed.as_ptr() => _, inout("a4") except.as_ptr() => _, inout("a5") constants.as_ptr() => _,
            inout("t3") weights.as_ptr() => _, in("t4") 4,
            options(nostack),
        );
    }
}

/// [`mix`] with both weights 8, as most games do.
fn mix_halves(out: &mut Line, upper: &Line, lower: &Line, mixed: &Line, except: &Line) {
    // The channels' differences, less the bit that halving shifts out.
    static HALVES: u16 = 0x7bde;
    // SAFETY: reads `HALVES` and the four lines, and writes `out`; all are
    // aligned.
    unsafe {
        asm!(
            ".4byte {halves}", ".4byte {by1}",
            "2:",
            ".4byte {upper}", ".4byte {lower}", ".4byte {mixed}", ".4byte {except}",
            ".4byte {same}", ".4byte {differ}", ".4byte {not4}", ".4byte {even}", ".4byte {both}",
            ".4byte {half}", ".4byte {others}", ".4byte {sum}", "addi {left}, {left}, -1",
            ".4byte {old}", ".4byte {new}", ".4byte {merge}", ".4byte {out}",
            "bnez {left}, 2b",
            halves = const load_same16(7, 28, 0), by1 = const shift_by(29),
            upper = const load(0, 11, 16), lower = const load(1, 12, 16),
            mixed = const load(3, 13, 16), except = const load(4, 14, 16),
            same = const and(2, 0, 1), differ = const xor(5, 0, 1), even = const and(5, 5, 7), half = const right32(5, 5),
            sum = const add16(2, 2, 5), not4 = const not(4, 4), both = const and(3, 3, 4),
            others = const not(4, 3), old = const and(0, 0, 4), new = const and(2, 2, 3), merge = const or(2, 2, 0),
            out = const store(2, 10, 16),
            left = inout(reg) out.len() => _,
            inout("a0") out.as_mut_ptr() => _, inout("a1") upper.as_ptr() => _, inout("a2") lower.as_ptr() => _,
            inout("a3") mixed.as_ptr() => _, inout("a4") except.as_ptr() => _,
            in("t3") &HALVES, in("t4") 1,
            options(nostack),
        );
    }
}

/// As [`plain::stack`](crate::plain::stack).
pub fn stack(shown: &mut Line, raw: &mut Line, seconds: &mut Line, colors: &Line, layer: &Line, second: bool) {
    let second = if second { 0xffffu16 } else { 0 };
    // SAFETY: reads `CLEAR`, `second` and the five lines, and writes the
    // first three; all are aligned.
    unsafe {
        asm!(
            ".4byte {clear}", ".4byte {second}",
            "2:",
            ".4byte {layer}", ".4byte {color}", ".4byte {none}", ".4byte {old_shown}", ".4byte {opaque}",
            ".4byte {new}", ".4byte {keep}", ".4byte {old_raw}", ".4byte {merge}", ".4byte {out_shown}",
            ".4byte {new_raw}", ".4byte {keep_raw}", ".4byte {old_second}", ".4byte {merge_raw}", ".4byte {out_raw}",
            ".4byte {new_second}", ".4byte {keep}", "addi {left}, {left}, -1", ".4byte {merge}", ".4byte {out_second}",
            "bnez {left}, 2b",
            clear = const load_same16(7, 28, 0), second = const load_same16(6, 29, 0),
            layer = const load(0, 14, 16), color = const load(3, 13, 16), old_shown = const load(4, 10, 0),
            none = const equal16(1, 0, 7), opaque = const not(2, 1),
            new = const and(3, 3, 2), keep = const and(4, 4, 1), merge = const or(4, 4, 3), out_shown = const store(4, 10, 16),
            old_raw = const load(5, 11, 0), new_raw = const and(0, 0, 2), keep_raw = const and(5, 5, 1),
            merge_raw = const or(5, 5, 0), out_raw = const store(5, 11, 16),
            old_second = const load(4, 12, 0), new_second = const and(3, 6, 2), out_second = const store(4, 12, 16),
            left = inout(reg) shown.len() => _,
            inout("a0") shown.as_mut_ptr() => _, inout("a1") raw.as_mut_ptr() => _, inout("a2") seconds.as_mut_ptr() => _,
            inout("a3") colors.as_ptr() => _, inout("a4") layer.as_ptr() => _,
            in("t3") &CLEAR, in("t4") &second,
            options(nostack),
        );
    }
}

/// As [`plain::nearer`](crate::plain::nearer).
pub fn nearer(screen: &mut Wide, layer: &Wide) {
    // SAFETY: reads both and writes `screen`; both are aligned.
    unsafe {
        asm!(
            "2:",
            ".4byte {old}", ".4byte {new}", "addi {left}, {left}, -1", ".4byte {max}", ".4byte {out}",
            "bnez {left}, 2b",
            old = const load(0, 10, 0), new = const load(1, 11, 16), max = const max16(0, 0, 1), out = const store(0, 10, 16),
            left = inout(reg) screen.len() => _,
            inout("a0") screen.as_mut_ptr() => _, inout("a1") layer.as_ptr() => _,
            options(nostack),
        );
    }
}

/// As [`plain::nearer_shown`](crate::plain::nearer_shown).
pub fn nearer_shown(screen: &mut Wide, layer: &Wide, hidden: &Wide) {
    // SAFETY: reads all three and writes `screen`; all are aligned.
    unsafe {
        asm!(
            "2:",
            ".4byte {old}", ".4byte {hidden}", ".4byte {new}", ".4byte {shown}",
            "addi {left}, {left}, -1", ".4byte {keep}", ".4byte {max}", ".4byte {out}",
            "bnez {left}, 2b",
            old = const load(0, 10, 0), new = const load(1, 11, 16), hidden = const load(2, 12, 16),
            shown = const not(2, 2), keep = const and(1, 1, 2), max = const max16(0, 0, 1), out = const store(0, 10, 16),
            left = inout(reg) screen.len() => _,
            inout("a0") screen.as_mut_ptr() => _, inout("a1") layer.as_ptr() => _, inout("a2") hidden.as_ptr() => _,
            options(nostack),
        );
    }
}

/// As [`plain::clip`](crate::plain::clip).
pub fn clip(colors: &mut Wide, halved: &mut Wide, half: &Wide, clipped: &Wide) {
    // SAFETY: reads the first line and the last two, and writes the first two; all are aligned.
    unsafe {
        asm!(
            "2:",
            ".4byte {clipped}", ".4byte {color}", ".4byte {half}", ".4byte {shown}",
            ".4byte {keep}", ".4byte {keep_half}", "addi {left}, {left}, -1", ".4byte {out}", ".4byte {out_half}",
            "bnez {left}, 2b",
            clipped = const load(2, 13, 16), color = const load(0, 10, 0), half = const load(1, 12, 16), shown = const not(2, 2),
            keep = const and(0, 0, 2), keep_half = const and(1, 1, 2), out = const store(0, 10, 16), out_half = const store(1, 11, 16),
            left = inout(reg) colors.len() => _,
            inout("a0") colors.as_mut_ptr() => _, inout("a1") halved.as_mut_ptr() => _, inout("a2") half.as_ptr() => _,
            inout("a3") clipped.as_ptr() => _,
            options(nostack),
        );
    }
}

/// As [`plain::fill`](crate::plain::fill).
pub fn fill(line: &mut [Pixels], pixel: u16) {
    if line.is_empty() {
        return;
    }
    // SAFETY: reads `pixel` and writes `line`, which is aligned.
    unsafe {
        asm!(
            ".4byte {same}",
            "2:",
            "addi {left}, {left}, -1", ".4byte {out}",
            "bnez {left}, 2b",
            same = const load_same16(0, 11, 0), out = const store(0, 10, 16),
            left = inout(reg) line.len() => _,
            inout("a0") line.as_mut_ptr() => _, in("a1") &pixel,
            options(nostack),
        );
    }
}

/// As [`plain::tiles_nearer`](crate::plain::tiles_nearer).
pub fn tiles_nearer(screen: &mut Wide, tiles: &[u64; WIDE_TILES], shared: &[u16; WIDE_TILES], from: usize) {
    assert!(from < 8);
    // SAFETY: reads the 33 `tiles` and `shared`, and `screen`, and writes `screen`; all are aligned.
    unsafe {
        asm!(
            ".4byte {zero7}", ".4byte {at}",
            // The first tile in q0; each other one in q1, and then it moves to q0.
            ".4byte {pixels}", ".4byte {zero5}", ".4byte {shared}", ".4byte {widen}", ".4byte {none}",
            ".4byte {merge}", ".4byte {some}", ".4byte {keep}", ".4byte {first}",
            "2:",
            ".4byte {pixels}", ".4byte {zero5}", ".4byte {shared}", ".4byte {widen}", ".4byte {none}",
            ".4byte {merge}", ".4byte {some}", ".4byte {old}", ".4byte {keep}", "addi {left}, {left}, -1",
            ".4byte {new}", ".4byte {max}", ".4byte {out}",
            "bnez {left}, 2b",
            zero7 = const zero(7), at = const join_at(14),
            pixels = const load_low(1, 11), zero5 = const zero(5), shared = const load_same16(2, 12, 1), widen = const zip8(1, 5),
            none = const equal16(3, 1, 7), merge = const or(1, 1, 2), some = const not(3, 3), keep = const and(1, 1, 3),
            first = const or(0, 1, 1), old = const load(6, 10, 0), new = const join(4, 0, 1), max = const max16(6, 6, 4),
            out = const store(6, 10, 16),
            left = inout(reg) screen.len() => _,
            inout("a0") screen.as_mut_ptr() => _, inout("a1") tiles.as_ptr() => _, inout("a2") shared.as_ptr() => _,
            in("a4") from * 2,
            options(nostack),
        );
    }
}

/// As [`plain::mark`](crate::plain::mark).
pub fn mark(out: &mut Wide, objects: &Wide, bits: &[u32; 16]) {
    static MASKS: [u16; 2] = [0x3c0, 0xff];
    // SAFETY: reads `MASKS`, `objects` and any of the 16 `bits`, and writes `out`; the lines are aligned.
    unsafe {
        asm!(
            ".4byte {number}", ".4byte {byte}", ".4byte {zero}", ".4byte {by6}",
            "2:",
            ".4byte {objects}", ".4byte {index}", ".4byte {down}", ".4byte {none}",
            ".4byte {l0}", ".4byte {l1}", ".4byte {l2}", ".4byte {l3}", ".4byte {h0}", ".4byte {h1}", ".4byte {h2}", ".4byte {h3}",
            ".4byte {color}", ".4byte {some}", ".4byte {unzip}", "addi {left}, {left}, -1",
            ".4byte {merge}", ".4byte {keep}", ".4byte {out}",
            "bnez {left}, 2b",
            number = const load_same16(5, 13, 1), byte = const load_same16(6, 13, 0), zero = const zero(7), by6 = const shift_by(14),
            objects = const load(0, 11, 16), index = const and(1, 0, 5), down = const right32(1, 1), none = const equal16(4, 0, 7),
            l0 = const look_up(2, 1, 12, 0, 0), l1 = const look_up(2, 1, 12, 1, 1), l2 = const look_up(2, 1, 12, 2, 2), l3 = const look_up(2, 1, 12, 3, 3),
            h0 = const look_up(3, 1, 12, 0, 4), h1 = const look_up(3, 1, 12, 1, 5), h2 = const look_up(3, 1, 12, 2, 6), h3 = const look_up(3, 1, 12, 3, 7),
            color = const and(0, 0, 6), some = const not(4, 4), unzip = const unzip16(2, 3),
            merge = const or(2, 2, 0), keep = const and(2, 2, 4), out = const store(2, 10, 16),
            left = inout(reg) out.len() => _,
            inout("a0") out.as_mut_ptr() => _, inout("a1") objects.as_ptr() => _, in("a2") bits.as_ptr(), inout("a3") MASKS.as_ptr() => _, in("a4") 6,
            options(nostack),
        );
    }
}

/// As [`plain::turned`](crate::plain::turned). Inlined, to be in the RAM of its caller.
#[inline(always)]
pub fn turned(out: &mut [Pixels], memory: &[u32; 16384], from: [i32; 2], step: [i32; 2], shared: u16) {
    if out.is_empty() {
        return;
    }
    // Places have 10 bits and 6 bits of fraction, so that they repeat by themselves. The other two bits of
    // the fraction are only needed here: they are the same again after 8 steps.
    let places = [0, 1].map(|axis| Pixels(core::array::from_fn(|n| ((from[axis] + step[axis] * n as i32) >> 2) as u16)));
    let values = [0x7f, 0x3f80, 1, 0xff, 7, 0x38, 1, 0xff, shared, (step[0] * 2) as u16, (step[1] * 2) as u16];
    // SAFETY: reads `places`, `values` (back at the first after each turn) and any of the 16384 of `memory`, as
    // indexes have 14 bits, and reads and writes `out`, which is aligned.
    unsafe {
        asm!(
            ".4byte {x}", ".4byte {y}",
            "2:",
            // The halfword with the number of the tile.
            ".4byte {by9}", ".4byte {column}", ".4byte {k3}", ".4byte {and23}",
            ".4byte {by2}", ".4byte {row}", ".4byte {k3}", ".4byte {and43}", ".4byte {or24}",
            ".4byte {k3}", ".4byte {odd2}", ".4byte {is_odd}", ".4byte {even2}", ".4byte {by1}", ".4byte {half2}",
            ".4byte {a0}", ".4byte {a1}", ".4byte {a2}", ".4byte {a3}", ".4byte {a4}", ".4byte {a5}", ".4byte {a6}", ".4byte {a7}",
            ".4byte {unzip4}", ".4byte {theirs}", ".4byte {not_odd}", ".4byte {ours4}", ".4byte {or45}",
            // The halfword with the pixel.
            ".4byte {k3}", ".4byte {and43}", ".4byte {by6}", ".4byte {tile}", ".4byte {column6}", ".4byte {k3}", ".4byte {and53}", ".4byte {or45}",
            ".4byte {by3}", ".4byte {row3}", ".4byte {k3}", ".4byte {and53}", ".4byte {or45}",
            ".4byte {k3}", ".4byte {odd4}", ".4byte {is_odd}", ".4byte {even4}", ".4byte {by1}", ".4byte {half4}",
            ".4byte {b0}", ".4byte {b1}", ".4byte {b2}", ".4byte {b3}", ".4byte {b4}", ".4byte {b5}", ".4byte {b6}", ".4byte {b7}",
            ".4byte {unzip2}", ".4byte {theirs}", ".4byte {not_odd}", ".4byte {ours2}", ".4byte {or25}",
            ".4byte {by8}", ".4byte {high}", ".4byte {k3}", ".4byte {and23}",
            ".4byte {zero}", ".4byte {is_zero}", ".4byte {solid}", ".4byte {k3}", ".4byte {or23}", ".4byte {and25}",
            ".4byte {k3}", ".4byte {next_x}", ".4byte {k3}", ".4byte {next_y}",
            ".4byte {old}", "addi {left}, {left}, -1", "addi a3, a3, -22", ".4byte {nearer}", ".4byte {out}",
            "bnez {left}, 2b",
            x = const load(0, 11, 16), y = const load(1, 11, 16), k3 = const load_same16(3, 13, 1),
            by1 = const shift_by(14), by2 = const shift_by(15), by3 = const shift_by(28), by6 = const shift_by(29), by8 = const shift_by(30), by9 = const shift_by(31),
            column = const right32(2, 0), and23 = const and(2, 2, 3), row = const right32(4, 1), and43 = const and(4, 4, 3), or24 = const or(2, 2, 4),
            odd2 = const and(5, 2, 3), is_odd = const equal16(7, 5, 3), even2 = const xor(2, 2, 5), half2 = const right32(2, 2),
            a0 = const look_up(4, 2, 12, 0, 0), a1 = const look_up(4, 2, 12, 1, 1), a2 = const look_up(4, 2, 12, 2, 2), a3 = const look_up(4, 2, 12, 3, 3),
            a4 = const look_up(5, 2, 12, 0, 4), a5 = const look_up(5, 2, 12, 1, 5), a6 = const look_up(5, 2, 12, 2, 6), a7 = const look_up(5, 2, 12, 3, 7),
            unzip4 = const unzip16(4, 5), theirs = const and(5, 5, 7), not_odd = const not(6, 7), ours4 = const and(4, 4, 6), or45 = const or(4, 4, 5),
            tile = const left32(4, 4), column6 = const right32(5, 0), and53 = const and(5, 5, 3), row3 = const right32(5, 1),
            odd4 = const and(5, 4, 3), even4 = const xor(4, 4, 5), half4 = const right32(4, 4),
            b0 = const look_up(2, 4, 12, 0, 0), b1 = const look_up(2, 4, 12, 1, 1), b2 = const look_up(2, 4, 12, 2, 2), b3 = const look_up(2, 4, 12, 3, 3),
            b4 = const look_up(5, 4, 12, 0, 4), b5 = const look_up(5, 4, 12, 1, 5), b6 = const look_up(5, 4, 12, 2, 6), b7 = const look_up(5, 4, 12, 3, 7),
            unzip2 = const unzip16(2, 5), ours2 = const and(2, 2, 6), or25 = const or(2, 2, 5),
            high = const right32(2, 2), zero = const zero(5), is_zero = const equal16(5, 2, 5), solid = const not(5, 5),
            or23 = const or(2, 2, 3), and25 = const and(2, 2, 5), next_x = const add16(0, 0, 3), next_y = const add16(1, 1, 3),
            old = const load(5, 10, 0), nearer = const max16(2, 2, 5), out = const store(2, 10, 16),
            left = inout(reg) out.len() => _,
            inout("a0") out.as_mut_ptr() => _, inout("a1") places.as_ptr() => _, in("a2") memory.as_ptr(), inout("a3") values.as_ptr() => _,
            in("a4") 1, in("a5") 2, in("t3") 3, in("t4") 6, in("t5") 8, in("t6") 9,
            options(nostack),
        );
    }
}

/// As [`plain::scale`](crate::plain::scale).
pub fn scale(out: &mut [Eight], samples: &[Eight], by: &[Pixels]) {
    let left = out.len().min(samples.len()).min(by.len());
    if left == 0 {
        return;
    }
    // SAFETY: reads and writes `left` of each, which are aligned.
    unsafe {
        asm!(
            ".4byte {by11}",
            "2:",
            ".4byte {samples}", ".4byte {by}", "addi {left}, {left}, -1", ".4byte {product}", ".4byte {out}",
            "bnez {left}, 2b",
            by11 = const shift_by(13), samples = const load(0, 11, 16), by = const load(1, 12, 16),
            product = const mul_signed16(0, 0, 1), out = const store(0, 10, 16),
            left = inout(reg) left => _,
            inout("a0") out.as_mut_ptr() => _, inout("a1") samples.as_ptr() => _, inout("a2") by.as_ptr() => _, in("a3") 11,
            options(nostack),
        );
    }
}

/// As [`plain::add_scaled`](crate::plain::add_scaled).
pub fn add_scaled<const SHIFT: u32>(sum: &mut [Eight], samples: &[Eight], by: i8) {
    add_scaled_with::<{ add_signed16(0, 0, 1) }, SHIFT>(sum, samples, by);
}

/// As [`plain::add_scaled_wrapping`](crate::plain::add_scaled_wrapping).
pub fn add_scaled_wrapping(sum: &mut [Eight], samples: &[Eight], by: i8) {
    add_scaled_with::<{ add16(0, 0, 1) }, 6>(sum, samples, by);
}

/// Adds `samples` times `by`, shifted right by `SHIFT`, with the instruction `ADD`, which has to add q1 to q0.
#[inline(always)]
fn add_scaled_with<const ADD: u32, const SHIFT: u32>(sum: &mut [Eight], samples: &[Eight], by: i8) {
    let left = sum.len().min(samples.len());
    if left == 0 {
        return;
    }
    let by = i16::from(by);
    // SAFETY: reads `by`, and reads and writes `left` of each, which are aligned.
    unsafe {
        asm!(
            ".4byte {by6}", ".4byte {by}",
            "2:",
            ".4byte {samples}", ".4byte {old}", ".4byte {product}", "addi {left}, {left}, -1", ".4byte {add}", ".4byte {out}",
            "bnez {left}, 2b",
            by6 = const shift_by(13), by = const load_same16(2, 12, 0), samples = const load(0, 11, 16), old = const load(1, 10, 0),
            product = const mul_signed16(0, 0, 2), add = const ADD, out = const store(0, 10, 16),
            left = inout(reg) left => _,
            inout("a0") sum.as_mut_ptr() => _, inout("a1") samples.as_ptr() => _, in("a2") &raw const by, in("a3") SHIFT,
            options(nostack),
        );
    }
}

/// As [`plain::expect`](crate::plain::expect). The first store into a part of PSRAM waits until the cache
/// has read it, so the L2 cache gets it before that, while the core goes on. Only one core may do this.
pub fn expect(line: &[Pixels]) {
    /// CACHE_L2_CACHE_PRELOAD_CTRL_REG. The registers of the address and the size follow it.
    const PRELOAD: *mut u32 = 0x3ff1_02a8 as *mut u32;
    const DONE: u32 = 1 << 1;
    const START: u32 = 1;
    let at = line.as_ptr() as usize;
    if !(0x4800_0000..0x4c00_0000).contains(&at) {
        return;
    }
    // SAFETY: these registers only make the cache read `line`, which is in PSRAM.
    unsafe {
        if PRELOAD.read_volatile() & DONE != 0 {
            PRELOAD.add(1).write_volatile(at as u32);
            PRELOAD.add(2).write_volatile(size_of_val(line) as u32);
            PRELOAD.write_volatile(START);
        }
    }
}

/// As [`plain::colors`](crate::plain::colors).
pub fn colors(out: &mut Wide, pixels: &Wide, table: &[u32; 512], with_math: bool) {
    let masks = [0xff, if with_math { 0x800u16 } else { 0 }];
    // SAFETY: reads `masks`, `pixels` and any of the 512 of `table`, and writes `out`; the lines are aligned.
    unsafe {
        asm!(
            ".4byte {byte}", ".4byte {math}", ".4byte {by3}",
            "2:",
            ".4byte {pixels}", ".4byte {half}", ".4byte {index}", ".4byte {down}", ".4byte {merge}",
            ".4byte {l0}", ".4byte {l1}", ".4byte {l2}", ".4byte {l3}", ".4byte {h0}", ".4byte {h1}", ".4byte {h2}", ".4byte {h3}",
            "addi {left}, {left}, -1", ".4byte {unzip}", ".4byte {out}",
            "bnez {left}, 2b",
            byte = const load_same16(5, 13, 1), math = const load_same16(6, 13, 0), by3 = const shift_by(14),
            pixels = const load(0, 11, 16), half = const and(4, 0, 6), index = const and(1, 0, 5), down = const right32(4, 4), merge = const or(1, 1, 4),
            l0 = const look_up(2, 1, 12, 0, 0), l1 = const look_up(2, 1, 12, 1, 1), l2 = const look_up(2, 1, 12, 2, 2), l3 = const look_up(2, 1, 12, 3, 3),
            h0 = const look_up(3, 1, 12, 0, 4), h1 = const look_up(3, 1, 12, 1, 5), h2 = const look_up(3, 1, 12, 2, 6), h3 = const look_up(3, 1, 12, 3, 7),
            unzip = const unzip16(2, 3), out = const store(2, 10, 16),
            left = inout(reg) out.len() => _,
            inout("a0") out.as_mut_ptr() => _, inout("a1") pixels.as_ptr() => _, in("a2") table.as_ptr(), inout("a3") masks.as_ptr() => _, in("a4") 3,
            options(nostack),
        );
    }
}

/// As [`plain::plan`](crate::plain::plan).
#[allow(clippy::too_many_arguments)]
pub fn plan(other: &mut Wide, math: &mut Wide, with_sub: &mut Wide, main: &Wide, sub: &Wide, sub_colors: &Wide, none: &Wide, fixed: u16) {
    let values = [0x800, 0xfff, fixed];
    // SAFETY: reads `values` and the four lines, and writes the first three; all lines are aligned.
    unsafe {
        asm!(
            ".4byte {math_bit}", ".4byte {no_depth}", ".4byte {fixed}",
            "2:",
            ".4byte {main}", ".4byte {none}", ".4byte {bit}", ".4byte {sub}", ".4byte {has}", ".4byte {may}",
            ".4byte {deep}", ".4byte {math}", ".4byte {colors}", ".4byte {with}", ".4byte {out_math}",
            ".4byte {theirs}", ".4byte {without}", ".4byte {out_with}", ".4byte {ours}",
            "addi {left}, {left}, -1", ".4byte {merge}", ".4byte {out}",
            "bnez {left}, 2b",
            math_bit = const load_same16(6, 30, 1), no_depth = const load_same16(7, 30, 1), fixed = const load_same16(5, 30, 0),
            main = const load(0, 13, 16), none = const load(1, 28, 16), bit = const and(0, 0, 6), sub = const load(2, 14, 16),
            has = const equal16(0, 0, 6), may = const not(1, 1), deep = const larger16(2, 2, 7), math = const and(0, 0, 1),
            colors = const load(3, 15, 16), with = const and(2, 2, 0), out_math = const store(0, 11, 16),
            theirs = const and(3, 3, 2), without = const not(4, 2), out_with = const store(2, 12, 16), ours = const and(4, 4, 5),
            merge = const or(3, 3, 4), out = const store(3, 10, 16),
            left = inout(reg) other.len() => _,
            inout("a0") other.as_mut_ptr() => _, inout("a1") math.as_mut_ptr() => _, inout("a2") with_sub.as_mut_ptr() => _,
            inout("a3") main.as_ptr() => _, inout("a4") sub.as_ptr() => _, inout("a5") sub_colors.as_ptr() => _,
            inout("t3") none.as_ptr() => _, inout("t5") values.as_ptr() => _,
            options(nostack),
        );
    }
}

/// As [`plain::clear`](crate::plain::clear).
pub fn clear(pixels: &mut Wide, hidden: &Wide, bits: u16) {
    // SAFETY: reads `bits` and both lines, and writes `pixels`; the lines are aligned.
    unsafe {
        asm!(
            ".4byte {bits}",
            "2:",
            ".4byte {pixel}", ".4byte {hidden}", ".4byte {taken}", ".4byte {kept}", ".4byte {rest}",
            "addi {left}, {left}, -1", ".4byte {out}",
            "bnez {left}, 2b",
            bits = const load_same16(3, 12, 0), pixel = const load(0, 10, 0), hidden = const load(1, 11, 16),
            taken = const and(1, 1, 3), kept = const not(1, 1), rest = const and(0, 0, 1), out = const store(0, 10, 16),
            left = inout(reg) pixels.len() => _,
            inout("a0") pixels.as_mut_ptr() => _, inout("a1") hidden.as_ptr() => _, inout("a2") &raw const bits => _,
            options(nostack),
        );
    }
}

/// As [`plain::darken`](crate::plain::darken).
pub fn darken(colors: &mut [Pixels], factor: u16) {
    if colors.is_empty() {
        return;
    }
    let values = [0x001f, 0x03e0, 0x7c00, factor];
    // SAFETY: reads `values` and all of `colors`, which is aligned, and writes that.
    unsafe {
        asm!(
            ".4byte {red_bits}", ".4byte {green_bits}", ".4byte {blue_bits}", ".4byte {factor}", ".4byte {by4}",
            "2:",
            ".4byte {color}", ".4byte {red}", ".4byte {green}", ".4byte {blue}",
            ".4byte {dark_red}", ".4byte {dark_green}", ".4byte {dark_blue}", ".4byte {cut_green}", ".4byte {cut_blue}",
            "addi {left}, {left}, -1", ".4byte {two}", ".4byte {three}", ".4byte {out}",
            "bnez {left}, 2b",
            red_bits = const load_same16(4, 11, 1), green_bits = const load_same16(5, 11, 1), blue_bits = const load_same16(6, 11, 1),
            factor = const load_same16(7, 11, 0), by4 = const shift_by(12),
            color = const load(0, 10, 0), red = const and(1, 0, 4), green = const and(2, 0, 5), blue = const and(3, 0, 6),
            dark_red = const mul16(1, 1, 7), dark_green = const mul16(2, 2, 7), dark_blue = const mul16(3, 3, 7),
            cut_green = const and(2, 2, 5), cut_blue = const and(3, 3, 6), two = const or(1, 1, 2), three = const or(1, 1, 3),
            out = const store(1, 10, 16),
            left = inout(reg) colors.len() => _,
            inout("a0") colors.as_mut_ptr() => _, inout("a1") values.as_ptr() => _, in("a2") 4,
            options(nostack),
        );
    }
}

/// As [`plain::blend`](crate::plain::blend).
pub fn blend(out: &mut Wide, main: &Wide, other: &Wide, math: &Wide, half: &Wide, subtract: bool) {
    // Red, green and blue, and what is left of halves: differences without the bit that is shifted out, or
    // halves without the bits from the channel above.
    static ADD: [Pixels; 4] = [Pixels([0x001f; 8]), Pixels([0x03e0; 8]), Pixels([0x7c00; 8]), Pixels([0x7bde; 8])];
    static SUBTRACT: [Pixels; 4] = [Pixels([0x001f; 8]), Pixels([0x03e0; 8]), Pixels([0x7c00; 8]), Pixels([0x3def; 8])];
    macro_rules! blend {
        ($masks:ident, [$($channel:literal),*], [$($channel5:literal),*], [$($halve:literal),*]) => {
            // SAFETY: reads the four masks (back at the first after each turn) and the four lines, and
            // writes `out`; all are aligned.
            unsafe {
                asm!(
                    ".4byte {by1}",
                    "2:",
                    ".4byte {main}", ".4byte {other}",
                    ".4byte {k}", $($channel,)*
                    ".4byte {k}", $($channel5,)* ".4byte {merge}",
                    ".4byte {k}", $($channel5,)* ".4byte {merge}",
                    ".4byte {k_last}", $($halve,)*
                    ".4byte {half}", ".4byte {math}", ".4byte {halved}", ".4byte {whole}", ".4byte {full}", ".4byte {rest}",
                    ".4byte {merge}", ".4byte {old}", "addi {left}, {left}, -1", ".4byte {new}", ".4byte {merge_old}", ".4byte {out}",
                    "bnez {left}, 2b",
                    "/* {and2} {and3} {and5} {add2} {add5} {min2} {min5} {less2} {less5} {sub2} {sub5} */",
                    "/* {both} {differ} {even} {down3} {add_half} {down5} {inside} */",
                    by1 = const shift_by(29), main = const load(0, 11, 16), other = const load(1, 12, 16),
                    k = const load(4, 15, 16), k_last = const load(4, 15, -3 * 16),
                    and2 = const and(2, 0, 4), and3 = const and(3, 1, 4), and5 = const and(5, 0, 4),
                    add2 = const add16(2, 2, 3), add5 = const add16(5, 5, 3), min2 = const min16(2, 2, 4), min5 = const min16(5, 5, 4),
                    less2 = const min16(3, 2, 3), less5 = const min16(3, 5, 3), sub2 = const sub16(2, 2, 3), sub5 = const sub16(5, 5, 3),
                    both = const and(5, 0, 1), differ = const xor(3, 0, 1), even = const and(3, 3, 4), down3 = const right32(3, 3), add_half = const add16(5, 5, 3),
                    down5 = const right32(5, 2), inside = const and(5, 5, 4),
                    half = const load(3, 14, 16), math = const load(4, 13, 16), halved = const and(5, 5, 3), whole = const not(3, 3), full = const and(2, 2, 3),
                    rest = const not(6, 4), merge = const or(2, 2, 5), old = const and(0, 0, 6), new = const and(2, 2, 4), merge_old = const or(2, 2, 0),
                    out = const store(2, 10, 16),
                    left = inout(reg) out.len() => _,
                    inout("a0") out.as_mut_ptr() => _, inout("a1") main.as_ptr() => _, inout("a2") other.as_ptr() => _,
                    inout("a3") math.as_ptr() => _, inout("a4") half.as_ptr() => _, inout("a5") $masks.as_ptr() => _, in("t4") 1,
                    options(nostack),
                );
            }
        };
    }
    if subtract {
        blend!(
            SUBTRACT,
            [".4byte {and2}", ".4byte {and3}", ".4byte {less2}", ".4byte {sub2}"],
            [".4byte {and5}", ".4byte {and3}", ".4byte {less5}", ".4byte {sub5}"],
            [".4byte {down5}", ".4byte {inside}"]
        );
    } else {
        blend!(
            ADD,
            [".4byte {and2}", ".4byte {and3}", ".4byte {add2}", ".4byte {min2}"],
            [".4byte {and5}", ".4byte {and3}", ".4byte {add5}", ".4byte {min5}"],
            [".4byte {both}", ".4byte {differ}", ".4byte {even}", ".4byte {down3}", ".4byte {add_half}"]
        );
    }
}
