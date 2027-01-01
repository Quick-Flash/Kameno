// Copyright (C) 2026 Midworld Kim
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runtime helpers called by generated RV32 code, the block execution engine,
//! step-block dispatch, and lazy slow-path builder.

use core::ptr;

use crate::bios::hle::{psxBiosSoftcallEnded, psxHLEt};
use crate::gte::{
    CTC2, GteHandler, MFC2, MTC2, gteCheckStall, gteDispatch, gteGetHandler, gteGetHandler_nf,
};
use crate::mem::{
    psxMemRead8, psxMemRead16, psxMemRead32, psxMemWrite8, psxMemWrite16, psxMemWrite32,
};
use crate::r3000a::{psxBiosJumpTest, psxBranchTest, psxException};
use crate::regs::{CP0_CAUSE, CP0_EPC, CP0_SR, PSXCLK, PsxRegisters, psxRegs};
use crate::rv32_gte::{rv32rec_gte_handler, rv32rec_gte_handler_nf};
use crate::rv32_link::{rv32rec_link, rv32rec_link_rvc};

use super::cache::{
    bin_del, bin_fit, bin_put, carve, compile, compile_step, cursor_sync, drain, flush_all,
    jrc_train, link_recover, publish, region_copy, retire, span_at, t1_drop, t1_fail,
};
use super::{
    CP0_DCIC, CP0_TARGET, EXEC_CALLER_HLE, HLEOP_COUNT, HLEOP_EXCEPTION, PAGE_WORDS, R3000A_BRANCH_HLE_RETURN,
    R3000A_BRANCH_NONE_OR_EXCEPTION, R3000A_BRANCH_TAKEN, R3000E_OV, R3000E_SYSCALL, REC,
    REC_BUDGET, REC_CALLBACK, REC_CB, REC_DEPTH, REC_DIRTY, REC_EPOCH, REC_FAULT, REC_JRC,
    REC_MOVED, REC_PEND, REC_RESUMES, REC_T1_DROPPING, REC_T1_FAIL, REC_TICK, RESUME,
    RESUME_EPOCH0, RV32_NOP_WORD, RV32REC_BUDGET_CYCLES, RV32REC_RESUME_AT, RV32REC_RESUME_WORDS,
    RV32REC_SLOW_MAX, RV32REC_SLOTS, RV32REC_X_COP0, RV32REC_X_DUE, RV32REC_X_EXEC,
    RV32REC_X_GUARD, RV32REC_X_HLE, RV32REC_X_JUMP, RV32REC_X_JUMPL, RV32REC_X_OV,
    RV32REC_X_OVBD, RV32REC_X_SYSCALL, SP_BLOCK, SP_CHILD, SP_STEP, STEPS, Step, VEC_HANDLER,
    VEC_HLE, VEC_INSNS, block_first, code_addr, execI, execIHle, execIOne, find_block,
    handler_code, kameno_config_disable_stalls, kameno_config_hle,
    kameno_config_precise_exceptions, kameno_cycles, kameno_jit_end, overlap, psxInt, psxm,
    ram_range, ram_word, rv32rec_gte_q_forget, rv32rec_resume_body,
    rv32rec_slow_build, rv32rec_slow_site, rv32rec_slow_spill, stall_select, tick_on, vec_code,
};

/// Schedules an IRQ/Cause check at the next branch when needed.
pub(super) unsafe fn irq_check(regs: &mut PsxRegisters) {
    let rec = unsafe { &*(&raw const REC) };
    let pending = unsafe { (regs.hw_u32(0x1070) & regs.hw_u32(0x1074)) != 0 };
    if (pending && (regs.cp0.r[CP0_SR] & 0x401) == 0x401)
        || pending != ((regs.cp0.r[CP0_CAUSE] & 0x400) != 0)
        || regs.bios_branch_check != rec.env.bios_check
    {
        regs.next_interupt = regs.cycle;
    }
}

/// Instructions (or ticks) to the next event or lookahead limit; at least 0.
pub(crate) unsafe fn budget_of(regs: &PsxRegisters) -> i32 {
    let mut d = regs.next_interupt.wrapping_sub(regs.cycle) as i32;
    let step = regs.sub_cycle_step;
    if d <= 0 {
        return 0;
    }
    if d > RV32REC_BUDGET_CYCLES {
        d = RV32REC_BUDGET_CYCLES;
    }
    if unsafe { tick_on() } {
        return d << unsafe { REC_TICK.sh };
    }
    let num = ((d as u32) << 16)
        .wrapping_sub(regs.sub_cycle)
        .wrapping_add(step)
        .wrapping_sub(1);
    if step == 0x1_0000 {
        (num >> 16) as i32
    } else {
        (num / step) as i32
    }
}

pub(super) unsafe fn budget(regs: &PsxRegisters) -> i32 {
    if unsafe { REC_CALLBACK } != 0 {
        0
    } else {
        unsafe { budget_of(regs) }
    }
}

unsafe fn budget_set(regs: &PsxRegisters) {
    unsafe {
        REC_BUDGET = budget(regs);
        if REC_CALLBACK != 0 {
            REC_CB.budget = budget_of(regs);
        }
    }
}

#[inline]
unsafe fn add_insns(regs: &mut PsxRegisters, n: i32) {
    let t = (regs.sub_cycle as i64) + (n as i64) * (regs.sub_cycle_step as i64);
    regs.cycle = regs.cycle.wrapping_add((t >> 16) as u32);
    regs.sub_cycle = (t & 0xffff) as u32;
}

#[inline(always)]
pub(super) unsafe fn s3_rel(regs: &PsxRegisters, s3: u32) -> i32 {
    if unsafe { tick_on() } {
        s3.wrapping_sub(regs.sub_cycle >> unsafe { REC_TICK.q }) as i32
    } else {
        s3 as i32
    }
}

#[inline(always)]
pub(super) unsafe fn units_in(regs: &mut PsxRegisters, s3: u32) -> i32 {
    if !unsafe { tick_on() } {
        unsafe { add_insns(regs, s3 as i32) };
        return s3 as i32;
    }
    let q = unsafe { REC_TICK.q };
    let sh = unsafe { REC_TICK.sh };
    let sub = regs.sub_cycle;
    let hi = sub >> q;
    regs.cycle = regs.cycle.wrapping_add(s3 >> sh);
    regs.sub_cycle = sub
        .wrapping_sub(hi << q)
        .wrapping_add((s3 << q) & 0xffff);
    s3.wrapping_sub(hi) as i32
}

#[inline(always)]
unsafe fn add_units(regs: &mut PsxRegisters, n: i32) {
    if !unsafe { tick_on() } {
        unsafe { add_insns(regs, n) };
        return;
    }
    let q = unsafe { REC_TICK.q };
    let sh = unsafe { REC_TICK.sh };
    let sub = regs.sub_cycle;
    let hi = sub >> q;
    let v = hi.wrapping_add(n as u32);
    regs.cycle = regs.cycle.wrapping_add(((v as i32) >> sh) as u32);
    regs.sub_cycle = sub
        .wrapping_sub(hi << q)
        .wrapping_add((v << q) & 0xffff);
}

#[inline]
fn is_ram(addr: u32) -> bool {
    (addr & 0x1fff_ffff) < 0x80_0000
}

unsafe fn mem_done(regs: &mut PsxRegisters, addr: u32, n: i32, cycle: u32, next: u32) {
    if !is_ram(addr) {
        unsafe { irq_check(regs) };
    }
    unsafe { add_units(regs, -n) };
    if regs.cycle != cycle || regs.next_interupt != next {
        unsafe { budget_set(regs) };
    }
    let moved = regs.cycle.wrapping_sub(cycle);
    let rec_moved = unsafe { REC_MOVED };
    if moved >= (1u32 << 30).wrapping_sub(rec_moved) {
        unsafe { REC_DIRTY = 1 };
    } else {
        unsafe { REC_MOVED = rec_moved.wrapping_add(moved) };
    }
}

pub(super) unsafe extern "C" fn load_lb(regs: *mut PsxRegisters, addr: u32, n: u32) -> u32 {
    let r = unsafe { &mut *regs };
    let (cycle, next) = (r.cycle, r.next_interupt);
    let n = unsafe { units_in(r, n) };
    let v = unsafe { psxMemRead8(regs, addr) } as i8 as i32 as u32;
    unsafe { mem_done(r, addr, n, cycle, next) };
    v
}

pub(super) unsafe extern "C" fn load_lbu(regs: *mut PsxRegisters, addr: u32, n: u32) -> u32 {
    let r = unsafe { &mut *regs };
    let (cycle, next) = (r.cycle, r.next_interupt);
    let n = unsafe { units_in(r, n) };
    let v = unsafe { psxMemRead8(regs, addr) } as u32;
    unsafe { mem_done(r, addr, n, cycle, next) };
    v
}

pub(super) unsafe extern "C" fn load_lh(regs: *mut PsxRegisters, addr: u32, n: u32) -> u32 {
    let r = unsafe { &mut *regs };
    let (cycle, next) = (r.cycle, r.next_interupt);
    let n = unsafe { units_in(r, n) };
    let v = unsafe { psxMemRead16(regs, addr & !1) } as i16 as i32 as u32;
    unsafe { mem_done(r, addr, n, cycle, next) };
    v
}

pub(super) unsafe extern "C" fn load_lhu(regs: *mut PsxRegisters, addr: u32, n: u32) -> u32 {
    let r = unsafe { &mut *regs };
    let (cycle, next) = (r.cycle, r.next_interupt);
    let n = unsafe { units_in(r, n) };
    let v = unsafe { psxMemRead16(regs, addr & !1) } as u32;
    unsafe { mem_done(r, addr, n, cycle, next) };
    v
}

pub(super) unsafe extern "C" fn load_lw(regs: *mut PsxRegisters, addr: u32, n: u32) -> u32 {
    let r = unsafe { &mut *regs };
    let (cycle, next) = (r.cycle, r.next_interupt);
    let n = unsafe { units_in(r, n) };
    let v = unsafe { psxMemRead32(regs, addr & !3) };
    unsafe { mem_done(r, addr, n, cycle, next) };
    v
}

unsafe fn store_same(regs: &PsxRegisters, addr: u32, value: u32, size: u32) -> bool {
    if (addr & (size - 1)) != 0 {
        return false;
    }
    let Some(p) = (unsafe { psxm(regs, addr, true) }) else {
        return false;
    };
    match size {
        1 => unsafe { *p == value as u8 },
        2 => unsafe { ptr::read_unaligned(p.cast::<u16>()) == value as u16 },
        _ => unsafe { ptr::read_unaligned(p.cast::<u32>()) == value },
    }
}

pub(super) unsafe extern "C" fn store_sb(
    regs: *mut PsxRegisters,
    addr: u32,
    value: u32,
    n: u32,
) -> i32 {
    let r = unsafe { &mut *regs };
    let (cycle, next) = (r.cycle, r.next_interupt);
    let n = unsafe { units_in(r, n) };
    if !unsafe { store_same(r, addr, value, 1) } {
        unsafe { psxMemWrite8(regs, addr, value) };
    }
    unsafe { mem_done(r, addr, n, cycle, next) };
    (unsafe { REC_DIRTY } | r.stop) as i32
}

pub(super) unsafe extern "C" fn store_sh(
    regs: *mut PsxRegisters,
    addr: u32,
    value: u32,
    n: u32,
) -> i32 {
    let r = unsafe { &mut *regs };
    let (cycle, next) = (r.cycle, r.next_interupt);
    let n = unsafe { units_in(r, n) };
    if !unsafe { store_same(r, addr, value, 2) } {
        unsafe { psxMemWrite16(regs, addr, value) };
    }
    unsafe { mem_done(r, addr, n, cycle, next) };
    (unsafe { REC_DIRTY } | r.stop) as i32
}

pub(super) unsafe extern "C" fn store_sw(
    regs: *mut PsxRegisters,
    addr: u32,
    value: u32,
    n: u32,
) -> i32 {
    let r = unsafe { &mut *regs };
    let (cycle, next) = (r.cycle, r.next_interupt);
    let n = unsafe { units_in(r, n) };
    if !unsafe { store_same(r, addr, value, 4) } {
        unsafe { psxMemWrite32(regs, addr, value) };
    }
    unsafe { mem_done(r, addr, n, cycle, next) };
    (unsafe { REC_DIRTY } | r.stop) as i32
}

pub(super) unsafe extern "C" fn store_swl(
    regs: *mut PsxRegisters,
    addr: u32,
    val: u32,
    n: u32,
) -> i32 {
    let r = unsafe { &mut *regs };
    let (cycle, next) = (r.cycle, r.next_interupt);
    let n = unsafe { units_in(r, n) };
    match addr & 3 {
        0 => unsafe { psxMemWrite8(regs, addr, val >> 24) },
        1 => unsafe { psxMemWrite16(regs, addr & !3, val >> 16) },
        2 => unsafe {
            psxMemWrite16(regs, addr & !3, (val >> 8) & 0xffff);
            psxMemWrite8(regs, addr, val >> 24);
        },
        _ => unsafe { psxMemWrite32(regs, addr & !3, val) },
    }
    unsafe { mem_done(r, addr, n, cycle, next) };
    (unsafe { REC_DIRTY } | r.stop) as i32
}

pub(super) unsafe extern "C" fn store_swr(
    regs: *mut PsxRegisters,
    addr: u32,
    val: u32,
    n: u32,
) -> i32 {
    let r = unsafe { &mut *regs };
    let (cycle, next) = (r.cycle, r.next_interupt);
    let n = unsafe { units_in(r, n) };
    match addr & 3 {
        0 => unsafe { psxMemWrite32(regs, addr, val) },
        1 => unsafe {
            psxMemWrite8(regs, addr, val & 0xff);
            psxMemWrite16(regs, addr.wrapping_add(1), (val >> 8) & 0xffff);
        },
        2 => unsafe { psxMemWrite16(regs, addr, val & 0xffff) },
        _ => unsafe { psxMemWrite8(regs, addr, val & 0xff) },
    }
    unsafe { mem_done(r, addr, n, cycle, next) };
    (unsafe { REC_DIRTY } | r.stop) as i32
}

pub(super) unsafe extern "C" fn cop2_mfc2(
    regs: *mut PsxRegisters,
    _value: u32,
    rd: u32,
    n: u32,
) -> u32 {
    let r = unsafe { &mut *regs };
    let (cycle, next) = (r.cycle, r.next_interupt);
    let n = unsafe { units_in(r, n) };
    if unsafe { kameno_config_disable_stalls() } == 0 {
        unsafe { gteCheckStall(0) };
    }
    let v = unsafe { MFC2(&raw mut r.cp2, rd as i32) };
    unsafe { add_units(r, -n) };
    if r.cycle != cycle || r.next_interupt != next {
        unsafe { budget_set(r) };
    }
    v
}

pub(super) unsafe extern "C" fn cop2_cfc2(
    regs: *mut PsxRegisters,
    _value: u32,
    rd: u32,
    n: u32,
) -> u32 {
    let r = unsafe { &mut *regs };
    let (cycle, next) = (r.cycle, r.next_interupt);
    let n = unsafe { units_in(r, n) };
    if unsafe { kameno_config_disable_stalls() } == 0 {
        unsafe { gteCheckStall(0) };
    }
    let v = r.cp2.c[(rd & 31) as usize];
    unsafe { add_units(r, -n) };
    if r.cycle != cycle || r.next_interupt != next {
        unsafe { budget_set(r) };
    }
    v
}

pub(super) unsafe extern "C" fn cop2_mtc2(
    regs: *mut PsxRegisters,
    value: u32,
    rd: u32,
    n: u32,
) -> u32 {
    let r = unsafe { &mut *regs };
    let (cycle, next) = (r.cycle, r.next_interupt);
    let n = unsafe { units_in(r, n) };
    if unsafe { kameno_config_disable_stalls() } == 0 {
        unsafe { gteCheckStall(0) };
    }
    unsafe { MTC2(&raw mut r.cp2, value, rd as i32) };
    unsafe { add_units(r, -n) };
    if r.cycle != cycle || r.next_interupt != next {
        unsafe { budget_set(r) };
    }
    0
}

pub(super) unsafe extern "C" fn cop2_ctc2(
    regs: *mut PsxRegisters,
    value: u32,
    rd: u32,
    n: u32,
) -> u32 {
    let r = unsafe { &mut *regs };
    let (cycle, next) = (r.cycle, r.next_interupt);
    let n = unsafe { units_in(r, n) };
    if unsafe { kameno_config_disable_stalls() } == 0 {
        unsafe { gteCheckStall(0) };
    }
    unsafe { CTC2(&raw mut r.cp2, value, rd as i32) };
    unsafe { add_units(r, -n) };
    if r.cycle != cycle || r.next_interupt != next {
        unsafe { budget_set(r) };
    }
    0
}

pub(super) unsafe extern "C" fn cop2_lwc2(
    regs: *mut PsxRegisters,
    addr: u32,
    rt: u32,
    n: u32,
) -> i32 {
    let r = unsafe { &mut *regs };
    let (cycle, next) = (r.cycle, r.next_interupt);
    debug_assert!(ptr::eq(regs, &raw const psxRegs));
    let n = unsafe { units_in(r, n) };
    if unsafe { kameno_config_disable_stalls() } == 0 {
        unsafe { gteCheckStall(0) };
    }
    let val = unsafe { psxMemRead32(regs, addr) };
    unsafe {
        MTC2(&raw mut r.cp2, val, rt as i32);
        mem_done(r, addr, n, cycle, next);
    }
    0
}

pub(super) unsafe extern "C" fn cop2_swc2(
    regs: *mut PsxRegisters,
    addr: u32,
    rt: u32,
    n: u32,
) -> i32 {
    let r = unsafe { &mut *regs };
    let (cycle, next) = (r.cycle, r.next_interupt);
    debug_assert!(ptr::eq(regs, &raw const psxRegs));
    let n = unsafe { units_in(r, n) };
    if unsafe { kameno_config_disable_stalls() } == 0 {
        unsafe { gteCheckStall(0) };
    }
    let val = unsafe { MFC2(&raw mut r.cp2, rt as i32) };
    unsafe {
        psxMemWrite32(regs, addr, val);
        mem_done(r, addr, n, cycle, next);
    }
    (unsafe { REC_DIRTY } | r.stop) as i32
}

pub(super) unsafe extern "C" fn gte_handler_addr(code: u32) -> u32 {
    let h: GteHandler = rv32rec_gte_handler(code)
        .or_else(|| gteGetHandler(code))
        .unwrap_or(gteDispatch);
    h as usize as u32
}

pub(super) unsafe extern "C" fn gte_handler_nf_addr(code: u32) -> u32 {
    let h = rv32rec_gte_handler_nf(code).or_else(|| {
        if rv32rec_gte_handler(code).is_none() {
            gteGetHandler_nf(code)
        } else {
            None
        }
    });
    match h {
        Some(f) => f as usize as u32,
        None => 0,
    }
}

fn test_due(regs: &PsxRegisters) -> bool {
    (regs.cycle.wrapping_sub(regs.next_interupt) as i32) >= 0 || regs.pc == regs.bios_branch_check
}

unsafe fn branch_test(regs: &mut PsxRegisters) {
    unsafe { psxBranchTest(regs) };
    let mut min = PSXCLK as i32;
    let mut irqs = regs.interrupt;
    while irqs != 0 {
        let i = irqs.trailing_zeros() as usize;
        irqs &= irqs - 1;
        let dif = regs.event_cycles[i].wrapping_sub(regs.cycle) as i32;
        if dif < min {
            min = if dif > 0 { dif } else { 0 };
        }
    }
    regs.next_interupt = regs.cycle.wrapping_add(min as u32);
}

#[inline(always)]
pub(crate) unsafe fn busy_counts(regs: &PsxRegisters, busy: u32) -> u32 {
    let ahead = busy.wrapping_sub(regs.cycle);
    let step = regs.sub_cycle_step;
    if (ahead as i32) < 0 {
        return 0;
    }
    if ahead >= 0x7fff {
        return u32::MAX;
    }
    if unsafe { tick_on() } {
        return (ahead + 1) << unsafe { REC_TICK.sh };
    }
    (((ahead + 1) << 16)
        .wrapping_sub(regs.sub_cycle)
        .wrapping_add(step)
        .wrapping_sub(1))
        / step
}

#[inline(always)]
unsafe fn tick_s3(regs: &PsxRegisters) -> u32 {
    if unsafe { tick_on() } {
        regs.sub_cycle >> unsafe { REC_TICK.q }
    } else {
        0
    }
}

unsafe fn exec_one(regs: &mut PsxRegisters) {
    debug_assert!(unsafe { REC_DEPTH } == 0);
    unsafe {
        execIOne(regs);
        irq_check(regs);
    }
}

unsafe fn step_begin(regs: &mut PsxRegisters, code: &mut u32, mask: u32, want: u32) -> bool {
    if unsafe { kameno_config_precise_exceptions() } != 0
        || !ptr::eq(regs, &raw const psxRegs)
        || ram_word(regs.pc).is_none()
    {
        return false;
    }
    let Some(fetch) = regs.ptrs.int_fetch else {
        return false;
    };
    let fetched = unsafe { fetch(regs, regs.ptrs.mem_rlut, regs.pc) };
    *code = fetched;
    if (fetched & mask) != want {
        return false;
    }
    regs.sub_cycle = regs.sub_cycle.wrapping_add(regs.sub_cycle_step);
    regs.cycle = regs.cycle.wrapping_add(regs.sub_cycle >> 16);
    regs.sub_cycle &= 0xffff;

    let sel = regs.dload_sel as usize;
    let reg = regs.dload_reg[sel] as usize;
    regs.gpr[reg] = regs.dload_val[sel];
    regs.dload_val[sel] = 0;
    regs.dload_reg[sel] = 0;
    regs.dload_sel ^= 1;
    regs.gpr[0] = 0;

    regs.pc = regs.pc.wrapping_add(4);
    regs.code = fetched;
    true
}

fn loads_flush(regs: &mut PsxRegisters) {
    let r0 = regs.dload_reg[0] as usize;
    let r1 = regs.dload_reg[1] as usize;
    regs.gpr[r0] = regs.dload_val[0];
    regs.gpr[r1] = regs.dload_val[1];
    regs.dload_val[0] = 0;
    regs.dload_val[1] = 0;
    regs.dload_reg[0] = 0;
    regs.dload_reg[1] = 0;
    regs.gpr[0] = 0;
}

unsafe fn syscall_direct(regs: &mut PsxRegisters) -> bool {
    let mut code = 0u32;
    if !unsafe { step_begin(regs, &mut code, 0xfc00_003f, 0x0c) } {
        return false;
    }
    loads_flush(regs);
    regs.pc = regs.pc.wrapping_sub(4);
    unsafe {
        psxException(R3000E_SYSCALL << 2, regs.branching as i32, &raw mut regs.cp0);
    }
    regs.branching = R3000A_BRANCH_NONE_OR_EXCEPTION;
    unsafe { psxBranchTest(regs) };
    true
}

unsafe fn mfc0_direct(regs: &mut PsxRegisters) -> bool {
    let Some(word) = ram_word(regs.pc) else {
        return false;
    };
    let mut code = unsafe { *regs.ptrs.psx_m.cast::<u32>().add(word as usize) };
    let want = code;
    if (code & 0xffe0_0000) != 0x4000_0000
        || ((0x0000_0417u32 >> ((code >> 11) & 31)) & 1) != 0
        || !unsafe { step_begin(regs, &mut code, u32::MAX, want) }
    {
        return false;
    }
    let rt = ((code >> 16) & 31) as usize;
    let sel = (regs.dload_sel ^ 1) as usize;
    regs.dload_reg[sel] = rt as u8;
    regs.dload_val[sel] = if rt != 0 {
        regs.cp0.r[((code >> 11) & 31) as usize]
    } else {
        0
    };
    if regs.dload_reg[sel ^ 1] == rt as u8 {
        regs.dload_val[sel ^ 1] = 0;
        regs.dload_reg[sel ^ 1] = 0;
    }
    true
}

unsafe fn mem_direct(regs: &mut PsxRegisters) -> bool {
    let Some(word) = ram_word(regs.pc) else {
        return false;
    };
    let mut code = unsafe { *regs.ptrs.psx_m.cast::<u32>().add(word as usize) };
    let want = code;
    let op = code >> 26;
    if !(0x20..=0x2b).contains(&op)
        || ((0x0000_0b3bu32 >> (op - 0x20)) & 1) == 0
        || !unsafe { step_begin(regs, &mut code, u32::MAX, want) }
    {
        return false;
    }
    let rt = ((code >> 16) & 31) as usize;
    let rs = ((code >> 21) & 31) as usize;
    let addr = regs.gpr[rs].wrapping_add((code as i16) as i32 as u32);
    let v = match op {
        0x28 => {
            unsafe { psxMemWrite8(regs, addr, regs.gpr[rt]) };
            return true;
        }
        0x29 => {
            unsafe { psxMemWrite16(regs, addr, regs.gpr[rt]) };
            return true;
        }
        0x2b => {
            unsafe { psxMemWrite32(regs, addr, regs.gpr[rt]) };
            return true;
        }
        0x20 => unsafe { psxMemRead8(regs, addr) as i8 as i32 as u32 },
        0x24 => unsafe { psxMemRead8(regs, addr) as u32 },
        0x21 => unsafe { psxMemRead16(regs, addr & !1) as i16 as i32 as u32 },
        0x25 => unsafe { psxMemRead16(regs, addr & !1) as u32 },
        _ => unsafe { psxMemRead32(regs, addr & !3) },
    };
    let sel = (regs.dload_sel ^ 1) as usize;
    regs.dload_reg[sel] = rt as u8;
    regs.dload_val[sel] = if rt != 0 { v } else { 0 };
    if regs.dload_reg[sel ^ 1] == rt as u8 {
        regs.dload_val[sel ^ 1] = 0;
        regs.dload_reg[sel ^ 1] = 0;
    }
    true
}

unsafe fn run_vector(regs: &mut PsxRegisters) -> bool {
    let rec = unsafe { &*(&raw const REC) };
    if unsafe { kameno_config_hle() } == 0
        || rec.env.precise != 0
        || regs.stop != 0
        || regs.pc != 0x8000_0080
        || regs.cpu_in_recursion != 0
        || regs.dload_reg[0] != 0
        || regs.dload_reg[1] != 0
        || ((regs.cp0.r[CP0_CAUSE] >> 2) & 31) != R3000E_SYSCALL
        || (regs.cp0.r[CP0_SR] & (1u32 << 16)) != 0
        || (regs.cp0.r[CP0_DCIC] & (1u32 << 23)) != 0
        || regs.gpr[4].wrapping_sub(1) > 1
    {
        return false;
    }
    let t = (regs.sub_cycle as i64) + (VEC_INSNS as i64) * (regs.sub_cycle_step as i64);
    if (regs
        .cycle
        .wrapping_add((t >> 16) as u32)
        .wrapping_sub(regs.next_interupt) as i32)
        >= 0
    {
        return false;
    }
    let check = regs.bios_branch_check & 0x1fff_ffff;
    if check.wrapping_sub(0x80) < 0x10 || check.wrapping_sub(VEC_HANDLER) <= VEC_HLE - VEC_HANDLER {
        return false;
    }
    let ram = regs.ptrs.psx_m.cast::<u32>();
    let vc = vec_code();
    for (i, &w) in vc.iter().enumerate() {
        if unsafe { *ram.add(0x80 / 4 + i) } != w {
            return false;
        }
    }
    let hc = handler_code();
    for (i, &w) in hc.iter().enumerate() {
        if unsafe { *ram.add((VEC_HANDLER / 4) as usize + i) } != w {
            return false;
        }
    }
    let pcb = unsafe { *ram.add(0x108 / 4) };
    let Some(pcb_off) = ram_range(pcb, 4) else {
        return false;
    };
    let tcb = unsafe { *ram.add((pcb_off / 4) as usize) };
    let Some(tcb_off) = ram_range(tcb.wrapping_add(12), 0x80) else {
        return false;
    };
    if overlap(tcb_off, 0x80, 0x80, 0x10)
        || overlap(tcb_off, 0x80, VEC_HANDLER, VEC_HLE + 4 - VEC_HANDLER)
        || overlap(tcb_off, 0x80, 0x108, 4)
        || overlap(tcb_off, 0x80, pcb_off, 4)
        || rec.page_code[(tcb_off / 4 / PAGE_WORDS) as usize] != 0
        || rec.page_code[((tcb_off + 0x7c) / 4 / PAGE_WORDS) as usize] != 0
    {
        return false;
    }

    // k0 = gpr[26], ra = gpr[31], at = gpr[1], v0 = gpr[2], v1 = gpr[3]
    regs.gpr[26] = tcb.wrapping_add(8);
    let base = (tcb_off / 4) as usize;
    unsafe {
        *ram.add(base + 0x7c / 4 - 1) = regs.gpr[31];
        *ram.add(base) = regs.gpr[1];
        *ram.add(base + 1) = regs.gpr[2];
        *ram.add(base + 2) = regs.gpr[3];
    }
    regs.gpr[3] = regs.cp0.r[CP0_EPC];
    regs.gpr[2] = regs.cp0.r[CP0_CAUSE];
    unsafe { *ram.add(base + 0x80 / 4 - 1) = regs.gpr[3] };
    unsafe { add_insns(regs, VEC_INSNS as i32) };
    regs.pc = VEC_HLE;
    unsafe { exec_hle(regs, (0x3bu32 << 26) | HLEOP_EXCEPTION) };
    true
}

unsafe fn exec_syscall(regs: &mut PsxRegisters) {
    if unsafe { syscall_direct(regs) } {
        unsafe { irq_check(regs) };
    } else {
        unsafe { exec_one(regs) };
    }
    unsafe { run_vector(regs) };
}

unsafe fn exec_hle(regs: &mut PsxRegisters, code: u32) {
    let op = (code & 0x03ff_ffff) as usize;
    debug_assert!(unsafe { REC_DEPTH } == 0);
    let mut fetched = 0u32;
    if unsafe { kameno_config_hle() } != 0
        && op < HLEOP_COUNT
        && (regs.cp0.r[CP0_DCIC] & 0x0180_0000) != 0x0180_0000
        && unsafe { step_begin(regs, &mut fetched, u32::MAX, code) }
    {
        loads_flush(regs);
        if let Some(f) = psxHLEt[op] {
            unsafe { f() };
        }
        regs.branch_seen = R3000A_BRANCH_HLE_RETURN;
    } else {
        unsafe { execIHle(regs, code) };
    }
    unsafe { irq_check(regs) };
}

pub(super) unsafe fn raise_ov(regs: &mut PsxRegisters, slot: bool) {
    let target = unsafe { REC_FAULT.target };
    debug_assert!(ptr::eq(regs, &raw const psxRegs));
    debug_assert!((regs.dload_reg[0] | regs.dload_reg[1]) == 0);
    if slot {
        regs.branch_seen = regs.branching;
    }
    unsafe {
        psxException(
            (R3000E_OV << 2) | ((regs.code & 0x0c00_0000) << 2),
            regs.branching as i32,
            &raw mut regs.cp0,
        );
    }
    regs.branching = R3000A_BRANCH_NONE_OR_EXCEPTION;
    unsafe { psxBranchTest(regs) };
    if slot {
        regs.cp0.r[CP0_TARGET] = target;
        unsafe { psxBranchTest(regs) };
    }
    unsafe { irq_check(regs) };
}

unsafe fn request(regs: &mut PsxRegisters, reason: i32, step: bool) -> *mut u8 {
    if reason == RV32REC_X_SYSCALL {
        unsafe { exec_syscall(regs) };
        return ptr::null_mut();
    }
    if reason == RV32REC_X_HLE
        && let Some(word) = ram_word(regs.pc)
    {
        let code = unsafe { *regs.ptrs.psx_m.cast::<u32>().add(word as usize) };
        if (code >> 26) == 0x3b {
            unsafe { exec_hle(regs, code) };
            return ptr::null_mut();
        }
    }
    if reason == RV32REC_X_COP0 && unsafe { mfc0_direct(regs) } {
        unsafe { irq_check(regs) };
        return ptr::null_mut();
    }
    if reason == RV32REC_X_EXEC || reason == RV32REC_X_GUARD {
        if reason == RV32REC_X_EXEC
            && let Some(word) = ram_word(regs.pc)
        {
            let code = unsafe { *regs.ptrs.psx_m.cast::<u32>().add(word as usize) };
            if (code & 0xfc00_003f) == 0x0c && unsafe { syscall_direct(regs) } {
                unsafe { irq_check(regs) };
                return ptr::null_mut();
            }
        }
        if unsafe { mem_direct(regs) } {
            unsafe { irq_check(regs) };
            return ptr::null_mut();
        }
        if step {
            let body = unsafe { step_body(regs) };
            if !body.is_null() {
                return body;
            }
        } else if unsafe { step_request(regs) } {
            return ptr::null_mut();
        }
    }
    unsafe { exec_one(regs) };
    ptr::null_mut()
}

pub(super) unsafe fn run_request(regs: &mut PsxRegisters, reason: i32) {
    unsafe { request(regs, reason, false) };
}

pub(super) unsafe fn enter(regs: &mut PsxRegisters, body: *mut u8, bud: i32) -> u64 {
    let rec = unsafe { &*(&raw const REC) };
    let slots = unsafe { (&raw const psxRegs).cast::<u8>().cast_mut().sub(RV32REC_SLOTS) };
    let resume = unsafe { resume_slots() };
    let mut keep = core::mem::MaybeUninit::<([u8; RV32REC_SLOTS], [u32; RV32REC_RESUME_WORDS])>::uninit();
    let keep = keep.as_mut_ptr();
    let nested = unsafe { REC_DEPTH } > 0;

    unsafe { rv32rec_gte_q_forget() };
    debug_assert!(
        ptr::eq(regs, &raw const psxRegs),
        "RV32 recompiler: entry with non-psxRegs"
    );
    if nested {
        unsafe {
            ptr::copy_nonoverlapping(slots, (&raw mut (*keep).0).cast::<u8>(), RV32REC_SLOTS);
            ptr::copy_nonoverlapping(resume, (&raw mut (*keep).1).cast::<u32>(), RV32REC_RESUME_WORDS);
        }
    }
    unsafe { REC_DEPTH += 1 };
    if body != unsafe { rec.code.add(rv32rec_resume_body) } {
        unsafe { REC_MOVED = 0 };
    }
    let start = unsafe { kameno_cycles() };
    let entry = if unsafe { REC_CB.left } > 0 {
        rec.enter_cb.unwrap()
    } else {
        rec.enter.unwrap()
    };
    let r = unsafe {
        entry(
            regs,
            body.cast(),
            bud,
            busy_counts(regs, regs.gte_busy_cycle),
            busy_counts(regs, regs.muldiv_busy_cycle),
            tick_s3(regs),
        )
    };
    unsafe { kameno_jit_end(start) };
    unsafe { REC_DEPTH -= 1 };
    if nested {
        unsafe {
            ptr::copy_nonoverlapping((&raw const (*keep).0).cast::<u8>(), slots, RV32REC_SLOTS);
            ptr::copy_nonoverlapping((&raw const (*keep).1).cast::<u32>(), resume, RV32REC_RESUME_WORDS);
        }
    }
    r
}

unsafe fn resume_slots() -> *mut u32 {
    unsafe { (&raw const psxRegs).cast::<u8>().cast_mut().add(RV32REC_RESUME_AT).cast() }
}

struct ReadyLoad {
    pc: u32,
    value: u32,
    previous: u32,
    slot: u8,
    reg: u8,
}

unsafe fn run_code_ready(
    regs: &mut PsxRegisters,
    body: *mut u8,
    cont: Option<&mut u32>,
    ready: Option<&ReadyLoad>,
) -> i32 {
    let rec = unsafe { &*(&raw const REC) };
    let left = unsafe { REC_CB.left };
    unsafe {
        REC_DIRTY = 0;
        budget_set(regs);
        REC_JRC = 0;
        RESUME.valid = 0;
        if body != rec.code.add(rv32rec_resume_body) {
            *resume_slots().add(RV32REC_RESUME_WORDS - 1) = 0;
        }
        RESUME_EPOCH0 = REC_EPOCH;
    }
    let r = unsafe { enter(regs, body, REC_BUDGET) };
    let ret = r as i32;
    let reason = ret >> 1;

    if unsafe { REC_JRC } != 0 {
        let d = unsafe { REC_JRC };
        unsafe { REC_JRC = 0 };
        if reason == RV32REC_X_JUMP || reason == RV32REC_X_JUMPL {
            unsafe { jrc_train(d, regs.pc) };
        }
    }
    if reason == RV32REC_X_GUARD {
        unsafe { t1_fail(REC_T1_FAIL[0], REC_T1_FAIL[1]) };
    }
    if left > 0 {
        let mut n = (left - unsafe { REC_CB.left }) as u32;
        if n != 0 && (ret & 1) != 0 && ((r >> 32) as u32) == (unsafe { REC_CB.last } as u32) {
            n -= 1;
        }
        if let Some(c) = cont {
            *c = n;
        }
        unsafe { REC_CB.left = 0 };
    }
    let done = unsafe { units_in(regs, (r >> 32) as u32) };
    let restored = if let Some(rd) = ready {
        done == 0 && regs.pc == rd.pc && (reason >= RV32REC_X_EXEC || reason == RV32REC_X_DUE)
    } else {
        false
    };
    if restored && let Some(rd) = ready {
        regs.gpr[rd.reg as usize] = rd.previous;
        regs.dload_sel = rd.slot;
        regs.dload_reg[rd.slot as usize] = rd.reg;
        regs.dload_val[rd.slot as usize] = rd.value;
    }
    let token = unsafe { *resume_slots().add(RV32REC_RESUME_WORDS - 1) };
    if reason == RV32REC_X_DUE
        && !restored
        && left <= 0
        && unsafe { REC_DEPTH } == 0
        && unsafe { REC_CALLBACK } == 0
        && unsafe { REC_DIRTY } == 0
        && token != 0
    {
        unsafe {
            RESUME.valid = 1;
            RESUME.token = token;
            RESUME.pc = regs.pc;
            RESUME.cycle = regs.cycle;
            RESUME.sub = regs.sub_cycle;
            RESUME.step = regs.sub_cycle_step;
            RESUME.gte = regs.gte_busy_cycle;
            RESUME.md = regs.muldiv_busy_cycle;
            RESUME.epoch = RESUME_EPOCH0;
        }
    }
    if (ret & 1) != 0 && test_due(regs) {
        unsafe { branch_test(regs) };
    }
    if reason == RV32REC_X_JUMP && regs.bios_funcs_hooked != 0 && (regs.pc & 0x1f_ffff) <= 0xc0 {
        unsafe { psxBiosJumpTest(regs) };
    }
    ret
}

unsafe fn run_code(regs: &mut PsxRegisters, body: *mut u8, cont: Option<&mut u32>) -> i32 {
    unsafe { run_code_ready(regs, body, cont, None) }
}

unsafe fn run_exit(regs: &mut PsxRegisters, ret: i32) {
    let reason = ret >> 1;
    if reason >= RV32REC_X_EXEC {
        unsafe { run_request(regs, reason) };
    } else if reason == RV32REC_X_OV || reason == RV32REC_X_OVBD {
        unsafe { raise_ov(regs, reason == RV32REC_X_OVBD) };
    }
}

unsafe fn run_block(regs: &mut PsxRegisters, body: *mut u8) {
    let ret = unsafe { run_code(regs, body, None) };
    unsafe { run_exit(regs, ret) };
}

pub(super) unsafe fn step_set(pc: u32) -> &'static mut [Step] {
    let idx = 2 * ((((pc >> 2) ^ (pc >> 10)) as usize) & (STEPS / 2 - 1));
    let steps = unsafe { &mut (*(&raw mut REC)).steps };
    &mut steps[idx..idx + 2]
}

unsafe fn step_find(pc: u32) -> Option<usize> {
    let idx = 2 * ((((pc >> 2) ^ (pc >> 10)) as usize) & (STEPS / 2 - 1));
    let steps = unsafe { &(*(&raw const REC)).steps };
    for k in 0..2 {
        if steps[idx + k].valid != 0 && steps[idx + k].pc == pc {
            return Some(idx + k);
        }
    }
    None
}

unsafe fn step_use(slot: usize) {
    let base = slot & !1;
    let steps = unsafe { &mut (*(&raw mut REC)).steps };
    steps[base].recent = u8::from(slot == base);
    steps[base + 1].recent = u8::from(slot == base + 1);
}

unsafe fn run_step(regs: &mut PsxRegisters) -> i32 {
    let rec = unsafe { &mut *(&raw mut REC) };
    let pc = regs.pc;
    let mut body = ptr::null_mut();

    unsafe { link_recover() };
    if (pc & 3) == 0
        && let Some(word) = ram_word(pc)
        && rec.failed == 0
    {
        if let Some(slot) = unsafe { step_find(pc) } {
            body = rec.steps[slot].body;
            unsafe { step_use(slot) };
        } else {
            let mut keep = false;
            body = unsafe { compile_step(pc, word, &mut keep) };
            let base = 2 * ((((pc >> 2) ^ (pc >> 10)) as usize) & (STEPS / 2 - 1));
            let slot = if rec.steps[base].valid != 0
                && (rec.steps[base + 1].valid == 0 || rec.steps[base].recent != 0)
            {
                base + 1
            } else {
                base
            };
            if rec.steps[slot].valid != 0 && !rec.steps[slot].body.is_null() {
                let off = unsafe { rec.steps[slot].body.offset_from(rec.code) } as u32;
                unsafe { retire(span_at(off), false) };
            }
            rec.steps[slot].pc = pc;
            rec.steps[slot].body = body;
            rec.steps[slot].valid = u8::from(keep && rec.failed == 0);
            unsafe { step_use(slot) };
        }
    }
    if body.is_null() || rec.failed != 0 {
        debug_assert!(unsafe { REC_DEPTH } == 0);
        if unsafe { mfc0_direct(regs) } {
            unsafe { irq_check(regs) };
            return -1;
        }
        unsafe {
            execIOne(regs);
            irq_check(regs);
        }
        return -1;
    }
    unsafe { run_code(regs, body, None) }
}

static mut STEP_BUSY_PC: u32 = 1;

unsafe fn step_body(regs: &mut PsxRegisters) -> *mut u8 {
    let rec = unsafe { &mut *(&raw mut REC) };
    let pc = regs.pc;
    unsafe { link_recover() };
    let Some(word) = ram_word(pc) else {
        return ptr::null_mut();
    };
    if (pc & 3) != 0 || pc == unsafe { STEP_BUSY_PC } || rec.failed != 0 {
        return ptr::null_mut();
    }
    let Some(fetch) = regs.ptrs.int_fetch else {
        return ptr::null_mut();
    };
    let fetched = unsafe { fetch(regs, regs.ptrs.mem_rlut, pc) };
    let ram_w = unsafe { *regs.ptrs.psx_m.cast::<u32>().add(word as usize) };
    if fetched != ram_w {
        return ptr::null_mut();
    }
    let slot = if let Some(s) = unsafe { step_find(pc) } {
        s
    } else {
        let mut keep = false;
        let body = unsafe { compile_step(pc, word, &mut keep) };
        let base = 2 * ((((pc >> 2) ^ (pc >> 10)) as usize) & (STEPS / 2 - 1));
        let s = if rec.steps[base].valid != 0
            && (rec.steps[base + 1].valid == 0 || rec.steps[base].recent != 0)
        {
            base + 1
        } else {
            base
        };
        rec.steps[s].pc = pc;
        rec.steps[s].body = body;
        rec.steps[s].valid = u8::from(keep && rec.failed == 0);
        s
    };
    unsafe { step_use(slot) };
    if rec.failed != 0 {
        ptr::null_mut()
    } else {
        rec.steps[slot].body
    }
}

unsafe fn step_request(regs: &mut PsxRegisters) -> bool {
    let prev = unsafe { STEP_BUSY_PC };
    let mut body = unsafe { step_body(regs) };
    if body.is_null() {
        return false;
    }
    loop {
        if unsafe { REC_T1_DROPPING } != 0 && unsafe { REC_DEPTH } == 0 {
            unsafe { t1_drop() };
            if unsafe { REC.failed } != 0 {
                break;
            }
        }
        unsafe { STEP_BUSY_PC = regs.pc };
        let ret = unsafe { run_code(regs, body, None) };
        if (ret & 1) != 0 {
            regs.branch_seen = R3000A_BRANCH_TAKEN;
        }
        body = ptr::null_mut();
        if (ret >> 1) >= RV32REC_X_EXEC {
            body = unsafe { request(regs, ret >> 1, true) };
        } else {
            unsafe { run_exit(regs, ret) };
        }
        if body.is_null() {
            break;
        }
    }
    unsafe { STEP_BUSY_PC = prev };
    true
}

#[inline(always)]
unsafe fn env_check(regs: &PsxRegisters) {
    let rec = unsafe { &mut *(&raw mut REC) };
    if regs.bios_branch_check != rec.env.bios_check {
        rec.env.bios_check = regs.bios_branch_check;
        unsafe { flush_all() };
    }
    let cu2 = ((regs.cp0.r[CP0_SR] >> 30) & 1) as u8;
    if cu2 != rec.env.cu2 {
        rec.env.cu2 = cu2;
        unsafe { flush_all() };
    }
    if rec.env.tick_live != 0 && regs.sub_cycle_step != rec.env.step {
        unsafe { stall_select() };
    }
}

unsafe fn block_at(regs: &PsxRegisters) -> *mut u8 {
    let rec = unsafe { &*(&raw const REC) };
    if unsafe { REC_DEPTH } == 0 {
        if unsafe { REC_T1_DROPPING } != 0 {
            unsafe { t1_drop() };
        }
        unsafe { link_recover() };
        if rec.dead_head != 0 {
            unsafe { drain() };
        }
    }
    let Some(word) = ram_word(regs.pc) else {
        return ptr::null_mut();
    };
    if rec.failed != 0 || (regs.pc & 3) != 0 {
        return ptr::null_mut();
    }
    let code = unsafe { find_block(regs.pc) };
    if !code.is_null() {
        code
    } else if unsafe { warm(regs.pc) } {
        unsafe { compile(regs.pc, word) }
    } else {
        ptr::null_mut()
    }
}

/// Times a block is interpreted before it is translated. Translating costs as much as
/// interpreting a block hundreds of times, and the code a game runs when it changes screens
/// mostly runs once: translating all of it held the game for 0.2 s.
const COLD_RUNS: u32 = 16;

const ARRIVAL_SLOTS: usize = 32768;
#[cfg_attr(target_os = "none", unsafe(link_section = ".bss.psram"))]
static mut ARRIVALS: [u8; ARRIVAL_SLOTS] = [0; ARRIVAL_SLOTS];
/// Blocks that became warm since the counters were last cleared.
static mut WARMED: u32 = 0;

/// For a new game, or after a long play, which would make every new block warm.
pub(super) fn forget_arrivals() {
    // SAFETY: only the emulator task translates.
    unsafe {
        WARMED = 0;
        (*(&raw mut ARRIVALS)).fill(0);
    }
}

/// Counts an arrival at `pc` without a translation; `true` once it is worth translating.
/// Blocks that share a counter are translated sooner.
unsafe fn warm(pc: u32) -> bool {
    let at = (((pc >> 2) ^ (pc >> 17)) as usize) % ARRIVAL_SLOTS;
    // SAFETY: only the emulator task translates.
    unsafe {
        let count = &mut (*(&raw mut ARRIVALS))[at];
        if u32::from(*count) >= COLD_RUNS {
            return true;
        }
        *count += 1;
        if u32::from(*count) == COLD_RUNS {
            WARMED += 1;
            if WARMED == ARRIVAL_SLOTS as u32 / 4 {
                forget_arrivals();
            }
        }
    }
    false
}

unsafe fn interpret_block(regs: &mut PsxRegisters) {
    debug_assert!(unsafe { REC_DEPTH } == 0);
    regs.branch_seen = 0;
    loop {
        unsafe { execI(regs) };
        if regs.branch_seen != 0 || regs.stop != 0 {
            break;
        }
    }
    unsafe { irq_check(regs) };
}

unsafe fn resume_cheap(regs: &PsxRegisters) -> bool {
    let rec = unsafe { &*(&raw const REC) };
    let res = unsafe { &*(&raw const RESUME) };
    res.valid != 0
        && unsafe { REC_DEPTH } == 0
        && unsafe { REC_CALLBACK } == 0
        && rec.failed == 0
        && regs.stop == 0
        && rec.env.precise == 0
        && unsafe { REC_CB.left } <= 0
        && (regs.dload_reg[0] | regs.dload_reg[1]) == 0
        && regs.pc == res.pc
        && regs.cycle == res.cycle
        && regs.sub_cycle == res.sub
        && regs.sub_cycle_step == res.step
        && regs.gte_busy_cycle == res.gte
        && regs.muldiv_busy_cycle == res.md
        && unsafe { REC_EPOCH } == res.epoch
        && unsafe { *resume_slots().add(RV32REC_RESUME_WORDS - 1) } == res.token
}

unsafe fn ready_body(regs: &mut PsxRegisters, ready: &mut ReadyLoad) -> *mut u8 {
    let rec = unsafe { &*(&raw const REC) };
    let sel = regs.dload_sel as usize;
    if regs.dload_reg[sel] == 0
        || regs.dload_reg[sel ^ 1] != 0
        || regs.pc == rec.env.bios_check
        || regs.pc == 0x8000_0080
        || (unsafe { REC_CALLBACK } != 0 && regs.pc == 0x8000_1000)
    {
        return ptr::null_mut();
    }
    let body = unsafe { block_at(regs) };
    if body.is_null() || rec.failed != 0 || unsafe { block_first(body) } != 0 {
        return ptr::null_mut();
    }
    ready.slot = sel as u8;
    ready.reg = regs.dload_reg[sel];
    ready.pc = regs.pc;
    ready.value = regs.dload_val[sel];
    ready.previous = regs.gpr[ready.reg as usize];
    regs.gpr[ready.reg as usize] = ready.value;
    regs.dload_reg[sel] = 0;
    regs.dload_val[sel] = 0;
    regs.dload_sel = (sel ^ 1) as u8;
    body
}

pub(super) unsafe extern "C" fn rec_execute(regs: *mut PsxRegisters) {
    let r = unsafe { &mut *regs };
    let rec = unsafe { &mut *(&raw mut REC) };
    unsafe { RESUME.valid = 0 };
    if rec.enabled == 0 {
        if let Some(f) = unsafe { psxInt.execute } {
            unsafe { f(regs) };
        }
        return;
    }
    while r.stop == 0 {
        if rec.failed != 0 {
            unsafe { flush_all() };
            rec.enabled = 0;
            if let Some(f) = unsafe { psxInt.execute } {
                unsafe { f(regs) };
            }
            return;
        }
        unsafe { env_check(r) };
        if rec.env.precise != 0 && (r.cp0.r[CP0_DCIC] & 0x0180_0000) == 0x0180_0000 {
            unsafe { interpret_block(r) };
            continue;
        }
        if (r.dload_reg[0] | r.dload_reg[1]) != 0 {
            let mut ready = ReadyLoad {
                pc: 0,
                value: 0,
                previous: 0,
                slot: 0,
                reg: 0,
            };
            let code = unsafe { ready_body(r, &mut ready) };
            if !code.is_null() {
                let ret = unsafe { run_code_ready(r, code, None, Some(&ready)) };
                unsafe { run_exit(r, ret) };
            } else {
                let ret = unsafe { run_step(r) };
                unsafe { RESUME.valid = 0 };
                if ret >= 0 {
                    unsafe { run_exit(r, ret) };
                }
            }
            continue;
        }
        if unsafe { RESUME.valid } != 0 && unsafe { resume_cheap(r) } {
            let mut changed = false;
            if unsafe { REC_T1_DROPPING } != 0 {
                unsafe { t1_drop() };
                changed = true;
            }
            unsafe { link_recover() };
            if rec.dead_head != 0 {
                unsafe { drain() };
                changed = true;
            }
            if !changed || unsafe { resume_cheap(r) } {
                unsafe {
                    REC_RESUMES += 1;
                    run_block(r, rec.code.add(rv32rec_resume_body));
                }
                continue;
            }
        }
        unsafe { RESUME.valid = 0 };
        let code = unsafe { block_at(r) };
        if rec.failed != 0 {
            continue;
        }
        if code.is_null() {
            unsafe { interpret_block(r) };
            continue;
        }
        let first = unsafe { block_first(code) };
        if first != 0 {
            unsafe { run_exit(r, first) };
            continue;
        }
        unsafe { run_block(r, code) };
    }
}

unsafe fn run_unit_int(regs: &mut PsxRegisters, caller: i32) -> bool {
    let rec = unsafe { &*(&raw const REC) };
    if rec.enabled != 0
        && rec.failed == 0
        && caller == EXEC_CALLER_HLE
        && rec.env.precise == 0
        && (regs.cp0.r[CP0_DCIC] & (1u32 << 23)) == 0
    {
        return false;
    }
    if let Some(f) = unsafe { psxInt.execute_block } {
        unsafe { f(regs, caller) };
    }
    if rec.enabled != 0 {
        unsafe { irq_check(regs) };
    }
    true
}

unsafe fn run_units(regs: &mut PsxRegisters, max: u32) -> u32 {
    let rec = unsafe { &*(&raw const REC) };
    let mut units = 1u32;
    regs.branch_seen = 0;
    unsafe { REC_CALLBACK += 1 };
    loop {
        let mut ready = ReadyLoad {
            pc: 0,
            value: 0,
            previous: 0,
            slot: 0,
            reg: 0,
        };
        unsafe { env_check(regs) };
        let ret: i32;

        if (regs.dload_reg[0] | regs.dload_reg[1]) != 0 {
            let code = unsafe { ready_body(regs, &mut ready) };
            if code.is_null() {
                let r = unsafe { run_step(regs) };
                if r < 0 {
                    if regs.branch_seen != 0 {
                        break;
                    }
                    continue;
                }
                ret = r;
            } else {
                let first = unsafe { block_first(code) };
                if first != 0 {
                    ret = first;
                } else {
                    let mut cont = 0u32;
                    unsafe {
                        REC_CB.left = if rec.enter_cb.is_some() {
                            (max - units) as i32
                        } else {
                            0
                        };
                        REC_CB.last = tick_s3(regs) as i32;
                    }
                    ret = unsafe { run_code_ready(regs, code, Some(&mut cont), Some(&ready)) };
                    units += cont;
                }
            }
        } else {
            let mut code = unsafe { block_at(regs) };
            if rec.failed != 0 {
                code = ptr::null_mut();
            }
            if code.is_null() {
                if let Some(f) = unsafe { psxInt.execute_block } {
                    unsafe { f(regs, EXEC_CALLER_HLE) };
                }
                unsafe { irq_check(regs) };
                break;
            }
            let first = unsafe { block_first(code) };
            if first != 0 {
                ret = first;
            } else {
                let mut cont = 0u32;
                unsafe {
                    REC_CB.left = if rec.enter_cb.is_some() {
                        (max - units) as i32
                    } else {
                        0
                    };
                    REC_CB.last = tick_s3(regs) as i32;
                }
                ret = unsafe { run_code_ready(regs, code, Some(&mut cont), None) };
                units += cont;
            }
        }

        if (ret & 1) != 0 {
            break;
        }
        let reason = ret >> 1;
        if reason == RV32REC_X_OV || reason == RV32REC_X_OVBD {
            unsafe { raise_ov(regs, reason == RV32REC_X_OVBD) };
            if reason == RV32REC_X_OVBD {
                break;
            }
            continue;
        }
        if reason >= RV32REC_X_EXEC {
            unsafe { run_request(regs, reason) };
            if regs.branch_seen != 0 {
                break;
            }
        }
    }
    unsafe { REC_CALLBACK -= 1 };
    units
}

pub(super) unsafe extern "C" fn rec_execute_block(regs: *mut PsxRegisters, caller: i32) {
    debug_assert!(unsafe { REC_DEPTH } == 0);
    let r = unsafe { &mut *regs };
    if !unsafe { run_unit_int(r, caller) } {
        unsafe { run_units(r, 1) };
    }
}

pub(super) unsafe extern "C" fn rec_execute_blocks(regs: *mut PsxRegisters, n: u32) -> u32 {
    debug_assert!(unsafe { REC_DEPTH } == 0 && n > 0);
    let r = unsafe { &mut *regs };
    let mut done = 0u32;
    loop {
        done += if unsafe { run_unit_int(r, EXEC_CALLER_HLE) } {
            1
        } else {
            unsafe { run_units(r, n - done) }
        };
        if done >= n || unsafe { psxBiosSoftcallEnded() } != 0 {
            break;
        }
    }
    done
}

/// Slow-path retry when a slow path cannot be built or published.
unsafe fn slow_retry(stub: *const u8, frame: *const u32) -> u32 {
    let rec = unsafe { &mut *(&raw mut REC) };
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let mut pc = 0u32;
    let mut pending = 0u32;
    let mut dload = 0u32;
    let mut dword = 0u32;

    unsafe {
        rv32rec_slow_spill(stub.cast(), frame, regs.gpr.as_mut_ptr());
        rv32rec_slow_site(
            stub.cast(),
            &raw mut pc,
            &raw mut pending,
            &raw mut dload,
            &raw mut dword,
        );
    }
    regs.pc = pc;
    if dload != 0 {
        let sel = (regs.dload_sel ^ 1) as usize;
        regs.dload_reg[sel] = dload as u8;
        regs.dload_val[sel] = unsafe { REC_PEND[dword as usize] };
    }
    rec.build_retries += 1;
    0
}

unsafe fn stub_patch(stub: *mut u8, out: *const u8) {
    let rec = unsafe { &mut *(&raw mut REC) };
    let mut w = [0u32; 2];
    let stub_addr = unsafe { code_addr(stub) };
    let out_addr = unsafe { code_addr(out) };
    if rec.env.rvc != 0 {
        unsafe { rv32rec_link_rvc(w.as_mut_ptr().cast(), stub_addr, out_addr) };
    } else {
        unsafe { rv32rec_link(w.as_mut_ptr().cast(), stub_addr, out_addr) };
    }
    unsafe { *stub.add(4).cast::<u32>() = w[1] };
    if !unsafe { publish(stub.add(4).cast(), 4) } {
        rec.failed = 1;
        return;
    }
    unsafe { *stub.cast::<u32>() = w[0] };
    if !unsafe { publish(stub.cast(), 4) } {
        rec.failed = 1;
    }
}

pub(super) unsafe extern "C" fn rec_slow_build(ret: u32, frame: *const u32) -> u32 {
    let rec = unsafe { &mut *(&raw mut REC) };
    let stub = unsafe { rec.code.add(ret.wrapping_sub(4).wrapping_sub(rec.code_addr) as usize) };
    let owner = unsafe { span_at(stub.offset_from(rec.code) as u32) };
    debug_assert!(unsafe { REC_DEPTH } > 0);

    if rec.failed != 0 || unsafe { *stub.add(4).cast::<u32>() } != RV32_NOP_WORD {
        return unsafe { slow_retry(stub, frame) };
    }
    let o_kind = unsafe { (*rec.spans.add(owner as usize)).kind };
    let o_region = unsafe { (*rec.spans.add(owner as usize)).region as u32 };
    let mut f = 0u32;
    if (o_kind == SP_BLOCK || o_kind == SP_STEP) && rec.span_free_n >= 2 {
        if o_region == rec.region
            && (unsafe { rec.build_ptr.offset_from(rec.code_ptr) } as usize) > RV32REC_SLOW_MAX
        {
            f = rec.cursor as u32;
        } else {
            f = unsafe { bin_fit(o_region as i32, RV32REC_SLOW_MAX as u32) };
        }
    }
    if f != 0 {
        let mut e = rec.env;
        e.copy = unsafe { region_copy(o_region) };
        let sp = unsafe { &*rec.spans.add(f as usize) };
        let top = unsafe { rec.code.add((sp.start + sp.size) as usize) };
        let n = unsafe {
            rv32rec_slow_build(
                top.sub(RV32REC_SLOW_MAX).cast(),
                RV32REC_SLOW_MAX,
                &raw const e,
                stub.cast(),
            )
        };
        if n == 0 {
            return unsafe { slow_retry(stub, frame) };
        }
        let m = (n + 3) & !3usize;
        let out = unsafe { top.sub(m) };
        let n2 = unsafe { rv32rec_slow_build(out.cast(), m, &raw const e, stub.cast()) };
        if n2 == 0 {
            return unsafe { slow_retry(stub, frame) };
        }
        let c = if f != rec.cursor as u32 {
            unsafe { bin_del(f) };
            let c = unsafe { carve(f, m as u32, true) };
            if c != f {
                unsafe { bin_put(f) };
            }
            rec.child_holes += 1;
            c
        } else {
            let c = unsafe { carve(f, m as u32, true) };
            unsafe { cursor_sync() };
            c
        };
        let o_child = unsafe { (*rec.spans.add(owner as usize)).child };
        let cs = unsafe { &mut *rec.spans.add(c as usize) };
        cs.kind = SP_CHILD;
        cs.pc = 0;
        cs.child = o_child;
        unsafe { (*rec.spans.add(owner as usize)).child = c as u16 };
        rec.used += m as u32;
        if !unsafe { publish(out.cast(), n2) } {
            rec.failed = 1;
            return unsafe { slow_retry(stub, frame) };
        }
        unsafe { stub_patch(stub, out) };
        rec.builds += 1;
        rec.build_bytes += n2 as u32;
        return unsafe { code_addr(out) };
    }
    let depth = unsafe { REC_DEPTH } as u32;
    if depth > rec.scratch_slots {
        return unsafe { slow_retry(stub, frame) };
    }
    let out = unsafe { rec.scratch.add((depth as usize - 1) * RV32REC_SLOW_MAX) };
    let n = unsafe { rv32rec_slow_build(out.cast(), RV32REC_SLOW_MAX, &raw const rec.env, stub.cast()) };
    if n == 0 {
        return unsafe { slow_retry(stub, frame) };
    }
    if !unsafe { publish(out.cast(), n) } {
        rec.failed = 1;
        return unsafe { slow_retry(stub, frame) };
    }
    rec.build_fallbacks += 1;
    unsafe { code_addr(out) }
}
