/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

impl Translator<'_> {
    // -- ARM ---------------------------------------------------------------

    /// Value of guest register `r` in a host register (PC reads `pc_value`).
    fn arm_reg(&mut self, r: u32, pc_value: u32, tmp: Reg) -> Reg {
        if r == 15 {
            self.asm.li(tmp, pc_value);
            tmp
        } else {
            host(r as usize)
        }
    }

    /// Operand 2 of a data-processing instruction into a register (A1 or a
    /// guest register). `want_carry`: compute the shifter carry in T2.
    fn arm_op2(&mut self, insn: &Insn, want_carry: bool) -> (Reg, Carry) {
        let op = insn.op;
        let pc = insn.pc;
        if op >> 25 & 1 != 0 {
            let rotate = 2 * ((op >> 8) & 15);
            let value = (op & 0xff).rotate_right(rotate);
            self.asm.li(A1, value);
            let carry = if rotate != 0 { Carry::Const(value >> 31 != 0) } else { Carry::Unchanged };
            return (A1, carry);
        }
        let rm = op & 15;
        let kind = (op >> 5) & 3;
        if op >> 4 & 1 != 0 {
            let rs = (op >> 8) & 15;
            let val = self.arm_reg(rm, pc.wrapping_add(12), A1);
            let amount = self.arm_reg(rs, pc.wrapping_add(8), A2);
            self.shift_reg(kind, val, amount, want_carry);
            self.cost(1);
            return (A1, if want_carry { Carry::Reg } else { Carry::Unchanged });
        }
        let amount = (op >> 7) & 31;
        let val = self.arm_reg(rm, pc.wrapping_add(8), A1);
        if kind == 0 && amount == 0 {
            return (val, Carry::Unchanged);
        }
        // The carry goes to T2 (the caller decides whether to store it).
        if want_carry {
            let a = &mut self.asm;
            match (kind, amount) {
                (0, n) => a.emit(bexti(T2, val, 32 - n)),
                (1 | 2, 0) => a.emit(srli(T2, val, 31)),
                (1 | 2, n) | (_, n @ 1..) => a.emit(bexti(T2, val, n - 1)),
                (_, 0) => a.emit(andi(T2, val, 1)),
            }
        }
        // Without a carry request shift_imm only uses T0 and T1.
        self.shift_imm(kind, amount, val, A1, 0);
        if want_carry {
            return (A1, Carry::Reg);
        }
        (A1, Carry::Unchanged)
    }

    pub(super) fn arm_instruction(&mut self, insn: Insn, needed: u8, _live: u8) {
        let (rn, rd) = (insn.op >> 16 & 15, insn.op >> 12 & 15);
        let load = insn.op >> 20 & 1 != 0;
        let written = match arm_class(insn.op) {
            // Not a pointer moved on.
            ArmClass::DataProc if rn != rd => 1 << rd,
            ArmClass::Single | ArmClass::HalfReg | ArmClass::HalfImm if load => 1 << rd,
            ArmClass::Block if load => insn.op as u16,
            _ => 0,
        };
        self.arm_operation(insn, needed);
        self.written |= written;
    }

    fn arm_operation(&mut self, insn: Insn, needed: u8) {
        match arm_class(insn.op) {
            ArmClass::DataProc => self.arm_data_proc(&insn, needed),
            ArmClass::Mul => self.arm_mul(&insn, needed),
            ArmClass::MulLong => self.arm_mul_long(&insn, needed),
            ArmClass::Single => self.arm_single(&insn),
            ArmClass::HalfReg | ArmClass::HalfImm => self.arm_half(&insn),
            ArmClass::Block => self.arm_block(&insn),
            ArmClass::Branch => {
                let op = insn.op;
                let offset = (((op & 0xff_ffff) << 8) as i32) >> 6;
                let link = op >> 24 & 1 != 0;
                if link {
                    self.asm.li(host(14), insn.pc.wrapping_add(4));
                }
                let target = insn.pc.wrapping_add(8).wrapping_add(offset as u32) & !1;
                self.direct_branch(target, !link && offset < 0);
            }
            ArmClass::Bx => {
                let val = self.arm_reg(insn.op & 15, insn.pc.wrapping_add(8), A2);
                self.bx_key(val);
                self.dispatch();
            }
            ArmClass::Mrs => {
                self.asm.li(A2, insn.op);
                self.call(self.tramps.psr, &[]);
                self.asm.mv(host((insn.op >> 12 & 15) as usize), A0);
            }
            ArmClass::Msr => {
                self.asm.mv(A1, host((insn.op & 15) as usize));
                self.asm.li(A2, insn.op);
                // FIQ mode has its own r8-r12; the call keeps r10-r14 there.
                for r in 8..10 {
                    self.asm.emit(sw(host(r), S0, off::R + 4 * r as i32));
                }
                self.call(self.tramps.psr, &[]);
                for r in 8..10 {
                    self.asm.emit(lw(host(r), S0, off::R + 4 * r as i32));
                }
                let exit = self.status_exit_label(&insn);
                self.asm.branch(Cond::Ne, A0, ZERO, exit);
            }
            _ => unreachable!("decode excludes interpreter-only instructions"),
        }
    }

    fn arm_data_proc(&mut self, insn: &Insn, needed: u8) {
        let op = insn.op;
        let opcode = (op >> 21) & 15;
        let s = op >> 20 & 1 != 0;
        let rn = (op >> 16) & 15;
        let rd = (op >> 12) & 15;
        let by_reg = op >> 25 & 1 == 0 && op >> 4 & 1 != 0;
        let logical = matches!(opcode, 0 | 1 | 8 | 9 | 12 | 13 | 14 | 15);
        let carry_quirk = !s && matches!(opcode, 5..=7);
        let want_carry = (s && logical && needed & C != 0) || carry_quirk;
        let (b, carry) = self.arm_op2(insn, want_carry);
        let op1_pc = insn.pc.wrapping_add(if by_reg { 12 } else { 8 });
        let a = if matches!(opcode, 13 | 15) { ZERO } else { self.arm_reg(rn, op1_pc, A2) };
        // T2 holds the shifter carry for logical ops; store it before the
        // ALU clobbers temporaries.
        if s && logical {
            self.set_carry(needed, carry);
        }
        let to_pc = rd == 15 && !matches!(opcode, 8..=11);
        let dst = if to_pc { A0 } else { host(rd as usize) };
        if !s {
            // Non-flag ops: write straight to the destination.
            let asm = &mut self.asm;
            match opcode {
                0 => asm.emit(and(dst, a, b)),
                1 => asm.emit(xor(dst, a, b)),
                2 => asm.emit(sub(dst, a, b)),
                3 => asm.emit(sub(dst, b, a)),
                4 => asm.emit(add(dst, a, b)),
                5..=7 => {
                    // c is the shifter carry when the shifter set one.
                    match carry {
                        Carry::Unchanged => asm.emit(lw(T0, S0, off::C)),
                        Carry::Const(value) => asm.emit(addi(T0, ZERO, i32::from(value))),
                        Carry::Reg => asm.mv(T0, T2),
                    }
                    match opcode {
                        5 => {
                            asm.emit(add(T1, a, b));
                            asm.emit(add(dst, T1, T0));
                        }
                        6 => {
                            // a - (b + 1 - c)
                            asm.emit(sub(T1, a, b));
                            asm.emit(addi(T1, T1, -1));
                            asm.emit(add(dst, T1, T0));
                        }
                        _ => {
                            asm.emit(sub(T1, b, a));
                            asm.emit(addi(T1, T1, -1));
                            asm.emit(add(dst, T1, T0));
                        }
                    }
                }
                12 => asm.emit(or(dst, a, b)),
                13 => asm.mv(dst, b),
                14 => {
                    asm.emit(xori(T0, b, -1));
                    asm.emit(and(dst, a, T0));
                }
                15 => asm.emit(xori(dst, b, -1)),
                _ => unreachable!("TST/TEQ/CMP/CMN without S are PSR transfers"),
            }
        } else {
            let writes = !matches!(opcode, 8..=11);
            match opcode {
                0 | 8 => self.asm.emit(and(T1, a, b)),
                1 | 9 => self.asm.emit(xor(T1, a, b)),
                12 => self.asm.emit(or(T1, a, b)),
                13 => self.asm.mv(T1, b),
                14 => {
                    self.asm.emit(xori(T0, b, -1));
                    self.asm.emit(and(T1, a, T0));
                }
                15 => self.asm.emit(xori(T1, b, -1)),
                2 | 10 => self.arith(Alu::Sub, needed, a, b),
                3 => self.arith(Alu::Sub, needed, b, a),
                4 | 11 => self.arith(Alu::Add, needed, a, b),
                5 => self.arith(Alu::Adc, needed, a, b),
                6 => {
                    self.asm.emit(xori(A0, b, -1));
                    self.arith(Alu::Adc, needed, a, A0);
                }
                _ => {
                    self.asm.emit(xori(A0, a, -1));
                    self.arith(Alu::Adc, needed, b, A0);
                }
            }
            if logical {
                self.set_nz(needed, T1);
            }
            if writes {
                self.asm.mv(dst, T1);
            }
        }
        if to_pc {
            self.asm.emit(andi(A0, A0, -4));
            self.dispatch();
        }
    }

    fn arm_mul(&mut self, insn: &Insn, needed: u8) {
        let op = insn.op;
        let rd = host(((op >> 16) & 15) as usize);
        let rn = host(((op >> 12) & 15) as usize);
        let rs = host(((op >> 8) & 15) as usize);
        let rm = host((op & 15) as usize);
        let accumulate = op >> 21 & 1 != 0;
        self.mul_cycles(rs);
        if accumulate {
            self.asm.emit(mul(T1, rm, rs));
            self.asm.emit(add(rd, T1, rn));
            self.cost(1);
        } else {
            self.asm.emit(mul(rd, rm, rs));
        }
        self.set_nz(needed, rd);
        self.set_c_const(needed, false);
        self.set_v_zero(needed);
    }

    // Out of internal RAM, as `load_likely`.
    #[inline(never)]
    #[unsafe(link_section = ".text.jit_rare")]
    fn arm_mul_long(&mut self, insn: &Insn, needed: u8) {
        let op = insn.op;
        let hi = host(((op >> 16) & 15) as usize);
        let lo = host(((op >> 12) & 15) as usize);
        let rs = host(((op >> 8) & 15) as usize);
        let rm = host((op & 15) as usize);
        let accumulate = op >> 21 & 1 != 0;
        let signed = op >> 22 & 1 != 0;
        self.asm.emit(mul(A1, rm, rs));
        self.asm.emit(if signed { mulh(A2, rm, rs) } else { mulhu(A2, rm, rs) });
        if accumulate {
            self.asm.emit(add(A1, A1, lo));
            self.asm.emit(sltu(T0, A1, lo));
            self.asm.emit(add(A2, A2, hi));
            self.asm.emit(add(A2, A2, T0));
            self.cost(1);
        }
        self.asm.mv(hi, A2);
        self.asm.mv(lo, A1);
        self.cost(1);
        self.mul_cycles(rs);
        if needed & N != 0 {
            self.asm.emit(sw(A2, S0, off::N));
        }
        if needed & Z != 0 {
            self.asm.emit(or(T0, A1, A2));
            self.asm.emit(sw(T0, S0, off::Z));
        }
        self.set_c_const(needed, false);
        self.set_v_zero(needed);
    }

    fn arm_single(&mut self, insn: &Insn) {
        let op = insn.op;
        let pc = insn.pc;
        let rn = (op >> 16) & 15;
        let rd = (op >> 12) & 15;
        let load = op >> 20 & 1 != 0;
        let writeback_bit = op >> 21 & 1 != 0;
        let byte = op >> 22 & 1 != 0;
        let up = op >> 23 & 1 != 0;
        let pre = op >> 24 & 1 != 0;
        let base = self.arm_reg(rn, pc.wrapping_add(8), A2);
        // Offset into A1 (or an immediate).
        let imm = if op >> 25 & 1 == 0 {
            Some(op & 0xfff)
        } else {
            let rm = op & 15;
            let kind = (op >> 5) & 3;
            let amount = (op >> 7) & 31;
            let val = self.arm_reg(rm, pc.wrapping_add(8), A1);
            self.shift_imm(kind, amount, val, A1, 0);
            None
        };
        let writeback = (!load || rn != rd) && (!pre || writeback_bit);
        // Effective address into A2 when written back, address into A0.
        let eff = if writeback { A2 } else { A0 };
        match imm {
            Some(imm) => {
                let imm = if up { imm as i32 } else { -(imm as i32) };
                self.asm.addi_any(eff, base, imm, T0);
            }
            None => self.asm.emit(if up { add(eff, base, A1) } else { sub(eff, base, A1) }),
        }
        if pre {
            self.asm.mv(A0, eff);
        } else {
            self.asm.mv(A0, base);
        }
        if load {
            let dst = if rd == 15 { A1 } else { host(rd as usize) };
            let kind = if byte { LoadKind::U8 } else { LoadKind::Word };
            let region = self.likely_ram(kind, rn as usize);
            self.load_likely(kind, dst, region);
            if writeback {
                self.asm.mv(host(rn as usize), A2);
            }
            self.cost(1);
            if rd == 15 {
                self.asm.emit(andi(A0, A1, -4));
                self.dispatch();
            }
        } else {
            let val = if rd == 15 {
                self.asm.li(A1, pc.wrapping_add(12));
                A1
            } else if writeback && rd == rn {
                self.asm.mv(A1, host(rd as usize));
                A1
            } else {
                host(rd as usize)
            };
            if writeback {
                self.asm.mv(host(rn as usize), A2);
            }
            let exit = self.status_exit_label(insn);
            self.store(if byte { 0 } else { 2 }, false, val, &[], Some(exit));
        }
    }

    fn arm_half(&mut self, insn: &Insn) {
        let op = insn.op;
        let pc = insn.pc;
        let rn = (op >> 16) & 15;
        let rd = (op >> 12) & 15;
        let load = op >> 20 & 1 != 0;
        let writeback_bit = op >> 21 & 1 != 0;
        let up = op >> 23 & 1 != 0;
        let pre = op >> 24 & 1 != 0;
        let base = self.arm_reg(rn, pc.wrapping_add(8), A2);
        let imm = if op >> 22 & 1 != 0 {
            Some(((op >> 4) & 0xf0) | (op & 15))
        } else {
            let rm = self.arm_reg(op & 15, pc.wrapping_add(8), A1);
            self.asm.mv(A1, rm);
            None
        };
        let writeback = (!load || rn != rd) && (!pre || writeback_bit);
        let eff = if writeback { A2 } else { A0 };
        match imm {
            Some(imm) => {
                let imm = if up { imm as i32 } else { -(imm as i32) };
                self.asm.addi_any(eff, base, imm, T0);
            }
            None => self.asm.emit(if up { add(eff, base, A1) } else { sub(eff, base, A1) }),
        }
        if pre {
            self.asm.mv(A0, eff);
        } else {
            self.asm.mv(A0, base);
        }
        let sh = (op >> 5) & 3;
        if load {
            let kind = match sh {
                2 => LoadKind::S8,
                3 => LoadKind::S16,
                _ => LoadKind::U16,
            };
            let region = self.likely_ram(kind, rn as usize);
            self.load_likely(kind, host(rd as usize), region);
            if writeback {
                self.asm.mv(host(rn as usize), A2);
            }
            self.cost(1);
        } else {
            let val = if rd == 15 {
                self.asm.li(A1, pc.wrapping_add(12));
                A1
            } else if writeback && rd == rn {
                self.asm.mv(A1, host(rd as usize));
                A1
            } else {
                host(rd as usize)
            };
            if writeback {
                self.asm.mv(host(rn as usize), A2);
            }
            let exit = self.status_exit_label(insn);
            self.store(if sh == 2 { 0 } else { 1 }, false, val, &[], Some(exit));
        }
    }

    // Out of internal RAM, as `load_likely`.
    #[inline(never)]
    #[unsafe(link_section = ".text.jit_rare")]
    fn arm_block(&mut self, insn: &Insn) {
        let op = insn.op;
        let pc = insn.pc;
        let rn = ((op >> 16) & 15) as usize;
        let load = op >> 20 & 1 != 0;
        let mut writeback = op >> 21 & 1 != 0;
        let ascending = op >> 23 & 1 != 0;
        let mut full = op >> 24 & 1 != 0;
        let rlist = op & 0xffff;
        let count = rlist.count_ones() as i32;
        // A2 = start address; A2 is kept across slow paths.
        let base = host(rn);
        if ascending {
            self.asm.mv(A2, base);
        } else {
            self.asm.emit(addi(A2, base, -4 * count));
            if writeback {
                self.asm.mv(base, A2);
                writeback = false;
            }
            full = !full;
        }
        let end_offset = 4 * count;
        let mut seq = false;
        let mut index = 0;
        if load {
            if rlist >> rn & 1 != 0 {
                writeback = false;
            }
            for r in 0..16 {
                if rlist >> r & 1 == 0 {
                    continue;
                }
                let offset = 4 * (index + i32::from(full));
                self.asm.emit(addi(A0, A2, offset));
                let dst = if r == 15 { A1 } else { host(r) };
                self.load(LoadKind::Raw32, seq, dst, &[A2]);
                seq = true;
                index += 1;
            }
            self.cost(1);
            if writeback {
                self.asm.emit(addi(base, A2, end_offset));
            }
            if rlist >> 15 & 1 != 0 {
                self.asm.emit(andi(A0, A1, -4));
                self.dispatch();
            }
        } else {
            for r in 0..16 {
                if rlist >> r & 1 == 0 {
                    continue;
                }
                let offset = 4 * (index + i32::from(full));
                self.asm.emit(addi(A0, A2, offset));
                let val = if r == 15 {
                    self.asm.li(A1, pc.wrapping_add(12));
                    A1
                } else if r == rn {
                    // First: the old base; later: old base ± 4n. A2 is the
                    // start address (old base - 4n when descending).
                    let value = match (index == 0, ascending) {
                        (true, true) | (false, false) => 0,
                        _ => 4 * count,
                    };
                    self.asm.emit(addi(A1, A2, value));
                    A1
                } else {
                    host(r)
                };
                self.store(2, seq, val, &[A2], None);
                seq = true;
                index += 1;
            }
            if writeback {
                self.asm.emit(addi(base, A2, end_offset));
            }
            self.status_check(pc.wrapping_add(4), false);
        }
    }
}
