/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Guest block decoding, flag liveness and RV32 code generation.
//!
//! Every translated instruction reproduces the interpreter's results and
//! its bus timing: static costs (instruction fetches, internal cycles,
//! branch refills) are summed while translating and subtracted from s1 at
//! block exits and around helper calls; costs that depend on the accessed
//! memory region are subtracted on each memory path.

use alloc::vec::Vec;
use core::ops::Range;

use super::flags::{self, ALL, C, N, NZ, NZC, V, Z};
use super::own_rv::*;
use super::{CHECKED, EXIT_SEQ, EXIT_THUMB, Exit, LoadKind, bus_cycles, key, off, reload_cycles, translatable};

/// Read access to guest code and timing for the translator.
pub trait Guest {
    fn timing(&self) -> &[[[u8; 2]; 2]; 16];
    /// Untimed read of code or constant data in work RAM or ROM.
    fn peek16(&self, addr: u32) -> Option<u16>;
    fn peek32(&self, addr: u32) -> Option<u32>;
    /// Whether ROM data reads at `addr` may be folded to constants.
    fn rom_constant(&self, addr: u32) -> bool;
}

/// Exec addresses of the shared routines (see `runtime`).
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Tramps {
    pub exit: u32,
    /// `exit` with its arguments in the words after the call (RA): r15 and
    /// info, or (`link_data`, called from a link site) the target key.
    pub exit_data: u32,
    pub link_data: u32,
    pub shared_load: [[u32; 2]; super::LOAD_KINDS],
    pub shared_store: [[u32; 2]; super::STORE_WIDTHS],
    pub push_check: u32,
    pub loop_check: u32,
    pub dispatch: u32,
    pub load: [[u32; 2]; super::LOAD_KINDS],
    pub store: [[u32; 2]; super::STORE_WIDTHS],
    pub shift: [u32; 4],
    pub psr: u32,
}

/// A finished block.
#[derive(Default)]
pub struct Output {
    pub words: Vec<u32>,
    /// Link sites: word index of the two-word jump and the target key.
    pub sites: Vec<(usize, u32)>,
    /// Absolute calls: word index and target (see [`super::rv::relocate`]).
    pub calls: Vec<(usize, u32)>,
    /// Guest bytes covered, `[start, end)`.
    pub start: u32,
    pub end: u32,
    pub guest_insns: usize,
    /// The guest code the translation depends on: the block, and what may
    /// run after it as far as it was looked at (for the flags it needs).
    pub reads: [Range<u32>; 3],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fail {
    /// The first instruction needs the interpreter (or isn't readable).
    Untranslatable,
    /// Code does not fit the branch ranges; retry with fewer instructions.
    TooLong,
}

#[derive(Clone, Copy, Debug)]
struct Insn {
    pc: u32,
    op: u32,
    reads: u8,
    /// Flags definitely written when the instruction executes.
    writes: u8,
    /// ARM condition (14 = always).
    cond: u32,
    ends: bool,
    /// The access of the fetch after this instruction when it executes.
    seq_after: bool,
}

const MAX_INSNS: usize = 40;

/// Host register of guest register `r` (r0-r14). All caller-saved beyond
/// r0-r9 (x18-x27), so helper routines save r10-r14 around calls.
#[inline]
pub(crate) const fn host(r: usize) -> Reg {
    match r {
        0..10 => 18 + r as Reg,
        10 => 13,
        11 => 5,
        12 => 6,
        13 => 16,
        _ => 17,
    }
}

// ---------------------------------------------------------------------------
// Decoding and liveness
// ---------------------------------------------------------------------------

fn thumb_insn(pc: u32, op: u16) -> Option<Insn> {
    let mut insn = Insn { pc, op: u32::from(op), reads: 0, writes: 0, cond: 14, ends: false, seq_after: true };
    match op {
        _ if op & 0xf800 == 0x1800 => insn.writes = ALL,
        _ if op & 0xe000 == 0x0000 => {
            let lsl0 = op >> 11 == 0 && (op >> 6) & 31 == 0;
            insn.writes = if lsl0 { NZ } else { NZC };
        }
        _ if op & 0xe000 == 0x2000 => insn.writes = if (op >> 11) & 3 == 0 { NZ } else { ALL },
        _ if op & 0xfc00 == 0x4000 => match (op >> 6) & 15 {
            0 | 1 | 8 | 12 | 14 | 15 => insn.writes = NZ,
            2 | 3 | 4 | 7 => {
                insn.reads = C;
                insn.writes = NZC;
            }
            5 | 6 => {
                insn.reads = C;
                insn.writes = ALL;
            }
            _ => insn.writes = ALL,
        },
        _ if op & 0xfc00 == 0x4400 => {
            let kind = (op >> 8) & 3;
            let rd = ((op >> 4) & 8) | (op & 7);
            match kind {
                1 => insn.writes = ALL,
                3 => insn.ends = true,
                _ if rd == 15 => insn.ends = true,
                _ => {}
            }
        }
        _ if op & 0xf800 == 0x4800 => insn.seq_after = false,
        _ if op & 0xf200 == 0x5000 => insn.seq_after = op & 0x0800 != 0,
        _ if op & 0xf200 == 0x5200 => insn.seq_after = false,
        _ if op & 0xe000 == 0x6000 || op & 0xf000 == 0x8000 || op & 0xf000 == 0x9000 => {
            insn.seq_after = op & 0x0800 != 0;
        }
        _ if op & 0xf000 == 0xa000 || op & 0xff00 == 0xb000 => {}
        _ if op & 0xf600 == 0xb400 => {
            insn.seq_after = false;
            insn.ends = op & 0x0900 == 0x0900;
        }
        _ if op & 0xf000 == 0xc000 => {
            if op & 0xff == 0 {
                return None;
            }
            insn.seq_after = false;
        }
        _ if op & 0xff00 == 0xdf00 => return None,
        _ if op & 0xf000 == 0xd000 => {
            insn.reads = flags::cond_reads(u32::from(op >> 8) & 15);
            insn.ends = true;
        }
        _ if op & 0xf800 == 0xe000 => insn.ends = true,
        _ if op & 0xf800 == 0xf000 => {}
        _ if op & 0xf800 == 0xf800 => insn.ends = true,
        _ => return None,
    }
    Some(insn)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ArmClass {
    Mul,
    MulLong,
    Swp,
    Bx,
    HalfReg,
    HalfImm,
    Msr,
    Mrs,
    DataProc,
    Single,
    Undefined,
    Block,
    Branch,
    Swi,
}

/// The interpreter's handler for an ARM instruction (`build.rs` order; it
/// sees only bits 20-27 and 4-7).
fn arm_class(insn: u32) -> ArmClass {
    let i = insn & 0x0ff0_00f0;
    let bit = |n: u32| i >> n & 1 != 0;
    match (i >> 26) & 3 {
        0 => {
            let special = match ((i >> 23) & 7, (i >> 4) & 15) {
                (0, 9) if !bit(22) => Some(ArmClass::Mul),
                (1, 9) => Some(ArmClass::MulLong),
                (2, 9) if (i >> 20) & 3 == 0 => Some(ArmClass::Swp),
                (2, 1) if (i >> 20) & 7 == 2 => Some(ArmClass::Bx),
                _ => None,
            };
            if let Some(class) = special {
                return class;
            }
            match (bit(25), bit(22), bit(7), bit(4)) {
                (false, false, true, true) => ArmClass::HalfReg,
                (false, true, true, true) => ArmClass::HalfImm,
                _ => {
                    if !bit(20) && (i >> 21) & 0b1100 == 0b1000 {
                        if bit(21) { ArmClass::Msr } else { ArmClass::Mrs }
                    } else {
                        ArmClass::DataProc
                    }
                }
            }
        }
        1 => {
            if bit(25) && bit(4) {
                ArmClass::Undefined
            } else {
                ArmClass::Single
            }
        }
        2 => {
            if bit(25) {
                ArmClass::Branch
            } else {
                ArmClass::Block
            }
        }
        _ => {
            if bit(25) && bit(24) {
                ArmClass::Swi
            } else {
                ArmClass::Undefined
            }
        }
    }
}

fn arm_insn(pc: u32, op: u32) -> Option<Insn> {
    let cond = op >> 28;
    if cond == 15 {
        return None;
    }
    let mut insn = Insn { pc, op, reads: 0, writes: 0, cond, ends: false, seq_after: true };
    let rn = (op >> 16) & 15;
    let rd = (op >> 12) & 15;
    let rs = (op >> 8) & 15;
    let rm = op & 15;
    let s = op >> 20 & 1 != 0;
    match arm_class(op) {
        ArmClass::Mul => {
            if [rn, rd, rs, rm].contains(&15) {
                return None;
            }
            insn.writes = if s { ALL } else { 0 };
        }
        ArmClass::MulLong => {
            if [rn, rd, rs, rm].contains(&15) {
                return None;
            }
            insn.writes = if s { ALL } else { 0 };
        }
        ArmClass::Bx => insn.ends = true,
        ArmClass::HalfReg | ArmClass::HalfImm => {
            let pre = op >> 24 & 1 != 0;
            let wb = op >> 21 & 1 != 0;
            let load = op >> 20 & 1 != 0;
            if (!pre && wb) || (load && rd == 15) || (rn == 15 && (!pre || wb)) {
                return None;
            }
            insn.seq_after = false;
        }
        ArmClass::DataProc => {
            let opcode = (op >> 21) & 15;
            if rd == 15 && s {
                return None;
            }
            let imm = op >> 25 & 1 != 0;
            let by_reg = !imm && op >> 4 & 1 != 0;
            let shift = (op >> 5) & 3;
            let amount = (op >> 7) & 31;
            let logical = matches!(opcode, 0 | 1 | 8 | 9 | 12 | 13 | 14 | 15);
            let rrx = !imm && !by_reg && shift == 3 && amount == 0;
            let shifter_c = if imm {
                (op >> 8) & 15 != 0
            } else {
                by_reg || shift != 0 || amount != 0
            };
            if matches!(opcode, 5..=7) || rrx || by_reg {
                insn.reads |= C;
            }
            if s {
                insn.writes = if logical {
                    if shifter_c { NZC } else { NZ }
                } else {
                    ALL
                };
            }
            if rd == 15 && !matches!(opcode, 8..=11) {
                insn.ends = true;
            }
        }
        ArmClass::Single => {
            let pre = op >> 24 & 1 != 0;
            let wb = op >> 21 & 1 != 0;
            let load = op >> 20 & 1 != 0;
            if (!pre && wb) || (rn == 15 && (!pre || wb)) {
                return None;
            }
            if op >> 25 & 1 != 0 && (op >> 5) & 3 == 3 && (op >> 7) & 31 == 0 {
                insn.reads |= C;
            }
            if load && rd == 15 {
                insn.ends = true;
            }
            insn.seq_after = false;
        }
        ArmClass::Block => {
            let load = op >> 20 & 1 != 0;
            if op >> 22 & 1 != 0 || op & 0xffff == 0 || rn == 15 {
                return None;
            }
            if load && op & 0x8000 != 0 {
                insn.ends = true;
            }
            insn.seq_after = false;
        }
        ArmClass::Branch => insn.ends = true,
        // Interrupt handlers run these every time. The helper reads all flags.
        ArmClass::Mrs if rd != 15 => insn.reads = ALL,
        ArmClass::Msr if op >> 25 & 1 == 0 && rm != 15 => insn.reads = ALL,
        ArmClass::Swp | ArmClass::Msr | ArmClass::Mrs | ArmClass::Undefined | ArmClass::Swi => return None,
    }
    insn.reads |= flags::cond_reads(cond);
    if cond != 14 {
        insn.writes = 0;
    }
    Some(insn)
}

fn decode(guest: &dyn Guest, pc: u32, thumb: bool) -> Option<Insn> {
    if !translatable(pc) {
        return None;
    }
    if thumb {
        thumb_insn(pc, guest.peek16(pc)?)
    } else {
        arm_insn(pc, guest.peek32(pc)?)
    }
}

/// Flags that may be read at `pc` before being written, following straight
/// line code for a few instructions. Also the end of the code looked at.
fn live_at(guest: &dyn Guest, pc: u32, thumb: bool) -> (u8, u32) {
    let size = if thumb { 2 } else { 4 };
    let mut unknown = ALL;
    let mut live = 0;
    let mut addr = pc;
    for _ in 0..24 {
        let insn = decode(guest, addr, thumb);
        addr = addr.wrapping_add(size);
        let Some(insn) = insn else { break };
        live |= insn.reads & unknown;
        unknown &= !insn.reads & !insn.writes;
        if unknown == 0 || insn.ends {
            break;
        }
    }
    (live | unknown, addr)
}

// ---------------------------------------------------------------------------
// Code generation
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum Carry {
    Unchanged,
    Const(bool),
    /// 0/1 in T2.
    Reg,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Alu {
    Add,
    Sub,
    Adc,
}

/// A translator's growable buffers, reused from block to block.
#[derive(Default)]
pub struct Scratch {
    asm: Option<Asm>,
    sites: Vec<(Label, u32)>,
    insns: Vec<Insn>,
    live_out: Vec<u8>,
}

pub struct Translator<'a> {
    guest: &'a dyn Guest,
    tramps: Tramps,
    timing: [[[u8; 2]; 2]; 16],
    /// Highest access cost (halfword, word) for `worst`: exact mode only,
    /// set on its first block.
    max_cost: [u32; 2],
    asm: Asm,
    thumb: bool,
    checked: bool,
    pending: u32,
    /// `pending` before the current instruction's fetch (exits to the
    /// interpreter that run the instruction again).
    insn_pending: u32,
    worst: u32,
    prev_seq: bool,
    sites: Vec<(Label, u32)>,
    insns: Vec<Insn>,
    live_out: Vec<u8>,
    /// Constant LR from a BL prefix earlier in the block.
    bl_prefix: Option<u32>,
    /// Register whose value N/Z were just stored from, and which of them
    /// (set by this instruction), and the previous instruction's (usable by
    /// this one before it emits anything).
    nz_reg: Option<(Reg, u8)>,
    nz_in: Option<(Reg, u8)>,
    /// Compute every flag and stop at the exact cycle the budget runs out
    /// (for state comparisons). Otherwise flags no later instruction reads
    /// are skipped, and a block entered with budget left runs to its end:
    /// events then start up to one block late.
    pub exact: bool,
    /// The guest's registers about when the block first runs, to guess what
    /// memory its loads read.
    pub registers: Option<[u32; 16]>,
    /// Registers the block has written so far (bits), and whether it lies in
    /// internal work RAM: see `likely_ram`.
    written: u16,
    in_iwram: bool,
}

impl<'a> Translator<'a> {
    /// A translator reusing `scratch`'s buffers (see `into_scratch`).
    pub fn with_scratch(guest: &'a dyn Guest, tramps: Tramps, scratch: Scratch) -> Self {
        let mut translator = Self::new(guest, tramps);
        if let Some(asm) = scratch.asm {
            translator.asm = asm;
        }
        translator.sites = scratch.sites;
        translator.insns = scratch.insns;
        translator.live_out = scratch.live_out;
        translator
    }

    pub fn into_scratch(self) -> Scratch {
        Scratch { asm: Some(self.asm), sites: self.sites, insns: self.insns, live_out: self.live_out }
    }

    pub fn new(guest: &'a dyn Guest, tramps: Tramps) -> Self {
        let timing = *guest.timing();
        Self {
            guest,
            tramps,
            timing,
            max_cost: [0; 2],
            asm: Asm::new(),
            thumb: false,
            checked: false,
            pending: 0,
            insn_pending: 0,
            worst: 0,
            prev_seq: true,
            sites: Vec::new(),
            insns: Vec::new(),
            live_out: Vec::new(),
            bl_prefix: None,
            nz_reg: None,
            nz_in: None,
            exact: false,
            registers: None,
            written: 0,
            in_iwram: false,
        }
    }

    /// Translate the block at `block_key` for placement at exec address `base`.
    pub fn translate(&mut self, block_key: u32, base: u32, out: &mut Output) -> Result<(), Fail> {
        let mut limit = MAX_INSNS;
        loop {
            match self.translate_limited(block_key, base, limit, out) {
                Err(Fail::TooLong) if limit > 4 => limit /= 2,
                result => return result,
            }
        }
    }

    fn translate_limited(&mut self, block_key: u32, base: u32, limit: usize, out: &mut Output) -> Result<(), Fail> {
        self.thumb = block_key & 1 != 0;
        let checked_only = block_key & CHECKED != 0;
        if self.exact && self.max_cost == [0; 2] {
            // The save chip's wait states may change under the block: their
            // most is 8 cycles.
            self.max_cost = [8; 2];
            for region in super::code_timing(&self.timing) {
                for (word, costs) in region.iter().enumerate() {
                    for &cost in costs {
                        self.max_cost[word] = self.max_cost[word].max(u32::from(cost));
                    }
                }
            }
        }
        let start = block_key & !1 & !CHECKED;
        let size = self.size();
        // Decode until control flow, an interpreter-only instruction, or the limit.
        self.insns.clear();
        let mut pc = start;
        let mut stop: Option<u32> = None;
        while self.insns.len() < limit {
            match decode(self.guest, pc, self.thumb) {
                Some(insn) => {
                    self.insns.push(insn);
                    if insn.ends {
                        break;
                    }
                    pc = pc.wrapping_add(size);
                }
                None => {
                    stop = Some(pc);
                    break;
                }
            }
        }
        if self.insns.is_empty() {
            return Err(Fail::Untranslatable);
        }
        let last = *self.insns.last().unwrap();
        let fallthrough = last.pc.wrapping_add(size);
        out.reads = [start..fallthrough, 0..0, 0..0];
        // Liveness: flags live after the block, then backwards.
        let mut live = if self.exact {
            ALL
        } else if last.ends {
            let mut live = 0;
            for (target, read) in self.successors(&last).into_iter().zip(&mut out.reads[1..]) {
                live |= match target {
                    Some(target) => {
                        let (live, end) = live_at(self.guest, target, self.thumb);
                        *read = target..end;
                        live
                    }
                    None => ALL,
                };
            }
            live
        } else {
            ALL
        };
        self.live_out.clear();
        self.live_out.resize(self.insns.len(), 0);
        for index in (0..self.insns.len()).rev() {
            self.live_out[index] = live;
            let insn = self.insns[index];
            live = if self.exact { ALL } else { insn.reads | (live & !insn.writes) };
        }

        self.asm.clear();
        self.sites.clear();
        // Entry, exact: run the unchecked body only if the worst case fits,
        // else the checked copy (a separate block, translated on first use).
        // Otherwise: leave only if the budget is already spent.
        let checked_entry = self.asm.label();
        if self.exact && !checked_only {
            self.asm.emit_full(0);
            self.asm.emit_full(0);
            self.asm.branch(Cond::Lt, S1, T0, checked_entry);
        } else if !self.exact {
            let spent = self.cold_exit(0, start, Exit::Budget, true);
            self.asm.branch(Cond::Ge, ZERO, S1, spent);
        }
        {
            let checked = checked_only;
            self.checked = checked;
            self.pending = 0;
            self.worst = 0;
            self.prev_seq = true;
            self.bl_prefix = None;
            self.nz_reg = None;
            self.written = 0;
            self.in_iwram = start >> 24 == 3;
            if checked {
                self.check(start, true);
            }
            for index in 0..self.insns.len() {
                let insn = self.insns[index];
                let live = self.live_out[index];
                self.instruction(insn, live);
            }
            if !last.ends {
                self.asm.section = Section::Hot;
                match stop {
                    Some(at) => self.exit_now(at, Exit::Interp, self.prev_seq),
                    None if self.prev_seq => self.link(fallthrough),
                    None => self.exit_now(fallthrough, Exit::Interp, false),
                }
            }
            if self.exact && !checked {
                let worst = self.worst;
                let (hi, lo) = hi_lo(worst);
                self.asm.patch((Section::Hot, 0), lui(T0, hi));
                self.asm.patch((Section::Hot, 2), addi(T0, T0, lo));
                // The checked copy is reached through a patchable link site.
                self.asm.section = Section::Cold;
                self.asm.bind(checked_entry);
                self.link_key(key(start, self.thumb) | CHECKED);
            }
        }
        self.asm.finish(base, &mut out.words).ok_or(Fail::TooLong)?;
        out.calls.clear();
        out.calls.extend(self.asm.call_sites());
        out.sites.clear();
        for &(label, target) in &self.sites {
            let index = self.label_index(label);
            out.sites.push((index, target));
        }
        out.start = start;
        out.end = last.pc.wrapping_add(size);
        out.guest_insns = self.insns.len();
        Ok(())
    }

    fn label_index(&self, label: Label) -> usize {
        self.asm.label_position(label)
    }

    fn successors(&self, insn: &Insn) -> [Option<u32>; 2] {
        let size = self.size();
        let next = insn.pc.wrapping_add(size);
        let op = insn.op;
        if self.thumb {
            match op {
                _ if op & 0xf000 == 0xd000 => {
                    let offset = ((((op & 0xff) << 24) as i32) >> 23) as u32;
                    [Some(insn.pc.wrapping_add(4).wrapping_add(offset)), Some(next)]
                }
                _ if op & 0xf800 == 0xe000 => {
                    let offset = ((((op & 0x7ff) << 21) as i32) >> 20) as u32;
                    [Some(insn.pc.wrapping_add(4).wrapping_add(offset)), None]
                }
                _ => [None, None],
            }
        } else {
            let fall = if insn.cond != 14 { Some(next) } else { None };
            match arm_class(op) {
                ArmClass::Branch if op >> 24 & 1 == 0 => {
                    let offset = ((((op & 0xff_ffff) << 8) as i32) >> 6) as u32;
                    let target = Some(insn.pc.wrapping_add(8).wrapping_add(offset) & !1);
                    [target, fall.or(target)]
                }
                _ => [None, fall],
            }
        }
    }

    #[inline]
    fn size(&self) -> u32 {
        if self.thumb { 2 } else { 4 }
    }

    fn info(&self, reason: Exit, seq: bool) -> u32 {
        reason as u32 | if seq { EXIT_SEQ } else { 0 } | if self.thumb { EXIT_THUMB } else { 0 }
    }

    // -- cycle accounting --------------------------------------------------

    fn cost(&mut self, cycles: u32) {
        self.pending += cycles;
        self.worst += cycles;
    }

    fn flush(&mut self) {
        let pending = core::mem::take(&mut self.pending);
        if pending != 0 {
            self.asm.addi_any(S1, S1, -(pending as i32), T0);
        }
    }

    fn sub_cycles(&mut self, cycles: u32) {
        if cycles != 0 {
            self.asm.addi_any(S1, S1, -(cycles as i32), T0);
        }
    }

    // -- exits ---------------------------------------------------------------

    /// Cold stub: subtract `flush` cycles and leave with `reason` at `pc`.
    fn cold_exit(&mut self, flush: u32, pc: u32, reason: Exit, seq: bool) -> Label {
        let saved = self.asm.section;
        self.asm.section = Section::Cold;
        let label = self.asm.here();
        self.sub_cycles(flush);
        self.exit_tail(pc, self.info(reason, seq));
        self.asm.section = saved;
        label
    }

    fn exit_tail(&mut self, pc: u32, info: u32) {
        self.asm.far(RA, RA, self.tramps.exit_data);
        self.asm.emit_full(pc);
        self.asm.emit_full(info);
    }

    /// Leave from the current position (after flushing pending cycles).
    fn exit_now(&mut self, pc: u32, reason: Exit, seq: bool) {
        self.flush();
        self.exit_tail(pc, self.info(reason, seq));
    }

    /// Before the instruction at `pc` (checked body only): stop if the
    /// budget is spent.
    fn check(&mut self, pc: u32, seq: bool) {
        self.flush();
        let exit = self.cold_exit(0, pc, Exit::Budget, seq);
        self.asm.branch(Cond::Ge, ZERO, S1, exit);
    }

    /// Flush and jump to the block for `target`, through a patchable site.
    fn link(&mut self, target: u32) {
        self.flush();
        self.link_key(key(target, self.thumb));
    }

    /// The site calls `link_data` with the key in the word after it;
    /// linking turns the call into a jump to the target block.
    fn link_key(&mut self, target_key: u32) {
        let site = self.asm.label();
        self.asm.align();
        self.asm.bind(site);
        self.asm.far(RA, RA, self.tramps.link_data);
        self.asm.emit_full(target_key);
        self.sites.push((site, target_key));
    }

    /// Flush and jump through the dispatcher with the target key in A0.
    fn dispatch(&mut self) {
        self.flush();
        self.asm.far(ZERO, RA, self.tramps.dispatch);
    }

    /// Key in A0 for a BX-style target in `reg`.
    fn bx_key(&mut self, reg: Reg) {
        let arm = self.asm.label();
        let done = self.asm.label();
        self.asm.emit(andi(T1, reg, 1));
        self.asm.mv(A0, reg);
        self.asm.branch(Cond::Eq, T1, ZERO, arm);
        self.asm.jump(done);
        self.asm.bind(arm);
        self.asm.emit(andi(A0, A0, -4));
        self.asm.bind(done);
    }

    /// Idle-loop detection for a taken backward branch to `target`. A
    /// repeat with no writes runs the snapshot comparison of
    /// `skip_idle_loop`, which leaves only when the loop can be skipped.
    fn backward_branch(&mut self, target: u32, flush_on_loop: u32) {
        let update = self.asm.label();
        let repeat = self.asm.label();
        self.asm.li(T1, target);
        self.asm.emit(lw(T0, S0, off::LAST_TARGET));
        self.asm.branch(Cond::Ne, T0, T1, update);
        self.asm.emit(lw(T0, S0, off::LAST_EFFECTS));
        self.asm.emit(lw(T2, S0, off::EFFECTS));
        self.asm.branch(Cond::Eq, T0, T2, repeat);
        self.asm.bind(update);
        let saved = self.asm.section;
        self.asm.section = Section::Cold;
        self.asm.bind(repeat);
        self.sub_cycles(flush_on_loop);
        self.asm.far(RA, RA, self.tramps.loop_check);
        if flush_on_loop != 0 {
            self.asm.addi_any(S1, S1, flush_on_loop as i32, T0);
        }
        self.asm.li(T1, target);
        self.asm.jump(update);
        self.asm.section = saved;
        self.asm.emit(sw(T1, S0, off::LAST_TARGET));
        self.asm.emit(lw(T2, S0, off::EFFECTS));
        self.asm.emit(sw(T2, S0, off::LAST_EFFECTS));
    }

    /// A direct branch: refill cost, loop check, link.
    fn direct_branch(&mut self, target: u32, backward: bool) {
        let refill = reload_cycles(&self.timing, target, self.thumb);
        self.cost(refill);
        if backward {
            let pending = self.pending;
            self.backward_branch(target, pending);
        }
        self.link(target);
    }

    // -- flags -------------------------------------------------------------

    /// Branch to `skip` when ARM condition `cond` is false.
    fn branch_unless(&mut self, cond: u32, skip: Label) {
        // N and Z straight from the register they were just stored from.
        if let Some((reg, flags)) = self.nz_in {
            let need = match cond {
                0 | 1 => Z,
                4 | 5 => N,
                _ => 0,
            };
            if need != 0 && flags & need == need {
                let (test, zero) = match cond {
                    0 => (Cond::Ne, ZERO),
                    1 => (Cond::Eq, ZERO),
                    4 => (Cond::Ge, ZERO),
                    _ => (Cond::Lt, ZERO),
                };
                self.asm.branch(test, reg, zero, skip);
                return;
            }
        }
        let a = &mut self.asm;
        match cond {
            0 => {
                a.emit(lw(T0, S0, off::Z));
                a.branch(Cond::Ne, T0, ZERO, skip);
            }
            1 => {
                a.emit(lw(T0, S0, off::Z));
                a.branch(Cond::Eq, T0, ZERO, skip);
            }
            2 => {
                a.emit(lw(T0, S0, off::C));
                a.branch(Cond::Eq, T0, ZERO, skip);
            }
            3 => {
                a.emit(lw(T0, S0, off::C));
                a.branch(Cond::Ne, T0, ZERO, skip);
            }
            4 => {
                a.emit(lw(T0, S0, off::N));
                a.branch(Cond::Ge, T0, ZERO, skip);
            }
            5 => {
                a.emit(lw(T0, S0, off::N));
                a.branch(Cond::Lt, T0, ZERO, skip);
            }
            6 => {
                a.emit(lw(T0, S0, off::V));
                a.branch(Cond::Eq, T0, ZERO, skip);
            }
            7 => {
                a.emit(lw(T0, S0, off::V));
                a.branch(Cond::Ne, T0, ZERO, skip);
            }
            8 => {
                a.emit(lw(T0, S0, off::C));
                a.branch(Cond::Eq, T0, ZERO, skip);
                a.emit(lw(T0, S0, off::Z));
                a.branch(Cond::Eq, T0, ZERO, skip);
            }
            9 => {
                let taken = a.label();
                a.emit(lw(T0, S0, off::C));
                a.branch(Cond::Eq, T0, ZERO, taken);
                a.emit(lw(T0, S0, off::Z));
                a.branch(Cond::Ne, T0, ZERO, skip);
                a.bind(taken);
            }
            10 | 11 => {
                a.emit(lw(T0, S0, off::N));
                a.emit(srli(T0, T0, 31));
                a.emit(lw(T1, S0, off::V));
                a.branch(if cond == 10 { Cond::Ne } else { Cond::Eq }, T0, T1, skip);
            }
            12 => {
                a.emit(lw(T0, S0, off::Z));
                a.branch(Cond::Eq, T0, ZERO, skip);
                a.emit(lw(T0, S0, off::N));
                a.emit(srli(T0, T0, 31));
                a.emit(lw(T1, S0, off::V));
                a.branch(Cond::Ne, T0, T1, skip);
            }
            13 => {
                let taken = a.label();
                a.emit(lw(T0, S0, off::Z));
                a.branch(Cond::Eq, T0, ZERO, taken);
                a.emit(lw(T0, S0, off::N));
                a.emit(srli(T0, T0, 31));
                a.emit(lw(T1, S0, off::V));
                a.branch(Cond::Eq, T0, T1, skip);
                a.bind(taken);
            }
            14 => {}
            _ => a.jump(skip),
        }
    }

    fn set_nz(&mut self, live: u8, res: Reg) {
        if live & NZ != 0 {
            self.nz_reg = Some((res, live & NZ));
        }
        if live & N != 0 {
            self.asm.emit(sw(res, S0, off::N));
        }
        if live & Z != 0 {
            self.asm.emit(sw(res, S0, off::Z));
        }
    }

    fn set_c_const(&mut self, live: u8, value: bool) {
        if live & C != 0 {
            if value {
                self.asm.emit(addi(T0, ZERO, 1));
                self.asm.emit(sw(T0, S0, off::C));
            } else {
                self.asm.emit(sw(ZERO, S0, off::C));
            }
        }
    }

    fn set_v_zero(&mut self, live: u8) {
        if live & V != 0 {
            self.asm.emit(sw(ZERO, S0, off::V));
        }
    }

    fn set_carry(&mut self, live: u8, carry: Carry) {
        if live & C == 0 {
            return;
        }
        match carry {
            Carry::Unchanged => {}
            Carry::Const(value) => self.set_c_const(live, value),
            Carry::Reg => self.asm.emit(sw(T2, S0, off::C)),
        }
    }

    /// `T1 = a op b` with the live flags. `a` and `b` must not be T0-T2.
    fn arith(&mut self, op: Alu, live: u8, a: Reg, b: Reg) {
        let asm = &mut self.asm;
        match op {
            Alu::Add => {
                asm.emit(add(T1, a, b));
                if live & C != 0 {
                    asm.emit(sltu(T2, T1, a));
                    asm.emit(sw(T2, S0, off::C));
                }
                if live & V != 0 {
                    asm.emit(xor(T0, a, T1));
                    asm.emit(xor(T2, b, T1));
                    asm.emit(and(T0, T0, T2));
                    asm.emit(srli(T0, T0, 31));
                    asm.emit(sw(T0, S0, off::V));
                }
            }
            Alu::Sub => {
                asm.emit(sub(T1, a, b));
                if live & C != 0 {
                    asm.emit(sltu(T2, a, b));
                    asm.emit(xori(T2, T2, 1));
                    asm.emit(sw(T2, S0, off::C));
                }
                if live & V != 0 {
                    asm.emit(xor(T0, a, b));
                    asm.emit(xor(T2, a, T1));
                    asm.emit(and(T0, T0, T2));
                    asm.emit(srli(T0, T0, 31));
                    asm.emit(sw(T0, S0, off::V));
                }
            }
            Alu::Adc => {
                asm.emit(lw(T0, S0, off::C));
                asm.emit(add(T1, a, b));
                if live & C != 0 {
                    asm.emit(sltu(T2, T1, a));
                }
                asm.emit(add(T1, T1, T0));
                if live & C != 0 {
                    asm.emit(sltu(T0, T1, T0));
                    asm.emit(or(T2, T2, T0));
                    asm.emit(sw(T2, S0, off::C));
                }
                if live & V != 0 {
                    asm.emit(xnor(T0, a, b));
                    asm.emit(xor(T2, b, T1));
                    asm.emit(and(T0, T0, T2));
                    asm.emit(srli(T0, T0, 31));
                    asm.emit(sw(T0, S0, off::V));
                }
            }
        }
        self.set_nz(live, T1);
    }

    // -- memory ------------------------------------------------------------

    fn call(&mut self, target: u32, save: &[Reg]) {
        for (slot, &reg) in save.iter().enumerate() {
            self.asm.emit(sw(reg, S0, off::SCRATCH + 4 * slot as i32));
        }
        let pending = self.pending;
        self.sub_cycles(pending);
        self.asm.far(RA, RA, target);
        if pending != 0 {
            self.asm.addi_any(S1, S1, pending as i32, T0);
        }
        for (slot, &reg) in save.iter().enumerate() {
            self.asm.emit(lw(reg, S0, off::SCRATCH + 4 * slot as i32));
        }
    }

    /// Offset of A0 in a RAM region into T1 (`bits` address bits kept).
    fn ram_offset(&mut self, bits: u32, align: u32) {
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
    fn load(&mut self, kind: LoadKind, seq: bool, dst: Reg, _save: &[Reg]) {
        self.worst += self.max_cost[usize::from(kind.word())];
        self.asm.li(T2, self.pending);
        self.asm.far(RA, RA, self.tramps.shared_load[kind as usize][usize::from(seq)]);
        self.asm.mv(dst, A0);
    }

    /// The work RAM region (2 or 3) a load based on guest register `base`
    /// likely reads, if that is worth a path of its own in the block: only in
    /// code in internal work RAM, which is little and hot.
    fn likely_ram(&self, kind: LoadKind, base: usize) -> Option<u32> {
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
    fn load_likely(&mut self, kind: LoadKind, dst: Reg, region: Option<u32>) {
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
    // translator's own code is linked to (kameno-p4/rwtext_hook.x).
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
    fn load_const(&mut self, kind: LoadKind, addr: u32, dst: Reg) {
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
    fn store(&mut self, width: usize, seq: bool, val: Reg, _save: &[Reg], exit_after: Option<Label>) {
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
    // translator's own code is linked to (kameno-p4/rwtext_hook.x).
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

    /// Lay out the routine built in the assembler at `base`.
    pub fn finish_routine(&mut self, base: u32, out: &mut Vec<u32>) -> Option<()> {
        let result = self.asm.finish(base, out);
        self.asm.clear();
        result
    }

    fn effects(&mut self) {
        self.asm.emit(lw(T2, S0, off::EFFECTS));
        self.asm.emit(addi(T2, T2, 1));
        self.asm.emit(sw(T2, S0, off::EFFECTS));
    }

    /// After a multi-store instruction: leave if a helper reported status.
    fn status_check(&mut self, next: u32, seq: bool) {
        let pending = self.pending;
        let exit = self.cold_exit(pending, next, Exit::Status, seq);
        self.asm.emit(lw(T0, S0, off::STATUS));
        self.asm.branch(Cond::Ne, T0, ZERO, exit);
    }

    /// Cold exit used after a single store instruction completes.
    fn status_exit_label(&mut self, insn: &Insn) -> Label {
        // The stub is created now but its cycle flush must equal the pending
        // count at the end of the instruction; stores add no cycles after
        // the access, so the current count is final.
        let pending = self.pending;
        self.cold_exit(pending, insn.pc.wrapping_add(self.size()), Exit::Status, insn.seq_after)
    }

    /// Dynamic multiplier array cycles for the value in `reg` (1-4).
    fn mul_cycles(&mut self, reg: Reg) {
        let a = &mut self.asm;
        a.emit(srli(T0, reg, 8));
        a.emit(sltu(T0, ZERO, T0));
        a.emit(srli(T2, reg, 16));
        a.emit(sltu(T2, ZERO, T2));
        a.emit(add(T0, T0, T2));
        a.emit(srli(T2, reg, 24));
        a.emit(sltu(T2, ZERO, T2));
        a.emit(add(T0, T0, T2));
        a.emit(sub(S1, S1, T0));
        self.cost(1);
        self.worst += 3;
    }

    // -- instructions ------------------------------------------------------

    fn instruction(&mut self, insn: Insn, live: u8) {
        self.asm.section = Section::Hot;
        // A cached N/Z register is good only right after its instruction.
        let cached = self.nz_reg.take();
        self.nz_in = if self.checked { None } else { cached };
        let size = self.size();
        let fetch = insn.pc.wrapping_add(2 * size);
        let fetch_seq = bus_cycles(&self.timing, fetch, self.prev_seq, !self.thumb);
        self.insn_pending = self.pending;
        self.cost(fetch_seq);
        let needed = insn.writes & live;
        if self.thumb {
            self.thumb_instruction(insn, needed, live);
            if !insn.ends {
                self.prev_seq = insn.seq_after;
                if self.checked {
                    self.check(insn.pc.wrapping_add(size), insn.seq_after);
                }
            }
            return;
        }
        if insn.cond == 14 {
            self.arm_instruction(insn, insn.writes & live, live);
            if !insn.ends {
                self.prev_seq = insn.seq_after;
                if self.checked {
                    self.check(insn.pc.wrapping_add(size), insn.seq_after);
                }
            }
            return;
        }
        // Conditional: the failed path skips execution and the next fetch
        // is nonsequential.
        let next = insn.pc.wrapping_add(size);
        let next_fetch = next.wrapping_add(2 * size);
        let pass_fetch = bus_cycles(&self.timing, next_fetch, insn.seq_after, true);
        let fail_fetch = bus_cycles(&self.timing, next_fetch, false, true);
        let delta = fail_fetch.saturating_sub(pass_fetch);
        self.worst += delta;
        let fail = self.asm.label();
        self.branch_unless(insn.cond, fail);
        self.nz_in = None;
        let p0 = self.pending;
        // Flags written under a condition are computed when live after it.
        let arm_needed = self.arm_writes(&insn) & live;
        self.arm_instruction(insn, arm_needed, live);
        if insn.ends {
            // Failed: continue at the next instruction.
            self.asm.section = Section::Hot;
            self.asm.bind(fail);
            self.pending = p0;
            if delta == 0 {
                self.link(next);
            } else {
                self.exit_now(next, Exit::Interp, false);
            }
            return;
        }
        let p1 = self.pending;
        if self.checked {
            self.check(next, insn.seq_after);
            let join = self.asm.label();
            self.asm.jump(join);
            self.asm.bind(fail);
            self.sub_cycles(p0);
            let exit = self.cold_exit(0, next, Exit::Budget, false);
            self.asm.branch(Cond::Ge, ZERO, S1, exit);
            self.sub_cycles(delta);
            self.asm.bind(join);
            self.pending = 0;
            self.nz_reg = None;
        } else {
            let compensation = p1 as i32 - p0 as i32 - delta as i32;
            if compensation == 0 {
                self.asm.bind(fail);
            } else {
                let join = self.asm.label();
                self.asm.jump(join);
                self.asm.bind(fail);
                self.asm.addi_any(S1, S1, compensation, T0);
                self.asm.bind(join);
            }
            // Flags set under a condition differ between the two paths.
            self.nz_reg = None;
        }
        self.prev_seq = insn.seq_after;
    }

    /// Flags an executed ARM instruction writes (also when conditional).
    fn arm_writes(&self, insn: &Insn) -> u8 {
        let unconditional = Insn { op: insn.op & 0x0fff_ffff | 0xe000_0000, ..*insn };
        arm_insn(insn.pc, unconditional.op).map_or(0, |i| i.writes)
    }

    fn thumb_instruction(&mut self, insn: Insn, needed: u8, _live: u8) {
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
    fn shift_imm(&mut self, kind: u32, amount: u32, src: Reg, dst: Reg, needed: u8) {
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
    fn shift_reg(&mut self, kind: u32, val: Reg, amount: Reg, carry: bool) {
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

    fn arm_instruction(&mut self, insn: Insn, needed: u8, _live: u8) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arm_classes_match_interpreter_decode() {
        assert_eq!(arm_class(0xe12f_ff1e), ArmClass::Bx);
        assert_eq!(arm_class(0xe000_0291), ArmClass::Mul);
        assert_eq!(arm_class(0xe082_1394), ArmClass::MulLong);
        assert_eq!(arm_class(0xe1d0_00b0), ArmClass::HalfImm);
        assert_eq!(arm_class(0xe190_00b1), ArmClass::HalfReg);
        assert_eq!(arm_class(0xe10f_0000), ArmClass::Mrs);
        assert_eq!(arm_class(0xe129_f000), ArmClass::Msr);
        assert_eq!(arm_class(0xe3a0_0001), ArmClass::DataProc);
        assert_eq!(arm_class(0xe590_0000), ArmClass::Single);
        assert_eq!(arm_class(0xe8bd_4000), ArmClass::Block);
        assert_eq!(arm_class(0xeaff_fffe), ArmClass::Branch);
        assert_eq!(arm_class(0xef00_0000), ArmClass::Swi);
    }
}
