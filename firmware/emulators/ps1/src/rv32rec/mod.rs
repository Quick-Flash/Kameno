// Copyright (C) 2026 Midworld Kim
// SPDX-License-Identifier: GPL-3.0-or-later

//! RV32 dynamic recompiler dispatcher, block cache, and lifecycle.
//!
//! Replaces `rv32rec/rv32rec.c` with matching C ABI symbols (`psxRec`,
//! `ndrc_g`, `ndrc_freeze`, `rv32rec_code_usage`).

#![cfg_attr(not(target_os = "none"), allow(dead_code))]

#[cfg(target_os = "none")]
pub(crate) mod ahead;
#[cfg(target_os = "none")]
mod cache;
#[cfg(target_os = "none")]
mod ff;
#[cfg(target_os = "none")]
mod runtime;

#[cfg(target_os = "none")]
use core::ffi::{c_char, c_int, c_long, c_void};
#[cfg(target_os = "none")]
use core::mem::size_of;
use core::ptr;

#[cfg(target_os = "none")]
use crate::counters::rcnts;
#[cfg(target_os = "none")]
use crate::gte::gte_cycletab;
#[cfg(target_os = "none")]
use crate::gte_divider::gte_divider_tab;
#[cfg(target_os = "none")]
use crate::regs::{CP0_SR, PSXINT_COUNT, PsxRegisters, R3000Acpu, psxRegs};
#[cfg(target_os = "none")]
use crate::rv32_gte::{rv32rec_gte_known, rv32rec_gte_self, rv32rec_gte_task, rv32rec_gte_unr};

#[cfg(target_os = "none")]
use self::cache::{flush_all, invalidate_page, page_write};
#[cfg(target_os = "none")]
use self::ff::ff_run;
#[cfg(target_os = "none")]
use self::runtime::{
    budget, cop2_cfc2, cop2_ctc2, cop2_lwc2, cop2_mfc2, cop2_mtc2, cop2_swc2, enter,
    gte_handler_addr, gte_handler_nf_addr, irq_check, load_lb, load_lbu, load_lh, load_lhu,
    load_lw, raise_ov, rec_execute, rec_execute_block, rec_execute_blocks, rec_slow_build,
    run_request, store_sb, store_sh, store_sw, store_swl, store_swr, units_in,
};

pub(super) const PSXM_SHIFT: u32 = 19;
pub(super) const RAM_WORDS: usize = 0x20_0000 / 4;
pub(super) const PAGE_WORDS: u32 = 1024;
pub(super) const SPILL_WORDS: u32 = 2;
pub(super) const SPILL_MAX: u32 = 8;
pub(super) const PAGES: usize = RAM_WORDS / PAGE_WORDS as usize;
pub(super) const DGROUP_WORDS: usize = 64;
pub(super) const DGROUPS: usize = RAM_WORDS / DGROUP_WORDS;

const RV32REC_CODE_KB: usize = 5632;
const CODE_SIZE: usize = RV32REC_CODE_KB * 1024;
pub(super) const LINKS: usize = if RV32REC_CODE_KB * 7 / 2 > 16384 {
    RV32REC_CODE_KB * 7 / 2
} else {
    16384
};
pub(super) const NO_LINK: u16 = 0xffff;
pub(super) const LINK_DETACHED: u16 = 0xfffe;
pub(super) const NO_OUT: u16 = 0xffff;
pub(super) const TCHAINS: usize = 16384;
pub(super) const LINK_LOST: usize = 64;
pub(super) const STEPS: usize = 256;
pub(super) const RV32REC_REGION_KB: usize = 1024;
pub(super) const REGIONS_MAX: usize = 64;
pub(super) const BLOCK_ALIGN: usize = 128;
pub(super) const BUILD_RESERVE: usize = 16 * 1024;
const SCRATCH_SLOTS: usize = 8;
pub(super) const RV32_NOP_WORD: u32 = 0x0000_0013;

pub(super) const SP_FREE: u8 = 0;
pub(super) const SP_BLOCK: u8 = 1;
pub(super) const SP_STEP: u8 = 2;
pub(super) const SP_CHILD: u8 = 3;
pub(super) const SP_DEAD: u8 = 4;
pub(super) const SP_DORMANT: u8 = 5;

const RV32REC_SPAN_BYTES: usize = 512;
const SPANS_MAX: usize = 0xffff;
pub(super) const GRAN_SHIFT: u32 = 8;
pub(super) const BINS: usize = 16;
/// What blocks translated ahead leave free of each region. A block's slow loads and stores are only
/// built when it runs, and in its region: without room there, again each time. Driver went from 59
/// to 20 fps. They take about 5 % of the blocks' size.
pub(super) const CURSOR_MIN: u32 = 96 * 1024;
pub(super) const RV32REC_INSN_ROOM: usize = 384;
pub(super) const HOLE_SLACK: usize = 3 * RV32REC_INSN_ROOM + BLOCK_ALIGN;
pub(super) const HINTS: usize = 4096;
pub(super) const RV32REC_DATA_REGIONS: u32 = 10;
pub(super) const SAVED_PC: u32 = 1;
pub(super) const RV32REC_PRESSURE_COMPILES: u32 = 4096;
pub(super) const RV32REC_PRESSURE_RETIRES: u32 = 1;
pub(super) const RV32REC_LINK_TRIM: usize = 100;
pub(super) const RV32REC_VICTIM_LIVE: u32 = 2;
pub(super) const RV32REC_BLOCK_INSNS: u32 = 128;
pub(super) const RV32REC_MAX_EXITS: usize = RV32REC_BLOCK_INSNS as usize + 1;
pub(super) const LINK_ROOM: usize = if RV32REC_MAX_EXITS > LINKS / 8 {
    RV32REC_MAX_EXITS
} else {
    LINKS / 8
};

pub(super) const SIZE_WORD: usize = 4;
pub(super) const BLOCK_FIRST: usize = 4;
pub(super) const STEP_BIT: u32 = 1;
pub(super) const RV32REC_CHECK: usize = 12;
pub(super) const RV32REC_BODY: usize = 16;
pub(super) const RV32REC_SLOT: usize = 8;
pub(super) const RV32REC_SLOTS: usize = 64;
/// Where the registers kept for a resume are, from `psxRegs` (`jit_stack.S`).
pub(super) const RV32REC_RESUME_AT: usize = 896;
pub(super) const RV32REC_KNOWN_BOARD: usize = 880;
pub(super) const RV32REC_GTE_UNR: u32 = 0x0200_0080;
pub(super) const RV32REC_GTE_Q: u32 = 0x10;
pub(super) const RV32REC_SLOW_MAX: usize = 256;
pub(super) const RV32REC_RESUME_WORDS: usize = 10;
pub(super) const RV32REC_BUDGET_CYCLES: i32 = 0x7fff;
pub(super) const RV32REC_STEP32: u32 = 1u32 << 22;
pub(super) const RV32REC_TICK_QMIN: u32 = 8;
pub(super) const RV32REC_TICK_STMAX: u32 = 255;

pub(super) const RV32REC_PAGE_CODE: u8 = 1;
pub(super) const RV32REC_PAGE_NOWRITE: u8 = 2;

pub(super) const RV32REC_T1_NO: usize = 256;
pub(super) const RV32REC_T1_EMPTY: u32 = 1;
pub(super) const RV32REC_T1_ALL: u32 = 1;
pub(super) const T1_COUNT_N: usize = 256;
pub(super) const T1_FAIL_MAX: u32 = 4;
pub(super) const T1_SIG_N: usize = 4096;
/// In a second, or in `T1_WINDOW` translations. A block fails 4 times at most.
pub(super) const T1_FLUSH_FAILS: u32 = 256;
pub(super) const T1_WINDOW: u32 = 1024;

pub(super) const RV32REC_JRC_SLOT: usize = 12;
const RV32REC_JRC_WAYS: u8 = 1;
const RV32REC_JRC_ANY: u8 = 1;

pub(super) const RV32REC_FF_MAX: usize = 32;
const RV32REC_FF_EXITS: usize = 4;
pub(super) const RV32REC_FF_REG: u8 = 1;
pub(super) const RV32REC_FF_WORD: u8 = 2;

pub(super) const RV32REC_X_DUE: i32 = 1;
pub(super) const RV32REC_X_JUMP: i32 = 3;
pub(super) const RV32REC_X_JUMPL: i32 = 4;
pub(super) const RV32REC_X_OV: i32 = 6;
pub(super) const RV32REC_X_OVBD: i32 = 7;
pub(super) const RV32REC_X_EXEC: i32 = 8;
pub(super) const RV32REC_X_HLE: i32 = 9;
pub(super) const RV32REC_X_SYSCALL: i32 = 10;
pub(super) const RV32REC_X_COP0: i32 = 14;
pub(super) const RV32REC_X_GUARD: i32 = 16;

pub(super) const R3000E_SYSCALL: u32 = 8;
pub(super) const R3000E_OV: u32 = 12;
pub(super) const R3000A_BRANCH_NONE_OR_EXCEPTION: u8 = 0;
pub(super) const R3000A_BRANCH_HLE_RETURN: u8 = 1;
pub(super) const R3000A_BRANCH_TAKEN: u8 = 3;
pub(super) const EXEC_CALLER_HLE: i32 = 1;

const R3000ACPU_NOTIFY_CACHE_ISOLATED: i32 = 0;
const R3000ACPU_NOTIFY_CACHE_UNISOLATED: i32 = 1;
const R3000ACPU_NOTIFY_BEFORE_SAVE: i32 = 2;
const R3000ACPU_NOTIFY_AFTER_LOAD: i32 = 3;
const R3000ACPU_NOTIFY_AFTER_LOAD_STATE: i32 = 4;

pub(super) const CP0_TARGET: usize = 6;
pub(super) const CP0_DCIC: usize = 7;

pub(super) const HLEOP_EXCEPTION: u32 = 6;
const HLEOP_EXC0_2_2: u32 = 12;
pub(super) const HLEOP_COUNT: usize = 27;

pub(super) const VEC_HANDLER: u32 = 0xc80;
pub(super) const VEC_HLE: u32 = 0xd30;
pub(super) const VEC_INSNS: u32 = 4 + (VEC_HLE - VEC_HANDLER) / 4;

#[cfg(target_os = "none")]
const SEEK_CUR: c_int = 1;

#[inline(always)]
pub(super) const fn rv32rec_t1_base(r: u32) -> u32 {
    2u32 | (r << 2)
}

#[inline(always)]
pub(super) fn rv32rec_t1_slot(block: u32, at: u32) -> usize {
    ((((block >> 2).wrapping_mul(0x9e37_79b1) >> 24) ^ (at >> 2)) as usize) & (RV32REC_T1_NO - 1)
}

#[inline(always)]
pub(super) fn t1_count_slot(pc: u32) -> usize {
    ((pc >> 2).wrapping_mul(0x9e37_79b1) >> 24) as usize
}

#[inline(always)]
pub(super) fn t1_sig_slot(pc: u32) -> usize {
    ((pc >> 2).wrapping_mul(0x9e37_79b1) >> 20) as usize
}

pub(super) const fn vec_code() -> [u32; 4] {
    [0x3c1a_0000, 0x275a_0000 + VEC_HANDLER, 0x0340_0008, 0]
}

pub(super) const fn handler_code() -> [u32; ((VEC_HLE - VEC_HANDLER) / 4 + 1) as usize] {
    let mut h = [0u32; ((VEC_HLE - VEC_HANDLER) / 4 + 1) as usize];
    h[0x10 / 4] = 0x8c1a_0108;
    h[0x18 / 4] = 0x8f5a_0000;
    h[0x20 / 4] = 0x275a_0008;
    h[0x24 / 4] = 0xaf5f_007c;
    h[0x28 / 4] = 0xaf41_0004;
    h[0x2c / 4] = 0xaf42_0008;
    h[0x30 / 4] = 0xaf43_000c;
    h[0x60 / 4] = 0x4003_7000;
    h[0x64 / 4] = 0x4002_6800;
    h[0x6c / 4] = 0xaf43_0080;
    h[0xb0 / 4] = (0x3bu32 << 26) | HLEOP_EXCEPTION;
    h
}

/// Returns the RAM word index for a cached or uncached RAM address, including mirrors.
#[inline]
pub(crate) fn ram_word(addr: u32) -> Option<u32> {
    match addr >> 29 {
        0 | 4 | 5 => {}
        _ => return None,
    }
    let masked = addr & 0x1fff_ffff;
    if masked >= 0x80_0000 {
        return None;
    }
    Some((masked & 0x1f_ffff) >> 2)
}

/// Returns the RAM byte offset when `size` bytes at `addr` are word-aligned RAM
/// without a mirror wrap.
#[inline]
pub(crate) fn ram_range(addr: u32, size: u32) -> Option<u32> {
    if (addr & 3) != 0 {
        return None;
    }
    let first = ram_word(addr)?;
    let last = ram_word(addr.wrapping_add(size).wrapping_sub(4))?;
    if last != first + (size - 4) / 4 {
        return None;
    }
    Some(first * 4)
}

#[inline]
pub(crate) fn overlap(a: u32, asize: u32, b: u32, bsize: u32) -> bool {
    a < b.wrapping_add(bsize) && b < a.wrapping_add(asize)
}

#[cfg(target_os = "none")]
#[inline(always)]
pub(super) unsafe fn psxm(regs: &PsxRegisters, mem: u32, write: bool) -> Option<*mut u8> {
    let lut = if write {
        regs.ptrs.mem_wlut
    } else {
        regs.ptrs.mem_rlut
    };
    let ptr = unsafe { *lut.add((mem >> PSXM_SHIFT) as usize) };
    if ptr != !0usize {
        Some(ptr.wrapping_add(mem as usize) as *mut u8)
    } else {
        None
    }
}

#[cfg(target_os = "none")]
pub(super) type Rv32RecEnter =
    unsafe extern "C" fn(*mut PsxRegisters, *mut c_void, i32, u32, u32, u32) -> u64;

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Rv32RecTick {
    pub on: u8,
    pub q: u8,
    pub sh: u8,
    pub st: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Rv32RecFault {
    pub target: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Rv32RecCb {
    pub budget: i32,
    pub left: i32,
    pub last: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Rv32RecT1No {
    pub block: u32,
    pub at: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Rv32RecJrc {
    pub pc: u32,
    pub way: [u16; 2],
    pub gate: u16,
    pub ways: u8,
    pub filled: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Rv32RecResident {
    pub vector: [u32; 4],
    pub handler_pc: u32,
    pub handler: [u32; 45],
    pub callback_op: u32,
    pub events: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Rv32RecExit {
    pub slot: u32,
    pub target: u32,
    pub check: u8,
    pub prepare: u16,
    pub branch: u16,
}

impl Rv32RecExit {
    pub(super) const fn zero() -> Self {
        Self {
            slot: 0,
            target: 0,
            check: 0,
            prepare: 0,
            branch: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Rv32RecFfExit {
    pub add: i32,
    pub reg: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Rv32RecFf {
    pub n: u8,
    pub counter: u8,
    pub reg: u8,
    pub nexit: u8,
    pub off: i16,
    pub site: u16,
    pub delta: i32,
    pub taken: u32,
    pub exit: [Rv32RecFfExit; RV32REC_FF_EXITS],
    pub code: [u32; 0],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Rv32RecEnv {
    pub dirty: usize,
    pub load: [usize; 5],
    pub store: [usize; 3],
    pub store_partial: [usize; 2],
    pub cop2: [usize; 4],
    pub cop2_mem: [usize; 2],
    pub page_code: usize,
    pub page_pair: usize,
    pub code_bits: usize,
    pub ram: usize,
    pub budget: usize,
    pub slots: usize,
    pub c_call: usize,
    pub c_call0: usize,
    pub cb: usize,
    pub fault: usize,
    pub pend: usize,
    pub blocks: usize,
    pub hw: usize,
    pub gpr: usize,
    pub peek_ram: usize,
    pub peek_spad: usize,
    pub rcnts: usize,
    pub resident: usize,
    pub ff: usize,
    pub spad_load: [usize; 5],
    pub spad_store: [usize; 3],
    pub io_read: [usize; 5],
    pub stall: usize,
    pub stall_cmd: usize,
    pub stall_at: [usize; 2],
    pub stall_cmd_at: [usize; 2],
    pub stall_add: usize,
    pub exit_tail: [usize; 2],
    pub jlook: usize,
    pub busy_set: usize,
    pub guard_fail: usize,
    pub img_find: usize,
    pub nclip: usize,
    pub gte_nclip: u8,
    pub rtps: usize,
    pub gte_rtps: u8,
    pub dpcs: [usize; 2],
    pub gpf: [usize; 2],
    pub dcpl: [usize; 2],
    pub mvmva: [usize; 16],
    pub rtpt: [usize; 2],
    pub gte_divtab: usize,
    pub shared: u32,
    pub shared_size: u32,
    pub copy: u32,
    pub code_host: usize,
    pub code_seen: u32,
    pub bios_check: u32,
    pub precise: u8,
    pub stalls: u8,
    pub cu2: u8,
    pub hle: u8,
    pub rvc: u8,
    pub step1: u8,
    pub step: u32,
    pub tick: u8,
    pub tick_q: u8,
    pub tick_st: u32,
    pub tick_live: usize,
    pub gte_handler: Option<unsafe extern "C" fn(u32) -> u32>,
    pub gte_handler_nf: Option<unsafe extern "C" fn(u32) -> u32>,
    pub gte_cycles: *const u8,
    pub lazy: u8,
    pub slow_build: u32,
    pub slow_build_fn: usize,
    pub t1: u8,
    pub t1_fail: usize,
    pub t1_no: usize,
    pub img: u8,
    pub jrc_ways: u8,
    pub jrc_any: u8,
    pub jrc_site: usize,
}

impl Rv32RecEnv {
    const fn zero() -> Self {
        Self {
            dirty: 0,
            load: [0; 5],
            store: [0; 3],
            store_partial: [0; 2],
            cop2: [0; 4],
            cop2_mem: [0; 2],
            page_code: 0,
            page_pair: 0,
            code_bits: 0,
            ram: 0,
            budget: 0,
            slots: 0,
            c_call: 0,
            c_call0: 0,
            cb: 0,
            fault: 0,
            pend: 0,
            blocks: 0,
            hw: 0,
            gpr: 0,
            peek_ram: 0,
            peek_spad: 0,
            rcnts: 0,
            resident: 0,
            ff: 0,
            spad_load: [0; 5],
            spad_store: [0; 3],
            io_read: [0; 5],
            stall: 0,
            stall_cmd: 0,
            stall_at: [0; 2],
            stall_cmd_at: [0; 2],
            stall_add: 0,
            exit_tail: [0; 2],
            jlook: 0,
            busy_set: 0,
            guard_fail: 0,
            img_find: 0,
            nclip: 0,
            gte_nclip: 0,
            rtps: 0,
            gte_rtps: 0,
            dpcs: [0; 2],
            gpf: [0; 2],
            dcpl: [0; 2],
            mvmva: [0; 16],
            rtpt: [0; 2],
            gte_divtab: 0,
            shared: 0,
            shared_size: 0,
            copy: 0,
            code_host: 0,
            code_seen: 0,
            bios_check: 0,
            precise: 0,
            stalls: 0,
            cu2: 0,
            hle: 0,
            rvc: 0,
            step1: 0,
            step: 0,
            tick: 0,
            tick_q: 0,
            tick_st: 0,
            tick_live: 0,
            gte_handler: None,
            gte_handler_nf: None,
            gte_cycles: ptr::null(),
            lazy: 0,
            slow_build: 0,
            slow_build_fn: 0,
            t1: 0,
            t1_fail: 0,
            t1_no: 0,
            img: 0,
            jrc_ways: 0,
            jrc_any: 0,
            jrc_site: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Link {
    pub slot: *mut u8,
    pub target: u32,
    pub next: u16,
    pub prev: u16,
    pub tnext: u16,
    pub tprev: u16,
    pub owner: u16,
    pub generation: u16,
    pub out_next: u16,
    pub check: u8,
    pub linked: u8,
    pub prepare: u16,
    pub branch: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Span {
    pub start: u32,
    pub size: u32,
    pub pc: u32,
    pub prev: u16,
    pub next: u16,
    pub bprev: u16,
    pub bnext: u16,
    pub child: u16,
    pub out: u16,
    pub generation: u16,
    pub kind: u8,
    pub region: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Hint {
    pub pc: u32,
    pub size: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Step {
    pub pc: u32,
    pub body: *mut u8,
    pub valid: u8,
    pub recent: u8,
}

impl Step {
    pub(super) const fn zero() -> Self {
        Self {
            pc: 0,
            body: ptr::null_mut(),
            valid: 0,
            recent: 0,
        }
    }
}

#[cfg(target_os = "none")]
#[repr(C)]
pub(super) struct RecState {
    pub code: *mut u8,
    pub code_start: *mut u8,
    pub code_ptr: *mut u8,
    pub code_end: *mut u8,
    pub code_addr: u32,
    pub enter: Option<Rv32RecEnter>,
    pub enter_cb: Option<Rv32RecEnter>,
    pub cb_entry: usize,
    pub blocks: *mut u32,
    pub code_bits: *mut u32,
    pub page_code: [u8; PAGES],
    pub page_pair: [u8; PAGES],
    pub spill: [u8; PAGES],
    pub links: *mut Link,
    pub link_head: [u16; PAGES],
    pub link_free: u32,
    pub link_used: u32,
    pub link_n: u32,
    pub spans: *mut Span,
    pub gran: *mut u16,
    pub hints: *mut Hint,
    pub span_count: u32,
    pub span_free_n: u32,
    pub span_free: u16,
    pub cursor: u16,
    pub dead_head: u16,
    pub dead_tail: u16,
    pub bins: *mut [u16; BINS],
    pub region_first: *mut u16,
    pub region_age: *mut u32,
    pub age: u32,
    pub used: u32,
    pub hole_fits: u32,
    pub hole_shorts: u32,
    pub cursor_moves: u32,
    pub retires: u32,
    pub child_holes: u32,
    pub span_short: u32,
    pub dormant: *mut u16,
    pub inv_seen: *mut u8,
    pub t1_sigs: *mut u32,
    pub dormant_bytes: u32,
    pub revivals: u32,
    pub revive_misses: u32,
    pub saved_total: u32,
    pub link_full_n: u32,
    pub link_short: u8,
    pub link_lost_over: u8,
    pub link_lost_n: u16,
    pub link_recovers: u32,
    pub link_retires: u32,
    pub saved_bytes: u32,
    pub trim_retires: u32,
    pub data_region: u32,
    pub saved_full: u32,
    pub revive_links: u32,
    pub dormant_page: u32,
    pub pressure_until: u32,
    pub retire_at: u32,
    pub env: Rv32RecEnv,
    pub enabled: i32,
    pub failed: i32,
    pub full_flushes: u32,
    pub recycles: u32,
    pub region_size: u32,
    pub region_step: u32,
    pub regions: u32,
    pub region: u32,
    pub build_ptr: *mut u8,
    pub scratch: *mut u8,
    pub scratch_slots: u32,
    pub builds: u32,
    pub build_bytes: u32,
    pub build_fallbacks: u32,
    pub build_retries: u32,
    pub copy_size: u32,
    pub compiles: u32,
    pub block_count: u32,
    pub guest_words: u32,
    pub covered_words: u32,
    pub steps: [Step; STEPS],
}

#[cfg(target_os = "none")]
impl RecState {
    const fn zero() -> Self {
        Self {
            code: ptr::null_mut(),
            code_start: ptr::null_mut(),
            code_ptr: ptr::null_mut(),
            code_end: ptr::null_mut(),
            code_addr: 0,
            enter: None,
            enter_cb: None,
            cb_entry: 0,
            blocks: ptr::null_mut(),
            code_bits: ptr::null_mut(),
            page_code: [0; PAGES],
            page_pair: [0; PAGES],
            spill: [0; PAGES],
            links: ptr::null_mut(),
            link_head: [0; PAGES],
            link_free: 0,
            link_used: 0,
            link_n: 0,
            spans: ptr::null_mut(),
            gran: ptr::null_mut(),
            hints: ptr::null_mut(),
            span_count: 0,
            span_free_n: 0,
            span_free: 0,
            cursor: 0,
            dead_head: 0,
            dead_tail: 0,
            bins: ptr::null_mut(),
            region_first: ptr::null_mut(),
            region_age: ptr::null_mut(),
            age: 0,
            used: 0,
            hole_fits: 0,
            hole_shorts: 0,
            cursor_moves: 0,
            retires: 0,
            child_holes: 0,
            span_short: 0,
            dormant: ptr::null_mut(),
            inv_seen: ptr::null_mut(),
            t1_sigs: ptr::null_mut(),
            dormant_bytes: 0,
            revivals: 0,
            revive_misses: 0,
            saved_total: 0,
            link_full_n: 0,
            link_short: 0,
            link_lost_over: 0,
            link_lost_n: 0,
            link_recovers: 0,
            link_retires: 0,
            saved_bytes: 0,
            trim_retires: 0,
            data_region: 0,
            saved_full: 0,
            revive_links: 0,
            dormant_page: 0,
            pressure_until: 0,
            retire_at: 0,
            env: Rv32RecEnv::zero(),
            enabled: 0,
            failed: 0,
            full_flushes: 0,
            recycles: 0,
            region_size: 0,
            region_step: 0,
            regions: 0,
            region: 0,
            build_ptr: ptr::null_mut(),
            scratch: ptr::null_mut(),
            scratch_slots: 0,
            builds: 0,
            build_bytes: 0,
            build_fallbacks: 0,
            build_retries: 0,
            copy_size: 0,
            compiles: 0,
            block_count: 0,
            guest_words: 0,
            covered_words: 0,
            steps: [Step::zero(); STEPS],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct T1Count {
    pub block: u32,
    pub n: u32,
}

#[derive(Clone, Copy)]
pub(super) struct ResumeState {
    pub valid: i32,
    pub token: u32,
    pub pc: u32,
    pub cycle: u32,
    pub sub: u32,
    pub step: u32,
    pub gte: u32,
    pub md: u32,
    pub epoch: u32,
}

#[cfg(target_os = "none")]
#[unsafe(link_section = ".bss.psram")]
pub(super) static mut REC: RecState = RecState::zero();
pub(super) static mut REC_TICK: Rv32RecTick = Rv32RecTick {
    on: 0,
    q: 0,
    sh: 0,
    st: 1,
};
pub(super) static mut REC_DIRTY: u8 = 0;
pub(super) static mut REC_DEPTH: i32 = 0;
pub(super) static mut REC_CALLBACK: i32 = 0;
pub(super) static mut REC_EPOCH: u32 = 0;
pub(super) static mut REC_BUDGET: i32 = 0;
pub(super) static mut REC_MOVED: u32 = 0;
pub(super) static mut REC_CB: Rv32RecCb = Rv32RecCb {
    budget: 0,
    left: 0,
    last: 0,
};
pub(super) static mut REC_JRC: u32 = 0;
pub(super) static mut REC_FAULT: Rv32RecFault = Rv32RecFault { target: 0 };
pub(super) static mut REC_PEND: [u32; 2] = [0; 2];
pub(super) static mut REC_T1_FAIL: [u32; 2] = [0; 2];
#[cfg_attr(target_os = "none", unsafe(link_section = ".bss.psram"))]
pub(super) static mut REC_T1_NO: [Rv32RecT1No; RV32REC_T1_NO] = [Rv32RecT1No { block: 0, at: 0 }; RV32REC_T1_NO];
#[cfg_attr(target_os = "none", unsafe(link_section = ".bss.psram"))]
pub(super) static mut REC_T1_COUNT: [T1Count; T1_COUNT_N] = [T1Count { block: 0, n: 0 }; T1_COUNT_N];
pub(super) static mut REC_T1_FLUSH_FAILS: u32 = 0;
pub(super) static mut REC_T1_WINDOW: u32 = 0;
pub(super) static mut REC_T1_OFF: u8 = 0;
pub(super) static mut REC_T1_DROP: u32 = 0;
pub(super) static mut REC_T1_REDO: u32 = 0;
pub(super) static mut REC_T1_DROPPING: u8 = 0;
pub(super) static mut REC_T1_REDOING: u8 = 0;
pub(super) static mut RESUME: ResumeState = ResumeState {
    valid: 0,
    token: 0,
    pc: 0,
    cycle: 0,
    sub: 0,
    step: 0,
    gte: 0,
    md: 0,
    epoch: 0,
};
pub(super) static mut REC_RESUMES: u64 = 0;
pub(super) static mut RESUME_EPOCH0: u32 = 0;

#[unsafe(no_mangle)]
pub static mut rv32rec_t1_on: i32 = 1;
#[unsafe(no_mangle)]
pub static mut rv32rec_t1_fails: u32 = 0;
#[unsafe(no_mangle)]
pub static mut rv32rec_t1_rewords: u32 = 0;
#[unsafe(no_mangle)]
pub static mut rv32rec_t1_pair_fails: u32 = 0;

#[inline(always)]
pub(super) unsafe fn tick_on() -> bool {
    unsafe { REC_TICK.on != 0 }
}

#[cfg(target_os = "none")]
#[repr(C)]
struct NdrcThread {
    handle: *mut c_void,
    lock: *mut c_void,
    cond: *mut c_void,
    dirty_start: *mut c_void,
    dirty_end: *mut c_void,
    busy_addr: u32,
    exit: c_int,
}

#[cfg(target_os = "none")]
#[repr(C)]
pub struct NdrcGlobals {
    hacks: c_int,
    hacks_pergame: c_int,
    hacks_old: c_int,
    did_compile: c_int,
    cycle_multiplier_old: c_int,
    thread: NdrcThread,
}

#[cfg(target_os = "none")]
#[unsafe(no_mangle)]
pub static mut ndrc_g: NdrcGlobals = NdrcGlobals {
    hacks: 0,
    hacks_pergame: 0,
    hacks_old: 0,
    did_compile: 0,
    cycle_multiplier_old: 0,
    thread: NdrcThread {
        handle: ptr::null_mut(),
        lock: ptr::null_mut(),
        cond: ptr::null_mut(),
        dirty_start: ptr::null_mut(),
        dirty_end: ptr::null_mut(),
        busy_addr: 0,
        exit: 0,
    },
};

#[cfg(target_os = "none")]
#[repr(C)]
struct PcsxSaveFuncs {
    open: Option<unsafe extern "C" fn(*const c_char, *const c_char) -> *mut c_void>,
    read: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32) -> c_int>,
    write: Option<unsafe extern "C" fn(*mut c_void, *const c_void, u32) -> c_int>,
    seek: Option<unsafe extern "C" fn(*mut c_void, c_long, c_int) -> c_long>,
    close: Option<unsafe extern "C" fn(*mut c_void)>,
}

#[cfg(target_os = "none")]
unsafe extern "C" {
    static SaveFuncs: PcsxSaveFuncs;
    pub(super) static mut psxInt: R3000Acpu;

    fn malloc(size: usize) -> *mut c_void;
    fn calloc(nmemb: usize, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);

    pub(super) fn execI(regs: *mut PsxRegisters);
    pub(super) fn execIOne(regs: *mut PsxRegisters);
    pub(super) fn execIHle(regs: *mut PsxRegisters, code: u32) -> i32;

    pub(super) fn kameno_config_hle() -> i32;
    pub(super) fn kameno_config_precise_exceptions() -> i32;
    pub(super) fn kameno_config_disable_stalls() -> i32;
    pub(super) fn kameno_cycles() -> u32;
    pub(super) fn kameno_jit_end(start: u32);

    fn rv32rec_exec_alloc(size: usize) -> *mut c_void;
    fn rv32rec_exec_free(code: *mut c_void);
    pub(super) fn rv32rec_exec_publish(code: *const u8, size: usize) -> c_int;

    pub(super) static mut rv32rec_room_short: u8;
    pub(super) static mut rv32rec_resume_body: usize;
    pub(super) static mut rv32rec_ff_page: *const u32;
    pub(super) static mut rv32rec_ff_page_pc: u32;
    pub(super) static mut rv32rec_ff_lo: u32;
    pub(super) static mut rv32rec_ff_hi: u32;

    fn rv32rec_stub(out: *mut c_void, env: *const Rv32RecEnv, cb_entry: *mut usize) -> usize;
    fn rv32rec_resident(
        out: *mut c_void,
        room: usize,
        env: *const Rv32RecEnv,
        r: *const Rv32RecResident,
    ) -> usize;
    pub(super) fn rv32rec_shared(
        out: *mut c_void,
        addr: u32,
        room: usize,
        env: *mut Rv32RecEnv,
    ) -> usize;
    pub(super) fn rv32rec_translate(
        out: *mut c_void,
        room: usize,
        env: *const Rv32RecEnv,
        pc: u32,
        src: *const u32,
        count: u32,
        words: *mut u32,
        covered: *mut u32,
        exits: *mut Rv32RecExit,
        nexits: *mut u32,
        first: *mut i32,
    ) -> usize;
    pub(super) fn rv32rec_translate_step_links(
        out: *mut c_void,
        room: usize,
        env: *const Rv32RecEnv,
        pc: u32,
        src: *const u32,
        count: u32,
        words: *mut u32,
        covered: *mut u32,
        exits: *mut Rv32RecExit,
        nexits: *mut u32,
    ) -> usize;
    pub(super) fn rv32rec_slow_build(
        out: *mut c_void,
        room: usize,
        env: *const Rv32RecEnv,
        stub: *const c_void,
    ) -> usize;
    pub(super) fn rv32rec_slow_site(
        stub: *const c_void,
        pc: *mut u32,
        pending: *mut u32,
        dload: *mut u32,
        dword: *mut u32,
    );
    pub(super) fn rv32rec_slow_spill(stub: *const c_void, frame: *const u32, gpr: *mut u32);
    pub(super) fn rv32rec_ff_off(d: *mut Rv32RecFf) -> *mut c_void;
}

#[cfg(target_os = "none")]
#[inline(always)]
pub(super) unsafe fn rv32rec_gte_forget() {
    unsafe { rv32rec_gte_known = 0 };
}

#[cfg(target_os = "none")]
#[inline(always)]
pub(super) unsafe fn rv32rec_gte_q_forget() {
    unsafe { rv32rec_gte_known &= !RV32REC_GTE_Q };
}

#[cfg(target_os = "none")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ndrc_freeze(f: *mut c_void, mode: c_int) {
    if mode != 0 {
        return;
    }
    let Some(read) = (unsafe { SaveFuncs.read }) else {
        return;
    };
    let Some(seek) = (unsafe { SaveFuncs.seek }) else {
        return;
    };
    let mut header = [0u8; 8];
    let bytes = unsafe { read(f, header.as_mut_ptr().cast(), header.len() as u32) };
    if bytes != header.len() as c_int || &header != b"ariblks\0" {
        if bytes > 0 {
            unsafe { seek(f, -(bytes as c_long), SEEK_CUR) };
        }
        return;
    }
    let mut size: i32 = 0;
    if unsafe { read(f, (&raw mut size).cast(), size_of::<i32>() as u32) } == size_of::<i32>() as c_int
        && size > 0
    {
        unsafe { seek(f, size as c_long, SEEK_CUR) };
    }
}

#[cfg(target_os = "none")]
pub(super) unsafe fn code_regions() -> u32 {
    let rec = unsafe { &*(&raw const REC) };
    if rec.data_region != 0 {
        rec.regions - 1
    } else {
        rec.regions
    }
}

#[cfg(target_os = "none")]
pub(super) unsafe fn link_chains() -> *mut u16 {
    unsafe { REC.links.add(LINKS).cast::<u16>() }
}

#[cfg(target_os = "none")]
pub(super) unsafe fn link_chain_mut(pc: u32) -> *mut u16 {
    let idx = (((pc >> 2) ^ (pc >> 14)) as usize) & (TCHAINS - 1);
    unsafe { link_chains().add(idx) }
}

#[cfg(target_os = "none")]
pub(super) unsafe fn region_links() -> *mut u16 {
    unsafe { link_chains().add(TCHAINS) }
}

#[cfg(target_os = "none")]
pub(super) unsafe fn link_lost() -> *mut [u16; 2] {
    unsafe { region_links().add(REGIONS_MAX).cast::<[u16; 2]>() }
}

#[cfg(target_os = "none")]
const LINKS_ALLOC: usize = LINKS * size_of::<Link>()
    + TCHAINS * size_of::<u16>()
    + REGIONS_MAX * size_of::<u16>()
    + LINK_LOST * 2 * size_of::<u16>();

#[cfg(target_os = "none")]
pub(super) unsafe fn block_pc(body: *const u8) -> u32 {
    unsafe { *body.sub(RV32REC_BODY).cast::<u32>() }
}

#[cfg(target_os = "none")]
pub(super) unsafe fn block_first(body: *const u8) -> i32 {
    unsafe { *body.sub(RV32REC_BODY + BLOCK_FIRST).cast::<i32>() }
}

#[cfg(target_os = "none")]
pub(super) unsafe fn code_addr(p: *const u8) -> u32 {
    let rec = unsafe { &*(&raw const REC) };
    rec.code_addr
        .wrapping_add(unsafe { p.offset_from(rec.code) } as u32)
}

#[cfg(target_os = "none")]
pub(super) unsafe fn find_block(pc: u32) -> *mut u8 {
    let rec = unsafe { &*(&raw const REC) };
    if (pc & 3) != 0 {
        return ptr::null_mut();
    }
    let Some(word) = ram_word(pc) else {
        return ptr::null_mut();
    };
    let blk = unsafe { *rec.blocks.add(word as usize) };
    if blk == 0 {
        return ptr::null_mut();
    }
    let body = unsafe { rec.code.add(blk.wrapping_sub(rec.code_addr) as usize) };
    if unsafe { block_pc(body) } == pc {
        body
    } else {
        ptr::null_mut()
    }
}

#[cfg(target_os = "none")]
unsafe fn tables_free() {
    let rec = unsafe { &mut *(&raw mut REC) };
    unsafe {
        free(rec.blocks.cast());
        free(rec.code_bits.cast());
        free(rec.links.cast());
        free(rec.spans.cast());
        free(rec.gran.cast());
        free(rec.hints.cast());
    }
    rec.blocks = ptr::null_mut();
    rec.code_bits = ptr::null_mut();
    rec.links = ptr::null_mut();
    rec.spans = ptr::null_mut();
    rec.gran = ptr::null_mut();
    rec.hints = ptr::null_mut();
}

#[cfg(target_os = "none")]
unsafe fn code_setup(code: *mut u8, addr: u32, size: usize) -> bool {
    let rec = unsafe { &mut *(&raw mut REC) };
    if !rec.blocks.is_null() {
        unsafe {
            ptr::write_bytes(rec.blocks, 0, RAM_WORDS);
            ptr::write_bytes(rec.code_bits.cast::<u8>(), 0, RAM_WORDS / 8);
        }
    } else {
        rec.blocks = unsafe { calloc(RAM_WORDS, size_of::<u32>()) }.cast();
        rec.code_bits = unsafe { calloc(RAM_WORDS / 32, size_of::<u32>()) }.cast();
        rec.links = unsafe { malloc(LINKS_ALLOC) }.cast();
        let mut sc = size / RV32REC_SPAN_BYTES + 2 * REGIONS_MAX;
        if sc > SPANS_MAX {
            sc = SPANS_MAX;
        }
        rec.span_count = sc as u32;
        let spans_bytes = sc * size_of::<Span>()
            + REGIONS_MAX * (BINS + 1) * size_of::<u16>()
            + REGIONS_MAX * size_of::<u32>()
            + DGROUPS * size_of::<u16>()
            + PAGES
            + T1_SIG_N * size_of::<u32>();
        rec.spans = unsafe { calloc(1, spans_bytes) }.cast();
        rec.gran = unsafe { calloc((size >> GRAN_SHIFT) + 1, size_of::<u16>()) }.cast();
        rec.hints = unsafe { calloc(HINTS, size_of::<Hint>()) }.cast();
        if rec.blocks.is_null()
            || rec.code_bits.is_null()
            || rec.links.is_null()
            || rec.spans.is_null()
            || rec.gran.is_null()
            || rec.hints.is_null()
        {
            unsafe { tables_free() };
            return false;
        }
        unsafe {
            rec.bins = rec.spans.add(sc).cast::<[u16; BINS]>();
            rec.region_first = rec.bins.add(REGIONS_MAX).cast::<u16>();
            rec.region_age = rec.region_first.add(REGIONS_MAX).cast::<u32>();
            rec.dormant = rec.region_age.add(REGIONS_MAX).cast::<u16>();
            rec.inv_seen = rec.dormant.add(DGROUPS).cast::<u8>();
            rec.t1_sigs = rec.inv_seen.add(PAGES).cast::<u32>();
        }
    }
    rec.code = code;
    rec.code_addr = addr;
    rec.code_end = unsafe { code.add(size) };
    rec.env.code_host = code as usize;
    rec.env.code_seen = addr;
    rec.env.tick_live = (&raw const REC_TICK) as usize;
    let n = unsafe { rv32rec_stub(code.cast(), &raw const rec.env, &raw mut rec.cb_entry) };
    let aligned = (n + 3) & !3usize;
    rec.code_start = unsafe { code.add(aligned) };
    rec.code_ptr = rec.code_start;
    rec.env.bios_check = unsafe { (*(&raw const psxRegs)).bios_branch_check };
    rec.env.page_code = rec.page_code.as_ptr() as usize;
    rec.env.page_pair = rec.page_pair.as_ptr() as usize;
    rec.env.code_bits = rec.code_bits as usize;
    unsafe { page_write() };
    rec.env.blocks = rec.blocks as usize;
    unsafe { rv32rec_exec_publish(code, n) != 0 }
}

#[cfg(target_os = "none")]
#[unsafe(link_section = ".bss.psram")]
static mut RESIDENT_WORDS: Rv32RecResident = Rv32RecResident {
    vector: [0; 4],
    handler_pc: 0,
    handler: [0; 45],
    callback_op: 0,
    events: 0,
};

#[cfg(target_os = "none")]
unsafe fn resident_setup() {
    let rec = unsafe { &mut *(&raw mut REC) };
    let words = unsafe { &mut *(&raw mut RESIDENT_WORDS) };
    words.vector = vec_code();
    words.handler_pc = VEC_HANDLER;
    words.handler = handler_code();
    words.callback_op = 0xec00_0000 | HLEOP_EXC0_2_2;
    words.events = PSXINT_COUNT as u32;
    rec.env.resident = 0;
    let room = unsafe { rec.code_end.offset_from(rec.code_start) } as usize;
    let n = unsafe {
        rv32rec_resident(
            rec.code_start.cast(),
            room,
            &raw const rec.env,
            &raw const RESIDENT_WORDS,
        )
    };
    if n == 0 || unsafe { rv32rec_exec_publish(rec.code_start, n) } == 0 {
        return;
    }
    rec.env.resident = unsafe { code_addr(rec.code_start) } as usize;
    rec.code_start = unsafe { rec.code_start.add((n + 3) & !3usize) };
    rec.code_ptr = rec.code_start;
}

#[cfg(target_os = "none")]
unsafe fn env_step(step: u32) {
    let rec = unsafe { &mut *(&raw mut REC) };
    let mut q = if step != 0 { step.trailing_zeros() } else { 0 };
    if q > 16 {
        q = 16;
    }
    rec.env.step1 = u8::from(step >= 0x1_0000);
    rec.env.step = step;
    let tick = rec.env.tick_live != 0
        && step != 0
        && step <= RV32REC_STEP32
        && q >= RV32REC_TICK_QMIN
        && (step >> q) <= RV32REC_TICK_STMAX;
    rec.env.tick = u8::from(tick);
    rec.env.tick_q = if tick { q as u8 } else { 0 };
    rec.env.tick_st = if tick { step >> q } else { 1 };
    unsafe {
        REC_TICK.on = rec.env.tick;
        REC_TICK.q = rec.env.tick_q;
        REC_TICK.sh = 16 - rec.env.tick_q;
        REC_TICK.st = rec.env.tick_st;
    }
}

#[cfg(target_os = "none")]
unsafe fn stall_pick() {
    let rec = unsafe { &mut *(&raw mut REC) };
    let step = unsafe { (*(&raw const psxRegs)).sub_cycle_step };
    let wide = usize::from(step > RV32REC_STEP32);
    rec.env.stall = rec.env.stall_at[wide];
    rec.env.stall_cmd = rec.env.stall_cmd_at[wide];
    unsafe { env_step(step) };
}

#[cfg(target_os = "none")]
unsafe fn shared_setup() -> bool {
    let rec = unsafe { &mut *(&raw mut REC) };
    rec.env.io_read = [0; 5];
    rec.env.img = 1;
    let room = unsafe { rec.code_end.offset_from(rec.code_start) } as usize;
    let n = unsafe {
        rv32rec_shared(
            rec.code_start.cast(),
            code_addr(rec.code_start),
            room,
            &raw mut rec.env,
        )
    };
    if n == 0 || unsafe { rv32rec_exec_publish(rec.code_start, n) } == 0 {
        return false;
    }
    rec.env.shared = unsafe { code_addr(rec.code_start) };
    rec.env.shared_size = n as u32;
    rec.code_start = unsafe { rec.code_start.add((n + 3) & !3usize) };
    rec.code_ptr = rec.code_start;
    rec.scratch = rec.code_start;
    rec.scratch_slots = SCRATCH_SLOTS as u32;
    rec.code_start = unsafe { rec.code_start.add(SCRATCH_SLOTS * RV32REC_SLOW_MAX) };
    rec.code_ptr = rec.code_start;
    unsafe { stall_pick() };
    true
}

#[cfg(target_os = "none")]
unsafe fn jit_clear() {
    let rec = unsafe { &mut *(&raw mut REC) };
    let code = rec.code;
    let blocks = rec.blocks;
    let code_bits = rec.code_bits;
    let links = rec.links;
    let spans = rec.spans;
    let gran = rec.gran;
    let hints = rec.hints;
    let span_count = rec.span_count;
    let bins = rec.bins;
    let region_first = rec.region_first;
    let region_age = rec.region_age;
    let dormant = rec.dormant;
    let inv_seen = rec.inv_seen;
    let t1_sigs = rec.t1_sigs;

    *rec = RecState::zero();
    rec.code = code;
    rec.blocks = blocks;
    rec.code_bits = code_bits;
    rec.links = links;
    rec.spans = spans;
    rec.gran = gran;
    rec.hints = hints;
    rec.span_count = span_count;
    rec.bins = bins;
    rec.region_first = region_first;
    rec.region_age = region_age;
    rec.dormant = dormant;
    rec.inv_seen = inv_seen;
    rec.t1_sigs = t1_sigs;
}

#[cfg(target_os = "none")]
unsafe fn exec_test() -> bool {
    const VALUES: [u32; 2] = [0x123, 0x456];
    let code = unsafe { REC.code.cast::<u32>() };
    for &val in &VALUES {
        unsafe {
            *code = (val << 20) | 0x513; // addi a0, zero, val
            *code.add(1) = 0x0000_8067; // ret
            if rv32rec_exec_publish(code.cast(), 8) == 0 {
                return false;
            }
            let f: unsafe extern "C" fn() -> u32 = core::mem::transmute(code);
            if f() != val {
                return false;
            }
        }
    }
    true
}

#[cfg(target_os = "none")]
#[unsafe(link_section = ".bss.psram")]
static mut TEST_CODE: [u32; 32] = [0; 32];
#[cfg(target_os = "none")]
static mut TEST_BASE: u32 = 0;

#[cfg(target_os = "none")]
unsafe extern "C" fn test_fetch(_regs: *mut PsxRegisters, _lut: *const usize, pc: u32) -> u32 {
    unsafe { TEST_CODE[(pc.wrapping_sub(TEST_BASE) / 4) as usize] }
}

#[cfg(target_os = "none")]
fn test_rand(s: &mut u32) -> u32 {
    *s ^= *s << 13;
    *s ^= *s >> 17;
    *s ^= *s << 5;
    *s
}

#[cfg(target_os = "none")]
fn test_insn(s: &mut u32) -> u32 {
    const SPECIAL: [u8; 22] = [
        0x00, 0x02, 0x03, 0x04, 0x06, 0x07, 0x21, 0x23, 0x24, 0x25, 0x26, 0x27, 0x2a, 0x2b,
        0x10, 0x11, 0x12, 0x13, 0x18, 0x19, 0x1a, 0x1b,
    ];
    let r = test_rand(s);
    let rs = if (r & 8) != 0 {
        (r >> 8) & 31
    } else {
        (r >> 8) & 7
    };
    let rt = if (r & 16) != 0 {
        (r >> 13) & 31
    } else {
        (r >> 13) & 7
    };
    let rd = (r >> 18) & 7;
    let imm = if (r & 32) != 0 {
        test_rand(s) & 0xffff
    } else {
        (test_rand(s) & 0xfff).wrapping_sub(0x800)
    };
    if (r & 1) != 0 {
        let sa = test_rand(s) & 31;
        let f = SPECIAL[(test_rand(s) as usize) % SPECIAL.len()] as u32;
        (rs << 21) | (rt << 16) | (rd << 11) | (sa << 6) | f
    } else {
        let op = 9 + (test_rand(s) % 7);
        (op << 26) | (rs << 21) | (rt << 16) | (imm & 0xffff)
    }
}

#[cfg(target_os = "none")]
unsafe fn test_branch(s: &mut u32, i: u32) -> u32 {
    const REGIMM: [u8; 4] = [0x00, 0x01, 0x10, 0x11];
    let r = test_rand(s);
    let rs = (r >> 8) & 7;
    let rt = (r >> 13) & 7;
    let to = i + 2 + (test_rand(s) % (31 - i));
    let off = to.wrapping_sub(i).wrapping_sub(1) & 0xffff;
    match r % 4 {
        0 => {
            let base = unsafe { TEST_BASE };
            ((2 + ((r >> 4) & 1)) << 26) | ((base.wrapping_add(4 * to) >> 2) & 0x03ff_ffff)
        }
        1 => (1 << 26) | (rs << 21) | ((REGIMM[((r >> 16) & 3) as usize] as u32) << 16) | off,
        _ => ((4 + ((r >> 20) & 3)) << 26) | (rs << 21) | (rt << 16) | off,
    }
}

#[cfg(target_os = "none")]
#[unsafe(link_section = ".bss.psram")]
static mut SELF_TEST_EXITS: [Rv32RecExit; RV32REC_MAX_EXITS] =
    [Rv32RecExit::zero(); RV32REC_MAX_EXITS];

#[cfg(target_os = "none")]
unsafe fn self_test() -> bool {
    // Allocate keep and b on the heap temporarily instead of static/stack so we
    // don't bloat .bss or Core 0's stack.
    let keep = unsafe { malloc(size_of::<PsxRegisters>()).cast::<PsxRegisters>() };
    let b = unsafe { malloc(size_of::<PsxRegisters>()).cast::<PsxRegisters>() };
    if keep.is_null() || b.is_null() {
        unsafe {
            free(keep.cast());
            free(b.cast());
        }
        return false;
    }
    unsafe { ptr::copy_nonoverlapping(&raw const psxRegs, keep, 1) };
    let ok = unsafe { self_test_run(&*keep, &mut *b) };
    unsafe {
        ptr::copy_nonoverlapping(keep, &raw mut psxRegs, 1);
        free(keep.cast());
        free(b.cast());
    }
    ok
}

#[cfg(target_os = "none")]
unsafe fn self_test_run(keep: &PsxRegisters, b: &mut PsxRegisters) -> bool {
    let rec = unsafe { &*(&raw const REC) };
    let mut s = 0x2468_ace1u32;
    let base = 0x8001_0000u32;
    let end = base + 32 * 4;
    unsafe { TEST_BASE = base };

    for t in 0..64 {
        let mut slot = false;
        for i in 0..32u32 {
            if !slot && i <= 30 && (test_rand(&mut s) & 7) == 0 {
                unsafe { TEST_CODE[i as usize] = test_branch(&mut s, i) };
                slot = true;
            } else {
                unsafe { TEST_CODE[i as usize] = test_insn(&mut s) };
                slot = false;
            }
        }
        unsafe { ptr::copy_nonoverlapping(keep, b, 1) };
        for i in 1..34 {
            let v = test_rand(&mut s);
            let sh = test_rand(&mut s) & 31;
            b.gpr[i] = v >> sh;
        }
        b.gpr[0] = 0;
        b.pc = base;
        b.cycle = test_rand(&mut s);
        b.sub_cycle = test_rand(&mut s) & 0xffff;
        b.sub_cycle_step = 0x1_0000 + (test_rand(&mut s) % 0x3_0000);
        if (t & 3) == 0 {
            b.sub_cycle_step &= !0xffff;
        }
        unsafe { env_step(b.sub_cycle_step) };
        b.muldiv_busy_cycle = b.cycle;
        b.dload_reg = [0, 0];
        b.ptrs.int_fetch = Some(test_fetch);
        b.cp0.r[CP0_SR] = 0;
        b.interrupt = 0;
        b.psx_next_s_counter = b.cycle;
        b.psx_next_counter = 0x4000_0000;
        b.next_interupt = b.cycle.wrapping_add(0x4000_0000);
        b.bios_branch_check = u32::MAX;
        unsafe { ptr::copy_nonoverlapping(b, &raw mut psxRegs, 1) };

        let regs = unsafe { &mut *(&raw mut psxRegs) };
        let mut n = 0u32;
        while regs.pc != end {
            if n == 64 || regs.pc.wrapping_sub(base) >= 32 * 4 {
                break;
            }
            let out = rec.code_start;
            let idx = (regs.pc.wrapping_sub(base) / 4) as usize;
            let mut words = 0u32;
            let mut covered = 0u32;
            let mut nexits = 0u32;
            let sz = unsafe {
                rv32rec_translate(
                    out.cast(),
                    RV32REC_INSN_ROOM * 32,
                    &raw const rec.env,
                    regs.pc,
                    (&raw const TEST_CODE).cast::<u32>().add(idx),
                    (32 - idx) as u32,
                    &raw mut words,
                    &raw mut covered,
                    (&raw mut SELF_TEST_EXITS).cast(),
                    &raw mut nexits,
                    ptr::null_mut(),
                )
            };
            if sz == 0 || unsafe { rv32rec_exec_publish(out, RV32REC_INSN_ROOM * 32) } == 0 {
                unsafe { env_step(keep.sub_cycle_step) };
                return false;
            }
            let r = unsafe { enter(regs, out.add(RV32REC_BODY), budget(regs)) };
            unsafe { units_in(regs, (r >> 32) as u32) };
            let reason = (r as i32) >> 1;
            if reason >= RV32REC_X_EXEC {
                unsafe { run_request(regs, reason) };
            } else if reason == RV32REC_X_OV || reason == RV32REC_X_OVBD {
                unsafe { raise_ov(regs, reason == RV32REC_X_OVBD) };
            }
            n += 1;
        }
        while b.pc != end {
            unsafe { execI(b) };
        }
        if regs.gpr != b.gpr
            || regs.pc != b.pc
            || regs.cycle != b.cycle
            || regs.sub_cycle != b.sub_cycle
        {
            log::error!("RV32 recompiler: self-test {t} failed");
            for i in 0..34 {
                if regs.gpr[i] != b.gpr[i] {
                    log::error!("  r{i} {:08x} != {:08x}", regs.gpr[i], b.gpr[i]);
                }
            }
            log::error!(
                "  pc {:08x}/{:08x} cycle {:08x}/{:08x} sub {:04x}/{:04x} step {:08x}",
                regs.pc,
                b.pc,
                regs.cycle,
                b.cycle,
                regs.sub_cycle,
                b.sub_cycle,
                b.sub_cycle_step
            );
            for i in 0..32 {
                log::error!("  [{i:2}] {:08x}", unsafe { TEST_CODE[i] });
            }
            unsafe { env_step(keep.sub_cycle_step) };
            return false;
        }
    }
    unsafe { env_step(keep.sub_cycle_step) };
    true
}

#[cfg(target_os = "none")]
unsafe fn jit_free() {
    let rec = unsafe { &mut *(&raw mut REC) };
    if !rec.code.is_null() {
        unsafe { rv32rec_exec_free(rec.code.cast()) };
    }
    unsafe { tables_free() };
    *rec = RecState::zero();
}

#[cfg(target_os = "none")]
unsafe fn jit_init() {
    let rec = unsafe { &mut *(&raw mut REC) };
    if rec.code.is_null() {
        rec.code = unsafe { rv32rec_exec_alloc(CODE_SIZE) }.cast();
    }
    if rec.code.is_null() {
        log::warn!("RV32 recompiler: out of memory, using the interpreter");
        return;
    }
    if !unsafe { exec_test() } {
        log::warn!("RV32 recompiler: exec self-test failed, using the interpreter");
        unsafe { jit_free() };
        return;
    }
    if !unsafe { code_setup(rec.code, rec.code as usize as u32, CODE_SIZE) } {
        log::warn!("RV32 recompiler: table allocation failed, using the interpreter");
        unsafe { jit_free() };
        return;
    }
    rec.enter = Some(unsafe { core::mem::transmute::<*mut u8, Rv32RecEnter>(rec.code) });
    rec.enter_cb = if rec.cb_entry != 0 {
        Some(unsafe {
            core::mem::transmute::<*mut u8, Rv32RecEnter>(rec.code.add(rec.cb_entry))
        })
    } else {
        None
    };
    unsafe { resident_setup() };
    if !unsafe { shared_setup() } {
        log::warn!("RV32 recompiler: code publication failed, using the interpreter");
        unsafe { jit_free() };
        return;
    }
    if !unsafe { self_test() } {
        log::warn!("RV32 recompiler: self-test failed, using the interpreter");
        unsafe { jit_free() };
        return;
    }
    rec.enabled = 1;
    unsafe { flush_all() };
    runtime::forget_arrivals();
    log::info!("RV32 recompiler: {} KiB code cache", CODE_SIZE / 1024);
}

#[cfg(target_os = "none")]
unsafe fn env_setup() {
    let rec = unsafe { &mut *(&raw mut REC) };
    rec.env.dirty = (&raw mut REC_DIRTY) as usize;
    rec.env.load = [
        load_lb as *const () as usize,
        load_lbu as *const () as usize,
        load_lh as *const () as usize,
        load_lhu as *const () as usize,
        load_lw as *const () as usize,
    ];
    rec.env.store = [
        store_sb as *const () as usize,
        store_sh as *const () as usize,
        store_sw as *const () as usize,
    ];
    rec.env.ff = ff_run as *const () as usize;
    rec.env.cop2 = [
        cop2_mfc2 as *const () as usize,
        cop2_cfc2 as *const () as usize,
        cop2_mtc2 as *const () as usize,
        cop2_ctc2 as *const () as usize,
    ];
    rec.env.gte_handler = Some(gte_handler_addr);
    rec.env.gte_handler_nf = Some(gte_handler_nf_addr);

    // Generated code reaches rv32rec_gte_known and rv32rec_gte_unr from sp.
    let regs_at = core::hint::black_box((&raw const psxRegs) as usize);
    let known_at = core::hint::black_box((&raw const rv32rec_gte_known) as usize);
    let unr_at = core::hint::black_box((&raw const rv32rec_gte_unr) as usize);
    assert!(
        known_at == regs_at + RV32REC_KNOWN_BOARD && unr_at == known_at + 4,
        "rv32rec_gte_known not at psxRegs + RV32REC_KNOWN_BOARD"
    );

    unsafe {
        rv32rec_gte_unr = RV32REC_GTE_UNR;
        rv32rec_gte_task = rv32rec_gte_self;
    }
    rec.env.gte_nclip = 1;
    rec.env.gte_rtps = 1;
    rec.env.gte_divtab = (&raw const gte_divider_tab) as usize;
    rec.env.gte_cycles = gte_cycletab.as_ptr();
    rec.env.rvc = 1;
    rec.env.store_partial = [
        store_swl as *const () as usize,
        store_swr as *const () as usize,
    ];
    rec.env.cop2_mem = [
        cop2_lwc2 as *const () as usize,
        cop2_swc2 as *const () as usize,
    ];
    rec.env.stalls = u8::from(unsafe { kameno_config_disable_stalls() } == 0);
    rec.env.budget = (&raw mut REC_BUDGET) as usize;
    rec.env.slots = ((&raw const psxRegs) as usize).wrapping_sub(RV32REC_SLOTS);
    rec.env.cb = (&raw mut REC_CB) as usize;
    rec.env.fault = (&raw mut REC_FAULT) as usize;
    rec.env.pend = (&raw mut REC_PEND) as usize;
    rec.env.t1_fail = (&raw mut REC_T1_FAIL) as usize;
    rec.env.t1_no = (&raw mut REC_T1_NO) as usize;
    rec.env.jrc_ways = RV32REC_JRC_WAYS;
    rec.env.jrc_any = RV32REC_JRC_ANY;
    rec.env.jrc_site = (&raw mut REC_JRC) as usize;

    let regs = unsafe { &*(&raw const psxRegs) };
    rec.env.ram = regs.ptrs.psx_m as usize;
    rec.env.hw = regs.ptrs.psx_h as usize;
    rec.env.gpr = regs.gpr.as_ptr() as usize;
    rec.env.peek_ram = regs.ptrs.psx_m as usize;
    rec.env.peek_spad = regs.ptrs.psx_h as usize;
    rec.env.rcnts = (&raw const rcnts) as usize;
    rec.env.precise = unsafe { kameno_config_precise_exceptions() } as u8;
    rec.env.hle = u8::from(unsafe { kameno_config_hle() } != 0);
    rec.env.lazy = 1;
    rec.env.slow_build_fn = rec_slow_build as *const () as usize;
}

#[cfg(target_os = "none")]
unsafe extern "C" fn rec_init() -> i32 {
    let ret = if let Some(f) = unsafe { psxInt.init } {
        unsafe { f() }
    } else {
        0
    };
    unsafe {
        jit_clear();
        env_setup();
    }
    if ret == 0 {
        unsafe { jit_init() };
    }
    ret
}

#[cfg(target_os = "none")]
unsafe extern "C" fn rec_reset() {
    unsafe {
        REC_EPOCH = REC_EPOCH.wrapping_add(1);
        flush_all();
        page_write();
        if let Some(f) = psxInt.reset {
            f();
        }
    }
}

#[cfg(target_os = "none")]
unsafe extern "C" fn rec_clear(addr: u32, mut size: u32) {
    let rec = unsafe { &*(&raw const REC) };
    if rec.enabled == 0 || size == 0 {
        return;
    }
    let Some(mut word) = ram_word(addr) else {
        return;
    };
    if size > RAM_WORDS as u32 {
        size = RAM_WORDS as u32;
    }
    let mut n = ((addr & 3) + size * 4 + 3) / 4;
    if n > RAM_WORDS as u32 {
        n = RAM_WORDS as u32;
    }
    while n != 0 {
        let page = word / PAGE_WORDS;
        let off = word % PAGE_WORDS;
        let mut left = PAGE_WORDS - off;
        if left > n {
            left = n;
        }
        if page != 0 && off < rec.spill[(page - 1) as usize] as u32 {
            unsafe { invalidate_page(page - 1) };
        }
        if (rec.page_code[page as usize] & RV32REC_PAGE_CODE) != 0 {
            for w in word..(word + left) {
                if (unsafe { *rec.code_bits.add((w / 32) as usize) } & (1u32 << (w % 32))) != 0 {
                    unsafe { invalidate_page(page) };
                    break;
                }
            }
        }
        n -= left;
        word = (word + left) % (RAM_WORDS as u32);
    }
}

#[cfg(target_os = "none")]
unsafe extern "C" fn rec_notify(note: i32, data: *mut c_void) {
    unsafe { REC_EPOCH = REC_EPOCH.wrapping_add(1) };
    debug_assert!(note != R3000ACPU_NOTIFY_BEFORE_SAVE || unsafe { REC_DEPTH } == 0);
    match note {
        R3000ACPU_NOTIFY_CACHE_ISOLATED | R3000ACPU_NOTIFY_CACHE_UNISOLATED => {
            unsafe { page_write() };
        }
        R3000ACPU_NOTIFY_AFTER_LOAD => {
            if data.is_null() {
                unsafe { flush_all() };
            }
            let regs = unsafe { &mut *(&raw mut psxRegs) };
            regs.next_interupt = regs.cycle;
        }
        R3000ACPU_NOTIFY_AFTER_LOAD_STATE => {
            unsafe {
                flush_all();
                page_write();
            }
            let regs = unsafe { &mut *(&raw mut psxRegs) };
            regs.next_interupt = regs.cycle;
        }
        _ => {}
    }
    if let Some(f) = unsafe { psxInt.notify } {
        unsafe { f(note, data) };
    }
    if note == R3000ACPU_NOTIFY_BEFORE_SAVE && unsafe { REC.enabled } != 0 {
        unsafe { irq_check(&mut *(&raw mut psxRegs)) };
    }
}

#[cfg(target_os = "none")]
pub(super) unsafe fn stall_select() {
    let rec = unsafe { &*(&raw const REC) };
    let stall = rec.env.stall;
    let step = rec.env.step;
    let tick = rec.env.tick;
    unsafe { stall_pick() };
    if rec.env.stall != stall || rec.env.step != step || rec.env.tick != tick {
        unsafe { flush_all() };
    }
}

#[cfg(target_os = "none")]
unsafe extern "C" fn rec_apply_config() {
    let rec = unsafe { &mut *(&raw mut REC) };
    let precise = unsafe { kameno_config_precise_exceptions() } as u8;
    if rec.env.precise != precise {
        unsafe { flush_all() };
        rec.env.precise = precise;
    }
    let stalls = u8::from(unsafe { kameno_config_disable_stalls() } == 0);
    if rec.env.stalls != stalls {
        unsafe { flush_all() };
        rec.env.stalls = stalls;
    }
    let hle = u8::from(unsafe { kameno_config_hle() } != 0);
    if rec.env.hle != hle {
        unsafe { flush_all() };
        rec.env.hle = hle;
    }
    if let Some(f) = unsafe { psxInt.apply_config } {
        unsafe { f() };
    }
    unsafe { stall_select() };
}

#[cfg(target_os = "none")]
unsafe extern "C" fn rec_shutdown() {
    unsafe {
        jit_free();
        if let Some(f) = psxInt.shutdown {
            f();
        }
    }
}

#[cfg(target_os = "none")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rv32rec_code_usage(
    used: *mut u32,
    size: *mut u32,
    flushes: *mut u32,
    drops: *mut u32,
    compiles: *mut u32,
) {
    let rec = unsafe { &*(&raw const REC) };
    unsafe {
        *drops = rec.recycles;
        *used = if rec.enabled != 0 {
            rec.used - rec.dormant_bytes - rec.saved_bytes
        } else {
            0
        };
        *size = if rec.enabled != 0 {
            rec.code_end.offset_from(rec.code_start) as u32
        } else {
            0
        };
        *flushes = rec.full_flushes;
        *compiles = rec.compiles;
    }
}

#[cfg(target_os = "none")]
#[unsafe(no_mangle)]
pub static mut psxRec: R3000Acpu = R3000Acpu {
    init: Some(rec_init),
    reset: Some(rec_reset),
    execute: Some(rec_execute),
    execute_block: Some(rec_execute_block),
    clear: Some(rec_clear),
    notify: Some(rec_notify),
    apply_config: Some(rec_apply_config),
    shutdown: Some(rec_shutdown),
    execute_blocks: Some(rec_execute_blocks),
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ram_word_and_range_mirrors() {
        assert_eq!(ram_word(0x0000_0000), Some(0));
        assert_eq!(ram_word(0x8000_0080), Some(0x20));
        assert_eq!(ram_word(0xa020_0004), Some(1));
        assert_eq!(ram_word(0x807f_fffc), Some(0x7_ffff));
        assert_eq!(ram_word(0x8080_0000), None);
        assert_eq!(ram_word(0xbfc0_0000), None);

        assert_eq!(ram_range(0x8000_0100, 0x80), Some(0x100));
        assert_eq!(ram_range(0x8000_0102, 0x80), None);
        // Mirror boundary wrap must fail
        assert_eq!(ram_range(0x801f_fffc, 8), None);

        assert!(overlap(0x80, 0x10, 0x8c, 4));
        assert!(!overlap(0x80, 0x10, 0x90, 4));
    }

    #[test]
    fn handler_and_vector_code_words() {
        let v = vec_code();
        assert_eq!(v[0], 0x3c1a_0000);
        assert_eq!(v[1], 0x275a_0c80);
        assert_eq!(v[2], 0x0340_0008);
        assert_eq!(v[3], 0);

        let h = handler_code();
        assert_eq!(h.len(), 45);
        assert_eq!(h[0x10 / 4], 0x8c1a_0108);
        assert_eq!(h[0xb0 / 4], (0x3bu32 << 26) | HLEOP_EXCEPTION);
    }

    #[test]
    fn t1_slot_and_base_encoding() {
        assert_eq!(rv32rec_t1_base(5), 2 | (5 << 2));
        assert!(rv32rec_t1_slot(0x8001_0000, 0x8001_0010) < RV32REC_T1_NO);
        assert!(t1_count_slot(0x8001_0000) < T1_COUNT_N);
        assert!(t1_sig_slot(0x8001_0000) < T1_SIG_N);
    }
}
