/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

impl Translator<'_> {
    /// Offset of A0 in a RAM region into T1 (`bits` address bits kept).
    pub(super) fn ram_offset(&mut self, bits: u32, align: u32) {
        self.asm.emit(slli(T1, A0, 32 - bits));
        self.asm.emit(srli(T1, T1, 32 - bits));
        if align > 1 {
            self.asm.emit(andi(T1, T1, -(align as i32)));
        }
    }

    fn load_op(kind: LoadKind, dst: Reg, base: Reg, imm: i32) -> u32 {
        match kind {
            LoadKind::U8 => lbu(dst, base, imm),
            LoadKind::S8 => lb(dst, base, imm),
            LoadKind::U16 => lhu(dst, base, imm),
            LoadKind::S16 => lh(dst, base, imm),
            LoadKind::Word | LoadKind::Raw32 => lw(dst, base, imm),
        }
    }

    /// Load from the address in A0 into `dst` (a guest register, A1 or A2)
    /// through a shared routine: a call is smaller than an inline path.
    /// A2 is preserved across it.
    pub(super) fn load(&mut self, kind: LoadKind, seq: bool, dst: Reg, _save: &[Reg]) {
        self.worst += self.max_cost[usize::from(kind.word())];
        self.asm.li(T2, self.pending);
        self.asm.far(RA, RA, self.tramps.shared_load[kind as usize][usize::from(seq)]);
        self.asm.mv(dst, A0);
    }

    /// The work RAM region (2 or 3) a load based on guest register `base`
    /// likely reads, if that is worth a path of its own in the block: only in
    /// code in internal work RAM, which is little and hot.
    pub(super) fn likely_ram(&self, kind: LoadKind, base: usize) -> Option<u32> {
        if !self.in_iwram {
            return None;
        }
        if self.written >> base & 1 != 0 {
            // A pointer just read or worked out: words are mostly tables in
            // the fast memory, bytes in the large one.
            return Some(if kind.word() { 3 } else { 2 });
        }
        let region = self.registers?.get(base)? >> 24;
        matches!(region, 2 | 3).then_some(region)
    }

    /// `load` of a single value, without a call if it is in RAM `region`.
    // Kept out of internal RAM, which is short: little code gets here.
    #[inline(never)]
    #[unsafe(link_section = ".text.jit_rare")]
    pub(super) fn load_likely(&mut self, kind: LoadKind, dst: Reg, region: Option<u32>) {
        let Some(region) = region else {
            return self.load(kind, false, dst, &[]);
        };
        let cost = u32::from(self.timing[region as usize][usize::from(kind.word())][0]);
        let (other, done) = (self.asm.label(), self.asm.label());
        // The address's low bits go to the top, where any fails the test.
        let low_bits = match kind {
            LoadKind::U8 | LoadKind::S8 => 0,
            LoadKind::U16 | LoadKind::S16 => 1,
            LoadKind::Word | LoadKind::Raw32 => 2,
        };
        if low_bits == 0 {
            self.asm.emit(srli(T0, A0, 24));
        } else {
            self.asm.emit(rori(T0, A0, low_bits));
            self.asm.emit(srli(T0, T0, 24 - low_bits));
        }
        self.asm.emit(addi(T0, T0, -(region as i32)));
        self.asm.branch(Cond::Ne, T0, ZERO, other);
        // Mirrors too: the Classic NES games use them throughout.
        let (bits, ram) = if region == 3 { (15, T3) } else { (18, T4) };
        self.ram_offset(bits, 1);
        self.asm.emit(add(T1, T1, ram));
        self.asm.emit(Self::load_op(kind, dst, T1, 0));
        self.asm.section = Section::Cold;
        self.asm.bind(other);
        self.load(kind, false, dst, &[]);
        // The other path leaves its cost pending.
        self.asm.emit(addi(S1, S1, cost as i32));
        self.asm.jump(done);
        self.asm.section = Section::Hot;
        self.asm.bind(done);
        self.pending += cost;
    }

    /// Shared load routine: A0 = address, T2 = pending cycles; returns the
    /// value in A0.
    /// Preserves A2 and guest registers.
    // Built once at startup: kept in flash, out of the internal RAM the
    // translator's own code is linked to (main/rwtext_hook.x).
    #[inline(never)]
    #[unsafe(link_section = ".text.jit_shared_routines")]
    pub fn shared_load_routine(&mut self, kind: LoadKind, seq: bool) {
        let word = kind.word();
        let align = match kind {
            LoadKind::U16 | LoadKind::S16 => 2,
            LoadKind::Word => 4,
            _ => 1,
        };
        let mask_align = if kind == LoadKind::Raw32 { 4 } else { 1 };
        let iw_cost = u32::from(self.timing[3][usize::from(word)][usize::from(seq)]);
        let ew_cost = u32::from(self.timing[2][usize::from(word)][usize::from(seq)]);
        let rom_n = u32::from(self.timing[8][usize::from(word)][0]);
        let rom_s = u32::from(self.timing[8][usize::from(word)][1]);
        let not_iw = self.asm.label();
        let not_ew = self.asm.label();
        let slow = self.asm.label();
        self.asm.section = Section::Hot;
        self.pending = 0;

        self.asm.emit(srli(T0, A0, 24));
        self.asm.emit(addi(T1, T0, -3));
        self.asm.branch(Cond::Ne, T1, ZERO, not_iw);
        if align > 1 {
            self.asm.emit(andi(T1, A0, align - 1));
            self.asm.branch(Cond::Ne, T1, ZERO, slow);
        }
        self.ram_offset(15, mask_align);
        self.asm.emit(add(T1, T1, T3));
        self.asm.emit(Self::load_op(kind, A0, T1, 0));
        self.sub_cycles(iw_cost);
        self.asm.emit(jalr(ZERO, RA, 0));

        self.asm.bind(not_iw);
        self.asm.emit(addi(T1, T0, -2));
        self.asm.branch(Cond::Ne, T1, ZERO, not_ew);
        if align > 1 {
            self.asm.emit(andi(T1, A0, align - 1));
            self.asm.branch(Cond::Ne, T1, ZERO, slow);
        }
        self.ram_offset(18, mask_align);
        self.asm.emit(add(T1, T1, T4));
        self.asm.emit(Self::load_op(kind, A0, T1, 0));
        self.sub_cycles(ew_cost);
        self.asm.emit(jalr(ZERO, RA, 0));

        self.asm.bind(not_ew);
        self.asm.emit(srli(T1, A0, 25));
        self.asm.emit(addi(T1, T1, -4));
        self.asm.branch(Cond::Ne, T1, ZERO, slow);
        if align > 1 {
            self.asm.emit(andi(T1, A0, align - 1));
            self.asm.branch(Cond::Ne, T1, ZERO, slow);
        }
        self.ram_offset(25, mask_align);
        let cached = self.asm.label();
        let read_rom = self.asm.label();
        self.asm.branch(Cond::Geu, T1, T6, cached);
        self.asm.emit(addi(T0, T1, -0xc0));
        self.asm.emit(sltiu(T0, T0, 16));
        self.asm.branch(Cond::Ne, T0, ZERO, slow);
        self.asm.emit(add(T1, T1, T5));
        self.asm.bind(read_rom);
        if seq && rom_n != rom_s {
            // A sequential burst restarts at each 128 KiB boundary.
            let boundary = self.asm.label();
            self.asm.emit(slli(T0, A0, 15));
            self.asm.emit(Self::load_op(kind, A0, T1, 0));
            self.asm.branch(Cond::Eq, T0, ZERO, boundary);
            self.sub_cycles(rom_s);
            self.asm.emit(jalr(ZERO, RA, 0));
            self.asm.bind(boundary);
            self.sub_cycles(rom_n);
        } else {
            self.asm.emit(Self::load_op(kind, A0, T1, 0));
            self.sub_cycles(if seq { rom_s } else { rom_n });
        }
        self.asm.emit(jalr(ZERO, RA, 0));

        // T1 is a 25-bit ROM offset. Only fully decoded pages have a
        // nonzero slot. A miss leaves A0 intact for the normal bus helper.
        self.asm.bind(cached);
        let shift = crate::packed::PAGE.trailing_zeros();
        self.asm.emit(lw(T0, S0, off::ROM_CACHE));
        self.asm.branch(Cond::Eq, T0, ZERO, slow);
        self.asm.emit(srli(T1, T1, shift));
        self.asm.emit(add(T1, T1, T0));
        self.asm.emit(lbu(T1, T1, 0));
        self.asm.branch(Cond::Eq, T1, ZERO, slow);
        self.asm.emit(addi(T1, T1, -1));
        self.asm.emit(slli(T1, T1, shift));
        self.asm.emit(add(T0, T0, T1));
        self.ram_offset(shift, mask_align);
        self.asm.emit(add(T1, T1, T0));
        self.asm.emit(addi(T1, T1, crate::packed::TABLE as i32));
        self.asm.jump(read_rom);

        self.asm.bind(slow);
        self.slow_call(self.tramps.load[kind as usize][usize::from(seq)], false);
    }

    /// Helper call from a shared routine: A0 = address (A1 = value for
    /// stores), T2 = pending cycles; returns to the caller's RA.
    fn slow_call(&mut self, tramp: u32, store: bool) {
        let a = &mut self.asm;
        a.emit(sw(RA, S0, off::SCRATCH + 4));
        a.emit(sw(T2, S0, off::SCRATCH + 8));
        a.emit(sw(A2, S0, off::SCRATCH));
        a.emit(sub(S1, S1, T2));
        if store {
            a.emit(addi(A2, A1, 0));
        }
        a.emit(addi(A1, A0, 0));
        a.far(RA, RA, tramp);
        a.emit(lw(T2, S0, off::SCRATCH + 8));
        a.emit(add(S1, S1, T2));
        a.emit(lw(A2, S0, off::SCRATCH));
        a.emit(lw(RA, S0, off::SCRATCH + 4));
        a.emit(jalr(ZERO, RA, 0));
    }

    /// Load from a constant address into `dst`.
    pub(super) fn load_const(&mut self, kind: LoadKind, addr: u32, dst: Reg) {
        debug_assert!(kind == LoadKind::Raw32);
        let region = addr >> 24;
        let cost = bus_cycles(&self.timing, addr, false, true);
        if matches!(region, 8 | 9) && self.guest.rom_constant(addr & !3)
            && let Some(value) = self.guest.peek32(addr & !3)
        {
            self.asm.li(dst, value);
            self.cost(cost);
        } else if region == 3 {
            let offset = (addr & 0x7ffc) as i32;
            self.asm.addi_any(T1, T3, offset, T0);
            self.asm.emit(lw(dst, T1, 0));
            self.cost(cost);
        } else if region == 2 {
            let offset = (addr & 0x3fffc) as i32;
            self.asm.addi_any(T1, T4, offset, T0);
            self.asm.emit(lw(dst, T1, 0));
            self.cost(cost);
        } else {
            self.asm.li(A0, addr);
            self.load(kind, false, dst, &[]);
        }
    }

    /// Store `val` (a guest register, A1 or A2) to the address in A0. With
    /// `exit_after`, leave straight to `exit_after` when the helper reports
    /// a status (single stores that end their instruction). Goes through a
    /// shared routine, like `load`.
    pub(super) fn store(&mut self, width: usize, seq: bool, val: Reg, _save: &[Reg], exit_after: Option<Label>) {
        self.worst += self.max_cost[usize::from(width == 2)];
        self.asm.mv(A1, val);
        self.asm.li(T2, self.pending);
        self.asm.far(RA, RA, self.tramps.shared_store[width][usize::from(seq)]);
        if let Some(exit) = exit_after {
            self.asm.branch(Cond::Ne, A0, ZERO, exit);
        }
    }

    fn store_op(width: usize, val: Reg) -> u32 {
        match width {
            0 => sb(val, T1, 0),
            1 => sh(val, T1, 0),
            _ => sw(val, T1, 0),
        }
    }

    /// Shared store routine: A0 = address, A1 = value, T2 = pending
    /// cycles; returns the helper status (0 on the fast paths) in A0. Preserves A2 and guest registers.
    // Built once at startup: kept in flash, out of the internal RAM the
    // translator's own code is linked to (main/rwtext_hook.x).
    #[inline(never)]
    #[unsafe(link_section = ".text.jit_shared_routines")]
    pub fn shared_store_routine(&mut self, width: usize, seq: bool) {
        let word = width == 2;
        let align = 1u32 << width;
        let iw_cost = u32::from(self.timing[3][usize::from(word)][usize::from(seq)]);
        let ew_cost = u32::from(self.timing[2][usize::from(word)][usize::from(seq)]);
        let not_iw = self.asm.label();
        let slow = self.asm.label();
        self.asm.section = Section::Hot;
        self.pending = 0;
        // T2 is needed by the code checks; keep the pending count aside.
        self.asm.emit(sw(T2, S0, off::SCRATCH + 8));

        self.asm.emit(srli(T0, A0, 24));
        self.asm.emit(addi(T1, T0, -3));
        self.asm.branch(Cond::Ne, T1, ZERO, not_iw);
        self.ram_offset(15, align);
        self.word_check(off::IW_BITMAP, slow);
        self.asm.emit(add(T1, T1, T3));
        self.asm.emit(Self::store_op(width, A1));
        self.effects();
        self.sub_cycles(iw_cost);
        self.asm.emit(addi(A0, ZERO, 0));
        self.asm.emit(jalr(ZERO, RA, 0));

        self.asm.bind(not_iw);
        self.asm.emit(addi(T1, T0, -2));
        self.asm.branch(Cond::Ne, T1, ZERO, slow);
        self.ram_offset(18, align);
        self.word_check(off::EW_BITMAP, slow);
        self.asm.emit(add(T1, T1, T4));
        self.asm.emit(Self::store_op(width, A1));
        self.effects();
        self.sub_cycles(ew_cost);
        self.asm.emit(addi(A0, ZERO, 0));
        self.asm.emit(jalr(ZERO, RA, 0));

        self.asm.bind(slow);
        self.asm.emit(lw(T2, S0, off::SCRATCH + 8));
        self.slow_call(self.tramps.store[width][usize::from(seq)], true);
    }

    /// Shared routine for a push: T2 = nonzero if any word from offset T1
    /// up to offset T0 of internal work RAM (at most 32 words) holds
    /// translated code. Keeps T1.
    #[inline(never)]
    #[unsafe(link_section = ".text.jit_shared_routines")]
    pub fn push_check_routine(&mut self) {
        let two = self.asm.label();
        self.asm.section = Section::Hot;
        // The bits from the first word up, and the bitmap index of each end.
        self.asm.emit(lw(A0, S0, off::IW_BITMAP));
        self.asm.emit(srli(A2, T1, 7));
        self.asm.emit(sh2add(T2, A2, A0));
        self.asm.emit(lw(T2, T2, 0));
        self.asm.emit(srli(A1, T1, 2));
        self.asm.emit(srl(T2, T2, A1));
        self.asm.emit(srli(A1, T0, 7));
        self.asm.branch(Cond::Ne, A1, A2, two);
        // One bitmap word: shift out the bits after the last.
        self.asm.emit(sub(A1, T0, T1));
        self.asm.emit(srli(A1, A1, 2));
        self.asm.emit(xori(A1, A1, -1));
        self.asm.emit(sll(T2, T2, A1));
        self.asm.emit(jalr(ZERO, RA, 0));
        // Two: and the second's bits up to the last.
        self.asm.bind(two);
        self.asm.emit(sh2add(A1, A1, A0));
        self.asm.emit(lw(A1, A1, 0));
        self.asm.emit(srli(T0, T0, 2));
        self.asm.emit(xori(T0, T0, -1));
        self.asm.emit(sll(A1, A1, T0));
        self.asm.emit(or(T2, T2, A1));
        self.asm.emit(jalr(ZERO, RA, 0));
    }

    /// Branch to `hit` if the word at offset T1 of a work RAM area holds
    /// translated code (word bitmap).
    fn word_check(&mut self, bitmap: i32, hit: Label) {
        self.asm.emit(lw(T2, S0, bitmap));
        self.asm.emit(srli(T0, T1, 7));
        self.asm.emit(sh2add(T2, T0, T2));
        self.asm.emit(lw(T2, T2, 0));
        self.asm.emit(srli(T0, T1, 2));
        self.asm.emit(bext(T2, T2, T0));
        self.asm.branch(Cond::Ne, T2, ZERO, hit);
    }

}
