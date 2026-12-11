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
pub const T0: Reg = 5;
pub const T1: Reg = 6;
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

pub struct Asm {
    pub hot: Vec<u32>,
    pub cold: Vec<u32>,
    pub section: Section,
    labels: Vec<Option<(Section, usize)>>,
    fixups: Vec<Fixup>,
    /// Absolute calls: (section, index of auipc, absolute target address).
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

    fn words(&mut self) -> &mut Vec<u32> {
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

    #[inline]
    pub fn emit(&mut self, word: u32) {
        self.words().push(word);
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
        self.emit(0);
    }

    pub fn jump(&mut self, target: Label) {
        let (section, index) = self.pos();
        self.fixups.push(Fixup { section, index, label: target, kind: FixKind::Jal(ZERO) });
        self.emit(0);
    }

    /// `rd` = exec address of `label` (two words).
    pub fn la(&mut self, rd: Reg, target: Label) {
        let (section, index) = self.pos();
        self.fixups.push(Fixup { section, index, label: target, kind: FixKind::Addr(rd) });
        self.emit(0);
        self.emit(0);
    }

    /// Final word index of a bound label (valid after `finish`).
    pub fn label_position(&self, label: Label) -> usize {
        let (section, index) = self.labels[label.0 as usize].expect("label bound");
        self.placed(section, index)
    }

    /// `auipc rd`/`jalr link, rd` to an absolute address (any distance).
    pub fn far(&mut self, link: Reg, scratch: Reg, target: u32) {
        let (section, index) = self.pos();
        self.calls.push((section, index, target, link));
        self.emit(auipc(scratch, 0));
        self.emit(jalr(link, scratch, 0));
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
    pub fn finish(&mut self, base: u32, out: &mut Vec<u32>) -> Option<()> {
        out.clear();
        out.extend_from_slice(&self.hot);
        out.extend_from_slice(&self.cold);
        let hot_len = self.hot.len();
        let place = |section: Section, index: usize| match section {
            Section::Hot => index,
            Section::Cold => hot_len + index,
        };
        for fix in &self.fixups {
            let (ls, li) = self.labels[fix.label.0 as usize]?;
            let from = place(fix.section, fix.index);
            let to = place(ls, li);
            let offset = (to as i64 - from as i64) * 4;
            out[from] = match fix.kind {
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
                    out[from + 1] = addi(rd, rd, lo);
                    auipc(rd, hi)
                }
            };
        }
        for &(section, index, target, link) in &self.calls {
            let from = place(section, index);
            let pc = base.wrapping_add(from as u32 * 4);
            let (hi, lo) = hi_lo(target.wrapping_sub(pc));
            let scratch = ((out[from] >> 7) & 31) as Reg;
            out[from] = auipc(scratch, hi);
            out[from + 1] = jalr(link, scratch, lo);
        }
        Some(())
    }

    /// Final word index and target of each absolute call, for [`relocate`].
    pub fn call_sites(&self) -> impl Iterator<Item = (usize, u32)> + '_ {
        self.calls.iter().map(|&(section, index, target, _)| (self.placed(section, index), target))
    }

    /// Final word index of a position after [`finish`](Self::finish).
    pub fn placed(&self, section: Section, index: usize) -> usize {
        match section {
            Section::Hot => index,
            Section::Cold => self.hot.len() + index,
        }
    }
}

/// Move code that [`Asm::finish`] laid out to exec address `base`: only its
/// absolute calls (`calls`, from [`Asm::call_sites`]) depend on where it is.
pub fn relocate(words: &mut [u32], calls: &[(usize, u32)], base: u32) {
    for &(index, target) in calls {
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
}
