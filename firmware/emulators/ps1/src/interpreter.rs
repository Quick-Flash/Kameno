// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2007 Ryan Schultz, PCSX-df Team, PCSX team
// Copyright (C) 2023 notaz

//! PlayStation R3000A CPU interpreter (`psxinterpreter.h`).
//!
//! Replaces `core/libpcsxcore/psxinterpreter.c` with matching C ABI symbols.

use core::ffi::c_void;

use crate::bios::hle::psxHLEt;
use crate::gte::{CTC2, MFC2, MTC2, gteCheckStall, gteDispatch};
use crate::mem::{
    psxMemOnIsolate, psxMemRead8, psxMemRead16, psxMemRead32, psxMemWrite8, psxMemWrite16,
    psxMemWrite32,
};
use crate::r3000a::{psxBiosJumpTest, psxBranchTest, psxCpu, psxException};
use crate::regs::{CP0_CAUSE, CP0_EPC, CP0_SR, PsxRegisters, R3000Acpu, psxRegs};

const PSXM_SHIFT: u32 = 19;
const INVALID_PTR_VAL: usize = !0usize;

// CP0 register indices not already in `regs.rs`.
const CP0_BPC: usize = 3;
const CP0_BDA: usize = 5;
const CP0_TARGET: usize = 6;
const CP0_DCIC: usize = 7;
const CP0_BADVADDR: usize = 8;
const CP0_BDAM: usize = 9;
const CP0_BPCM: usize = 11;

// `enum R3000Aexception` (`r3000a.h`).
const R3000E_ADEL: u32 = 4;
const R3000E_ADES: u32 = 5;
const R3000E_IBE: u32 = 6;
const R3000E_DBE: u32 = 7;
const R3000E_SYSCALL: u32 = 8;
const R3000E_BP: u32 = 9;
const R3000E_RI: u32 = 10;
const R3000E_CPU: u32 = 11;
const R3000E_OV: u32 = 12;

// `enum R3000Abdt` (`r3000a.h`).
const R3000A_BRANCH_NONE_OR_EXCEPTION: u8 = 0;
const R3000A_BRANCH_HLE_RETURN: u8 = 1;
const R3000A_BRANCH_NOT_TAKEN: u8 = 2;
const R3000A_BRANCH_TAKEN: u8 = 3;

// `enum R3000Anote` (`r3000a.h`).
const R3000ACPU_NOTIFY_CACHE_ISOLATED: i32 = 0;
const R3000ACPU_NOTIFY_BEFORE_SAVE: i32 = 2;
const R3000ACPU_NOTIFY_AFTER_LOAD: i32 = 3;
const R3000ACPU_NOTIFY_AFTER_LOAD_STATE: i32 = 4;

type OpFn = unsafe fn(&mut PsxRegisters, u32);
type FetchFn = unsafe extern "C" fn(*mut PsxRegisters, *const usize, u32) -> u32;

unsafe extern "C" {
    fn kameno_config_hle() -> i32;
    fn kameno_config_precise_exceptions() -> i32;
    fn kameno_config_disable_stalls() -> i32;
    fn kameno_config_icache_emulation() -> i32;
    fn kameno_config_cycle_multiplier() -> i32;
}

#[derive(Clone, Copy)]
#[repr(C)]
struct CacheEntry {
    tag: u32,
    data: [u32; 4],
}

#[cfg_attr(target_os = "none", unsafe(link_section = ".bss.psram"))]
static mut ICACHE: [CacheEntry; 256] = [CacheEntry {
    tag: 0,
    data: [0; 4],
}; 256];

static mut PSX_BSC: [OpFn; 64] = [
    psx_special, psx_regimm, psx_j, psx_jal, psx_beq, psx_bne, psx_blez, psx_bgtz,
    psx_addi, psx_addiu, psx_slti, psx_sltiu, psx_andi, psx_ori, psx_xori, psx_lui,
    psx_cop0, psx_copd, psx_cop2, psx_copd, psx_null, psx_null, psx_null, psx_null,
    psx_null, psx_null, psx_null, psx_null, psx_null, psx_null, psx_null, psx_null,
    psx_lb, psx_lh, psx_lwl, psx_lw, psx_lbu, psx_lhu, psx_lwr, psx_null,
    psx_sb, psx_sh, psx_swl, psx_sw, psx_null, psx_null, psx_swr, psx_null,
    psx_lwcx, psx_lwcx, gte_lwc2, psx_lwcx, psx_null, psx_null, psx_null, psx_null,
    psx_swcx, psx_swcx, gte_swc2, psx_hle, psx_null, psx_null, psx_null, psx_null,
];

static mut PSX_SPC: [OpFn; 64] = [
    psx_sll, psx_null, psx_srl, psx_sra, psx_sllv, psx_null, psx_srlv, psx_srav,
    psx_jr, psx_jalr, psx_null, psx_null, psx_syscall, psx_break, psx_null, psx_null,
    psx_mfhi, psx_mthi, psx_mflo, psx_mtlo, psx_null, psx_null, psx_null, psx_null,
    psx_mult, psx_multu, psx_div, psx_divu, psx_null, psx_null, psx_null, psx_null,
    psx_add, psx_addu, psx_sub, psx_subu, psx_and, psx_or, psx_xor, psx_nor,
    psx_null, psx_null, psx_slt, psx_sltu, psx_null, psx_null, psx_null, psx_null,
    psx_null, psx_null, psx_null, psx_null, psx_null, psx_null, psx_null, psx_null,
    psx_null, psx_null, psx_null, psx_null, psx_null, psx_null, psx_null, psx_null,
];

// Instruction field decoders
#[inline(always)] fn f_op(code: u32) -> usize { (code >> 26) as usize }
#[inline(always)] fn f_funct(code: u32) -> usize { (code & 0x3f) as usize }
#[inline(always)] fn f_rd(code: u32) -> u32 { (code >> 11) & 0x1f }
#[inline(always)] fn f_rt(code: u32) -> u32 { (code >> 16) & 0x1f }
#[inline(always)] fn f_rs(code: u32) -> u32 { (code >> 21) & 0x1f }
#[inline(always)] fn f_sa(code: u32) -> u32 { (code >> 6) & 0x1f }
#[inline(always)] fn f_imm(code: u32) -> i32 { i32::from(code as i16) }
#[inline(always)] fn f_immu(code: u32) -> u32 { code & 0xffff }
#[inline(always)] fn f_target(code: u32) -> u32 { code & 0x03ff_ffff }

#[inline(always)]
fn jump_target(regs: &PsxRegisters, code: u32) -> u32 {
    (f_target(code) << 2).wrapping_add(regs.pc & 0xf000_0000)
}

#[inline(always)]
fn branch_target(regs: &PsxRegisters, code: u32) -> u32 {
    regs.pc.wrapping_add((f_imm(code) << 2) as u32)
}

#[inline(always)]
fn ob(regs: &PsxRegisters, code: u32) -> u32 {
    regs.gpr[f_rs(code) as usize].wrapping_add(f_imm(code) as u32)
}

#[inline(always)]
fn is_branch(c: u32) -> bool {
    let op = c >> 26;
    (1..=7).contains(&op) || (c & 0xfc00_003e) == 8
}

// Load delay handling
#[inline(always)]
fn do_load(regs: &mut PsxRegisters, r: u32, val: u32) {
    let sel = usize::from(regs.dload_sel ^ 1);
    regs.dload_reg[sel] = r as u8;
    regs.dload_val[sel] = if r != 0 { val } else { 0 };
    if u32::from(regs.dload_reg[sel ^ 1]) == r {
        regs.dload_val[sel ^ 1] = 0;
        regs.dload_reg[sel ^ 1] = 0;
    }
}

#[inline(always)]
fn dload_rt(regs: &mut PsxRegisters, r: u32, val: u32) {
    let sel = usize::from(regs.dload_sel);
    if u32::from(regs.dload_reg[sel]) == r {
        regs.dload_val[sel] = 0;
        regs.dload_reg[sel] = 0;
    }
    regs.gpr[r as usize] = if r != 0 { val } else { 0 };
}

#[inline(always)]
fn dload_step(regs: &mut PsxRegisters) {
    let sel = usize::from(regs.dload_sel);
    let r = usize::from(regs.dload_reg[sel]);
    regs.gpr[r] = regs.dload_val[sel];
    regs.dload_val[sel] = 0;
    regs.dload_reg[sel] = 0;
    regs.dload_sel ^= 1;
}

#[inline(always)]
fn dload_flush(regs: &mut PsxRegisters) {
    regs.gpr[usize::from(regs.dload_reg[0])] = regs.dload_val[0];
    regs.gpr[usize::from(regs.dload_reg[1])] = regs.dload_val[1];
    regs.dload_val = [0, 0];
    regs.dload_reg = [0, 0];
}

#[inline(always)]
fn dload_clear(regs: &mut PsxRegisters) {
    regs.dload_val = [0, 0];
    regs.dload_reg = [0, 0];
    regs.dload_sel = 0;
}

#[inline(always)]
fn set_link(regs: &mut PsxRegisters, r: u32) {
    let pc_next = regs.pc.wrapping_add(4);
    dload_rt(regs, r, pc_next);
}

#[inline(always)]
fn add_cycle(regs: &mut PsxRegisters) {
    regs.sub_cycle = regs.sub_cycle.wrapping_add(regs.sub_cycle_step);
    regs.cycle = regs.cycle.wrapping_add(regs.sub_cycle >> 16);
    regs.sub_cycle &= 0xffff;
}

// Exceptions and debug breakpoints
unsafe fn int_exception(regs: &mut PsxRegisters, pc: u32, cause: u32) {
    dload_flush(regs);
    regs.pc = pc;
    unsafe { psxException(cause, i32::from(regs.branching), &raw mut regs.cp0) };
    regs.branching = R3000A_BRANCH_NONE_OR_EXCEPTION;
    unsafe { psxBranchTest(regs) };
}

unsafe fn int_exception_insn(regs: &mut PsxRegisters, cause: u32) {
    let c = cause | ((regs.code & 0x0c00_0000) << 2);
    unsafe { int_exception(regs, regs.pc.wrapping_sub(4), c) };
}

#[inline(never)]
unsafe fn int_exception_reserved_insn(regs: &mut PsxRegisters) {
    unsafe { int_exception_insn(regs, R3000E_RI << 2) };
}

#[inline(always)]
fn dbr_abit(dc: u32, a: u32) -> bool {
    (dc & (1u32 << (29 + ((a >> 31) ^ 1)))) != 0
}

#[inline(always)]
fn dbr_en_exec(dc: u32, a: u32) -> bool {
    (dc & 0x0180_0000) == 0x0180_0000 && dbr_abit(dc, a)
}

#[inline(always)]
fn dbr_en_ld(dc: u32, a: u32) -> bool {
    (dc & 0x0680_0000) == 0x0680_0000 && dbr_abit(dc, a)
}

#[inline(always)]
fn dbr_en_st(dc: u32, a: u32) -> bool {
    (dc & 0x0a80_0000) == 0x0a80_0000 && dbr_abit(dc, a)
}

fn int_exception_debug_bp(regs: &mut PsxRegisters, pc: u32) {
    dload_flush(regs);
    let branching = u32::from(regs.branching);
    let cp0 = &mut regs.cp0;
    cp0.r[CP0_CAUSE] &= 0x300;
    cp0.r[CP0_CAUSE] |= (branching << 30) | (R3000E_BP << 2);
    cp0.r[CP0_SR] = (cp0.r[CP0_SR] & !0x3f) | ((cp0.r[CP0_SR] & 0x0f) << 2);
    cp0.r[CP0_EPC] = if branching != 0 { pc.wrapping_sub(4) } else { pc };
    regs.pc = 0x8000_0040;
}

#[inline(always)]
fn exec_break_check(regs: &mut PsxRegisters, pc: u32) -> bool {
    let dcic = regs.cp0.r[CP0_DCIC];
    if dbr_en_exec(dcic, pc) && ((pc ^ regs.cp0.r[CP0_BPC]) & regs.cp0.r[CP0_BPCM]) == 0 {
        regs.cp0.r[CP0_DCIC] |= 0x03;
        if (regs.cp0.r[CP0_DCIC] & (1u32 << 31)) != 0 {
            int_exception_debug_bp(regs, pc);
            return true;
        }
    }
    false
}

#[inline(always)]
fn bus_locked_addr(a: u32) -> bool {
    (0x2000_0000..0x8000_0000).contains(&a) || (0xc000_0000..0xfffe_0000).contains(&a)
}

#[inline(always)]
unsafe fn check_ld(regs: &mut PsxRegisters, addr: u32, m: u32) -> bool {
    let mut bp_exception = 0u32;
    let dcic = regs.cp0.r[CP0_DCIC];
    if dbr_en_ld(dcic, addr) && ((addr ^ regs.cp0.r[CP0_BDA]) & regs.cp0.r[CP0_BDAM]) == 0 {
        regs.cp0.r[CP0_DCIC] |= 0x0d;
        bp_exception = regs.cp0.r[CP0_DCIC] >> 31;
    }
    if (addr & m) != 0 {
        regs.cp0.r[CP0_BADVADDR] = addr;
        unsafe { int_exception_insn(regs, R3000E_ADEL << 2) };
        return false;
    }
    if bp_exception != 0 {
        let pc = regs.pc.wrapping_sub(4);
        int_exception_debug_bp(regs, pc);
        return false;
    }
    if bus_locked_addr(addr) {
        let pc = regs.pc.wrapping_sub(4);
        unsafe { int_exception(regs, pc, R3000E_DBE << 2) };
        return false;
    }
    true
}

#[inline(always)]
unsafe fn check_st(regs: &mut PsxRegisters, addr: u32, m: u32) -> bool {
    let mut bp_exception = 0u32;
    let dcic = regs.cp0.r[CP0_DCIC];
    if dbr_en_st(dcic, addr) && ((addr ^ regs.cp0.r[CP0_BDA]) & regs.cp0.r[CP0_BDAM]) == 0 {
        regs.cp0.r[CP0_DCIC] |= 0x15;
        bp_exception = regs.cp0.r[CP0_DCIC] >> 31;
    }
    if (addr & m) != 0 {
        regs.cp0.r[CP0_BADVADDR] = addr;
        unsafe { int_exception_insn(regs, R3000E_ADES << 2) };
        return false;
    }
    if bp_exception != 0 {
        let pc = regs.pc.wrapping_sub(4);
        int_exception_debug_bp(regs, pc);
        return false;
    }
    if bus_locked_addr(addr) {
        let pc = regs.pc.wrapping_sub(4);
        unsafe { int_exception(regs, pc, R3000E_DBE << 2) };
        return false;
    }
    true
}

// Memory fetchers
#[inline(always)]
unsafe fn psxm_lut(mem_rlut: *const usize, mem: u32) -> Option<*const u32> {
    if mem_rlut.is_null() {
        return None;
    }
    let base = unsafe { *mem_rlut.add((mem >> PSXM_SHIFT) as usize) };
    if base != INVALID_PTR_VAL {
        Some(base.wrapping_add(mem as usize) as *const u32)
    } else {
        None
    }
}

/// Get an opcode without triggering exceptions or affecting cache.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn intFakeFetch(pc: u32) -> u32 {
    let rlut = unsafe { (*(&raw const psxRegs)).ptrs.mem_rlut };
    match unsafe { psxm_lut(rlut, pc & !3) } {
        Some(p) => u32::from_le(unsafe { *p }),
        None => 0,
    }
}

unsafe extern "C" fn fetch_no_cache(
    regs: *mut PsxRegisters,
    mem_rlut: *const usize,
    pc: u32,
) -> u32 {
    match unsafe { psxm_lut(mem_rlut, pc & !3) } {
        Some(p) => u32::from_le(unsafe { *p }),
        None => {
            unsafe { int_exception(&mut *regs, pc, R3000E_IBE << 2) };
            0
        }
    }
}

unsafe extern "C" fn fetch_icache(
    regs: *mut PsxRegisters,
    mem_rlut: *const usize,
    pc: u32,
) -> u32 {
    if pc < 0xa000_0000 {
        let entry = unsafe { &mut (*(&raw mut ICACHE))[((pc & 0xff0) >> 4) as usize] };
        if ((entry.tag ^ pc) & 0xffff_fff0) != 0 || pc < entry.tag {
            let Some(code) = (unsafe { psxm_lut(mem_rlut, pc & !0x0f) }) else {
                unsafe { int_exception(&mut *regs, pc, R3000E_IBE << 2) };
                return 0;
            };
            entry.tag = pc;
            let start = ((pc & 0x0c) >> 2) as usize;
            for (i, slot) in entry.data[start..4].iter_mut().enumerate() {
                *slot = u32::from_le(unsafe { *code.add(start + i) });
            }
        }
        return entry.data[((pc & 0x0f) >> 2) as usize];
    }
    unsafe { fetch_no_cache(regs, mem_rlut, pc) }
}

fn invalidate_icache() {
    unsafe {
        (&raw mut ICACHE)
            .cast::<u8>()
            .write_bytes(0xff, core::mem::size_of::<[CacheEntry; 256]>());
    }
}

// Branching and branch-in-delay-slot handling
fn psx_branch_no_delay(regs: &mut PsxRegisters, tar1: u32, code: u32) -> (u32, bool) {
    let rs = regs.gpr[f_rs(code) as usize];
    let rt_val = regs.gpr[f_rt(code) as usize];
    let off = (f_imm(code) << 2) as u32;
    match f_op(code) {
        0x00 => match f_funct(code) {
            0x08 => return (rs, true),
            0x09 => {
                let rd = f_rd(code);
                if rd != 0 {
                    regs.gpr[rd as usize] = tar1.wrapping_add(4);
                }
                return (rs, true);
            }
            _ => {}
        },
        0x01 => {
            let rt = f_rt(code);
            match rt {
                0x10 => {
                    regs.gpr[31] = tar1.wrapping_add(4);
                    if (rs as i32) < 0 {
                        return (tar1.wrapping_add(off), true);
                    }
                }
                0x11 => {
                    regs.gpr[31] = tar1.wrapping_add(4);
                    if (rs as i32) >= 0 {
                        return (tar1.wrapping_add(off), true);
                    }
                }
                _ => {
                    if (rt & 1) != 0 {
                        if (rs as i32) >= 0 {
                            return (tar1.wrapping_add(off), true);
                        }
                    } else if (rs as i32) < 0 {
                        return (tar1.wrapping_add(off), true);
                    }
                }
            }
        }
        0x02 => return ((tar1 & 0xf000_0000).wrapping_add(f_target(code) << 2), true),
        0x03 => {
            regs.gpr[31] = tar1.wrapping_add(4);
            return ((tar1 & 0xf000_0000).wrapping_add(f_target(code) << 2), true);
        }
        0x04 => {
            if (rs as i32) == (rt_val as i32) {
                return (tar1.wrapping_add(off), true);
            }
        }
        0x05 => {
            if (rs as i32) != (rt_val as i32) {
                return (tar1.wrapping_add(off), true);
            }
        }
        0x06 => {
            if (rs as i32) <= 0 {
                return (tar1.wrapping_add(off), true);
            }
        }
        0x07 if (rs as i32) > 0 => {
            return (tar1.wrapping_add(off), true);
        }
        _ => {}
    }
    (tar1, false)
}

unsafe fn psx_do_delay_branch(regs: &mut PsxRegisters, mut tar1: u32, code1: u32) {
    let (mut tar2, mut taken) = psx_branch_no_delay(regs, tar1, code1);
    regs.pc = tar1;
    if !taken {
        return;
    }
    let fetch = regs.ptrs.int_fetch.unwrap_or(fetch_no_cache);
    for _ in 0..8 {
        let code = unsafe { fetch(regs, regs.ptrs.mem_rlut, tar1) };
        regs.code = code;
        add_cycle(regs);
        if !is_branch(code) {
            dload_step(regs);
            let op = unsafe { (*(&raw const PSX_BSC))[f_op(code)] };
            unsafe { op(regs, code) };
            regs.pc = tar2;
            return;
        }
        (tar1, taken) = psx_branch_no_delay(regs, tar2, code);
        regs.pc = tar2;
        if !taken {
            return;
        }
        core::mem::swap(&mut tar1, &mut tar2);
    }
}

unsafe fn do_branch(regs: &mut PsxRegisters, tar: u32, taken: u8) {
    regs.branch_seen = taken;
    regs.branching = taken;
    let pc_final = if taken == R3000A_BRANCH_TAKEN {
        tar
    } else {
        regs.pc.wrapping_add(4)
    };

    let pc = regs.pc;
    regs.pc = pc.wrapping_add(4);
    let fetch = regs.ptrs.int_fetch.unwrap_or(fetch_no_cache);
    let code = unsafe { fetch(regs, regs.ptrs.mem_rlut, pc) };
    regs.code = code;

    add_cycle(regs);

    if is_branch(code) {
        regs.pc = pc;
        if taken == R3000A_BRANCH_TAKEN {
            unsafe { psx_do_delay_branch(regs, tar, code) };
        }
        regs.branching = 0;
        unsafe { psxBranchTest(regs) };
        return;
    }

    dload_step(regs);
    let op = unsafe { (*(&raw const PSX_BSC))[f_op(code)] };
    unsafe { op(regs, code) };

    if regs.branching != R3000A_BRANCH_NONE_OR_EXCEPTION {
        regs.pc = pc_final;
    } else {
        regs.cp0.r[CP0_TARGET] = pc_final;
    }
    regs.branching = 0;

    unsafe { psxBranchTest(regs) };
}

unsafe fn do_branch_reg(regs: &mut PsxRegisters, tar: u32) {
    unsafe { do_branch(regs, tar & !3, R3000A_BRANCH_TAKEN) };
}

unsafe fn do_branch_reg_e(regs: &mut PsxRegisters, tar: u32) {
    let dcic = regs.cp0.r[CP0_DCIC];
    if dbr_en_exec(dcic, tar) && ((tar ^ regs.cp0.r[CP0_BPC]) & regs.cp0.r[CP0_BPCM]) == 0 {
        regs.cp0.r[CP0_DCIC] |= 0x03;
    }
    if (tar & 3) != 0 {
        regs.cp0.r[CP0_BADVADDR] = tar;
        unsafe { int_exception(regs, tar, R3000E_ADEL << 2) };
        return;
    }
    unsafe { do_branch(regs, tar, R3000A_BRANCH_TAKEN) };
}

// Overflowing arithmetic helpers
unsafe fn add_exc(regs: &mut PsxRegisters, rt: u32, a1: i32, a2: i32) {
    let (val, ov) = a1.overflowing_add(a2);
    if ov {
        unsafe { int_exception_insn(regs, R3000E_OV << 2) };
        return;
    }
    dload_rt(regs, rt, val as u32);
}

unsafe fn sub_exc(regs: &mut PsxRegisters, rt: u32, a1: i32, a2: i32) {
    let (val, ov) = a1.overflowing_sub(a2);
    if ov {
        unsafe { int_exception_insn(regs, R3000E_OV << 2) };
        return;
    }
    dload_rt(regs, rt, val as u32);
}

// Arithmetic with immediate operand
unsafe fn psx_addi(regs: &mut PsxRegisters, code: u32) {
    unsafe { add_exc(regs, f_rt(code), regs.gpr[f_rs(code) as usize] as i32, f_imm(code)) };
}
unsafe fn psx_addiu(regs: &mut PsxRegisters, code: u32) {
    let v = regs.gpr[f_rs(code) as usize].wrapping_add(f_imm(code) as u32);
    dload_rt(regs, f_rt(code), v);
}
unsafe fn psx_andi(regs: &mut PsxRegisters, code: u32) {
    dload_rt(regs, f_rt(code), regs.gpr[f_rs(code) as usize] & f_immu(code));
}
unsafe fn psx_ori(regs: &mut PsxRegisters, code: u32) {
    dload_rt(regs, f_rt(code), regs.gpr[f_rs(code) as usize] | f_immu(code));
}
unsafe fn psx_xori(regs: &mut PsxRegisters, code: u32) {
    dload_rt(regs, f_rt(code), regs.gpr[f_rs(code) as usize] ^ f_immu(code));
}
unsafe fn psx_slti(regs: &mut PsxRegisters, code: u32) {
    dload_rt(regs, f_rt(code), u32::from((regs.gpr[f_rs(code) as usize] as i32) < f_imm(code)));
}
unsafe fn psx_sltiu(regs: &mut PsxRegisters, code: u32) {
    dload_rt(regs, f_rt(code), u32::from(regs.gpr[f_rs(code) as usize] < (f_imm(code) as u32)));
}

// Register arithmetic
unsafe fn psx_add(regs: &mut PsxRegisters, code: u32) {
    unsafe {
        add_exc(
            regs,
            f_rd(code),
            regs.gpr[f_rs(code) as usize] as i32,
            regs.gpr[f_rt(code) as usize] as i32,
        );
    }
}
unsafe fn psx_sub(regs: &mut PsxRegisters, code: u32) {
    unsafe {
        sub_exc(
            regs,
            f_rd(code),
            regs.gpr[f_rs(code) as usize] as i32,
            regs.gpr[f_rt(code) as usize] as i32,
        );
    }
}
unsafe fn psx_addu(regs: &mut PsxRegisters, code: u32) {
    let v = regs.gpr[f_rs(code) as usize].wrapping_add(regs.gpr[f_rt(code) as usize]);
    dload_rt(regs, f_rd(code), v);
}
unsafe fn psx_subu(regs: &mut PsxRegisters, code: u32) {
    let v = regs.gpr[f_rs(code) as usize].wrapping_sub(regs.gpr[f_rt(code) as usize]);
    dload_rt(regs, f_rd(code), v);
}
unsafe fn psx_and(regs: &mut PsxRegisters, code: u32) {
    dload_rt(regs, f_rd(code), regs.gpr[f_rs(code) as usize] & regs.gpr[f_rt(code) as usize]);
}
unsafe fn psx_or(regs: &mut PsxRegisters, code: u32) {
    dload_rt(regs, f_rd(code), regs.gpr[f_rs(code) as usize] | regs.gpr[f_rt(code) as usize]);
}
unsafe fn psx_xor(regs: &mut PsxRegisters, code: u32) {
    dload_rt(regs, f_rd(code), regs.gpr[f_rs(code) as usize] ^ regs.gpr[f_rt(code) as usize]);
}
unsafe fn psx_nor(regs: &mut PsxRegisters, code: u32) {
    dload_rt(regs, f_rd(code), !(regs.gpr[f_rs(code) as usize] | regs.gpr[f_rt(code) as usize]));
}
unsafe fn psx_slt(regs: &mut PsxRegisters, code: u32) {
    let v = u32::from((regs.gpr[f_rs(code) as usize] as i32) < (regs.gpr[f_rt(code) as usize] as i32));
    dload_rt(regs, f_rd(code), v);
}
unsafe fn psx_sltu(regs: &mut PsxRegisters, code: u32) {
    let v = u32::from(regs.gpr[f_rs(code) as usize] < regs.gpr[f_rt(code) as usize]);
    dload_rt(regs, f_rd(code), v);
}

// Mult / Div
unsafe fn psx_div(regs: &mut PsxRegisters, code: u32) {
    let rs = regs.gpr[f_rs(code) as usize];
    let rt = regs.gpr[f_rt(code) as usize];
    if rt == 0 {
        regs.gpr[33] = rs;
        regs.gpr[32] = if (rs & 0x8000_0000) != 0 { 1 } else { 0xffff_ffff };
    } else if rs == 0x8000_0000 && rt == 0xffff_ffff {
        regs.gpr[32] = 0x8000_0000;
        regs.gpr[33] = 0;
    } else {
        regs.gpr[32] = ((rs as i32) / (rt as i32)) as u32;
        regs.gpr[33] = ((rs as i32) % (rt as i32)) as u32;
    }
}

unsafe fn psx_div_stall(regs: &mut PsxRegisters, code: u32) {
    regs.muldiv_busy_cycle = regs.cycle.wrapping_add(37);
    unsafe { psx_div(regs, code) };
}

unsafe fn psx_divu(regs: &mut PsxRegisters, code: u32) {
    let rs = regs.gpr[f_rs(code) as usize];
    let rt = regs.gpr[f_rt(code) as usize];
    if let Some(q) = rs.checked_div(rt) {
        regs.gpr[32] = q;
        regs.gpr[33] = rs % rt;
    } else {
        regs.gpr[32] = 0xffff_ffff;
        regs.gpr[33] = rs;
    }
}

unsafe fn psx_divu_stall(regs: &mut PsxRegisters, code: u32) {
    regs.muldiv_busy_cycle = regs.cycle.wrapping_add(37);
    unsafe { psx_divu(regs, code) };
}

unsafe fn psx_mult(regs: &mut PsxRegisters, code: u32) {
    let res = (i64::from(regs.gpr[f_rs(code) as usize] as i32)
        * i64::from(regs.gpr[f_rt(code) as usize] as i32)) as u64;
    regs.gpr[32] = res as u32;
    regs.gpr[33] = (res >> 32) as u32;
}

unsafe fn psx_mult_stall(regs: &mut PsxRegisters, code: u32) {
    let rs = regs.gpr[f_rs(code) as usize];
    let lz = ((rs ^ ((rs as i32) >> 21) as u32) | 1).leading_zeros();
    let c = 7u32.wrapping_add(2u32.wrapping_sub(lz / 11).wrapping_mul(4));
    regs.muldiv_busy_cycle = regs.cycle.wrapping_add(c);
    unsafe { psx_mult(regs, code) };
}

unsafe fn psx_multu(regs: &mut PsxRegisters, code: u32) {
    let res = u64::from(regs.gpr[f_rs(code) as usize]) * u64::from(regs.gpr[f_rt(code) as usize]);
    regs.gpr[32] = res as u32;
    regs.gpr[33] = (res >> 32) as u32;
}

unsafe fn psx_multu_stall(regs: &mut PsxRegisters, code: u32) {
    let rs = regs.gpr[f_rs(code) as usize];
    let lz = (rs | 1).leading_zeros();
    let c = 7u32.wrapping_add(2u32.wrapping_sub(lz / 11).wrapping_mul(4));
    regs.muldiv_busy_cycle = regs.cycle.wrapping_add(c);
    unsafe { psx_multu(regs, code) };
}

// Branches
#[inline(always)]
fn br_cond(c: bool) -> u8 {
    if c {
        R3000A_BRANCH_TAKEN
    } else {
        R3000A_BRANCH_NOT_TAKEN
    }
}

unsafe fn psx_bgez(regs: &mut PsxRegisters, code: u32) {
    let taken = br_cond((regs.gpr[f_rs(code) as usize] as i32) >= 0);
    unsafe { do_branch(regs, branch_target(regs, code), taken) };
}
unsafe fn psx_bgezal(regs: &mut PsxRegisters, code: u32) {
    let temp = regs.gpr[f_rs(code) as usize] as i32;
    dload_flush(regs);
    set_link(regs, 31);
    unsafe { do_branch(regs, branch_target(regs, code), br_cond(temp >= 0)) };
}
unsafe fn psx_bgtz(regs: &mut PsxRegisters, code: u32) {
    let taken = br_cond((regs.gpr[f_rs(code) as usize] as i32) > 0);
    unsafe { do_branch(regs, branch_target(regs, code), taken) };
}
unsafe fn psx_blez(regs: &mut PsxRegisters, code: u32) {
    let taken = br_cond((regs.gpr[f_rs(code) as usize] as i32) <= 0);
    unsafe { do_branch(regs, branch_target(regs, code), taken) };
}
unsafe fn psx_bltz(regs: &mut PsxRegisters, code: u32) {
    let taken = br_cond((regs.gpr[f_rs(code) as usize] as i32) < 0);
    unsafe { do_branch(regs, branch_target(regs, code), taken) };
}
unsafe fn psx_bltzal(regs: &mut PsxRegisters, code: u32) {
    let temp = regs.gpr[f_rs(code) as usize] as i32;
    dload_flush(regs);
    set_link(regs, 31);
    unsafe { do_branch(regs, branch_target(regs, code), br_cond(temp < 0)) };
}
unsafe fn psx_beq(regs: &mut PsxRegisters, code: u32) {
    let taken = br_cond(regs.gpr[f_rs(code) as usize] == regs.gpr[f_rt(code) as usize]);
    unsafe { do_branch(regs, branch_target(regs, code), taken) };
}
unsafe fn psx_bne(regs: &mut PsxRegisters, code: u32) {
    let taken = br_cond(regs.gpr[f_rs(code) as usize] != regs.gpr[f_rt(code) as usize]);
    unsafe { do_branch(regs, branch_target(regs, code), taken) };
}

// Jumps
unsafe fn psx_j(regs: &mut PsxRegisters, code: u32) {
    unsafe { do_branch(regs, jump_target(regs, code), R3000A_BRANCH_TAKEN) };
}
unsafe fn psx_jal(regs: &mut PsxRegisters, code: u32) {
    dload_flush(regs);
    set_link(regs, 31);
    unsafe { do_branch(regs, jump_target(regs, code), R3000A_BRANCH_TAKEN) };
}
unsafe fn psx_jr(regs: &mut PsxRegisters, code: u32) {
    unsafe { do_branch_reg(regs, regs.gpr[f_rs(code) as usize]) };
    if regs.bios_funcs_hooked != 0 && (regs.pc & 0x1f_ffff) <= 0xc0 {
        unsafe { psxBiosJumpTest(regs) };
    }
}
unsafe fn psx_jre(regs: &mut PsxRegisters, code: u32) {
    unsafe { do_branch_reg_e(regs, regs.gpr[f_rs(code) as usize]) };
    if regs.bios_funcs_hooked != 0 && (regs.pc & 0x1f_ffff) <= 0xc0 {
        unsafe { psxBiosJumpTest(regs) };
    }
}
unsafe fn psx_jalr(regs: &mut PsxRegisters, code: u32) {
    let temp = regs.gpr[f_rs(code) as usize];
    dload_flush(regs);
    let rd = f_rd(code);
    if rd != 0 {
        set_link(regs, rd);
    }
    unsafe { do_branch_reg(regs, temp) };
}
unsafe fn psx_jalre(regs: &mut PsxRegisters, code: u32) {
    let temp = regs.gpr[f_rs(code) as usize];
    dload_flush(regs);
    let rd = f_rd(code);
    if rd != 0 {
        set_link(regs, rd);
    }
    unsafe { do_branch_reg_e(regs, temp) };
}

// Shifts
unsafe fn psx_sll(regs: &mut PsxRegisters, code: u32) {
    dload_rt(regs, f_rd(code), regs.gpr[f_rt(code) as usize] << f_sa(code));
}
unsafe fn psx_sra(regs: &mut PsxRegisters, code: u32) {
    dload_rt(regs, f_rd(code), ((regs.gpr[f_rt(code) as usize] as i32) >> f_sa(code)) as u32);
}
unsafe fn psx_srl(regs: &mut PsxRegisters, code: u32) {
    dload_rt(regs, f_rd(code), regs.gpr[f_rt(code) as usize] >> f_sa(code));
}
unsafe fn psx_sllv(regs: &mut PsxRegisters, code: u32) {
    let sh = regs.gpr[f_rs(code) as usize] & 0x1f;
    dload_rt(regs, f_rd(code), regs.gpr[f_rt(code) as usize] << sh);
}
unsafe fn psx_srav(regs: &mut PsxRegisters, code: u32) {
    let sh = regs.gpr[f_rs(code) as usize] & 0x1f;
    dload_rt(regs, f_rd(code), ((regs.gpr[f_rt(code) as usize] as i32) >> sh) as u32);
}
unsafe fn psx_srlv(regs: &mut PsxRegisters, code: u32) {
    let sh = regs.gpr[f_rs(code) as usize] & 0x1f;
    dload_rt(regs, f_rd(code), regs.gpr[f_rt(code) as usize] >> sh);
}

// LUI
unsafe fn psx_lui(regs: &mut PsxRegisters, code: u32) {
    dload_rt(regs, f_rt(code), code << 16);
}

// HI / LO
unsafe fn psx_mfhi(regs: &mut PsxRegisters, code: u32) {
    dload_rt(regs, f_rd(code), regs.gpr[33]);
}
unsafe fn psx_mflo(regs: &mut PsxRegisters, code: u32) {
    dload_rt(regs, f_rd(code), regs.gpr[32]);
}
#[inline(always)]
fn mflohi_check_stall(regs: &mut PsxRegisters) {
    let left = regs.muldiv_busy_cycle.wrapping_sub(regs.cycle);
    if left <= 37 {
        regs.cycle = regs.muldiv_busy_cycle;
    }
}
unsafe fn psx_mfhi_stall(regs: &mut PsxRegisters, code: u32) {
    mflohi_check_stall(regs);
    unsafe { psx_mfhi(regs, code) };
}
unsafe fn psx_mflo_stall(regs: &mut PsxRegisters, code: u32) {
    mflohi_check_stall(regs);
    unsafe { psx_mflo(regs, code) };
}
unsafe fn psx_mthi(regs: &mut PsxRegisters, code: u32) {
    regs.gpr[33] = regs.gpr[f_rs(code) as usize];
}
unsafe fn psx_mtlo(regs: &mut PsxRegisters, code: u32) {
    regs.gpr[32] = regs.gpr[f_rs(code) as usize];
}

// BREAK / SYSCALL / RFE / SW interrupts
unsafe fn psx_break(regs: &mut PsxRegisters, _code: u32) {
    unsafe { int_exception_insn(regs, R3000E_BP << 2) };
}
unsafe fn psx_syscall(regs: &mut PsxRegisters, _code: u32) {
    unsafe { int_exception_insn(regs, R3000E_SYSCALL << 2) };
}

#[inline(always)]
unsafe fn psx_test_sw_ints(regs: &mut PsxRegisters, step: bool) {
    if (regs.cp0.r[CP0_CAUSE] & regs.cp0.r[CP0_SR] & 0x0300) != 0
        && (regs.cp0.r[CP0_SR] & 0x1) != 0
    {
        if step {
            let fetch = regs.ptrs.int_fetch.unwrap_or(fetch_no_cache);
            let rlut = regs.ptrs.mem_rlut;
            unsafe { exec_i_inner(fetch, rlut, regs) };
        }
        regs.cp0.r[CP0_CAUSE] &= !0x7c;
        let pc = regs.pc;
        let cause = regs.cp0.r[CP0_CAUSE];
        unsafe { int_exception(regs, pc, cause) };
    }
}

unsafe fn psx_rfe(regs: &mut PsxRegisters, _code: u32) {
    regs.cp0.r[CP0_SR] = (regs.cp0.r[CP0_SR] & !0x0f) | ((regs.cp0.r[CP0_SR] & 0x3c) >> 2);
    unsafe { psx_test_sw_ints(regs, false) };
}

// Loads & Stores
unsafe fn psx_lb(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    let v = i32::from(unsafe { psxMemRead8(regs, addr) } as i8) as u32;
    do_load(regs, f_rt(code), v);
}
unsafe fn psx_lbu(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    let v = u32::from(unsafe { psxMemRead8(regs, addr) });
    do_load(regs, f_rt(code), v);
}
unsafe fn psx_lh(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    let v = i32::from(unsafe { psxMemRead16(regs, addr & !1) } as i16) as u32;
    do_load(regs, f_rt(code), v);
}
unsafe fn psx_lhu(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    let v = u32::from(unsafe { psxMemRead16(regs, addr & !1) });
    do_load(regs, f_rt(code), v);
}
unsafe fn psx_lw(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    let v = unsafe { psxMemRead32(regs, addr & !3) };
    do_load(regs, f_rt(code), v);
}

unsafe fn psx_lbe(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    if unsafe { check_ld(regs, addr, 0) } {
        let v = i32::from(unsafe { psxMemRead8(regs, addr) } as i8) as u32;
        do_load(regs, f_rt(code), v);
    }
}
unsafe fn psx_lbue(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    if unsafe { check_ld(regs, addr, 0) } {
        let v = u32::from(unsafe { psxMemRead8(regs, addr) });
        do_load(regs, f_rt(code), v);
    }
}
unsafe fn psx_lhe(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    if unsafe { check_ld(regs, addr, 1) } {
        let v = i32::from(unsafe { psxMemRead16(regs, addr & !1) } as i16) as u32;
        do_load(regs, f_rt(code), v);
    }
}
unsafe fn psx_lhue(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    if unsafe { check_ld(regs, addr, 1) } {
        let v = u32::from(unsafe { psxMemRead16(regs, addr & !1) });
        do_load(regs, f_rt(code), v);
    }
}
unsafe fn psx_lwe(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    if unsafe { check_ld(regs, addr, 3) } {
        let v = unsafe { psxMemRead32(regs, addr & !3) };
        do_load(regs, f_rt(code), v);
    }
}

unsafe fn do_lwl(regs: &mut PsxRegisters, rt: u32, addr: u32) {
    const LWL_MASK: [u32; 4] = [0x00ff_ffff, 0x0000_ffff, 0x0000_00ff, 0];
    const LWL_SHIFT: [u32; 4] = [24, 16, 8, 0];
    let shift = (addr & 3) as usize;
    let mut oldval = regs.gpr[rt as usize];
    let sel = usize::from(regs.dload_sel);
    if u32::from(regs.dload_reg[sel]) == rt {
        oldval = regs.dload_val[sel];
    }
    let mem = unsafe { psxMemRead32(regs, addr & !3) };
    let val = (oldval & LWL_MASK[shift]) | (mem << LWL_SHIFT[shift]);
    do_load(regs, rt, val);
}

unsafe fn do_lwr(regs: &mut PsxRegisters, rt: u32, addr: u32) {
    const LWR_MASK: [u32; 4] = [0, 0xff00_0000, 0xffff_0000, 0xffff_ff00];
    const LWR_SHIFT: [u32; 4] = [0, 8, 16, 24];
    let shift = (addr & 3) as usize;
    let mut oldval = regs.gpr[rt as usize];
    let sel = usize::from(regs.dload_sel);
    if u32::from(regs.dload_reg[sel]) == rt {
        oldval = regs.dload_val[sel];
    }
    let mem = unsafe { psxMemRead32(regs, addr & !3) };
    let val = (oldval & LWR_MASK[shift]) | (mem >> LWR_SHIFT[shift]);
    do_load(regs, rt, val);
}

unsafe fn psx_lwl(regs: &mut PsxRegisters, code: u32) {
    unsafe { do_lwl(regs, f_rt(code), ob(regs, code)) };
}
unsafe fn psx_lwr(regs: &mut PsxRegisters, code: u32) {
    unsafe { do_lwr(regs, f_rt(code), ob(regs, code)) };
}
unsafe fn psx_lwle(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    if unsafe { check_ld(regs, addr & !3, 0) } {
        unsafe { do_lwl(regs, f_rt(code), addr) };
    }
}
unsafe fn psx_lwre(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    if unsafe { check_ld(regs, addr, 0) } {
        unsafe { do_lwr(regs, f_rt(code), addr) };
    }
}

unsafe fn psx_sb(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    let val = regs.gpr[f_rt(code) as usize];
    unsafe { psxMemWrite8(regs, addr, val) };
}
unsafe fn psx_sh(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    let val = regs.gpr[f_rt(code) as usize];
    unsafe { psxMemWrite16(regs, addr, val) };
}
unsafe fn psx_sw(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    let val = regs.gpr[f_rt(code) as usize];
    unsafe { psxMemWrite32(regs, addr, val) };
}

unsafe fn psx_sbe(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    if unsafe { check_st(regs, addr, 0) } {
        let val = regs.gpr[f_rt(code) as usize];
        unsafe { psxMemWrite8(regs, addr, val) };
    }
}
unsafe fn psx_she(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    if unsafe { check_st(regs, addr, 1) } {
        let val = regs.gpr[f_rt(code) as usize];
        unsafe { psxMemWrite16(regs, addr, val) };
    }
}
unsafe fn psx_swe(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    if unsafe { check_st(regs, addr, 3) } {
        let val = regs.gpr[f_rt(code) as usize];
        unsafe { psxMemWrite32(regs, addr, val) };
    }
}

unsafe fn do_swl(regs: &mut PsxRegisters, rt: u32, addr: u32) {
    let val = regs.gpr[rt as usize];
    match addr & 3 {
        0 => unsafe { psxMemWrite8(regs, addr, val >> 24) },
        1 => unsafe { psxMemWrite16(regs, addr & !3, val >> 16) },
        2 => unsafe {
            psxMemWrite16(regs, addr & !3, (val >> 8) & 0xffff);
            psxMemWrite8(regs, addr, val >> 24);
        },
        _ => unsafe { psxMemWrite32(regs, addr & !3, val) },
    }
}

unsafe fn do_swr(regs: &mut PsxRegisters, rt: u32, addr: u32) {
    let val = regs.gpr[rt as usize];
    match addr & 3 {
        0 => unsafe { psxMemWrite32(regs, addr, val) },
        1 => unsafe {
            psxMemWrite8(regs, addr, val & 0xff);
            psxMemWrite16(regs, addr.wrapping_add(1), (val >> 8) & 0xffff);
        },
        2 => unsafe { psxMemWrite16(regs, addr, val & 0xffff) },
        _ => unsafe { psxMemWrite8(regs, addr, val & 0xff) },
    }
}

unsafe fn psx_swl(regs: &mut PsxRegisters, code: u32) {
    unsafe { do_swl(regs, f_rt(code), ob(regs, code)) };
}
unsafe fn psx_swr(regs: &mut PsxRegisters, code: u32) {
    unsafe { do_swr(regs, f_rt(code), ob(regs, code)) };
}
unsafe fn psx_swle(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    if unsafe { check_st(regs, addr & !3, 0) } {
        unsafe { do_swl(regs, f_rt(code), addr) };
    }
}
unsafe fn psx_swre(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    if unsafe { check_st(regs, addr, 0) } {
        unsafe { do_swr(regs, f_rt(code), addr) };
    }
}

// COP0 / COP1 / COP2 / COP3 / HLE
unsafe fn psx_mfc0(regs: &mut PsxRegisters, code: u32) {
    let r = f_rd(code);
    if (0x0000_0417u32 & (1u32 << r)) != 0 {
        unsafe { int_exception_reserved_insn(regs) };
    }
    do_load(regs, f_rt(code), regs.cp0.r[r as usize]);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn MTC0(regs: *mut PsxRegisters, reg: i32, val: u32) {
    let r = unsafe { &mut *regs };
    match reg {
        12 => {
            if ((r.cp0.r[CP0_SR] ^ val) & (1u32 << 16)) != 0 {
                unsafe { psxMemOnIsolate(((val >> 16) & 1) as i32) };
            }
            if ((r.cp0.r[CP0_SR] ^ val) & (7u32 << 29)) != 0 {
                unsafe { setup_cop(val) };
            }
            r.cp0.r[CP0_SR] = val;
            unsafe { psx_test_sw_ints(r, true) };
        }
        13 => {
            r.cp0.r[CP0_CAUSE] &= !0x0300;
            r.cp0.r[CP0_CAUSE] |= val & 0x0300;
            unsafe { psx_test_sw_ints(r, false) };
        }
        _ => {
            if (0..32).contains(&reg) {
                r.cp0.r[reg as usize] = val;
            }
        }
    }
}

unsafe fn psx_mtc0(regs: &mut PsxRegisters, code: u32) {
    let val = regs.gpr[f_rt(code) as usize];
    unsafe { MTC0(regs, f_rd(code) as i32, val) };
}

unsafe fn psx_null(regs: &mut PsxRegisters, _code: u32) {
    unsafe { int_exception_reserved_insn(regs) };
}

unsafe fn psx_special(regs: &mut PsxRegisters, code: u32) {
    let op = unsafe { (*(&raw const PSX_SPC))[f_funct(code)] };
    unsafe { op(regs, code) };
}

unsafe fn psx_cop0(regs: &mut PsxRegisters, code: u32) {
    let rs = f_rs(code);
    if (rs & 0x10) != 0 {
        match code & 0x1f {
            0x01 | 0x02 | 0x06 | 0x08 => unsafe { psx_null(regs, code) },
            0x10 => unsafe { psx_rfe(regs, code) },
            _ => {}
        }
        return;
    }
    match rs {
        0x00 => unsafe { psx_mfc0(regs, code) },
        0x04 => unsafe { psx_mtc0(regs, code) },
        0x02 | 0x06 => unsafe { psx_null(regs, code) },
        _ => {}
    }
}

unsafe fn psx_cop1(_regs: &mut PsxRegisters, _code: u32) {}

unsafe fn psx_cop2(regs: &mut PsxRegisters, code: u32) {
    let rt = f_rt(code);
    let rd = f_rd(code);
    let rs = f_rs(code);
    if (rs & 0x10) != 0 {
        unsafe { gteDispatch(&raw mut regs.cp2, code) };
        return;
    }
    match rs {
        0x00 => {
            let v = unsafe { MFC2(&raw mut regs.cp2, rd as i32) };
            do_load(regs, rt, v);
        }
        0x02 => do_load(regs, rt, regs.cp2.c[rd as usize]),
        0x04 => {
            let v = regs.gpr[rt as usize];
            unsafe { MTC2(&raw mut regs.cp2, v, rd as i32) };
        }
        0x06 => {
            let v = regs.gpr[rt as usize];
            unsafe { CTC2(&raw mut regs.cp2, v, rd as i32) };
        }
        _ => {}
    }
}

unsafe fn psx_cop2_stall(regs: &mut PsxRegisters, code: u32) {
    unsafe { gteCheckStall(code & 0x3f) };
    unsafe { psx_cop2(regs, code) };
}

unsafe fn gte_lwc2(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    let v = unsafe { psxMemRead32(regs, addr) };
    unsafe { MTC2(&raw mut regs.cp2, v, f_rt(code) as i32) };
}
unsafe fn gte_lwc2_stall(regs: &mut PsxRegisters, code: u32) {
    unsafe { gteCheckStall(0) };
    unsafe { gte_lwc2(regs, code) };
}
unsafe fn gte_lwc2e_stall(regs: &mut PsxRegisters, code: u32) {
    unsafe { gteCheckStall(0) };
    let addr = ob(regs, code);
    if unsafe { check_ld(regs, addr, 3) } {
        let v = unsafe { psxMemRead32(regs, addr) };
        unsafe { MTC2(&raw mut regs.cp2, v, f_rt(code) as i32) };
    }
}

unsafe fn gte_swc2(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    let v = unsafe { MFC2(&raw mut regs.cp2, f_rt(code) as i32) };
    unsafe { psxMemWrite32(regs, addr, v) };
}
unsafe fn gte_swc2_stall(regs: &mut PsxRegisters, code: u32) {
    unsafe { gteCheckStall(0) };
    unsafe { gte_swc2(regs, code) };
}
unsafe fn gte_swc2e_stall(regs: &mut PsxRegisters, code: u32) {
    unsafe { gteCheckStall(0) };
    let addr = ob(regs, code);
    if unsafe { check_st(regs, addr, 3) } {
        unsafe { gte_swc2(regs, code) };
    }
}

unsafe fn psx_cop3(_regs: &mut PsxRegisters, _code: u32) {}

unsafe fn psx_copd(regs: &mut PsxRegisters, _code: u32) {
    unsafe { int_exception_insn(regs, R3000E_CPU << 2) };
}

unsafe fn psx_lwcx(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    let _ = unsafe { check_ld(regs, addr, 3) };
}

unsafe fn psx_swcx(regs: &mut PsxRegisters, code: u32) {
    let addr = ob(regs, code);
    let _ = unsafe { check_st(regs, addr, 3) };
}

unsafe fn psx_regimm(regs: &mut PsxRegisters, code: u32) {
    let rt = f_rt(code);
    match rt {
        0x10 => unsafe { psx_bltzal(regs, code) },
        0x11 => unsafe { psx_bgezal(regs, code) },
        _ if (rt & 1) != 0 => unsafe { psx_bgez(regs, code) },
        _ => unsafe { psx_bltz(regs, code) },
    }
}

unsafe fn psx_hle(regs: &mut PsxRegisters, code: u32) {
    if unsafe { kameno_config_hle() } == 0 {
        unsafe { psx_swcx(regs, code) };
        return;
    }
    let hle_code = (code & 0x03ff_ffff) as usize;
    if hle_code >= psxHLEt.len() {
        unsafe { psx_swcx(regs, code) };
        return;
    }
    dload_flush(regs);
    if let Some(f) = psxHLEt[hle_code] {
        unsafe { f() };
    }
    regs.branch_seen = R3000A_BRANCH_HLE_RETURN;
}

// Execution loops
#[inline(always)]
unsafe fn exec_i_inner(fetch: FetchFn, mem_rlut: *const usize, regs: &mut PsxRegisters) {
    let pc = regs.pc;
    add_cycle(regs);
    dload_step(regs);
    regs.pc = regs.pc.wrapping_add(4);
    let code = unsafe { fetch(regs, mem_rlut, pc) };
    regs.code = code;
    let op = unsafe { (*(&raw const PSX_BSC))[f_op(code)] };
    unsafe { op(regs, code) };
}

#[inline(always)]
unsafe fn exec_i_bp(fetch: FetchFn, mem_rlut: *const usize, regs: &mut PsxRegisters) {
    let pc = regs.pc;
    add_cycle(regs);
    dload_step(regs);
    if exec_break_check(regs, pc) {
        return;
    }
    regs.pc = regs.pc.wrapping_add(4);
    let code = unsafe { fetch(regs, mem_rlut, pc) };
    regs.code = code;
    let op = unsafe { (*(&raw const PSX_BSC))[f_op(code)] };
    unsafe { op(regs, code) };
}

unsafe extern "C" fn int_init() -> i32 {
    unsafe { intApplyConfig() };
    0
}

unsafe extern "C" fn int_reset() {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    dload_clear(regs);
    regs.sub_cycle = 0;
}

unsafe extern "C" fn int_execute(regs: *mut PsxRegisters) {
    let r = unsafe { &mut *regs };
    let fetch = r.ptrs.int_fetch.unwrap_or(fetch_no_cache);
    let mem_rlut = r.ptrs.mem_rlut;
    while r.stop == 0 {
        unsafe { exec_i_inner(fetch, mem_rlut, r) };
    }
}

unsafe extern "C" fn int_execute_bp(regs: *mut PsxRegisters) {
    let r = unsafe { &mut *regs };
    let fetch = r.ptrs.int_fetch.unwrap_or(fetch_no_cache);
    let mem_rlut = r.ptrs.mem_rlut;
    while r.stop == 0 {
        unsafe { exec_i_bp(fetch, mem_rlut, r) };
    }
}

unsafe extern "C" fn int_execute_block(regs: *mut PsxRegisters, _caller: i32) {
    let r = unsafe { &mut *regs };
    let fetch = r.ptrs.int_fetch.unwrap_or(fetch_no_cache);
    let mem_rlut = r.ptrs.mem_rlut;
    r.branch_seen = 0;
    while r.branch_seen == 0 {
        unsafe { exec_i_inner(fetch, mem_rlut, r) };
    }
}

unsafe extern "C" fn int_execute_block_bp(regs: *mut PsxRegisters, _caller: i32) {
    let r = unsafe { &mut *regs };
    let fetch = r.ptrs.int_fetch.unwrap_or(fetch_no_cache);
    let mem_rlut = r.ptrs.mem_rlut;
    r.branch_seen = 0;
    while r.branch_seen == 0 {
        unsafe { exec_i_bp(fetch, mem_rlut, r) };
    }
}

unsafe extern "C" fn int_clear(_addr: u32, _size: u32) {}

unsafe extern "C" fn int_notify(note: i32, _data: *mut c_void) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    match note {
        R3000ACPU_NOTIFY_BEFORE_SAVE => {
            if regs.dload_reg[0] != 0 || regs.dload_reg[1] != 0 {
                let code = unsafe { intFakeFetch(regs.pc) };
                let rt = f_rt(code);
                let rs = f_rs(code);
                let conflict = regs
                    .dload_reg
                    .iter()
                    .any(|&r| r != 0 && (u32::from(r) == rt || u32::from(r) == rs));
                if conflict {
                    unsafe { execI(regs) };
                }
            }
            dload_flush(regs);
        }
        R3000ACPU_NOTIFY_AFTER_LOAD | R3000ACPU_NOTIFY_AFTER_LOAD_STATE => {
            dload_clear(regs);
            regs.sub_cycle = 0;
            unsafe { setup_cop(regs.cp0.r[CP0_SR]) };
            if regs
                .ptrs
                .int_fetch
                .is_some_and(|f| core::ptr::fn_addr_eq(f, fetch_icache as FetchFn))
            {
                invalidate_icache();
            }
        }
        R3000ACPU_NOTIFY_CACHE_ISOLATED => {
            if regs
                .ptrs
                .int_fetch
                .is_some_and(|f| core::ptr::fn_addr_eq(f, fetch_icache as FetchFn))
            {
                invalidate_icache();
            }
        }
        _ => {}
    }
}

unsafe fn setup_cop(sr: u32) {
    let bsc = unsafe { &mut *(&raw mut PSX_BSC) };
    bsc[17] = if (sr & (1u32 << 29)) != 0 {
        psx_cop1
    } else {
        psx_copd
    };
    bsc[18] = if (sr & (1u32 << 30)) != 0 {
        if unsafe { kameno_config_disable_stalls() } != 0 {
            psx_cop2
        } else {
            psx_cop2_stall
        }
    } else {
        psx_copd
    };
    bsc[19] = if (sr & (1u32 << 31)) != 0 {
        psx_cop3
    } else {
        psx_copd
    };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn intApplyConfig() {
    let interpreter_only = unsafe { psxCpu == &raw mut psxInt };
    let bsc = unsafe { &mut *(&raw mut PSX_BSC) };
    let spc = unsafe { &mut *(&raw mut PSX_SPC) };
    let disable_stalls = unsafe { kameno_config_disable_stalls() } != 0;

    if disable_stalls {
        bsc[18] = psx_cop2;
        bsc[50] = gte_lwc2;
        bsc[58] = gte_swc2;
        spc[16] = psx_mfhi;
        spc[18] = psx_mflo;
        spc[24] = psx_mult;
        spc[25] = psx_multu;
        spc[26] = psx_div;
        spc[27] = psx_divu;
    } else {
        bsc[18] = psx_cop2_stall;
        bsc[50] = gte_lwc2_stall;
        bsc[58] = gte_swc2_stall;
        spc[16] = psx_mfhi_stall;
        spc[18] = psx_mflo_stall;
        spc[24] = psx_mult_stall;
        spc[25] = psx_multu_stall;
        spc[26] = psx_div_stall;
        spc[27] = psx_divu_stall;
    }

    let regs = unsafe { &mut *(&raw mut psxRegs) };
    unsafe { setup_cop(regs.cp0.r[CP0_SR]) };

    let int_cpu = unsafe { &mut *(&raw mut psxInt) };
    if unsafe { kameno_config_precise_exceptions() } != 0 {
        bsc[0x20] = psx_lbe;
        bsc[0x21] = psx_lhe;
        bsc[0x22] = psx_lwle;
        bsc[0x23] = psx_lwe;
        bsc[0x24] = psx_lbue;
        bsc[0x25] = psx_lhue;
        bsc[0x26] = psx_lwre;
        bsc[0x28] = psx_sbe;
        bsc[0x29] = psx_she;
        bsc[0x2a] = psx_swle;
        bsc[0x2b] = psx_swe;
        bsc[0x2e] = psx_swre;
        bsc[0x32] = gte_lwc2e_stall;
        bsc[0x3a] = gte_swc2e_stall;
        spc[0x08] = psx_jre;
        spc[0x09] = psx_jalre;
        int_cpu.execute = Some(int_execute_bp);
        int_cpu.execute_block = Some(int_execute_block_bp);
    } else {
        bsc[0x20] = psx_lb;
        bsc[0x21] = psx_lh;
        bsc[0x22] = psx_lwl;
        bsc[0x23] = psx_lw;
        bsc[0x24] = psx_lbu;
        bsc[0x25] = psx_lhu;
        bsc[0x26] = psx_lwr;
        bsc[0x28] = psx_sb;
        bsc[0x29] = psx_sh;
        bsc[0x2a] = psx_swl;
        bsc[0x2b] = psx_sw;
        bsc[0x2e] = psx_swr;
        spc[0x08] = psx_jr;
        spc[0x09] = psx_jalr;
        int_cpu.execute = Some(int_execute);
        int_cpu.execute_block = Some(int_execute_block);
    }

    if unsafe { kameno_config_icache_emulation() } == 0 || !interpreter_only {
        regs.ptrs.int_fetch = Some(fetch_no_cache);
        invalidate_icache();
    } else {
        regs.ptrs.int_fetch = Some(fetch_icache);
    }

    let cycle_mult = unsafe { kameno_config_cycle_multiplier() } as u32;
    regs.sub_cycle_step = 0x10000u32.wrapping_mul(cycle_mult) / 100;
}

unsafe extern "C" fn int_shutdown() {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    dload_clear(regs);
}

/// Single step (may execute additional instructions to drain a pending load delay).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn execI(regs: *mut PsxRegisters) {
    let r = unsafe { &mut *regs };
    let fetch = r.ptrs.int_fetch.unwrap_or(fetch_no_cache);
    let mem_rlut = r.ptrs.mem_rlut;
    loop {
        unsafe { exec_i_bp(fetch, mem_rlut, r) };
        if (r.dload_reg[0] | r.dload_reg[1]) == 0 {
            break;
        }
    }
}

/// Execute one instruction without draining a pending load delay.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn execIOne(regs: *mut PsxRegisters) {
    let r = unsafe { &mut *regs };
    let fetch = r.ptrs.int_fetch.unwrap_or(fetch_no_cache);
    let mem_rlut = r.ptrs.mem_rlut;
    if unsafe { kameno_config_precise_exceptions() } != 0 {
        unsafe { exec_i_bp(fetch, mem_rlut, r) };
    } else {
        unsafe { exec_i_inner(fetch, mem_rlut, r) };
    }
}

/// Like `execI`, running the fetched word directly as HLE when it equals `code`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn execIHle(regs: *mut PsxRegisters, code: u32) -> i32 {
    let r = unsafe { &mut *regs };
    let pc = r.pc;
    let mut hle = 0i32;

    add_cycle(r);
    dload_step(r);
    if !exec_break_check(r, pc) {
        r.pc = r.pc.wrapping_add(4);
        let fetch = r.ptrs.int_fetch.unwrap_or(fetch_no_cache);
        let fetched = unsafe { fetch(r, r.ptrs.mem_rlut, pc) };
        r.code = fetched;
        if fetched == code {
            hle = 1;
            unsafe { psx_hle(r, code) };
        } else {
            let op = unsafe { (*(&raw const PSX_BSC))[f_op(fetched)] };
            unsafe { op(r, fetched) };
        }
    }
    if (r.dload_reg[0] | r.dload_reg[1]) != 0 {
        unsafe { execI(r) };
    }
    hle
}

#[unsafe(no_mangle)]
pub static mut psxInt: R3000Acpu = R3000Acpu {
    init: Some(int_init),
    reset: Some(int_reset),
    execute: Some(int_execute),
    execute_block: Some(int_execute_block),
    clear: Some(int_clear),
    notify: Some(int_notify),
    apply_config: Some(intApplyConfig),
    shutdown: Some(int_shutdown),
    execute_blocks: None,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gte::PsxCp2Regs;
    use crate::regs::{IntCycle, PsxCp0Regs, PsxPtrs};

    fn blank_regs() -> PsxRegisters {
        PsxRegisters {
            gpr: [0; 34],
            cp0: PsxCp0Regs { r: [0; 32] },
            cp2: PsxCp2Regs { d: [0; 32], c: [0; 32] },
            pc: 0x8000_1000,
            code: 0,
            cycle: 0,
            interrupt: 0,
            int_cycle: [IntCycle { s_cycle: 0, cycle: 0 }; 20],
            event_cycles: [0; 20],
            psx_next_counter: 0,
            psx_next_s_counter: 0,
            next_interupt: 0,
            unused: 0,
            gte_busy_cycle: 0,
            muldiv_busy_cycle: 0,
            sub_cycle: 0,
            sub_cycle_step: 0x10000,
            biu_reg: 0,
            stop: 0,
            branch_seen: 0,
            branching: 0,
            dload_sel: 0,
            dload_reg: [0; 2],
            bios_funcs_hooked: 0,
            unused2: 0,
            dload_val: [0; 2],
            bios_branch_check: 0,
            cpu_in_recursion: 0,
            gpu_idle_after: 0,
            ptrs: PsxPtrs {
                psx_m: core::ptr::null_mut(),
                psx_p: core::ptr::null_mut(),
                psx_r: core::ptr::null_mut(),
                psx_h: core::ptr::null_mut(),
                mem_rlut: core::ptr::null_mut(),
                mem_wlut: core::ptr::null_mut(),
                int_fetch: Some(fetch_no_cache),
                unused3: [core::ptr::null_mut(); 3],
            },
        }
    }

    #[test]
    fn div_and_divu_edge_cases() {
        let mut r = blank_regs();
        // DIV $1, $2 (rs=1, rt=2)
        let div_code = (1u32 << 21) | (2u32 << 16) | 0x1a;

        // Divide by zero, positive dividend -> lo = -1, hi = dividend
        r.gpr[1] = 42;
        r.gpr[2] = 0;
        unsafe { psx_div(&mut r, div_code) };
        assert_eq!(r.gpr[32], 0xffff_ffff);
        assert_eq!(r.gpr[33], 42);

        // Divide by zero, negative dividend -> lo = 1, hi = dividend
        r.gpr[1] = (-7i32) as u32;
        r.gpr[2] = 0;
        unsafe { psx_div(&mut r, div_code) };
        assert_eq!(r.gpr[32], 1);
        assert_eq!(r.gpr[33], (-7i32) as u32);

        // INT_MIN / -1 -> lo = INT_MIN, hi = 0
        r.gpr[1] = 0x8000_0000;
        r.gpr[2] = 0xffff_ffff;
        unsafe { psx_div(&mut r, div_code) };
        assert_eq!(r.gpr[32], 0x8000_0000);
        assert_eq!(r.gpr[33], 0);

        // DIVU by zero -> lo = 0xffff_ffff, hi = dividend
        let divu_code = (1u32 << 21) | (2u32 << 16) | 0x1b;
        r.gpr[1] = 0x1234_5678;
        r.gpr[2] = 0;
        unsafe { psx_divu(&mut r, divu_code) };
        assert_eq!(r.gpr[32], 0xffff_ffff);
        assert_eq!(r.gpr[33], 0x1234_5678);
    }

    #[test]
    fn load_delay_slot_and_override() {
        let mut r = blank_regs();
        r.gpr[4] = 0x1111_1111;

        // Schedule load of $4 = 0x2222_2222; not yet visible until next step.
        do_load(&mut r, 4, 0x2222_2222);
        assert_eq!(r.gpr[4], 0x1111_1111);

        // Step 1 advances sel, still pending for one instruction.
        dload_step(&mut r);
        assert_eq!(r.gpr[4], 0x1111_1111);

        // Step 2 commits the delayed load.
        dload_step(&mut r);
        assert_eq!(r.gpr[4], 0x2222_2222);

        // Direct write (`dload_rt`) cancels a pending load to the same register.
        do_load(&mut r, 5, 0xaaaa_aaaa);
        dload_step(&mut r);
        dload_rt(&mut r, 5, 0xbbbb_bbbb);
        assert_eq!(r.gpr[5], 0xbbbb_bbbb);
        dload_step(&mut r);
        assert_eq!(r.gpr[5], 0xbbbb_bbbb);

        // $zero always remains 0.
        do_load(&mut r, 0, 0xdead_beef);
        dload_step(&mut r);
        dload_step(&mut r);
        assert_eq!(r.gpr[0], 0);
    }

    #[test]
    fn alu_and_shift_instructions() {
        let mut r = blank_regs();
        r.gpr[1] = 0xffff_fff0; // -16
        r.gpr[2] = 4;

        // SLTI $3, $1, -10  (-16 < -10 => 1)
        let slti = (0x0au32 << 26) | (1 << 21) | (3 << 16) | ((-10i16) as u16 as u32);
        unsafe { psx_slti(&mut r, slti) };
        assert_eq!(r.gpr[3], 1);

        // SLTIU $3, $1, -10 (0xffff_fff0 < 0xffff_fff6 => 1)
        let sltiu = (0x0bu32 << 26) | (1 << 21) | (3 << 16) | ((-10i16) as u16 as u32);
        unsafe { psx_sltiu(&mut r, sltiu) };
        assert_eq!(r.gpr[3], 1);

        // SRA $3, $1, 2 (-16 >> 2 = -4)
        let sra = (1u32 << 16) | (3 << 11) | (2 << 6) | 0x03;
        unsafe { psx_sra(&mut r, sra) };
        assert_eq!(r.gpr[3] as i32, -4);

        // SRL $3, $1, 4
        let srl = (1u32 << 16) | (3 << 11) | (4 << 6) | 0x02;
        unsafe { psx_srl(&mut r, srl) };
        assert_eq!(r.gpr[3], 0x0fff_ffff);

        // MULT $1, $2 (-16 * 4 = -64 -> lo = -64, hi = -1)
        let mult = (1u32 << 21) | (2 << 16) | 0x18;
        unsafe { psx_mult(&mut r, mult) };
        assert_eq!(r.gpr[32] as i32, -64);
        assert_eq!(r.gpr[33], 0xffff_ffff);
    }
}
