/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! RV32IM instruction encoders and a two-section assembler with labels.
//!
//! Generated code is laid out as a hot section followed by a cold section
//! (slow paths and exits). Branches to labels are resolved when the block
//! is finished; an out-of-range conditional branch makes [`Asm::finish`]
//! fail so the translator can retry with a shorter block.

use alloc::vec::Vec;

pub type Reg = u8;

pub const ZERO: Reg = 0;
pub const RA: Reg = 1;
pub const SP: Reg = 2;
// t0 and t1 live in x14/x15 (a4/a5) rather than x5/x6: compressed
// instructions reach only x8-x15, and these two are the busiest temporaries.
pub const T0: Reg = 14;
pub const T1: Reg = 15;
pub const T2: Reg = 7;
pub const S0: Reg = 8;
pub const S1: Reg = 9;
pub const A0: Reg = 10;
pub const A1: Reg = 11;
pub const A2: Reg = 12;
pub const A3: Reg = 13;
pub const T3: Reg = 28;
pub const T4: Reg = 29;
pub const T5: Reg = 30;
pub const T6: Reg = 31;

const fn r(op: u32, rd: Reg, f3: u32, rs1: Reg, rs2: Reg, f7: u32) -> u32 {
    op | (rd as u32) << 7 | f3 << 12 | (rs1 as u32) << 15 | (rs2 as u32) << 20 | f7 << 25
}

const fn i(op: u32, rd: Reg, f3: u32, rs1: Reg, imm: i32) -> u32 {
    op | (rd as u32) << 7 | f3 << 12 | (rs1 as u32) << 15 | ((imm as u32) & 0xfff) << 20
}

const fn s(op: u32, f3: u32, rs1: Reg, rs2: Reg, imm: i32) -> u32 {
    let imm = imm as u32;
    op | (imm & 0x1f) << 7 | f3 << 12 | (rs1 as u32) << 15 | (rs2 as u32) << 20 | (imm >> 5 & 0x7f) << 25
}

pub const fn b_type(f3: u32, rs1: Reg, rs2: Reg, offset: i32) -> u32 {
    let o = offset as u32;
    0x63 | (o >> 11 & 1) << 7
        | (o >> 1 & 0xf) << 8
        | f3 << 12
        | (rs1 as u32) << 15
        | (rs2 as u32) << 20
        | (o >> 5 & 0x3f) << 25
        | (o >> 12 & 1) << 31
}

pub const fn jal(rd: Reg, offset: i32) -> u32 {
    let o = offset as u32;
    0x6f | (rd as u32) << 7 | (o >> 12 & 0xff) << 12 | (o >> 11 & 1) << 20 | (o >> 1 & 0x3ff) << 21 | (o >> 20 & 1) << 31
}

pub const fn lui(rd: Reg, imm20: u32) -> u32 {
    0x37 | (rd as u32) << 7 | imm20 << 12
}

pub const fn auipc(rd: Reg, imm20: u32) -> u32 {
    0x17 | (rd as u32) << 7 | imm20 << 12
}

pub const fn jalr(rd: Reg, rs1: Reg, imm: i32) -> u32 {
    i(0x67, rd, 0, rs1, imm)
}

pub const fn addi(rd: Reg, rs1: Reg, imm: i32) -> u32 {
    i(0x13, rd, 0, rs1, imm)
}
pub const fn slti(rd: Reg, rs1: Reg, imm: i32) -> u32 {
    i(0x13, rd, 2, rs1, imm)
}
pub const fn sltiu(rd: Reg, rs1: Reg, imm: i32) -> u32 {
    i(0x13, rd, 3, rs1, imm)
}
pub const fn xori(rd: Reg, rs1: Reg, imm: i32) -> u32 {
    i(0x13, rd, 4, rs1, imm)
}
pub const fn ori(rd: Reg, rs1: Reg, imm: i32) -> u32 {
    i(0x13, rd, 6, rs1, imm)
}
pub const fn andi(rd: Reg, rs1: Reg, imm: i32) -> u32 {
    i(0x13, rd, 7, rs1, imm)
}
pub const fn slli(rd: Reg, rs1: Reg, sh: u32) -> u32 {
    i(0x13, rd, 1, rs1, (sh & 31) as i32)
}
pub const fn srli(rd: Reg, rs1: Reg, sh: u32) -> u32 {
    i(0x13, rd, 5, rs1, (sh & 31) as i32)
}
pub const fn srai(rd: Reg, rs1: Reg, sh: u32) -> u32 {
    i(0x13, rd, 5, rs1, (sh & 31 | 0x400) as i32)
}

pub const fn add(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 0, a, b, 0)
}
pub const fn sub(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 0, a, b, 0x20)
}
pub const fn sll(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 1, a, b, 0)
}
pub const fn slt(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 2, a, b, 0)
}
pub const fn sltu(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 3, a, b, 0)
}
pub const fn xor(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 4, a, b, 0)
}
pub const fn srl(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 5, a, b, 0)
}
pub const fn sra(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 5, a, b, 0x20)
}
pub const fn or(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 6, a, b, 0)
}
pub const fn and(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 7, a, b, 0)
}
pub const fn mul(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 0, a, b, 1)
}
pub const fn mulh(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 1, a, b, 1)
}
pub const fn mulhu(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 3, a, b, 1)
}
// Zba, Zbb and Zbs (the ESP32-P4 v3 core has them; v1 traps on them).
pub const fn sh2add(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 4, a, b, 0x10)
}
pub const fn andn(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 7, a, b, 0x20)
}
pub const fn xnor(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 4, a, b, 0x20)
}
pub const fn bext(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 5, a, b, 0x24)
}
pub const fn rori(rd: Reg, rs1: Reg, sh: u32) -> u32 {
    i(0x13, rd, 5, rs1, (0x600 | sh) as i32)
}
pub const fn bexti(rd: Reg, rs1: Reg, bit: u32) -> u32 {
    i(0x13, rd, 5, rs1, (0x480 | bit) as i32)
}
pub const fn max(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 6, a, b, 0x05)
}
pub const fn zext_h(rd: Reg, rs1: Reg) -> u32 {
    r(0x33, rd, 4, rs1, ZERO, 0x04)
}
pub const fn sext_b(rd: Reg, rs1: Reg) -> u32 {
    i(0x13, rd, 1, rs1, 0x604)
}
pub const fn sext_h(rd: Reg, rs1: Reg) -> u32 {
    i(0x13, rd, 1, rs1, 0x605)
}
pub const fn rev8(rd: Reg, rs1: Reg) -> u32 {
    i(0x13, rd, 5, rs1, 0x698)
}
pub const fn div(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 4, a, b, 1)
}
pub const fn rem(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 6, a, b, 1)
}
pub const fn remu(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 7, a, b, 1)
}
pub const fn divu(rd: Reg, a: Reg, b: Reg) -> u32 {
    r(0x33, rd, 5, a, b, 1)
}

pub const fn lb(rd: Reg, base: Reg, imm: i32) -> u32 {
    i(0x03, rd, 0, base, imm)
}
pub const fn lh(rd: Reg, base: Reg, imm: i32) -> u32 {
    i(0x03, rd, 1, base, imm)
}
pub const fn lw(rd: Reg, base: Reg, imm: i32) -> u32 {
    i(0x03, rd, 2, base, imm)
}
pub const fn lbu(rd: Reg, base: Reg, imm: i32) -> u32 {
    i(0x03, rd, 4, base, imm)
}
pub const fn lhu(rd: Reg, base: Reg, imm: i32) -> u32 {
    i(0x03, rd, 5, base, imm)
}
pub const fn sb(src: Reg, base: Reg, imm: i32) -> u32 {
    s(0x23, 0, base, src, imm)
}
pub const fn sh(src: Reg, base: Reg, imm: i32) -> u32 {
    s(0x23, 1, base, src, imm)
}
pub const fn sw(src: Reg, base: Reg, imm: i32) -> u32 {
    s(0x23, 2, base, src, imm)
}

pub const NOP: u32 = addi(ZERO, ZERO, 0);

/// `c.nop`: two bytes of padding.
pub const C_NOP: u16 = 0x0001;

/// x8-x15 as the 3-bit register field of compressed instructions.
const fn prime(r: u32) -> Option<u32> {
    if r >= 8 && r < 16 { Some(r - 8) } else { None }
}

const fn fits6(v: i32) -> bool {
    v >= -32 && v < 32
}

/// The RV32C instruction equal to `insn`, if one exists among the forms
/// the translator produces (control transfers and anything patched later
/// stay full size: see [`Asm::finish`]).
pub fn compress(insn: u32) -> Option<u16> {
    let rd = (insn >> 7) & 31;
    let f3 = (insn >> 12) & 7;
    let rs1 = (insn >> 15) & 31;
    let rs2 = (insn >> 20) & 31;
    let f7 = insn >> 25;
    let imm = (insn as i32) >> 20;
    // Q1/Q2 "rd, imm6" layout: imm[5] at 12, rd at 11:7, imm[4:0] at 6:2.
    let ci = |f3: u32, rd: u32, imm: i32, op: u32| {
        let imm = imm as u32;
        (f3 << 13 | (imm >> 5 & 1) << 12 | rd << 7 | (imm & 31) << 2 | op) as u16
    };
    // Q1 "funct2 rd', imm6" arithmetic (c.srli, c.srai, c.andi).
    let cb = |f2: u32, rd: u32, imm: i32| {
        let imm = imm as u32;
        (0b100 << 13 | (imm >> 5 & 1) << 12 | f2 << 10 | rd << 7 | (imm & 31) << 2 | 0b01) as u16
    };
    // Q1 two-register arithmetic (c.sub, c.xor, c.or, c.and).
    let ca = |f2: u32, rd: u32, rs2: u32| (0b100011 << 10 | rd << 7 | f2 << 5 | rs2 << 2 | 0b01) as u16;
    let cr = |bit12: u32, rd: u32, rs2: u32| (0b100 << 13 | bit12 << 12 | rd << 7 | rs2 << 2 | 0b10) as u16;
    match insn & 0x7f {
        0x13 => match f3 {
            0 if rd == 0 && rs1 == 0 && imm == 0 => Some(C_NOP),
            0 if imm == 0 && rd != 0 && rs1 != 0 => Some(cr(0, rd, rs1)),
            0 if rs1 == 0 && rd != 0 && fits6(imm) => Some(ci(0b010, rd, imm, 0b01)),
            0 if rd == rs1 && rd != 0 && imm != 0 && fits6(imm) => Some(ci(0b000, rd, imm, 0b01)),
            1 if f7 == 0x30 && rd == rs1 && (rs2 == 4 || rs2 == 5) => {
                Some(zcb_unary(prime(rd)?, if rs2 == 4 { 0b001 } else { 0b011 }))
            }
            1 if f7 == 0 && rd == rs1 && rd != 0 && rs2 != 0 => Some(ci(0b000, rd, rs2 as i32, 0b10)),
            5 if rd == rs1 && rs2 != 0 && (f7 == 0 || f7 == 0x20) => {
                Some(cb(if f7 == 0 { 0b00 } else { 0b01 }, prime(rd)?, rs2 as i32))
            }
            7 if rd == rs1 && imm == 0xff => Some(zcb_unary(prime(rd)?, 0b000)),
            7 if rd == rs1 && fits6(imm) => Some(cb(0b10, prime(rd)?, imm)),
            4 if rd == rs1 && imm == -1 => Some(zcb_unary(prime(rd)?, 0b101)),
            _ => None,
        },
        0x37 => {
            let value = (insn as i32) >> 12;
            (rd != 0 && rd != 2 && value != 0 && fits6(value)).then(|| ci(0b011, rd, value, 0b01))
        }
        0x33 if f7 == 1 && f3 == 0 => {
            let other = if rs1 == rd { rs2 } else if rs2 == rd { rs1 } else { return None };
            Some((0b100_111 << 10 | prime(rd)? << 7 | 0b10 << 5 | prime(other)? << 2 | 0b01) as u16)
        }
        0x33 if rd != 0 => match (f7, f3) {
            (0x04, 4) if rd == rs1 && rs2 == 0 => Some(zcb_unary(prime(rd)?, 0b010)),
            (0, 0) if rs1 == rd && rs2 != 0 => Some(cr(1, rd, rs2)),
            (0, 0) if rs2 == rd && rs1 != 0 => Some(cr(1, rd, rs1)),
            (0, 0) if rs1 == 0 && rs2 != 0 => Some(cr(0, rd, rs2)),
            (0x20, 0) if rs1 == rd => Some(ca(0b00, prime(rd)?, prime(rs2)?)),
            (0, 4 | 6 | 7) => {
                let f2 = match f3 {
                    4 => 0b01,
                    6 => 0b10,
                    _ => 0b11,
                };
                let other = if rs1 == rd { rs2 } else if rs2 == rd { rs1 } else { return None };
                Some(ca(f2, prime(rd)?, prime(other)?))
            }
            _ => None,
        },
        // Zcb byte and halfword loads.
        0x03 if f3 == 4 && (0..4).contains(&imm) => {
            let u = imm as u32;
            Some((0b100_000 << 10 | prime(rs1)? << 7 | (u & 1) << 6 | (u >> 1) << 5 | prime(rd)? << 2) as u16)
        }
        0x03 if (f3 == 5 || f3 == 1) && (imm == 0 || imm == 2) => {
            let signed = u32::from(f3 == 1);
            Some((0b100_001 << 10 | prime(rs1)? << 7 | signed << 6 | (imm as u32 >> 1) << 5 | prime(rd)? << 2) as u16)
        }
        0x03 if f3 == 2 && imm >= 0 && imm % 4 == 0 => {
            let u = imm as u32;
            if rs1 == 2 && rd != 0 && u < 256 {
                Some((0b010 << 13 | (u >> 5 & 1) << 12 | rd << 7 | (u >> 2 & 7) << 4 | (u >> 6 & 3) << 2 | 0b10) as u16)
            } else if u < 128 {
                let (rd, rs1) = (prime(rd)?, prime(rs1)?);
                Some((0b010 << 13 | (u >> 3 & 7) << 10 | rs1 << 7 | (u >> 2 & 1) << 6 | (u >> 6 & 1) << 5 | rd << 2) as u16)
            } else {
                None
            }
        }
        0x23 if f3 == 0 || f3 == 1 => {
            let off = ((insn as i32) >> 25) << 5 | (rd as i32);
            let ok = if f3 == 0 { (0..4).contains(&off) } else { off == 0 || off == 2 };
            if !ok {
                return None;
            }
            let u = off as u32;
            let low = if f3 == 0 { (u & 1) << 6 | (u >> 1) << 5 } else { (u >> 1) << 5 };
            Some(((0b100_010 | f3) << 10 | prime(rs1)? << 7 | low | prime(rs2)? << 2) as u16)
        }
        0x23 if f3 == 2 => {
            let off = ((insn as i32) >> 25) << 5 | (rd as i32);
            if off < 0 || off % 4 != 0 {
                return None;
            }
            let u = off as u32;
            if rs1 == 2 && u < 256 {
                Some((0b110 << 13 | (u >> 2 & 15) << 9 | (u >> 6 & 3) << 7 | rs2 << 2 | 0b10) as u16)
            } else if u < 128 {
                let (rs2, rs1) = (prime(rs2)?, prime(rs1)?);
                Some((0b110 << 13 | (u >> 3 & 7) << 10 | rs1 << 7 | (u >> 2 & 1) << 6 | (u >> 6 & 1) << 5 | rs2 << 2) as u16)
            } else {
                None
            }
        }
        0x67 if f3 == 0 && imm == 0 && rs1 != 0 && rd <= 1 => Some(cr(rd, rs1, 0)),
        _ => None,
    }
}

/// Zcb `c.zext.b` (0b000) or `c.not` (0b101) of `rd'`.
const fn zcb_unary(rd: u32, op: u32) -> u16 {
    (0b100_111 << 10 | rd << 7 | 0b11 << 5 | op << 2 | 0b01) as u16
}

/// The 32-bit form of a compressed instruction of the kinds [`compress`]
/// produces (`c.mv` and `c.add` as `add`); `None` for any other.
pub fn expand(c: u16) -> Option<u32> {
    let c = u32::from(c);
    let f3 = c >> 13;
    let rd = ((c >> 7) & 31) as Reg;
    let rs2 = ((c >> 2) & 31) as Reg;
    let rdp = ((c >> 7) & 7) as Reg + 8;
    let rs2p = ((c >> 2) & 7) as Reg + 8;
    // Sign-extended imm6 of the CI layout.
    let imm6 = ((((c >> 12) & 1) << 5 | (c >> 2) & 31) as i32) << 26 >> 26;
    let uimm_lw = (c >> 10 & 7) << 3 | (c >> 6 & 1) << 2 | (c >> 5 & 1) << 6;
    match (c & 3, f3) {
        (0b00, 0b100) => {
            let (rs1p, rdp2) = (rdp, rs2p);
            let u1 = c >> 5 & 1;
            match (c >> 10) & 7 {
                0b000 => Some(lbu(rdp2, rs1p, (u1 << 1 | c >> 6 & 1) as i32)),
                0b001 if c >> 6 & 1 == 0 => Some(lhu(rdp2, rs1p, (u1 << 1) as i32)),
                0b001 => Some(lh(rdp2, rs1p, (u1 << 1) as i32)),
                0b010 => Some(sb(rdp2, rs1p, (u1 << 1 | c >> 6 & 1) as i32)),
                0b011 if c >> 6 & 1 == 0 => Some(sh(rdp2, rs1p, (u1 << 1) as i32)),
                _ => None,
            }
        }
        (0b01, 0b100) if (c >> 10) & 7 == 0b111 => match (c >> 5) & 3 {
            0b11 => match (c >> 2) & 7 {
                0b000 => Some(andi(rdp, rdp, 0xff)),
                0b001 => Some(sext_b(rdp, rdp)),
                0b010 => Some(zext_h(rdp, rdp)),
                0b011 => Some(sext_h(rdp, rdp)),
                0b101 => Some(xori(rdp, rdp, -1)),
                _ => None,
            },
            0b10 => Some(mul(rdp, rdp, rs2p)),
            _ => None,
        },
        (0b00, 0b010) => Some(lw(rs2p, rdp, uimm_lw as i32)),
        (0b00, 0b110) => Some(sw(rs2p, rdp, uimm_lw as i32)),
        (0b01, 0b000) => Some(addi(rd, rd, imm6)),
        (0b01, 0b010) if rd != 0 => Some(addi(rd, ZERO, imm6)),
        (0b01, 0b011) if rd != 0 && rd != 2 && imm6 != 0 => Some(lui(rd, imm6 as u32 & 0xf_ffff)),
        (0b01, 0b100) => {
            let shamt = u32::from(rs2);
            match (c >> 10) & 3 {
                0b00 if c >> 12 & 1 == 0 => Some(srli(rdp, rdp, shamt)),
                0b01 if c >> 12 & 1 == 0 => Some(srai(rdp, rdp, shamt)),
                0b10 => Some(andi(rdp, rdp, imm6)),
                0b11 if c >> 12 & 1 == 0 => Some(match (c >> 5) & 3 {
                    0b00 => sub(rdp, rdp, rs2p),
                    0b01 => xor(rdp, rdp, rs2p),
                    0b10 => or(rdp, rdp, rs2p),
                    _ => and(rdp, rdp, rs2p),
                }),
                _ => None,
            }
        }
        (0b10, 0b000) if c >> 12 & 1 == 0 && rd != 0 => Some(slli(rd, rd, u32::from(rs2))),
        (0b10, 0b010) if rd != 0 => {
            let u = (c >> 12 & 1) << 5 | (c >> 4 & 7) << 2 | (c >> 2 & 3) << 6;
            Some(lw(rd, SP, u as i32))
        }
        (0b10, 0b100) => match (c >> 12 & 1, rd, rs2) {
            (0, 0, _) => None,
            (0, _, 0) => Some(jalr(ZERO, rd, 0)),
            (0, _, _) => Some(add(rd, ZERO, rs2)),
            (1, 0, _) => None,
            (1, _, 0) => Some(jalr(RA, rd, 0)),
            (1, _, _) => Some(add(rd, rd, rs2)),
            _ => None,
        },
        (0b10, 0b110) => {
            let u = (c >> 9 & 15) << 2 | (c >> 7 & 3) << 6;
            Some(sw(rs2, SP, u as i32))
        }
        _ => None,
    }
}
pub const FENCE_I: u32 = 0x0000_100f;

/// RISC-V branch conditions (funct3 values).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cond {
    Eq = 0,
    Ne = 1,
    Lt = 4,
    Ge = 5,
    Ltu = 6,
    Geu = 7,
}

impl Cond {
    pub const fn invert(self) -> Self {
        match self {
            Cond::Eq => Cond::Ne,
            Cond::Ne => Cond::Eq,
            Cond::Lt => Cond::Ge,
            Cond::Ge => Cond::Lt,
            Cond::Ltu => Cond::Geu,
            Cond::Geu => Cond::Ltu,
        }
    }
}

/// Split a 32-bit constant into `lui` and `addi` immediates.
pub const fn hi_lo(value: u32) -> (u32, i32) {
    let lo = ((value as i32) << 20) >> 20;
    let hi = value.wrapping_sub(lo as u32) >> 12;
    (hi & 0xf_ffff, lo)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Hot,
    Cold,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Label(u32);

#[derive(Clone, Copy)]
enum FixKind {
    Branch(Cond, Reg, Reg),
    Jal(Reg),
    /// `auipc rd`/`addi rd, rd`: the label's address.
    Addr(Reg),
}

#[derive(Clone, Copy)]
struct Fixup {
    section: Section,
    index: usize,
    label: Label,
    kind: FixKind,
}

/// A link site recorded for the runtime: the word index (in the finished
/// block) of a two-word jump that the runtime may patch.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub section: Section,
    pub index: usize,
}

/// Positions count halfwords: an instruction with a 16-bit form takes it
/// as it is emitted.
pub struct Asm {
    hot: Vec<u16>,
    cold: Vec<u16>,
    pub section: Section,
    labels: Vec<Option<(Section, usize)>>,
    fixups: Vec<Fixup>,
    /// Absolute calls: (section, halfword of auipc, absolute target address).
    calls: Vec<(Section, usize, u32, Reg)>,
}

impl Default for Asm {
    fn default() -> Self {
        Self::new()
    }
}

impl Asm {
    pub fn new() -> Self {
        Self {
            hot: Vec::new(),
            cold: Vec::new(),
            section: Section::Hot,
            labels: Vec::new(),
            fixups: Vec::new(),
            calls: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.hot.clear();
        self.cold.clear();
        self.section = Section::Hot;
        self.labels.clear();
        self.fixups.clear();
        self.calls.clear();
    }

    fn halves(&mut self) -> &mut Vec<u16> {
        match self.section {
            Section::Hot => &mut self.hot,
            Section::Cold => &mut self.cold,
        }
    }

    pub fn pos(&self) -> (Section, usize) {
        match self.section {
            Section::Hot => (Section::Hot, self.hot.len()),
            Section::Cold => (Section::Cold, self.cold.len()),
        }
    }

    /// Emit `word`, in its 16-bit form if it has one.
    #[inline]
    pub fn emit(&mut self, word: u32) {
        match compress(word) {
            Some(half) => self.halves().push(half),
            None => self.emit_full(word),
        }
    }

    /// Emit `word` full size (resolved or patched later).
    #[inline]
    pub fn emit_full(&mut self, word: u32) {
        self.halves().extend([word as u16, (word >> 16) as u16]);
    }

    /// Pad to a 4-byte boundary (what the runtime patches must be aligned).
    pub fn align(&mut self) {
        if self.halves().len() % 2 == 1 {
            self.halves().push(C_NOP);
        }
    }

    /// Replace the full-size word emitted at `at` (a [`Self::pos`] index).
    pub fn patch(&mut self, (section, at): (Section, usize), word: u32) {
        let halves = match section {
            Section::Hot => &mut self.hot,
            Section::Cold => &mut self.cold,
        };
        halves[at] = word as u16;
        halves[at + 1] = (word >> 16) as u16;
    }

    pub fn label(&mut self) -> Label {
        self.labels.push(None);
        Label(self.labels.len() as u32 - 1)
    }

    pub fn bind(&mut self, label: Label) {
        let pos = self.pos();
        self.labels[label.0 as usize] = Some(pos);
    }

    pub fn here(&mut self) -> Label {
        let label = self.label();
        self.bind(label);
        label
    }

    pub fn branch(&mut self, cond: Cond, a: Reg, b: Reg, target: Label) {
        let (section, index) = self.pos();
        self.fixups.push(Fixup { section, index, label: target, kind: FixKind::Branch(cond, a, b) });
        self.emit_full(0);
    }

    pub fn jump(&mut self, target: Label) {
        let (section, index) = self.pos();
        self.fixups.push(Fixup { section, index, label: target, kind: FixKind::Jal(ZERO) });
        self.emit_full(0);
    }

    /// `rd` = exec address of `label` (two words).
    pub fn la(&mut self, rd: Reg, target: Label) {
        let (section, index) = self.pos();
        self.fixups.push(Fixup { section, index, label: target, kind: FixKind::Addr(rd) });
        self.emit_full(0);
        self.emit_full(0);
    }


    /// Final word index of a bound, 4-byte aligned label (valid after
    /// `finish`).
    pub fn label_position(&self, label: Label) -> usize {
        let (section, index) = self.labels[label.0 as usize].expect("label bound");
        self.placed(section, index)
    }

    /// Bytes from the start to a bound label (valid after `finish`).
    pub fn label_offset(&self, label: Label) -> usize {
        match self.labels[label.0 as usize].expect("label bound") {
            (Section::Hot, half) => half * 2,
            (Section::Cold, half) => (self.hot.len() + half) * 2,
        }
    }

    /// `auipc rd`/`jalr link, rd` to an absolute address (any distance).
    pub fn far(&mut self, link: Reg, scratch: Reg, target: u32) {
        self.align();
        let (section, index) = self.pos();
        self.calls.push((section, index, target, link));
        self.emit_full(auipc(scratch, 0));
        self.emit_full(jalr(link, scratch, 0));
    }

    /// `jal link` to an absolute address less than 1 MiB from here, which
    /// only [`relocate`] fills in.
    pub fn near(&mut self, link: Reg, target: u32) {
        self.align();
        let (section, index) = self.pos();
        self.calls.push((section, index, target, link));
        self.emit_full(jal(link, 0));
    }

    pub fn li(&mut self, rd: Reg, value: u32) {
        let signed = value as i32;
        if (-2048..2048).contains(&signed) {
            self.emit(addi(rd, ZERO, signed));
        } else {
            let (hi, lo) = hi_lo(value);
            self.emit(lui(rd, hi));
            if lo != 0 {
                self.emit(addi(rd, rd, lo));
            }
        }
    }

    /// `rd = rs + imm` for any 32-bit immediate (uses `scratch` if large).
    pub fn addi_any(&mut self, rd: Reg, rs: Reg, imm: i32, scratch: Reg) {
        if imm == 0 {
            if rd != rs {
                self.emit(addi(rd, rs, 0));
            }
        } else if (-2048..2048).contains(&imm) {
            self.emit(addi(rd, rs, imm));
        } else {
            self.li(scratch, imm as u32);
            self.emit(add(rd, rs, scratch));
        }
    }

    pub fn mv(&mut self, rd: Reg, rs: Reg) {
        if rd != rs {
            self.emit(addi(rd, rs, 0));
        }
    }

    /// Lay out hot then cold code, resolve labels and absolute calls for a
    /// block placed at `base`. Returns `None` if a branch is out of range.
    ///
    /// Instructions took their 16-bit forms as emitted, except control
    /// transfers (their offsets are resolved here) and what the runtime
    /// patches or relocates (link sites and absolute calls), which are full
    /// size and 4-byte aligned. The block is padded to whole words.
    pub fn finish(&mut self, base: u32, out: &mut Vec<u32>) -> Option<()> {
        // Cold code starts on a word: its aligned positions stay aligned.
        if self.hot.len() % 2 == 1 {
            self.hot.push(C_NOP);
        }
        if self.cold.len() % 2 == 1 {
            self.cold.push(C_NOP);
        }
        let hot_len = self.hot.len();
        let place = |section: Section, index: usize| match section {
            Section::Hot => index,
            Section::Cold => hot_len + index,
        };
        for i in 0..self.fixups.len() {
            let fix = self.fixups[i];
            let (ls, li) = self.labels[fix.label.0 as usize]?;
            let offset = (place(ls, li) as i64 - place(fix.section, fix.index) as i64) * 2;
            let at = (fix.section, fix.index);
            let word = match fix.kind {
                FixKind::Branch(cond, a, b) => {
                    if !(-4096..4096).contains(&offset) {
                        return None;
                    }
                    b_type(cond as u32, a, b, offset as i32)
                }
                FixKind::Jal(rd) => {
                    if !(-(1 << 20)..(1 << 20)).contains(&offset) {
                        return None;
                    }
                    jal(rd, offset as i32)
                }
                FixKind::Addr(rd) => {
                    let (hi, lo) = hi_lo(offset as u32);
                    self.patch((fix.section, fix.index + 2), addi(rd, rd, lo));
                    auipc(rd, hi)
                }
            };
            self.patch(at, word);
        }
        for i in 0..self.calls.len() {
            let (section, index, target, link) = self.calls[i];
            let pc = base.wrapping_add(place(section, index) as u32 * 2);
            let (hi, lo) = hi_lo(target.wrapping_sub(pc));
            let first = match section {
                Section::Hot => self.hot[index],
                Section::Cold => self.cold[index],
            };
            if first & 0x7f == 0x6f {
                continue;
            }
            let scratch = ((first >> 7) & 31) as Reg;
            self.patch((section, index), auipc(scratch, hi));
            self.patch((section, index + 2), jalr(link, scratch, lo));
        }
        out.clear();
        out.reserve((hot_len + self.cold.len()) / 2);
        out.extend(self.hot.as_chunks::<2>().0.iter().chain(self.cold.as_chunks::<2>().0).map(|pair| u32::from(pair[0]) | u32::from(pair[1]) << 16));
        Some(())
    }

    /// Final word index and target of each absolute call, for [`relocate`].
    pub fn call_sites(&self) -> impl Iterator<Item = (usize, u32)> + '_ {
        self.calls.iter().map(|&(section, index, target, _)| (self.placed(section, index), target))
    }

    /// Final word index of an aligned position after [`finish`](Self::finish).
    pub fn placed(&self, section: Section, index: usize) -> usize {
        let half = match section {
            Section::Hot => index,
            Section::Cold => self.hot.len() + index,
        };
        debug_assert!(half % 2 == 0, "position not 4-byte aligned");
        half / 2
    }
}

/// Move code that [`Asm::finish`] laid out to exec address `base`: only its
/// absolute calls (`calls`, from [`Asm::call_sites`]) depend on where it is.
/// False if one of [`Asm::near`] is too far away.
pub fn relocate(words: &mut [u32], calls: &[(usize, u32)], base: u32) -> bool {
    for &(index, target) in calls {
        if let Some(word) = words.get_mut(index)
            && *word & 0x7f == 0x6f
        {
            let offset = target.wrapping_sub(base.wrapping_add(index as u32 * 4)) as i32;
            if !(-(1 << 20)..1 << 20).contains(&offset) {
                return false;
            }
            *word = jal((*word >> 7 & 31) as Reg, offset);
            continue;
        }
        let (Some(&first), Some(&second)) = (words.get(index), words.get(index + 1)) else {
            continue;
        };
        let pc = base.wrapping_add(index as u32 * 4);
        let (hi, lo) = hi_lo(target.wrapping_sub(pc));
        let scratch = ((first >> 7) & 31) as Reg;
        let link = ((second >> 7) & 31) as Reg;
        words[index] = auipc(scratch, hi);
        words[index + 1] = jalr(link, scratch, lo);
    }
    true
}

/// Encode a two-word `auipc ra`/`jalr ra` call from `pc` to `target`.
pub fn far_call(pc: u32, target: u32) -> [u32; 2] {
    let (hi, lo) = hi_lo(target.wrapping_sub(pc));
    [auipc(RA, hi), jalr(RA, RA, lo)]
}

/// Encode a two-word `auipc t0`/`jalr zero` jump from `pc` to `target`.
pub fn far_jump(pc: u32, target: u32) -> [u32; 2] {
    let (hi, lo) = hi_lo(target.wrapping_sub(pc));
    [auipc(T0, hi), jalr(ZERO, T0, lo)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hi_lo_round_trips() {
        for value in [0u32, 1, 0x7ff, 0x800, 0xfff, 0x1000, 0x1234_5678, 0xffff_f800, 0x8000_0000, u32::MAX] {
            let (hi, lo) = hi_lo(value);
            assert_eq!((hi << 12).wrapping_add(lo as u32), value, "{value:#x}");
        }
    }

    #[test]
    fn known_encodings() {
        assert_eq!(addi(A0, ZERO, 42), 0x02a0_0513);
        assert_eq!(jalr(ZERO, RA, 0), 0x0000_8067);
        assert_eq!(add(A0, A1, A2), 0x00c5_8533);
        assert_eq!(sw(A0, SP, 12), 0x00a1_2623);
        assert_eq!(lw(A0, SP, 12), 0x00c1_2503);
        assert_eq!(b_type(Cond::Eq as u32, A0, A1, 8), 0x00b5_0463);
        assert_eq!(jal(ZERO, -4), 0xffdf_f06f);
        assert_eq!(mul(A0, A1, A2), 0x02c5_8533);
        assert_eq!(srai(A0, A0, 31), 0x41f5_5513);
    }

    #[test]
    fn compressed_encodings() {
        // Checked against llvm-mc (riscv32, +c).
        let known: [(u32, u16); 16] = [
            (addi(A0, A0, 1), 0x0505),
            (addi(A0, ZERO, 5), 0x4515),
            (addi(A0, A1, 0), 0x852e),
            (add(A0, A0, A1), 0x952e),
            (lw(A0, A1, 4), 0x41c8),
            (sw(A0, A1, 4), 0xc1c8),
            (slli(A0, A0, 2), 0x050a),
            (srli(A0, A0, 1), 0x8105),
            (srai(A0, A0, 1), 0x8505),
            (andi(A0, A0, 15), 0x893d),
            (sub(A0, A0, A1), 0x8d0d),
            (xor(A0, A0, A1), 0x8d2d),
            (jalr(ZERO, RA, 0), 0x8082),
            (lui(A0, 1), 0x6505),
            (lw(A0, SP, 4), 0x4512),
            (NOP, C_NOP),
        ];
        for (word, half) in known {
            assert_eq!(compress(word), Some(half), "{word:08x}");
        }
        // Zcb, checked against llvm-mc.
        let zcb: [(u32, u16); 11] = [
            (zext_h(A0, A0), 0x9d69),
            (sext_b(A0, A0), 0x9d65),
            (sext_h(A0, A0), 0x9d6d),
            (lhu(A0, A1, 2), 0x85a8),
            (lh(A0, A1, 2), 0x85e8),
            (sb(A0, A1, 3), 0x89e8),
            (sh(A0, A1, 2), 0x8da8),
            (lbu(A0, A1, 1), 0x81c8),
            (xori(A0, A0, -1), 0x9d75),
            (andi(A0, A0, 0xff), 0x9d61),
            (mul(A0, A0, A1), 0x9d4d),
        ];
        for (word, half) in zcb {
            assert_eq!(compress(word), Some(half), "{word:08x}");
            assert_eq!(expand(half), Some(word), "{half:04x}");
        }
        // Zba/Zbb/Zbs encoders, checked against llvm-mc.
        assert_eq!(sh2add(T2, T0, T2), 0x2077_43b3);
        assert_eq!(andn(A0, A1, A2), 0x40c5_f533);
        assert_eq!(xnor(A0, A1, A2), 0x40c5_c533);
        assert_eq!(bext(T2, T2, T0), 0x48e3_d3b3);
        assert_eq!(rori(A0, A1, 7), 0x6075_d513);
        assert_eq!(bexti(T2, 18, 31), 0x49f9_5393);
        assert_eq!(max(A0, A1, A2), 0x0ac5_e533);
        assert_eq!(zext_h(A0, A1), 0x0805_c533);
        assert_eq!(sext_b(A0, A1), 0x6045_9513);
        assert_eq!(sext_h(A0, A1), 0x6055_9513);
        assert_eq!(rev8(A0, A1), 0x6985_d513);
        // Out of range or wrong registers: full size.
        for word in [addi(A0, A0, 32), lw(5, S0, 4), sw(A0, A1, 128), lw(A0, A1, 2), sub(A0, A1, A0), slli(A0, A0, 0)] {
            assert_eq!(compress(word), None, "{word:08x}");
        }
        // Every compressible form comes back as itself.
        let regs: [Reg; 6] = [1, 2, 5, 8, 15, 31];
        for &a in &regs {
            for &b in &regs {
                for imm in [-33, -32, -1, 1, 4, 31, 124, 252] {
                    for word in [addi(a, b, imm), andi(a, b, imm), lw(a, b, imm), sw(a, b, imm), add(a, b, a), xor(a, a, b), srai(a, b, 3)] {
                        if let Some(half) = compress(word) {
                            assert_eq!(expand(half).and_then(compress), Some(half), "{word:08x}");
                        }
                    }
                }
            }
        }
    }
}
