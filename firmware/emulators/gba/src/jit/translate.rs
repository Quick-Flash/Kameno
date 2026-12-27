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

mod memory;
mod thumb;
mod arm;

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
