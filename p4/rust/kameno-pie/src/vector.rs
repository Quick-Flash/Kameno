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

use crate::{CLEAR, Line, Pixels, Tile4, Tiles};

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

/// `esp.vmul.u16 z, x, y`: the products, shifted right by the shift count.
const fn mul16(z: u32, x: u32, y: u32) -> u32 {
    0x03c4_001f | z << 7 | x << 29 | y << 26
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

/// `esp.vldbc.16.ip q, x, halves * 2`: a halfword to all lanes.
const fn load_same16(q: u32, x: u32, halves: u32) -> u32 {
    assert!(halves < 4);
    0x0390_001f | q << 10 | base(x) | halves << 8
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
    assert!(mul16(6, 4, 5) | 0x1_8800 == 0x97c5_8b1f);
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

/// As [`plain::fill`](crate::plain::fill).
pub fn fill(out: &mut Line, value: u16) {
    // SAFETY: reads `value` and writes `out`, both aligned.
    unsafe {
        asm!(
            ".4byte {value}",
            "2:", ".4byte {out}", ".4byte {out}", "addi {left}, {left}, -2", "bnez {left}, 2b",
            value = const load_same16(0, 11, 0), out = const store(0, 10, 16),
            left = inout(reg) out.len() => _,
            inout("a0") out.as_mut_ptr() => _, in("a1") &value,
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
