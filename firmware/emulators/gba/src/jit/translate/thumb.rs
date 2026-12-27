/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

impl Translator<'_> {
    pub(super) fn thumb_instruction(&mut self, insn: Insn, needed: u8, _live: u8) {
        let op = insn.op as u16;
        let pc = insn.pc;
        let rd = usize::from(op & 7);
        let rs = usize::from((op >> 3) & 7);
        match op {
            _ if op & 0xf800 == 0x1800 => {
                let rn = usize::from((op >> 6) & 7);
                let a = host(rs);
                let b = if op & 0x0400 != 0 {
                    if needed == 0 {
                        let imm = i32::from((op >> 6) & 7);
                        let imm = if op & 0x0200 != 0 { -imm } else { imm };
                        self.asm.emit(addi(host(rd), a, imm));
                        return;
                    }
                    self.asm.li(A1, u32::from((op >> 6) & 7));
                    A1
                } else {
                    host(rn)
                };
                let alu = if op & 0x0200 != 0 { Alu::Sub } else { Alu::Add };
                if needed == 0 {
                    let word = if alu == Alu::Sub { sub(host(rd), a, b) } else { add(host(rd), a, b) };
                    self.asm.emit(word);
                } else {
                    self.arith(alu, needed, a, b);
                    self.asm.mv(host(rd), T1);
                }
            }
            _ if op & 0xe000 == 0x0000 => {
                let amount = u32::from((op >> 6) & 31);
                let kind = u32::from(op >> 11);
                self.shift_imm(kind, amount, host(rs), host(rd), needed);
                self.set_nz(needed, host(rd));
            }
            _ if op & 0xe000 == 0x2000 => {
                let rd = usize::from((op >> 8) & 7);
                let imm = u32::from(op & 0xff);
                match (op >> 11) & 3 {
                    0 => {
                        self.asm.li(host(rd), imm);
                        self.set_nz(needed, host(rd));
                    }
                    1 => {
                        self.asm.li(A1, imm);
                        self.arith(Alu::Sub, needed, host(rd), A1);
                    }
                    kind => {
                        let imm = if kind == 3 { -(imm as i32) } else { imm as i32 };
                        if needed == 0 {
                            self.asm.emit(addi(host(rd), host(rd), imm));
                        } else {
                            self.asm.li(A1, imm.unsigned_abs());
                            self.arith(if kind == 3 { Alu::Sub } else { Alu::Add }, needed, host(rd), A1);
                            self.asm.mv(host(rd), T1);
                        }
                    }
                }
            }
            _ if op & 0xfc00 == 0x4000 => self.thumb_alu(op, needed),
            _ if op & 0xfc00 == 0x4400 => {
                let dst = rd + if op & 0x80 != 0 { 8 } else { 0 };
                let src = rs + if op & 0x40 != 0 { 8 } else { 0 };
                let get = |t: &mut Self, r: usize, tmp: Reg| -> Reg {
                    if r == 15 {
                        t.asm.li(tmp, pc.wrapping_add(4));
                        tmp
                    } else {
                        host(r)
                    }
                };
                match (op >> 8) & 3 {
                    0 => {
                        let a = get(self, dst, A1);
                        let b = get(self, src, A2);
                        if dst == 15 {
                            self.asm.emit(add(A0, a, b));
                            self.asm.emit(ori(A0, A0, 1));
                            self.dispatch();
                        } else {
                            self.asm.emit(add(host(dst), a, b));
                        }
                    }
                    1 => {
                        let a = get(self, dst, A1);
                        let b = get(self, src, A2);
                        self.arith(Alu::Sub, needed, a, b);
                    }
                    2 => {
                        let b = get(self, src, A2);
                        if dst == 15 {
                            self.asm.emit(ori(A0, b, 1));
                            self.dispatch();
                        } else {
                            self.asm.mv(host(dst), b);
                        }
                    }
                    _ => {
                        let b = get(self, src, A2);
                        self.bx_key(b);
                        self.dispatch();
                    }
                }
            }
            _ if op & 0xf800 == 0x4800 => {
                let rd = usize::from((op >> 8) & 7);
                let addr = (pc.wrapping_add(4) & !3).wrapping_add(u32::from(op & 0xff) << 2);
                self.load_const(LoadKind::Raw32, addr, host(rd));
                self.cost(1);
            }
            _ if op & 0xf200 == 0x5000 || op & 0xf200 == 0x5200 => {
                let ro = usize::from((op >> 6) & 7);
                self.asm.emit(add(A0, host(rs), host(ro)));
                let (load, kind, width) = if op & 0x0200 == 0 {
                    let byte = op & 0x0400 != 0;
                    (op & 0x0800 != 0, if byte { LoadKind::U8 } else { LoadKind::Word }, if byte { 0 } else { 2 })
                } else {
                    match (op >> 10) & 3 {
                        0 => (false, LoadKind::U16, 1),
                        2 => (true, LoadKind::U16, 1),
                        1 => (true, LoadKind::S8, 0),
                        _ => (true, LoadKind::S16, 1),
                    }
                };
                self.thumb_transfer(&insn, load, kind, width, rd);
            }
            _ if op & 0xe000 == 0x6000 => {
                let byte = op & 0x1000 != 0;
                let offset = i32::from((op >> 6) & 31) * if byte { 1 } else { 4 };
                self.asm.emit(addi(A0, host(rs), offset));
                let kind = if byte { LoadKind::U8 } else { LoadKind::Word };
                self.thumb_transfer(&insn, op & 0x0800 != 0, kind, if byte { 0 } else { 2 }, rd);
            }
            _ if op & 0xf000 == 0x8000 => {
                let offset = i32::from((op >> 6) & 31) * 2;
                self.asm.emit(addi(A0, host(rs), offset));
                self.thumb_transfer(&insn, op & 0x0800 != 0, LoadKind::U16, 1, rd);
            }
            _ if op & 0xf000 == 0x9000 => {
                let rd = usize::from((op >> 8) & 7);
                self.asm.addi_any(A0, host(13), i32::from(op & 0xff) << 2, T0);
                self.thumb_transfer(&insn, op & 0x0800 != 0, LoadKind::Word, 2, rd);
            }
            _ if op & 0xf000 == 0xa000 => {
                let rd = usize::from((op >> 8) & 7);
                let offset = i32::from(op & 0xff) << 2;
                if op & 0x0800 != 0 {
                    self.asm.addi_any(host(rd), host(13), offset, T0);
                } else {
                    self.asm.li(host(rd), (pc & !2).wrapping_add(4).wrapping_add(offset as u32));
                }
            }
            _ if op & 0xff00 == 0xb000 => {
                let imm = i32::from(op & 0x7f) << 2;
                let imm = if op & 0x80 != 0 { -imm } else { imm };
                self.asm.addi_any(host(13), host(13), imm, T0);
            }
            _ if op & 0xf600 == 0xb400 => self.thumb_push_pop(&insn),
            _ if op & 0xf000 == 0xc000 => self.thumb_ldm_stm(&insn),
            _ if op & 0xf000 == 0xd000 => {
                let cond = u32::from(op >> 8) & 15;
                let offset = (((u32::from(op) & 0xff) << 24) as i32) >> 23;
                let target = pc.wrapping_add(4).wrapping_add(offset as u32);
                let fall = self.asm.label();
                self.branch_unless(cond, fall);
                let p0 = self.pending;
                self.direct_branch(target, offset < 0);
                self.asm.section = Section::Hot;
                self.asm.bind(fall);
                self.pending = p0;
                self.link(pc.wrapping_add(2));
            }
            _ if op & 0xf800 == 0xe000 => {
                let offset = (((u32::from(op) & 0x7ff) << 21) as i32) >> 20;
                self.direct_branch(pc.wrapping_add(4).wrapping_add(offset as u32), offset < 0);
            }
            _ if op & 0xf800 == 0xf000 => {
                let offset = (((u32::from(op) & 0x7ff) << 21) as i32) >> 9;
                let lr = pc.wrapping_add(4).wrapping_add(offset as u32);
                self.asm.li(host(14), lr);
                self.bl_prefix = Some(lr);
            }
            _ => {
                // BL suffix.
                let offset = (u32::from(op) & 0x7ff) << 1;
                let link = pc.wrapping_add(2) | 1;
                match self.bl_prefix.take() {
                    Some(lr) => {
                        let target = (lr & !1).wrapping_add(offset);
                        self.asm.li(host(14), link);
                        self.direct_branch(target, false);
                    }
                    _ => {
                        self.asm.emit(andi(A0, host(14), -2));
                        self.asm.addi_any(A0, A0, offset as i32, T0);
                        self.asm.emit(ori(A0, A0, 1));
                        self.asm.li(host(14), link);
                        self.dispatch();
                    }
                }
            }
        }
        if op & 0xf800 != 0xf000 {
            self.bl_prefix = None;
        }
    }

    fn thumb_transfer(&mut self, insn: &Insn, load: bool, kind: LoadKind, width: usize, rd: usize) {
        if load {
            self.load(kind, false, host(rd), &[]);
            self.cost(1);
        } else {
            let exit = self.status_exit_label(insn);
            self.store(width, false, host(rd), &[], Some(exit));
        }
    }

    /// Immediate shift of `src` into `dst` (both host registers), setting C
    /// when live. `kind` is LSL, LSR, ASR or ROR (ARM only).
    pub(super) fn shift_imm(&mut self, kind: u32, amount: u32, src: Reg, dst: Reg, needed: u8) {
        let carry = needed & C != 0;
        let a = &mut self.asm;
        match (kind, amount) {
            (0, 0) => a.mv(dst, src),
            (0, n) => {
                if carry {
                    a.emit(bexti(T2, src, 32 - n));
                    a.emit(sw(T2, S0, off::C));
                }
                a.emit(slli(dst, src, n));
            }
            (1, 0) => {
                if carry {
                    a.emit(srli(T2, src, 31));
                    a.emit(sw(T2, S0, off::C));
                }
                a.mv(dst, ZERO);
            }
            (1, n) => {
                if carry {
                    a.emit(bexti(T2, src, n - 1));
                    a.emit(sw(T2, S0, off::C));
                }
                a.emit(srli(dst, src, n));
            }
            (2, 0) => {
                if carry {
                    a.emit(srli(T2, src, 31));
                    a.emit(sw(T2, S0, off::C));
                }
                a.emit(srai(dst, src, 31));
            }
            (2, n) => {
                if carry {
                    a.emit(bexti(T2, src, n - 1));
                    a.emit(sw(T2, S0, off::C));
                }
                a.emit(srai(dst, src, n));
            }
            (_, 0) => {
                // RRX.
                a.emit(lw(T0, S0, off::C));
                a.emit(slli(T0, T0, 31));
                if carry {
                    a.emit(andi(T2, src, 1));
                    a.emit(sw(T2, S0, off::C));
                }
                a.emit(srli(T1, src, 1));
                a.emit(or(dst, T1, T0));
            }
            (_, n) => {
                a.emit(rori(dst, src, n));
                if carry {
                    a.emit(srli(T2, dst, 31));
                    a.emit(sw(T2, S0, off::C));
                }
            }
        }
    }

    /// Register shift of `val` by `amount & 0xff` into A1, with the carry
    /// in T2 when `carry` (through a helper).
    pub(super) fn shift_reg(&mut self, kind: u32, val: Reg, amount: Reg, carry: bool) {
        if carry {
            self.asm.mv(A2, amount);
            self.asm.emit(andi(A2, A2, 0xff));
            self.asm.mv(A1, val);
            let target = self.tramps.shift[kind as usize];
            self.call(target, &[]);
            self.asm.mv(T2, A1);
            self.asm.mv(A1, A0);
            return;
        }
        let a = &mut self.asm;
        a.emit(andi(T2, amount, 0xff));
        match kind {
            0 | 1 => {
                a.emit(if kind == 0 { sll(T1, val, T2) } else { srl(T1, val, T2) });
                a.emit(sltiu(T0, T2, 32));
                a.emit(sub(T0, ZERO, T0));
                a.emit(and(A1, T1, T0));
            }
            2 => {
                a.emit(sltiu(T0, T2, 32));
                a.emit(addi(T0, T0, -1));
                a.emit(or(T2, T2, T0));
                a.emit(sra(A1, val, T2));
            }
            _ => {
                a.emit(srl(T1, val, T2));
                a.emit(sub(T0, ZERO, T2));
                a.emit(sll(T0, val, T0));
                a.emit(or(A1, T1, T0));
            }
        }
    }

    fn thumb_alu(&mut self, op: u16, needed: u8) {
        let rd = usize::from(op & 7);
        let rs = usize::from((op >> 3) & 7);
        let d = host(rd);
        let s = host(rs);
        let alu_op = (op >> 6) & 15;
        let direct = needed == 0;
        let logic = |t: &mut Self, word: u32, writes: bool| {
            t.asm.emit(word);
            if !direct {
                t.set_nz(needed, T1);
                if writes {
                    t.asm.mv(d, T1);
                }
            }
        };
        let out = if direct { d } else { T1 };
        match alu_op {
            0 => logic(self, and(out, d, s), true),
            1 => logic(self, xor(out, d, s), true),
            8 => {
                if !direct {
                    self.asm.emit(and(T1, d, s));
                    self.set_nz(needed, T1);
                }
            }
            12 => logic(self, or(out, d, s), true),
            14 => logic(self, andn(out, d, s), true),
            15 => logic(self, xori(out, s, -1), true),
            2 | 3 | 4 | 7 => {
                let kind = match alu_op {
                    2 => 0,
                    3 => 1,
                    4 => 2,
                    _ => 3,
                };
                self.shift_reg(kind, d, s, needed & C != 0);
                if needed & C != 0 {
                    self.asm.emit(sw(T2, S0, off::C));
                }
                self.asm.mv(d, A1);
                self.set_nz(needed, d);
                self.cost(1);
            }
            5 => {
                self.arith(Alu::Adc, needed, d, s);
                self.asm.mv(d, T1);
            }
            6 => {
                self.asm.emit(xori(A1, s, -1));
                self.arith(Alu::Adc, needed, d, A1);
                self.asm.mv(d, T1);
            }
            9 => {
                if direct {
                    self.asm.emit(sub(d, ZERO, s));
                } else {
                    self.asm.mv(A1, s);
                    self.arith(Alu::Sub, needed, ZERO, A1);
                    self.asm.mv(d, T1);
                }
            }
            10 => self.arith(Alu::Sub, needed, d, s),
            11 => self.arith(Alu::Add, needed, d, s),
            _ => {
                self.mul_cycles(s);
                self.asm.emit(mul(d, d, s));
                self.set_nz(needed, d);
                self.set_c_const(needed, false);
                self.set_v_zero(needed);
            }
        }
    }

    fn thumb_push_pop(&mut self, insn: &Insn) {
        let op = insn.op;
        let rlist = op & 0xff;
        let extra = op & 0x100 != 0;
        let pop = op & 0x0800 != 0;
        let sp = host(13);
        let count = rlist.count_ones() + u32::from(extra);
        // Registers in address order (A1 stands for PC or LR).
        let mut regs = [ZERO; 9];
        let mut n = 0;
        if !pop && extra {
            regs[n] = host(14);
            n += 1;
        }
        for r in (0..8).rev() {
            if rlist >> r & 1 != 0 {
                regs[n] = host(r);
                n += 1;
            }
        }
        if pop && extra {
            regs[n] = A1;
            n += 1;
        }
        let regs = &mut regs[..n];
        if !pop {
            regs.reverse();
        } else {
            regs[..n - usize::from(extra)].reverse();
        }
        // Lowest address; the whole range must sit in one 32 KiB mirror of
        // internal work RAM, else the interpreter runs the instruction. So
        // must a push over translated code. Stacks mostly sit above code, so
        // one shift rules that out: no page from the first up holds any.
        // Else check the words (Pokemon runs its flash routines on the stack).
        let interp = self.cold_exit(self.insn_pending, insn.pc, Exit::Interp, self.prev_seq);
        let low = if pop { 0 } else { -4 * count as i32 };
        self.asm.emit(addi(A0, sp, low));
        self.asm.emit(andi(A0, A0, -4));
        self.asm.emit(srli(T1, A0, 24));
        self.asm.emit(addi(T1, T1, -3));
        self.asm.branch(Cond::Ne, T1, ZERO, interp);
        self.ram_offset(15, 1);
        self.asm.emit(addi(T0, T1, 4 * (count as i32 - 1)));
        self.asm.emit(srli(T2, T0, 15));
        self.asm.branch(Cond::Ne, T2, ZERO, interp);
        if !pop {
            self.asm.emit(lw(T2, S0, off::IW_PAGES));
            self.asm.emit(srli(T0, T1, 10));
            self.asm.emit(srl(T2, T2, T0));
            let resume = self.asm.label();
            self.asm.section = Section::Cold;
            let check = self.asm.here();
            self.asm.emit(addi(T0, T1, 4 * (count as i32 - 1)));
            self.asm.far(RA, RA, self.tramps.push_check);
            self.asm.branch(Cond::Ne, T2, ZERO, interp);
            self.asm.jump(resume);
            self.asm.section = Section::Hot;
            self.asm.branch(Cond::Ne, T2, ZERO, check);
            self.asm.bind(resume);
        }
        self.asm.emit(add(T1, T1, T3));
        let call = !pop && rlist == 0;
        if call {
            self.asm.emit(lw(T0, T1, 0));
        }
        for (index, &reg) in regs.iter().enumerate() {
            let at = 4 * index as i32;
            self.asm.emit(if pop { lw(reg, T1, at) } else { sw(reg, T1, at) });
        }
        if call {
            // Loops that wait for an interrupt call small functions (Advance
            // Wars): a push of LR counts by how it changes the stack, which
            // over a round of such a loop is not at all. The factor is odd:
            // any change counts, and not like a few stores.
            self.asm.emit(sub(T0, host(14), T0));
            self.asm.li(T2, 0x9e37_79b1);
            self.asm.emit(mul(T0, T0, T2));
            self.asm.emit(lw(T2, S0, off::EFFECTS));
            self.asm.emit(add(T2, T2, T0));
            self.asm.emit(sw(T2, S0, off::EFFECTS));
        } else if !pop {
            self.effects();
        }
        let n_cost = u32::from(self.timing[3][1][0]);
        let s_cost = u32::from(self.timing[3][1][1]);
        // Left pending: the next flush or call subtracts it. The inline
        // path calls no helper, so a push has no status to check.
        self.worst += self.max_cost[1] * count;
        self.pending += n_cost + s_cost * (count - 1);
        if pop {
            self.asm.addi_any(sp, sp, 4 * count as i32, T0);
            self.cost(1);
            if extra {
                self.asm.emit(ori(A0, A1, 1));
                self.dispatch();
            }
        } else {
            self.asm.addi_any(sp, sp, -4 * count as i32, T0);
        }
    }

    fn thumb_ldm_stm(&mut self, insn: &Insn) {
        let op = insn.op;
        let rb = ((op >> 8) & 7) as usize;
        let rlist = op & 0xff;
        let count = rlist.count_ones();
        if op & 0x0800 != 0 {
            self.asm.emit(andi(A2, host(rb), -4));
            let mut seq = false;
            let mut index = 0;
            let final_base = rlist >> rb & 1 == 0;
            if final_base {
                self.asm.addi_any(host(rb), host(rb), 4 * count as i32, T0);
            }
            for r in 0..8 {
                if rlist >> r & 1 != 0 {
                    self.asm.emit(addi(A0, A2, 4 * index));
                    self.load(LoadKind::Raw32, seq, host(r), &[A2]);
                    seq = true;
                    index += 1;
                }
            }
            self.cost(1);
        } else {
            self.asm.emit(andi(A2, host(rb), -4));
            let mut seq = false;
            let mut index = 0;
            for r in 0..8 {
                if rlist >> r & 1 != 0 {
                    self.asm.emit(addi(A0, A2, 4 * index));
                    let val = if r == rb {
                        let value = if index == 0 { 0 } else { 4 * index + 4 * (count as i32 - 1) };
                        self.asm.emit(addi(A1, A2, value));
                        A1
                    } else {
                        host(r)
                    };
                    self.store(2, seq, val, &[A2], None);
                    seq = true;
                    index += 1;
                }
            }
            self.asm.addi_any(host(rb), host(rb), 4 * count as i32, T0);
            self.status_check(insn.pc.wrapping_add(2), false);
        }
    }

}
