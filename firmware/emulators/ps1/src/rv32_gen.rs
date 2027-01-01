// Copyright (C) 2026 Midworld Kim
// SPDX-License-Identifier: GPL-3.0-or-later

//! MIPS to RV32 code generator. The dispatcher calls these entry points via C ABI.
#![allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    unused_assignments,
    unused_mut,
    unsafe_op_in_unsafe_fn,
    dead_code,
    unused_variables,
    overflowing_literals
)]
use crate::counters::Rcnt;
use crate::regs::PsxRegisters;
use crate::rv32_decode::{Op, rv32rec_decode};
use crate::rv32rec::{
    Rv32RecCb as rv32rec_cb, Rv32RecEnv as rv32rec_env, Rv32RecExit as rv32rec_exit,
    Rv32RecFf as rv32rec_ff, Rv32RecFfExit as RegOffset, Rv32RecJrc as rv32rec_jrc,
    Rv32RecResident as rv32rec_resident, Rv32RecT1No as rv32rec_t1_no,
};
use core::ffi::c_void;

unsafe extern "C" fn no_handler(_: u32) -> u32 {
    0
}

use core::mem::offset_of;

// Generated GTE instructions also use fixed byte offsets from psxRegs.
const _: () = assert!(offset_of!(PsxRegisters, cp2.d) == 264);
const _: () = assert!(offset_of!(PsxRegisters, cp2.c) == 392);
unsafe extern "C" {
    fn malloc(_: usize) -> *mut c_void;
    fn free(_: *mut c_void);
    fn memcpy(_: *mut c_void, _: *const c_void, _: usize) -> *mut c_void;
    fn memset(_: *mut c_void, _: i32, _: usize) -> *mut c_void;
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct R3000Aexception(pub u32);
impl R3000Aexception {
    pub const R3000E_Int: Self = Self(0);
    pub const R3000E_AdEL: Self = Self(4);
    pub const R3000E_AdES: Self = Self(5);
    pub const R3000E_IBE: Self = Self(6);
    pub const R3000E_DBE: Self = Self(7);
    pub const R3000E_Syscall: Self = Self(8);
    pub const R3000E_Bp: Self = Self(9);
    pub const R3000E_RI: Self = Self(10);
    pub const R3000E_CpU: Self = Self(11);
    pub const R3000E_Ov: Self = Self(12);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct R3000Abdt(pub u32);
impl R3000Abdt {
    pub const R3000A_BRANCH_TAKEN: Self = Self(3);
    pub const R3000A_BRANCH_NOT_TAKEN: Self = Self(2);
    pub const R3000A_BRANCH_NONE_OR_EXCEPTION: Self = Self(0);
    pub const R3000A_BRANCH_HLE_RETURN: Self = Self(1);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct rv32rec_reason(pub u32);
impl rv32rec_reason {
    pub const RV32REC_X_BRANCH: Self = Self(0);
    pub const RV32REC_X_DUE: Self = Self(1);
    pub const RV32REC_X_CUT: Self = Self(2);
    pub const RV32REC_X_JUMP: Self = Self(3);
    pub const RV32REC_X_JUMPL: Self = Self(4);
    pub const RV32REC_X_DIRTY: Self = Self(5);
    pub const RV32REC_X_OV: Self = Self(6);
    pub const RV32REC_X_OVBD: Self = Self(7);
    pub const RV32REC_X_EXEC: Self = Self(8);
    pub const RV32REC_X_HLE: Self = Self(9);
    pub const RV32REC_X_SYSCALL: Self = Self(10);
    pub const RV32REC_X_JR: Self = Self(11);
    pub const RV32REC_X_JALR: Self = Self(12);
    pub const RV32REC_X_SLOT: Self = Self(13);
    pub const RV32REC_X_COP0: Self = Self(14);
    pub const RV32REC_X_END: Self = Self(15);
    pub const RV32REC_X_GUARD: Self = Self(16);
    pub const RV32REC_X_COUNT: Self = Self(17);
}
#[derive(Copy, Clone)]
#[repr(C)]
struct Generator {
    p: *mut u8,
    base: *mut u8,
    c_call: *mut u8,
    env: *const rv32rec_env,
    exits: *mut rv32rec_exit,
    nexits: u32,
    trap: *mut trap,
    ntrap: u32,
    slow: *mut slow,
    nslow: u32,
    due: *mut due,
    ndue: u32,
    nsel: u32,
    nf_need: u32,
    at: FaultSite,
    gte_clr: u8,
    ready: pend,
    delayed: pend,
    cur: pend,
    step: u8,
    pub r#dyn: u8,
    rvc: u8,
    relax: u8,
    build: u8,
    seen: u32,
    cached: [i8; 8],
    victim: u32,
    pinned: u32,
    dirty: u8,
    ld_to: u8,
    ld_in: u8,
    ld_host: u8,
    bpc: u32,
    hp_mask: u8,
    t1: u8,
    end: *mut u8,
    gte: u8,
    gte_lat: u8,
    gte_pc: u32,
    md: u8,
    md_lat: u8,
    md_pc: u32,
    bz: u8,
    bz_lat: u8,
    bz_slow: u8,
    bz_n: u32,
    bz_pc: u32,
}
#[derive(Copy, Clone)]
#[repr(C)]
struct pend {
    reg: u8,
    word: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
struct FaultSite {
    pc: u32,
    bd: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
struct due {
    site: *mut u8,
    target: u32,
    back: *mut u8,
    code: u32,
    next: u32,
    fix: i32,
    sel: u8,
    x: u8,
    y: u8,
    nt: *mut u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
struct slow {
    site: [*mut u8; 6],
    lut: *mut u8,
    lut_k: u8,
    sp_first: u8,
    img: u8,
    ld: u8,
    cont: *mut u8,
    st: rv32_site,
    regs: i32,
    pub r#fn: usize,
    call: u8,
    exit: i32,
    next: u32,
    spad: usize,
    value: u8,
    addr_known: u8,
    ar: u8,
    addr: u32,
    guard: u8,
    pair: u8,
    t1_v: u8,
    t1_hp: u8,
    t1_lo: i16,
    t1_span: u16,
    t1_cont: *mut u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
struct rv32_site {
    pc: u32,
    pending: u32,
    phase: u8,
    bd: u8,
    fixed: u8,
    dload: u8,
    dword: u8,
    ddyn: u8,
    cached: [i8; 8],
    dirty: u32,
    busy: u8,
    busy_lat: u8,
    busy_chk: u8,
    busy_n: u32,
}
#[derive(Copy, Clone)]
#[repr(C)]
struct trap {
    site: *mut u8,
    fault: rv32_site,
    word: u32,
    br: slot_branch,
    pub r#dyn: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
struct slot_branch {
    code: u32,
    pc: u32,
    target: u32,
    x: i8,
    y: i8,
    reg: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
struct Relaxation {
    at: [u16; 1024],
    word: [u8; 1024],
    mark: [u8; 1024],
    n: u32,
    marked: u32,
    base: *const u8,
    pc: u32,
    back: *const u8,
    again: u8,
    lost: u8,
    moved: u8,
    pub r#final: u8,
    far: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
struct rej {
    site: [*mut u8; 160],
    n: u32,
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct FastForwardKind(pub u32);
impl FastForwardKind {
    pub const RV32REC_FF_NONE: Self = Self(0);
    pub const RV32REC_FF_REG: Self = Self(1);
    pub const RV32REC_FF_WORD: Self = Self(2);
}
#[derive(Copy, Clone)]
#[repr(C)]
struct rv32_contract {
    cls: u8,
    flags: u8,
    result: u8,
    n: u8,
    count: u8,
    reads: u16,
    writes: u16,
    clobber: u32,
}
#[derive(Copy, Clone)]
#[repr(C)]
struct Fixup {
    site: *mut u8,
    to: u32,
    dest: *mut u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
struct block {
    src: *const u32,
    pc: u32,
    count: u32,
    label: [*mut u8; 128],
    is_target: [u8; 128],
    fix: [Fixup; 128],
    nfix: u32,
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct kind(pub u32);
impl kind {
    pub const K_NATIVE: Self = Self(0);
    pub const K_OTHER: Self = Self(1);
    pub const K_LOAD: Self = Self(2);
    pub const K_STORE: Self = Self(3);
    pub const K_END: Self = Self(4);
}
#[derive(Copy, Clone)]
#[repr(C)]
struct hp_save {
    n: u32,
    k: [u8; 8],
    tag: [i8; 8],
}
#[derive(Copy, Clone)]
#[repr(C)]
struct plan_insn {
    op: u8,
    kind: u8,
    target: u8,
    early: u8,
    dep: u8,
    seen: u8,
    kconst: u8,
    kaddr: u32,
    klow: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
struct pool_state {
    cached: [i8; 8],
    dirty: u8,
    hp_mask: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
struct jstate {
    kind: u8,
    lat: u8,
    pc: u32,
}
#[derive(Copy, Clone)]
#[repr(C)]
union ff_desc {
    d: rv32rec_ff,
    bytes: [u8; 176],
}
#[derive(Copy, Clone)]
#[repr(C)]
struct ff_path {
    n: u32,
    taken: u32,
    pc: [u32; 32],
    code: [u32; 32],
}
#[derive(Copy, Clone)]
#[repr(C)]
struct ff_ctx {
    b: *const block,
    head: u32,
    back: u32,
    bios: u32,
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct rv32_call(pub u32);
impl rv32_call {
    pub const RV32_CALL_LOAD: Self = Self(0);
    pub const RV32_CALL_STORE: Self = Self(1);
    pub const RV32_CALL_PARTIAL: Self = Self(2);
    pub const RV32_CALL_MFC2: Self = Self(3);
    pub const RV32_CALL_MTC2: Self = Self(4);
    pub const RV32_CALL_LWC2: Self = Self(5);
    pub const RV32_CALL_SWC2: Self = Self(6);
    pub const RV32_CALL_FF: Self = Self(7);
    pub const RV32_CALL_RESIDENT: Self = Self(8);
    pub const RV32_CALL_SPAD_LOAD: Self = Self(9);
    pub const RV32_CALL_SPAD_STORE: Self = Self(10);
    pub const RV32_CALL_STALL: Self = Self(11);
    pub const RV32_CALL_STALL_CMD: Self = Self(12);
    pub const RV32_CALL_STALL_ADD: Self = Self(13);
    pub const RV32_CALL_NCLIP: Self = Self(14);
    pub const RV32_CALL_GTE_H: Self = Self(15);
    pub const RV32_CALL_RTPS: Self = Self(16);
    pub const RV32_CALL_MVMVA: Self = Self(17);
    pub const RV32_CALL_RTPT: Self = Self(18);
    pub const RV32_CALL_DPCS: Self = Self(19);
    pub const RV32_CALL_GPF: Self = Self(20);
    pub const RV32_CALL_DCPL: Self = Self(21);
    pub const RV32_CALL_JLOOK: Self = Self(22);
    pub const RV32_CALL_COUNT: Self = Self(23);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct CallClass(pub u32);
impl CallClass {
    pub const RV32_CC_U: Self = Self(0);
    pub const RV32_CC_T: Self = Self(1);
    pub const RV32_CC_S: Self = Self(2);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct StateMask(pub u32);
impl StateMask {
    pub const RV32_ST_GPR: Self = Self(1);
    pub const RV32_ST_HILO: Self = Self(2);
    pub const RV32_ST_CP0: Self = Self(4);
    pub const RV32_ST_CP2: Self = Self(8);
    pub const RV32_ST_CPU: Self = Self(16);
    pub const RV32_ST_CYCLE: Self = Self(32);
    pub const RV32_ST_EVENT: Self = Self(64);
    pub const RV32_ST_BUSY: Self = Self(128);
    pub const RV32_ST_MEM: Self = Self(256);
    pub const RV32_ST_IO: Self = Self(512);
    pub const RV32_ST_CODE: Self = Self(1024);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct CallResult(pub u32);
impl CallResult {
    pub const RV32_RES_NONE: Self = Self(0);
    pub const RV32_RES_VALUE: Self = Self(1);
    pub const RV32_RES_EXIT: Self = Self(2);
    pub const RV32_RES_COUNT: Self = Self(3);
    pub const RV32_RES_DONE: Self = Self(4);
    pub const RV32_RES_HIT: Self = Self(5);
    pub const RV32_RES_TARGET: Self = Self(6);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct CallCount(pub u32);
impl CallCount {
    pub const RV32_N_NONE: Self = Self(0);
    pub const RV32_N_TOTAL: Self = Self(1);
    pub const RV32_N_PENDING: Self = Self(2);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct CallFlags(pub u32);
impl CallFlags {
    pub const RV32_CF_REGS: Self = Self(1);
    pub const RV32_CF_BUDGET: Self = Self(2);
    pub const RV32_CF_HOMES: Self = Self(4);
    pub const RV32_CF_EMPTY: Self = Self(8);
    pub const RV32_CF_SETS_BUDGET: Self = Self(16);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct rv32_kind(pub u32);
impl rv32_kind {
    pub const RV32_K_NATIVE: Self = Self(0);
    pub const RV32_K_OTHER: Self = Self(1);
    pub const RV32_K_LOAD: Self = Self(2);
    pub const RV32_K_STORE: Self = Self(3);
    pub const RV32_K_END: Self = Self(4);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct CallPhase(pub u32);
impl CallPhase {
    pub const RV32_PH_BEFORE: Self = Self(0);
    pub const RV32_PH_DURING: Self = Self(1);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct HostEffect(pub u32);
impl HostEffect {
    pub const RV32_FX_HOST: Self = Self(0);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct PcMode(pub u32);
impl PcMode {
    pub const RV32_PC_CONST: Self = Self(0);
    pub const RV32_PC_BRANCH: Self = Self(1);
    pub const RV32_PC_S2: Self = Self(2);
    pub const RV32_PC_SET: Self = Self(3);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct SiteKind(pub u32);
impl SiteKind {
    pub const RV32_SITE_SLOW: Self = Self(0);
    pub const RV32_SITE_TRAP: Self = Self(1);
    pub const RV32_SITE_EXEC: Self = Self(2);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct Register(pub u32);
impl Register {
    pub const X0: Self = Self(0);
    pub const RA: Self = Self(1);
    pub const SP: Self = Self(2);
    pub const T0: Self = Self(14);
    pub const T1: Self = Self(15);
    pub const T2: Self = Self(8);
    pub const S0: Self = Self(2);
    pub const S1: Self = Self(21);
    pub const A0: Self = Self(10);
    pub const A1: Self = Self(11);
    pub const A2: Self = Self(28);
    pub const A3: Self = Self(29);
    pub const A4: Self = Self(5);
    pub const A5: Self = Self(6);
    pub const A6: Self = Self(16);
    pub const A7: Self = Self(17);
    pub const C2: Self = Self(12);
    pub const C3: Self = Self(13);
    pub const S2: Self = Self(18);
    pub const S3: Self = Self(19);
    pub const S4: Self = Self(20);
    pub const S5: Self = Self(9);
    pub const S6: Self = Self(22);
    pub const S7: Self = Self(23);
    pub const S8: Self = Self(24);
    pub const S9: Self = Self(25);
    pub const S10: Self = Self(26);
    pub const S11: Self = Self(27);
    pub const T3: Self = Self(12);
    pub const T4: Self = Self(13);
    pub const T5: Self = Self(30);
    pub const T6: Self = Self(31);
    pub const RAM_LIMIT: Self = Self(24);
    pub const RAM_BASE: Self = Self(26);
    pub const P1: Self = Self(7);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct GuestState(pub u32);
impl GuestState {
    pub const GS_UNKNOWN: Self = Self(0);
    pub const GS_IDLE: Self = Self(1);
    pub const GS_CMD: Self = Self(2);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct GuestLocation(pub u32);
impl GuestLocation {
    pub const PN_NONE: Self = Self(0);
    pub const PN_EARLY: Self = Self(1);
    pub const PN_EXIT: Self = Self(2);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct PlanFlags(pub u32);
impl PlanFlags {
    pub const SLOT_NATIVE: Self = Self(0);
    pub const SLOT_LOAD: Self = Self(1);
    pub const SLOT_STORE: Self = Self(2);
    pub const SLOT_MULDIV: Self = Self(3);
    pub const SLOT_GTE: Self = Self(4);
    pub const SLOT_LWC2: Self = Self(5);
    pub const SLOT_COP2: Self = Self(6);
    pub const SLOT_NONE: Self = Self(7);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct BlockFlags(pub u32);
impl BlockFlags {
    pub const FF_BAD: Self = Self(0);
    pub const FF_ALU: Self = Self(1);
    pub const FF_LOAD: Self = Self(2);
    pub const FF_STORE: Self = Self(3);
    pub const FF_BRANCH: Self = Self(4);
    pub const FF_J: Self = Self(5);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct CacheState(pub u32);
impl CacheState {
    pub const V_INV: Self = Self(0);
    pub const V_LOAD: Self = Self(1);
    pub const V_AFF: Self = Self(2);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct plan_op_0(pub u32);
impl plan_op_0 {
    pub const PO_NATIVE: Self = Self(0);
    pub const PO_LOAD: Self = Self(1);
    pub const PO_PARTIAL: Self = Self(2);
    pub const PO_COP2: Self = Self(3);
    pub const PO_GTE: Self = Self(4);
    pub const PO_COP2_MEM: Self = Self(5);
    pub const PO_MTHILO: Self = Self(6);
    pub const PO_MULDIV: Self = Self(7);
    pub const PO_STORE: Self = Self(8);
    pub const PO_STORE_PARTIAL: Self = Self(9);
    pub const PO_BRANCH: Self = Self(10);
    pub const PO_JUMP_REG: Self = Self(11);
    pub const PO_REQUEST: Self = Self(12);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct EmitFlags(pub u32);
impl EmitFlags {
    pub const B_EXCB: Self = Self(256);
    pub const B_PCB: Self = Self(264);
    pub const B_EXC_SP: Self = Self(27888);
    pub const B_EEXIT_PTR: Self = Self(30160);
    pub const B_ENTRY: Self = Self(28072);
    pub const B_CALLBACK: Self = Self(6656);
    pub const B_TCB_SIZE: Self = Self(192);
    pub const B_SAVE_CYCLES: Self = Self(120);
    pub const B_RETURN_CYCLES: Self = Self(166);
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct TempReg(pub u32);
impl TempReg {
    pub const X5: Self = Self(5);
    pub const X6: Self = Self(6);
    pub const X7: Self = Self(7);
    pub const X8: Self = Self(8);
    pub const X10: Self = Self(10);
    pub const X11: Self = Self(11);
    pub const X12: Self = Self(12);
    pub const X13: Self = Self(13);
    pub const X14: Self = Self(14);
    pub const X15: Self = Self(15);
    pub const X16: Self = Self(16);
    pub const X17: Self = Self(17);
    pub const X28: Self = Self(28);
    pub const X29: Self = Self(29);
    pub const X30: Self = Self(30);
    pub const X31: Self = Self(31);
}
const NULL: *mut c_void = core::ptr::null_mut::<c_void>();
const RV32REC_BUDGET_CYCLES: i32 = 0x7fffi32;
const RV32REC_T1_NO: i32 = 256i32;
const RV32REC_T1_ALL: u32 = 1u32;
const RV32REC_SLOTS: i32 = 64i32;
#[inline]
unsafe fn rv32rec_gte_group(mut reg: i32) -> u32 {
    if reg < 8i32 || reg == 24i32 || reg == 25i32 || reg == 27i32 || reg == 28i32 {
        return 0xffu32;
    }
    if reg < 24i32 { 0xff00u32 } else { 0u32 }
}
const RV32REC_STUB_BYTES: i32 = 8i32;
const RV32REC_SLOW_MAX: i32 = 256i32;
const RV32REC_BLOCK_INSNS: i32 = 128i32;
const RV32REC_INSN_ROOM: i32 = 384i32;
const RV32REC_FF_MAX: i32 = 32i32;
const RV32REC_FF_EXITS: i32 = 4i32;
const RV32_X_S3: u32 = (1u32) << 19i32;
const RV32_CLOBBER_C: u32 = 0xf003fce2u32;
static rv32_contract: [rv32_contract; 23] = [
    rv32_contract {
        cls: CallClass::RV32_CC_T.0 as i32 as u8,
        flags: (CallFlags::RV32_CF_REGS.0 as i32 | CallFlags::RV32_CF_BUDGET.0 as i32) as u8,
        result: CallResult::RV32_RES_VALUE.0 as i32 as u8,
        n: CallCount::RV32_N_TOTAL.0 as i32 as u8,
        count: 12u8,
        reads: (StateMask::RV32_ST_MEM.0 as i32
            | StateMask::RV32_ST_IO.0 as i32
            | StateMask::RV32_ST_CYCLE.0 as i32
            | StateMask::RV32_ST_EVENT.0 as i32) as u16,
        writes: (StateMask::RV32_ST_MEM.0 as i32
            | StateMask::RV32_ST_IO.0 as i32
            | StateMask::RV32_ST_CYCLE.0 as i32
            | StateMask::RV32_ST_EVENT.0 as i32) as u16,
        clobber: RV32_CLOBBER_C,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_T.0 as i32 as u8,
        flags: (CallFlags::RV32_CF_REGS.0 as i32 | CallFlags::RV32_CF_BUDGET.0 as i32) as u8,
        result: CallResult::RV32_RES_EXIT.0 as i32 as u8,
        n: CallCount::RV32_N_TOTAL.0 as i32 as u8,
        count: 13u8,
        reads: (StateMask::RV32_ST_MEM.0 as i32
            | StateMask::RV32_ST_IO.0 as i32
            | StateMask::RV32_ST_CYCLE.0 as i32
            | StateMask::RV32_ST_EVENT.0 as i32) as u16,
        writes: (StateMask::RV32_ST_MEM.0 as i32
            | StateMask::RV32_ST_IO.0 as i32
            | StateMask::RV32_ST_CYCLE.0 as i32
            | StateMask::RV32_ST_EVENT.0 as i32
            | StateMask::RV32_ST_CODE.0 as i32
            | StateMask::RV32_ST_BUSY.0 as i32) as u16,
        clobber: RV32_CLOBBER_C,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_T.0 as i32 as u8,
        flags: (CallFlags::RV32_CF_REGS.0 as i32 | CallFlags::RV32_CF_BUDGET.0 as i32) as u8,
        result: CallResult::RV32_RES_EXIT.0 as i32 as u8,
        n: CallCount::RV32_N_TOTAL.0 as i32 as u8,
        count: 13u8,
        reads: (StateMask::RV32_ST_MEM.0 as i32
            | StateMask::RV32_ST_IO.0 as i32
            | StateMask::RV32_ST_CYCLE.0 as i32
            | StateMask::RV32_ST_EVENT.0 as i32) as u16,
        writes: (StateMask::RV32_ST_MEM.0 as i32
            | StateMask::RV32_ST_IO.0 as i32
            | StateMask::RV32_ST_CYCLE.0 as i32
            | StateMask::RV32_ST_EVENT.0 as i32
            | StateMask::RV32_ST_CODE.0 as i32
            | StateMask::RV32_ST_BUSY.0 as i32) as u16,
        clobber: RV32_CLOBBER_C,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_T.0 as i32 as u8,
        flags: (CallFlags::RV32_CF_REGS.0 as i32 | CallFlags::RV32_CF_BUDGET.0 as i32) as u8,
        result: CallResult::RV32_RES_VALUE.0 as i32 as u8,
        n: CallCount::RV32_N_TOTAL.0 as i32 as u8,
        count: 13u8,
        reads: (StateMask::RV32_ST_CP2.0 as i32
            | StateMask::RV32_ST_BUSY.0 as i32
            | StateMask::RV32_ST_CYCLE.0 as i32
            | StateMask::RV32_ST_EVENT.0 as i32) as u16,
        writes: (StateMask::RV32_ST_CP2.0 as i32
            | StateMask::RV32_ST_BUSY.0 as i32
            | StateMask::RV32_ST_CYCLE.0 as i32) as u16,
        clobber: RV32_CLOBBER_C,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_T.0 as i32 as u8,
        flags: (CallFlags::RV32_CF_REGS.0 as i32 | CallFlags::RV32_CF_BUDGET.0 as i32) as u8,
        result: CallResult::RV32_RES_NONE.0 as i32 as u8,
        n: CallCount::RV32_N_TOTAL.0 as i32 as u8,
        count: 13u8,
        reads: (StateMask::RV32_ST_CP2.0 as i32
            | StateMask::RV32_ST_BUSY.0 as i32
            | StateMask::RV32_ST_CYCLE.0 as i32
            | StateMask::RV32_ST_EVENT.0 as i32) as u16,
        writes: (StateMask::RV32_ST_CP2.0 as i32
            | StateMask::RV32_ST_BUSY.0 as i32
            | StateMask::RV32_ST_CYCLE.0 as i32) as u16,
        clobber: RV32_CLOBBER_C,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_T.0 as i32 as u8,
        flags: (CallFlags::RV32_CF_REGS.0 as i32 | CallFlags::RV32_CF_BUDGET.0 as i32) as u8,
        result: CallResult::RV32_RES_NONE.0 as i32 as u8,
        n: CallCount::RV32_N_TOTAL.0 as i32 as u8,
        count: 13u8,
        reads: (StateMask::RV32_ST_MEM.0 as i32
            | StateMask::RV32_ST_IO.0 as i32
            | StateMask::RV32_ST_CYCLE.0 as i32
            | StateMask::RV32_ST_EVENT.0 as i32
            | StateMask::RV32_ST_CP2.0 as i32
            | StateMask::RV32_ST_BUSY.0 as i32) as u16,
        writes: (StateMask::RV32_ST_MEM.0 as i32
            | StateMask::RV32_ST_IO.0 as i32
            | StateMask::RV32_ST_CYCLE.0 as i32
            | StateMask::RV32_ST_EVENT.0 as i32
            | StateMask::RV32_ST_CP2.0 as i32
            | StateMask::RV32_ST_BUSY.0 as i32) as u16,
        clobber: RV32_CLOBBER_C,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_T.0 as i32 as u8,
        flags: (CallFlags::RV32_CF_REGS.0 as i32 | CallFlags::RV32_CF_BUDGET.0 as i32) as u8,
        result: CallResult::RV32_RES_EXIT.0 as i32 as u8,
        n: CallCount::RV32_N_TOTAL.0 as i32 as u8,
        count: 13u8,
        reads: (StateMask::RV32_ST_MEM.0 as i32
            | StateMask::RV32_ST_IO.0 as i32
            | StateMask::RV32_ST_CYCLE.0 as i32
            | StateMask::RV32_ST_EVENT.0 as i32
            | StateMask::RV32_ST_CP2.0 as i32
            | StateMask::RV32_ST_BUSY.0 as i32) as u16,
        writes: (StateMask::RV32_ST_MEM.0 as i32
            | StateMask::RV32_ST_IO.0 as i32
            | StateMask::RV32_ST_CYCLE.0 as i32
            | StateMask::RV32_ST_EVENT.0 as i32
            | StateMask::RV32_ST_CODE.0 as i32
            | StateMask::RV32_ST_CP2.0 as i32
            | StateMask::RV32_ST_BUSY.0 as i32) as u16,
        clobber: RV32_CLOBBER_C,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_S.0 as i32 as u8,
        flags: (CallFlags::RV32_CF_REGS.0 as i32
            | CallFlags::RV32_CF_HOMES.0 as i32
            | CallFlags::RV32_CF_EMPTY.0 as i32) as u8,
        result: CallResult::RV32_RES_COUNT.0 as i32 as u8,
        n: CallCount::RV32_N_NONE.0 as i32 as u8,
        count: 0u8,
        reads: (StateMask::RV32_ST_GPR.0 as i32
            | StateMask::RV32_ST_CP0.0 as i32
            | (StateMask::RV32_ST_MEM.0 as i32
                | StateMask::RV32_ST_IO.0 as i32
                | StateMask::RV32_ST_CYCLE.0 as i32
                | StateMask::RV32_ST_EVENT.0 as i32)
            | StateMask::RV32_ST_CODE.0 as i32) as u16,
        writes: (StateMask::RV32_ST_GPR.0 as i32
            | StateMask::RV32_ST_MEM.0 as i32
            | StateMask::RV32_ST_CODE.0 as i32) as u16,
        clobber: RV32_CLOBBER_C,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_S.0 as i32 as u8,
        flags: CallFlags::RV32_CF_EMPTY.0 as i32 as u8,
        result: CallResult::RV32_RES_DONE.0 as i32 as u8,
        n: CallCount::RV32_N_NONE.0 as i32 as u8,
        count: 0u8,
        reads: (StateMask::RV32_ST_GPR.0 as i32
            | StateMask::RV32_ST_HILO.0 as i32
            | StateMask::RV32_ST_CP0.0 as i32
            | StateMask::RV32_ST_CPU.0 as i32
            | (StateMask::RV32_ST_MEM.0 as i32
                | StateMask::RV32_ST_IO.0 as i32
                | StateMask::RV32_ST_CYCLE.0 as i32
                | StateMask::RV32_ST_EVENT.0 as i32)) as u16,
        writes: (StateMask::RV32_ST_GPR.0 as i32
            | StateMask::RV32_ST_CP0.0 as i32
            | StateMask::RV32_ST_CPU.0 as i32
            | StateMask::RV32_ST_MEM.0 as i32
            | StateMask::RV32_ST_CYCLE.0 as i32
            | StateMask::RV32_ST_EVENT.0 as i32) as u16,
        clobber: RV32_CLOBBER_C
            | (1u32) << 19i32
            | (1u32) << 20i32
            | (1u32) << 9i32
            | (1u32) << 8i32,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_T.0 as i32 as u8,
        flags: 0u8,
        result: CallResult::RV32_RES_HIT.0 as i32 as u8,
        n: CallCount::RV32_N_PENDING.0 as i32 as u8,
        count: 8u8,
        reads: (StateMask::RV32_ST_MEM.0 as i32
            | StateMask::RV32_ST_IO.0 as i32
            | StateMask::RV32_ST_CYCLE.0 as i32) as u16,
        writes: StateMask::RV32_ST_IO.0 as i32 as u16,
        clobber: (1u32) << 1i32
            | (1u32) << 14i32
            | (1u32) << 15i32
            | (1u32) << 10i32
            | (1u32) << 8i32,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_U.0 as i32 as u8,
        flags: 0u8,
        result: CallResult::RV32_RES_HIT.0 as i32 as u8,
        n: CallCount::RV32_N_NONE.0 as i32 as u8,
        count: 0u8,
        reads: (StateMask::RV32_ST_MEM.0 as i32 | StateMask::RV32_ST_CODE.0 as i32) as u16,
        writes: StateMask::RV32_ST_MEM.0 as i32 as u16,
        clobber: (1u32) << 1i32 | (1u32) << 14i32 | (1u32) << 15i32 | (1u32) << 10i32,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_T.0 as i32 as u8,
        flags: CallFlags::RV32_CF_SETS_BUDGET.0 as i32 as u8,
        result: CallResult::RV32_RES_NONE.0 as i32 as u8,
        n: CallCount::RV32_N_PENDING.0 as i32 as u8,
        count: 14u8,
        reads: (StateMask::RV32_ST_BUSY.0 as i32
            | StateMask::RV32_ST_CYCLE.0 as i32
            | StateMask::RV32_ST_EVENT.0 as i32) as u16,
        writes: (StateMask::RV32_ST_BUSY.0 as i32 | StateMask::RV32_ST_CYCLE.0 as i32) as u16,
        clobber: (1u32) << 1i32
            | (1u32) << 14i32
            | (1u32) << 15i32
            | (1u32) << 8i32
            | RV32_X_S3
            | (1u32) << 20i32,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_T.0 as i32 as u8,
        flags: CallFlags::RV32_CF_SETS_BUDGET.0 as i32 as u8,
        result: CallResult::RV32_RES_NONE.0 as i32 as u8,
        n: CallCount::RV32_N_PENDING.0 as i32 as u8,
        count: 14u8,
        reads: (StateMask::RV32_ST_BUSY.0 as i32
            | StateMask::RV32_ST_CYCLE.0 as i32
            | StateMask::RV32_ST_EVENT.0 as i32) as u16,
        writes: (StateMask::RV32_ST_BUSY.0 as i32 | StateMask::RV32_ST_CYCLE.0 as i32) as u16,
        clobber: (1u32) << 1i32
            | (1u32) << 14i32
            | (1u32) << 15i32
            | (1u32) << 8i32
            | RV32_X_S3
            | (1u32) << 20i32,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_T.0 as i32 as u8,
        flags: CallFlags::RV32_CF_SETS_BUDGET.0 as i32 as u8,
        result: CallResult::RV32_RES_NONE.0 as i32 as u8,
        n: CallCount::RV32_N_NONE.0 as i32 as u8,
        count: 0u8,
        reads: (StateMask::RV32_ST_CYCLE.0 as i32 | StateMask::RV32_ST_EVENT.0 as i32) as u16,
        writes: StateMask::RV32_ST_CYCLE.0 as i32 as u16,
        clobber: (1u32) << 1i32
            | (1u32) << 14i32
            | (1u32) << 15i32
            | (1u32) << 8i32
            | RV32_X_S3
            | (1u32) << 20i32,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_U.0 as i32 as u8,
        flags: 0u8,
        result: CallResult::RV32_RES_NONE.0 as i32 as u8,
        n: CallCount::RV32_N_NONE.0 as i32 as u8,
        count: 0u8,
        reads: StateMask::RV32_ST_CP2.0 as i32 as u16,
        writes: StateMask::RV32_ST_CP2.0 as i32 as u16,
        clobber: (1u32) << 1i32
            | (1u32) << 14i32
            | (1u32) << 15i32
            | (1u32) << 8i32
            | (1u32) << 10i32
            | (1u32) << 11i32
            | (1u32) << 28i32
            | (1u32) << 29i32,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_U.0 as i32 as u8,
        flags: 0u8,
        result: CallResult::RV32_RES_NONE.0 as i32 as u8,
        n: CallCount::RV32_N_NONE.0 as i32 as u8,
        count: 0u8,
        reads: StateMask::RV32_ST_CP2.0 as i32 as u16,
        writes: StateMask::RV32_ST_CP2.0 as i32 as u16,
        clobber: RV32_CLOBBER_C,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_U.0 as i32 as u8,
        flags: 0u8,
        result: CallResult::RV32_RES_NONE.0 as i32 as u8,
        n: CallCount::RV32_N_NONE.0 as i32 as u8,
        count: 0u8,
        reads: StateMask::RV32_ST_CP2.0 as i32 as u16,
        writes: StateMask::RV32_ST_CP2.0 as i32 as u16,
        clobber: (1u32) << 1i32
            | (1u32) << 8i32
            | (1u32) << 10i32
            | (1u32) << 11i32
            | (1u32) << 14i32
            | (1u32) << 15i32
            | (1u32) << 28i32
            | (1u32) << 29i32,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_U.0 as i32 as u8,
        flags: 0u8,
        result: CallResult::RV32_RES_NONE.0 as i32 as u8,
        n: CallCount::RV32_N_NONE.0 as i32 as u8,
        count: 0u8,
        reads: StateMask::RV32_ST_CP2.0 as i32 as u16,
        writes: StateMask::RV32_ST_CP2.0 as i32 as u16,
        clobber: (1u32) << 1i32
            | (1u32) << 14i32
            | (1u32) << 15i32
            | (1u32) << 8i32
            | (1u32) << 10i32
            | (1u32) << 11i32
            | (1u32) << 28i32
            | (1u32) << 29i32,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_U.0 as i32 as u8,
        flags: 0u8,
        result: CallResult::RV32_RES_NONE.0 as i32 as u8,
        n: CallCount::RV32_N_NONE.0 as i32 as u8,
        count: 0u8,
        reads: StateMask::RV32_ST_CP2.0 as i32 as u16,
        writes: StateMask::RV32_ST_CP2.0 as i32 as u16,
        clobber: (1u32) << 1i32
            | (1u32) << 14i32
            | (1u32) << 15i32
            | (1u32) << 8i32
            | (1u32) << 10i32
            | (1u32) << 11i32
            | (1u32) << 28i32
            | (1u32) << 29i32
            | (1u32) << 5i32
            | (1u32) << 6i32
            | (1u32) << 12i32
            | (1u32) << 13i32
            | (1u32) << 16i32
            | (1u32) << 17i32
            | (1u32) << 30i32
            | (1u32) << 31i32,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_U.0 as i32 as u8,
        flags: 0u8,
        result: CallResult::RV32_RES_NONE.0 as i32 as u8,
        n: CallCount::RV32_N_NONE.0 as i32 as u8,
        count: 0u8,
        reads: StateMask::RV32_ST_CP2.0 as i32 as u16,
        writes: StateMask::RV32_ST_CP2.0 as i32 as u16,
        clobber: (1u32) << 1i32
            | (1u32) << 14i32
            | (1u32) << 15i32
            | (1u32) << 8i32
            | (1u32) << 10i32
            | (1u32) << 11i32
            | (1u32) << 28i32
            | (1u32) << 29i32,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_U.0 as i32 as u8,
        flags: 0u8,
        result: CallResult::RV32_RES_NONE.0 as i32 as u8,
        n: CallCount::RV32_N_NONE.0 as i32 as u8,
        count: 0u8,
        reads: StateMask::RV32_ST_CP2.0 as i32 as u16,
        writes: StateMask::RV32_ST_CP2.0 as i32 as u16,
        clobber: (1u32) << 1i32
            | (1u32) << 14i32
            | (1u32) << 15i32
            | (1u32) << 8i32
            | (1u32) << 10i32
            | (1u32) << 11i32
            | (1u32) << 28i32
            | (1u32) << 29i32,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_U.0 as i32 as u8,
        flags: 0u8,
        result: CallResult::RV32_RES_NONE.0 as i32 as u8,
        n: CallCount::RV32_N_NONE.0 as i32 as u8,
        count: 0u8,
        reads: StateMask::RV32_ST_CP2.0 as i32 as u16,
        writes: StateMask::RV32_ST_CP2.0 as i32 as u16,
        clobber: (1u32) << 1i32
            | (1u32) << 14i32
            | (1u32) << 15i32
            | (1u32) << 8i32
            | (1u32) << 10i32
            | (1u32) << 11i32
            | (1u32) << 28i32
            | (1u32) << 29i32,
    },
    rv32_contract {
        cls: CallClass::RV32_CC_U.0 as i32 as u8,
        flags: 0u8,
        result: CallResult::RV32_RES_TARGET.0 as i32 as u8,
        n: CallCount::RV32_N_NONE.0 as i32 as u8,
        count: 0u8,
        reads: (StateMask::RV32_ST_CPU.0 as i32 | StateMask::RV32_ST_CODE.0 as i32) as u16,
        writes: 0u16,
        clobber: (1u32) << 1i32 | (1u32) << 14i32 | (1u32) << 15i32,
    },
];
const RV32_GPRS: u64 = 0xfffffffe as u64;
#[inline(always)]
unsafe fn rv32rec_rvc_maybe(mut w: u32) -> i32 {
    let mut rd: u32 = w >> 7i32 & 31u32;
    let mut f3: u32 = w >> 12i32 & 7u32;
    let mut rs1: u32 = w >> 15i32 & 31u32;
    let mut rs2: u32 = w >> 20i32 & 31u32;
    match w & 0x7fu32 {
        0x13 => {
            if f3 == 0 {
                return (rs1 == 0 || rd == rs1 || rs1 == 2u32) as i32;
            }
            return ((f3 == 1u32 || f3 == 4u32 || f3 == 5u32 || f3 == 7u32) && rd == rs1) as i32;
        }
        0x33 => return (rs1 == 0 || rd == rs1) as i32,
        0x37 => {
            return ((((w as i32 >> 12i32) + 32i32) as u32) < 64u32) as i32;
        }
        0x3 => {
            return (rs1 == 2u32 || rd.wrapping_sub(8u32) < 8u32 && rs1.wrapping_sub(8u32) < 8u32)
                as i32;
        }
        0x23 => {
            return (rs1 == 2u32 || rs2.wrapping_sub(8u32) < 8u32 && rs1.wrapping_sub(8u32) < 8u32)
                as i32;
        }
        0x73 => return (w == 0x100073u32) as i32,
        _ => {}
    }
    0i32
}
#[inline]
unsafe fn rv32rec_rvc_prime(mut r: u32) -> i32 {
    return (8u32..16u32).contains(&r) as i32;
}
#[inline(always)]
unsafe fn rv32rec_rvc_compress_op(mut w: u32, mut op: u32) -> u16 {
    let mut rd: u32 = w >> 7i32 & 31u32;
    let mut f3: u32 = w >> 12i32 & 7u32;
    let mut rs1: u32 = w >> 15i32 & 31u32;
    let mut rs2: u32 = w >> 20i32 & 31u32;
    let mut f7: u32 = w >> 25i32;
    let mut i: i32 = w as i32 >> 20i32;
    let mut c: u16 = 0u16;
    match op {
        0x13 => {
            if f3 == 0u32 {
                if rd == 0u32 && rs1 == 0u32 && i == 0i32 {
                    c = 0x1u16;
                } else if rd != 0 && rs1 == 0u32 && (-32i32..32i32).contains(&i) {
                    c = ((2u32) << 13i32
                        | ((i >> 5i32 & 1i32) << 12i32) as u32
                        | rd << 7i32
                        | ((i & 31i32) << 2i32) as u32
                        | 1u32) as u16;
                } else if rd != 0 && rd == rs1 && i != 0 && (-32i32..32i32).contains(&i) {
                    c = (((i >> 5i32 & 1i32) << 12i32) as u32
                        | rd << 7i32
                        | ((i & 31i32) << 2i32) as u32
                        | 1u32) as u16;
                } else if rd == 2u32
                    && rs1 == 2u32
                    && i != 0
                    && i & 15i32 == 0
                    && (-512i32..512i32).contains(&i)
                {
                    c = ((3u32) << 13i32
                        | ((i >> 9i32 & 1i32) << 12i32) as u32
                        | ((2i32) << 7i32) as u32
                        | ((i >> 4i32 & 1i32) << 6i32) as u32
                        | ((i >> 6i32 & 1i32) << 5i32) as u32
                        | ((i >> 7i32 & 3i32) << 3i32) as u32
                        | ((i >> 5i32 & 1i32) << 2i32) as u32
                        | 1u32) as u16;
                } else if rv32rec_rvc_prime(rd) != 0
                    && rs1 == 2u32
                    && i > 0i32
                    && i & 3i32 == 0
                    && i < 1024i32
                {
                    c = (((i >> 4i32 & 3i32) << 11i32
                        | (i >> 6i32 & 15i32) << 7i32
                        | (i >> 2i32 & 1i32) << 6i32
                        | (i >> 3i32 & 1i32) << 5i32) as u32
                        | rd.wrapping_sub(8u32) << 2i32) as u16;
                }
            } else if f3 == 1u32 && f7 == 0u32 && rd != 0 && rd == rs1 && rs2 != 0 {
                c = (rd << 7i32 | rs2 << 2i32 | 2u32) as u16;
            } else if f3 == 1u32
                && f7 == 0x30u32
                && rv32rec_rvc_prime(rd) != 0
                && rd == rs1
                && (rs2 == 4u32 || rs2 == 5u32)
            {
                c = (0x9c61u32
                    | rd.wrapping_sub(8u32) << 7i32
                    | (if rs2 == 4u32 { 1i32 } else { 3i32 } << 2i32) as u32)
                    as u16;
            } else if f3 == 5u32
                && (f7 == 0u32 || f7 == 0x20u32)
                && rv32rec_rvc_prime(rd) != 0
                && rd == rs1
                && rs2 != 0
            {
                c = ((4u32) << 13i32
                    | (if f7 != 0 { 1i32 } else { 0i32 } << 10i32) as u32
                    | rd.wrapping_sub(8u32) << 7i32
                    | rs2 << 2i32
                    | 1u32) as u16;
            } else if f3 == 7u32 && rv32rec_rvc_prime(rd) != 0 && rd == rs1 {
                if i == 255i32 {
                    c = (0x9c61u32 | rd.wrapping_sub(8u32) << 7i32) as u16;
                } else if (-32i32..32i32).contains(&i) {
                    c = ((4u32) << 13i32
                        | ((i >> 5i32 & 1i32) << 12i32) as u32
                        | ((2i32) << 10i32) as u32
                        | rd.wrapping_sub(8u32) << 7i32
                        | ((i & 31i32) << 2i32) as u32
                        | 1u32) as u16;
                }
            } else if f3 == 4u32 && i == -1i32 && rv32rec_rvc_prime(rd) != 0 && rd == rs1 {
                c = (0x9c61u32 | rd.wrapping_sub(8u32) << 7i32 | ((5i32) << 2i32) as u32) as u16;
            }
        }
        0x33 => {
            if f3 == 0u32 && f7 == 0u32 && rd != 0 && rs2 != 0 {
                if rs1 == 0u32 {
                    c = ((4u32) << 13i32 | rd << 7i32 | rs2 << 2i32 | 2u32) as u16;
                } else if rd == rs1 {
                    c = ((4u32) << 13i32
                        | ((1i32) << 12i32) as u32
                        | rd << 7i32
                        | rs2 << 2i32
                        | 2u32) as u16;
                } else if rd == rs2 && rs1 != 0 {
                    c = 0u16;
                }
            }
            if c == 0 && rv32rec_rvc_prime(rd) != 0 && rd == rs1 && rv32rec_rvc_prime(rs2) != 0 {
                let mut f: u32 = 0u32;
                let mut ok: u32 = 1u32;
                if f7 == 0x20u32 && f3 == 0u32 {
                    f = 0u32;
                } else if f7 == 0u32 && f3 == 4u32 {
                    f = 1u32;
                } else if f7 == 0u32 && f3 == 6u32 {
                    f = 2u32;
                } else if f7 == 0u32 && f3 == 7u32 {
                    f = 3u32;
                } else if f7 == 1u32 && f3 == 0u32 {
                    f = 6u32;
                } else {
                    ok = 0u32;
                }
                if ok != 0 {
                    c = ((0x8c01i32 | if f >= 4u32 { 1i32 } else { 0i32 } << 12i32) as u32
                        | rd.wrapping_sub(8u32) << 7i32
                        | (f & 3u32) << 5i32
                        | rs2.wrapping_sub(8u32) << 2i32) as u16;
                }
            }
            if c == 0
                && f7 == 4u32
                && f3 == 4u32
                && rs2 == 0u32
                && rv32rec_rvc_prime(rd) != 0
                && rd == rs1
            {
                c = (0x9c61u32 | rd.wrapping_sub(8u32) << 7i32 | ((2i32) << 2i32) as u32) as u16;
            }
        }
        0x37 => {
            if rd != 0 && rd != 2u32 {
                let mut u: i32 = w as i32 >> 12i32;
                if u != 0 && (-32i32..32i32).contains(&u) {
                    c = ((3u32) << 13i32
                        | ((u >> 5i32 & 1i32) << 12i32) as u32
                        | rd << 7i32
                        | ((u & 31i32) << 2i32) as u32
                        | 1u32) as u16;
                }
            }
        }
        0x3 => {
            if f3 == 2u32 && rs1 == 2u32 && rd != 0 && (0i32..256i32).contains(&i) && i & 3i32 == 0
            {
                c = ((2u32) << 13i32
                    | ((i >> 5i32 & 1i32) << 12i32) as u32
                    | rd << 7i32
                    | ((i >> 2i32 & 7i32) << 4i32) as u32
                    | ((i >> 6i32 & 3i32) << 2i32) as u32
                    | 2u32) as u16;
            } else if f3 == 2u32
                && rv32rec_rvc_prime(rd) != 0
                && rv32rec_rvc_prime(rs1) != 0
                && (0i32..128i32).contains(&i)
                && i & 3i32 == 0
            {
                c = ((2u32) << 13i32
                    | ((i >> 3i32 & 7i32) << 10i32) as u32
                    | rs1.wrapping_sub(8u32) << 7i32
                    | ((i >> 2i32 & 1i32) << 6i32) as u32
                    | ((i >> 6i32 & 1i32) << 5i32) as u32
                    | rd.wrapping_sub(8u32) << 2i32) as u16;
            } else if f3 == 4u32
                && rv32rec_rvc_prime(rd) != 0
                && rv32rec_rvc_prime(rs1) != 0
                && (0i32..4i32).contains(&i)
            {
                c = ((4u32) << 13i32
                    | rs1.wrapping_sub(8u32) << 7i32
                    | ((i & 1i32) << 6i32) as u32
                    | ((i >> 1i32 & 1i32) << 5i32) as u32
                    | rd.wrapping_sub(8u32) << 2i32) as u16;
            } else if (f3 == 5u32 || f3 == 1u32)
                && rv32rec_rvc_prime(rd) != 0
                && rv32rec_rvc_prime(rs1) != 0
                && (i == 0i32 || i == 2i32)
            {
                c = ((4u32) << 13i32
                    | ((1i32) << 10i32) as u32
                    | rs1.wrapping_sub(8u32) << 7i32
                    | (((f3 == 1u32) as i32) << 6i32) as u32
                    | ((i >> 1i32) << 5i32) as u32
                    | rd.wrapping_sub(8u32) << 2i32) as u16;
            }
        }
        0x23 => {
            let mut s: i32 = ((w >> 25i32) << 5i32 | w >> 7i32 & 31u32) as i32;
            s = ((s as u32) << 20i32) as i32 >> 20i32;
            if f3 == 2u32 && rs1 == 2u32 && (0i32..256i32).contains(&s) && s & 3i32 == 0 {
                c = ((6u32) << 13i32
                    | ((s >> 2i32 & 15i32) << 9i32) as u32
                    | ((s >> 6i32 & 3i32) << 7i32) as u32
                    | rs2 << 2i32
                    | 2u32) as u16;
            } else if f3 == 2u32
                && rv32rec_rvc_prime(rs2) != 0
                && rv32rec_rvc_prime(rs1) != 0
                && (0i32..128i32).contains(&s)
                && s & 3i32 == 0
            {
                c = ((6u32) << 13i32
                    | ((s >> 3i32 & 7i32) << 10i32) as u32
                    | rs1.wrapping_sub(8u32) << 7i32
                    | ((s >> 2i32 & 1i32) << 6i32) as u32
                    | ((s >> 6i32 & 1i32) << 5i32) as u32
                    | rs2.wrapping_sub(8u32) << 2i32) as u16;
            } else if f3 == 0u32
                && rv32rec_rvc_prime(rs2) != 0
                && rv32rec_rvc_prime(rs1) != 0
                && (0i32..4i32).contains(&s)
            {
                c = ((4u32) << 13i32
                    | ((2i32) << 10i32) as u32
                    | rs1.wrapping_sub(8u32) << 7i32
                    | ((s & 1i32) << 6i32) as u32
                    | ((s >> 1i32 & 1i32) << 5i32) as u32
                    | rs2.wrapping_sub(8u32) << 2i32) as u16;
            } else if f3 == 1u32
                && rv32rec_rvc_prime(rs2) != 0
                && rv32rec_rvc_prime(rs1) != 0
                && (s == 0i32 || s == 2i32)
            {
                c = ((4u32) << 13i32
                    | ((3i32) << 10i32) as u32
                    | rs1.wrapping_sub(8u32) << 7i32
                    | ((s >> 1i32) << 5i32) as u32
                    | rs2.wrapping_sub(8u32) << 2i32) as u16;
            }
        }
        0x63 => {
            if (f3 == 0u32 || f3 == 1u32) && rs2 == 0u32 && rv32rec_rvc_prime(rs1) != 0 {
                let mut o: i32 = ((w >> 31i32) << 12i32
                    | (w >> 7i32 & 1u32) << 11i32
                    | (w >> 25i32 & 63u32) << 5i32
                    | (w >> 8i32 & 15u32) << 1i32) as i32;
                o = ((o as u32) << 19i32) as i32 >> 19i32;
                if (-256i32..256i32).contains(&o) {
                    c = (if f3 != 0 { 7u32 } else { 6u32 } << 13i32
                        | ((o >> 8i32 & 1i32) << 12i32) as u32
                        | ((o >> 3i32 & 3i32) << 10i32) as u32
                        | rs1.wrapping_sub(8u32) << 7i32
                        | ((o >> 6i32 & 3i32) << 5i32) as u32
                        | ((o >> 1i32 & 3i32) << 3i32) as u32
                        | ((o >> 5i32 & 1i32) << 2i32) as u32
                        | 1u32) as u16;
                }
            }
        }
        0x6f => {
            if rd == 0u32 || rd == 1u32 {
                let mut o_0: i32 = ((w >> 31i32) << 20i32
                    | (w >> 12i32 & 0xffu32) << 12i32
                    | (w >> 20i32 & 1u32) << 11i32
                    | (w >> 21i32 & 0x3ffu32) << 1i32) as i32;
                o_0 = ((o_0 as u32) << 11i32) as i32 >> 11i32;
                if (-2048i32..2048i32).contains(&o_0) {
                    c = (if rd != 0 { 1u32 } else { 5u32 } << 13i32
                        | ((o_0 >> 11i32 & 1i32) << 12i32) as u32
                        | ((o_0 >> 4i32 & 1i32) << 11i32) as u32
                        | ((o_0 >> 8i32 & 3i32) << 9i32) as u32
                        | ((o_0 >> 10i32 & 1i32) << 8i32) as u32
                        | ((o_0 >> 6i32 & 1i32) << 7i32) as u32
                        | ((o_0 >> 7i32 & 1i32) << 6i32) as u32
                        | ((o_0 >> 1i32 & 7i32) << 3i32) as u32
                        | ((o_0 >> 5i32 & 1i32) << 2i32) as u32
                        | 1u32) as u16;
                }
            }
        }
        0x67 => {
            if f3 == 0u32 && i == 0i32 && rs1 != 0 && (rd == 0u32 || rd == 1u32) {
                c = ((4u32) << 13i32 | rd << 12i32 | rs1 << 7i32 | 2u32) as u16;
            }
        }
        0x73 => {
            if w == 0x100073u32 {
                c = 0x9002u16;
            }
        }
        _ => {}
    }
    c
}
#[unsafe(no_mangle)]
unsafe extern "C" fn rv32rec_rvc_compress(mut w: u32) -> u16 {
    rv32rec_rvc_compress_op(w, w & 127u32)
}
static fixed_guest: [u8; 5] = [2u8, 3u8, 4u8, 5u8, 8u8];
static fixed_host: [u8; 5] = [
    Register::S5.0 as i32 as u8,
    Register::S6.0 as i32 as u8,
    Register::S7.0 as i32 as u8,
    Register::S9.0 as i32 as u8,
    Register::S11.0 as i32 as u8,
];
static fixed_reg: [u8; 32] = [
    0,
    0,
    Register::S5.0 as i32 as u8,
    Register::S6.0 as i32 as u8,
    Register::S7.0 as i32 as u8,
    Register::S9.0 as i32 as u8,
    0,
    0,
    Register::S11.0 as i32 as u8,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
];
const FIXED: usize = core::mem::size_of::<[u8; 5]>().wrapping_div(core::mem::size_of::<u8>());
static pool: [u8; 8] = [
    Register::T3.0 as i32 as u8,
    Register::T4.0 as i32 as u8,
    Register::T5.0 as i32 as u8,
    Register::T6.0 as i32 as u8,
    Register::A4.0 as i32 as u8,
    Register::A5.0 as i32 as u8,
    Register::A6.0 as i32 as u8,
    Register::A7.0 as i32 as u8,
];
const POOL: usize = core::mem::size_of::<[u8; 8]>().wrapping_div(core::mem::size_of::<u8>());
const STATE_K: i32 = RV32REC_SLOTS;
/// Where the registers kept for a resume are, from the generated code's `sp`.
const RESUME_FROM_SP: i32 = STATE_K + crate::rv32rec::RV32REC_RESUME_AT as i32;
static mut sp_push: i32 = 0;
const SLOW_SITES: i32 = 6i32;
const BR_MAX: i32 = 1024i32;
// Generator scratch lives in PSRAM to preserve the internal RAM stack.
#[unsafe(link_section = ".bss.psram")]
static mut rel: Relaxation = Relaxation {
    at: [0; 1024],
    word: [0; 1024],
    mark: [0; 1024],
    n: 0,
    marked: 0,
    base: core::ptr::null(),
    pc: 0,
    back: core::ptr::null(),
    again: 0,
    lost: 0,
    moved: 0,
    r#final: 0,
    far: 0,
};
static mut br_choice: u32 = 0;
#[unsafe(no_mangle)]
static mut rv32rec_room_short: u8 = 0;
const BR_LIMIT: i32 = BR_MAX;
static mut emit_over: u8 = 0;
static mut nf_cut: u8 = 0;
static mut nf_off: u8 = 0;
static mut emit_over_at: u32 = 0;
static mut emit_unit: u32 = 0;
#[unsafe(no_mangle)]
static mut rv32rec_emit_drops: u32 = 0;
#[inline(never)]
#[cold]
unsafe fn emit_past(mut g: *const Generator) -> i32 {
    if (*g).end.is_null() {
        return 1i32;
    }
    rv32rec_room_short = 1u8;
    if emit_over == 0 {
        emit_over_at = emit_unit;
    }
    emit_over = 1u8;
    0i32
}
#[inline(always)]
unsafe fn emit_room(mut g: *mut Generator, mut n: usize) -> i32 {
    if ((*g).end.offset_from((*g).p) >= n as isize) as i32 as core::ffi::c_long != 0 {
        return 1i32;
    }
    emit_past(g)
}
#[inline(always)]
unsafe fn emit16(mut g: *mut Generator, mut h: u16) {
    if emit_room(g, 2usize) != 0 {
        *((*g).p as *mut u16) = h;
    }
    (*g).p = (*g).p.offset(2i32 as isize);
}
#[inline(always)]
unsafe fn emit32(mut g: *mut Generator, mut w: u32) {
    if emit_room(g, 4usize) != 0 {
        *((*g).p as *mut u16).offset(0isize) = w as u16;
        *((*g).p as *mut u16).offset(1isize) = (w >> 16i32) as u16;
    }
    (*g).p = (*g).p.offset(4i32 as isize);
}
unsafe fn emit_relaxed(mut g: *mut Generator, mut w: u32) {
    let mut k: u32 = rel.n;
    let mut mark: i32 = 1i32;
    let mut c: u16 = 0;
    if k < BR_LIMIT as u32 {
        let mut word: u8 = (*g).at.pc.wrapping_sub(rel.pc).wrapping_div(4u32) as u8;
        if word as i32 != rel.word[k as usize] as i32 {
            rel.moved = 1u8;
        }
        rel.word[k as usize] = word;
        rel.at[k as usize] = ((*g).p.offset_from(rel.base) / 2isize) as u16;
        if rel.mark[k as usize] == 0
            && (!rel.back.is_null() && rel.back.offset_from((*g).p) < -2048isize
                || rel.far as i32 != 0)
        {
            rel.mark[k as usize] = 1u8;
            if rel.marked <= k {
                rel.marked = k.wrapping_add(1u32);
            }
        }
        mark = rel.mark[k as usize] as i32;
    }
    rel.n = rel.n.wrapping_add(1);
    if rel.r#final != 0 {
        mark = 2i32;
    }
    if mark == 0
        && (*g).rvc as i32 != 0
        && if w & 0x7fu32 == 0x6fu32 {
            c = rv32rec_rvc_compress_op(w, 0x6fu32);
            c as i32
        } else {
            (w & 0x1f06000u32 == 0 && (w >> 15i32 & 31u32).wrapping_sub(8u32) < 8u32 && {
                c = rv32rec_rvc_compress_op(w, 0x63u32);
                c as i32 != 0
            }) as i32
        } != 0
    {
        emit16(g, c);
        return;
    }
    if mark == 2i32 && w & 0x7fu32 == 0x63u32 {
        emit32(g, w ^ (1u32) << 12i32 | b_type(8i32, 0i32, 0i32, 0u32));
        emit32(g, 0x6fu32);
        return;
    }
    emit32(g, w);
}
unsafe fn move_form(mut w: u32) -> u32 {
    let mut op: u32 = w & 0x7fu32;
    let mut rd: u32 = w >> 7i32 & 31u32;
    let mut f3: u32 = w >> 12i32 & 7u32;
    let mut rs1: u32 = w >> 15i32 & 31u32;
    let mut rs2: u32 = w >> 20i32 & 31u32;
    let mut f7: u32 = w >> 25i32;
    let mut rs: u32 = 0u32;
    if rd == 0 || f3 != 0u32 && f3 != 4u32 && f3 != 6u32 {
        return w;
    }
    if op == 0x13u32 && w >> 20i32 == 0 {
        rs = rs1;
    } else if op == 0x33u32 && (f7 == 0 || f7 == 0x20u32 && f3 == 0) {
        rs = if rs2 == 0 {
            rs1
        } else if rs1 == 0 && f7 == 0 {
            rs2
        } else {
            0u32
        };
    }
    if rs != 0 {
        rs << 20i32 | rd << 7i32 | 0x33u32
    } else {
        w
    }
}
unsafe fn emit_move(mut g: *mut Generator, mut w: u32) -> i32 {
    let mut m: u32 = 0;
    if (*g).rvc == 0 || {
        m = move_form(w);
        m == w
    } {
        return 0i32;
    }
    emit16(g, rv32rec_rvc_compress_op(m, 0x33u32));
    1i32
}
#[inline(never)]
unsafe fn emit_word(mut g: *mut Generator, mut w: u32) {
    if w & 0x7fu32 != 0x13u32 && w & 0x7fu32 != 0x33u32 || emit_move(g, w) == 0 {
        emit32(g, w);
    }
}
#[inline(never)]
unsafe fn emit_op13(mut g: *mut Generator, mut w: u32) {
    let mut c: u16 = 0;
    if (*g).rvc as i32 != 0 && {
        c = rv32rec_rvc_compress_op(w, 0x13u32);
        c as i32 != 0
    } {
        emit16(g, c);
        return;
    }
    if emit_move(g, w) != 0 {
        return;
    }
    emit32(g, w);
}
#[inline(never)]
unsafe fn emit_op33(mut g: *mut Generator, mut w: u32) {
    let mut c: u16 = 0;
    if (*g).rvc as i32 != 0 && {
        c = rv32rec_rvc_compress_op(w, 0x33u32);
        c as i32 != 0
    } {
        emit16(g, c);
        return;
    }
    if emit_move(g, w) != 0 {
        return;
    }
    emit32(g, w);
}
#[inline(never)]
unsafe fn emit_op03(mut g: *mut Generator, mut w: u32) {
    let mut c: u16 = 0;
    if (*g).rvc as i32 != 0 && {
        c = rv32rec_rvc_compress_op(w, 0x3u32);
        c as i32 != 0
    } {
        emit16(g, c);
        return;
    }
    emit32(g, w);
}
#[inline(never)]
unsafe fn emit_op23(mut g: *mut Generator, mut w: u32) {
    let mut c: u16 = 0;
    if (*g).rvc as i32 != 0 && {
        c = rv32rec_rvc_compress_op(w, 0x23u32);
        c as i32 != 0
    } {
        emit16(g, c);
        return;
    }
    emit32(g, w);
}
#[inline(never)]
unsafe fn emit_op37(mut g: *mut Generator, mut w: u32) {
    let mut c: u16 = 0;
    if (*g).rvc as i32 != 0 && {
        c = rv32rec_rvc_compress_op(w, 0x37u32);
        c as i32 != 0
    } {
        emit16(g, c);
        return;
    }
    emit32(g, w);
}
#[inline(never)]
unsafe fn emit_plain(mut g: *mut Generator, mut w: u32) {
    let mut c: u16 = 0;
    if (*g).rvc as i32 != 0 && {
        c = rv32rec_rvc_compress(w);
        c as i32 != 0
    } {
        emit16(g, c);
        return;
    }
    emit32(g, w);
}
#[inline(never)]
unsafe fn emit_jump(mut g: *mut Generator, mut w: u32) {
    let mut op: u32 = w & 0x7fu32;
    let mut c: u16 = 0;
    if (*g).relax as i32 != 0
        && (op == 0x63u32 && w & 0xfe000f80u32 == 0 || op == 0x6fu32 && w >> 12i32 == 0)
    {
        emit_relaxed(g, w);
        return;
    }
    if (*g).rvc as i32 != 0 && op == 0x67u32 && {
        c = rv32rec_rvc_compress_op(w, 0x67u32);
        c as i32 != 0
    } {
        emit16(g, c);
        return;
    }
    emit32(g, w);
}
#[inline(always)]
unsafe fn emit(mut g: *mut Generator, mut w: u32) {
    let mut op: u32 = w & 0x7fu32;
    if op == 0x63u32 || op == 0x6fu32 || op == 0x67u32 {
        emit_jump(g, w);
    } else if rv32rec_rvc_maybe(w) == 0 {
        emit_word(g, w);
    } else if op == 0x13u32 {
        emit_op13(g, w);
    } else if op == 0x33u32 {
        emit_op33(g, w);
    } else if op == 0x3u32 {
        emit_op03(g, w);
    } else if op == 0x23u32 {
        emit_op23(g, w);
    } else if op == 0x37u32 {
        emit_op37(g, w);
    } else {
        emit_plain(g, w);
    };
}
unsafe fn read32(mut p: *const u8) -> u32 {
    *(p as *const u16).offset(0isize) as u32 | (*(p as *const u16).offset(1isize) as u32) << 16i32
}
unsafe fn write32(mut p: *mut u8, mut w: u32) {
    *(p as *mut u16).offset(0isize) = w as u16;
    *(p as *mut u16).offset(1isize) = (w >> 16i32) as u16;
}
unsafe fn r_type(
    mut f7: u32,
    mut rs2: i32,
    mut rs1: i32,
    mut f3: u32,
    mut rd: i32,
    mut op: u32,
) -> u32 {
    if f7 == 0 && f3 == 0 && op == 0x33u32 && rd == rs2 && rs1 != 0 {
        rs2 = rs1;
        rs1 = rd;
    }
    f7 << 25i32
        | (rs2 << 20i32) as u32
        | (rs1 << 15i32) as u32
        | f3 << 12i32
        | (rd << 7i32) as u32
        | op
}
unsafe fn i_type(
    mut imm: i32,
    mut rs1: i32,
    mut f3: u32,
    mut rd: i32,
    mut op: u32,
) -> u32 {
    (imm as u32) << 20i32 | (rs1 << 15i32) as u32 | f3 << 12i32 | (rd << 7i32) as u32 | op
}
unsafe fn s_type(mut imm: i32, mut rs2: i32, mut rs1: i32, mut f3: u32) -> u32 {
    (imm as u32 >> 5i32 & 0x7fu32) << 25i32
        | (rs2 << 20i32) as u32
        | (rs1 << 15i32) as u32
        | f3 << 12i32
        | (imm as u32 & 0x1fu32) << 7i32
        | 0x23u32
}
unsafe fn b_type(mut off: i32, mut rs2: i32, mut rs1: i32, mut f3: u32) -> u32 {
    let mut o: u32 = off as u32;
    (o >> 12i32 & 1u32) << 31i32
        | (o >> 5i32 & 0x3fu32) << 25i32
        | (rs2 << 20i32) as u32
        | (rs1 << 15i32) as u32
        | f3 << 12i32
        | (o >> 1i32 & 0xfu32) << 8i32
        | (o >> 11i32 & 1u32) << 7i32
        | 0x63u32
}
unsafe fn j_type(mut off: i32, mut rd: i32) -> u32 {
    let mut o: u32 = off as u32;
    (o >> 20i32 & 1u32) << 31i32
        | (o >> 1i32 & 0x3ffu32) << 21i32
        | (o >> 11i32 & 1u32) << 20i32
        | (o >> 12i32 & 0xffu32) << 12i32
        | (rd << 7i32) as u32
        | 0x6fu32
}
const C_NOP: i32 = 0x1i32;
unsafe fn sp_move(mut g: *mut Generator, mut n: i32) {
    emit(
        g,
        i_type(
            n,
            Register::SP.0 as i32,
            0u32,
            Register::SP.0 as i32,
            0x13u32,
        ),
    );
    sp_push -= n;
}
unsafe fn fits12(mut v: i32) -> i32 {
    return (-2048i32..2048i32).contains(&v) as i32;
}
unsafe fn li(mut g: *mut Generator, mut rd: i32, mut v: u32) {
    let mut lo: i32 = (v << 20i32) as i32 >> 20i32;
    let mut hi: u32 = v.wrapping_sub(lo as u32);
    if hi != 0 {
        emit(g, hi & 0xfffff000u32 | (rd << 7i32) as u32 | 0x37u32);
        if lo != 0 {
            emit(g, i_type(lo, rd, 0u32, rd, 0x13u32));
        }
    } else {
        emit(g, i_type(lo, Register::X0.0 as i32, 0u32, rd, 0x13u32));
    };
}
unsafe fn li_base(mut g: *mut Generator, mut rd: i32, mut a: u32, mut size: u32) -> i32 {
    let mut lo: i32 = (a << 20i32) as i32 >> 20i32;
    if a.wrapping_sub(lo as u32) != 0 && lo + size as i32 <= 2048i32 {
        emit(
            g,
            a.wrapping_sub(lo as u32) & 0xfffff000u32 | (rd << 7i32) as u32 | 0x37u32,
        );
        return lo;
    }
    li(g, rd, a);
    0i32
}
static mut rv32rec_dyn: u8 = 0;
unsafe fn leave_note(
    mut pc: i32,
    mut target: u32,
    mut next: u32,
    mut fixed: i32,
    mut dload: i32,
    mut ret: i32,
    mut link: i32,
) {
}
unsafe fn leave_ready(mut reg: i32) {}
unsafe fn site_note(mut kind_0: i32, mut st: *const rv32_site) {}
unsafe fn exit_now(mut g: *mut Generator, mut ret: i32) {
    flush_side(g);
    emit(
        g,
        i_type(
            ret,
            Register::X0.0 as i32,
            0u32,
            Register::A0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            0i32,
            Register::S1.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
}
static stub_saved: [u8; 13] = [
    Register::RA.0 as i32 as u8,
    Register::T2.0 as i32 as u8,
    Register::S1.0 as i32 as u8,
    Register::S2.0 as i32 as u8,
    Register::S3.0 as i32 as u8,
    Register::S4.0 as i32 as u8,
    Register::S5.0 as i32 as u8,
    Register::S6.0 as i32 as u8,
    Register::S7.0 as i32 as u8,
    Register::S8.0 as i32 as u8,
    Register::S9.0 as i32 as u8,
    Register::S10.0 as i32 as u8,
    Register::S11.0 as i32 as u8,
];
#[cold]
unsafe fn stub_entry(mut g: *mut Generator, mut env: *const rv32rec_env) {
    emit(
        g,
        i_type(
            -64i32,
            Register::SP.0 as i32,
            0u32,
            Register::SP.0 as i32,
            0x13u32,
        ),
    );
    let mut k: u32 = 0u32;
    while (k as usize) < core::mem::size_of::<[u8; 13]>() {
        emit(
            g,
            s_type(
                (4u32).wrapping_mul(k) as i32,
                stub_saved[k as usize] as i32,
                Register::SP.0 as i32,
                2u32,
            ),
        );
        k = k.wrapping_add(1);
    }
    if !env.is_null() && (*env).tick_live != 0 {
        emit(
            g,
            i_type(
                0i32,
                Register::T1.0 as i32,
                0u32,
                Register::S3.0 as i32,
                0x13u32,
            ),
        );
    }
    emit(
        g,
        i_type(
            0i32,
            Register::SP.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            -64i32,
            Register::A0.0 as i32,
            0u32,
            Register::SP.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        s_type(
            0i32 + sp_push,
            Register::T1.0 as i32,
            Register::SP.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        s_type(
            4i32 + sp_push,
            Register::C3.0 as i32,
            Register::SP.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        s_type(
            8i32 + sp_push,
            Register::T0.0 as i32,
            Register::SP.0 as i32,
            2u32,
        ),
    );
    fixed_load(g);
    if !env.is_null() {
        li(
            g,
            Register::RAM_BASE.0 as i32,
            ((*env).ram as u32).wrapping_sub(0x80000000u32),
        );
    } else {
        emit(
            g,
            i_type(
                840i32 + 64i32 + sp_push,
                Register::S0.0 as i32,
                2u32,
                Register::RAM_BASE.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            0x80000000_u32 & 0xfffff000u32
                | ((Register::RAM_LIMIT.0 as i32) << 7i32) as u32
                | 0x37u32,
        );
        emit(
            g,
            r_type(
                0u32,
                Register::RAM_LIMIT.0 as i32,
                Register::RAM_BASE.0 as i32,
                0u32,
                Register::RAM_BASE.0 as i32,
                0x33u32,
            ),
        );
    }
    emit(
        g,
        0x80200000_u32 & 0xfffff000u32 | ((Register::RAM_LIMIT.0 as i32) << 7i32) as u32 | 0x37u32,
    );
    emit(
        g,
        (0x1f800000i32 >> 10i32) as u32 & 0xfffff000u32
            | ((Register::P1.0 as i32) << 7i32) as u32
            | 0x37u32,
    );
    if env.is_null() || (*env).tick_live == 0 {
        emit(
            g,
            i_type(
                0i32,
                Register::X0.0 as i32,
                0u32,
                Register::S3.0 as i32,
                0x13u32,
            ),
        );
    }
    emit(
        g,
        i_type(
            0i32,
            Register::C2.0 as i32,
            0u32,
            Register::S4.0 as i32,
            0x13u32,
        ),
    );
    emit32(
        g,
        0i32 as u32 & 0xfffff000u32 | ((Register::S1.0 as i32) << 7i32) as u32 | 0x17u32,
    );
    emit32(
        g,
        i_type(
            12i32 + 12i32 + 12i32 + 12i32,
            Register::S1.0 as i32,
            0u32,
            Register::S1.0 as i32,
            0x13u32,
        ),
    );
    emit32(
        g,
        i_type(
            0i32,
            Register::A1.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
}
#[cold]
unsafe fn cb_checks(
    mut g: *mut Generator,
    mut env: *const rv32rec_env,
    mut stop: *mut *mut u8,
    mut n: *mut u32,
) {
    let mut lo: i32 = li_base(
        g,
        Register::A0.0 as i32,
        (*env).cb as u32,
        core::mem::size_of::<rv32rec_cb>() as u32,
    );
    let mut go: *mut u8 = core::ptr::null_mut();
    emit(
        g,
        i_type(
            (lo as usize).wrapping_add(8usize) as i32,
            Register::A0.0 as i32,
            2u32,
            Register::T2.0 as i32,
            0x3u32,
        ),
    );
    go = (*g).p;
    emit(
        g,
        b_type(0i32, Register::T2.0 as i32, Register::S3.0 as i32, 0u32),
    );
    emit(
        g,
        i_type(
            64i32 + sp_push + 4i32 * 26i32,
            Register::S0.0 as i32,
            2u32,
            Register::T2.0 as i32,
            0x3u32,
        ),
    );
    let previous0 = *n;
    *n = (*n).wrapping_add(1);
    *stop.offset(previous0 as isize) = (*g).p;
    emit(
        g,
        b_type(0i32, Register::T2.0 as i32, Register::T1.0 as i32, 0u32),
    );
    emit(
        g,
        i_type(
            (lo as usize).wrapping_add(0usize) as i32,
            Register::A0.0 as i32,
            2u32,
            Register::T2.0 as i32,
            0x3u32,
        ),
    );
    let previous1 = *n;
    *n = (*n).wrapping_add(1);
    *stop.offset(previous1 as isize) = (*g).p;
    emit(
        g,
        b_type(0i32, Register::T2.0 as i32, Register::S3.0 as i32, 5u32),
    );
    emit(
        g,
        i_type(
            (lo as usize).wrapping_add(4usize) as i32,
            Register::A0.0 as i32,
            2u32,
            Register::T2.0 as i32,
            0x3u32,
        ),
    );
    let previous2 = *n;
    *n = (*n).wrapping_add(1);
    *stop.offset(previous2 as isize) = (*g).p;
    emit(
        g,
        b_type(0i32, Register::T2.0 as i32, Register::X0.0 as i32, 5u32),
    );
    emit(
        g,
        i_type(
            -1i32,
            Register::T2.0 as i32,
            0u32,
            Register::T2.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        s_type(
            (lo as usize).wrapping_add(4usize) as i32,
            Register::T2.0 as i32,
            Register::A0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        s_type(
            (lo as usize).wrapping_add(8usize) as i32,
            Register::S3.0 as i32,
            Register::A0.0 as i32,
            2u32,
        ),
    );
    patch(go, (*g).p);
    emit(
        g,
        i_type(
            16i32 - 12i32,
            Register::T0.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
}
#[unsafe(no_mangle)]
static mut rv32rec_resume_body: usize = 0;
#[unsafe(no_mangle)]
static mut rv32rec_resume_save: usize = 0;
#[unsafe(no_mangle)]
#[cold]
unsafe extern "C" fn rv32rec_stub(
    mut out: *mut c_void,
    mut env: *const rv32rec_env,
    mut cb_entry: *mut usize,
) -> usize {
    let mut g: Generator = Generator {
        p: out as *mut u8,
        base: out as *mut u8,
        c_call: core::ptr::null_mut(),
        env: core::ptr::null::<rv32rec_env>(),
        exits: core::ptr::null_mut::<rv32rec_exit>(),
        nexits: 0,
        trap: core::ptr::null_mut::<trap>(),
        ntrap: 0,
        slow: core::ptr::null_mut::<slow>(),
        nslow: 0,
        due: core::ptr::null_mut::<due>(),
        ndue: 0,
        nsel: 0,
        nf_need: 0,
        at: FaultSite { pc: 0, bd: 0 },
        gte_clr: 0,
        ready: pend { reg: 0, word: 0 },
        delayed: pend { reg: 0, word: 0 },
        cur: pend { reg: 0, word: 0 },
        step: 0,
        r#dyn: 0,
        rvc: (if !env.is_null() {
            (*env).rvc as i32
        } else {
            0i32
        }) as u8,
        relax: 0,
        build: 0,
        seen: 0,
        cached: [0; 8],
        victim: 0,
        pinned: 0,
        dirty: 0,
        ld_to: 0,
        ld_in: 0,
        ld_host: 0,
        bpc: 0,
        hp_mask: 0,
        t1: 0,
        end: core::ptr::null_mut(),
        gte: 0,
        gte_lat: 0,
        gte_pc: 0,
        md: 0,
        md_lat: 0,
        md_pc: 0,
        bz: 0,
        bz_lat: 0,
        bz_slow: 0,
        bz_n: 0,
        bz_pc: 0,
    };
    let mut island_exit: *mut u8 = core::ptr::null_mut();
    let mut head_exit: *mut u8 = core::ptr::null_mut();
    let mut leave_to: *mut u8 = core::ptr::null_mut();
    let mut exit: *mut u8 = core::ptr::null_mut();
    let mut site: *mut u8 = core::ptr::null_mut();
    let mut head_0: *mut u8 = core::ptr::null_mut();
    let mut leave: *mut u8 = core::ptr::null_mut();
    let mut stop: [*mut u8; 10] = [core::ptr::null_mut(); 10];
    let mut isave: *mut u8 = core::ptr::null_mut();
    let mut k: u32 = 0;
    let mut n: u32 = 0u32;
    sp_push = 0i32;
    stub_entry(&raw mut g, env);
    emit32(
        &raw mut g,
        i_type(
            -8i32,
            Register::T0.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    leave = g.p;
    emit32(&raw mut g, j_type(0i32, Register::X0.0 as i32));
    emit32(
        &raw mut g,
        i_type(
            0i32,
            Register::X0.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x13u32,
        ),
    );
    island_exit = g.p;
    emit32(
        &raw mut g,
        i_type(
            -8i32,
            Register::T0.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    isave = g.p;
    emit32(&raw mut g, j_type(0i32, Register::X0.0 as i32));
    emit32(
        &raw mut g,
        i_type(
            0i32,
            Register::X0.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x13u32,
        ),
    );
    head_exit = g.p;
    emit32(
        &raw mut g,
        i_type(
            -12i32,
            Register::T0.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    patch(leave, g.p);
    leave_to = g.p;
    emit32(
        &raw mut g,
        s_type(
            520i32 + 64i32 + sp_push,
            Register::T1.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit32(
        &raw mut g,
        i_type(
            (rv32rec_reason::RV32REC_X_DUE.0 as i32) << 1i32 | 1i32,
            Register::X0.0 as i32,
            0u32,
            Register::A0.0 as i32,
            0x13u32,
        ),
    );
    exit = g.p;
    fixed_store(&raw mut g);
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::S3.0 as i32,
            0u32,
            Register::A1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0i32 + sp_push,
            Register::SP.0 as i32,
            2u32,
            Register::SP.0 as i32,
            0x3u32,
        ),
    );
    k = 0u32;
    while (k as usize) < core::mem::size_of::<[u8; 13]>() {
        emit(
            &raw mut g,
            i_type(
                (4u32).wrapping_mul(k) as i32,
                Register::SP.0 as i32,
                2u32,
                stub_saved[k as usize] as i32,
                0x3u32,
            ),
        );
        k = k.wrapping_add(1);
    }
    emit(
        &raw mut g,
        i_type(
            64i32,
            Register::SP.0 as i32,
            0u32,
            Register::SP.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    patch(isave, g.p);
    rv32rec_resume_save = g.p.offset_from(out as *mut u8) as usize;
    k = 0u32;
    while (k as usize) < POOL {
        emit(
            &raw mut g,
            s_type(
                RESUME_FROM_SP + 4i32 * k as i32,
                pool[k as usize] as i32,
                Register::SP.0 as i32,
                2u32,
            ),
        );
        k = k.wrapping_add(1);
    }
    emit(
        &raw mut g,
        s_type(
            RESUME_FROM_SP
                + 4i32
                    * core::mem::size_of::<[u8; 8]>().wrapping_div(core::mem::size_of::<u8>())
                        as i32,
            Register::S2.0 as i32,
            Register::SP.0 as i32,
            2u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(
            RESUME_FROM_SP
                + 4i32
                    * core::mem::size_of::<[u8; 8]>().wrapping_div(core::mem::size_of::<u8>())
                        as i32
                + 4i32,
            Register::T0.0 as i32,
            Register::SP.0 as i32,
            2u32,
        ),
    );
    emit32(&raw mut g, j_type(0i32, Register::X0.0 as i32));
    patch(g.p.offset(-(4i32 as isize)), leave_to);
    rv32rec_resume_body = g.p.offset_from(out as *mut u8) as usize;
    k = 0u32;
    while (k as usize) < POOL {
        emit(
            &raw mut g,
            i_type(
                RESUME_FROM_SP + 4i32 * k as i32,
                Register::SP.0 as i32,
                2u32,
                pool[k as usize] as i32,
                0x3u32,
            ),
        );
        k = k.wrapping_add(1);
    }
    emit(
        &raw mut g,
        i_type(
            RESUME_FROM_SP
                + 4i32
                    * core::mem::size_of::<[u8; 8]>().wrapping_div(core::mem::size_of::<u8>())
                        as i32,
            Register::SP.0 as i32,
            2u32,
            Register::S2.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            RESUME_FROM_SP
                + 4i32
                    * core::mem::size_of::<[u8; 8]>().wrapping_div(core::mem::size_of::<u8>())
                        as i32
                + 4i32,
            Register::SP.0 as i32,
            2u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(
            RESUME_FROM_SP
                + 4i32
                    * core::mem::size_of::<[u8; 8]>().wrapping_div(core::mem::size_of::<u8>())
                        as i32
                + 4i32,
            Register::X0.0 as i32,
            Register::SP.0 as i32,
            2u32,
        ),
    );
    emit32(
        &raw mut g,
        i_type(
            0i32,
            Register::T0.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    *cb_entry = 0usize;
    if env.is_null() || (*env).cb == 0 {
        return g.p.offset_from(out as *mut u8) as usize;
    }
    *cb_entry = g.p.offset_from(out as *mut u8) as usize;
    stub_entry(&raw mut g, env);
    emit32(
        &raw mut g,
        i_type(
            -8i32,
            Register::T0.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    emit32(&raw mut g, j_type(0i32, Register::X0.0 as i32));
    patch(g.p.offset(-(4i32 as isize)), leave_to);
    emit32(
        &raw mut g,
        i_type(
            0i32,
            Register::X0.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x13u32,
        ),
    );
    emit32(
        &raw mut g,
        i_type(
            -8i32,
            Register::T0.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    emit32(
        &raw mut g,
        i_type(
            -3i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    site = g.p;
    emit32(&raw mut g, j_type(0i32, Register::X0.0 as i32));
    emit32(
        &raw mut g,
        i_type(
            -12i32,
            Register::T0.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    head_0 = g.p;
    emit32(&raw mut g, j_type(0i32, Register::X0.0 as i32));
    emit32(
        &raw mut g,
        i_type(
            0i32,
            Register::X0.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x13u32,
        ),
    );
    emit(&raw mut g, j_type(0i32, Register::X0.0 as i32));
    patch(g.p.offset(-(4i32 as isize)), exit);
    patch(site, g.p);
    patch(head_0, g.p);
    cb_checks(&raw mut g, env, &raw mut stop as *mut *mut u8, &raw mut n);
    while n != 0 {
        n = n.wrapping_sub(1);
        patch(stop[n as usize], g.p);
    }
    emit(
        &raw mut g,
        i_type(
            1i32,
            Register::T0.0 as i32,
            7u32,
            Register::T2.0 as i32,
            0x13u32,
        ),
    );
    site = g.p;
    emit(
        &raw mut g,
        b_type(0i32, Register::X0.0 as i32, Register::T2.0 as i32, 0u32),
    );
    emit(
        &raw mut g,
        i_type(
            3i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(&raw mut g, j_type(0i32, Register::X0.0 as i32));
    patch(g.p.offset(-(4i32 as isize)), island_exit);
    patch(site, g.p);
    emit(&raw mut g, j_type(0i32, Register::X0.0 as i32));
    patch(g.p.offset(-(4i32 as isize)), head_exit);
    g.p.offset_from(out as *mut u8) as usize
}
static mut patch_failed: i32 = 0;
static mut tail_far: u8 = 0;
unsafe fn br_find(mut site: *const u8) -> i32 {
    let mut lo: u32 = 0u32;
    let mut n: u32 = if rel.n < BR_LIMIT as u32 {
        rel.n
    } else {
        BR_LIMIT as u32
    };
    let mut hi: u32 = n;
    let mut h: u32 = 0;
    if site < rel.base {
        return -1i32;
    }
    h = (site.offset_from(rel.base) / 2isize) as u32;
    while lo < hi {
        let mut mid: u32 = lo.wrapping_add(hi).wrapping_div(2u32);
        if (rel.at[mid as usize] as u32) < h {
            lo = mid.wrapping_add(1u32);
        } else {
            hi = mid;
        }
    }
    if lo < n && rel.at[lo as usize] as u32 == h {
        lo as i32
    } else {
        -1i32
    }
}
unsafe fn relax_raise(mut site: *const u8, mut mark: i32) {
    let mut k: i32 = br_find(site);
    patch_failed = 1i32;
    if k >= 0i32 && (rel.mark[k as usize] as i32) < mark {
        rel.mark[k as usize] = mark as u8;
        if rel.marked <= k as u32 {
            rel.marked = (k + 1i32) as u32;
        }
        rel.again = 1u8;
    } else {
        rel.lost = 1u8;
    };
}
unsafe fn patch(mut site: *mut u8, mut target: *const u8) {
    let mut c: u16 = 0;
    let mut w: u32 = 0;
    let mut off: isize = 0;
    if emit_over != 0 {
        return;
    }
    c = *(site as *const u16);
    if c as i32 & 3i32 != 3i32 {
        off = target.offset_from(site);
        if c as i32 >> 13i32 == 5i32 || c as i32 >> 13i32 == 1i32 {
            if (-2048isize..2048isize).contains(&off) {
                *(site as *mut u16) = ((5u32) << 13i32
                    | ((off >> 11i32 & 1isize) << 12i32) as u32
                    | ((off >> 4i32 & 1isize) << 11i32) as u32
                    | ((off >> 8i32 & 3isize) << 9i32) as u32
                    | ((off >> 10i32 & 1isize) << 8i32) as u32
                    | ((off >> 6i32 & 1isize) << 7i32) as u32
                    | ((off >> 7i32 & 1isize) << 6i32) as u32
                    | ((off >> 1i32 & 7isize) << 3i32) as u32
                    | ((off >> 5i32 & 1isize) << 2i32) as u32
                    | 1u32) as u16;
            } else {
                relax_raise(site, 1i32);
            }
        } else if (-256isize..256isize).contains(&off) {
            *(site as *mut u16) = (c as isize & 0xe380isize
                | (off >> 8i32 & 1isize) << 12i32
                | (off >> 3i32 & 3isize) << 10i32
                | (off >> 6i32 & 3isize) << 5i32
                | (off >> 1i32 & 3isize) << 3i32
                | (off >> 5i32 & 1isize) << 2i32
                | 1isize) as u16;
        } else {
            relax_raise(
                site,
                if (-4096isize..4096isize).contains(&off) {
                    1i32
                } else {
                    2i32
                },
            );
        }
        return;
    }
    w = read32(site);
    if w == w & 0x1fff07fu32 | b_type(8i32, 0i32, 0i32, 0u32)
        && read32(site.offset(4i32 as isize)) == 0x6fu32
    {
        site = site.offset(4i32 as isize);
        w = 0x6fu32;
    }
    off = target.offset_from(site);
    if w & 0x7fu32 == 0x6fu32 {
        if !(-((1isize) << 20i32)..(1isize) << 20i32).contains(&off) {
            patch_failed = 1i32;
        }
        w = j_type(off as i32, (w >> 7i32 & 31u32) as i32);
    } else {
        if !(-4096isize..4096isize).contains(&off) {
            relax_raise(site, 2i32);
        }
        w = b_type(off as i32, 0i32, 0i32, 0u32) | w & 0x1fff07fu32;
    }
    write32(site, w);
}
unsafe fn emit_back(mut g: *mut Generator, mut target: *const u8) {
    let mut site: *mut u8 = (*g).p;
    rel.back = target;
    emit(g, j_type(0i32, Register::X0.0 as i32));
    rel.back = core::ptr::null();
    patch(site, target);
}
unsafe fn b_dest(mut p: *const u8) -> *const u8 {
    let mut v: u32 = read32(p);
    let mut off: i32 = 0;
    if v & 3u32 != 3u32 || v & 0x7fu32 != 0x63u32 {
        return core::ptr::null();
    }
    off = (((v >> 31i32) << 12i32
        | (v >> 25i32 & 0x3fu32) << 5i32
        | (v >> 8i32 & 15u32) << 1i32
        | (v >> 7i32 & 1u32) << 11i32)
        << 19i32) as i32
        >> 19i32;
    p.offset(off as isize)
}
const EXIT_BYTES: i32 = 36i32;
const TRAP_BYTES: usize = 120usize.wrapping_add(4usize.wrapping_mul(POOL));
const SLOW_BYTES: usize = 192usize
    .wrapping_add(8usize.wrapping_mul(POOL))
    .wrapping_add(8usize)
    .wrapping_add((16i32 * HP_MAX) as usize)
    .wrapping_add(4usize);
const DUE_BYTES: i32 = 24i32;
const SEL_BYTES: i32 = 2i32 * DUE_BYTES + 16i32;
const STEP_BYTES: i32 = 4i32 * RV32REC_INSN_ROOM;
static mut exit_checked: i32 = 0;
unsafe fn exit_slot(mut g: *mut Generator, mut target: u32, mut branch: i32) {
    let mut e: *mut rv32rec_exit = core::ptr::null_mut::<rv32rec_exit>();
    flush_side(g);
    leave_note(
        PcMode::RV32_PC_CONST.0 as i32,
        target,
        0u32,
        HostEffect::RV32_FX_HOST.0 as i32,
        0i32,
        if branch != 0 {
            (rv32rec_reason::RV32REC_X_BRANCH.0 as i32) << 1i32 | 1i32
        } else {
            (rv32rec_reason::RV32REC_X_CUT.0 as i32) << 1i32
        },
        (target != (*(*g).env).bios_check && !(*g).exits.is_null()) as i32,
    );
    if target != (*(*g).env).bios_check && !(*g).exits.is_null() {
        let previous46 = (*g).nexits;
        (*g).nexits = (*g).nexits.wrapping_add(1);
        e = (*g).exits.offset(previous46 as isize);
        (*e).slot = (*g).p.offset_from((*g).base) as u32;
        (*e).target = target;
        (*e).check = (branch != 0 && exit_checked == 0) as i32 as u8;
        (*e).prepare = 0u16;
        (*e).branch = 0u16;
        emit32(
            g,
            i_type(
                0i32,
                Register::X0.0 as i32,
                0u32,
                Register::X0.0 as i32,
                0x13u32,
            ),
        );
        emit32(
            g,
            i_type(
                0i32,
                Register::X0.0 as i32,
                0u32,
                Register::X0.0 as i32,
                0x13u32,
            ),
        );
    }
    let mut env: *const rv32rec_env = (*g).env;
    let mut r#fn: usize = (*env).exit_tail[(branch == 0) as i32 as usize];
    if r#fn != 0 {
        let mut at: u32 = 0;
        let mut to: u32 = 0;
        if (*g).p as usize & 2usize != 0 {
            emit16(g, C_NOP as u16);
        }
        at = (*env)
            .code_seen
            .wrapping_add(((*g).p as usize).wrapping_sub((*env).code_host) as u32)
            as u32;
        to = (*env)
            .copy
            .wrapping_add(r#fn.wrapping_sub((*env).shared as usize) as u32);
        if (*g).build == 0
            && (*env).copy != 0
            && r#fn.wrapping_sub((*env).shared as usize) < (*env).shared_size as usize
            && to.wrapping_sub(at) as i32 >= -((1i32) << 20i32)
            && (to.wrapping_sub(at) as i32) < (1i32) << 20i32
        {
            emit32(g, j_type(to.wrapping_sub(at) as i32, Register::RA.0 as i32));
        } else {
            let mut lo: i32 = ((r#fn as u32) << 20i32) as i32 >> 20i32;
            emit32(
                g,
                (r#fn as u32).wrapping_sub(lo as u32) & 0xfffff000u32
                    | ((Register::RA.0 as i32) << 7i32) as u32
                    | 0x37u32,
            );
            emit32(
                g,
                i_type(
                    lo,
                    Register::RA.0 as i32,
                    0u32,
                    Register::RA.0 as i32,
                    0x13u32,
                ),
            );
            emit32(
                g,
                i_type(
                    0i32,
                    Register::RA.0 as i32,
                    0u32,
                    Register::RA.0 as i32,
                    0x67u32,
                ),
            );
        }
        if emit_room(g, 4usize) != 0 {
            write32((*g).p, target);
        }
        (*g).p = (*g).p.offset(4i32 as isize);
        return;
    }
    li(g, Register::T0.0 as i32, target);
    emit(
        g,
        s_type(
            520i32 + 64i32 + sp_push,
            Register::T0.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        i_type(
            if branch != 0 {
                (rv32rec_reason::RV32REC_X_BRANCH.0 as i32) << 1i32 | 1i32
            } else {
                (rv32rec_reason::RV32REC_X_CUT.0 as i32) << 1i32
            },
            Register::X0.0 as i32,
            0u32,
            Register::A0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            0i32,
            Register::S1.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
}
unsafe fn due_island(
    mut g: *mut Generator,
    mut site: *mut u8,
    mut target: u32,
    mut back: *mut u8,
) {
    if (*g).p as usize & 2usize != 0 {
        emit16(g, C_NOP as u16);
    }
    if emit_room(g, 4usize) != 0 {
        write32((*g).p, target);
    }
    (*g).p = (*g).p.offset(4i32 as isize);
    patch(site, (*g).p);
    emit32(
        g,
        i_type(
            -(12i32
                + 12i32
                + if (*(*g).env).cb != 0 && (target == 0x80001000u32 || target == 0x80000080u32) {
                    12i32
                } else {
                    0i32
                }),
            Register::S1.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x67u32,
        ),
    );
    emit_back(g, back);
}
unsafe fn sel_island(mut g: *mut Generator, mut d: *mut due, mut dest_0: *mut u8) {
    let mut t: *mut u8 = core::ptr::null_mut();
    let mut n: *mut u8 = core::ptr::null_mut();
    patch((*d).site, (*g).p);
    t = cond_branch(g, (*d).code, (*d).x as i32, (*d).y as i32, 1i32);
    n = (*g).p;
    emit(g, j_type(0i32, Register::X0.0 as i32));
    due_island(g, t, (*d).target, dest_0);
    due_island(g, n, (*d).next, (*d).nt);
}
const SLOWS_MAX: i32 = 2i32 * RV32REC_BLOCK_INSNS;
const TRAPS_MAX: i32 = RV32REC_BLOCK_INSNS;
const DUES_MAX: i32 = 2i32 * RV32REC_BLOCK_INSNS + 2i32;
const SLOWS_CAP: i32 = SLOWS_MAX;
unsafe fn exit_if_due(mut g: *mut Generator, mut target: u32, mut fall: i32) -> *mut u8 {
    let mut due: *mut u8 = core::ptr::null_mut();
    let mut j: *mut u8 = core::ptr::null_mut();
    if target != (*(*g).env).bios_check && tail_far == 0 {
        let mut d: *mut due = core::ptr::null_mut::<due>();
        let previous58 = (*g).ndue;
        (*g).ndue = (*g).ndue.wrapping_add(1);
        d = (*g).due.offset(previous58 as isize);
        (*d).site = (*g).p;
        (*d).target = target;
        (*d).sel = 0u8;
        emit(
            g,
            b_type(0i32, Register::S4.0 as i32, Register::S3.0 as i32, 5u32),
        );
        j = (*g).p;
        (*d).back = j;
        if fall == 0 {
            emit(g, j_type(0i32, Register::X0.0 as i32));
        }
        leave_note(
            PcMode::RV32_PC_CONST.0 as i32,
            target,
            0u32,
            HostEffect::RV32_FX_HOST.0 as i32,
            0i32,
            (rv32rec_reason::RV32REC_X_DUE.0 as i32) << 1i32 | 1i32,
            0i32,
        );
        return if fall != 0 { core::ptr::null_mut() } else { j };
    }
    leave_note(
        PcMode::RV32_PC_CONST.0 as i32,
        target,
        0u32,
        HostEffect::RV32_FX_HOST.0 as i32,
        0i32,
        (rv32rec_reason::RV32REC_X_DUE.0 as i32) << 1i32 | 1i32,
        0i32,
    );
    if target != (*(*g).env).bios_check {
        due = (*g).p;
        emit(
            g,
            b_type(0i32, Register::S4.0 as i32, Register::S3.0 as i32, 5u32),
        );
        j = (*g).p;
        emit(g, j_type(0i32, Register::X0.0 as i32));
        due_island(g, due, target, j);
        return j;
    }
    li(g, Register::T0.0 as i32, target);
    emit(
        g,
        s_type(
            520i32 + 64i32 + sp_push,
            Register::T0.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    exit_now(g, (rv32rec_reason::RV32REC_X_DUE.0 as i32) << 1i32 | 1i32);
    core::ptr::null_mut()
}
#[inline(always)]
unsafe fn exit_pc(mut g: *mut Generator, mut target: u32, mut ret: i32, mut dload: i32) {
    leave_note(
        PcMode::RV32_PC_CONST.0 as i32,
        target,
        0u32,
        HostEffect::RV32_FX_HOST.0 as i32,
        dload,
        ret,
        0i32,
    );
    li(g, Register::T0.0 as i32, target);
    emit(
        g,
        s_type(
            520i32 + 64i32 + sp_push,
            Register::T0.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    exit_now(g, ret);
}
unsafe fn stop_pc(mut env: *const rv32rec_env, mut pc: u32) -> i32 {
    ((*env).cb != 0 && (pc == 0x80001000u32 || pc == 0x80000080u32)) as i32
}
unsafe fn head(mut g: *mut Generator, mut pc: u32) {
    let mut stop: i32 = stop_pc((*g).env, pc);
    if emit_room(g, 4usize) != 0 {
        write32((*g).p, pc);
    }
    (*g).p = (*g).p.offset(4i32 as isize);
    leave_note(
        PcMode::RV32_PC_CONST.0 as i32,
        pc,
        0u32,
        HostEffect::RV32_FX_HOST.0 as i32,
        0i32,
        (rv32rec_reason::RV32REC_X_DUE.0 as i32) << 1i32 | 1i32,
        0i32,
    );
    if stop == 0 {
        emit32(
            g,
            i_type(
                0i32,
                Register::X0.0 as i32,
                0u32,
                Register::X0.0 as i32,
                0x13u32,
            ),
        );
    }
    emit32(
        g,
        i_type(
            if stop != 0 {
                -(12i32 + 12i32 + 12i32)
            } else {
                -12i32
            },
            Register::S1.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x67u32,
        ),
    );
    if stop != 0 {
        emit32(
            g,
            i_type(
                0i32,
                Register::X0.0 as i32,
                0u32,
                Register::X0.0 as i32,
                0x13u32,
            ),
        );
    }
    emit32(
        g,
        b_type(
            4i32 - 12i32,
            Register::S4.0 as i32,
            Register::S3.0 as i32,
            5u32,
        ),
    );
}
#[inline]
unsafe fn tk(mut g: *const Generator, mut n: u32) -> u32 {
    if (*(*g).env).tick as i32 != 0 {
        n.wrapping_mul((*(*g).env).tick_st)
    } else {
        n
    }
}
unsafe fn flush_cycles(mut g: *mut Generator, mut n: u32) {
    if n == 0 {
        return;
    }
    n = tk(g, n) as u32;
    if fits12(n as i32) != 0 {
        emit(
            g,
            i_type(
                n as i32,
                Register::S3.0 as i32,
                0u32,
                Register::S3.0 as i32,
                0x13u32,
            ),
        );
    } else {
        li(g, Register::T1.0 as i32, n);
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::S3.0 as i32,
                0u32,
                Register::S3.0 as i32,
                0x33u32,
            ),
        );
    };
}
unsafe fn site_here(
    mut g: *const Generator,
    mut st: *mut rv32_site,
    mut pending: u32,
    mut phase: i32,
) {
    (*st).pc = (*g).at.pc;
    (*st).pending = pending;
    (*st).phase = phase as u8;
    (*st).bd = (*g).at.bd;
    (*st).fixed = HostEffect::RV32_FX_HOST.0 as i32 as u8;
    (*st).dload = (*g).cur.reg;
    (*st).dword = (*g).cur.word;
    (*st).ddyn = (*g).r#dyn;
    memcpy(
        &raw mut (*st).cached as *mut i8 as *mut c_void,
        &raw const (*g).cached as *const i8 as *const c_void,
        core::mem::size_of::<[i8; 8]>(),
    );
    (*st).dirty = (*g).dirty as u32;
    (*st).busy = ((*g).bz as i32 != 0 && busy_live(g) != 0) as i32 as u8;
    (*st).busy_lat = (*g).bz_lat;
    (*st).busy_chk = (*g).bz_slow;
    (*st).busy_n = (*g).bz_n;
}
unsafe fn site_regs(mut g: *const Generator, mut st: *mut rv32_site) {
    memcpy(
        &raw mut (*st).cached as *mut i8 as *mut c_void,
        &raw const (*g).cached as *const i8 as *const c_void,
        core::mem::size_of::<[i8; 8]>(),
    );
    (*st).dirty = (*g).dirty as u32;
}
const RV32REC_HP_MAX: i32 = 5i32;
const HP_MAX: i32 = RV32REC_HP_MAX;
const RV32REC_F1A: i32 = 1i32;
const RV32REC_F2: i32 = 1i32;
const RV32REC_F3: i32 = 1i32;
static mut t1_slot_store: i32 = 0;
#[unsafe(link_section = ".bss.psram")]
static mut t1_role: [u8; 128] = [0; 128];
#[unsafe(link_section = ".bss.psram")]
static mut t1_wmax: [u8; 128] = [0; 128];
#[unsafe(link_section = ".bss.psram")]
static mut t1_lo: [i16; 128] = [0; 128];
#[unsafe(link_section = ".bss.psram")]
static mut t1_hi: [i16; 128] = [0; 128];
#[unsafe(link_section = ".bss.psram")]
static mut t1_of: [u16; 128] = [0; 128];
#[unsafe(link_section = ".bss.psram")]
static mut t1_cnt: [u16; 128] = [0; 128];
#[unsafe(link_section = ".bss.psram")]
static mut t1_st: [u8; 128] = [0; 128];
#[unsafe(link_section = ".bss.psram")]
static mut t1_keep_at: [u32; 128] = [0; 128];
static mut t1_planned: u8 = 0;
#[unsafe(link_section = ".bss.psram")]
static mut t1_pre: [u8; 128] = [0; 128];
#[unsafe(link_section = ".bss.psram")]
static mut sp_val: [u32; 128] = [0; 128];
#[unsafe(link_section = ".bss.psram")]
static mut sp_ok: [u8; 128] = [0; 128];
#[unsafe(link_section = ".bss.psram")]
static mut sp_ld: [u8; 128] = [0; 128];
static mut t1_f3: u8 = 0;
#[unsafe(link_section = ".bss.psram")]
static mut jk_want: [u32; 128] = [0; 128];
#[unsafe(link_section = ".bss.psram")]
static mut jk_need: [u8; 128] = [0; 128];
#[unsafe(link_section = ".bss.psram")]
static mut jk_n: [u8; 128] = [0; 128];
#[unsafe(link_section = ".bss.psram")]
static mut jk_back: [u8; 128] = [0; 128];
#[unsafe(link_section = ".bss.psram")]
static mut jk_tag: [[i8; 8]; 128] = [[0; 8]; 128];
static mut jk_any: u8 = 0;
#[inline(never)]
unsafe fn hp_kill_slot(mut g: *mut Generator, mut r: i32) {
    let mut m: u32 = (*g).hp_mask as u32;
    while m != 0 {
        let mut k: u32 = m.trailing_zeros() as i32 as u32;
        if (*g).cached[k as usize] as i32 == 31i32 + r {
            (*g).cached[k as usize] = -1_i8;
            (*g).hp_mask = ((*g).hp_mask as u32 & !((1u32) << k)) as u8;
        }
        m &= m.wrapping_sub(1u32);
    }
}
#[inline(always)]
unsafe fn hp_kill(mut g: *mut Generator, mut r: i32) {
    if (*g).hp_mask != 0 {
        hp_kill_slot(g, r);
    }
}
#[inline(always)]
unsafe fn t1_evict(mut g: *mut Generator, mut k: u32) {
    if (*g).hp_mask as i32 >> k & 1i32 != 0 {
        hp_kill(g, (*g).cached[k as usize] as i32 - 31i32);
    }
}
unsafe fn cache_reset(mut g: *mut Generator) {
    let mut k: u32 = 0u32;
    while (k as usize) < POOL {
        (*g).cached[k as usize] = -1_i8;
        k = k.wrapping_add(1);
    }
    (*g).pinned = 0u32;
    (*g).hp_mask = 0u8;
}
unsafe fn wb_store(mut g: *mut Generator, mut mask: u32) {
    while mask != 0 {
        let mut k: u32 = mask.trailing_zeros() as i32 as u32;
        emit(
            g,
            s_type(
                64i32 + sp_push + 4i32 * (*g).cached[k as usize] as i32,
                pool[k as usize] as i32,
                Register::S0.0 as i32,
                2u32,
            ),
        );
        mask &= mask.wrapping_sub(1u32);
    }
}
unsafe fn flush_side(mut g: *mut Generator) {
    wb_store(g, (*g).dirty as u32);
}
unsafe fn flush_main(mut g: *mut Generator) {
    wb_store(g, (*g).dirty as u32);
    (*g).dirty = 0u8;
}
unsafe fn piece_state(mut g: *mut Generator, mut st: *const rv32_site) {
    memcpy(
        &raw mut (*g).cached as *mut i8 as *mut c_void,
        &raw const (*st).cached as *const i8 as *const c_void,
        core::mem::size_of::<[i8; 8]>(),
    );
    (*g).dirty = (*st).dirty as u8;
    (*g).pinned = 0u32;
    (*g).hp_mask = 0u8;
    (*g).ld_host = 0u8;
    let mut k: u32 = 0u32;
    while (k as usize) < POOL {
        if (*g).cached[k as usize] as i32 >= 32i32 {
            (*g).hp_mask = ((*g).hp_mask as u32 | (1u32) << k) as u8;
        }
        k = k.wrapping_add(1);
    }
}
static mut fall_ps: pool_state = pool_state {
    cached: [0; 8],
    dirty: 0,
    hp_mask: 0,
};
unsafe fn pool_save(mut g: *const Generator, mut ps: *mut pool_state) {
    memcpy(
        &raw mut (*ps).cached as *mut i8 as *mut c_void,
        &raw const (*g).cached as *const i8 as *const c_void,
        core::mem::size_of::<[i8; 8]>(),
    );
    (*ps).dirty = (*g).dirty;
    (*ps).hp_mask = (*g).hp_mask;
}
unsafe fn pool_restore(mut g: *mut Generator, mut ps: *const pool_state) {
    memcpy(
        &raw mut (*g).cached as *mut i8 as *mut c_void,
        &raw const (*ps).cached as *const i8 as *const c_void,
        core::mem::size_of::<[i8; 8]>(),
    );
    (*g).dirty = (*ps).dirty;
    (*g).hp_mask = (*ps).hp_mask;
    if RV32REC_F1A == 0 {
        let mut m: u32 = (*ps).hp_mask as u32;
        while m != 0 {
            (*g).cached[m.trailing_zeros() as i32 as usize] = -1_i8;
            m &= m.wrapping_sub(1u32);
        }
        (*g).hp_mask = 0u8;
    }
    (*g).pinned = 0u32;
}
unsafe fn piece_clean(mut g: *mut Generator) {
    (*g).dirty = 0u8;
    cache_reset(g);
}
unsafe fn cache_begin(mut g: *mut Generator) {
    (*g).pinned = 0u32;
}
unsafe fn cache_find(mut g: *const Generator, mut r: i32) -> i32 {
    let mut k: u32 = 0u32;
    while (k as usize) < POOL {
        if (*g).cached[k as usize] as i32 == r {
            return k as i32;
        }
        k = k.wrapping_add(1);
    }
    -1i32
}
unsafe fn cache_slot(mut g: *mut Generator, mut r: i32) -> i32 {
    let mut k: i32 = cache_find(g, r);
    if k < 0i32 {
        let mut n: u32 = 0u32;
        loop {
            let previous44 = (*g).victim;
            (*g).victim = (*g).victim.wrapping_add(1);
            k = previous44.wrapping_rem(POOL as u32) as i32;
            if !((*g).pinned >> k & 1u32 != 0
                || (*g).hp_mask as i32 >> k & 1i32 != 0 && {
                    let previous45 = n;
                    n = n.wrapping_add(1);
                    previous45 < POOL as u32
                })
            {
                break;
            }
        }
        if (*g).dirty as i32 >> k & 1i32 != 0 {
            wb_store(g, (1u32) << k);
            (*g).dirty = ((*g).dirty as u32 & !((1u32) << k)) as u8;
        }
        t1_evict(g, k as u32);
        (*g).cached[k as usize] = r as i8;
    }
    (*g).pinned |= (1u32) << k;
    k
}
unsafe fn get(mut g: *mut Generator, mut r: i32, mut tmp: i32) -> i32 {
    let mut k: i32 = 0;
    if r == 0 {
        return Register::X0.0 as i32;
    }
    if fixed_reg[r as usize] != 0 {
        return fixed_reg[r as usize] as i32;
    }
    k = cache_find(g, r);
    if k >= 0i32 {
        (*g).pinned |= (1u32) << k;
        return pool[k as usize] as i32;
    }
    k = cache_slot(g, r);
    emit(
        g,
        i_type(
            64i32 + sp_push + 4i32 * r,
            Register::S0.0 as i32,
            2u32,
            pool[k as usize] as i32,
            0x3u32,
        ),
    );
    pool[k as usize] as i32
}
unsafe fn get_copy(mut g: *mut Generator, mut r: i32, mut tmp: i32) -> i32 {
    let mut k: i32 = 0;
    if r == 0 {
        return Register::X0.0 as i32;
    }
    if fixed_reg[r as usize] != 0 {
        emit(
            g,
            i_type(0i32, fixed_reg[r as usize] as i32, 0u32, tmp, 0x13u32),
        );
        return tmp;
    }
    k = cache_find(g, r);
    if k >= 0i32 {
        emit(g, i_type(0i32, pool[k as usize] as i32, 0u32, tmp, 0x13u32));
    } else {
        emit(
            g,
            i_type(
                64i32 + sp_push + 4i32 * r,
                Register::S0.0 as i32,
                2u32,
                tmp,
                0x3u32,
            ),
        );
    }
    tmp
}
unsafe fn put(mut g: *mut Generator, mut r: i32, mut src: i32) {
    let mut k: i32 = 0;
    hp_kill(g, r);
    if fixed_reg[r as usize] != 0 {
        if src != fixed_reg[r as usize] as i32 {
            emit(
                g,
                i_type(0i32, src, 0u32, fixed_reg[r as usize] as i32, 0x13u32),
            );
        }
        return;
    }
    k = cache_find(g, r);
    if k >= 0i32 && pool[k as usize] as i32 == src {
        (*g).dirty = ((*g).dirty as u32 | (1u32) << k) as u8;
        return;
    }
    if k >= 0i32 && (*g).dirty as i32 >> k & 1i32 != 0 {
        emit(g, i_type(0i32, src, 0u32, pool[k as usize] as i32, 0x13u32));
        return;
    }
    emit(
        g,
        s_type(64i32 + sp_push + 4i32 * r, src, Register::S0.0 as i32, 2u32),
    );
    if k >= 0i32 {
        (*g).cached[k as usize] = -1_i8;
    }
}
#[inline(always)]
unsafe fn dest(mut g: *mut Generator, mut r: i32) -> i32 {
    let mut h: i32 = if fixed_reg[r as usize] as i32 != 0 {
        fixed_reg[r as usize] as i32
    } else {
        pool[cache_slot(g, r) as usize] as i32
    };
    hp_kill(g, r);
    h
}
unsafe fn put_const(mut g: *mut Generator, mut r: i32, mut value: u32) {
    let mut h: i32 = dest(g, r);
    li(g, h, value);
    put(g, r, h);
}
unsafe fn put_new(mut g: *mut Generator, mut r: i32, mut src: i32) {
    let mut d: i32 = dest(g, r);
    if d != src {
        emit(g, i_type(0i32, src, 0u32, d, 0x13u32));
    }
    put(g, r, d);
}
unsafe fn slot_write(mut g: *mut Generator, mut rt: u32, mut ahead: i32) {
    emit(
        g,
        i_type(
            815usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            4u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    if ahead != 0 {
        emit(
            g,
            i_type(
                1i32,
                Register::T0.0 as i32,
                4u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
    }
    emit(
        g,
        r_type(
            0u32,
            Register::T0.0 as i32,
            Register::S0.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            rt as i32,
            Register::X0.0 as i32,
            0u32,
            Register::T2.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        s_type(
            816usize as i32 + 64i32 + sp_push,
            Register::T2.0 as i32,
            Register::T1.0 as i32,
            0u32,
        ),
    );
    emit(
        g,
        r_type(
            0x10u32,
            Register::S0.0 as i32,
            Register::T0.0 as i32,
            4u32,
            Register::T1.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        s_type(
            820i32 + 64i32 + sp_push,
            Register::A0.0 as i32,
            Register::T1.0 as i32,
            2u32,
        ),
    );
}
unsafe fn pend_addr(mut g: *const Generator, mut word: i32) -> usize {
    (*(*g).env).pend.wrapping_add((4i32 * word) as usize)
}
unsafe fn pend_commit(mut g: *mut Generator, mut p: *const pend) {
    if (*p).reg == 0 {
        return;
    }
    li(
        g,
        Register::T1.0 as i32,
        pend_addr(g, (*p).word as i32) as u32,
    );
    emit(
        g,
        i_type(
            0i32,
            Register::T1.0 as i32,
            2u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    put(g, (*p).reg as i32, Register::T0.0 as i32);
}
unsafe fn pend_publish(mut g: *mut Generator, mut p: *const pend, mut ahead: i32) {
    if (*p).reg == 0 {
        return;
    }
    li(
        g,
        Register::T1.0 as i32,
        pend_addr(g, (*p).word as i32) as u32,
    );
    emit(
        g,
        i_type(
            0i32,
            Register::T1.0 as i32,
            2u32,
            Register::A0.0 as i32,
            0x3u32,
        ),
    );
    slot_write(g, (*p).reg as u32, ahead);
}
unsafe fn pend_step(mut g: *mut Generator) {
    pend_commit(g, &raw mut (*g).ready);
    (*g).ready.reg = 0u8;
    (*g).cur = (*g).delayed;
    (*g).delayed.reg = 0u8;
}
unsafe fn pend_new(mut g: *mut Generator, mut rt: u32) {
    let mut w: i32 = ((*g).cur.reg as i32 != 0 && (*g).cur.word == 0) as i32;
    li(g, Register::T1.0 as i32, pend_addr(g, w) as u32);
    emit(
        g,
        s_type(0i32, Register::A0.0 as i32, Register::T1.0 as i32, 2u32),
    );
    (*g).delayed.reg = rt as u8;
    (*g).delayed.word = w as u8;
}
unsafe fn dyn_slot(mut g: *mut Generator) -> *mut u8 {
    let mut none: *mut u8 = core::ptr::null_mut();
    emit(
        g,
        i_type(
            815usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            4u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            Register::T0.0 as i32,
            Register::S0.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            816usize as i32 + 64i32 + sp_push,
            Register::T1.0 as i32,
            4u32,
            Register::T2.0 as i32,
            0x3u32,
        ),
    );
    none = (*g).p;
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, Register::T2.0 as i32, 0u32),
    );
    none
}
unsafe fn dyn_commit(mut g: *mut Generator) {
    let mut none: *mut u8 = core::ptr::null_mut();
    let mut skip: *mut u8 = core::ptr::null_mut();
    flush_main(g);
    none = dyn_slot(g);
    emit(
        g,
        s_type(
            816usize as i32 + 64i32 + sp_push,
            Register::X0.0 as i32,
            Register::T1.0 as i32,
            0u32,
        ),
    );
    emit(
        g,
        r_type(
            0x10u32,
            Register::S0.0 as i32,
            Register::T0.0 as i32,
            4u32,
            Register::T1.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            820i32 + 64i32 + sp_push,
            Register::T1.0 as i32,
            2u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        s_type(
            820i32 + 64i32 + sp_push,
            Register::X0.0 as i32,
            Register::T1.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        r_type(
            0x10u32,
            Register::S0.0 as i32,
            Register::T2.0 as i32,
            4u32,
            Register::T1.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        s_type(
            64i32 + sp_push,
            Register::T0.0 as i32,
            Register::T1.0 as i32,
            2u32,
        ),
    );
    let mut k: u32 = 0u32;
    while (k as usize) < FIXED {
        emit(
            g,
            i_type(
                fixed_guest[k as usize] as i32,
                Register::X0.0 as i32,
                0u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
        skip = (*g).p;
        emit(
            g,
            b_type(0i32, Register::T1.0 as i32, Register::T2.0 as i32, 1u32),
        );
        emit(
            g,
            i_type(
                0i32,
                Register::T0.0 as i32,
                0u32,
                fixed_host[k as usize] as i32,
                0x13u32,
            ),
        );
        patch(skip, (*g).p);
        k = k.wrapping_add(1);
    }
    patch(none, (*g).p);
    cache_reset(g);
}
unsafe fn dyn_slot_step(mut g: *mut Generator) {
    dyn_commit(g);
    emit(
        g,
        i_type(
            815usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            4u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            1i32,
            Register::T0.0 as i32,
            4u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        s_type(
            815usize as i32 + 64i32 + sp_push,
            Register::T0.0 as i32,
            Register::S0.0 as i32,
            0u32,
        ),
    );
}
unsafe fn dyn_cancel(mut g: *mut Generator, mut r: u32) {
    let mut none: *mut u8 = core::ptr::null_mut();
    let mut other: *mut u8 = core::ptr::null_mut();
    if r == 0 {
        return;
    }
    none = dyn_slot(g);
    emit(
        g,
        i_type(
            r as i32,
            Register::X0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    other = (*g).p;
    emit(
        g,
        b_type(0i32, Register::T0.0 as i32, Register::T2.0 as i32, 1u32),
    );
    emit(
        g,
        s_type(
            816usize as i32 + 64i32 + sp_push,
            Register::X0.0 as i32,
            Register::T1.0 as i32,
            0u32,
        ),
    );
    emit(
        g,
        i_type(
            815usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            4u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0x10u32,
            Register::S0.0 as i32,
            Register::T0.0 as i32,
            4u32,
            Register::T1.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        s_type(
            820i32 + 64i32 + sp_push,
            Register::X0.0 as i32,
            Register::T1.0 as i32,
            2u32,
        ),
    );
    patch(none, (*g).p);
    patch(other, (*g).p);
}
unsafe fn dyn_load(mut g: *mut Generator, mut rt: u32) {
    if rt == 0 {
        return;
    }
    dyn_cancel(g, rt);
    slot_write(g, rt, 1i32);
}
unsafe fn step_link(mut g: *mut Generator, mut target: u32) {
    let mut ps: pool_state = pool_state {
        cached: [0; 8],
        dirty: 0,
        hp_mask: 0,
    };
    let mut e: *mut rv32rec_exit = core::ptr::null_mut::<rv32rec_exit>();
    let mut gate: *mut u8 = core::ptr::null_mut();
    pool_save(g, &raw mut ps);
    gate = (*g).p;
    emit32(g, j_type(0i32, Register::X0.0 as i32));
    dyn_commit(g);
    let previous65 = (*g).nexits;
    (*g).nexits = (*g).nexits.wrapping_add(1);
    e = (*g).exits.offset(previous65 as isize);
    (*e).slot = (*g).p.offset_from((*g).base) as u32;
    (*e).target = target;
    (*e).check = 0u8;
    (*e).prepare = (*g).p.offset_from(gate) as u16;
    emit32(
        g,
        i_type(
            0i32,
            Register::X0.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x13u32,
        ),
    );
    emit32(
        g,
        i_type(
            0i32,
            Register::X0.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x13u32,
        ),
    );
    patch(gate, (*g).p);
    pool_restore(g, &raw mut ps);
}
unsafe fn pend_done(mut g: *mut Generator, mut wrote: u32) {
    if (*g).cur.reg as i32 != 0 && (*g).cur.reg as u32 != wrote {
        (*g).ready = (*g).cur;
    }
    (*g).cur.reg = 0u8;
}
#[unsafe(no_mangle)]
unsafe extern "C" fn rv32rec_is_native(mut code: u32) -> i32 {
    let mut op: Op = Op {
        reads: 0,
        writes: 0,
        legacy_uses: 0,
        effect: 0,
        kind: 0,
        width: 0,
    };
    rv32rec_decode(code, &raw mut op);
    (op.kind as i32 == rv32_kind::RV32_K_NATIVE.0 as i32) as i32
}
unsafe fn emit_trap_alu(
    mut g: *mut Generator,
    mut code: u32,
    mut fault: *const rv32_site,
    mut br: *const slot_branch,
) {
    let mut rs: i32 = (code >> 21i32 & 31u32) as i32;
    let mut rt: i32 = (code >> 16i32 & 31u32) as i32;
    let mut rd: i32 = (code >> 11i32 & 31u32) as i32;
    let mut imm: i32 = code as i16 as i32;
    let mut tr: *mut trap = core::ptr::null_mut::<trap>();
    let mut a: i32 = 0;
    let mut b: i32 = 0;
    let mut dst: i32 = 0;
    let mut ok: *mut u8 = core::ptr::null_mut();
    let mut okw: u32 = 0;
    a = get(g, rs, Register::T0.0 as i32);
    if code >> 26i32 == 0x8u32 {
        if imm == 0 {
            if rt != 0 {
                put(g, rt, a);
            }
            return;
        }
        if fits12(imm) != 0 {
            emit(g, i_type(imm, a, 0u32, Register::T2.0 as i32, 0x13u32));
        } else {
            li(g, Register::T1.0 as i32, imm as u32);
            emit(
                g,
                r_type(
                    0u32,
                    Register::T1.0 as i32,
                    a,
                    0u32,
                    Register::T2.0 as i32,
                    0x33u32,
                ),
            );
        }
        okw = if imm > 0i32 {
            b_type(0i32, a, Register::T2.0 as i32, 5u32)
        } else {
            b_type(0i32, Register::T2.0 as i32, a, 5u32)
        };
        dst = rt;
    } else {
        b = get(g, rt, Register::T1.0 as i32);
        if code & 0x3fu32 == 0x20u32 {
            emit(g, r_type(0u32, b, a, 0u32, Register::T2.0 as i32, 0x33u32));
            emit(
                g,
                r_type(
                    0u32,
                    Register::T2.0 as i32,
                    a,
                    4u32,
                    Register::T0.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                r_type(
                    0u32,
                    Register::T2.0 as i32,
                    b,
                    4u32,
                    Register::T1.0 as i32,
                    0x33u32,
                ),
            );
        } else {
            emit(
                g,
                r_type(0x20u32, b, a, 0u32, Register::T2.0 as i32, 0x33u32),
            );
            emit(g, r_type(0u32, b, a, 4u32, Register::T1.0 as i32, 0x33u32));
            emit(
                g,
                r_type(
                    0u32,
                    Register::T2.0 as i32,
                    a,
                    4u32,
                    Register::T0.0 as i32,
                    0x33u32,
                ),
            );
        }
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::T0.0 as i32,
                7u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        okw = b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 5u32);
        dst = rd;
    }
    if tail_far != 0 {
        ok = (*g).p;
        emit(g, okw);
    }
    let previous54 = (*g).ntrap;
    (*g).ntrap = (*g).ntrap.wrapping_add(1);
    tr = (*g).trap.offset(previous54 as isize);
    (*tr).site = (*g).p;
    (*tr).fault = *fault;
    (*tr).word = code;
    (*tr).r#dyn = (*g).r#dyn;
    if !br.is_null() {
        (*tr).br = *br;
    }
    site_regs(g, &raw mut (*tr).fault);
    if tail_far != 0 {
        emit(g, j_type(0i32, Register::X0.0 as i32));
        patch(ok, (*g).p);
    } else {
        emit(g, okw ^ (1u32) << 12i32);
    }
    if dst != 0 {
        put(g, dst, Register::T2.0 as i32);
    }
}
unsafe fn emit_native(
    mut g: *mut Generator,
    mut code: u32,
    mut fault: *const rv32_site,
    mut br: *const slot_branch,
) {
    let mut rs: i32 = (code >> 21i32 & 31u32) as i32;
    let mut rt: i32 = (code >> 16i32 & 31u32) as i32;
    let mut rd: i32 = (code >> 11i32 & 31u32) as i32;
    let mut sa: i32 = (code >> 6i32 & 31u32) as i32;
    let mut imm: i32 = code as i16 as i32;
    let mut immu: u32 = code & 0xffffu32;
    let mut a: i32 = 0;
    let mut b: i32 = 0;
    let mut d: i32 = 0;
    cache_begin(g);
    if code >> 26i32 == 0x8u32 || code >> 26i32 == 0u32 && code & 0x3du32 == 0x20u32 {
        emit_trap_alu(g, code, fault, br);
        return;
    }
    if code >> 26i32 == 0u32 {
        if rd == 0 {
            return;
        }
        match code & 0x3fu32 {
            0 | 0x2 | 0x3 => {
                a = get(g, rt, Register::T0.0 as i32);
                d = dest(g, rd);
                match code & 0x3fu32 {
                    0 => {
                        emit(g, i_type(sa, a, 1u32, d, 0x13u32));
                    }
                    0x2 => {
                        emit(g, i_type(sa, a, 5u32, d, 0x13u32));
                    }
                    0x3 => {
                        emit(g, i_type(0x400i32 | sa, a, 5u32, d, 0x13u32));
                    }
                    _ => {}
                }
            }
            _ => {
                a = get(g, rs, Register::T0.0 as i32);
                b = get(g, rt, Register::T1.0 as i32);
                d = dest(g, rd);
                match code & 0x3fu32 {
                    0x4 => {
                        emit(g, r_type(0u32, a, b, 1u32, d, 0x33u32));
                    }
                    0x6 => {
                        emit(g, r_type(0u32, a, b, 5u32, d, 0x33u32));
                    }
                    0x7 => {
                        emit(g, r_type(0x20u32, a, b, 5u32, d, 0x33u32));
                    }
                    0x21 => {
                        emit(g, r_type(0u32, b, a, 0u32, d, 0x33u32));
                    }
                    0x23 => {
                        emit(g, r_type(0x20u32, b, a, 0u32, d, 0x33u32));
                    }
                    0x24 => {
                        emit(g, r_type(0u32, b, a, 7u32, d, 0x33u32));
                    }
                    0x25 => {
                        emit(g, r_type(0u32, b, a, 6u32, d, 0x33u32));
                    }
                    0x26 => {
                        emit(g, r_type(0u32, b, a, 4u32, d, 0x33u32));
                    }
                    0x27 => {
                        emit(g, r_type(0u32, b, a, 6u32, d, 0x33u32));
                        emit(g, i_type(-1i32, d, 4u32, d, 0x13u32));
                    }
                    0x2a => {
                        emit(g, r_type(0u32, b, a, 2u32, d, 0x33u32));
                    }
                    0x2b => {
                        emit(g, r_type(0u32, b, a, 3u32, d, 0x33u32));
                    }
                    _ => {}
                }
            }
        }
        put(g, rd, d);
        return;
    }
    if rt == 0 {
        return;
    }
    if code >> 26i32 == 0xfu32 {
        d = dest(g, rt);
        emit(
            g,
            immu << 16i32 & 0xfffff000u32 | (d << 7i32) as u32 | 0x37u32,
        );
        put(g, rt, d);
        return;
    }
    a = get(g, rs, Register::T0.0 as i32);
    d = dest(g, rt);
    match code >> 26i32 {
        0x9 => {
            if fits12(imm) != 0 {
                emit(g, i_type(imm, a, 0u32, d, 0x13u32));
            } else {
                li(g, Register::T1.0 as i32, imm as u32);
                emit(g, r_type(0u32, Register::T1.0 as i32, a, 0u32, d, 0x33u32));
            }
        }
        0xa => {
            if fits12(imm) != 0 {
                emit(g, i_type(imm, a, 2u32, d, 0x13u32));
            } else {
                li(g, Register::T1.0 as i32, imm as u32);
                emit(g, r_type(0u32, Register::T1.0 as i32, a, 2u32, d, 0x33u32));
            }
        }
        0xb => {
            if fits12(imm) != 0 {
                emit(g, i_type(imm, a, 3u32, d, 0x13u32));
            } else {
                li(g, Register::T1.0 as i32, imm as u32);
                emit(g, r_type(0u32, Register::T1.0 as i32, a, 3u32, d, 0x33u32));
            }
        }
        0xc => {
            if immu < 2048u32 {
                emit(g, i_type(immu as i32, a, 7u32, d, 0x13u32));
            } else if immu == 0xffffu32 {
                emit(g, r_type(0x4u32, 0i32, a, 4u32, d, 0x33u32));
            } else if immu & immu.wrapping_add(1u32) == 0 {
                emit(g, i_type(immu.leading_zeros() as i32, a, 1u32, d, 0x13u32));
                emit(g, i_type(immu.leading_zeros() as i32, d, 5u32, d, 0x13u32));
            } else {
                li(g, Register::T1.0 as i32, immu);
                emit(g, r_type(0u32, Register::T1.0 as i32, a, 7u32, d, 0x33u32));
            }
        }
        0xd => {
            if immu < 2048u32 {
                emit(g, i_type(immu as i32, a, 6u32, d, 0x13u32));
            } else {
                li(g, Register::T1.0 as i32, immu);
                emit(g, r_type(0u32, Register::T1.0 as i32, a, 6u32, d, 0x33u32));
            }
        }
        0xe => {
            if immu < 2048u32 {
                emit(g, i_type(immu as i32, a, 4u32, d, 0x13u32));
            } else {
                li(g, Register::T1.0 as i32, immu);
                emit(g, r_type(0u32, Register::T1.0 as i32, a, 4u32, d, 0x33u32));
            }
        }
        _ => {}
    }
    put(g, rt, d);
}
unsafe fn classify(mut code: u32) -> kind {
    let mut op: Op = Op {
        reads: 0,
        writes: 0,
        legacy_uses: 0,
        effect: 0,
        kind: 0,
        width: 0,
    };
    rv32rec_decode(code, &raw mut op);
    kind(op.kind as u32)
}
unsafe fn branch_target(mut code: u32, mut pc: u32, mut target: *mut u32) -> i32 {
    let mut ds: u32 = pc.wrapping_add(4u32);
    match code >> 26i32 {
        0x1 | 0x4 | 0x5 | 0x6 | 0x7 => {
            *target = ds.wrapping_add((code as i16 as i32 as u32) << 2i32);
            return 1i32;
        }
        0x2 | 0x3 => {
            *target = ds & 0xf0000000u32 | (code & 0x3ffffffu32) << 2i32;
            return 1i32;
        }
        _ => {}
    }
    0i32
}
unsafe fn uses_reg(mut code: u32, mut r: u32) -> i32 {
    let mut op: Op = Op {
        reads: 0,
        writes: 0,
        legacy_uses: 0,
        effect: 0,
        kind: 0,
        width: 0,
    };
    rv32rec_decode(code, &raw mut op);
    (op.legacy_uses >> r & 1u32) as i32
}
unsafe fn load_index(mut code: u32) -> i32 {
    match code >> 26i32 {
        0x20 => return 0i32,
        0x24 => return 1i32,
        0x21 => return 2i32,
        0x25 => return 3i32,
        0x23 => return 4i32,
        _ => {}
    }
    -1i32
}
unsafe fn cop2_index(mut code: u32) -> i32 {
    let mut rs: u32 = code >> 21i32 & 31u32;
    if code >> 26i32 != 0x12u32 || code & 0x7ffu32 != 0 || rs & 0x19u32 != 0 {
        return -1i32;
    }
    (rs >> 1i32) as i32
}
unsafe fn is_gte(mut code: u32) -> i32 {
    (code >> 26i32 == 0x12u32 && code >> 25i32 & 1u32 != 0) as i32
}
unsafe fn store_partial_index(mut code: u32) -> i32 {
    match code >> 26i32 {
        0x2a => return 0i32,
        0x2e => return 1i32,
        _ => {}
    }
    -1i32
}
unsafe fn cop2_mem_index(mut code: u32) -> i32 {
    match code >> 26i32 {
        0x32 => return 0i32,
        0x3a => return 1i32,
        _ => {}
    }
    -1i32
}
unsafe fn store_index(mut code: u32) -> i32 {
    match code >> 26i32 {
        0x28 => return 0i32,
        0x29 => return 1i32,
        0x2b => return 2i32,
        _ => {}
    }
    -1i32
}
unsafe fn fixed_store(mut g: *mut Generator) {
    let mut k: u32 = 0u32;
    while (k as usize) < FIXED {
        emit(
            g,
            s_type(
                64i32 + sp_push + 4i32 * fixed_guest[k as usize] as i32,
                fixed_host[k as usize] as i32,
                Register::S0.0 as i32,
                2u32,
            ),
        );
        k = k.wrapping_add(1);
    }
}
unsafe fn fixed_load(mut g: *mut Generator) {
    let mut k: u32 = 0u32;
    while (k as usize) < FIXED {
        emit(
            g,
            i_type(
                64i32 + sp_push + 4i32 * fixed_guest[k as usize] as i32,
                Register::S0.0 as i32,
                2u32,
                fixed_host[k as usize] as i32,
                0x3u32,
            ),
        );
        k = k.wrapping_add(1);
    }
}
unsafe fn c_call(mut g: *mut Generator, mut r#fn: i32) {
    let mut e: *const rv32rec_env = (*g).env;
    let mut at: u32 = 0;
    let mut to: u32 = 0;
    if r#fn != Register::T5.0 as i32 {
        emit(g, i_type(0i32, r#fn, 0u32, Register::T5.0 as i32, 0x13u32));
    }
    if !(*g).c_call.is_null() {
        emit(
            g,
            j_type(
                (*g).c_call.offset_from((*g).p) as i32,
                Register::T6.0 as i32,
            ),
        );
        return;
    }
    at = (*e)
        .code_seen
        .wrapping_add(((*g).p as usize).wrapping_sub((*e).code_host) as u32) as u32;
    to = (*e)
        .copy
        .wrapping_add((*e).c_call0.wrapping_sub((*e).shared as usize) as u32);
    if (*g).build == 0
        && (*e).copy != 0
        && to.wrapping_sub(at) as i32 >= -((1i32) << 20i32)
        && (to.wrapping_sub(at) as i32) < (1i32) << 20i32
    {
        emit(g, j_type(to.wrapping_sub(at) as i32, Register::T6.0 as i32));
    } else {
        li(g, Register::RA.0 as i32, (*e).c_call0 as u32);
        emit(
            g,
            i_type(
                0i32,
                Register::RA.0 as i32,
                0u32,
                Register::T6.0 as i32,
                0x67u32,
            ),
        );
    };
}
unsafe fn call_pre(mut g: *mut Generator, mut kind_0: i32) {
    let mut c: *const rv32_contract =
        (&raw const rv32_contract as *const rv32_contract).offset(kind_0 as isize);
    if (*c).clobber
        & ((1u32) << Register::T3.0 as i32
            | (1u32) << Register::T4.0 as i32
            | (1u32) << Register::T5.0 as i32
            | (1u32) << Register::T6.0 as i32
            | (1u32) << Register::A4.0 as i32
            | (1u32) << Register::A5.0 as i32
            | (1u32) << Register::A6.0 as i32
            | (1u32) << Register::A7.0 as i32)
        != 0
        || ((*c).reads as i32 | (*c).writes as i32) & StateMask::RV32_ST_GPR.0 as i32 != 0
    {
        flush_main(g);
    }
    if rv32_contract[kind_0 as usize].flags as i32 & CallFlags::RV32_CF_HOMES.0 as i32 != 0 {
        fixed_store(g);
    }
}
unsafe fn call_count(mut g: *mut Generator, mut kind_0: i32, mut n: u32) {
    let mut c: *const rv32_contract =
        (&raw const rv32_contract as *const rv32_contract).offset(kind_0 as isize);
    match (*c).n as i32 {
        1 => {
            li(g, Register::T0.0 as i32, tk(g, n));
            emit(
                g,
                r_type(
                    0u32,
                    Register::T0.0 as i32,
                    Register::S3.0 as i32,
                    0u32,
                    (*c).count as i32,
                    0x33u32,
                ),
            );
        }
        2 => {
            li(g, (*c).count as i32, tk(g, n));
        }
        _ => {}
    };
}
unsafe fn call_to(mut g: *mut Generator, mut kind_0: i32, mut r#fn: usize) {
    let mut c: *const rv32_contract =
        (&raw const rv32_contract as *const rv32_contract).offset(kind_0 as isize);
    let mut e: *const rv32rec_env = (*g).env;
    let mut at: u32 = 0;
    let mut to: u32 = (*e)
        .copy
        .wrapping_add(r#fn.wrapping_sub((*e).shared as usize) as u32);
    if (*g).bz as i32 != 0
        && kind_0 != rv32_call::RV32_CALL_GTE_H.0 as i32
        && kind_0 != rv32_call::RV32_CALL_NCLIP.0 as i32
        && kind_0 != rv32_call::RV32_CALL_RTPS.0 as i32
        && kind_0 != rv32_call::RV32_CALL_MVMVA.0 as i32
        && kind_0 != rv32_call::RV32_CALL_RTPT.0 as i32
        && kind_0 != rv32_call::RV32_CALL_DPCS.0 as i32
        && kind_0 != rv32_call::RV32_CALL_DCPL.0 as i32
        && kind_0 != rv32_call::RV32_CALL_GPF.0 as i32
        && kind_0 != rv32_call::RV32_CALL_JLOOK.0 as i32
        && kind_0 != rv32_call::RV32_CALL_SPAD_LOAD.0 as i32
        && kind_0 != rv32_call::RV32_CALL_SPAD_STORE.0 as i32
        && kind_0 != rv32_call::RV32_CALL_STALL.0 as i32
        && kind_0 != rv32_call::RV32_CALL_STALL_CMD.0 as i32
        && kind_0 != rv32_call::RV32_CALL_STALL_ADD.0 as i32
    {
        busy_store(g);
    }
    if (*c).clobber
        & ((1u32) << Register::T3.0 as i32
            | (1u32) << Register::T4.0 as i32
            | (1u32) << Register::T5.0 as i32
            | (1u32) << Register::T6.0 as i32
            | (1u32) << Register::A4.0 as i32
            | (1u32) << Register::A5.0 as i32
            | (1u32) << Register::A6.0 as i32
            | (1u32) << Register::A7.0 as i32)
        != 0
        || ((*c).reads as i32 | (*c).writes as i32) & StateMask::RV32_ST_GPR.0 as i32 != 0
    {
        flush_main(g);
    }
    if (*c).flags as i32 & CallFlags::RV32_CF_REGS.0 as i32 != 0 {
        emit(
            g,
            i_type(
                64i32 + sp_push,
                Register::S0.0 as i32,
                0u32,
                Register::A0.0 as i32,
                0x13u32,
            ),
        );
    }
    at = (*e)
        .code_seen
        .wrapping_add(((*g).p as usize).wrapping_sub((*e).code_host) as u32) as u32;
    if (*g).build == 0
        && (*e).copy != 0
        && r#fn.wrapping_sub((*e).shared as usize) < (*e).shared_size as usize
        && to.wrapping_sub(at) as i32 >= -((1i32) << 20i32)
        && (to.wrapping_sub(at) as i32) < (1i32) << 20i32
    {
        emit(g, j_type(to.wrapping_sub(at) as i32, Register::RA.0 as i32));
    } else if kind_0 >= rv32_call::RV32_CALL_RESIDENT.0 as i32
        && kind_0 != rv32_call::RV32_CALL_GTE_H.0 as i32
    {
        li(g, Register::RA.0 as i32, r#fn as u32);
        emit(
            g,
            i_type(
                0i32,
                Register::RA.0 as i32,
                0u32,
                Register::RA.0 as i32,
                0x67u32,
            ),
        );
    } else {
        li(g, Register::T5.0 as i32, r#fn as u32);
        c_call(g, Register::T5.0 as i32);
    }
    call_done(g, kind_0);
}
unsafe fn call_done(mut g: *mut Generator, mut kind_0: i32) {
    let mut c: *const rv32_contract =
        (&raw const rv32_contract as *const rv32_contract).offset(kind_0 as isize);
    if (*c).result as i32 == CallResult::RV32_RES_COUNT.0 as i32 {
        emit(
            g,
            i_type(
                0i32,
                Register::A0.0 as i32,
                0u32,
                Register::S3.0 as i32,
                0x13u32,
            ),
        );
    }
    if (*c).flags as i32 & CallFlags::RV32_CF_HOMES.0 as i32 != 0 {
        fixed_load(g);
    }
    if (*c).clobber
        & ((1u32) << Register::T3.0 as i32
            | (1u32) << Register::T4.0 as i32
            | (1u32) << Register::T5.0 as i32
            | (1u32) << Register::T6.0 as i32
            | (1u32) << Register::A4.0 as i32
            | (1u32) << Register::A5.0 as i32
            | (1u32) << Register::A6.0 as i32
            | (1u32) << Register::A7.0 as i32)
        != 0
    {
        cache_reset(g);
    }
    if (*c).flags as i32 & CallFlags::RV32_CF_BUDGET.0 as i32 != 0 {
        li(g, Register::T1.0 as i32, (*(*g).env).budget as u32);
        emit(
            g,
            i_type(
                0i32,
                Register::T1.0 as i32,
                2u32,
                Register::S4.0 as i32,
                0x3u32,
            ),
        );
    }
}
unsafe fn mem_addr(mut g: *mut Generator, mut code: u32) {
    let mut imm: i32 = code as i16 as i32;
    let mut a: i32 = get(g, (code >> 21i32 & 31u32) as i32, Register::A1.0 as i32);
    if fits12(imm) != 0 {
        emit(g, i_type(imm, a, 0u32, Register::A1.0 as i32, 0x13u32));
    } else {
        li(g, Register::T1.0 as i32, imm as u32);
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                a,
                0u32,
                Register::A1.0 as i32,
                0x33u32,
            ),
        );
    };
}
unsafe fn mem_base(mut g: *mut Generator, mut sl: *mut slow, mut code: u32) -> i32 {
    let mut a: i32 = 0;
    if tail_far == 0 && code as i16 == 0 && code >> 21i32 & 31u32 != 0 {
        a = get(g, (code >> 21i32 & 31u32) as i32, Register::A1.0 as i32);
        (*sl).ar = a as u8;
        return a;
    }
    mem_addr(g, code);
    Register::A1.0 as i32
}
unsafe fn lut_addr(
    mut g: *mut Generator,
    mut sl: *mut slow,
    mut write: i32,
    mut align: u32,
) {
    emit(
        g,
        i_type(
            19i32,
            Register::A1.0 as i32,
            5u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            if write != 0 {
                offset_of!(PsxRegisters, ptrs.mem_wlut) as i32 + 64i32 + sp_push
            } else {
                offset_of!(PsxRegisters, ptrs.mem_rlut) as i32 + 64i32 + sp_push
            },
            Register::S0.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0x10u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            4u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            0i32,
            Register::T0.0 as i32,
            2u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            1i32,
            Register::T0.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    if tail_far != 0 {
        if align != 0 {
            emit(
                g,
                i_type(
                    align as i32,
                    Register::A1.0 as i32,
                    7u32,
                    Register::T2.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                g,
                b_type(8i32, Register::X0.0 as i32, Register::T2.0 as i32, 1u32),
            );
        }
        emit(
            g,
            b_type(8i32, Register::X0.0 as i32, Register::T1.0 as i32, 1u32),
        );
        (*sl).site[0usize] = (*g).p;
        emit(g, j_type(0i32, Register::X0.0 as i32));
    } else {
        if align != 0 {
            emit(
                g,
                i_type(
                    align as i32,
                    Register::A1.0 as i32,
                    7u32,
                    Register::T2.0 as i32,
                    0x13u32,
                ),
            );
            (*sl).site[2usize] = (*g).p;
            rel.far = 1u8;
            emit(
                g,
                b_type(0i32, Register::X0.0 as i32, Register::T2.0 as i32, 1u32),
            );
            rel.far = 0u8;
        }
        (*sl).site[0usize] = (*g).p;
        emit(
            g,
            b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 0u32),
        );
    }
    emit(
        g,
        r_type(
            0u32,
            Register::A1.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
}
unsafe fn slow_add(
    mut g: *mut Generator,
    mut call: i32,
    mut r#fn: usize,
    mut n: u32,
) -> *mut slow {
    let mut sl: *mut slow = core::ptr::null_mut::<slow>();
    let previous48 = (*g).nslow;
    (*g).nslow = (*g).nslow.wrapping_add(1);
    sl = (*g).slow.offset(previous48 as isize);
    memset(
        &raw mut (*sl).site as *mut *mut u8 as *mut c_void,
        0i32,
        core::mem::size_of::<[*mut u8; 6]>(),
    );
    (*sl).lut = core::ptr::null_mut();
    site_here(
        g,
        &raw mut (*sl).st,
        n.wrapping_sub(1u32),
        CallPhase::RV32_PH_DURING.0 as i32,
    );
    (*sl).regs = 0i32;
    (*sl).r#fn = r#fn;
    (*sl).call = call as u8;
    (*sl).exit = 0i32;
    (*sl).sp_first = 0u8;
    (*sl).img = 0u8;
    (*sl).spad = 0usize;
    (*sl).value = Register::A2.0 as i32 as u8;
    (*sl).addr_known = 0u8;
    (*sl).ar = 0u8;
    (*sl).pair = 0u8;
    (*sl).guard = (*sl).pair;
    (*sl).ld = 0u8;
    sl
}
unsafe fn load_reg(mut k: i32, mut rd: i32, mut base: i32, mut off: i32) -> u32 {
    match k {
        0 => return i_type(off, base, 0u32, rd, 0x3u32),
        1 => return i_type(off, base, 4u32, rd, 0x3u32),
        2 => return i_type(off, base, 1u32, rd, 0x3u32),
        3 => return i_type(off, base, 5u32, rd, 0x3u32),
        _ => {}
    }
    return i_type(off, base, 2u32, rd, 0x3u32);
}
unsafe fn load_insn(mut k: i32, mut off: i32) -> u32 {
    load_reg(k, Register::A0.0 as i32, Register::T0.0 as i32, off)
}
unsafe fn load_dest(mut g: *mut Generator) -> i32 {
    if (*g).ld_host != 0 {
        return (*g).ld_host as i32;
    }
    if (*g).ld_to == 0 {
        return Register::A0.0 as i32;
    }
    (*g).ld_in = dest(g, (*g).ld_to as i32) as u8;
    (*g).ld_in as i32
}
unsafe fn load_at(mut g: *mut Generator, mut k: i32, mut off: i32) {
    emit(g, load_reg(k, load_dest(g), Register::T0.0 as i32, off));
}
unsafe fn const_host(mut g: *const Generator, mut a: u32) -> u32 {
    let mut seg: u32 = a >> 29i32;
    let mut phys: u32 = a & 0x1fffffffu32;
    if seg != 0u32 && seg != 4u32 && seg != 5u32 {
        return 0u32;
    }
    if phys < 0x800000u32 {
        return ((*(*g).env).ram as u32).wrapping_add(phys & 0x1fffffu32);
    }
    if phys >> 10i32 == (0x1f800000i32 >> 10i32) as u32 {
        return ((*(*g).env).hw as u32).wrapping_add(phys & 0x3ffu32);
    }
    0u32
}
unsafe fn const_read_host(mut g: *const Generator, mut a: u32) -> u32 {
    let mut seg: u32 = a >> 29i32;
    let mut phys: u32 = a & 0x1fffffffu32;
    if (seg == 0u32 || seg == 4u32 || seg == 5u32) && phys.wrapping_sub(0x1f801070u32) < 8u32 {
        return ((*(*g).env).hw as u32).wrapping_add(phys & 0xffffu32);
    }
    const_host(g, a)
}
unsafe fn emit_timer_read(
    mut g: *mut Generator,
    mut a: u32,
    mut k: i32,
    mut n: u32,
) -> i32 {
    let mut seg: u32 = a >> 29i32;
    let mut off: u32 = (a & 0x1fffffffu32).wrapping_sub(0x1f801100u32);
    let mut t: u32 = ((*(*g).env).rcnts as u32)
        .wrapping_add((off >> 4i32).wrapping_mul(core::mem::size_of::<Rcnt>() as u32));
    let mut d: i32 = 0;
    let mut one: *mut u8 = core::ptr::null_mut();
    if seg != 0u32 && seg != 4u32 && seg != 5u32
        || off >= 0x30u32
        || off & 0xfu32 != 4u32 && (off & 0xfu32 != 0u32 || off < 0x10u32)
    {
        return 0i32;
    }
    cache_begin(g);
    d = load_dest(g);
    if off & 4u32 != 0 {
        li(g, Register::T0.0 as i32, t);
        emit(
            g,
            i_type(0usize as i32, Register::T0.0 as i32, 5u32, d, 0x3u32),
        );
        li(g, Register::T1.0 as i32, 0x1800u32);
        emit(
            g,
            r_type(
                0x20u32,
                Register::T1.0 as i32,
                d,
                7u32,
                Register::T1.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            s_type(
                0usize as i32,
                Register::T1.0 as i32,
                Register::T0.0 as i32,
                1u32,
            ),
        );
        if k == 2i32 {
            emit(g, i_type(0x605i32, d, 1u32, d, 0x13u32));
        }
        return 1i32;
    }
    cycle_now(g, n);
    li(g, Register::T1.0 as i32, t);
    emit(
        g,
        i_type(
            4usize as i32,
            Register::T1.0 as i32,
            2u32,
            Register::T2.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            24usize as i32,
            Register::T1.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0x20u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            1i32,
            Register::X0.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    one = (*g).p;
    emit(
        g,
        b_type(0i32, Register::T2.0 as i32, Register::T1.0 as i32, 7u32),
    );
    emit(
        g,
        r_type(
            0x1u32,
            Register::T2.0 as i32,
            Register::T0.0 as i32,
            5u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    patch(one, (*g).p);
    emit(
        g,
        if k == 2i32 {
            i_type(0x605i32, Register::T0.0 as i32, 1u32, d, 0x13u32)
        } else {
            r_type(0x4u32, 0i32, Register::T0.0 as i32, 4u32, d, 0x33u32)
        },
    );
    1i32
}
unsafe fn emit_load_as(mut g: *mut Generator, mut code: u32, mut n: u32, mut k: i32) {
    let mut sl: *mut slow = core::ptr::null_mut::<slow>();
    let mut a: u32 = 0;
    let mut host: u32 = 0;
    let mut lo: i32 = 0;
    let mut fast: *mut u8 = core::ptr::null_mut();
    let mut j: *mut u8 = core::ptr::null_mut();
    let mut known: i32 = const_addr(g, &raw mut a);
    let mut ar: i32 = 0;
    let mut img: i32 = 0;
    if known != 0 && k >= 2i32 {
        a = (a & if k == 4i32 { !(3u32) } else { !(1u32) }) as u32;
    }
    if known != 0 && k >= 2i32 && (*(*g).env).rcnts != 0 && emit_timer_read(g, a, k, n) != 0 {
        return;
    }
    if known != 0 && {
        host = const_read_host(g, a);
        host != 0
    } {
        lo = (host << 20i32) as i32 >> 20i32;
        cache_begin(g);
        emit(
            g,
            host.wrapping_sub(lo as u32) & 0xfffff000u32
                | ((Register::T0.0 as i32) << 7i32) as u32
                | 0x37u32,
        );
        load_at(g, k, lo);
        return;
    }
    if (*g).t1 as i32 != 0 && t1_load(g, code, n, k) != 0 {
        return;
    }
    sl = slow_add(
        g,
        rv32_call::RV32_CALL_LOAD.0 as i32,
        (*(*g).env).load[k as usize],
        n,
    );
    (*sl).spad = (*(*g).env).spad_load[k as usize];
    cache_begin(g);
    ar = mem_base(g, sl, code);
    if k >= 2i32 && addr_low(g, code) < if k == 4i32 { 2u32 } else { 1u32 } {
        emit(
            g,
            i_type(
                if k == 4i32 { -4i32 } else { -2i32 },
                ar,
                7u32,
                Register::A1.0 as i32,
                0x13u32,
            ),
        );
        ar = Register::A1.0 as i32;
        (*sl).ar = 0u8;
    }
    img = ar;
    if (*g).ld_to != 0 {
        (*sl).ld = load_dest(g) as u8;
    }
    if known != 0 && (a & 0x1fffffffu32) >> 16i32 == 0x1f80u32 {
        (*sl).spad = 0usize;
        site_regs(g, &raw mut (*sl).st);
        (*sl).regs = 1i32;
        (*sl).site[0usize] = (*g).p;
        emit(g, j_type(0i32, Register::X0.0 as i32));
        (*sl).cont = (*g).p;
        return;
    }
    if tail_far == 0 && spad_hint(g, code) != 0 {
        let mut hw_lo: i32 = (((*(*g).env).hw as u32) << 20i32) as i32 >> 20i32;
        emit(g, i_type(10i32, ar, 5u32, Register::T0.0 as i32, 0x13u32));
        (*sl).lut = (*g).p;
        (*sl).lut_k = k as u8;
        emit(
            g,
            b_type(0i32, Register::P1.0 as i32, Register::T0.0 as i32, 1u32),
        );
        site_regs(g, &raw mut (*sl).st);
        (*sl).regs = 1i32;
        emit(
            g,
            i_type(0x3ffi32, ar, 7u32, Register::T0.0 as i32, 0x13u32),
        );
        emit(
            g,
            ((*(*g).env).hw as u32).wrapping_sub(hw_lo as u32) & 0xfffff000u32
                | ((Register::T1.0 as i32) << 7i32) as u32
                | 0x37u32,
        );
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::T0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        load_at(g, k, hw_lo);
        (*sl).cont = (*g).p;
        return;
    }
    let mut d: u32 = 0;
    if img_hint(g, code, &raw mut d) != 0 {
        emit(
            g,
            d & 0xfffff000u32 | ((Register::T0.0 as i32) << 7i32) as u32 | 0x37u32,
        );
        emit(
            g,
            r_type(
                0x20u32,
                Register::T0.0 as i32,
                ar,
                0u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        img = Register::T0.0 as i32;
    }
    if tail_far != 0 {
        fast = (*g).p;
        emit(g, b_type(0i32, Register::RAM_LIMIT.0 as i32, img, 4u32));
        lut_addr(g, sl, 0i32, 0u32);
        load_at(g, k, 0i32);
        j = (*g).p;
        emit(g, j_type(0i32, Register::X0.0 as i32));
        patch(fast, (*g).p);
    } else {
        (*sl).lut = (*g).p;
        (*sl).lut_k = k as u8;
        emit(g, b_type(0i32, Register::RAM_LIMIT.0 as i32, img, 5u32));
        j = core::ptr::null_mut();
    }
    site_regs(g, &raw mut (*sl).st);
    (*sl).regs = 1i32;
    emit(
        g,
        r_type(
            0u32,
            img,
            Register::RAM_BASE.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    load_at(g, k, 0i32);
    if !j.is_null() {
        patch(j, (*g).p);
    }
    (*sl).cont = (*g).p;
}
unsafe fn t1_at(mut g: *const Generator, mut i: *mut u32) -> i32 {
    *i = (*g).at.pc.wrapping_sub((*g).bpc).wrapping_div(4u32);
    ((*(*g).env).t1 as i32 != 0
        && t1_planned as i32 != 0
        && (*g).step == 0
        && (*g).r#dyn == 0
        && (*g).at.pc >= (*g).bpc
        && *i < plan_n
        && plan_pc == (*g).bpc
        && t1_role[*i as usize] as i32 != 0
        && ((*g).at.bd == 0 || t1_role[*i as usize] as i32 == 2i32)) as i32
}
unsafe fn spad_hint_at(mut g: *const Generator, mut i: u32, mut d: i32) -> i32 {
    ((*g).at.pc >= (*g).bpc
        && i < plan_n
        && plan_pc == (*g).bpc
        && (sp_ok[i as usize] == SP_SPAD
            || sp_ok[i as usize] as i32 != 0
                && sp_val[i as usize].wrapping_add(d as u32) >> 10i32
                    == (0x1f800000i32 >> 10i32) as u32))
        as i32
}
unsafe fn spad_hint(mut g: *const Generator, mut code: u32) -> i32 {
    return (code >> 21i32 & 31u32 != 0
        && spad_hint_at(
            g,
            (*g).at.pc.wrapping_sub((*g).bpc).wrapping_div(4u32),
            code as i16 as i32,
        ) != 0) as i32;
}
unsafe fn img_delta(mut a: u32, mut d: *mut u32) -> i32 {
    let mut p: u32 = a >> 21i32;
    let mut s: u32 = p & !(3u32);
    if s != 0u32 && s != 0x400u32 && s != 0x500u32 || p == 0x400u32 {
        return 0i32;
    }
    *d = (p << 21i32).wrapping_sub(0x80000000u32);
    1i32
}
unsafe fn img_hint(mut g: *const Generator, mut code: u32, mut d: *mut u32) -> i32 {
    let mut i: u32 = (*g).at.pc.wrapping_sub((*g).bpc).wrapping_div(4u32);
    ((*(*g).env).img as i32 != 0
        && code >> 21i32 & 31u32 != 0
        && (*g).at.pc >= (*g).bpc
        && i < plan_n
        && plan_pc == (*g).bpc
        && sp_ok[i as usize] as i32 != 0
        && sp_ld[i as usize] == 0
        && img_delta(
            sp_val[i as usize].wrapping_add(code as i16 as i32 as u32),
            d,
        ) != 0) as i32
}
unsafe fn t1_guard(
    mut g: *mut Generator,
    mut i: u32,
    mut r: u32,
    mut n: u32,
    mut low: u32,
    mut hh: *mut i32,
    mut pp: *mut i32,
) -> i32 {
    let mut h: i32 = cache_find(g, (31u32).wrapping_add(r) as i32);
    let mut v: i32 = 0;
    let mut cnt: i32 = 0i32;
    let mut site: i32 = 0i32;
    let mut a: i32 = 0;
    let mut span: u32 = 0;
    let mut ram_pt: u32 =
        ((*(*g).env).page_pair as u32).wrapping_sub((*(*g).env).ram as u32 >> 12i32);
    let mut sp_jump: *mut u8 = core::ptr::null_mut();
    let mut sl: *mut slow = core::ptr::null_mut::<slow>();
    let mut k: u32 = 0u32;
    while (k as usize) < POOL {
        cnt += ((*g).cached[k as usize] as i32 >= 32i32) as i32;
        k = k.wrapping_add(1);
    }
    if h < 0i32 && cnt >= HP_MAX {
        return 0i32;
    }
    if h >= 0i32 {
        (*g).pinned |= (1u32) << h;
    }
    v = get(g, r as i32, Register::A1.0 as i32);
    if h < 0i32 {
        h = cache_slot(g, (31u32).wrapping_add(r) as i32);
    }
    (*g).cached[h as usize] = -1_i8;
    sl = slow_add(g, rv32_call::RV32_CALL_LOAD.0 as i32, 0usize, n);
    (*g).cached[h as usize] = (31u32).wrapping_add(r) as i8;
    (*g).hp_mask = ((*g).hp_mask as u32 | (1u32) << h) as u8;
    (*sl).guard = 1u8;
    (*sl).regs = 1i32;
    span = (t1_hi[i as usize] as i32 - t1_lo[i as usize] as i32) as u32;
    (*sl).t1_v = v as u8;
    (*sl).t1_hp = pool[h as usize];
    (*sl).t1_lo = t1_lo[i as usize];
    (*sl).t1_span = span as u16;
    a = v;
    if t1_lo[i as usize] != 0 {
        emit(
            g,
            i_type(
                t1_lo[i as usize] as i32,
                v,
                0u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
        a = Register::T0.0 as i32;
    } else {
        (*sl).ar = v as u8;
    }
    if tail_far == 0 && span <= 0x400u32 && spad_hint_at(g, i, t1_lo[i as usize] as i32) != 0 {
        emit(g, i_type(10i32, a, 5u32, Register::T1.0 as i32, 0x13u32));
        slow_branch(
            g,
            sl,
            &raw mut site,
            b_type(0i32, Register::P1.0 as i32, Register::T1.0 as i32, 1u32),
        );
        emit(g, i_type(0x3ffi32, a, 7u32, Register::T2.0 as i32, 0x13u32));
        li(g, Register::T1.0 as i32, (0x400u32).wrapping_sub(span));
        slow_branch(
            g,
            sl,
            &raw mut site,
            b_type(0i32, Register::T2.0 as i32, Register::T1.0 as i32, 6u32),
        );
        li(
            g,
            Register::T1.0 as i32,
            ((*(*g).env).hw as u32).wrapping_sub(t1_lo[i as usize] as i32 as u32),
        );
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::T2.0 as i32,
                0u32,
                pool[h as usize] as i32,
                0x33u32,
            ),
        );
        (*sl).sp_first = 1u8;
        if t1_st[i as usize] != 0 {
            sp_jump = (*g).p;
            emit(g, j_type(0i32, Register::X0.0 as i32));
        }
    } else {
        let mut e: u32 = if t1_pre[i as usize] as i32 != 0 {
            i.wrapping_add(1u32)
        } else {
            i
        };
        let mut d: u32 = 0u32;
        let mut img: i32 = ((*(*g).env).img as i32 != 0
            && e < plan_n
            && plan_pc == (*g).bpc
            && sp_ok[e as usize] as i32 != 0
            && sp_ld[e as usize] == 0
            && img_delta(
                sp_val[e as usize].wrapping_add(t1_lo[i as usize] as i32 as u32),
                &raw mut d,
            ) != 0) as i32;
        if img != 0 {
            emit(
                g,
                d & 0xfffff000u32 | ((Register::T2.0 as i32) << 7i32) as u32 | 0x37u32,
            );
            emit(
                g,
                r_type(
                    0x20u32,
                    Register::T2.0 as i32,
                    a,
                    0u32,
                    Register::T0.0 as i32,
                    0x33u32,
                ),
            );
            a = Register::T0.0 as i32;
            (*sl).img = 1u8;
        }
        if fits12(1i32 - span as i32) != 0 {
            emit(
                g,
                i_type(
                    1i32 - span as i32,
                    Register::RAM_LIMIT.0 as i32,
                    0u32,
                    Register::T1.0 as i32,
                    0x13u32,
                ),
            );
        } else {
            li(g, Register::T1.0 as i32, (0x80200001u32).wrapping_sub(span));
        }
        slow_branch(
            g,
            sl,
            &raw mut site,
            b_type(0i32, Register::T1.0 as i32, a, 5u32),
        );
        if img == 0 {
            emit(
                g,
                r_type(
                    0u32,
                    Register::RAM_BASE.0 as i32,
                    v,
                    0u32,
                    pool[h as usize] as i32,
                    0x33u32,
                ),
            );
        } else if t1_lo[i as usize] == 0 {
            emit(
                g,
                r_type(
                    0u32,
                    Register::RAM_BASE.0 as i32,
                    Register::T0.0 as i32,
                    0u32,
                    pool[h as usize] as i32,
                    0x33u32,
                ),
            );
        } else {
            emit(
                g,
                r_type(
                    0x20u32,
                    Register::T2.0 as i32,
                    v,
                    0u32,
                    pool[h as usize] as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                r_type(
                    0u32,
                    Register::RAM_BASE.0 as i32,
                    pool[h as usize] as i32,
                    0u32,
                    pool[h as usize] as i32,
                    0x33u32,
                ),
            );
        }
    }
    (*sl).cont = (*g).p;
    if t1_st[i as usize] != 0 {
        li(g, Register::T1.0 as i32, ram_pt);
        if t1_lo[i as usize] != 0 {
            emit(
                g,
                i_type(
                    t1_lo[i as usize] as i32,
                    pool[h as usize] as i32,
                    0u32,
                    Register::T0.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                g,
                i_type(
                    12i32,
                    Register::T0.0 as i32,
                    5u32,
                    Register::T0.0 as i32,
                    0x13u32,
                ),
            );
        } else {
            emit(
                g,
                i_type(
                    12i32,
                    pool[h as usize] as i32,
                    5u32,
                    Register::T0.0 as i32,
                    0x13u32,
                ),
            );
        }
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::T0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                0i32,
                Register::T0.0 as i32,
                4u32,
                Register::T0.0 as i32,
                0x3u32,
            ),
        );
        slow_branch(
            g,
            sl,
            &raw mut site,
            b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
        );
    }
    (*sl).t1_cont = (*g).p;
    if !sp_jump.is_null() {
        patch(sp_jump, (*g).p);
    }
    if t1_wmax[i as usize] as i32 > 1i32
        && low
            < if t1_wmax[i as usize] as i32 > 2i32 {
                2u32
            } else {
                1u32
            }
    {
        emit(
            g,
            i_type(
                t1_wmax[i as usize] as i32 - 1i32,
                v,
                7u32,
                Register::T2.0 as i32,
                0x13u32,
            ),
        );
        slow_branch(
            g,
            sl,
            &raw mut site,
            b_type(0i32, Register::X0.0 as i32, Register::T2.0 as i32, 1u32),
        );
    }
    *hh = h;
    *pp = -1i32;
    1i32
}
#[inline(never)]
unsafe fn t1_load(mut g: *mut Generator, mut code: u32, mut n: u32, mut k: i32) -> i32 {
    let mut i: u32 = 0;
    let mut r: u32 = code >> 21i32 & 31u32;
    let mut h: i32 = 0;
    let mut p: i32 = 0;
    if t1_at(g, &raw mut i) == 0 {
        return 0i32;
    }
    cache_begin(g);
    if t1_role[i as usize] as i32 == 2i32 {
        h = cache_find(g, (31u32).wrapping_add(r) as i32);
        if h < 0i32 {
            return 0i32;
        }
        (*g).pinned |= (1u32) << h;
    } else if t1_guard(g, i, r, n, base_low(g), &raw mut h, &raw mut p) == 0 {
        return 0i32;
    }
    emit(
        g,
        load_reg(k, load_dest(g), pool[h as usize] as i32, code as i16 as i32),
    );
    1i32
}
#[inline(never)]
unsafe fn t1_store(
    mut g: *mut Generator,
    mut code: u32,
    mut n: u32,
    mut next: u32,
) -> i32 {
    let mut i: u32 = 0;
    let mut k: i32 = store_index(code);
    let mut h: i32 = 0;
    let mut p: i32 = 0;
    let mut v: i32 = 0;
    let mut r: u32 = code >> 21i32 & 31u32;
    if t1_at(g, &raw mut i) == 0 {
        return 0i32;
    }
    cache_begin(g);
    if t1_role[i as usize] as i32 == 2i32 {
        h = cache_find(g, (31u32).wrapping_add(r) as i32);
        if h < 0i32 {
            return 0i32;
        }
        (*g).pinned |= (1u32) << h;
    } else if t1_guard(g, i, r, n, base_low(g), &raw mut h, &raw mut p) == 0 {
        return 0i32;
    }
    v = get(g, (code >> 16i32 & 31u32) as i32, Register::A2.0 as i32);
    store_at(g, k, v, pool[h as usize] as i32, code as i16 as i32);
    1i32
}
unsafe fn emit_load(mut g: *mut Generator, mut code: u32, mut n: u32) {
    emit_load_as(g, code, n, load_index(code));
}
unsafe fn is_partial(mut code: u32) -> i32 {
    (code >> 26i32 == 0x22u32 || code >> 26i32 == 0x26u32) as i32
}
unsafe fn emit_pair(mut g: *mut Generator, mut lwr: u32, mut n: u32) {
    let mut base: u32 = ((*(*g).env).ram as u32).wrapping_sub(0x80000000u32);
    let mut lo: i32 = (base << 20i32) as i32 >> 20i32;
    let mut sl: *mut slow = core::ptr::null_mut::<slow>();
    let mut site: i32 = 0i32;
    cache_begin(g);
    mem_addr(g, lwr);
    sl = slow_add(g, rv32_call::RV32_CALL_LOAD.0 as i32, 0usize, n);
    (*sl).pair = 1u8;
    (*sl).guard = (*sl).pair;
    (*sl).regs = 1i32;
    li(g, Register::T1.0 as i32, 0x801ffffcu32);
    slow_branch(
        g,
        sl,
        &raw mut site,
        b_type(0i32, Register::T1.0 as i32, Register::A1.0 as i32, 5u32),
    );
    (*sl).cont = (*g).p;
    emit(
        g,
        i_type(
            -4i32,
            Register::A1.0 as i32,
            7u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        base.wrapping_sub(lo as u32) & 0xfffff000u32
            | ((Register::T1.0 as i32) << 7i32) as u32
            | 0x37u32,
    );
    emit(
        g,
        r_type(
            0u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    if lo > 2043i32 {
        emit(
            g,
            i_type(
                lo,
                Register::T0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
        lo = 0_i32;
    }
    emit(
        g,
        i_type(
            lo,
            Register::T0.0 as i32,
            2u32,
            Register::A0.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            lo + 4i32,
            Register::T0.0 as i32,
            2u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            3i32,
            Register::A1.0 as i32,
            7u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            3i32,
            Register::T1.0 as i32,
            1u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            Register::T1.0 as i32,
            Register::A0.0 as i32,
            5u32,
            Register::A0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            1i32,
            Register::T0.0 as i32,
            1u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            31i32,
            Register::T1.0 as i32,
            4u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            1u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            Register::T0.0 as i32,
            Register::A0.0 as i32,
            6u32,
            Register::A0.0 as i32,
            0x33u32,
        ),
    );
}
unsafe fn emit_partial(mut g: *mut Generator, mut code: u32, mut n: u32) {
    let mut rs: i32 = (code >> 21i32 & 31u32) as i32;
    let mut rt: i32 = (code >> 16i32 & 31u32) as i32;
    let mut old: i32 = 0;
    let mut a: i32 = 0;
    let mut imm: i32 = code as i16 as i32;
    emit_load_as(g, code, n, 4i32);
    if rt == 0 {
        return;
    }
    cache_begin(g);
    a = get(g, rs, Register::T0.0 as i32);
    if fits12(imm) != 0 {
        emit(g, i_type(imm, a, 0u32, Register::T1.0 as i32, 0x13u32));
    } else {
        li(g, Register::T1.0 as i32, imm as u32);
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                a,
                0u32,
                Register::T1.0 as i32,
                0x33u32,
            ),
        );
    }
    emit(
        g,
        i_type(
            3i32,
            Register::T1.0 as i32,
            7u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            3i32,
            Register::T1.0 as i32,
            1u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    if rt as u32 == (*g).cur.reg as u32 {
        li(
            g,
            Register::A2.0 as i32,
            pend_addr(g, (*g).cur.word as i32) as u32,
        );
        emit(
            g,
            i_type(
                0i32,
                Register::A2.0 as i32,
                2u32,
                Register::A2.0 as i32,
                0x3u32,
            ),
        );
        old = Register::A2.0 as i32;
    } else if (*g).r#dyn != 0 {
        let mut other: *mut u8 = core::ptr::null_mut();
        old = get(g, rt, Register::T2.0 as i32);
        emit(g, i_type(0i32, old, 0u32, Register::A2.0 as i32, 0x13u32));
        emit(
            g,
            i_type(
                815usize as i32 + 64i32 + sp_push,
                Register::S0.0 as i32,
                4u32,
                Register::A3.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                Register::A3.0 as i32,
                Register::S0.0 as i32,
                0u32,
                Register::T2.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                816usize as i32 + 64i32 + sp_push,
                Register::T2.0 as i32,
                4u32,
                Register::T2.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            i_type(
                rt,
                Register::T2.0 as i32,
                4u32,
                Register::T2.0 as i32,
                0x13u32,
            ),
        );
        other = (*g).p;
        emit(
            g,
            b_type(0i32, Register::X0.0 as i32, Register::T2.0 as i32, 1u32),
        );
        emit(
            g,
            r_type(
                0x10u32,
                Register::S0.0 as i32,
                Register::A3.0 as i32,
                4u32,
                Register::A3.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                820i32 + 64i32 + sp_push,
                Register::A3.0 as i32,
                2u32,
                Register::A2.0 as i32,
                0x3u32,
            ),
        );
        patch(other, (*g).p);
        old = Register::A2.0 as i32;
    } else {
        old = get(g, rt, Register::T2.0 as i32);
    }
    if code >> 26i32 == 0x22u32 {
        emit(
            g,
            i_type(
                24i32,
                Register::X0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0x20u32,
                Register::T1.0 as i32,
                Register::T0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                Register::T0.0 as i32,
                Register::A0.0 as i32,
                1u32,
                Register::A0.0 as i32,
                0x33u32,
            ),
        );
        li(g, Register::T2.0 as i32, 0xffffffu32);
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::T2.0 as i32,
                5u32,
                Register::T2.0 as i32,
                0x33u32,
            ),
        );
    } else {
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::A0.0 as i32,
                5u32,
                Register::A0.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                -1i32,
                Register::X0.0 as i32,
                0u32,
                Register::T2.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::T2.0 as i32,
                5u32,
                Register::T2.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0x20u32,
                Register::T2.0 as i32,
                old,
                7u32,
                Register::T2.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                Register::T2.0 as i32,
                Register::A0.0 as i32,
                6u32,
                Register::A0.0 as i32,
                0x33u32,
            ),
        );
        return;
    }
    emit(
        g,
        r_type(
            0u32,
            Register::T2.0 as i32,
            old,
            7u32,
            Register::T2.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            Register::T2.0 as i32,
            Register::A0.0 as i32,
            6u32,
            Register::A0.0 as i32,
            0x33u32,
        ),
    );
}
unsafe fn cycle_now(mut g: *mut Generator, mut n: u32) {
    li(g, Register::T1.0 as i32, tk(g, n));
    emit(
        g,
        r_type(
            0u32,
            Register::T1.0 as i32,
            Register::S3.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x33u32,
        ),
    );
    if (*(*g).env).tick != 0 {
        if 16i32 - (*(*g).env).tick_q as i32 != 0 {
            emit(
                g,
                i_type(
                    16i32 - (*(*g).env).tick_q as i32,
                    Register::T1.0 as i32,
                    5u32,
                    Register::T1.0 as i32,
                    0x13u32,
                ),
            );
        }
        emit(
            g,
            i_type(
                528usize as i32 + 64i32 + sp_push,
                Register::S0.0 as i32,
                2u32,
                Register::T0.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::T0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        return;
    }
    if (*(*g).env).stall_at[0usize] != (*(*g).env).stall_at[1usize]
        && (*(*g).env).stall == (*(*g).env).stall_at[0usize]
    {
        emit(
            g,
            i_type(
                804usize as i32 + 64i32 + sp_push,
                Register::S0.0 as i32,
                2u32,
                Register::T2.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            r_type(
                0x1u32,
                Register::T2.0 as i32,
                Register::T1.0 as i32,
                0u32,
                Register::T1.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                800i32 + 64i32 + sp_push,
                Register::S0.0 as i32,
                2u32,
                Register::T2.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                Register::T2.0 as i32,
                Register::T1.0 as i32,
                0u32,
                Register::T1.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                16i32,
                Register::T1.0 as i32,
                5u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            i_type(
                528usize as i32 + 64i32 + sp_push,
                Register::S0.0 as i32,
                2u32,
                Register::T0.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::T0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        return;
    }
    cycle_at(g);
}
unsafe fn cycle_at(mut g: *mut Generator) {
    emit(
        g,
        i_type(
            804usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::T2.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0x1u32,
            Register::T2.0 as i32,
            Register::T1.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0x1u32,
            Register::T2.0 as i32,
            Register::T1.0 as i32,
            3u32,
            Register::T1.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            800i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::T2.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            Register::T2.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            Register::T2.0 as i32,
            Register::T0.0 as i32,
            3u32,
            Register::T2.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            Register::T2.0 as i32,
            Register::T1.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            16i32,
            Register::T0.0 as i32,
            5u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            16i32,
            Register::T1.0 as i32,
            1u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            6u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            528usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
}
static mut tick_live: usize = 0;
unsafe fn tick_lo(mut off: usize) -> i32 {
    return ((tick_live.wrapping_add(off) as u32) << 20i32) as i32 >> 20i32;
}
unsafe fn tick_st(mut g: *mut Generator, mut r: i32) {
    let mut a: u32 = (tick_live as u32).wrapping_add(4u32);
    let mut lo: i32 = (a << 20i32) as i32 >> 20i32;
    emit(
        g,
        a.wrapping_sub(lo as u32) & 0xfffff000u32 | (r << 7i32) as u32 | 0x37u32,
    );
    emit(g, i_type(lo, r, 2u32, r, 0x3u32));
}
unsafe fn tick_test(mut g: *mut Generator, mut r: i32) -> *mut u8 {
    let mut b: *mut u8 = core::ptr::null_mut();
    emit(
        g,
        (tick_live as u32).wrapping_sub(tick_lo(0usize) as u32) & 0xfffff000u32
            | ((Register::T2.0 as i32) << 7i32) as u32
            | 0x37u32,
    );
    emit(
        g,
        i_type(tick_lo(0usize), Register::T2.0 as i32, 4u32, r, 0x3u32),
    );
    b = (*g).p;
    emit(g, b_type(0i32, Register::X0.0 as i32, r, 0u32));
    b
}
#[inline(always)]
unsafe fn cycle_at_rt(mut g: *mut Generator, mut narrow: i32) {
    let mut off: *mut u8 = core::ptr::null_mut();
    let mut done: *mut u8 = core::ptr::null_mut();
    if tick_live != 0 {
        off = tick_test(g, Register::T0.0 as i32);
        emit(
            g,
            i_type(
                tick_lo(2usize),
                Register::T2.0 as i32,
                4u32,
                Register::T2.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                Register::T2.0 as i32,
                Register::T1.0 as i32,
                5u32,
                Register::T1.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                528usize as i32 + 64i32 + sp_push,
                Register::S0.0 as i32,
                2u32,
                Register::T0.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::T0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        done = (*g).p;
        emit(g, j_type(0i32, Register::X0.0 as i32));
        patch(off, (*g).p);
    }
    if narrow != 0 {
        emit(
            g,
            i_type(
                804usize as i32 + 64i32 + sp_push,
                Register::S0.0 as i32,
                2u32,
                Register::T0.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            r_type(
                0x1u32,
                Register::T0.0 as i32,
                Register::T1.0 as i32,
                0u32,
                Register::T1.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                800i32 + 64i32 + sp_push,
                Register::S0.0 as i32,
                2u32,
                Register::T0.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                Register::T0.0 as i32,
                Register::T1.0 as i32,
                0u32,
                Register::T1.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                16i32,
                Register::T1.0 as i32,
                5u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            i_type(
                528usize as i32 + 64i32 + sp_push,
                Register::S0.0 as i32,
                2u32,
                Register::T0.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::T0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
    } else {
        cycle_at(g);
    }
    if !done.is_null() {
        patch(done, (*g).p);
    }
}
#[inline(always)]
unsafe fn cop2_inline(mut k: i32, mut rd: i32) -> i32 {
    match k {
        0 => {
            return (rd != 15i32 && rd != 28i32 && rd != 29i32) as i32;
        }
        2 => return (rd != 28i32) as i32,
        3 => return (rd != 31i32) as i32,
        _ => {}
    }
    1i32
}
unsafe fn cp2_read(mut g: *mut Generator, mut rd: i32, mut r: i32) {
    match rd {
        1 | 3 | 5 | 8 | 9 | 10 | 11 => {
            emit(
                g,
                i_type(
                    (offset_of!(PsxRegisters, cp2.d) + 4 * (rd as usize)) as i32 + 64i32 + sp_push,
                    Register::S0.0 as i32,
                    1u32,
                    r,
                    0x3u32,
                ),
            );
            emit(
                g,
                s_type(
                    (offset_of!(PsxRegisters, cp2.d) + 4 * (rd as usize)) as i32 + 64i32 + sp_push,
                    r,
                    Register::S0.0 as i32,
                    2u32,
                ),
            );
        }
        7 | 16 | 17 | 18 | 19 => {
            emit(
                g,
                i_type(
                    (offset_of!(PsxRegisters, cp2.d) + 4 * (rd as usize)) as i32 + 64i32 + sp_push,
                    Register::S0.0 as i32,
                    5u32,
                    r,
                    0x3u32,
                ),
            );
            emit(
                g,
                s_type(
                    (offset_of!(PsxRegisters, cp2.d) + 4 * (rd as usize)) as i32 + 64i32 + sp_push,
                    r,
                    Register::S0.0 as i32,
                    2u32,
                ),
            );
        }
        _ => {
            emit(
                g,
                i_type(
                    (offset_of!(PsxRegisters, cp2.d) + 4 * (rd as usize)) as i32 + 64i32 + sp_push,
                    Register::S0.0 as i32,
                    2u32,
                    r,
                    0x3u32,
                ),
            );
        }
    };
}
unsafe fn cp2_write(mut g: *mut Generator, mut rd: i32, mut r: i32) {
    if rd == 15i32 {
        emit(
            g,
            i_type(
                316usize as i32 + 64i32 + sp_push,
                Register::S0.0 as i32,
                2u32,
                Register::T1.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            i_type(
                320i32 + 64i32 + sp_push,
                Register::S0.0 as i32,
                2u32,
                Register::T2.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            s_type(
                312usize as i32 + 64i32 + sp_push,
                Register::T1.0 as i32,
                Register::S0.0 as i32,
                2u32,
            ),
        );
        emit(
            g,
            s_type(
                316usize as i32 + 64i32 + sp_push,
                Register::T2.0 as i32,
                Register::S0.0 as i32,
                2u32,
            ),
        );
        emit(g, s_type(320i32 + 64i32 + sp_push, r, Register::S0.0 as i32, 2u32));
        emit(
            g,
            s_type(
                324usize as i32 + 64i32 + sp_push,
                r,
                Register::S0.0 as i32,
                2u32,
            ),
        );
    } else if rd == 30i32 {
        emit(
            g,
            s_type(
                384usize as i32 + 64i32 + sp_push,
                r,
                Register::S0.0 as i32,
                2u32,
            ),
        );
        emit(
            g,
            i_type(0x400i32 | 31i32, r, 5u32, Register::T1.0 as i32, 0x13u32),
        );
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                r,
                4u32,
                Register::T1.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                0x600i32,
                Register::T1.0 as i32,
                1u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            s_type(
                388usize as i32 + 64i32 + sp_push,
                Register::T1.0 as i32,
                Register::S0.0 as i32,
                2u32,
            ),
        );
    } else if rd != 31i32 {
        emit(
            g,
            s_type(
                (offset_of!(PsxRegisters, cp2.d) + 4 * (rd as usize)) as i32 + 64i32 + sp_push,
                r,
                Register::S0.0 as i32,
                2u32,
            ),
        );
    }
}
unsafe fn step_cycles(mut g: *const Generator, mut pc: u32) -> u32 {
    (((*g).at.pc.wrapping_sub(pc).wrapping_div(4u32) as u64).wrapping_mul((*(*g).env).step as u64)
        >> 16i32) as u32
}
unsafe fn thr_counts(mut g: *const Generator, mut lat: u32) -> u32 {
    return ((lat as u64).wrapping_add(1_u64) << 16i32)
        .wrapping_add((*(*g).env).step as u64)
        .wrapping_sub(1_u64)
        .wrapping_div((*(*g).env).step as u64) as u32;
}
unsafe fn gte_may_stall(mut g: *const Generator, mut cmd: i32) -> i32 {
    match (*g).gte as i32 {
        1 => return 0i32,
        2 => {
            if cmd == 0
                && (*(*g).env).step1 as i32 != 0
                && (*g).at.pc.wrapping_sub((*g).gte_pc).wrapping_div(4u32) >= (*g).gte_lat as u32
            {
                return 0i32;
            }
            return (step_cycles(g, (*g).gte_pc) <= (*g).gte_lat as u32) as i32;
        }
        _ => {}
    }
    1i32
}
unsafe fn md_may_stall(mut g: *const Generator) -> i32 {
    match (*g).md as i32 {
        1 => return 0i32,
        2 => {
            return (step_cycles(g, (*g).md_pc) <= (*g).md_lat as u32) as i32;
        }
        _ => {}
    }
    1i32
}
unsafe fn busy_live(mut g: *const Generator) -> i32 {
    let mut d: u32 = (*g).at.pc.wrapping_sub((*g).bz_pc).wrapping_div(4u32);
    (d < 2u32
        || (d.wrapping_sub(1u32) as u64).wrapping_mul((*(*g).env).step as u64) >> 16i32
            <= (*g).bz_lat as u64) as i32
}
unsafe fn busy_emit(mut g: *mut Generator, mut n: u32, mut lat: u32, mut chk: i32) {
    let mut b: *mut u8 = core::ptr::null_mut();
    if chk != 0 {
        emit(
            g,
            i_type(
                20i32 + sp_push,
                Register::SP.0 as i32,
                2u32,
                Register::T0.0 as i32,
                0x3u32,
            ),
        );
        b = (*g).p;
        emit(
            g,
            b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
        );
    }
    cycle_now(g, n);
    emit(
        g,
        i_type(
            lat as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        s_type(
            792usize as i32 + 64i32 + sp_push,
            Register::T0.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    if !b.is_null() {
        patch(b, (*g).p);
    }
}
unsafe fn busy_store(mut g: *mut Generator) {
    if (*g).bz as i32 != 0 && busy_live(g) != 0 {
        busy_emit(g, (*g).bz_n, (*g).bz_lat as u32, (*g).bz_slow as i32);
    }
    (*g).bz = 0u8;
}
unsafe fn busy_slow_ahead(mut g: *mut Generator) {
    if (*g).bz as i32 != 0 && (*g).bz_slow == 0 && busy_live(g) != 0 {
        emit(
            g,
            s_type(
                20i32 + sp_push,
                Register::X0.0 as i32,
                Register::SP.0 as i32,
                2u32,
            ),
        );
        (*g).bz_slow = 1u8;
    }
}
unsafe fn busy_store_site(
    mut g: *mut Generator,
    mut st: *const rv32_site,
    mut call: i32,
) {
    let mut e: *const rv32rec_env = (*g).env;
    if (*st).busy == 0 {
        return;
    }
    if call != 0 && (*e).busy_set != 0 {
        let mut r#fn: usize = (*e).busy_set.wrapping_sub(
            (if (*st).busy_chk as i32 != 0 {
                8i32
            } else {
                0i32
            }) as usize,
        );
        let mut at: u32 = 0;
        let mut to: u32 = (*e)
            .copy
            .wrapping_add(r#fn.wrapping_sub((*e).shared as usize) as u32);
        if (*e).tick_live != 0 {
            li(
                g,
                Register::T1.0 as i32,
                tk(g, (*st).busy_n) | ((*st).busy_lat as u32) << 16i32,
            );
        } else {
            li(
                g,
                Register::T1.0 as i32,
                (*st).busy_n | (((*st).busy_lat as i32) << 8i32) as u32,
            );
        }
        at = (*e)
            .code_seen
            .wrapping_add(((*g).p as usize).wrapping_sub((*e).code_host) as u32)
            as u32;
        if (*g).build == 0
            && (*e).copy != 0
            && to.wrapping_sub(at) as i32 >= -((1i32) << 20i32)
            && (to.wrapping_sub(at) as i32) < (1i32) << 20i32
        {
            emit(g, j_type(to.wrapping_sub(at) as i32, Register::RA.0 as i32));
        } else {
            li(g, Register::RA.0 as i32, r#fn as u32);
            emit(
                g,
                i_type(
                    0i32,
                    Register::RA.0 as i32,
                    0u32,
                    Register::RA.0 as i32,
                    0x67u32,
                ),
            );
        }
        return;
    }
    busy_emit(
        g,
        (*st).busy_n,
        (*st).busy_lat as u32,
        (*st).busy_chk as i32,
    );
    emit(
        g,
        i_type(
            1i32,
            Register::X0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        s_type(
            20i32 + sp_push,
            Register::T0.0 as i32,
            Register::SP.0 as i32,
            2u32,
        ),
    );
}
unsafe fn shared_jump(mut g: *mut Generator, mut r#fn: usize) {
    let mut e: *const rv32rec_env = (*g).env;
    let mut at: u32 = (*e)
        .code_seen
        .wrapping_add(((*g).p as usize).wrapping_sub((*e).code_host) as u32);
    let mut to: u32 = (*e)
        .copy
        .wrapping_add(r#fn.wrapping_sub((*e).shared as usize) as u32);
    if (*g).build == 0
        && (*e).copy != 0
        && to.wrapping_sub(at) as i32 >= -((1i32) << 20i32)
        && (to.wrapping_sub(at) as i32) < (1i32) << 20i32
    {
        emit(g, j_type(to.wrapping_sub(at) as i32, Register::X0.0 as i32));
    } else {
        li(g, Register::T2.0 as i32, r#fn as u32);
        emit(
            g,
            i_type(
                0i32,
                Register::T2.0 as i32,
                0u32,
                Register::X0.0 as i32,
                0x67u32,
            ),
        );
    };
}
unsafe fn thr_skip(mut g: *mut Generator, mut off: i32, mut n: u32) -> *mut u8 {
    let mut b: *mut u8 = core::ptr::null_mut();
    emit(
        g,
        i_type(
            off,
            Register::SP.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    n = tk(g, n) as u32;
    if n != 0 && fits12(n as i32) != 0 {
        emit(
            g,
            i_type(
                n as i32,
                Register::S3.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
    } else if n != 0 {
        li(g, Register::T0.0 as i32, n);
        emit(
            g,
            r_type(
                0u32,
                Register::T0.0 as i32,
                Register::S3.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
    }
    b = (*g).p;
    emit(
        g,
        b_type(
            0i32,
            Register::T1.0 as i32,
            if n != 0 {
                Register::T0.0 as i32
            } else {
                Register::S3.0 as i32
            },
            7u32,
        ),
    );
    b
}
unsafe fn thr_set(mut g: *mut Generator, mut off: i32, mut n: u32, mut lat: u32) {
    let mut t: u32 = tk(g, n.wrapping_add(thr_counts(g, lat)));
    if fits12(t as i32) != 0 {
        emit(
            g,
            i_type(
                t as i32,
                Register::S3.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
    } else {
        li(g, Register::T0.0 as i32, t);
        emit(
            g,
            r_type(
                0u32,
                Register::T0.0 as i32,
                Register::S3.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
    }
    emit(
        g,
        s_type(off, Register::T0.0 as i32, Register::SP.0 as i32, 2u32),
    );
}
unsafe fn stall_phase_ok(mut g: *const Generator) -> i32 {
    ((*(*g).env).stalls as i32 != 0
        && (*g).bz as i32 != 0
        && busy_live(g) != 0
        && (*g).step == 0
        && (*g).at.bd == 0
        && (*g).build == 0) as i32
}
unsafe fn stall_phase(
    mut g: *mut Generator,
    mut n: u32,
    mut lat: u32,
    mut old: Option<unsafe fn(*mut Generator, u32, u32) -> ()>,
) {
    let mut ds: u32 = n.wrapping_sub((*g).bz_n).wrapping_mul((*(*g).env).step);
    let mut dl: u32 = ds & 0xffffu32;
    let mut left: i32 = (*g).bz_lat as i32 - (ds >> 16i32) as i32;
    let mut none: i32 = (left <= 0i32 && ds < 0xffff0000u32) as i32;
    let mut slow: *mut u8 = core::ptr::null_mut();
    let mut skip: *mut u8 = core::ptr::null_mut();
    let mut done: *mut u8 = core::ptr::null_mut();
    if none != 0 {
        if (*g).bz_slow != 0 {
            emit(
                g,
                i_type(
                    20i32 + sp_push,
                    Register::SP.0 as i32,
                    2u32,
                    Register::T0.0 as i32,
                    0x3u32,
                ),
            );
            skip = (*g).p;
            emit(
                g,
                b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 0u32),
            );
            if let Some(old) = old {
                old(g, n, lat);
            }
            patch(skip, (*g).p);
        }
        return;
    }
    if (*g).bz_slow != 0 {
        emit(
            g,
            i_type(
                20i32 + sp_push,
                Register::SP.0 as i32,
                2u32,
                Register::T0.0 as i32,
                0x3u32,
            ),
        );
        slow = (*g).p;
        emit(
            g,
            b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
        );
    }
    if dl == 0 && left > 0i32 {
        emit(
            g,
            i_type(
                left,
                Register::X0.0 as i32,
                0u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
    } else {
        if fits12(tk(g, (*g).bz_n) as i32) != 0 {
            emit(
                g,
                i_type(
                    tk(g, (*g).bz_n) as i32,
                    Register::S3.0 as i32,
                    0u32,
                    Register::T1.0 as i32,
                    0x13u32,
                ),
            );
        } else {
            li(g, Register::T1.0 as i32, tk(g, (*g).bz_n));
            emit(
                g,
                r_type(
                    0u32,
                    Register::T1.0 as i32,
                    Register::S3.0 as i32,
                    0u32,
                    Register::T1.0 as i32,
                    0x33u32,
                ),
            );
        }
        if (*(*g).env).tick != 0 {
            if (*(*g).env).tick_q != 0 {
                emit(
                    g,
                    i_type(
                        (*(*g).env).tick_q as i32,
                        Register::T1.0 as i32,
                        1u32,
                        Register::T1.0 as i32,
                        0x13u32,
                    ),
                );
            }
        } else {
            emit(
                g,
                i_type(
                    804usize as i32 + 64i32 + sp_push,
                    Register::S0.0 as i32,
                    2u32,
                    Register::T2.0 as i32,
                    0x3u32,
                ),
            );
            emit(
                g,
                r_type(
                    0x1u32,
                    Register::T2.0 as i32,
                    Register::T1.0 as i32,
                    0u32,
                    Register::T1.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                i_type(
                    800i32 + 64i32 + sp_push,
                    Register::S0.0 as i32,
                    2u32,
                    Register::T2.0 as i32,
                    0x3u32,
                ),
            );
            emit(
                g,
                r_type(
                    0u32,
                    Register::T2.0 as i32,
                    Register::T1.0 as i32,
                    0u32,
                    Register::T1.0 as i32,
                    0x33u32,
                ),
            );
        }
        emit(
            g,
            r_type(
                0x4u32,
                0i32,
                Register::T1.0 as i32,
                4u32,
                Register::T1.0 as i32,
                0x33u32,
            ),
        );
        if left > 0i32 && (left - 1i32) < 2048i32 {
            li(g, Register::T2.0 as i32, (0x10000u32).wrapping_sub(dl));
            emit(
                g,
                r_type(
                    0u32,
                    Register::T2.0 as i32,
                    Register::T1.0 as i32,
                    3u32,
                    Register::T1.0 as i32,
                    0x33u32,
                ),
            );
            if left > 1i32 {
                emit(
                    g,
                    i_type(
                        left - 1i32,
                        Register::T1.0 as i32,
                        0u32,
                        Register::T1.0 as i32,
                        0x13u32,
                    ),
                );
            }
        } else {
            li(g, Register::T2.0 as i32, ds);
            emit(
                g,
                r_type(
                    0u32,
                    Register::T2.0 as i32,
                    Register::T1.0 as i32,
                    0u32,
                    Register::T1.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                i_type(
                    16i32,
                    Register::T1.0 as i32,
                    5u32,
                    Register::T1.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                g,
                i_type(
                    (*g).bz_lat as i32,
                    Register::X0.0 as i32,
                    0u32,
                    Register::T2.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                g,
                r_type(
                    0x20u32,
                    Register::T1.0 as i32,
                    Register::T2.0 as i32,
                    0u32,
                    Register::T1.0 as i32,
                    0x33u32,
                ),
            );
        }
        if left <= 1i32 {
            skip = (*g).p;
            emit(
                g,
                b_type(0i32, Register::T1.0 as i32, Register::X0.0 as i32, 5u32),
            );
        }
    }
    if (*(*g).env).tick as i32 != 0 && (*g).build == 0 {
        if 16i32 - (*(*g).env).tick_q as i32 != 0 {
            emit(
                g,
                i_type(
                    16i32 - (*(*g).env).tick_q as i32,
                    Register::T1.0 as i32,
                    1u32,
                    Register::T1.0 as i32,
                    0x13u32,
                ),
            );
        }
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::S3.0 as i32,
                0u32,
                Register::S3.0 as i32,
                0x33u32,
            ),
        );
        call_done(g, rv32_call::RV32_CALL_STALL_ADD.0 as i32);
    } else {
        call_to(
            g,
            rv32_call::RV32_CALL_STALL_ADD.0 as i32,
            (*(*g).env).stall_add,
        );
    }
    if !skip.is_null() {
        patch(skip, (*g).p);
    }
    if slow.is_null() {
        return;
    }
    done = (*g).p;
    emit(g, j_type(0i32, Register::X0.0 as i32));
    patch(slow, (*g).p);
    if let Some(old) = old {
        old(g, n, lat);
    }
    patch(done, (*g).p);
}
unsafe fn stall_transfer(mut g: *mut Generator, mut n: u32, mut lat: u32) {
    let mut skip: *mut u8 = thr_skip(g, 4i32 + sp_push, n);
    busy_store(g);
    call_count(g, rv32_call::RV32_CALL_STALL.0 as i32, n);
    call_to(g, rv32_call::RV32_CALL_STALL.0 as i32, (*(*g).env).stall);
    patch(skip, (*g).p);
}
unsafe fn stall_command(mut g: *mut Generator, mut n: u32, mut lat: u32) {
    let mut skip: *mut u8 = thr_skip(g, 4i32 + sp_push, n);
    busy_store(g);
    li(g, Register::A2.0 as i32, lat);
    call_count(g, rv32_call::RV32_CALL_STALL_CMD.0 as i32, n);
    call_to(
        g,
        rv32_call::RV32_CALL_STALL_CMD.0 as i32,
        (*(*g).env).stall_cmd,
    );
    patch(skip, (*g).p);
}
unsafe fn emit_cop2_inline(
    mut g: *mut Generator,
    mut code: u32,
    mut n: u32,
    mut src: i32,
) {
    let mut k: i32 = cop2_index(code);
    let mut rd: i32 = (code >> 11i32 & 31u32) as i32;
    if (*(*g).env).stalls as i32 != 0 && gte_may_stall(g, 0i32) != 0 {
        if stall_phase_ok(g) != 0 {
            stall_phase(
                g,
                n,
                0u32,
                Some(stall_transfer as unsafe fn(*mut Generator, u32, u32) -> ()),
            );
        } else {
            stall_transfer(g, n, 0u32);
        }
        emit(
            g,
            s_type(
                4i32 + sp_push,
                Register::X0.0 as i32,
                Register::SP.0 as i32,
                2u32,
            ),
        );
    }
    (*g).bz = 0u8;
    match k {
        0 => {
            cp2_read(g, rd, load_dest(g));
        }
        1 => {
            emit(
                g,
                i_type(
                    (offset_of!(PsxRegisters, cp2.c) + 4 * (rd as usize)) as i32 + 64i32 + sp_push,
                    Register::S0.0 as i32,
                    2u32,
                    load_dest(g),
                    0x3u32,
                ),
            );
        }
        2 => {
            cp2_write(g, rd, src);
        }
        3 => {
            match rd {
                4 | 12 | 20 | 26 | 27 | 29 | 30 => {
                    emit(
                        g,
                        i_type(0x605i32, src, 1u32, Register::A1.0 as i32, 0x13u32),
                    );
                    src = Register::A1.0 as i32;
                }
                _ => {}
            }
            emit(
                g,
                s_type(
                    (offset_of!(PsxRegisters, cp2.c) + 4 * (rd as usize)) as i32 + 64i32 + sp_push,
                    src,
                    Register::S0.0 as i32,
                    2u32,
                ),
            );
            if rv32rec_gte_group(rd) != 0 {
                let mut b: i32 = (rv32rec_gte_group(rd) >> 8i32 & 1u32) as i32;
                if (*g).gte_clr as i32 >> b & 1i32 == 0 {
                    emit(
                        g,
                        s_type(
                            880_i32 + 64i32 + sp_push + b,
                            Register::X0.0 as i32,
                            Register::SP.0 as i32,
                            0u32,
                        ),
                    );
                }
                (*g).gte_clr = ((*g).gte_clr as u32 | (1u32) << b) as u8;
            }
        }
        _ => {}
    };
}
unsafe fn hp_save(mut g: *mut Generator, mut s: *mut hp_save) {
    let mut i: u32 = (*g).at.pc.wrapping_sub((*g).bpc).wrapping_div(4u32);
    let mut keep: u32 = 0u32;
    (*s).n = 0u32;
    if RV32REC_F2 != 0
        && (*(*g).env).t1 as i32 != 0
        && t1_planned as i32 != 0
        && (*g).step == 0
        && (*g).r#dyn == 0
        && plan_pc == (*g).bpc
        && (*g).at.pc >= (*g).bpc
        && i < plan_n
    {
        keep = t1_keep_at[i as usize];
    }
    let mut m: u32 = (*g).hp_mask as u32;
    while m != 0 {
        let mut k: u32 = m.trailing_zeros() as i32 as u32;
        if keep >> (*g).cached[k as usize] as i32 - 31i32 & 1u32 != 0 {
            (*s).k[(*s).n as usize] = k as u8;
            let previous47 = (*s).n;
            (*s).n = (*s).n.wrapping_add(1);
            (*s).tag[previous47 as usize] = (*g).cached[k as usize];
        }
        m &= m.wrapping_sub(1u32);
    }
    let mut j: u32 = 0u32;
    while j < (*s).n {
        emit(
            g,
            s_type(
                ((24i32 + sp_push) as u32).wrapping_add((4u32).wrapping_mul(j)) as i32,
                pool[(*s).k[j as usize] as usize] as i32,
                Register::SP.0 as i32,
                2u32,
            ),
        );
        j = j.wrapping_add(1);
    }
}
unsafe fn hp_restore(mut g: *mut Generator, mut s: *const hp_save) {
    let mut j: u32 = 0u32;
    while j < (*s).n {
        emit(
            g,
            i_type(
                ((24i32 + sp_push) as u32).wrapping_add((4u32).wrapping_mul(j)) as i32,
                Register::SP.0 as i32,
                2u32,
                pool[(*s).k[j as usize] as usize] as i32,
                0x3u32,
            ),
        );
        (*g).cached[(*s).k[j as usize] as usize] = (*s).tag[j as usize];
        (*g).hp_mask = ((*g).hp_mask as u32 | (1u32) << (*s).k[j as usize] as i32) as u8;
        j = j.wrapping_add(1);
    }
}
unsafe fn emit_cop2(mut g: *mut Generator, mut code: u32, mut n: u32) {
    let mut k: i32 = cop2_index(code);
    let mut rd: i32 = (code >> 11i32 & 31u32) as i32;
    let mut r: i32 = Register::A1.0 as i32;
    cache_begin(g);
    if k >= 2i32 {
        r = get(g, (code >> 16i32 & 31u32) as i32, Register::A1.0 as i32);
        if r != Register::A1.0 as i32 && cop2_inline(k, rd) == 0 {
            emit(g, i_type(0i32, r, 0u32, Register::A1.0 as i32, 0x13u32));
            r = Register::A1.0 as i32;
        }
    }
    if cop2_inline(k, rd) != 0 {
        emit_cop2_inline(g, code, n, r);
    } else {
        let mut hs: hp_save = hp_save {
            n: 0,
            k: [0; 8],
            tag: [0; 8],
        };
        busy_store(g);
        hp_save(g, &raw mut hs);
        call_pre(
            g,
            if k < 2i32 {
                rv32_call::RV32_CALL_MFC2.0 as i32
            } else {
                rv32_call::RV32_CALL_MTC2.0 as i32
            },
        );
        emit(
            g,
            i_type(
                rd,
                Register::X0.0 as i32,
                0u32,
                Register::C2.0 as i32,
                0x13u32,
            ),
        );
        call_count(
            g,
            if k < 2i32 {
                rv32_call::RV32_CALL_MFC2.0 as i32
            } else {
                rv32_call::RV32_CALL_MTC2.0 as i32
            },
            n,
        );
        call_to(
            g,
            if k < 2i32 {
                rv32_call::RV32_CALL_MFC2.0 as i32
            } else {
                rv32_call::RV32_CALL_MTC2.0 as i32
            },
            (*(*g).env).cop2[k as usize],
        );
        hp_restore(g, &raw mut hs);
    }
    (*g).gte = GuestState::GS_IDLE.0 as i32 as u8;
}
unsafe fn gte_writes_flag(mut code: u32) -> i32 {
    static ops: [u32; 2] = [
        (1u32) << 0x1i32
            | (1u32) << 0x6i32
            | (1u32) << 0xci32
            | (1u32) << 0x10i32
            | (1u32) << 0x11i32
            | (1u32) << 0x12i32
            | (1u32) << 0x13i32
            | (1u32) << 0x14i32
            | (1u32) << 0x16i32
            | (1u32) << 0x1bi32
            | (1u32) << 0x1ci32
            | (1u32) << 0x1ei32,
        (1u32) << 0i32
            | (1u32) << 8i32
            | (1u32) << 9i32
            | (1u32) << 10i32
            | (1u32) << 13i32
            | (1u32) << 14i32
            | (1u32) << 16i32
            | (1u32) << 29i32
            | (1u32) << 30i32
            | (1u32) << 31i32,
    ];
    (code >> 25i32 == 0x25u32
        && ops[((code & 0x3fu32) >> 5i32) as usize] >> (code & 31u32) & 1u32 != 0) as i32
}
unsafe fn flag_dead_until(mut src: *const u32, mut i: u32, mut count: u32) -> u32 {
    let mut j: u32 = i.wrapping_add(1u32);
    while j < count {
        let mut c: u32 = *src.offset(j as isize);
        let mut op: u32 = c >> 26i32;
        let mut rd: u32 = c >> 11i32 & 31u32;
        if gte_writes_flag(c) != 0 {
            return j;
        }
        's_4: {
            if op == 0u32 {
                match c & 0x3fu32 {
                    0 | 0x2 | 0x3 | 0x4 | 0x6 | 0x7 | 0x10 | 0x11 | 0x12 | 0x13 | 0x18 | 0x19
                    | 0x1a | 0x1b | 0x21 | 0x23 | 0x24 | 0x25 | 0x26 | 0x27 | 0x2a | 0x2b => {}
                    _ => return 0u32,
                }
            } else if !(0x9u32..=0xfu32).contains(&op) {
                if op == 0x12u32 && c >> 25i32 & 1u32 == 0 {
                    let mut k: i32 = cop2_index(c);
                    if k >= 0i32
                        && cop2_inline(k, rd as i32) != 0
                        && !((k == 1i32 || k == 3i32) && rd == 31u32)
                    {
                        break 's_4;
                    }
                }
                return 0u32;
            }
        }
        j = j.wrapping_add(1);
    }
    0u32
}
unsafe fn emit_gte(mut g: *mut Generator, mut code: u32, mut n: u32, mut h_nf: u32) {
    let mut lat: u32 = (if (*(*g).env).stalls as i32 != 0 {
        *(*(*g).env).gte_cycles.offset((code & 0x3fu32) as isize) as i32
    } else {
        0i32
    }) as u32;
    let mut nclip: i32 = ((*(*g).env).gte_nclip as i32 != 0
        && (*(*g).env).nclip != 0
        && code & 0x3fu32 == 0x6u32) as i32;
    let mut rtps: i32 = (nclip == 0
        && h_nf == 0
        && (*(*g).env).rtps != 0
        && code & 0x3fu32 == 0x1u32
        && code >> 19i32 & 1u32 != 0
        && code >> 10i32 & 1u32 == 0) as i32;
    let mut mx: u32 = code >> 17i32 & 3u32;
    let mut mv_v: u32 = code >> 15i32 & 3u32;
    let mut cv: u32 = code >> 13i32 & 3u32;
    let mut mvmva: i32 =
        ((*(*g).env).mvmva[0usize] != 0 && code & 0x3fu32 == 0x12u32 && mx != 3u32 && cv != 2u32)
            as i32;
    let mut rtpt: i32 = (nclip == 0
        && (*(*g).env).rtpt[0usize] != 0
        && code & 0x3fu32 == 0x30u32
        && code >> 19i32 & 1u32 != 0) as i32;
    let mut dpcs: i32 = ((*(*g).env).dpcs[(code >> 10i32 & 1u32) as usize] != 0
        && code & 0x3fu32 == 0x10u32
        && code >> 19i32 & 1u32 != 0) as i32;
    let mut dcpl: i32 = ((*(*g).env).dcpl[(code >> 10i32 & 1u32) as usize] != 0
        && code & 0x3fu32 == 0x29u32
        && code >> 19i32 & 1u32 != 0) as i32;
    let mut gpf: i32 = ((*(*g).env).gpf[(code >> 10i32 & 1u32) as usize] != 0
        && code & 0x3fu32 == 0x3du32
        && code >> 19i32 & 1u32 != 0) as i32;
    let mut hs: hp_save = hp_save {
        n: 0,
        k: [0; 8],
        tag: [0; 8],
    };
    cache_begin(g);
    if nclip == 0 && rtps == 0 && mvmva == 0 && rtpt == 0 && dpcs == 0 && dcpl == 0 && gpf == 0 {
        li(g, Register::A1.0 as i32, code);
        li(
            g,
            Register::A3.0 as i32,
            if h_nf != 0 {
                h_nf
            } else {
                (*(*g).env).gte_handler.unwrap_or(no_handler)(code)
            },
        );
    }
    if (*(*g).env).stalls != 0 {
        let mut skip: *mut u8 = core::ptr::null_mut();
        let mut done: *mut u8 = core::ptr::null_mut();
        if gte_may_stall(g, 1i32) != 0 && stall_phase_ok(g) != 0 {
            stall_phase(
                g,
                n,
                lat,
                Some(stall_command as unsafe fn(*mut Generator, u32, u32) -> ()),
            );
        } else if gte_may_stall(g, 1i32) != 0 {
            skip = thr_skip(g, 4i32 + sp_push, n);
            busy_store(g);
            li(g, Register::A2.0 as i32, lat);
            call_count(g, rv32_call::RV32_CALL_STALL_CMD.0 as i32, n);
            call_to(
                g,
                rv32_call::RV32_CALL_STALL_CMD.0 as i32,
                (*(*g).env).stall_cmd,
            );
            done = (*g).p;
            emit(g, j_type(0i32, Register::X0.0 as i32));
            patch(skip, (*g).p);
        }
        (*g).bz = 0u8;
        if (*g).step as i32 != 0 || (*g).at.bd as i32 != 0 {
            cycle_now(g, n);
            emit(
                g,
                i_type(
                    lat as i32,
                    Register::T0.0 as i32,
                    0u32,
                    Register::T0.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                g,
                s_type(
                    792usize as i32 + 64i32 + sp_push,
                    Register::T0.0 as i32,
                    Register::S0.0 as i32,
                    2u32,
                ),
            );
        } else {
            (*g).bz = 1u8;
            (*g).bz_n = n;
            (*g).bz_lat = lat as u8;
            (*g).bz_pc = (*g).at.pc;
            (*g).bz_slow = 0u8;
        }
        if !done.is_null() {
            patch(done, (*g).p);
        }
        thr_set(g, 4i32 + sp_push, n, lat);
    }
    hs.n = 0u32;
    if nclip == 0 && rtps == 0 && mvmva == 0 && dpcs == 0 && dcpl == 0 && gpf == 0 {
        hp_save(g, &raw mut hs);
    }
    if dpcs != 0 {
        li(
            g,
            Register::RA.0 as i32,
            (*(*g).env).dpcs[(code >> 10i32 & 1u32) as usize] as u32,
        );
        emit(
            g,
            i_type(
                0i32,
                Register::RA.0 as i32,
                0u32,
                Register::RA.0 as i32,
                0x67u32,
            ),
        );
        call_done(g, rv32_call::RV32_CALL_DPCS.0 as i32);
    } else if dcpl != 0 {
        li(
            g,
            Register::RA.0 as i32,
            (*(*g).env).dcpl[(code >> 10i32 & 1u32) as usize] as u32,
        );
        emit(
            g,
            i_type(
                0i32,
                Register::RA.0 as i32,
                0u32,
                Register::RA.0 as i32,
                0x67u32,
            ),
        );
        call_done(g, rv32_call::RV32_CALL_DCPL.0 as i32);
    } else if gpf != 0 {
        li(
            g,
            Register::RA.0 as i32,
            (*(*g).env).gpf[(code >> 10i32 & 1u32) as usize] as u32,
        );
        emit(
            g,
            i_type(
                0i32,
                Register::RA.0 as i32,
                0u32,
                Register::RA.0 as i32,
                0x67u32,
            ),
        );
        call_done(g, rv32_call::RV32_CALL_GPF.0 as i32);
    } else if nclip != 0 {
        call_to(g, rv32_call::RV32_CALL_NCLIP.0 as i32, (*(*g).env).nclip);
    } else if rtpt != 0 {
        call_to(
            g,
            rv32_call::RV32_CALL_RTPT.0 as i32,
            (*(*g).env).rtpt[(code >> 10i32 & 1u32) as usize],
        );
    } else if mvmva != 0 {
        emit(
            g,
            i_type(
                (offset_of!(PsxRegisters, cp2.c) + 4 * ((8u32).wrapping_mul(mx) as usize)) as i32
                    + 64i32
                    + sp_push,
                Register::S0.0 as i32,
                0u32,
                Register::A2.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            i_type(
                if mv_v == 3u32 {
                    300i32 + 64i32 + sp_push
                } else {
                    (offset_of!(PsxRegisters, cp2.d) + 4 * ((2u32).wrapping_mul(mv_v) as usize))
                        as i32
                        + 64i32
                        + sp_push
                },
                Register::S0.0 as i32,
                0u32,
                Register::A3.0 as i32,
                0x13u32,
            ),
        );
        if cv != 3u32 {
            emit(
                g,
                i_type(
                    (offset_of!(PsxRegisters, cp2.c)
                        + 4 * ((8u32).wrapping_mul(cv).wrapping_add(5u32) as usize))
                        as i32
                        + 64i32
                        + sp_push,
                    Register::S0.0 as i32,
                    0u32,
                    Register::A0.0 as i32,
                    0x13u32,
                ),
            );
        }
        emit(
            g,
            i_type(
                ((1u32)
                    << if mx != 0 {
                        (6u32).wrapping_add((2u32).wrapping_mul(mx))
                    } else {
                        0u32
                    }
                    | if cv == 3u32 {
                        0u32
                    } else {
                        (1u32)
                            << if cv != 0 {
                                (6u32).wrapping_add((2u32).wrapping_mul(cv))
                            } else {
                                0u32
                            }
                            << 1i32
                    }) as i32,
                Register::X0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
        call_to(
            g,
            rv32_call::RV32_CALL_MVMVA.0 as i32,
            (*(*g).env).mvmva[((code >> 19i32 & 1u32) << 3i32
                | (code >> 10i32 & 1u32) << 2i32
                | (((cv == 3u32) as i32) << 1i32) as u32
                | (mv_v == 3u32) as i32 as u32) as usize],
        );
    } else if rtps != 0 {
        call_to(g, rv32_call::RV32_CALL_RTPS.0 as i32, (*(*g).env).rtps);
    } else {
        flush_main(g);
        emit(
            g,
            i_type(
                264usize as i32 + 64i32 + sp_push,
                Register::S0.0 as i32,
                0u32,
                Register::A0.0 as i32,
                0x13u32,
            ),
        );
        c_call(g, Register::A3.0 as i32);
        call_done(g, rv32_call::RV32_CALL_GTE_H.0 as i32);
    }
    hp_restore(g, &raw mut hs);
    if (*(*g).env).stalls != 0 {
        (*g).gte = GuestState::GS_CMD.0 as i32 as u8;
        (*g).gte_lat = lat as u8;
        (*g).gte_pc = (*g).at.pc;
    }
}
unsafe fn muldiv_index(mut code: u32) -> i32 {
    if code >> 26i32 != 0 {
        return -1i32;
    }
    match code & 0x3fu32 {
        0x10 => return 0i32,
        0x12 => return 1i32,
        0x18 | 0x19 | 0x1a | 0x1b => {
            return (2u32).wrapping_add(code & 3u32) as i32;
        }
        _ => {}
    }
    -1i32
}
unsafe fn is_mthilo(mut code: u32) -> i32 {
    (code >> 26i32 == 0 && (code & 0x3fu32 == 0x11u32 || code & 0x3fu32 == 0x13u32)) as i32
}
unsafe fn emit_mthilo(mut g: *mut Generator, mut code: u32) {
    let mut a: i32 = 0;
    cache_begin(g);
    a = get(g, (code >> 21i32 & 31u32) as i32, Register::T0.0 as i32);
    emit(
        g,
        s_type(
            0usize as i32
                + 64i32
                + sp_push
                + 4i32
                    * if code & 0x3fu32 == 0x11u32 {
                        33i32
                    } else {
                        32i32
                    },
            a,
            Register::S0.0 as i32,
            2u32,
        ),
    );
}
unsafe fn md_tick_add(mut g: *const Generator) -> i32 {
    ((*(*g).env).tick as i32 != 0 && (*g).build == 0) as i32
}
unsafe fn emit_muldiv(mut g: *mut Generator, mut code: u32, mut n: u32) {
    let mut k: i32 = muldiv_index(code);
    let mut a: i32 = 0;
    let mut b: i32 = 0;
    let mut br: [*mut u8; 2] = [core::ptr::null_mut(); 2];
    cache_begin(g);
    if k < 2i32 {
        let mut sl: *mut slow = core::ptr::null_mut::<slow>();
        let mut skip: *mut u8 = core::ptr::null_mut();
        let mut known: i32 = ((*g).md as i32 != GuestState::GS_UNKNOWN.0 as i32) as i32;
        '_value: {
            if (*(*g).env).stalls as i32 != 0 && md_may_stall(g) != 0 {
                skip = thr_skip(g, 8i32 + sp_push, n);
                if md_tick_add(g) != 0 {
                    let mut st: rv32_site = rv32_site {
                        pc: 0,
                        pending: 0,
                        phase: 0,
                        bd: 0,
                        fixed: 0,
                        dload: 0,
                        dword: 0,
                        ddyn: 0,
                        cached: [0; 8],
                        dirty: 0,
                        busy: 0,
                        busy_lat: 0,
                        busy_chk: 0,
                        busy_n: 0,
                    };
                    let mut none: *mut u8 = core::ptr::null_mut();
                    site_here(
                        g,
                        &raw mut st,
                        n.wrapping_sub(1u32),
                        CallPhase::RV32_PH_DURING.0 as i32,
                    );
                    cycle_now(g, n);
                    emit(
                        g,
                        i_type(
                            796usize as i32 + 64i32 + sp_push,
                            Register::S0.0 as i32,
                            2u32,
                            Register::T1.0 as i32,
                            0x3u32,
                        ),
                    );
                    emit(
                        g,
                        r_type(
                            0x20u32,
                            Register::T0.0 as i32,
                            Register::T1.0 as i32,
                            0u32,
                            Register::T1.0 as i32,
                            0x33u32,
                        ),
                    );
                    emit(
                        g,
                        i_type(
                            -1i32,
                            Register::T1.0 as i32,
                            0u32,
                            Register::T2.0 as i32,
                            0x13u32,
                        ),
                    );
                    emit(
                        g,
                        i_type(
                            37i32,
                            Register::T2.0 as i32,
                            3u32,
                            Register::T2.0 as i32,
                            0x13u32,
                        ),
                    );
                    none = (*g).p;
                    emit(
                        g,
                        b_type(0i32, Register::X0.0 as i32, Register::T2.0 as i32, 0u32),
                    );
                    if st.busy != 0 {
                        emit(
                            g,
                            i_type(
                                0i32,
                                Register::T1.0 as i32,
                                0u32,
                                Register::RA.0 as i32,
                                0x13u32,
                            ),
                        );
                        busy_store_site(g, &raw mut st, 0i32);
                        emit(
                            g,
                            i_type(
                                0i32,
                                Register::RA.0 as i32,
                                0u32,
                                Register::T1.0 as i32,
                                0x13u32,
                            ),
                        );
                    }
                    if 16i32 - (*(*g).env).tick_q as i32 != 0 {
                        emit(
                            g,
                            i_type(
                                16i32 - (*(*g).env).tick_q as i32,
                                Register::T1.0 as i32,
                                1u32,
                                Register::T1.0 as i32,
                                0x13u32,
                            ),
                        );
                    }
                    emit(
                        g,
                        r_type(
                            0u32,
                            Register::T1.0 as i32,
                            Register::S3.0 as i32,
                            0u32,
                            Register::S3.0 as i32,
                            0x33u32,
                        ),
                    );
                    patch(none, (*g).p);
                    if known != 0 {
                        emit(
                            g,
                            s_type(
                                8i32 + sp_push,
                                Register::X0.0 as i32,
                                Register::SP.0 as i32,
                                2u32,
                            ),
                        );
                    }
                    patch(skip, (*g).p);
                    break '_value;
                } else {
                    sl = slow_add(
                        g,
                        rv32_call::RV32_CALL_STALL_ADD.0 as i32,
                        (*(*g).env).stall_add,
                        n,
                    );
                    cycle_now(g, n);
                    emit(
                        g,
                        i_type(
                            796usize as i32 + 64i32 + sp_push,
                            Register::S0.0 as i32,
                            2u32,
                            Register::T1.0 as i32,
                            0x3u32,
                        ),
                    );
                    emit(
                        g,
                        r_type(
                            0x20u32,
                            Register::T0.0 as i32,
                            Register::T1.0 as i32,
                            0u32,
                            Register::T1.0 as i32,
                            0x33u32,
                        ),
                    );
                    emit(
                        g,
                        i_type(
                            -1i32,
                            Register::T1.0 as i32,
                            0u32,
                            Register::T2.0 as i32,
                            0x13u32,
                        ),
                    );
                    emit(
                        g,
                        i_type(
                            37i32,
                            Register::T2.0 as i32,
                            3u32,
                            Register::T2.0 as i32,
                            0x13u32,
                        ),
                    );
                    if tail_far != 0 {
                        emit(
                            g,
                            b_type(8i32, Register::X0.0 as i32, Register::T2.0 as i32, 0u32),
                        );
                        (*sl).site[0usize] = (*g).p;
                        emit(g, j_type(0i32, Register::X0.0 as i32));
                    } else {
                        (*sl).site[0usize] = (*g).p;
                        rel.far = 1u8;
                        emit(
                            g,
                            b_type(0i32, Register::X0.0 as i32, Register::T2.0 as i32, 1u32),
                        );
                        rel.far = 0u8;
                    }
                    site_regs(g, &raw mut (*sl).st);
                    (*sl).regs = 1i32;
                    if known != 0 {
                        emit(
                            g,
                            s_type(
                                8i32 + sp_push,
                                Register::X0.0 as i32,
                                Register::SP.0 as i32,
                                2u32,
                            ),
                        );
                    }
                    patch(skip, (*g).p);
                }
            }
            if !sl.is_null() {
                (*sl).cont = (*g).p;
            }
        }
        emit(
            g,
            i_type(
                64i32 + sp_push + 4i32 * if k != 0 { 32i32 } else { 33i32 },
                Register::S0.0 as i32,
                2u32,
                Register::A0.0 as i32,
                0x3u32,
            ),
        );
        if known != 0 {
            (*g).md = GuestState::GS_IDLE.0 as i32 as u8;
        }
        return;
    }
    a = get(g, (code >> 21i32 & 31u32) as i32, Register::T0.0 as i32);
    b = get(g, (code >> 16i32 & 31u32) as i32, Register::T1.0 as i32);
    match k {
        2 | 3 => {
            emit(
                g,
                r_type(0x1u32, b, a, 0u32, Register::T0.0 as i32, 0x33u32),
            );
            emit(
                g,
                s_type(
                    64i32 + sp_push + 4i32 * 32i32,
                    Register::T0.0 as i32,
                    Register::S0.0 as i32,
                    2u32,
                ),
            );
            emit(
                g,
                if k == 2i32 {
                    r_type(0x1u32, b, a, 1u32, Register::T0.0 as i32, 0x33u32)
                } else {
                    r_type(0x1u32, b, a, 3u32, Register::T0.0 as i32, 0x33u32)
                },
            );
            emit(
                g,
                s_type(
                    64i32 + sp_push + 4i32 * 33i32,
                    Register::T0.0 as i32,
                    Register::S0.0 as i32,
                    2u32,
                ),
            );
            if (*(*g).env).stalls == 0 {
                return;
            }
            if k == 2i32 {
                emit(
                    g,
                    i_type(0x400i32 | 21i32, a, 5u32, Register::A1.0 as i32, 0x13u32),
                );
                emit(
                    g,
                    r_type(
                        0u32,
                        Register::A1.0 as i32,
                        a,
                        4u32,
                        Register::A1.0 as i32,
                        0x33u32,
                    ),
                );
                emit(
                    g,
                    i_type(
                        1i32,
                        Register::A1.0 as i32,
                        6u32,
                        Register::A1.0 as i32,
                        0x13u32,
                    ),
                );
            } else {
                emit(g, i_type(1i32, a, 6u32, Register::A1.0 as i32, 0x13u32));
            }
            emit(
                g,
                i_type(
                    0x600i32,
                    Register::A1.0 as i32,
                    1u32,
                    Register::A1.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                g,
                i_type(
                    11i32,
                    Register::A1.0 as i32,
                    3u32,
                    Register::A2.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                g,
                i_type(
                    22i32,
                    Register::A1.0 as i32,
                    3u32,
                    Register::A1.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                g,
                r_type(
                    0u32,
                    Register::A2.0 as i32,
                    Register::A1.0 as i32,
                    0u32,
                    Register::A1.0 as i32,
                    0x33u32,
                ),
            );
        }
        4 => {
            emit(
                g,
                r_type(0x1u32, b, a, 4u32, Register::T0.0 as i32, 0x33u32),
            );
            emit(
                g,
                r_type(0x1u32, b, a, 6u32, Register::T1.0 as i32, 0x33u32),
            );
            br[0usize] = (*g).p;
            emit(g, b_type(0i32, Register::X0.0 as i32, b, 1u32));
            br[1usize] = (*g).p;
            emit(g, b_type(0i32, Register::X0.0 as i32, a, 5u32));
            emit(
                g,
                i_type(
                    1i32,
                    Register::X0.0 as i32,
                    0u32,
                    Register::T0.0 as i32,
                    0x13u32,
                ),
            );
            patch(br[0usize], (*g).p);
            patch(br[1usize], (*g).p);
            emit(
                g,
                s_type(
                    64i32 + sp_push + 4i32 * 32i32,
                    Register::T0.0 as i32,
                    Register::S0.0 as i32,
                    2u32,
                ),
            );
            emit(
                g,
                s_type(
                    64i32 + sp_push + 4i32 * 33i32,
                    Register::T1.0 as i32,
                    Register::S0.0 as i32,
                    2u32,
                ),
            );
        }
        5 => {
            emit(
                g,
                r_type(0x1u32, b, a, 5u32, Register::T0.0 as i32, 0x33u32),
            );
            emit(
                g,
                r_type(0x1u32, b, a, 7u32, Register::T1.0 as i32, 0x33u32),
            );
            emit(
                g,
                s_type(
                    64i32 + sp_push + 4i32 * 32i32,
                    Register::T0.0 as i32,
                    Register::S0.0 as i32,
                    2u32,
                ),
            );
            emit(
                g,
                s_type(
                    64i32 + sp_push + 4i32 * 33i32,
                    Register::T1.0 as i32,
                    Register::S0.0 as i32,
                    2u32,
                ),
            );
        }
        _ => {}
    }
    if (*(*g).env).stalls == 0 {
        return;
    }
    cycle_now(g, n);
    if k < 4i32 {
        emit(
            g,
            r_type(
                0x10u32,
                Register::T0.0 as i32,
                Register::A1.0 as i32,
                4u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                7i32,
                Register::T0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
    } else {
        emit(
            g,
            i_type(
                37i32,
                Register::T0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
    }
    emit(
        g,
        s_type(
            796usize as i32 + 64i32 + sp_push,
            Register::T0.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    (*g).md = GuestState::GS_CMD.0 as i32 as u8;
    (*g).md_lat = (if k < 4i32 { 15i32 } else { 37i32 }) as u8;
    (*g).md_pc = (*g).at.pc;
    thr_set(g, 8i32 + sp_push, n, (*g).md_lat as u32);
}
unsafe fn slow_branch(
    mut g: *mut Generator,
    mut sl: *mut slow,
    mut site: *mut i32,
    mut w: u32,
) {
    if tail_far != 0 {
        emit(g, w ^ (1u32) << 12i32 | b_type(8i32, 0i32, 0i32, 0u32));
        let previous49 = *site;
        *site += 1;
        (*sl).site[previous49 as usize] = (*g).p;
        emit(g, j_type(0i32, Register::X0.0 as i32));
    } else {
        let previous50 = *site;
        *site += 1;
        (*sl).site[previous50 as usize] = (*g).p;
        rel.far = 1u8;
        emit(g, w);
        rel.far = 0u8;
    };
}
unsafe fn store_at(
    mut g: *mut Generator,
    mut k: i32,
    mut v: i32,
    mut base: i32,
    mut off: i32,
) {
    match k {
        0 => {
            emit(g, s_type(off, v, base, 0u32));
        }
        1 => {
            emit(g, s_type(off, v, base, 1u32));
        }
        2 => {
            emit(g, s_type(off, v, base, 2u32));
        }
        _ => {}
    };
}
unsafe fn partial_merge(mut g: *mut Generator, mut swr: i32, mut v: i32, mut off: i32) {
    emit(
        g,
        i_type(
            3i32,
            Register::A1.0 as i32,
            7u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    if swr == 0 {
        emit(
            g,
            i_type(
                3i32,
                Register::T1.0 as i32,
                4u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
    }
    emit(
        g,
        i_type(
            3i32,
            Register::T1.0 as i32,
            1u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            off,
            Register::T0.0 as i32,
            2u32,
            Register::A0.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            -1i32,
            Register::X0.0 as i32,
            0u32,
            Register::T2.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        if swr != 0 {
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::T2.0 as i32,
                1u32,
                Register::T2.0 as i32,
                0x33u32,
            )
        } else {
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::T2.0 as i32,
                5u32,
                Register::T2.0 as i32,
                0x33u32,
            )
        },
    );
    emit(
        g,
        r_type(
            0x20u32,
            Register::T2.0 as i32,
            Register::A0.0 as i32,
            7u32,
            Register::A0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        if swr != 0 {
            r_type(
                0u32,
                Register::T1.0 as i32,
                v,
                1u32,
                Register::T2.0 as i32,
                0x33u32,
            )
        } else {
            r_type(
                0u32,
                Register::T1.0 as i32,
                v,
                5u32,
                Register::T2.0 as i32,
                0x33u32,
            )
        },
    );
    emit(
        g,
        r_type(
            0u32,
            Register::T2.0 as i32,
            Register::A0.0 as i32,
            6u32,
            Register::A0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        s_type(off, Register::A0.0 as i32, Register::T0.0 as i32, 2u32),
    );
}
unsafe fn emit_store(
    mut g: *mut Generator,
    mut code: u32,
    mut n: u32,
    mut slot: i32,
    mut next: u32,
) {
    let mut k: i32 = store_index(code);
    let mut size: i32 = (1i32) << k;
    let mut site: i32 = 3i32;
    let mut v: i32 = 0;
    let mut img: i32 = 0;
    let mut tags: u32 = (*(*g).env).page_code as u32;
    let mut a: u32 = 0u32;
    let mut phys: u32 = 0;
    let mut host: u32 = 0;
    let mut sl: *mut slow = core::ptr::null_mut::<slow>();
    let mut known: i32 = const_addr(g, &raw mut a);
    let mut lo: i32 = 0;
    if slot == 0 && (*g).t1 as i32 != 0 && t1_store(g, code, n, next) != 0 {
        return;
    }
    cache_begin(g);
    phys = a & 0x1fffffffu32;
    if known != 0
        && (a >> 29i32 == 0u32 || a >> 29i32 == 4u32 || a >> 29i32 == 5u32)
        && phys >> 10i32 == (0x1f800000i32 >> 10i32) as u32
    {
        host = ((*(*g).env).hw as u32).wrapping_add(phys & (0x400i32 - size) as u32);
        lo = (host << 20i32) as i32 >> 20i32;
        v = get(g, (code >> 16i32 & 31u32) as i32, Register::A2.0 as i32);
        emit(
            g,
            host.wrapping_sub(lo as u32) & 0xfffff000u32
                | ((Register::T0.0 as i32) << 7i32) as u32
                | 0x37u32,
        );
        store_at(g, k, v, Register::T0.0 as i32, lo);
        if slot != 0 {
            emit(
                g,
                i_type(
                    0i32,
                    Register::X0.0 as i32,
                    0u32,
                    Register::A0.0 as i32,
                    0x13u32,
                ),
            );
        }
        return;
    }
    sl = slow_add(
        g,
        rv32_call::RV32_CALL_STORE.0 as i32,
        (*(*g).env).store[k as usize],
        n,
    );
    (*sl).spad = (*(*g).env).spad_store[k as usize];
    if slot == 0 {
        (*sl).exit = 1i32;
        (*sl).next = next;
    }
    if known != 0
        && (phys >> 16i32 == 0x1f80u32
            || a & (size - 1i32) as u32 == 0 && {
                host = const_host(g, a);
                host != 0
            })
    {
        v = get(g, (code >> 16i32 & 31u32) as i32, Register::A2.0 as i32);
        site_regs(g, &raw mut (*sl).st);
        (*sl).regs = 1i32;
        (*sl).value = v as u8;
        (*sl).addr_known = 1u8;
        (*sl).addr = a;
        (*sl).spad = 0usize;
        if phys >> 16i32 == 0x1f80u32 {
            let previous52 = site;
            site += 1;
            (*sl).site[previous52 as usize] = (*g).p;
            emit(g, j_type(0i32, Register::X0.0 as i32));
            (*sl).cont = (*g).p;
            return;
        }
        tags = tags.wrapping_add((phys & 0x1fffffu32) >> 12i32);
        lo = (tags << 20i32) as i32 >> 20i32;
        emit(
            g,
            tags.wrapping_sub(lo as u32) & 0xfffff000u32
                | ((Register::T0.0 as i32) << 7i32) as u32
                | 0x37u32,
        );
        emit(
            g,
            i_type(
                lo,
                Register::T0.0 as i32,
                4u32,
                Register::T0.0 as i32,
                0x3u32,
            ),
        );
        slow_branch(
            g,
            sl,
            &raw mut site,
            b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
        );
        lo = (host << 20i32) as i32 >> 20i32;
        emit(
            g,
            host.wrapping_sub(lo as u32) & 0xfffff000u32
                | ((Register::T0.0 as i32) << 7i32) as u32
                | 0x37u32,
        );
        store_at(g, k, v, Register::T0.0 as i32, lo);
        if slot != 0 {
            emit(
                g,
                i_type(
                    0i32,
                    Register::X0.0 as i32,
                    0u32,
                    Register::A0.0 as i32,
                    0x13u32,
                ),
            );
        }
        (*sl).cont = (*g).p;
        return;
    }
    mem_addr(g, code);
    v = get(g, (code >> 16i32 & 31u32) as i32, Register::A2.0 as i32);
    site_regs(g, &raw mut (*sl).st);
    (*sl).regs = 1i32;
    (*sl).value = v as u8;
    if tail_far == 0 && spad_hint(g, code) != 0 {
        let mut hw_lo: i32 = (((*(*g).env).hw as u32) << 20i32) as i32 >> 20i32;
        emit(
            g,
            i_type(
                10i32,
                Register::A1.0 as i32,
                5u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
        (*sl).lut = (*g).p;
        (*sl).lut_k = k as u8;
        emit(
            g,
            b_type(0i32, Register::P1.0 as i32, Register::T0.0 as i32, 1u32),
        );
        emit(
            g,
            i_type(
                0x400i32 - size,
                Register::A1.0 as i32,
                7u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            ((*(*g).env).hw as u32).wrapping_sub(hw_lo as u32) & 0xfffff000u32
                | ((Register::T1.0 as i32) << 7i32) as u32
                | 0x37u32,
        );
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::T0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        store_at(g, k, v, Register::T0.0 as i32, hw_lo);
        if slot != 0 {
            emit(
                g,
                i_type(
                    0i32,
                    Register::X0.0 as i32,
                    0u32,
                    Register::A0.0 as i32,
                    0x13u32,
                ),
            );
        }
        (*sl).cont = (*g).p;
        return;
    }
    img = Register::A1.0 as i32;
    let mut d: u32 = 0;
    if img_hint(g, code, &raw mut d) != 0 {
        emit(
            g,
            d & 0xfffff000u32 | ((Register::T2.0 as i32) << 7i32) as u32 | 0x37u32,
        );
        emit(
            g,
            r_type(
                0x20u32,
                Register::T2.0 as i32,
                Register::A1.0 as i32,
                0u32,
                Register::T2.0 as i32,
                0x33u32,
            ),
        );
        img = Register::T2.0 as i32;
    }
    if tail_far != 0 {
        slow_branch(
            g,
            sl,
            &raw mut site,
            b_type(0i32, Register::RAM_LIMIT.0 as i32, img, 5u32),
        );
    } else {
        (*sl).lut = (*g).p;
        (*sl).lut_k = k as u8;
        emit(g, b_type(0i32, Register::RAM_LIMIT.0 as i32, img, 5u32));
    }
    if k != 0 && addr_low(g, code) < k as u32 {
        emit(
            g,
            i_type(
                size - 1i32,
                Register::A1.0 as i32,
                7u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
        slow_branch(
            g,
            sl,
            &raw mut site,
            b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 1u32),
        );
    }
    tags = tags.wrapping_sub(0x80000u32);
    lo = (tags << 20i32) as i32 >> 20i32;
    emit(g, i_type(12i32, img, 5u32, Register::T0.0 as i32, 0x13u32));
    emit(
        g,
        tags.wrapping_sub(lo as u32) & 0xfffff000u32
            | ((Register::T1.0 as i32) << 7i32) as u32
            | 0x37u32,
    );
    emit(
        g,
        r_type(
            0u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            lo,
            Register::T0.0 as i32,
            4u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    slow_branch(
        g,
        sl,
        &raw mut site,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
    );
    emit(
        g,
        r_type(
            0u32,
            img,
            Register::RAM_BASE.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    store_at(g, k, v, Register::T0.0 as i32, 0i32);
    if slot != 0 {
        emit(
            g,
            i_type(
                0i32,
                Register::X0.0 as i32,
                0u32,
                Register::A0.0 as i32,
                0x13u32,
            ),
        );
    }
    (*sl).cont = (*g).p;
}
unsafe fn emit_store_partial(
    mut g: *mut Generator,
    mut code: u32,
    mut n: u32,
    mut slot: i32,
    mut next: u32,
) {
    let mut swr: i32 = store_partial_index(code);
    let mut site: i32 = 3i32;
    let mut v: i32 = 0;
    let mut img: i32 = 0;
    let mut tags: u32 = ((*(*g).env).page_code as u32).wrapping_sub(0x80000u32);
    let mut sl: *mut slow = slow_add(
        g,
        rv32_call::RV32_CALL_PARTIAL.0 as i32,
        (*(*g).env).store_partial[swr as usize],
        n,
    );
    let mut lo: i32 = 0;
    cache_begin(g);
    mem_addr(g, code);
    if slot == 0 {
        (*sl).exit = 1i32;
        (*sl).next = next;
    }
    v = get(g, (code >> 16i32 & 31u32) as i32, Register::A2.0 as i32);
    site_regs(g, &raw mut (*sl).st);
    (*sl).regs = 1i32;
    (*sl).value = v as u8;
    img = Register::A1.0 as i32;
    let mut d: u32 = 0;
    if img_hint(g, code, &raw mut d) != 0 {
        emit(
            g,
            d & 0xfffff000u32 | ((Register::T2.0 as i32) << 7i32) as u32 | 0x37u32,
        );
        emit(
            g,
            r_type(
                0x20u32,
                Register::T2.0 as i32,
                Register::A1.0 as i32,
                0u32,
                Register::T2.0 as i32,
                0x33u32,
            ),
        );
        img = Register::T2.0 as i32;
    }
    if tail_far != 0 {
        slow_branch(
            g,
            sl,
            &raw mut site,
            b_type(0i32, Register::RAM_LIMIT.0 as i32, img, 5u32),
        );
    } else {
        (*sl).lut = (*g).p;
        (*sl).lut_k = swr as u8;
        emit(g, b_type(0i32, Register::RAM_LIMIT.0 as i32, img, 5u32));
    }
    lo = (tags << 20i32) as i32 >> 20i32;
    emit(g, i_type(12i32, img, 5u32, Register::T0.0 as i32, 0x13u32));
    emit(
        g,
        tags.wrapping_sub(lo as u32) & 0xfffff000u32
            | ((Register::T1.0 as i32) << 7i32) as u32
            | 0x37u32,
    );
    emit(
        g,
        r_type(
            0u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            lo,
            Register::T0.0 as i32,
            4u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    slow_branch(
        g,
        sl,
        &raw mut site,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
    );
    emit(
        g,
        r_type(
            0u32,
            img,
            Register::RAM_BASE.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            -4i32,
            Register::T0.0 as i32,
            7u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    partial_merge(g, swr, v, 0i32);
    if slot != 0 {
        emit(
            g,
            i_type(
                0i32,
                Register::X0.0 as i32,
                0u32,
                Register::A0.0 as i32,
                0x13u32,
            ),
        );
    }
    (*sl).cont = (*g).p;
}
unsafe fn emit_cop2_mem(
    mut g: *mut Generator,
    mut code: u32,
    mut n: u32,
    mut slot: i32,
    mut next: u32,
) {
    let mut k: i32 = cop2_mem_index(code);
    let mut call: i32 = if k != 0 {
        rv32_call::RV32_CALL_SWC2.0 as i32
    } else {
        rv32_call::RV32_CALL_LWC2.0 as i32
    };
    let mut rt: i32 = (code >> 16i32 & 31u32) as i32;
    let mut site: i32 = 0i32;
    let mut aligned: i32 = (addr_low(g, code) == 2u32) as i32;
    let mut ar: i32 = 0;
    let mut img: i32 = 0;
    let mut d: u32 = 0;
    let mut sl: *mut slow = core::ptr::null_mut::<slow>();
    let mut hw_lo: i32 = (((*(*g).env).hw as u32) << 20i32) as i32 >> 20i32;
    let mut tags: u32 = ((*(*g).env).page_code as u32).wrapping_sub(0x80000u32);
    let mut tags_lo: i32 = (tags << 20i32) as i32 >> 20i32;
    let mut spad: *mut u8 = core::ptr::null_mut();
    let mut done: *mut u8 = core::ptr::null_mut();
    if slot == 0 && (*g).t1 as i32 != 0 && t1_cop2_mem(g, code, n, next) != 0 {
        return;
    }
    sl = slow_add(g, call, (*(*g).env).cop2_mem[k as usize], n);
    cache_begin(g);
    ar = mem_base(g, sl, code);
    (*sl).value = rt as u8;
    site_regs(g, &raw mut (*sl).st);
    (*sl).regs = 1i32;
    if cop2_inline(if k != 0 { 0i32 } else { 2i32 }, rt) == 0 {
        let previous53 = site;
        site += 1;
        (*sl).site[previous53 as usize] = (*g).p;
        emit(g, j_type(0i32, Register::X0.0 as i32));
    } else {
        emit(g, i_type(10i32, ar, 5u32, Register::T0.0 as i32, 0x13u32));
        spad = (*g).p;
        emit(
            g,
            b_type(0i32, Register::P1.0 as i32, Register::T0.0 as i32, 0u32),
        );
        img = ar;
        if img_hint(g, code, &raw mut d) != 0 {
            emit(
                g,
                d & 0xfffff000u32 | ((Register::T2.0 as i32) << 7i32) as u32 | 0x37u32,
            );
            emit(
                g,
                r_type(
                    0x20u32,
                    Register::T2.0 as i32,
                    ar,
                    0u32,
                    Register::T2.0 as i32,
                    0x33u32,
                ),
            );
            img = Register::T2.0 as i32;
        }
        slow_branch(
            g,
            sl,
            &raw mut site,
            b_type(0i32, Register::RAM_LIMIT.0 as i32, img, 5u32),
        );
        if aligned == 0 {
            emit(g, i_type(3i32, ar, 7u32, Register::T1.0 as i32, 0x13u32));
            slow_branch(
                g,
                sl,
                &raw mut site,
                b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 1u32),
            );
        }
        if k != 0 {
            emit(g, i_type(12i32, img, 5u32, Register::T0.0 as i32, 0x13u32));
            emit(
                g,
                tags.wrapping_sub(tags_lo as u32) & 0xfffff000u32
                    | ((Register::T1.0 as i32) << 7i32) as u32
                    | 0x37u32,
            );
            emit(
                g,
                r_type(
                    0u32,
                    Register::T1.0 as i32,
                    Register::T0.0 as i32,
                    0u32,
                    Register::T0.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                i_type(
                    tags_lo,
                    Register::T0.0 as i32,
                    4u32,
                    Register::T0.0 as i32,
                    0x3u32,
                ),
            );
            slow_branch(
                g,
                sl,
                &raw mut site,
                b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
            );
        }
        emit(
            g,
            r_type(
                0u32,
                img,
                Register::RAM_BASE.0 as i32,
                0u32,
                Register::A0.0 as i32,
                0x33u32,
            ),
        );
        done = (*g).p;
        emit(g, j_type(0i32, Register::X0.0 as i32));
        patch(spad, (*g).p);
        if aligned == 0 {
            emit(g, i_type(3i32, ar, 7u32, Register::T1.0 as i32, 0x13u32));
            slow_branch(
                g,
                sl,
                &raw mut site,
                b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 1u32),
            );
        }
        emit(
            g,
            i_type(0x3ffi32, ar, 7u32, Register::T0.0 as i32, 0x13u32),
        );
        emit(
            g,
            ((*(*g).env).hw as u32).wrapping_sub(hw_lo as u32) & 0xfffff000u32
                | ((Register::T1.0 as i32) << 7i32) as u32
                | 0x37u32,
        );
        if hw_lo != 0 {
            emit(
                g,
                i_type(
                    hw_lo,
                    Register::T1.0 as i32,
                    0u32,
                    Register::T1.0 as i32,
                    0x13u32,
                ),
            );
        }
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::T0.0 as i32,
                0u32,
                Register::A0.0 as i32,
                0x33u32,
            ),
        );
        patch(done, (*g).p);
        if (*(*g).env).stalls as i32 != 0 && gte_may_stall(g, 0i32) != 0 {
            let mut skip: *mut u8 = thr_skip(g, 4i32 + sp_push, n);
            busy_store(g);
            call_count(g, rv32_call::RV32_CALL_STALL.0 as i32, n);
            call_to(g, rv32_call::RV32_CALL_STALL.0 as i32, (*(*g).env).stall);
            emit(
                g,
                s_type(
                    4i32 + sp_push,
                    Register::X0.0 as i32,
                    Register::SP.0 as i32,
                    2u32,
                ),
            );
            patch(skip, (*g).p);
        }
        (*g).bz = 0u8;
        if k == 0 {
            emit(
                g,
                i_type(
                    0i32,
                    Register::A0.0 as i32,
                    2u32,
                    Register::T0.0 as i32,
                    0x3u32,
                ),
            );
            cp2_write(g, rt, Register::T0.0 as i32);
        } else {
            cp2_read(g, rt, Register::T0.0 as i32);
            emit(
                g,
                s_type(0i32, Register::T0.0 as i32, Register::A0.0 as i32, 2u32),
            );
            if slot != 0 {
                emit(
                    g,
                    i_type(
                        0i32,
                        Register::X0.0 as i32,
                        0u32,
                        Register::A0.0 as i32,
                        0x13u32,
                    ),
                );
            }
        }
    }
    if rv32_contract[call as usize].result as i32 == CallResult::RV32_RES_EXIT.0 as i32 && slot == 0
    {
        (*sl).exit = 1i32;
        (*sl).next = next;
    }
    (*sl).cont = (*g).p;
    (*g).gte = GuestState::GS_IDLE.0 as i32 as u8;
}
#[inline(never)]
unsafe fn t1_cop2_mem(
    mut g: *mut Generator,
    mut code: u32,
    mut n: u32,
    mut next: u32,
) -> i32 {
    let mut i: u32 = 0;
    let mut k: i32 = cop2_mem_index(code);
    let mut rt: i32 = (code >> 16i32 & 31u32) as i32;
    let mut h: i32 = 0;
    let mut p: i32 = 0;
    let mut r: u32 = code >> 21i32 & 31u32;
    let mut d: i32 = code as i16 as i32;
    if t1_at(g, &raw mut i) == 0 {
        return 0i32;
    }
    cache_begin(g);
    if t1_role[i as usize] as i32 == 2i32 {
        h = cache_find(g, (31u32).wrapping_add(r) as i32);
        if h < 0i32 {
            return 0i32;
        }
        (*g).pinned |= (1u32) << h;
    } else if t1_guard(g, i, r, n, base_low(g), &raw mut h, &raw mut p) == 0 {
        return 0i32;
    }
    if (*(*g).env).stalls as i32 != 0 && gte_may_stall(g, 0i32) != 0 {
        let mut skip: *mut u8 = thr_skip(g, 4i32 + sp_push, n);
        busy_store(g);
        call_count(g, rv32_call::RV32_CALL_STALL.0 as i32, n);
        call_to(g, rv32_call::RV32_CALL_STALL.0 as i32, (*(*g).env).stall);
        emit(
            g,
            s_type(
                4i32 + sp_push,
                Register::X0.0 as i32,
                Register::SP.0 as i32,
                2u32,
            ),
        );
        patch(skip, (*g).p);
    }
    (*g).bz = 0u8;
    if k == 0 {
        emit(
            g,
            i_type(
                d,
                pool[h as usize] as i32,
                2u32,
                Register::T0.0 as i32,
                0x3u32,
            ),
        );
        cp2_write(g, rt, Register::T0.0 as i32);
    } else {
        cp2_read(g, rt, Register::T0.0 as i32);
        emit(
            g,
            s_type(d, Register::T0.0 as i32, pool[h as usize] as i32, 2u32),
        );
    }
    (*g).gte = GuestState::GS_IDLE.0 as i32 as u8;
    1i32
}
unsafe fn request(mut env: *const rv32rec_env, mut code: u32, mut k: kind) -> i32 {
    let mut target: u32 = 0;
    if k.0 != kind::K_END.0 {
        return (rv32rec_reason::RV32REC_X_EXEC.0 as i32) << 1i32;
    }
    match code >> 26i32 {
        0 => {
            match code & 0x3fu32 {
                0x8 => {
                    return (rv32rec_reason::RV32REC_X_JR.0 as i32) << 1i32;
                }
                0x9 => {
                    return (rv32rec_reason::RV32REC_X_JALR.0 as i32) << 1i32;
                }
                _ => {}
            }
            if (*env).precise == 0 && code & 0x3fu32 == 0xcu32 {
                return (rv32rec_reason::RV32REC_X_SYSCALL.0 as i32) << 1i32;
            }
        }
        0x10 => {
            return (rv32rec_reason::RV32REC_X_COP0.0 as i32) << 1i32;
        }
        0x3b => {
            if (*env).precise == 0 {
                return (rv32rec_reason::RV32REC_X_HLE.0 as i32) << 1i32;
            }
        }
        _ => {}
    }
    if branch_target(code, 0u32, &raw mut target) != 0 {
        return (rv32rec_reason::RV32REC_X_SLOT.0 as i32) << 1i32;
    }
    return (rv32rec_reason::RV32REC_X_END.0 as i32) << 1i32;
}
unsafe fn branch_always(mut code: u32) -> i32 {
    let mut rs: u32 = code >> 21i32 & 31u32;
    let mut rt: u32 = code >> 16i32 & 31u32;
    match code >> 26i32 {
        0x1 => return (rs == 0 && rt & 1u32 != 0) as i32,
        0x2 | 0x3 => return 1i32,
        0x4 => return (rs == rt) as i32,
        0x6 => return (rs == 0) as i32,
        _ => {}
    }
    0i32
}
unsafe fn block_index(mut b: *const block, mut target: u32) -> i32 {
    let mut i: u32 = target.wrapping_sub((*b).pc).wrapping_div(4u32);
    return if target & 3u32 == 0 && target >= (*b).pc && i < (*b).count {
        i as i32
    } else {
        -1i32
    };
}
#[unsafe(link_section = ".bss.psram")]
static mut lab_gte: [jstate; 128] = [jstate {
    kind: 0,
    lat: 0,
    pc: 0,
}; 128];
#[unsafe(link_section = ".bss.psram")]
static mut lab_md: [jstate; 128] = [jstate {
    kind: 0,
    lat: 0,
    pc: 0,
}; 128];
#[unsafe(link_section = ".bss.psram")]
static mut lab_has: [u8; 128] = [0; 128];
#[unsafe(link_section = ".bss.psram")]
static mut lab_back: [u8; 128] = [0; 128];
#[unsafe(link_section = ".bss.psram")]
static mut lab_unknown: [u8; 128] = [0; 128];
static mut lab_again: i32 = 0;
unsafe fn js_merge(mut a: *mut jstate, mut kind_0: u8, mut lat: u8, mut pc: u32) {
    if (*a).kind as i32 == GuestState::GS_UNKNOWN.0 as i32
        || kind_0 as i32 == GuestState::GS_UNKNOWN.0 as i32
    {
        (*a).kind = GuestState::GS_UNKNOWN.0 as i32 as u8;
        return;
    }
    if kind_0 as i32 == GuestState::GS_IDLE.0 as i32 {
        return;
    }
    if (*a).kind as i32 == GuestState::GS_IDLE.0 as i32 {
        (*a).kind = GuestState::GS_CMD.0 as i32 as u8;
        (*a).lat = lat;
        (*a).pc = pc;
        return;
    }
    if lat as i32 > (*a).lat as i32 {
        (*a).lat = lat;
    }
    if pc.wrapping_sub((*a).pc) as i32 > 0i32 {
        (*a).pc = pc;
    }
}
unsafe fn js_covered(
    mut kind_0: u8,
    mut lat: u8,
    mut pc: u32,
    mut a: *const jstate,
) -> i32 {
    if (*a).kind as i32 == GuestState::GS_UNKNOWN.0 as i32
        || kind_0 as i32 == GuestState::GS_IDLE.0 as i32
    {
        return 1i32;
    }
    if kind_0 as i32 == GuestState::GS_UNKNOWN.0 as i32
        || (*a).kind as i32 == GuestState::GS_IDLE.0 as i32
    {
        return 0i32;
    }
    (lat as i32 <= (*a).lat as i32 && pc.wrapping_sub((*a).pc) as i32 <= 0i32) as i32
}
unsafe fn slot_kind_op(
    mut env: *const rv32rec_env,
    mut code: u32,
    mut op: *const Op,
) -> i32 {
    if (*op).kind as i32 == rv32_kind::RV32_K_NATIVE.0 as i32 {
        return PlanFlags::SLOT_NATIVE.0 as i32;
    }
    if (*env).precise == 0 && (load_index(code) >= 0i32 || is_partial(code) != 0) {
        return PlanFlags::SLOT_LOAD.0 as i32;
    }
    if (*env).precise == 0
        && (store_index(code) >= 0i32
            || store_partial_index(code) >= 0i32
            || cop2_mem_index(code) == 1i32)
    {
        return PlanFlags::SLOT_STORE.0 as i32;
    }
    if (*env).precise == 0 && cop2_mem_index(code) == 0i32 {
        return PlanFlags::SLOT_LWC2.0 as i32;
    }
    if is_mthilo(code) != 0 || muldiv_index(code) >= 0i32 {
        return PlanFlags::SLOT_MULDIV.0 as i32;
    }
    if (*env).precise == 0 && (*env).cu2 as i32 != 0 && is_gte(code) != 0 {
        return PlanFlags::SLOT_GTE.0 as i32;
    }
    if (*env).precise == 0 && (*env).cu2 as i32 != 0 && cop2_index(code) >= 0i32 {
        return PlanFlags::SLOT_COP2.0 as i32;
    }
    PlanFlags::SLOT_NONE.0 as i32
}
unsafe fn slot_kind(mut env: *const rv32rec_env, mut code: u32) -> i32 {
    let mut op: Op = Op {
        reads: 0,
        writes: 0,
        legacy_uses: 0,
        effect: 0,
        kind: 0,
        width: 0,
    };
    rv32rec_decode(code, &raw mut op);
    slot_kind_op(env, code, &raw mut op)
}
unsafe fn slot_load_reg(mut kind_0: i32, mut slot: u32) -> u32 {
    if kind_0 == PlanFlags::SLOT_LOAD.0 as i32
        || kind_0 == PlanFlags::SLOT_COP2.0 as i32 && cop2_index(slot) < 2i32
    {
        return slot >> 16i32 & 31u32;
    }
    0u32
}
unsafe fn branch_cond(mut g: *mut Generator, mut code: u32, mut x: i32, mut y: i32) {
    match code >> 26i32 {
        0x1 => {
            emit(
                g,
                r_type(
                    0u32,
                    Register::X0.0 as i32,
                    x,
                    2u32,
                    Register::S2.0 as i32,
                    0x33u32,
                ),
            );
            if code >> 16i32 & 1u32 != 0 {
                emit(
                    g,
                    i_type(
                        1i32,
                        Register::S2.0 as i32,
                        4u32,
                        Register::S2.0 as i32,
                        0x13u32,
                    ),
                );
            }
        }
        0x4 => {
            emit(g, r_type(0u32, y, x, 4u32, Register::S2.0 as i32, 0x33u32));
            emit(
                g,
                i_type(
                    1i32,
                    Register::S2.0 as i32,
                    3u32,
                    Register::S2.0 as i32,
                    0x13u32,
                ),
            );
        }
        0x5 => {
            emit(g, r_type(0u32, y, x, 4u32, Register::S2.0 as i32, 0x33u32));
            emit(
                g,
                r_type(
                    0u32,
                    Register::S2.0 as i32,
                    Register::X0.0 as i32,
                    3u32,
                    Register::S2.0 as i32,
                    0x33u32,
                ),
            );
        }
        0x6 => {
            emit(
                g,
                r_type(
                    0u32,
                    x,
                    Register::X0.0 as i32,
                    2u32,
                    Register::S2.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                i_type(
                    1i32,
                    Register::S2.0 as i32,
                    4u32,
                    Register::S2.0 as i32,
                    0x13u32,
                ),
            );
        }
        0x7 => {
            emit(
                g,
                r_type(
                    0u32,
                    x,
                    Register::X0.0 as i32,
                    2u32,
                    Register::S2.0 as i32,
                    0x33u32,
                ),
            );
        }
        _ => {}
    };
}
unsafe fn trap_branch(mut g: *mut Generator, mut br: *const slot_branch) {
    let mut nt: *mut u8 = core::ptr::null_mut();
    if (*br).reg != 0 {
        emit(
            g,
            i_type(
                0i32,
                Register::S2.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            i_type(
                R3000Abdt::R3000A_BRANCH_TAKEN.0 as i32,
                Register::X0.0 as i32,
                0u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
    } else {
        branch_cond(g, (*br).code, (*br).x as i32, (*br).y as i32);
        emit(
            g,
            i_type(
                R3000Abdt::R3000A_BRANCH_NOT_TAKEN.0 as i32,
                Register::S2.0 as i32,
                0u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
        li(g, Register::T0.0 as i32, (*br).pc.wrapping_add(8u32));
        nt = (*g).p;
        emit(
            g,
            b_type(0i32, Register::X0.0 as i32, Register::S2.0 as i32, 0u32),
        );
        li(g, Register::T0.0 as i32, (*br).target);
        patch(nt, (*g).p);
    }
    emit(
        g,
        s_type(
            814usize as i32 + 64i32 + sp_push,
            Register::T1.0 as i32,
            Register::S0.0 as i32,
            0u32,
        ),
    );
    li(g, Register::T2.0 as i32, (*(*g).env).fault as u32);
    emit(
        g,
        s_type(
            0usize as i32,
            Register::T0.0 as i32,
            Register::T2.0 as i32,
            2u32,
        ),
    );
}
unsafe fn emit_slot(
    mut g: *mut Generator,
    mut pc: u32,
    mut slot: u32,
    mut kind_0: i32,
    mut pending: u32,
    mut br: *const slot_branch,
) -> u32 {
    let mut fault: rv32_site = rv32_site {
        pc: 0,
        pending: 0,
        phase: 0,
        bd: 0,
        fixed: 0,
        dload: 0,
        dword: 0,
        ddyn: 0,
        cached: [0; 8],
        dirty: 0,
        busy: 0,
        busy_lat: 0,
        busy_chk: 0,
        busy_n: 0,
    };
    (*g).at.pc = pc;
    (*g).at.bd = 1u8;
    match kind_0 {
        0 => {
            site_here(
                g,
                &raw mut fault,
                pending,
                CallPhase::RV32_PH_DURING.0 as i32,
            );
            emit_native(g, slot, &raw mut fault, br);
            return pending.wrapping_add(1u32);
        }
        1 => {
            if is_partial(slot) != 0 {
                emit_partial(g, slot, pending.wrapping_add(1u32));
            } else {
                emit_load(g, slot, pending.wrapping_add(1u32));
            }
            return pending.wrapping_add(1u32);
        }
        3 => {
            if is_mthilo(slot) != 0 {
                emit_mthilo(g, slot);
            } else {
                emit_muldiv(g, slot, pending.wrapping_add(1u32));
                if muldiv_index(slot) < 2i32 && slot >> 11i32 & 31u32 != 0 {
                    put(g, (slot >> 11i32 & 31u32) as i32, Register::A0.0 as i32);
                }
            }
            return pending.wrapping_add(1u32);
        }
        4 => {
            emit_gte(g, slot, pending.wrapping_add(1u32), 0u32);
            return pending.wrapping_add(1u32);
        }
        5 => {
            emit_cop2_mem(g, slot, pending.wrapping_add(1u32), 1i32, 0u32);
            return pending.wrapping_add(1u32);
        }
        6 => {
            emit_cop2(g, slot, pending.wrapping_add(1u32));
            return pending.wrapping_add(1u32);
        }
        _ => {}
    }
    if cop2_mem_index(slot) == 1i32 {
        emit_cop2_mem(g, slot, pending.wrapping_add(1u32), 1i32, 0u32);
    } else if store_partial_index(slot) >= 0i32 {
        emit_store_partial(g, slot, pending.wrapping_add(1u32), 1i32, 0u32);
    } else if (*g).t1 as i32 != 0 && t1_store(g, slot, pending.wrapping_add(1u32), 0u32) != 0 {
        t1_slot_store = 1i32;
    } else {
        emit_store(g, slot, pending.wrapping_add(1u32), 1i32, 0u32);
    }
    pending.wrapping_add(1u32)
}
unsafe fn cond_branch(
    mut g: *mut Generator,
    mut code: u32,
    mut x: i32,
    mut y: i32,
    mut taken: i32,
) -> *mut u8 {
    let mut site: *mut u8 = (*g).p;
    let mut w: u32 = 0u32;
    match code >> 26i32 {
        0x1 => {
            w = if code >> 16i32 & 1u32 != 0 {
                b_type(0i32, Register::X0.0 as i32, x, 5u32)
            } else {
                b_type(0i32, Register::X0.0 as i32, x, 4u32)
            };
        }
        0x4 => {
            w = b_type(0i32, y, x, 0u32);
        }
        0x5 => {
            w = b_type(0i32, y, x, 1u32);
        }
        0x6 => {
            w = b_type(0i32, x, Register::X0.0 as i32, 5u32);
        }
        0x7 => {
            w = b_type(0i32, x, Register::X0.0 as i32, 4u32);
        }
        _ => {}
    }
    emit(g, if taken != 0 { w } else { w ^ (1u32) << 12i32 });
    site
}
unsafe fn slot_store_exit(
    mut g: *mut Generator,
    mut always: i32,
    mut target: u32,
    mut next: u32,
    mut reg: i32,
    mut ret: i32,
    mut fused: u32,
    mut x: i32,
    mut y: i32,
) {
    let mut ok: *mut u8 = (*g).p;
    let mut nt: *mut u8 = core::ptr::null_mut();
    leave_note(
        if reg != 0 {
            PcMode::RV32_PC_S2.0 as i32
        } else if always != 0 {
            PcMode::RV32_PC_CONST.0 as i32
        } else {
            PcMode::RV32_PC_BRANCH.0 as i32
        },
        target,
        next,
        HostEffect::RV32_FX_HOST.0 as i32,
        0i32,
        ret,
        0i32,
    );
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, Register::A0.0 as i32, 0u32),
    );
    if reg != 0 {
        emit(
            g,
            i_type(
                0i32,
                Register::S2.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
    } else if always != 0 {
        li(g, Register::T0.0 as i32, target);
    } else {
        li(g, Register::T0.0 as i32, next);
        nt = (*g).p;
        if fused != 0 {
            cond_branch(g, fused, x, y, 0i32);
        } else {
            emit(
                g,
                b_type(0i32, Register::X0.0 as i32, Register::S2.0 as i32, 0u32),
            );
        }
        li(g, Register::T0.0 as i32, target);
        patch(nt, (*g).p);
    }
    emit(
        g,
        s_type(
            520i32 + 64i32 + sp_push,
            Register::T0.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    exit_now(g, ret);
    patch(ok, (*g).p);
}
unsafe fn slot_load_pending(mut g: *mut Generator, mut rt: u32) {
    slot_write(g, rt, 1i32);
}
unsafe fn see(mut g: *mut Generator, mut words: u32) {
    if (*g).seen < words {
        (*g).seen = words;
    }
}
unsafe fn early_ok(
    mut env: *const rv32rec_env,
    mut src: *const u32,
    mut pc: u32,
    mut count: u32,
    mut i: u32,
    mut seen: *mut u32,
    mut planned: i32,
) -> i32 {
    let mut code: u32 = *src.offset(i as isize);
    let mut target: u32 = 0;
    if if planned != 0 {
        (*plan_op_at(src, i)).kind as u32
    } else {
        classify(code).0
    } == kind::K_NATIVE.0
        || is_mthilo(code) != 0
        || muldiv_index(code) >= 0i32
    {
        return 1i32;
    }
    if (*env).precise != 0 {
        return 0i32;
    }
    if load_index(code) >= 0i32 || is_partial(code) != 0 || cop2_mem_index(code) == 0i32 {
        return 1i32;
    }
    if (*env).cu2 as i32 != 0 && (cop2_index(code) >= 0i32 || is_gte(code) != 0) {
        return 1i32;
    }
    if i.wrapping_add(1u32) < count
        && (branch_target(
            code,
            pc.wrapping_add((4u32).wrapping_mul(i)),
            &raw mut target,
        ) != 0
            || code >> 26i32 == 0u32 && code & 0x3eu32 == 0x8u32)
    {
        if *seen < i.wrapping_add(2u32) {
            *seen = i.wrapping_add(2u32);
        }
        return (if planned != 0 {
            slot_kind_op(
                env,
                *src.offset(i.wrapping_add(1u32) as isize),
                plan_op_at(src, i.wrapping_add(1u32)),
            )
        } else {
            slot_kind(env, *src.offset(i.wrapping_add(1u32) as isize))
        } != PlanFlags::SLOT_NONE.0 as i32) as i32;
    }
    0i32
}
#[unsafe(no_mangle)]
static mut rv32rec_ff_page: *const u32 = core::ptr::null::<u32>();
#[unsafe(no_mangle)]
static mut rv32rec_ff_hi: u32 = 0;
#[unsafe(no_mangle)]
static mut rv32rec_ff_page_pc: u32 = 0;
#[unsafe(no_mangle)]
static mut rv32rec_ff_lo: u32 = 0;
unsafe fn slot_load_next(
    mut g: *mut Generator,
    mut b: *const block,
    mut slot: u32,
    mut pc: u32,
) -> *mut u8 {
    let mut rt: u32 = slot >> 16i32 & 31u32;
    let mut src: *const u32 = (*b).src;
    let mut base: u32 = (*b).pc;
    let mut count: u32 = (*b).count;
    let mut i: i32 = block_index(b, pc);
    let mut ok: *mut u8 = core::ptr::null_mut();
    let mut j: *mut u8 = core::ptr::null_mut();
    let mut seen: u32 = 0u32;
    let mut external: i32 = (i < 0i32) as i32;
    let mut store: i32 = 0;
    if i >= 0i32 {
        see(g, (i + 1i32) as u32);
    } else if !rv32rec_ff_page.is_null()
        && pc & 3u32 == 0
        && pc & !(0xfffu32) == rv32rec_ff_page_pc
        && pc & 0x1fffffu32 >= 0x100u32
        && stop_pc((*g).env, pc) == 0
    {
        src = rv32rec_ff_page.offset((pc & 0xfffu32).wrapping_div(4u32) as isize) as *const u32;
        base = pc;
        count = (0x1000u32).wrapping_sub(pc & 0xfffu32).wrapping_div(4u32);
        i = 0i32;
    }
    store = (external == 0
        && i >= 0i32
        && (*(*g).env).precise == 0
        && (store_index(*src.offset(i as isize)) >= 0i32
            || store_partial_index(*src.offset(i as isize)) >= 0i32
            || cop2_mem_index(*src.offset(i as isize)) == 1i32)) as i32;
    if i < 0i32
        || pc == (*(*g).env).bios_check
        || uses_reg(*src.offset(i as isize), rt) != 0
        || store == 0
            && early_ok(
                (*g).env,
                src,
                base,
                count,
                i as u32,
                if external != 0 {
                    &raw mut seen
                } else {
                    &raw mut (*g).seen
                },
                0i32,
            ) == 0
    {
        slot_load_pending(g, rt);
        exit_pc(
            g,
            pc,
            (rv32rec_reason::RV32REC_X_BRANCH.0 as i32) << 1i32 | 1i32,
            rt as i32,
        );
        return core::ptr::null_mut();
    }
    ok = (*g).p;
    emit(
        g,
        b_type(0i32, Register::S4.0 as i32, Register::S3.0 as i32, 4u32),
    );
    slot_load_pending(g, rt);
    exit_pc(
        g,
        pc,
        (rv32rec_reason::RV32REC_X_DUE.0 as i32) << 1i32 | 1i32,
        rt as i32,
    );
    patch(ok, (*g).p);
    if store != 0 {
        let mut bad: [*mut u8; 5] = [core::ptr::null_mut(); 5];
        let mut good: *mut u8 = core::ptr::null_mut();
        let mut spad: *mut u8 = core::ptr::null_mut();
        let mut r#in: [*mut u8; 2] = [core::ptr::null_mut(); 2];
        let mut spad_good: *mut u8 = core::ptr::null_mut();
        let mut nbad: u32 = 0u32;
        let mut k: i32 = store_index(*src.offset(i as isize));
        let mut tags: u32 = ((*(*g).env).page_code as u32).wrapping_sub(0x80000u32);
        cache_begin(g);
        mem_addr(g, *src.offset(i as isize));
        spad = (*g).p;
        emit(
            g,
            b_type(
                0i32,
                Register::RAM_LIMIT.0 as i32,
                Register::A1.0 as i32,
                5u32,
            ),
        );
        if k > 0i32 || cop2_mem_index(*src.offset(i as isize)) == 1i32 {
            emit(
                g,
                i_type(
                    if k > 0i32 { ((1i32) << k) - 1i32 } else { 3i32 },
                    Register::A1.0 as i32,
                    7u32,
                    Register::T0.0 as i32,
                    0x13u32,
                ),
            );
            let previous59 = nbad;
            nbad = nbad.wrapping_add(1);
            bad[previous59 as usize] = (*g).p;
            emit(
                g,
                b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
            );
        }
        emit(
            g,
            i_type(
                12i32,
                Register::A1.0 as i32,
                5u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
        li(g, Register::T1.0 as i32, tags);
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::T0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                0i32,
                Register::T0.0 as i32,
                4u32,
                Register::T0.0 as i32,
                0x3u32,
            ),
        );
        good = (*g).p;
        emit(
            g,
            b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 0u32),
        );
        let previous60 = nbad;
        nbad = nbad.wrapping_add(1);
        bad[previous60 as usize] = (*g).p;
        emit(g, j_type(0i32, Register::X0.0 as i32));
        patch(spad, (*g).p);
        emit(
            g,
            i_type(
                10i32,
                Register::A1.0 as i32,
                5u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
        r#in[0usize] = (*g).p;
        emit(
            g,
            b_type(0i32, Register::P1.0 as i32, Register::T0.0 as i32, 0u32),
        );
        emit(
            g,
            (0x9f800000u32 >> 10i32) & 0xfffff000u32
                | ((Register::T1.0 as i32) << 7i32) as u32
                | 0x37u32,
        );
        r#in[1usize] = (*g).p;
        emit(
            g,
            b_type(0i32, Register::T1.0 as i32, Register::T0.0 as i32, 0u32),
        );
        emit(
            g,
            (0xbf800000u32 >> 10i32) & 0xfffff000u32
                | ((Register::T1.0 as i32) << 7i32) as u32
                | 0x37u32,
        );
        let previous61 = nbad;
        nbad = nbad.wrapping_add(1);
        bad[previous61 as usize] = (*g).p;
        emit(
            g,
            b_type(0i32, Register::T1.0 as i32, Register::T0.0 as i32, 1u32),
        );
        let mut m: u32 = 0u32;
        while m < 2u32 {
            patch(r#in[m as usize], (*g).p);
            m = m.wrapping_add(1);
        }
        if k > 0i32 || cop2_mem_index(*src.offset(i as isize)) == 1i32 {
            emit(
                g,
                i_type(
                    if k > 0i32 { ((1i32) << k) - 1i32 } else { 3i32 },
                    Register::A1.0 as i32,
                    7u32,
                    Register::T0.0 as i32,
                    0x13u32,
                ),
            );
            let previous62 = nbad;
            nbad = nbad.wrapping_add(1);
            bad[previous62 as usize] = (*g).p;
            emit(
                g,
                b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
            );
        }
        spad_good = (*g).p;
        emit(g, j_type(0i32, Register::X0.0 as i32));
        while nbad != 0 {
            nbad = nbad.wrapping_sub(1);
            patch(bad[nbad as usize], (*g).p);
        }
        slot_load_pending(g, rt);
        exit_pc(
            g,
            pc,
            (rv32rec_reason::RV32REC_X_BRANCH.0 as i32) << 1i32 | 1i32,
            rt as i32,
        );
        patch(good, (*g).p);
        patch(spad_good, (*g).p);
    }
    put(g, rt as i32, Register::A0.0 as i32);
    if external != 0 {
        if rv32rec_ff_hi == 0 || pc < rv32rec_ff_lo {
            rv32rec_ff_lo = pc;
        }
        if pc.wrapping_add((4u32).wrapping_mul(if seen != 0 { seen } else { 1u32 })) > rv32rec_ff_hi
        {
            rv32rec_ff_hi =
                pc.wrapping_add((4u32).wrapping_mul(if seen != 0 { seen } else { 1u32 })) as u32;
        }
        exit_slot(g, pc, 1i32);
        return core::ptr::null_mut();
    }
    j = (*g).p;
    emit(g, j_type(0i32, Register::X0.0 as i32));
    j
}
unsafe fn ff_kind(mut code: u32) -> i32 {
    let mut op: u32 = code >> 26i32;
    let mut r#fn: u32 = code & 63u32;
    let mut rt: u32 = code >> 16i32 & 31u32;
    match op {
        0 => {
            match r#fn {
                0 | 0x2 | 0x3 | 0x4 | 0x6 | 0x7 | 0x21 | 0x23 | 0x24 | 0x25 | 0x26 | 0x27
                | 0x2a | 0x2b => return BlockFlags::FF_ALU.0 as i32,
                _ => {}
            }
            return BlockFlags::FF_BAD.0 as i32;
        }
        0x1 => {
            return if rt < 2u32 {
                BlockFlags::FF_BRANCH.0 as i32
            } else {
                BlockFlags::FF_BAD.0 as i32
            };
        }
        0x2 => return BlockFlags::FF_J.0 as i32,
        0x4 | 0x5 | 0x6 | 0x7 => {
            return BlockFlags::FF_BRANCH.0 as i32;
        }
        0x9 | 0xa | 0xb | 0xc | 0xd | 0xe | 0xf => {
            return BlockFlags::FF_ALU.0 as i32;
        }
        0x20 | 0x21 | 0x23 | 0x24 | 0x25 => {
            return BlockFlags::FF_LOAD.0 as i32;
        }
        0x2b => return BlockFlags::FF_STORE.0 as i32,
        _ => {}
    }
    BlockFlags::FF_BAD.0 as i32
}
unsafe fn ff_dest(mut code: u32) -> u32 {
    match ff_kind(code) {
        1 => {
            return if code >> 26i32 != 0 {
                code >> 16i32 & 31u32
            } else {
                code >> 11i32 & 31u32
            };
        }
        2 => return code >> 16i32 & 31u32,
        _ => {}
    }
    0u32
}
unsafe fn ff_reads(mut code: u32) -> u32 {
    let mut op: u32 = code >> 26i32;
    let mut rs: u32 = (1u32) << (code >> 21i32 & 31u32);
    let mut rt: u32 = (1u32) << (code >> 16i32 & 31u32);
    match ff_kind(code) {
        1 => {
            if op != 0 {
                return if op == 0xfu32 { 0u32 } else { rs };
            }
            return if (code & 63u32) < 4u32 { rt } else { rs | rt };
        }
        2 => return rs,
        3 => return rs | rt,
        4 => {
            return if op == 0x4u32 || op == 0x5u32 {
                rs | rt
            } else {
                rs
            };
        }
        _ => {}
    }
    0u32
}
unsafe fn ff_read(mut c: *const ff_ctx, mut pc: u32, mut w: *mut u32) -> i32 {
    let mut b: *const block = (*c).b;
    if (pc ^ (*c).back) & !(0xfffu32) != 0 || pc & 3u32 != 0 {
        return 0i32;
    }
    if pc.wrapping_sub((*b).pc) < (4u32).wrapping_mul((*b).count) {
        *w = *(*b)
            .src
            .offset(pc.wrapping_sub((*b).pc).wrapping_div(4u32) as isize);
        return 1i32;
    }
    if rv32rec_ff_page.is_null() || pc & !(0xfffu32) != rv32rec_ff_page_pc {
        return 0i32;
    }
    *w = *rv32rec_ff_page.offset((pc & 0xfffu32).wrapping_div(4u32) as isize);
    1i32
}
unsafe fn ff_special(mut c: *const ff_ctx, mut pc: u32) -> i32 {
    ((pc & 0x1fffffu32) < 0x100u32 || (pc ^ (*c).bios) & 0x1fffffu32 == 0) as i32
}
unsafe fn ff_copy(mut d: *mut ff_path, mut s: *const ff_path) {
    (*d).n = (*s).n;
    (*d).taken = (*s).taken;
    memcpy(
        &raw mut (*d).pc as *mut u32 as *mut c_void,
        &raw const (*s).pc as *const u32 as *const c_void,
        (4usize).wrapping_mul((*s).n as usize),
    );
    memcpy(
        &raw mut (*d).code as *mut u32 as *mut c_void,
        &raw const (*s).code as *const u32 as *const c_void,
        (4usize).wrapping_mul((*s).n as usize),
    );
}
#[unsafe(link_section = ".bss.psram")]
static mut ff_seen: [u8; 1024] = [0; 1024];
#[inline(never)]
unsafe fn ff_unmark(mut p: *const ff_path, mut from: u32, mut to: u32) {
    let mut i: u32 = from;
    while i < to {
        ff_seen[((*p).pc[i as usize] & 0xfffu32).wrapping_div(4u32) as usize] =
            ff_seen[((*p).pc[i as usize] & 0xfffu32).wrapping_div(4u32) as usize].wrapping_sub(1);
        i = i.wrapping_add(1);
    }
}
#[inline(never)]
unsafe fn ff_add(mut p: *mut ff_path, mut pc: u32, mut code: u32) {
    ff_seen[(pc & 0xfffu32).wrapping_div(4u32) as usize] =
        ff_seen[(pc & 0xfffu32).wrapping_div(4u32) as usize].wrapping_add(1);
    (*p).pc[(*p).n as usize] = pc;
    let previous64 = (*p).n;
    (*p).n = (*p).n.wrapping_add(1);
    (*p).code[previous64 as usize] = code;
}
unsafe fn ff_walk(mut c: *const ff_ctx, mut p: *mut ff_path, mut pc: u32) -> i32 {
    let mut n0: u32 = (*p).n;
    let mut own: u32 = 0;
    let mut r: i32 = 0;
    loop {
        let mut code: u32 = 0;
        let mut slot: u32 = 0;
        let mut target: u32 = 0u32;
        let mut at: u32 = 0;
        let mut k: i32 = 0;
        if (*p).n.wrapping_add(2u32) > RV32REC_FF_MAX as u32
            || ff_special(c, pc) != 0
            || ff_read(c, pc, &raw mut code) == 0
            || ff_seen[(pc & 0xfffu32).wrapping_div(4u32) as usize] as i32 != 0
        {
            r = 0i32;
            break;
        } else {
            k = ff_kind(code);
            if k == BlockFlags::FF_BAD.0 as i32 {
                r = 0i32;
                break;
            } else if k != BlockFlags::FF_BRANCH.0 as i32 && k != BlockFlags::FF_J.0 as i32 {
                ff_add(p, pc, code);
                pc = pc.wrapping_add(4u32);
            } else if ff_read(c, pc.wrapping_add(4u32), &raw mut slot) == 0
                || ff_kind(slot) != BlockFlags::FF_ALU.0 as i32
            {
                r = 0i32;
                break;
            } else {
                branch_target(code, pc, &raw mut target);
                if ff_special(c, target) != 0
                    || k != BlockFlags::FF_J.0 as i32 && ff_special(c, pc.wrapping_add(8u32)) != 0
                {
                    r = 0i32;
                    break;
                } else {
                    at = (*p).n;
                    ff_add(p, pc, code);
                    ff_add(p, pc.wrapping_add(4u32), slot);
                    if pc == (*c).back {
                        (*p).taken = ((*p).taken | (1u32) << at) as u32;
                        r = (target == (*c).head) as i32;
                        break;
                    } else if k == BlockFlags::FF_J.0 as i32 {
                        pc = target;
                    } else {
                        let mut t: ff_path = ff_path {
                            n: 0,
                            taken: 0,
                            pc: [0; 32],
                            code: [0; 32],
                        };
                        let mut a: i32 = 0;
                        let mut b: i32 = 0;
                        own = (*p).n;
                        ff_copy(&raw mut t, p);
                        t.taken = (t.taken | (1u32) << at) as u32;
                        a = ff_walk(c, &raw mut t, target);
                        b = ff_walk(c, p, pc.wrapping_add(8u32));
                        if a != b && a != 0 {
                            ff_copy(p, &raw mut t);
                        }
                        ff_unmark(p, n0, own);
                        return (a != b) as i32;
                    }
                }
            }
        }
    }
    ff_unmark(p, n0, (*p).n);
    r
}
#[inline(never)]
unsafe fn ff_flow(mut p: *const ff_path, mut d: *mut rv32rec_ff) -> i32 {
    let mut written: u32 = 0u32;
    let mut seen: u32 = 0u32;
    let mut carried: u32 = 0u32;
    let mut kind_0: [u8; 32] = [
        0u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0,
    ];
    let mut aff: [i32; 32] = [0i32; 32];
    let mut stored: i32 = 0i32;
    let mut store: i32 = -1i32;
    let mut have_store: i32 = 0i32;
    let mut i: u32 = 0;
    memset(d as *mut c_void, 0i32, core::mem::size_of::<rv32rec_ff>());
    (*d).n = (*p).n as u8;
    (*d).taken = (*p).taken;
    i = 0u32;
    while i < (*p).n {
        let mut c: u32 = (*p).code[i as usize];
        let mut w: u32 = ff_dest(c);
        carried = (carried | (ff_reads(c) & !seen & !(1u32))) as u32;
        if w != 0 {
            seen = (seen | (1u32) << w) as u32;
        }
        written = (written | if w != 0 { (1u32) << w } else { 0u32 }) as u32;
        *(&raw mut (*d).code as *mut u32).offset(i as isize) = c;
        if ff_kind(c) == BlockFlags::FF_STORE.0 as i32 {
            if store >= 0i32 {
                return 0i32;
            }
            store = i as i32;
        }
        i = i.wrapping_add(1);
    }
    i = 0u32;
    while i < (*p).n {
        let mut c_0: u32 = (*p).code[i as usize];
        let mut w_0: u32 = ff_dest(c_0);
        if ff_kind(c_0) == BlockFlags::FF_LOAD.0 as i32
            && w_0 != 0
            && (ff_reads((*p).code[i.wrapping_add(1u32) as usize]) >> w_0 & 1u32 != 0
                || ff_dest((*p).code[i.wrapping_add(1u32) as usize]) == w_0)
        {
            return 0i32;
        }
        i = i.wrapping_add(1);
    }
    carried &= written;
    if store >= 0i32 {
        let mut c_1: u32 = (*p).code[store as usize];
        if carried != 0 || written >> (c_1 >> 21i32 & 31u32) & 1u32 != 0 {
            return 0i32;
        }
        (*d).counter = FastForwardKind::RV32REC_FF_WORD.0 as i32 as u8;
        (*d).reg = (c_1 >> 21i32 & 31u32) as u8;
        (*d).off = c_1 as i16;
    } else if carried != 0 {
        if carried & carried.wrapping_sub(1u32) != 0 {
            return 0i32;
        }
        (*d).counter = FastForwardKind::RV32REC_FF_REG.0 as i32 as u8;
        (*d).reg = carried.trailing_zeros() as i32 as u8;
        kind_0[(*d).reg as usize] = CacheState::V_AFF.0 as i32 as u8;
    }
    i = 0u32;
    while i < (*p).n {
        let mut c_2: u32 = (*p).code[i as usize];
        let mut op: u32 = c_2 >> 26i32;
        let mut rs: u32 = c_2 >> 21i32 & 31u32;
        let mut rt: u32 = c_2 >> 16i32 & 31u32;
        let mut r#fn: u32 = c_2 & 63u32;
        let mut w_1: u32 = ff_dest(c_2);
        let mut r: u32 = ff_reads(c_2);
        let mut k: i32 = ff_kind(c_2);
        let mut v: i32 = CacheState::V_INV.0 as i32;
        let mut a: i32 = 0i32;
        match k {
            1 => {
                if op == 0
                    && (r#fn == 0x21u32 || r#fn == 0x25u32)
                    && (rs == 0 || rt == 0)
                    && kind_0[(if rs != 0 { rs } else { rt }) as usize] as i32
                        == CacheState::V_AFF.0 as i32
                {
                    v = CacheState::V_AFF.0 as i32;
                    a = aff[(if rs != 0 { rs } else { rt }) as usize];
                } else if op == 0
                    && r#fn == 0x23u32
                    && rt == 0
                    && kind_0[rs as usize] as i32 == CacheState::V_AFF.0 as i32
                {
                    v = CacheState::V_AFF.0 as i32;
                    a = aff[rs as usize];
                } else if op == 0x9u32 && kind_0[rs as usize] as i32 == CacheState::V_AFF.0 as i32 {
                    v = CacheState::V_AFF.0 as i32;
                    a = aff[rs as usize] + c_2 as i16 as i32;
                } else if r & (1u32) << rs != 0
                    && kind_0[rs as usize] as i32 == CacheState::V_AFF.0 as i32
                    || r & (1u32) << rt != 0
                        && kind_0[rt as usize] as i32 == CacheState::V_AFF.0 as i32
                {
                    return 0i32;
                } else if r & (1u32) << rs != 0
                    && kind_0[rs as usize] as i32 == CacheState::V_LOAD.0 as i32
                    || r & (1u32) << rt != 0
                        && kind_0[rt as usize] as i32 == CacheState::V_LOAD.0 as i32
                {
                    v = CacheState::V_LOAD.0 as i32;
                }
            }
            2 => {
                if kind_0[rs as usize] as i32 != CacheState::V_INV.0 as i32 {
                    return 0i32;
                }
                v = CacheState::V_LOAD.0 as i32;
                if (*d).counter as i32 == FastForwardKind::RV32REC_FF_WORD.0 as i32
                    && rs == (*d).reg as u32
                    && c_2 as i16 as i32 == (*d).off as i32
                {
                    if op != 0x23u32 {
                        return 0i32;
                    }
                    v = CacheState::V_AFF.0 as i32;
                    a = if have_store != 0 { stored } else { 0i32 };
                }
            }
            3 => {
                if kind_0[rt as usize] as i32 != CacheState::V_AFF.0 as i32
                    || aff[rt as usize] == 0i32
                {
                    return 0i32;
                }
                have_store = 1i32;
                stored = aff[rt as usize];
            }
            4 => {
                if kind_0[rs as usize] as i32 == CacheState::V_AFF.0 as i32
                    || r & (1u32) << rt != 0
                        && kind_0[rt as usize] as i32 == CacheState::V_AFF.0 as i32
                {
                    let mut other: u32 = if kind_0[rs as usize] as i32 == CacheState::V_AFF.0 as i32
                    {
                        rt
                    } else {
                        rs
                    };
                    let mut cont: i32 = ((*d).taken >> i & 1u32) as i32;
                    if (op != 0x5u32 || cont == 0) && (op != 0x4u32 || cont != 0) {
                        return 0i32;
                    }
                    if kind_0[other as usize] as i32 == CacheState::V_AFF.0 as i32
                        || written >> other & 1u32 != 0
                        || (*d).nexit as i32 == RV32REC_FF_EXITS
                    {
                        return 0i32;
                    }
                    (*d).exit[(*d).nexit as usize].add =
                        aff[(if kind_0[rs as usize] as i32 == CacheState::V_AFF.0 as i32 {
                            rs
                        } else {
                            rt
                        }) as usize];
                    let previous63 = (*d).nexit;
                    (*d).nexit = (*d).nexit.wrapping_add(1);
                    (*d).exit[previous63 as usize].reg = other;
                }
            }
            _ => {}
        }
        if w_1 != 0 {
            kind_0[w_1 as usize] = v as u8;
            aff[w_1 as usize] = a;
        }
        i = i.wrapping_add(1);
    }
    if (*d).counter as i32 == FastForwardKind::RV32REC_FF_WORD.0 as i32 {
        if have_store == 0 {
            return 0i32;
        }
        (*d).delta = stored;
    } else if (*d).counter as i32 == FastForwardKind::RV32REC_FF_REG.0 as i32 {
        if kind_0[(*d).reg as usize] as i32 != CacheState::V_AFF.0 as i32
            || aff[(*d).reg as usize] == 0
        {
            return 0i32;
        }
        (*d).delta = aff[(*d).reg as usize];
    }
    1i32
}
const RV32REC_FF_MIN: i32 = 2i32;
const FF_CODE_BYTES: usize = 4usize
    .wrapping_mul(
        8usize
            .wrapping_add(2usize.wrapping_mul(FIXED))
            .wrapping_add(8usize),
    )
    .wrapping_add(4usize);
static mut ff_p: ff_path = ff_path {
    n: 0,
    taken: 0,
    pc: [0; 32],
    code: [0; 32],
};
static mut ff_u: ff_desc = ff_desc {
    d: rv32rec_ff {
        n: 0,
        counter: 0,
        reg: 0,
        nexit: 0,
        off: 0,
        site: 0,
        delta: 0,
        taken: 0,
        exit: [RegOffset { add: 0, reg: 0 }; 4],
        code: [],
    },
};
unsafe fn ff_plan(
    mut g: *const Generator,
    mut b: *const block,
    mut pc: u32,
    mut target: u32,
) -> i32 {
    let mut c: ff_ctx = ff_ctx {
        b,
        head: target,
        back: pc,
        bios: (*(*g).env).bios_check,
    };
    ff_p.n = 0u32;
    ff_p.taken = 0u32;
    ((*(*g).env).ff != 0
        && (*g).step == 0
        && target <= pc
        && !(*g).end.is_null()
        && ff_walk(&raw mut c, &raw mut ff_p, target) != 0
        && ff_flow(&raw mut ff_p, &raw mut ff_u.d) != 0) as i32
}
unsafe fn emit_ff(mut g: *mut Generator) {
    let mut p: *const ff_path = &raw mut ff_p;
    let mut u: *mut ff_desc = &raw mut ff_u;
    let mut check: *mut u8 = core::ptr::null_mut();
    let mut skip: *mut u8 = core::ptr::null_mut();
    let mut ai: *mut u8 = core::ptr::null_mut();
    let mut j: *mut u8 = core::ptr::null_mut();
    let mut data: *mut u8 = core::ptr::null_mut();
    let mut cached: [i8; 8] = [0; 8];
    let mut pinned: u32 = 0;
    let mut hp_mask: u8 = 0;
    let mut size: usize = 0;
    size = core::mem::size_of::<rv32rec_ff>().wrapping_add(4usize.wrapping_mul((*p).n as usize))
        as usize;
    if (*g).end.offset_from((*g).p)
        < FF_CODE_BYTES
            .wrapping_add(size)
            .wrapping_add((2i32 * RV32REC_INSN_ROOM) as usize) as isize
    {
        br_choice = br_choice.wrapping_mul(33u32).wrapping_add(3u32);
        rv32rec_room_short = 1u8;
        return;
    }
    br_choice = br_choice.wrapping_mul(33u32).wrapping_add(4u32);
    let mut i: u32 = 0u32;
    while i < (*p).n {
        if rv32rec_ff_hi == 0 || (*p).pc[i as usize] < rv32rec_ff_lo {
            rv32rec_ff_lo = (*p).pc[i as usize];
        }
        if (*p).pc[i as usize].wrapping_add(4u32) > rv32rec_ff_hi {
            rv32rec_ff_hi = (*p).pc[i as usize].wrapping_add(4u32);
        }
        i = i.wrapping_add(1);
    }
    check = (*g).p;
    emit32(
        g,
        r_type(
            0x20u32,
            Register::S3.0 as i32,
            Register::S4.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    li(
        g,
        Register::T1.0 as i32,
        tk(g, (RV32REC_FF_MIN as u32).wrapping_mul((*p).n)).wrapping_add(1u32),
    );
    skip = (*g).p;
    emit(
        g,
        b_type(0i32, Register::T1.0 as i32, Register::T0.0 as i32, 4u32),
    );
    call_pre(g, rv32_call::RV32_CALL_FF.0 as i32);
    ai = (*g).p;
    emit(
        g,
        0i32 as u32 & 0xfffff000u32 | ((Register::A1.0 as i32) << 7i32) as u32 | 0x17u32,
    );
    emit32(
        g,
        i_type(
            0i32,
            Register::A1.0 as i32,
            0u32,
            Register::A1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            0i32,
            Register::S3.0 as i32,
            0u32,
            Register::C2.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            0i32,
            Register::S4.0 as i32,
            0u32,
            Register::C3.0 as i32,
            0x13u32,
        ),
    );
    memcpy(
        &raw mut cached as *mut i8 as *mut c_void,
        &raw mut (*g).cached as *mut i8 as *const c_void,
        core::mem::size_of::<[i8; 8]>(),
    );
    pinned = (*g).pinned;
    hp_mask = (*g).hp_mask;
    call_to(g, rv32_call::RV32_CALL_FF.0 as i32, (*(*g).env).ff);
    memcpy(
        &raw mut (*g).cached as *mut i8 as *mut c_void,
        &raw mut cached as *mut i8 as *const c_void,
        core::mem::size_of::<[i8; 8]>(),
    );
    (*g).pinned = pinned;
    (*g).hp_mask = hp_mask;
    j = (*g).p;
    emit(g, j_type(0i32, Register::X0.0 as i32));
    if (*g).p as usize & 2usize != 0 {
        emit16(g, C_NOP as u16);
    }
    data = (*g).p;
    (*u).d.site = data.offset_from(check) as u16;
    if emit_room(g, size) != 0 {
        memcpy(
            (*g).p as *mut c_void,
            &raw mut (*u).bytes as *mut u8 as *const c_void,
            size,
        );
    }
    (*g).p = (*g).p.offset(size as isize);
    if emit_over == 0 {
        write32(
            ai.offset(4i32 as isize),
            i_type(
                data.offset_from(ai) as i32,
                Register::A1.0 as i32,
                0u32,
                Register::A1.0 as i32,
                0x13u32,
            ),
        );
    }
    patch(skip, (*g).p);
    patch(j, (*g).p);
}
#[unsafe(no_mangle)]
unsafe extern "C" fn rv32rec_ff_off(mut d: *mut rv32rec_ff) -> *mut c_void {
    let mut check: *mut u8 = (d as *mut u8).offset(-((*d).site as i32 as isize));
    write32(
        check,
        j_type(
            (d as *mut u8)
                .offset(core::mem::size_of::<rv32rec_ff>() as isize)
                .offset((4i32 * (*d).n as i32) as isize)
                .offset_from(check) as i32,
            Register::X0.0 as i32,
        ),
    );
    check as *mut c_void
}
const FUSED_NEAR_WORDS: i32 = 4i32;
unsafe fn jk_arrive(mut g: *const Generator, mut to: i32) {
    let mut k: u32 = 0u32;
    while (k as usize) < POOL {
        let mut tag: i8 = (if (*g).hp_mask as i32 >> k & 1i32 != 0 {
            (*g).cached[k as usize] as i32
        } else {
            -1i32
        }) as i8;
        if jk_n[to as usize] == 0 || jk_tag[to as usize][k as usize] as i32 != tag as i32 {
            jk_tag[to as usize][k as usize] = (if jk_n[to as usize] as i32 != 0 {
                -1i32
            } else {
                tag as i32
            }) as i8;
        }
        k = k.wrapping_add(1);
    }
    jk_n[to as usize] = jk_n[to as usize].wrapping_add(1);
}
#[unsafe(link_section = ".bss.psram")]
static mut pj_tag: [[i8; 8]; 128] = [[0; 8]; 128];
#[unsafe(link_section = ".bss.psram")]
static mut pj_n: [u8; 128] = [0; 128];
#[unsafe(link_section = ".bss.psram")]
static mut pj_back: [u8; 128] = [0; 128];
#[unsafe(link_section = ".bss.psram")]
static mut pj_need: [u8; 128] = [0; 128];
unsafe fn pj_plain(mut b: *const block, mut i: u32) -> i32 {
    let mut k: u32 = i;
    while k < (*b).count {
        let mut c: u32 = *(*b).src.offset(k as isize);
        let mut op: u32 = c >> 26i32;
        let mut r#fn: u32 = c & 63u32;
        if k > i && (*b).is_target[k as usize] as i32 != 0 {
            return 1i32;
        }
        if (0x1u32..=0x7u32).contains(&op) || op == 0u32 && (r#fn == 0x8u32 || r#fn == 0x9u32) {
            let mut d: u32 = if k.wrapping_add(1u32) < (*b).count {
                *(*b).src.offset(k.wrapping_add(1u32) as isize)
            } else {
                0xffffffffu32
            };
            return (d >> 26i32 == 0u32
                && d & 63u32 != 0x8u32
                && d & 63u32 != 0x9u32
                && d & 63u32 != 0xcu32
                && d & 63u32 != 0xdu32
                || d >> 26i32 >= 0x8u32 && d >> 26i32 <= 0xfu32) as i32;
        }
        if op == 0u32 {
            if r#fn == 0xcu32 || r#fn == 0xdu32 {
                return 0i32;
            }
        } else if !(0x8u32..=0xfu32).contains(&op) {
            return 0i32;
        }
        k = k.wrapping_add(1);
    }
    0i32
}
unsafe fn pj_arrive(mut g: *const Generator, mut to: i32) {
    let mut k: u32 = 0u32;
    while (k as usize) < POOL {
        let mut r: i8 =
            (if (*g).cached[k as usize] as i32 > 0i32 && ((*g).cached[k as usize] as i32) < 32i32 {
                (*g).cached[k as usize] as i32
            } else {
                -1i32
            }) as i8;
        if pj_n[to as usize] == 0 || pj_tag[to as usize][k as usize] as i32 != r as i32 {
            pj_tag[to as usize][k as usize] = (if pj_n[to as usize] as i32 != 0 {
                -1i32
            } else {
                r as i32
            }) as i8;
        }
        k = k.wrapping_add(1);
    }
    pj_n[to as usize] = pj_n[to as usize].wrapping_add(1);
}
unsafe fn edge_note(
    mut g: *const Generator,
    mut b: *const block,
    mut i: u32,
    mut to: i32,
) {
    let mut d: u32 = (4u32)
        .wrapping_mul(to as u32)
        .wrapping_sub((4u32).wrapping_mul(i))
        .wrapping_sub(8u32);
    let mut gp: u32 = (*g).gte_pc.wrapping_add(d);
    let mut mp: u32 = (*g).md_pc.wrapping_add(d);
    if to as u32 > i {
        if lab_has[to as usize] == 0 {
            lab_gte[to as usize] = jstate {
                kind: (*g).gte,
                lat: (*g).gte_lat,
                pc: gp,
            };
            lab_md[to as usize] = jstate {
                kind: (*g).md,
                lat: (*g).md_lat,
                pc: mp,
            };
            lab_has[to as usize] = 1u8;
        } else {
            js_merge(
                (&raw mut lab_gte as *mut jstate).offset(to as isize),
                (*g).gte,
                (*g).gte_lat,
                gp,
            );
            js_merge(
                (&raw mut lab_md as *mut jstate).offset(to as isize),
                (*g).md,
                (*g).md_lat,
                mp,
            );
        }
    } else if lab_unknown[to as usize] == 0
        && (js_covered(
            (*g).gte,
            (*g).gte_lat,
            gp,
            (&raw mut lab_gte as *mut jstate).offset(to as isize),
        ) == 0
            || js_covered(
                (*g).md,
                (*g).md_lat,
                mp,
                (&raw mut lab_md as *mut jstate).offset(to as isize),
            ) == 0)
    {
        lab_unknown[to as usize] = 1u8;
        lab_again = 1i32;
    }
}
unsafe fn emit_branch(
    mut g: *mut Generator,
    mut b: *mut block,
    mut i: u32,
    mut code: u32,
    mut slot: u32,
    mut pending: u32,
) {
    let mut op: u32 = code >> 26i32;
    let mut rs: u32 = code >> 21i32 & 31u32;
    let mut rt: u32 = code >> 16i32 & 31u32;
    let mut pc: u32 = (*b).pc.wrapping_add((4u32).wrapping_mul(i));
    let mut target: u32 = 0u32;
    let mut next: u32 = pc.wrapping_add(8u32);
    let mut sbuf: Op = Op {
        reads: 0,
        writes: 0,
        legacy_uses: 0,
        effect: 0,
        kind: 0,
        width: 0,
    };
    let mut so: *const Op = slot_op(g, b, i, slot, &raw mut sbuf);
    let mut always: i32 = branch_always(code);
    let mut kind_0: i32 = slot_kind_op((*g).env, slot, so);
    let mut to: i32 = 0;
    let mut load: i32 = 0;
    let mut x: i32 = Register::X0.0 as i32;
    let mut y: i32 = Register::X0.0 as i32;
    let mut direct: i32 = 0i32;
    let mut fused: i32 = 0;
    let mut late: i32 = 0i32;
    let mut br: slot_branch = slot_branch {
        code: 0,
        pc: 0,
        target: 0,
        x: 0,
        y: 0,
        reg: 0,
    };
    let mut ps: pool_state = pool_state {
        cached: [0; 8],
        dirty: 0,
        hp_mask: 0,
    };
    let mut nt: *mut u8 = core::ptr::null_mut();
    let mut j: *mut u8 = core::ptr::null_mut();
    let mut ff: i32 = 0;
    branch_target(code, pc, &raw mut target);
    to = block_index(b, target);
    load = (slot_load_reg(kind_0, slot) != 0u32) as i32;
    ff = (load == 0 && ff_plan(g, b, pc, target) != 0) as i32;
    if always == 0
        && load == 0
        && tail_far == 0
        && (*g).step == 0
        && target != (*(*g).env).bios_check
        && next != (*(*g).env).bios_check
        && ff == 0
    {
        direct = (kind_0 == PlanFlags::SLOT_NATIVE.0 as i32
            || ((*so).writes >> rs | (*so).writes >> rt) & 1_u64 == 0
                && (*g).r#dyn == 0
                && ((*g).cur.reg == 0
                    || (*g).cur.reg as u32 != rs
                        && ((*g).cur.reg as u32 != rt || op != 0x4u32 && op != 0x5u32))
                && !(op == 0x1u32 && rt & 0x1eu32 == 0x10u32 && rs == 31u32))
            as i32;
        late = (kind_0 == PlanFlags::SLOT_NATIVE.0 as i32
            && slot >> 26i32 != 0x8u32
            && !(slot >> 26i32 == 0u32 && slot & 0x3du32 == 0x20u32)
            && ((*so).writes >> rs | (*so).writes >> rt) & 1_u64 == 0
            && (*g).r#dyn == 0
            && ((*g).cur.reg == 0 || (*g).cur.reg as u32 != rs && (*g).cur.reg as u32 != rt)
            && !(op == 0x1u32 && rt & 0x1eu32 == 0x10u32 && rs == 31u32)) as i32;
    }
    fused = (direct != 0 && to >= 0i32) as i32;
    cache_begin(g);
    if always == 0 && (kind_0 == PlanFlags::SLOT_NATIVE.0 as i32 && late == 0 || direct == 0) {
        x = if kind_0 == PlanFlags::SLOT_NATIVE.0 as i32 {
            get_copy(g, rs as i32, Register::A1.0 as i32)
        } else {
            get(g, rs as i32, Register::A1.0 as i32)
        };
        if op == 0x4u32 || op == 0x5u32 {
            y = if kind_0 == PlanFlags::SLOT_NATIVE.0 as i32 {
                get_copy(g, rt as i32, Register::A2.0 as i32)
            } else {
                get(g, rt as i32, Register::A2.0 as i32)
            };
        }
        if kind_0 != PlanFlags::SLOT_NATIVE.0 as i32 {
            branch_cond(g, code, x, y);
        }
    }
    pend_commit(g, &raw mut (*g).cur);
    (*g).cur.reg = 0u8;
    if (*g).r#dyn != 0 {
        dyn_slot_step(g);
        rv32rec_dyn = 0u8;
        (*g).r#dyn = rv32rec_dyn;
    }
    if op == 0x3u32 || op == 0x1u32 && rt & 0x1eu32 == 0x10u32 {
        put_const(g, 31i32, next);
    }
    br.code = if always != 0 { 0x10000000u32 } else { code };
    br.pc = pc;
    br.target = target;
    br.x = x as i8;
    br.y = y as i8;
    br.reg = 0u8;
    t1_slot_store = 0i32;
    pending = emit_slot(
        g,
        pc.wrapping_add(4u32),
        slot,
        kind_0,
        pending.wrapping_add(1u32),
        &raw mut br,
    );
    if direct != 0 && (kind_0 != PlanFlags::SLOT_NATIVE.0 as i32 || late != 0) {
        cache_begin(g);
        x = get(g, rs as i32, Register::A1.0 as i32);
        if op == 0x4u32 || op == 0x5u32 {
            y = get(g, rt as i32, Register::A2.0 as i32);
        }
    }
    flush_cycles(g, pending);
    flush_main(g);
    pool_save(g, &raw mut ps);
    fall_ps = ps;
    if kind_0 == PlanFlags::SLOT_STORE.0 as i32 && t1_slot_store == 0 {
        slot_store_exit(
            g,
            always,
            target,
            next,
            0i32,
            (rv32rec_reason::RV32REC_X_DIRTY.0 as i32) << 1i32 | 1i32,
            if direct != 0 { code } else { 0u32 },
            x,
            y,
        );
    }
    if fused != 0 {
        let mut d: *mut due = core::ptr::null_mut::<due>();
        let previous55 = (*g).ndue;
        (*g).ndue = (*g).ndue.wrapping_add(1);
        d = (*g).due.offset(previous55 as isize);
        (*g).nsel = (*g).nsel.wrapping_add(1);
        (*d).site = (*g).p;
        (*d).target = target;
        (*d).back = core::ptr::null_mut();
        (*d).code = code;
        (*d).next = next;
        (*d).fix = (*b).nfix as i32;
        (*d).sel = 1u8;
        (*d).x = x as u8;
        (*d).y = y as u8;
        emit(
            g,
            b_type(0i32, Register::S4.0 as i32, Register::S3.0 as i32, 5u32),
        );
        leave_note(
            PcMode::RV32_PC_CONST.0 as i32,
            target,
            0u32,
            HostEffect::RV32_FX_HOST.0 as i32,
            0i32,
            (rv32rec_reason::RV32REC_X_DUE.0 as i32) << 1i32 | 1i32,
            0i32,
        );
        leave_note(
            PcMode::RV32_PC_CONST.0 as i32,
            next,
            0u32,
            HostEffect::RV32_FX_HOST.0 as i32,
            0i32,
            (rv32rec_reason::RV32REC_X_DUE.0 as i32) << 1i32 | 1i32,
            0i32,
        );
        rel.far = (if !(*b).label[to as usize].is_null() {
            ((*g).p.offset_from((*b).label[to as usize]) > 240isize) as i32
        } else {
            (to - i as i32 > FUSED_NEAR_WORDS) as i32
        }) as u8;
        if RV32REC_F3 != 0 && to > i as i32 + 1i32 {
            jk_arrive(g, to);
        }
        if to > i as i32 + 1i32 {
            pj_arrive(g, to);
        }
        (*d).back = cond_branch(g, code, x, y, 1i32);
        rel.far = 0u8;
        (*d).nt = (*g).p;
        (*b).fix[(*b).nfix as usize].site = (*d).back;
        let previous56 = (*b).nfix;
        (*b).nfix = (*b).nfix.wrapping_add(1);
        (*b).fix[previous56 as usize].to = to as u32;
        edge_note(g, b, i, to);
        plan_note_t(i, GuestLocation::PN_NONE.0 as i32);
        plan_note_nt(i, GuestLocation::PN_NONE.0 as i32);
        pool_restore(g, &raw mut ps);
        pool_save(g, &raw mut fall_ps);
        return;
    }
    if always == 0 {
        nt = (*g).p;
        if kind_0 != PlanFlags::SLOT_NATIVE.0 as i32 && direct == 0 {
            emit(
                g,
                b_type(0i32, Register::X0.0 as i32, Register::S2.0 as i32, 0u32),
            );
        } else {
            cond_branch(g, code, x, y, 0i32);
        }
    }
    if ff != 0 {
        emit_ff(g);
    }
    if to >= 0i32 || load != 0 {
        if RV32REC_F3 != 0 && load == 0 && to > i as i32 + 1i32 {
            jk_arrive(g, to);
        }
        j = if load != 0 {
            slot_load_next(g, b, slot, target)
        } else {
            exit_if_due(g, target, 0i32)
        };
        if !j.is_null() {
            (*b).fix[(*b).nfix as usize].site = j;
            let previous57 = (*b).nfix;
            (*b).nfix = (*b).nfix.wrapping_add(1);
            (*b).fix[previous57 as usize].to = to as u32;
            edge_note(g, b, i, to);
            if load == 0 && to > i as i32 + 1i32 {
                pj_arrive(g, to);
            }
        }
        plan_note_t(
            i,
            if load == 0 {
                GuestLocation::PN_NONE.0 as i32
            } else if !j.is_null() {
                GuestLocation::PN_EARLY.0 as i32
            } else {
                GuestLocation::PN_EXIT.0 as i32
            },
        );
    } else {
        exit_slot(g, target, 1i32);
    }
    if !nt.is_null() {
        patch(nt, (*g).p);
        pool_restore(g, &raw mut ps);
        j = if load != 0 {
            slot_load_next(g, b, slot, next)
        } else {
            exit_if_due(g, next, 1i32)
        };
        if !j.is_null() {
            patch(j, (*g).p);
        }
        plan_note_nt(
            i,
            if load == 0 {
                GuestLocation::PN_NONE.0 as i32
            } else if !j.is_null() {
                GuestLocation::PN_EARLY.0 as i32
            } else {
                GuestLocation::PN_EXIT.0 as i32
            },
        );
    }
    pool_save(g, &raw mut fall_ps);
}
unsafe fn jlook_body(
    mut g: *mut Generator,
    mut env: *const rv32rec_env,
    mut miss: *mut *mut u8,
    mut live: i32,
) -> u32 {
    let mut n: u32 = 0u32;
    let mut seg: *mut u8 = core::ptr::null_mut();
    let mut kseg0: *mut u8 = core::ptr::null_mut();
    emit(
        g,
        0x80800000_u32 & 0xfffff000u32 | ((Register::T1.0 as i32) << 7i32) as u32 | 0x37u32,
    );
    kseg0 = (*g).p;
    emit(
        g,
        b_type(0i32, Register::T1.0 as i32, Register::S2.0 as i32, 4u32),
    );
    emit(
        g,
        i_type(
            29i32,
            Register::S2.0 as i32,
            5u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    seg = (*g).p;
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 0u32),
    );
    emit(
        g,
        i_type(
            1i32,
            Register::T0.0 as i32,
            5u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            2i32,
            Register::X0.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    let previous7 = n;
    n = n.wrapping_add(1);
    *miss.offset(previous7 as isize) = (*g).p;
    emit(
        g,
        b_type(0i32, Register::T1.0 as i32, Register::T0.0 as i32, 1u32),
    );
    patch(seg, (*g).p);
    emit(
        g,
        i_type(
            3i32,
            Register::S2.0 as i32,
            1u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            3i32,
            Register::T0.0 as i32,
            5u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        0x800000i32 as u32 & 0xfffff000u32 | ((Register::T1.0 as i32) << 7i32) as u32 | 0x37u32,
    );
    let previous8 = n;
    n = n.wrapping_add(1);
    *miss.offset(previous8 as isize) = (*g).p;
    emit(
        g,
        b_type(0i32, Register::T1.0 as i32, Register::T0.0 as i32, 7u32),
    );
    patch(kseg0, (*g).p);
    emit(
        g,
        i_type(
            11i32,
            Register::S2.0 as i32,
            1u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            13i32,
            Register::T0.0 as i32,
            5u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            0xc0i32 / 4i32,
            Register::X0.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    let previous9 = n;
    n = n.wrapping_add(1);
    *miss.offset(previous9 as isize) = (*g).p;
    emit(
        g,
        b_type(0i32, Register::T0.0 as i32, Register::T1.0 as i32, 7u32),
    );
    if live != 0 {
        emit(
            g,
            i_type(
                828usize as i32 + 64i32 + sp_push,
                Register::S0.0 as i32,
                2u32,
                Register::T1.0 as i32,
                0x3u32,
            ),
        );
    } else {
        li(g, Register::T1.0 as i32, (*env).bios_check);
    }
    let previous10 = n;
    n = n.wrapping_add(1);
    *miss.offset(previous10 as isize) = (*g).p;
    emit(
        g,
        b_type(0i32, Register::T1.0 as i32, Register::S2.0 as i32, 0u32),
    );
    li(g, Register::T1.0 as i32, (*env).blocks as u32);
    emit(
        g,
        r_type(
            0x10u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            4u32,
            Register::T1.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            0i32,
            Register::T1.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    let previous11 = n;
    n = n.wrapping_add(1);
    *miss.offset(previous11 as isize) = (*g).p;
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 0u32),
    );
    emit(
        g,
        i_type(
            -16i32,
            Register::T1.0 as i32,
            2u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    let previous12 = n;
    n = n.wrapping_add(1);
    *miss.offset(previous12 as isize) = (*g).p;
    emit(
        g,
        b_type(0i32, Register::S2.0 as i32, Register::T0.0 as i32, 1u32),
    );
    emit(
        g,
        i_type(
            12i32 - 16i32,
            Register::T1.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    n
}
unsafe fn emit_jump_reg(
    mut g: *mut Generator,
    mut b: *mut block,
    mut i: u32,
    mut code: u32,
    mut slot: u32,
    mut pending: u32,
) {
    let mut rd: u32 = code >> 11i32 & 31u32;
    let mut pc: u32 = (*b).pc.wrapping_add((4u32).wrapping_mul(i));
    let mut rt: u32 = 0;
    let mut kind_0: i32 = slot_kind((*g).env, slot);
    let mut ret: i32 = 0;
    let mut br: slot_branch = slot_branch {
        code: 0,
        pc: 0,
        target: 0,
        x: 0,
        y: 0,
        reg: 0,
    };
    let mut miss: [*mut u8; 6] = [core::ptr::null_mut(); 6];
    let mut way: [*mut u8; 2] = [core::ptr::null_mut(); 2];
    let mut way_j: [*mut u8; 2] = [core::ptr::null_mut(); 2];
    let mut gate: *mut u8 = core::ptr::null_mut();
    let mut n: u32 = 0u32;
    let mut ways: u32 = 0u32;
    ret = if code & 0x3fu32 == 0x8u32 {
        (rv32rec_reason::RV32REC_X_JUMP.0 as i32) << 1i32 | 1i32
    } else {
        (rv32rec_reason::RV32REC_X_JUMPL.0 as i32) << 1i32 | 1i32
    };
    cache_begin(g);
    emit(
        g,
        i_type(
            -4i32,
            get(g, (code >> 21i32 & 31u32) as i32, Register::S2.0 as i32),
            7u32,
            Register::S2.0 as i32,
            0x13u32,
        ),
    );
    pend_commit(g, &raw mut (*g).cur);
    (*g).cur.reg = 0u8;
    if (*g).r#dyn != 0 {
        dyn_slot_step(g);
        rv32rec_dyn = 0u8;
        (*g).r#dyn = rv32rec_dyn;
    }
    if code & 0x3fu32 == 0x9u32 && rd != 0 {
        put_const(g, rd as i32, pc.wrapping_add(8u32));
    }
    br.code = code;
    br.pc = pc;
    br.target = 0u32;
    br.y = Register::X0.0 as i32 as i8;
    br.x = br.y;
    br.reg = 1u8;
    t1_slot_store = 0i32;
    pending = emit_slot(
        g,
        pc.wrapping_add(4u32),
        slot,
        kind_0,
        pending.wrapping_add(1u32),
        &raw mut br,
    );
    flush_cycles(g, pending);
    flush_main(g);
    if kind_0 == PlanFlags::SLOT_STORE.0 as i32 && t1_slot_store == 0 {
        slot_store_exit(
            g,
            1i32,
            0u32,
            0u32,
            1i32,
            ret,
            0u32,
            Register::X0.0 as i32,
            Register::X0.0 as i32,
        );
    }
    emit(
        g,
        s_type(
            520i32 + 64i32 + sp_push,
            Register::S2.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    rt = slot_load_reg(kind_0, slot);
    if rt != 0 {
        slot_load_pending(g, rt);
        leave_note(
            PcMode::RV32_PC_SET.0 as i32,
            0u32,
            0u32,
            HostEffect::RV32_FX_HOST.0 as i32,
            rt as i32,
            ret,
            0i32,
        );
        exit_now(g, ret);
        return;
    }
    if (*g).step != 0 {
        leave_note(
            PcMode::RV32_PC_SET.0 as i32,
            0u32,
            0u32,
            HostEffect::RV32_FX_HOST.0 as i32,
            0i32,
            ret,
            0i32,
        );
        exit_now(g, ret);
        return;
    }
    if (*(*g).env).jrc_any as i32 != 0 || code & 0x3fu32 == 0x8u32 && code >> 21i32 & 31u32 == 31u32
    {
        ways = (if ((*(*g).env).jrc_ways as i32) < 2i32 {
            (*(*g).env).jrc_ways as i32
        } else {
            2i32
        }) as u32;
    }
    if ways != 0
        && ((*g).end.is_null()
            || ((*g).end.offset_from((*g).p) as usize)
                < (RV32REC_INSN_ROOM as usize)
                    .wrapping_add(24usize.wrapping_mul(ways as usize).wrapping_add(50usize))
                    .wrapping_add((EXIT_BYTES as usize).wrapping_mul((*b).nfix as usize))
                    .wrapping_add(TRAP_BYTES.wrapping_mul((*g).ntrap as usize))
                    .wrapping_add(SLOW_BYTES.wrapping_mul((*g).nslow as usize))
                    .wrapping_add((DUE_BYTES as usize).wrapping_mul((*g).ndue as usize))
                    .wrapping_add((SEL_BYTES as usize).wrapping_mul((*g).nsel as usize)))
    {
        rv32rec_room_short =
            (rv32rec_room_short as i32 | (ways != 0 && !(*g).end.is_null()) as i32) as u8;
        ways = 0u32;
    }
    let mut k: u32 = 0u32;
    while k < ways {
        let mut br_0: *mut u8 = core::ptr::null_mut();
        way[k as usize] = (*g).p;
        emit32(
            g,
            0i32 as u32 & 0xfffff000u32 | ((Register::T0.0 as i32) << 7i32) as u32 | 0x37u32,
        );
        emit32(
            g,
            i_type(
                1i32,
                Register::T0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
        br_0 = (*g).p;
        emit32(
            g,
            b_type(0i32, Register::T0.0 as i32, Register::S2.0 as i32, 1u32),
        );
        emit32(
            g,
            i_type(
                0i32,
                Register::X0.0 as i32,
                0u32,
                Register::X0.0 as i32,
                0x13u32,
            ),
        );
        emit32(
            g,
            i_type(
                0i32,
                Register::X0.0 as i32,
                0u32,
                Register::X0.0 as i32,
                0x13u32,
            ),
        );
        way_j[k as usize] = (*g).p;
        emit(g, j_type(0i32, Register::X0.0 as i32));
        patch(br_0, (*g).p);
        k = k.wrapping_add(1);
    }
    let mut k_0: u32 = 0u32;
    while k_0 < ways {
        patch(way_j[k_0 as usize], (*g).p);
        k_0 = k_0.wrapping_add(1);
    }
    if (*(*g).env).jlook != 0 {
        call_to(g, rv32_call::RV32_CALL_JLOOK.0 as i32, (*(*g).env).jlook);
        let previous51 = n;
        n = n.wrapping_add(1);
        miss[previous51 as usize] = (*g).p;
        emit(
            g,
            b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 0u32),
        );
    } else {
        n = jlook_body(g, (*g).env, &raw mut miss as *mut *mut u8, 0i32);
    }
    leave_note(
        PcMode::RV32_PC_SET.0 as i32,
        0u32,
        0u32,
        HostEffect::RV32_FX_HOST.0 as i32,
        0i32,
        ret,
        1i32,
    );
    if ways != 0 {
        gate = (*g).p;
        emit32(g, j_type(0i32, Register::X0.0 as i32));
    }
    emit(
        g,
        i_type(
            0i32,
            Register::T1.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    while n != 0 {
        n = n.wrapping_sub(1);
        patch(miss[n as usize], (*g).p);
    }
    leave_note(
        PcMode::RV32_PC_SET.0 as i32,
        0u32,
        0u32,
        HostEffect::RV32_FX_HOST.0 as i32,
        0i32,
        ret,
        0i32,
    );
    exit_now(g, ret);
    if ways != 0 {
        let mut e: *const rv32rec_env = (*g).env;
        let mut d: rv32rec_jrc = rv32rec_jrc {
            pc: (*b).pc,
            way: [0; 2],
            gate: 0,
            ways: ways as u8,
            filled: 0,
        };
        let mut at: *mut u8 = core::ptr::null_mut();
        let mut desc: *mut u8 = core::ptr::null_mut();
        let mut addr: u32 = 0;
        let mut lo: i32 = 0;
        if emit_over == 0 {
            write32(
                gate,
                j_type((*g).p.offset_from(gate) as i32, Register::X0.0 as i32),
            );
        }
        li(g, Register::T0.0 as i32, (*e).jrc_site as u32);
        at = (*g).p;
        emit32(
            g,
            0i32 as u32 & 0xfffff000u32 | ((Register::T1.0 as i32) << 7i32) as u32 | 0x37u32,
        );
        emit32(
            g,
            i_type(
                0i32,
                Register::T1.0 as i32,
                0u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            s_type(0i32, Register::T1.0 as i32, Register::T0.0 as i32, 2u32),
        );
        leave_note(
            PcMode::RV32_PC_SET.0 as i32,
            0u32,
            0u32,
            HostEffect::RV32_FX_HOST.0 as i32,
            0i32,
            ret,
            0i32,
        );
        exit_now(g, ret);
        if (*g).p as usize & 2usize != 0 {
            emit16(g, C_NOP as u16);
        }
        desc = (*g).p;
        let mut k_1: u32 = 0u32;
        while k_1 < ways {
            d.way[k_1 as usize] = desc.offset_from(way[k_1 as usize]) as u16;
            k_1 = k_1.wrapping_add(1);
        }
        d.gate = desc.offset_from(gate) as u16;
        if emit_room(
            g,
            core::mem::size_of::<rv32rec_jrc>().wrapping_add(3usize) & !(3usize),
        ) != 0
        {
            memcpy(
                desc as *mut c_void,
                &raw mut d as *const c_void,
                core::mem::size_of::<rv32rec_jrc>(),
            );
        }
        (*g).p = (*g)
            .p
            .offset((core::mem::size_of::<rv32rec_jrc>().wrapping_add(3usize) & !3usize) as isize);
        addr = (*e)
            .code_seen
            .wrapping_add((desc as usize as usize).wrapping_sub((*e).code_host) as u32)
            as u32;
        lo = (addr << 20i32) as i32 >> 20i32;
        if emit_over == 0 {
            write32(
                at,
                addr.wrapping_sub(lo as u32) & 0xfffff000u32
                    | ((Register::T1.0 as i32) << 7i32) as u32
                    | 0x37u32,
            );
            write32(
                at.offset(4i32 as isize),
                i_type(
                    lo,
                    Register::T1.0 as i32,
                    0u32,
                    Register::T1.0 as i32,
                    0x13u32,
                ),
            );
        }
    }
}
unsafe fn native_dest(mut code: u32) -> u32 {
    let mut op: Op = Op {
        reads: 0,
        writes: 0,
        legacy_uses: 0,
        effect: 0,
        kind: 0,
        width: 0,
    };
    rv32rec_decode(code, &raw mut op);
    op.writes = op.writes as u64 & RV32_GPRS;
    (if op.writes != 0 {
        op.writes.trailing_zeros() as i32
    } else {
        0i32
    }) as u32
}
unsafe fn load_done(mut g: *mut Generator, mut rt: u32, mut dep: i32) {
    if dep != 0 {
        pend_new(g, rt);
    } else if rt != 0 && (*g).ld_in as i32 != 0 {
        put(g, rt as i32, (*g).ld_in as i32);
    } else if rt != 0 {
        put_new(g, rt as i32, Register::A0.0 as i32);
    }
    (*g).ld_in = 0u8;
    (*g).ld_to = (*g).ld_in;
    pend_done(g, rt);
}
unsafe fn leave_pending(mut g: *mut Generator, mut target: u32, mut ret: i32) {
    pend_publish(g, &raw mut (*g).ready, 0i32);
    pend_publish(g, &raw mut (*g).delayed, 1i32);
    exit_pc(g, target, ret, (*g).delayed.reg as i32);
    leave_ready((*g).ready.reg as i32);
    (*g).delayed.reg = 0u8;
    (*g).ready.reg = (*g).delayed.reg;
}
unsafe fn step_insn(
    mut g: *mut Generator,
    mut b: *mut block,
    mut pc: u32,
    mut src: *const u32,
    mut count: u32,
    mut words: *mut u32,
) -> i32 {
    let mut env: *const rv32rec_env = (*g).env;
    let mut code: u32 = *src.offset(0isize);
    let mut rt: u32 = code >> 16i32 & 31u32;
    let mut target: u32 = 0;
    let mut st: rv32_site = rv32_site {
        pc: 0,
        pending: 0,
        phase: 0,
        bd: 0,
        fixed: 0,
        dload: 0,
        dword: 0,
        ddyn: 0,
        cached: [0; 8],
        dirty: 0,
        busy: 0,
        busy_lat: 0,
        busy_chk: 0,
        busy_n: 0,
    };
    let mut n: i32 = 0;
    let mut load: i32 = 0i32;
    (*g).at.pc = pc;
    (*g).at.bd = 0u8;
    *words = 1u32;
    if classify(code).0 == kind::K_NATIVE.0 {
        site_here(g, &raw mut st, 0u32, CallPhase::RV32_PH_DURING.0 as i32);
        emit_native(g, code, &raw mut st, core::ptr::null::<slot_branch>());
        dyn_cancel(g, native_dest(code));
    } else if (*env).precise == 0 && load_index(code) >= 0i32 {
        emit_load(g, code, 1u32);
        dyn_load(g, rt);
        load = (rt != 0u32) as i32;
    } else if (*env).precise == 0 && is_partial(code) != 0 {
        emit_partial(g, code, 1u32);
        dyn_load(g, rt);
        load = (rt != 0u32) as i32;
    } else if (*env).precise == 0 && (*env).cu2 as i32 != 0 && {
        n = cop2_index(code) + 1i32;
        n != 0
    } {
        emit_cop2(g, code, 1u32);
        if n <= 2i32 {
            dyn_load(g, rt);
            load = (rt != 0u32) as i32;
        }
    } else if (*env).precise == 0 && (*env).cu2 as i32 != 0 && is_gte(code) != 0 {
        emit_gte(g, code, 1u32, 0u32);
    } else if (*env).precise == 0 && cop2_mem_index(code) >= 0i32 {
        emit_cop2_mem(g, code, 1u32, 0i32, pc.wrapping_add(4u32));
    } else if is_mthilo(code) != 0 {
        emit_mthilo(g, code);
    } else {
        n = muldiv_index(code) + 1i32;
        if n != 0 {
            emit_muldiv(g, code, 1u32);
            rt = code >> 11i32 & 31u32;
            if n <= 2i32 && rt != 0 {
                put(g, rt as i32, Register::A0.0 as i32);
                dyn_cancel(g, rt);
            }
        } else if (*env).precise == 0 && store_index(code) >= 0i32 {
            emit_store(g, code, 1u32, 0i32, pc.wrapping_add(4u32));
        } else if (*env).precise == 0 && store_partial_index(code) >= 0i32 {
            emit_store_partial(g, code, 1u32, 0i32, pc.wrapping_add(4u32));
        } else if count >= 2u32
            && branch_target(code, pc, &raw mut target) != 0
            && slot_kind(env, *src.offset(1isize)) != PlanFlags::SLOT_NONE.0 as i32
        {
            emit_branch(g, b, 0u32, code, *src.offset(1isize), 0u32);
            exit_slot(g, pc.wrapping_add(8u32), 1i32);
            *words = 2u32;
            return 1i32;
        } else if count >= 2u32
            && (*env).precise == 0
            && code >> 26i32 == 0u32
            && code & 0x3eu32 == 0x8u32
            && slot_kind(env, *src.offset(1isize)) != PlanFlags::SLOT_NONE.0 as i32
        {
            emit_jump_reg(g, b, 0u32, code, *src.offset(1isize), 0u32);
            *words = 2u32;
            return 1i32;
        } else {
            return 0i32;
        }
    }
    flush_cycles(g, 1u32);
    if !(*g).exits.is_null() && load == 0 && pc.wrapping_add(4u32) != (*env).bios_check {
        step_link(g, pc.wrapping_add(4u32));
    }
    exit_pc(
        g,
        pc.wrapping_add(4u32),
        (rv32rec_reason::RV32REC_X_CUT.0 as i32) << 1i32,
        0i32,
    );
    1i32
}
unsafe fn emit_resident(mut g: *mut Generator, mut pc: u32) {
    let mut slow: *mut u8 = core::ptr::null_mut();
    li(g, Register::A1.0 as i32, pc);
    call_to(
        g,
        rv32_call::RV32_CALL_RESIDENT.0 as i32,
        (*(*g).env).resident,
    );
    slow = (*g).p;
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, Register::A0.0 as i32, 0u32),
    );
    exit_slot(g, pc.wrapping_add(4u32), 0i32);
    patch(slow, (*g).p);
}
#[unsafe(link_section = ".bss.psram")]
static mut plan: [plan_insn; 128] = [plan_insn {
    op: 0,
    kind: 0,
    target: 0,
    early: 0,
    dep: 0,
    seen: 0,
    kconst: 0,
    kaddr: 0,
    klow: 0,
}; 128];
#[unsafe(link_section = ".bss.psram")]
static mut plan_op: [Op; 128] = [Op {
    reads: 0,
    writes: 0,
    legacy_uses: 0,
    effect: 0,
    kind: 0,
    width: 0,
}; 128];
static mut plan_dn: u32 = 0;
unsafe fn plan_op_at(mut src: *const u32, mut i: u32) -> *const Op {
    while plan_dn <= i {
        rv32rec_decode(
            *src.offset(plan_dn as isize),
            (&raw mut plan_op as *mut Op).offset(plan_dn as isize),
        );
        plan_dn = plan_dn.wrapping_add(1);
    }
    (&raw mut plan_op as *mut Op).offset(i as isize)
}
unsafe fn slot_op(
    mut g: *const Generator,
    mut b: *const block,
    mut i: u32,
    mut slot: u32,
    mut op: *mut Op,
) -> *const Op {
    if (*g).step == 0
        && plan_pc == (*b).pc
        && i.wrapping_add(1u32) < plan_n
        && *(*b).src.offset(i.wrapping_add(1u32) as isize) == slot
    {
        return plan_op_at((*b).src, i.wrapping_add(1u32));
    }
    rv32rec_decode(slot, op);
    op
}
static mut plan_pc: u32 = 0;
static mut plan_n: u32 = 0;
unsafe fn const_addr(mut g: *const Generator, mut addr: *mut u32) -> i32 {
    let mut i: u32 = (*g).at.pc.wrapping_sub(plan_pc).wrapping_div(4u32);
    if i >= plan_n || plan[i as usize].kconst == 0 {
        return 0i32;
    }
    *addr = plan[i as usize].kaddr;
    1i32
}
unsafe fn low_zeros(mut x: u32) -> u32 {
    (if x & 1u32 != 0 {
        0i32
    } else if x & 2u32 != 0 {
        1i32
    } else {
        2i32
    }) as u32
}
unsafe fn base_low(mut g: *const Generator) -> u32 {
    let mut i: u32 = (*g).at.pc.wrapping_sub(plan_pc).wrapping_div(4u32);
    return (if i < plan_n {
        plan[i as usize].klow as i32
    } else {
        0i32
    }) as u32;
}
unsafe fn addr_low(mut g: *const Generator, mut code: u32) -> u32 {
    let mut b: u32 = base_low(g);
    let mut d: u32 = low_zeros(code);
    if b < d { b } else { d }
}
unsafe fn plan_note_nt(mut i: u32, mut how: i32) {}
unsafe fn plan_note_t(mut i: u32, mut how: i32) {}
unsafe fn plan_alu(
    mut code: u32,
    mut pc: u32,
    mut known: *const u8,
    mut val: *const u32,
    mut out: *mut u32,
) -> i32 {
    let mut rs: u32 = code >> 21i32 & 31u32;
    let mut rt: u32 = code >> 16i32 & 31u32;
    let mut a: u32 = *val.offset(rs as isize);
    let mut b: u32 = *val.offset(rt as isize);
    let mut imm: u32 = code as i16 as i32 as u32;
    let mut sh: u32 = code >> 6i32 & 31u32;
    match code >> 26i32 {
        0 => {
            match code & 63u32 {
                0 => {
                    if *known.offset(rt as isize) == 0 {
                        return 0i32;
                    }
                    *out = b << sh;
                    return 1i32;
                }
                0x2 => {
                    if *known.offset(rt as isize) == 0 {
                        return 0i32;
                    }
                    *out = b >> sh;
                    return 1i32;
                }
                0x3 => {
                    if *known.offset(rt as isize) == 0 {
                        return 0i32;
                    }
                    *out = (b as i32 >> sh) as u32;
                    return 1i32;
                }
                0x9 => {
                    *out = pc.wrapping_add(8u32);
                    return 1i32;
                }
                _ => {}
            }
            if *known.offset(rs as isize) == 0 || *known.offset(rt as isize) == 0 {
                return 0i32;
            }
            match code & 63u32 {
                0x4 => {
                    *out = b << (a & 31u32);
                    return 1i32;
                }
                0x6 => {
                    *out = b >> (a & 31u32);
                    return 1i32;
                }
                0x7 => {
                    *out = (b as i32 >> (a & 31u32)) as u32;
                    return 1i32;
                }
                0x21 => {
                    *out = a.wrapping_add(b);
                    return 1i32;
                }
                0x23 => {
                    *out = a.wrapping_sub(b);
                    return 1i32;
                }
                0x24 => {
                    *out = a & b;
                    return 1i32;
                }
                0x25 => {
                    *out = a | b;
                    return 1i32;
                }
                0x26 => {
                    *out = a ^ b;
                    return 1i32;
                }
                0x27 => {
                    *out = !(a | b);
                    return 1i32;
                }
                0x2a => {
                    *out = ((a as i32) < b as i32) as i32 as u32;
                    return 1i32;
                }
                0x2b => {
                    *out = (a < b) as i32 as u32;
                    return 1i32;
                }
                _ => {}
            }
            return 0i32;
        }
        0x1 | 0x3 => {
            *out = pc.wrapping_add(8u32);
            return 1i32;
        }
        0xf => {
            *out = code << 16i32;
            return 1i32;
        }
        _ => {}
    }
    if *known.offset(rs as isize) == 0 {
        return 0i32;
    }
    match code >> 26i32 {
        0x9 => {
            *out = a.wrapping_add(imm);
            return 1i32;
        }
        0xa => {
            *out = ((a as i32) < imm as i32) as i32 as u32;
            return 1i32;
        }
        0xb => {
            *out = (a < imm) as i32 as u32;
            return 1i32;
        }
        0xc => {
            *out = a & (code & 0xffffu32);
            return 1i32;
        }
        0xd => {
            *out = a | code & 0xffffu32;
            return 1i32;
        }
        0xe => {
            *out = a ^ code & 0xffffu32;
            return 1i32;
        }
        _ => {}
    }
    0i32
}
unsafe fn plan_width(mut code: u32, mut store: *mut i32) -> u32 {
    *store = 0i32;
    match code >> 26i32 {
        0x20 | 0x24 => return 1u32,
        0x21 | 0x25 => return 2u32,
        0x22 | 0x23 | 0x26 | 0x32 => return 4u32,
        0x28 => {
            *store = 1i32;
            return 1u32;
        }
        0x29 => {
            *store = 1i32;
            return 2u32;
        }
        0x2a | 0x2b | 0x2e | 0x3a => {
            *store = 1i32;
            return 4u32;
        }
        _ => {}
    }
    0u32
}
unsafe fn plan_low(mut code: u32, mut low: *const u8) -> u32 {
    let mut a: u32 = *low.offset((code >> 21i32 & 31u32) as isize) as u32;
    let mut b: u32 = *low.offset((code >> 16i32 & 31u32) as isize) as u32;
    let mut imm: u32 = low_zeros(code);
    let mut sh: u32 = code >> 6i32 & 31u32;
    match code >> 26i32 {
        0 => {
            match code & 63u32 {
                0 => {
                    return if b.wrapping_add(sh) < 2u32 {
                        b.wrapping_add(sh)
                    } else {
                        2u32
                    };
                }
                0x21 | 0x23 | 0x25 | 0x26 => return if a < b { a } else { b },
                0x24 => return if a > b { a } else { b },
                _ => {}
            }
            return 0u32;
        }
        0x9 | 0xd | 0xe => return if a < imm { a } else { imm },
        0xc => return if a > imm { a } else { imm },
        _ => {}
    }
    0u32
}
unsafe fn plan_const(
    mut pi: *mut plan_insn,
    mut code: u32,
    mut op: *const Op,
    mut pc: u32,
    mut known: *mut u8,
    mut val: *mut u32,
    mut low: *mut u8,
) {
    let mut base: u32 = code >> 21i32 & 31u32;
    let mut w: u32 = 0;
    let mut v: u32 = 0u32;
    let mut store: i32 = 0;
    (*pi).kconst = (plan_width(code, &raw mut store) != 0
        && *known.offset(base as isize) as i32 != 0) as i32 as u8;
    (*pi).kaddr = (*val.offset(base as isize)).wrapping_add(code as i16 as i32 as u32);
    (*pi).klow = *low.offset(base as isize);
    w = (if (*op).writes & RV32_GPRS != 0 {
        ((*op).writes & RV32_GPRS).trailing_zeros() as i32
    } else {
        0i32
    }) as u32;
    if w != 0 {
        *known.offset(w as isize) = plan_alu(code, pc, known, val, &raw mut v) as u8;
        *low.offset(w as isize) = (if *known.offset(w as isize) as i32 != 0 {
            low_zeros(v)
        } else {
            plan_low(code, low)
        }) as u8;
        *val.offset(w as isize) = v;
    }
}
unsafe fn t1_failed(mut env: *const rv32rec_env, mut block: u32, mut at: u32) -> i32 {
    let mut e: *const rv32rec_t1_no = core::ptr::null::<rv32rec_t1_no>();
    if (*env).t1_no == 0 {
        return 0i32;
    }
    e = ((*env).t1_no as *const rv32rec_t1_no).offset(
        (((block >> 2i32).wrapping_mul(0x9e3779b1u32) >> 24i32 ^ at >> 2i32)
            & (RV32REC_T1_NO - 1i32) as u32) as isize,
    );
    ((*e).block == block && (*e).at == at) as i32
}
unsafe fn t1_base(mut b: *const block, mut a: u32) -> u32 {
    if t1_pre[a as usize] as i32 != 0 {
        (t1_pre[a as usize] as u32).wrapping_sub(1u32)
    } else {
        *(*b).src.offset(a as isize) >> 21i32 & 31u32
    }
}
unsafe fn t1_slot(
    mut env: *const rv32rec_env,
    mut b: *const block,
    mut i: u32,
    mut live: *mut u32,
    mut alive: *mut i16,
    mut written: u32,
) {
    let mut pi: *const plan_insn = (&raw mut plan as *mut plan_insn).offset(i as isize);
    let mut code: u32 = *(*b).src.offset(i as isize);
    let mut base: u32 = code >> 21i32 & 31u32;
    let mut st: i32 = ((*pi).op as i32 == plan_op_0::PO_STORE.0 as i32) as i32;
    let mut k: i32 = load_index(code);
    let mut a: i32 = 0;
    let mut w: u32 = if st != 0 {
        (1u32) << store_index(code)
    } else {
        (if k < 2i32 {
            1i32
        } else if k < 4i32 {
            2i32
        } else {
            4i32
        }) as u32
    };
    let mut d: i32 = code as i16 as i32;
    if (*pi).op as i32 != plan_op_0::PO_LOAD.0 as i32 && st == 0
        || (*pi).kconst as i32 != 0
        || base == 0
        || st != 0 && (*env).ram & 0xfffusize != 0
        || d < -2048i32
        || d + 4i32 > 2047i32
        || d as u32 & w.wrapping_sub(1u32) != 0
    {
        return;
    }
    a = if *live >> base & 1u32 != 0 {
        *alive.offset(base as isize) as i32
    } else {
        -1i32
    };
    if a == -1i32 && t1_f3 as i32 != 0 && i >= 1u32 {
        let mut lc: u32 = if i >= 2u32 {
            *(*b).src.offset(i.wrapping_sub(2u32) as isize)
        } else {
            0u32
        };
        if i >= 2u32 && lc >> 26i32 >= 32u32 && lc >> 26i32 <= 38u32
            || (*plan_op_at((*b).src, i.wrapping_sub(1u32))).writes as u32 >> base & 1u32 != 0
        {
            return;
        }
        if t1_failed(
            env,
            (*b).pc,
            (*b).pc
                .wrapping_add((4u32).wrapping_mul(i.wrapping_sub(1u32))),
        ) != 0
            || written >> base & 1u32 == 0 && t1_failed(env, (*b).pc, 2u32 | base << 2i32) != 0
        {
            return;
        }
        a = i.wrapping_sub(1u32) as i32;
        *live = (*live | (1u32) << base) as u32;
        *alive.offset(base as isize) = a as i16;
        t1_pre[a as usize] = base.wrapping_add(1u32) as u8;
        t1_cnt[a as usize] = 0u16;
        t1_st[a as usize] = st as u8;
        t1_lo[a as usize] = d as i16;
        t1_hi[a as usize] = (d as u32).wrapping_add(w) as i16;
        t1_wmax[a as usize] = w as u8;
    }
    if a < 0i32 {
        return;
    }
    t1_role[i as usize] = 2u8;
    t1_of[i as usize] = a as u16;
    t1_cnt[a as usize] = t1_cnt[a as usize].wrapping_add(1);
    t1_st[a as usize] = (t1_st[a as usize] as i32 | st) as u8;
    if d < t1_lo[a as usize] as i32 {
        t1_lo[a as usize] = d as i16;
    }
    if d + w as i32 > t1_hi[a as usize] as i32 {
        t1_hi[a as usize] = (d as u32).wrapping_add(w) as i16;
    }
    if w > t1_wmax[a as usize] as u32 {
        t1_wmax[a as usize] = w as u8;
    }
}
unsafe fn t1_scan(mut env: *const rv32rec_env, mut b: *const block, mut keep: i32) {
    let mut alive: [i16; 32] = [0; 32];
    let mut live: u32 = 0u32;
    let mut written: u32 = 0u32;
    let mut i: u32 = 0;
    #[unsafe(link_section = ".bss.psram")]
    static mut tl: [u32; 128] = [0; 128];
    #[unsafe(link_section = ".bss.psram")]
    static mut ta: [[i8; 32]; 128] = [[0; 32]; 128];
    #[unsafe(link_section = ".bss.psram")]
    static mut tn: [u8; 128] = [0; 128];
    #[unsafe(link_section = ".bss.psram")]
    static mut tneed: [u8; 128] = [0; 128];
    #[unsafe(link_section = ".bss.psram")]
    static mut tback: [u8; 128] = [0; 128];
    let mut tg: u32 = 0;
    let mut to: i32 = 0;
    i = 0u32;
    while i < 32u32 {
        alive[i as usize] = -1_i16;
        i = i.wrapping_add(1);
    }
    i = 0u32;
    while t1_f3 as i32 != 0 && i < plan_n {
        tback[i as usize] = 0u8;
        tneed[i as usize] = tback[i as usize];
        tn[i as usize] = tneed[i as usize];
        i = i.wrapping_add(1);
    }
    i = 0u32;
    while t1_f3 as i32 != 0 && i < plan_n {
        if branch_target(
            *(*b).src.offset(i as isize),
            (*b).pc.wrapping_add((4u32).wrapping_mul(i)),
            &raw mut tg,
        ) != 0
            && {
                to = block_index(b, tg);
                to >= 0i32
            }
        {
            if to as u32 > i.wrapping_add(1u32) {
                tneed[to as usize] = tneed[to as usize].wrapping_add(1);
            } else {
                tback[to as usize] = 1u8;
            }
        }
        i = i.wrapping_add(1);
    }
    i = 0u32;
    while i < plan_n {
        let mut pi: *const plan_insn = (&raw mut plan as *mut plan_insn).offset(i as isize);
        let mut code: u32 = *(*b).src.offset(i as isize);
        let mut base: u32 = code >> 21i32 & 31u32;
        let mut c2: i32 = ((*pi).op as i32 == plan_op_0::PO_COP2_MEM.0 as i32) as i32;
        let mut st: i32 = ((*pi).op as i32 == plan_op_0::PO_STORE.0 as i32
            || c2 != 0 && cop2_mem_index(code) != 0) as i32;
        t1_role[i as usize] = 0u8;
        if (*pi).target != 0 {
            if t1_f3 as i32 != 0
                && keep != 0
                && tback[i as usize] == 0
                && tn[i as usize] as i32 != 0
                && tn[i as usize] as i32 == tneed[i as usize] as i32
            {
                live &= tl[i as usize];
                let mut m: u32 = live;
                while m != 0 {
                    if alive[m.trailing_zeros() as i32 as usize] as i32
                        != ta[i as usize][m.trailing_zeros() as i32 as usize] as i32
                    {
                        live &= !(m & m.wrapping_neg());
                    }
                    m &= m.wrapping_sub(1u32);
                }
            } else {
                live = 0u32;
            }
        }
        if c2 != 0
            && cop2_inline(
                if st != 0 { 0i32 } else { 2i32 },
                (code >> 16i32 & 31u32) as i32,
            ) == 0
        {
            c2 = 0i32;
        }
        if ((*pi).op as i32 == plan_op_0::PO_LOAD.0 as i32
            || (*pi).op as i32 == plan_op_0::PO_STORE.0 as i32
            || c2 != 0)
            && (st == 0 || (*env).ram & 0xfffusize == 0)
            && base != 0
            && (*pi).kconst == 0
        {
            let mut d: i32 = code as i16 as i32;
            let mut k: i32 = load_index(code);
            let mut a: i32 = if live >> base & 1u32 != 0 {
                alive[base as usize] as i32
            } else {
                -1i32
            };
            let mut w: u32 = if c2 != 0 {
                4u32
            } else if st != 0 {
                (1u32) << store_index(code)
            } else {
                (if k < 2i32 {
                    1i32
                } else if k < 4i32 {
                    2i32
                } else {
                    4i32
                }) as u32
            };
            if !(d < -2048i32 || d + 4i32 > 2047i32 || d as u32 & w.wrapping_sub(1u32) != 0) {
                if a >= 0i32 {
                    t1_role[i as usize] = 2u8;
                    t1_of[i as usize] = a as u16;
                    t1_cnt[a as usize] = t1_cnt[a as usize].wrapping_add(1);
                    t1_st[a as usize] = (t1_st[a as usize] as i32 | st) as u8;
                    if d < t1_lo[a as usize] as i32 {
                        t1_lo[a as usize] = d as i16;
                    }
                    if d + w as i32 > t1_hi[a as usize] as i32 {
                        t1_hi[a as usize] = (d as u32).wrapping_add(w) as i16;
                    }
                    if w > t1_wmax[a as usize] as u32 {
                        t1_wmax[a as usize] = w as u8;
                    }
                } else if a == -1i32 {
                    live = (live | (1u32) << base) as u32;
                    if t1_failed(env, (*b).pc, (*b).pc.wrapping_add((4u32).wrapping_mul(i))) != 0
                        || written >> base & 1u32 == 0
                            && t1_failed(env, (*b).pc, 2u32 | base << 2i32) != 0
                    {
                        alive[base as usize] = -2_i16;
                    } else {
                        alive[base as usize] = i as i16;
                        t1_role[i as usize] = 1u8;
                        t1_cnt[i as usize] = 0u16;
                        t1_st[i as usize] = st as u8;
                        t1_lo[i as usize] = d as i16;
                        t1_hi[i as usize] = (d as u32).wrapping_add(w) as i16;
                        t1_wmax[i as usize] = w as u8;
                    }
                }
            }
        }
        let mut wr: u32 = (*plan_op_at((*b).src, i)).writes as u32;
        written |= wr;
        live &= !wr;
        if (*pi).op as i32 == plan_op_0::PO_BRANCH.0 as i32 && keep != 0 {
            let mut bi: u32 = i;
            if i.wrapping_add(1u32) < plan_n {
                i = i.wrapping_add(1);
                let mut wr_0: u32 = (*plan_op_at((*b).src, i)).writes as u32;
                t1_role[i as usize] = 0u8;
                t1_slot(
                    env,
                    b,
                    i,
                    &raw mut live,
                    &raw mut alive as *mut i16,
                    written,
                );
                written |= wr_0;
                live &= !wr_0;
            }
            if t1_f3 as i32 != 0
                && branch_target(
                    *(*b).src.offset(bi as isize),
                    (*b).pc.wrapping_add((4u32).wrapping_mul(bi)),
                    &raw mut tg,
                ) != 0
                && {
                    to = block_index(b, tg);
                    to > bi as i32 + 1i32
                }
            {
                if tn[to as usize] == 0 {
                    tl[to as usize] = live;
                    let mut m_0: u32 = live;
                    while m_0 != 0 {
                        ta[to as usize][m_0.trailing_zeros() as i32 as usize] =
                            alive[m_0.trailing_zeros() as i32 as usize] as i8;
                        m_0 &= m_0.wrapping_sub(1u32);
                    }
                } else {
                    tl[to as usize] &= live;
                    let mut m_1: u32 = tl[to as usize];
                    while m_1 != 0 {
                        if ta[to as usize][m_1.trailing_zeros() as i32 as usize] as i32
                            != alive[m_1.trailing_zeros() as i32 as usize] as i32
                        {
                            tl[to as usize] &= !(m_1 & m_1.wrapping_neg());
                        }
                        m_1 &= m_1.wrapping_sub(1u32);
                    }
                }
                tn[to as usize] = tn[to as usize].wrapping_add(1);
            }
        } else if (*pi).op as i32 == plan_op_0::PO_BRANCH.0 as i32
            || (*pi).op as i32 == plan_op_0::PO_JUMP_REG.0 as i32
            || (*pi).op as i32 == plan_op_0::PO_REQUEST.0 as i32
            || RV32REC_F2 == 0
                && ((*pi).op as i32 == plan_op_0::PO_GTE.0 as i32
                    || (*pi).op as i32 == plan_op_0::PO_COP2.0 as i32
                        && cop2_inline(cop2_index(code), (code >> 11i32 & 31u32) as i32) == 0)
        {
            if ((*pi).op as i32 == plan_op_0::PO_BRANCH.0 as i32
                || (*pi).op as i32 == plan_op_0::PO_JUMP_REG.0 as i32)
                && i.wrapping_add(1u32) < plan_n
            {
                i = i.wrapping_add(1);
                t1_role[i as usize] = 0u8;
                t1_slot(
                    env,
                    b,
                    i,
                    &raw mut live,
                    &raw mut alive as *mut i16,
                    written,
                );
            }
            live = 0u32;
        }
        i = i.wrapping_add(1);
    }
    i = 0u32;
    while i < plan_n {
        if t1_role[i as usize] as i32 == 1i32 && t1_cnt[i as usize] == 0 {
            t1_role[i as usize] = 0u8;
        }
        i = i.wrapping_add(1);
    }
}
unsafe fn alu_fold(mut code: u32, mut a: u32, mut b: u32, mut v: *mut u32) -> i32 {
    match code & 63u32 {
        0 => {
            *v = b << (code >> 6i32 & 31u32);
            return 1i32;
        }
        2 => {
            *v = b >> (code >> 6i32 & 31u32);
            return 1i32;
        }
        3 => {
            *v = (b as i32 >> (code >> 6i32 & 31u32)) as u32;
            return 1i32;
        }
        32 | 33 => {
            *v = a.wrapping_add(b);
            return 1i32;
        }
        34 | 35 => {
            *v = a.wrapping_sub(b);
            return 1i32;
        }
        36 => {
            *v = a & b;
            return 1i32;
        }
        37 => {
            *v = a | b;
            return 1i32;
        }
        38 => {
            *v = a ^ b;
            return 1i32;
        }
        39 => {
            *v = !(a | b);
            return 1i32;
        }
        _ => {}
    }
    0i32
}
unsafe fn sp_peek(
    mut env: *const rv32rec_env,
    mut op: u32,
    mut a: u32,
    mut v: *mut u32,
) -> i32 {
    let mut n: u32 = (if op == 0x23u32 {
        4i32
    } else if op == 0x21u32 || op == 0x25u32 {
        2i32
    } else {
        1i32
    }) as u32;
    let mut seg: u32 = a >> 29i32;
    let mut l: u32 = a & 0x1fffffffu32;
    let mut p: *const u8 = core::ptr::null();
    if a & n.wrapping_sub(1u32) != 0 || seg != 0u32 && seg != 4u32 && seg != 5u32 {
        return 0i32;
    }
    if (*env).peek_ram != 0 && l < 0x800000u32 {
        p = ((*env).peek_ram as *const u8).offset((l & 0x1fffffu32) as isize);
    } else if (*env).peek_spad != 0 && l >> 10i32 == (0x1f800000i32 >> 10i32) as u32 {
        p = ((*env).peek_spad as *const u8).offset((l & 0x3ffu32) as isize);
    } else {
        return 0i32;
    }
    *v = if n == 4u32 {
        *p.offset(0isize) as u32
            | (*p.offset(1isize) as u32) << 8i32
            | (*p.offset(2isize) as u32) << 16i32
            | (*p.offset(3isize) as u32) << 24i32
    } else if n == 2u32 {
        *p.offset(0isize) as u32 | (*p.offset(1isize) as u32) << 8i32
    } else {
        *p.offset(0isize) as u32
    };
    if op == 0x20u32 {
        *v = *v as i8 as i32 as u32;
    } else if op == 0x21u32 {
        *v = *v as i16 as i32 as u32;
    }
    1i32
}
/// What [`sp_predict`] guessed for the last block, 2 bits for each of its first 64 loads and stores.
pub(crate) static mut sp_hints: [u32; 4] = [0; 4];
/// The registers are not those that the next block will run with: the guesses are in `sp_hints`.
pub(crate) static mut sp_given: bool = false;
/// An address of each guess: none, the scratchpad, and RAM in the segments that translated code
/// does not expect.
const SP_GUESS: [u32; 4] = [0, 0x1f80_0000, 0x0001_0000, 0xa001_0000];

/// In `sp_ok`: in the scratchpad, as are the accesses that are checked with this one. They may be below
/// it, so an address would not do.
const SP_SPAD: u8 = 2;

unsafe fn sp_predict(env: *const rv32rec_env, b: *const block) {
    if sp_given {
        memset((&raw mut sp_ok).cast(), 0, plan_n as usize);
    } else {
        sp_evaluate(env, b);
        sp_hints = [0; 4];
    }
    let accesses = (0..plan_n as usize).filter(|&i| *(*b).src.add(i) >> 31 != 0);
    for (n, i) in accesses.take(64).enumerate() {
        let imm = *(*b).src.add(i) as i16 as i32 as u32;
        let (word, shift) = (n / 16, n % 16 * 2);
        if sp_given {
            let guess = sp_hints[word] >> shift & 3;
            sp_ok[i] = if guess == 1 { SP_SPAD } else { (guess != 0) as u8 };
            sp_ld[i] = 0;
            sp_val[i] = SP_GUESS[guess as usize].wrapping_sub(imm);
        } else if sp_ok[i] != 0 {
            let addr = sp_val[i].wrapping_add(imm);
            let guess = match addr >> 21 {
                _ if addr >> 10 == SP_GUESS[1] >> 10 => 1,
                _ if sp_ld[i] != 0 => 0,
                0 => 2,
                0x500 => 3,
                _ => 0,
            };
            sp_hints[word] |= guess << shift;
        }
    }
}

unsafe fn sp_evaluate(mut env: *const rv32rec_env, mut b: *const block) {
    let mut gpr: *const u32 = (*env).gpr as *const u32;
    let mut val: [u32; 32] = [0; 32];
    let mut ok: u32 = if !gpr.is_null() { !(1u32) } else { 0u32 };
    let mut ld: u32 = 0u32;
    let mut pend_r: u32 = 0u32;
    let mut pend_v: u32 = 0u32;
    let mut r: u32 = 0u32;
    while r < 32u32 {
        val[r as usize] = if r != 0 && !gpr.is_null() {
            *gpr.offset(r as isize)
        } else {
            0u32
        };
        r = r.wrapping_add(1);
    }
    let mut i: u32 = 0u32;
    while i < plan_n {
        let mut code: u32 = *(*b).src.offset(i as isize);
        let mut op: u32 = code >> 26i32;
        let mut rs: u32 = code >> 21i32 & 31u32;
        let mut rt: u32 = code >> 16i32 & 31u32;
        let mut rd: u32 = code >> 11i32 & 31u32;
        let mut w: u32 = (*plan_op_at((*b).src, i)).writes as u32;
        let mut from: u32 = ld;
        let mut r_0: u32 = pend_r;
        let mut v: u32 = pend_v;
        sp_ok[i as usize] = (rs != 0 && ok >> rs & 1u32 != 0) as i32 as u8;
        sp_val[i as usize] = val[rs as usize];
        sp_ld[i as usize] = (ld >> rs & 1u32) as u8;
        pend_r = 0u32;
        ld &= !w;
        if rt != 0
            && w == (1u32) << rt
            && (op == 9u32 || op == 13u32)
            && (rs == 0 || ok >> rs & 1u32 != 0)
        {
            val[rt as usize] = if op == 9u32 {
                val[rs as usize].wrapping_add(code as i16 as i32 as u32)
            } else {
                val[rs as usize] | code & 0xffffu32
            };
            ok = (ok | (1u32) << rt) as u32;
            ld |= (from >> rs & 1u32) << rt;
        } else if rt != 0
            && w == (1u32) << rt
            && (op == 12u32 || op == 14u32)
            && (rs == 0 || ok >> rs & 1u32 != 0)
        {
            val[rt as usize] = if op == 12u32 {
                val[rs as usize] & (code & 0xffffu32)
            } else {
                val[rs as usize] ^ code & 0xffffu32
            };
            ok = (ok | (1u32) << rt) as u32;
            ld |= (from >> rs & 1u32) << rt;
        } else if rt != 0 && w == (1u32) << rt && op == 15u32 {
            val[rt as usize] = code << 16i32;
            ok = (ok | (1u32) << rt) as u32;
        } else if (*env).img as i32 != 0
            && op == 0u32
            && rd != 0
            && w == (1u32) << rd
            && (rs == 0 || ok >> rs & 1u32 != 0)
            && (rt == 0 || ok >> rt & 1u32 != 0)
            && alu_fold(
                code,
                val[rs as usize],
                val[rt as usize],
                (&raw mut val as *mut u32).offset(rd as isize),
            ) != 0
        {
            ok |= w;
            ld |= ((from >> rs | from >> rt) & 1u32) << rd;
        } else {
            ok &= !w;
            if rt != 0
                && w == (1u32) << rt
                && (op == 0x20u32
                    || op == 0x21u32
                    || op == 0x23u32
                    || op == 0x24u32
                    || op == 0x25u32)
                && rs != 0
                && ok >> rs & 1u32 != 0
                && sp_peek(
                    env,
                    op,
                    val[rs as usize].wrapping_add(code as i16 as i32 as u32),
                    &raw mut pend_v,
                ) != 0
            {
                pend_r = rt;
            }
        }
        if r_0 != 0 && w >> r_0 & 1u32 == 0 {
            val[r_0 as usize] = v;
            ok = (ok | (1u32) << r_0) as u32;
            ld = (ld | (1u32) << r_0) as u32;
        }
        i = i.wrapping_add(1);
    }
}
unsafe fn t1_plan(mut env: *const rv32rec_env, mut b: *const block) {
    #[unsafe(link_section = ".bss.psram")]
    static mut f3_role: [u8; 128] = [0; 128];
    #[unsafe(link_section = ".bss.psram")]
    static mut f3_pre: [u8; 128] = [0; 128];
    #[unsafe(link_section = ".bss.psram")]
    static mut f3_of: [u16; 128] = [0; 128];
    let mut i: u32 = 0;
    let mut f3: i32 = 0i32;
    t1_planned =
        ((*env).t1 as i32 != 0 && t1_failed(env, (*b).pc, RV32REC_T1_ALL) == 0) as i32 as u8;
    if t1_planned == 0 {
        return;
    }
    memset(
        &raw mut t1_pre as *mut u8 as *mut c_void,
        0i32,
        plan_n as usize,
    );
    jk_any = 0u8;
    i = 0u32;
    while RV32REC_F3 != 0 && f3 == 0 && i.wrapping_add(1u32) < plan_n {
        f3 = (plan[i as usize].op as i32 == plan_op_0::PO_BRANCH.0 as i32
            && (plan[i.wrapping_add(1u32) as usize].op as i32 == plan_op_0::PO_LOAD.0 as i32
                || plan[i.wrapping_add(1u32) as usize].op as i32 == plan_op_0::PO_STORE.0 as i32))
            as i32;
        i = i.wrapping_add(1);
    }
    if f3 != 0 {
        t1_f3 = 1u8;
        t1_scan(env, b, 1i32);
        t1_f3 = 0u8;
        f3 = 0i32;
        i = 0u32;
        while i < plan_n {
            f3_role[i as usize] = t1_role[i as usize];
            f3_of[i as usize] = t1_of[i as usize];
            f3_pre[i as usize] = t1_pre[i as usize];
            f3 |= (t1_pre[i as usize] as i32 != 0i32) as i32;
            i = i.wrapping_add(1);
        }
        memset(
            &raw mut t1_pre as *mut u8 as *mut c_void,
            0i32,
            plan_n as usize,
        );
    }
    #[unsafe(link_section = ".bss.psram")]
    static mut role: [u8; 128] = [0; 128];
    #[unsafe(link_section = ".bss.psram")]
    static mut of: [u16; 128] = [0; 128];
    i = 0u32;
    while i.wrapping_add(2u32) < plan_n
        && plan[i as usize].op as i32 != plan_op_0::PO_BRANCH.0 as i32
    {
        i = i.wrapping_add(1);
    }
    if i.wrapping_add(2u32) >= plan_n {
        t1_scan(env, b, 0i32);
    } else {
        t1_scan(env, b, 1i32);
        memcpy(
            &raw mut role as *mut u8 as *mut c_void,
            &raw mut t1_role as *mut u8 as *const c_void,
            plan_n as usize,
        );
        memcpy(
            &raw mut of as *mut u16 as *mut c_void,
            &raw mut t1_of as *mut u16 as *const c_void,
            (plan_n as usize).wrapping_mul(core::mem::size_of::<u16>()),
        );
        t1_scan(env, b, 0i32);
        i = 0u32;
        while i < plan_n {
            let mut a: u32 = of[i as usize] as u32;
            let mut k: u32 = 0;
            let mut lo: i32 = 0;
            let mut hi: i32 = 0;
            let mut w: i32 = 0;
            let mut st: i32 = 0;
            if !(role[i as usize] as i32 != 2i32
                || t1_role[i as usize] as i32 == 2i32
                || t1_role[a as usize] as i32 != 1i32
                || t1_failed(env, (*b).pc, (*b).pc.wrapping_add((4u32).wrapping_mul(i))) != 0)
            {
                if t1_role[i as usize] as i32 == 1i32 {
                    lo = t1_lo[i as usize] as i32;
                    hi = t1_hi[i as usize] as i32;
                    w = t1_wmax[i as usize] as i32;
                    st = t1_st[i as usize] as i32;
                } else {
                    let mut code: u32 = *(*b).src.offset(i as isize);
                    st = (plan[i as usize].op as i32 == plan_op_0::PO_STORE.0 as i32
                        || plan[i as usize].op as i32 == plan_op_0::PO_COP2_MEM.0 as i32
                            && cop2_mem_index(code) != 0) as i32;
                    k = load_index(code) as u32;
                    w = if plan[i as usize].op as i32 == plan_op_0::PO_COP2_MEM.0 as i32 {
                        4i32
                    } else if st != 0 {
                        (1i32) << store_index(code)
                    } else if k < 2u32 {
                        1i32
                    } else if k < 4u32 {
                        2i32
                    } else {
                        4i32
                    };
                    lo = code as i16 as i32;
                    hi = lo + w;
                }
                if !(lo < t1_lo[a as usize] as i32
                    || hi > t1_hi[a as usize] as i32
                    || w > t1_wmax[a as usize] as i32
                    || st != 0 && t1_st[a as usize] == 0)
                {
                    if t1_role[i as usize] as i32 == 1i32 {
                        k = i.wrapping_add(1u32);
                        while k < plan_n {
                            if t1_role[k as usize] as i32 == 2i32 && t1_of[k as usize] as u32 == i {
                                t1_of[k as usize] = a as u16;
                            }
                            k = k.wrapping_add(1);
                        }
                    }
                    t1_role[i as usize] = 2u8;
                    t1_of[i as usize] = a as u16;
                }
            }
            i = i.wrapping_add(1);
        }
    }
    let mut a_0: u32 = 0u32;
    while f3 != 0 && a_0 < plan_n {
        let mut n: u32 = 0u32;
        let mut st_0: u32 = 0u32;
        let mut lo_0: i32 = 0x7fffi32;
        let mut hi_0: i32 = -0x8000i32;
        let mut w_0: i32 = 0i32;
        if f3_pre[a_0 as usize] != 0 {
            i = a_0.wrapping_add(1u32);
            while i < plan_n {
                if !(f3_role[i as usize] as i32 != 2i32
                    || f3_of[i as usize] as u32 != a_0
                    || t1_role[i as usize] as i32 == 2i32)
                {
                    n = n.wrapping_add(1);
                    let mut j: u32 = i;
                    while j < plan_n {
                        let mut pj: *const plan_insn =
                            (&raw mut plan as *mut plan_insn).offset(j as isize);
                        let mut code_0: u32 = *(*b).src.offset(j as isize);
                        let mut k_0: i32 = load_index(code_0);
                        let mut c2: i32 =
                            ((*pj).op as i32 == plan_op_0::PO_COP2_MEM.0 as i32) as i32;
                        let mut jst: i32 = ((*pj).op as i32 == plan_op_0::PO_STORE.0 as i32
                            || c2 != 0 && cop2_mem_index(code_0) != 0)
                            as i32;
                        let mut d: i32 = code_0 as i16 as i32;
                        let mut wj: i32 = if c2 != 0 {
                            4i32
                        } else if jst != 0 {
                            (1i32) << store_index(code_0)
                        } else if k_0 < 2i32 {
                            1i32
                        } else if k_0 < 4i32 {
                            2i32
                        } else {
                            4i32
                        };
                        if !(j > i
                            && (t1_role[i as usize] as i32 != 1i32
                                || t1_role[j as usize] as i32 != 2i32
                                || t1_of[j as usize] as u32 != i))
                        {
                            st_0 |= jst as u32;
                            if d < lo_0 {
                                lo_0 = d;
                            }
                            if d + wj > hi_0 {
                                hi_0 = d + wj;
                            }
                            if wj > w_0 {
                                w_0 = wj;
                            }
                        }
                        j = j.wrapping_add(1);
                    }
                }
                i = i.wrapping_add(1);
            }
            if n >= 2u32 {
                jk_any = 1u8;
                t1_pre[a_0 as usize] = f3_pre[a_0 as usize];
                t1_cnt[a_0 as usize] = n as u16;
                t1_st[a_0 as usize] = st_0 as u8;
                t1_lo[a_0 as usize] = lo_0 as i16;
                t1_hi[a_0 as usize] = hi_0 as i16;
                t1_wmax[a_0 as usize] = w_0 as u8;
                i = a_0.wrapping_add(1u32);
                while i < plan_n {
                    if f3_role[i as usize] as i32 == 2i32
                        && f3_of[i as usize] as u32 == a_0
                        && t1_role[i as usize] as i32 != 2i32
                    {
                        if t1_role[i as usize] as i32 == 1i32 {
                            let mut j_0: u32 = i.wrapping_add(1u32);
                            while j_0 < plan_n {
                                if t1_role[j_0 as usize] as i32 == 2i32
                                    && t1_of[j_0 as usize] as u32 == i
                                {
                                    t1_of[j_0 as usize] = a_0 as u16;
                                }
                                j_0 = j_0.wrapping_add(1);
                            }
                        }
                        t1_role[i as usize] = 2u8;
                        t1_of[i as usize] = a_0 as u16;
                    }
                    i = i.wrapping_add(1);
                }
            }
        }
        a_0 = a_0.wrapping_add(1);
    }
    i = 0u32;
    while jk_any as i32 != 0 && i < plan_n {
        jk_want[i as usize] = 0u32;
        i = i.wrapping_add(1);
    }
    i = 0u32;
    while jk_any as i32 != 0 && i < plan_n {
        if t1_role[i as usize] as i32 == 2i32 && t1_pre[t1_of[i as usize] as usize] as i32 != 0 {
            let mut j_1: u32 = (t1_of[i as usize] as i32 + 1i32) as u32;
            while j_1 <= i {
                if plan[j_1 as usize].target != 0 {
                    jk_want[j_1 as usize] = (jk_want[j_1 as usize]
                        | (1u32) << (t1_pre[t1_of[i as usize] as usize] as u32).wrapping_sub(1u32))
                        as u32;
                }
                j_1 = j_1.wrapping_add(1);
            }
        }
        i = i.wrapping_add(1);
    }
    i = 0u32;
    while i < plan_n {
        t1_keep_at[i as usize] = 0u32;
        t1_cnt[i as usize] = 0u16;
        i = i.wrapping_add(1);
    }
    i = 0u32;
    while RV32REC_F2 != 0 && i < plan_n {
        if t1_role[i as usize] as i32 == 2i32 {
            t1_cnt[t1_of[i as usize] as usize] = i as u16;
        }
        i = i.wrapping_add(1);
    }
    i = 0u32;
    while RV32REC_F2 != 0 && i < plan_n {
        if t1_cnt[i as usize] != 0 {
            let mut mask: u32 = (1u32) << t1_base(b, i);
            let mut j_2: u32 = i.wrapping_add(1u32);
            while j_2 < t1_cnt[i as usize] as u32 {
                t1_keep_at[j_2 as usize] |= mask;
                j_2 = j_2.wrapping_add(1);
            }
        }
        i = i.wrapping_add(1);
    }
}
unsafe fn plan_build(mut env: *const rv32rec_env, mut b: *const block) {
    let mut src: *const u32 = (*b).src;
    let mut i: u32 = 0;
    let mut count: u32 = (*b).count;
    let mut seen: u32 = 0;
    let mut code: u32 = 0;
    let mut rt: u32 = 0;
    let mut target: u32 = 0;
    let mut n: i32 = 0;
    let mut known: [u8; 32] = [
        1u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0,
    ];
    let mut low: [u8; 32] = [
        2u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0,
    ];
    let mut val: [u32; 32] = [
        0u32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0,
    ];
    let mut end: u32 = count;
    plan_pc = (*b).pc;
    plan_n = count;
    plan_dn = 0u32;
    i = 0u32;
    while i < count {
        let mut pi: *mut plan_insn = (&raw mut plan as *mut plan_insn).offset(i as isize);
        if i >= end {
            break;
        }
        code = *src.offset(i as isize);
        rt = code >> 16i32 & 31u32;
        (*pi).kind = (*plan_op_at(src, i)).kind;
        (*pi).target = (*b).is_target[i as usize];
        (*pi).seen = 0u8;
        (*pi).dep = (*pi).seen;
        (*pi).early = (*pi).dep;
        if (*pi).target != 0 {
            memset(
                (&raw mut known as *mut u8).offset(1i32 as isize) as *mut c_void,
                0i32,
                core::mem::size_of::<[u8; 32]>().wrapping_sub(1usize),
            );
            memset(
                (&raw mut low as *mut u8).offset(1i32 as isize) as *mut c_void,
                0i32,
                core::mem::size_of::<[u8; 32]>().wrapping_sub(1usize),
            );
        }
        (*pi).klow = 0u8;
        (*pi).kconst = (*pi).klow;
        if i < end {
            plan_const(
                pi,
                code,
                plan_op_at(src, i),
                (*b).pc.wrapping_add((4u32).wrapping_mul(i)),
                &raw mut known as *mut u8,
                &raw mut val as *mut u32,
                &raw mut low as *mut u8,
            );
        }
        if (*pi).kind as i32 == kind::K_NATIVE.0 as i32 {
            (*pi).op = plan_op_0::PO_NATIVE.0 as i32 as u8;
        } else {
            if rt != 0
                && i.wrapping_add(1u32) < count
                && (*env).precise == 0
                && (load_index(code) >= 0i32
                    || is_partial(code) != 0
                    || (*env).cu2 as i32 != 0 && (cop2_index(code) as u32) < 2u32)
            {
                seen = i.wrapping_add(2u32);
                (*pi).early = ((*plan_op_at(src, i.wrapping_add(1u32))).legacy_uses >> rt & 1u32
                    == 0
                    && early_ok(
                        env,
                        src,
                        (*b).pc,
                        (*b).count,
                        i.wrapping_add(1u32),
                        &raw mut seen,
                        1i32,
                    ) != 0) as i32 as u8;
                (*pi).seen = seen as u8;
            }
            (*pi).dep = (rt != 0
                && i.wrapping_add(1u32) < count
                && (*b).is_target[i.wrapping_add(1u32) as usize] == 0
                && (i.wrapping_add(2u32) >= count
                    || (*b).is_target[i.wrapping_add(2u32) as usize] == 0))
                as i32 as u8;
            if (*env).precise == 0 && load_index(code) >= 0i32 {
                (*pi).op = plan_op_0::PO_LOAD.0 as i32 as u8;
            } else if (*env).precise == 0 && is_partial(code) != 0 {
                (*pi).op = plan_op_0::PO_PARTIAL.0 as i32 as u8;
            } else if (*env).precise == 0 && (*env).cu2 as i32 != 0 && cop2_index(code) >= 0i32 {
                (*pi).op = plan_op_0::PO_COP2.0 as i32 as u8;
            } else if (*env).precise == 0 && (*env).cu2 as i32 != 0 && is_gte(code) != 0 {
                (*pi).op = plan_op_0::PO_GTE.0 as i32 as u8;
            } else if (*env).precise == 0 && cop2_mem_index(code) >= 0i32 {
                (*pi).op = plan_op_0::PO_COP2_MEM.0 as i32 as u8;
            } else if is_mthilo(code) != 0 {
                (*pi).op = plan_op_0::PO_MTHILO.0 as i32 as u8;
            } else {
                n = muldiv_index(code) + 1i32;
                if n != 0 {
                    (*pi).op = plan_op_0::PO_MULDIV.0 as i32 as u8;
                } else if (*env).precise == 0 && store_index(code) >= 0i32 {
                    (*pi).op = plan_op_0::PO_STORE.0 as i32 as u8;
                } else if (*env).precise == 0 && store_partial_index(code) >= 0i32 {
                    (*pi).op = plan_op_0::PO_STORE_PARTIAL.0 as i32 as u8;
                } else if i.wrapping_add(1u32) < count
                    && branch_target(
                        code,
                        (*b).pc.wrapping_add((4u32).wrapping_mul(i)),
                        &raw mut target,
                    ) != 0
                    && slot_kind_op(
                        env,
                        *src.offset(i.wrapping_add(1u32) as isize),
                        plan_op_at(src, i.wrapping_add(1u32)),
                    ) != PlanFlags::SLOT_NONE.0 as i32
                {
                    (*pi).op = plan_op_0::PO_BRANCH.0 as i32 as u8;
                } else if i.wrapping_add(1u32) < count
                    && (*env).precise == 0
                    && code >> 26i32 == 0u32
                    && code & 0x3eu32 == 0x8u32
                    && slot_kind_op(
                        env,
                        *src.offset(i.wrapping_add(1u32) as isize),
                        plan_op_at(src, i.wrapping_add(1u32)),
                    ) != PlanFlags::SLOT_NONE.0 as i32
                {
                    (*pi).op = plan_op_0::PO_JUMP_REG.0 as i32 as u8;
                } else {
                    (*pi).op = plan_op_0::PO_REQUEST.0 as i32 as u8;
                }
            }
            if end == count
                && ((*pi).op as i32 == plan_op_0::PO_REQUEST.0 as i32
                    || (*pi).op as i32 == plan_op_0::PO_JUMP_REG.0 as i32
                    || (*pi).op as i32 == plan_op_0::PO_BRANCH.0 as i32 && branch_always(code) != 0)
            {
                end = i.wrapping_add(2u32);
            }
        }
        i = i.wrapping_add(1);
    }
    if end < plan_n {
        plan_n = end;
    }
}
unsafe fn jump_back(mut g: *mut Generator, mut target: *const u8) {
    if (*g).build == 0 {
        emit_back(g, target);
        return;
    }
    li(
        g,
        Register::T0.0 as i32,
        (*(*g).env)
            .code_seen
            .wrapping_add((target as usize).wrapping_sub((*(*g).env).code_host) as u32),
    );
    emit(
        g,
        i_type(
            0i32,
            Register::T0.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
}
unsafe fn slow_call(mut g: *mut Generator, mut sl: *const slow) {
    let mut br: *mut u8 = core::ptr::null_mut();
    let mut hit: *mut u8 = core::ptr::null_mut();
    let mut nhp: u32 = 0;
    let mut hpk: [u32; 8] = [0; 8];
    rv32rec_dyn = (*sl).st.ddyn;
    if (*sl).st.busy != 0 {
        emit(
            g,
            i_type(
                0i32,
                Register::T1.0 as i32,
                0u32,
                Register::RA.0 as i32,
                0x13u32,
            ),
        );
    }
    busy_store_site(g, &raw const (*sl).st, 0i32);
    if (*sl).st.busy != 0 {
        emit(
            g,
            i_type(
                0i32,
                Register::RA.0 as i32,
                0u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
    }
    if (*sl).addr_known != 0 {
        li(g, Register::A1.0 as i32, (*sl).addr);
    }
    if (*sl).value as i32 != Register::A2.0 as i32
        && (*sl).call as i32 != rv32_call::RV32_CALL_LWC2.0 as i32
        && (*sl).call as i32 != rv32_call::RV32_CALL_SWC2.0 as i32
    {
        emit(
            g,
            i_type(
                0i32,
                (*sl).value as i32,
                0u32,
                Register::A2.0 as i32,
                0x13u32,
            ),
        );
    }
    if (*sl).spad != 0 {
        if (*sl).call as i32 == rv32_call::RV32_CALL_LOAD.0 as i32 {
            call_count(
                g,
                rv32_call::RV32_CALL_SPAD_LOAD.0 as i32,
                (*sl).st.pending.wrapping_add(1u32),
            );
        }
        call_to(
            g,
            if (*sl).call as i32 == rv32_call::RV32_CALL_LOAD.0 as i32 {
                rv32_call::RV32_CALL_SPAD_LOAD.0 as i32
            } else {
                rv32_call::RV32_CALL_SPAD_STORE.0 as i32
            },
            (*sl).spad,
        );
        br = (*g).p;
        emit32(g, j_type(0i32, Register::X0.0 as i32));
        if (*g).build == 0 && (*sl).ld == 0 {
            patch(br, (*sl).cont);
        } else {
            hit = br;
        }
    }
    if rv32_contract[(*sl).call as usize].clobber
        & ((1u32) << Register::T3.0 as i32
            | (1u32) << Register::T4.0 as i32
            | (1u32) << Register::T5.0 as i32
            | (1u32) << Register::T6.0 as i32
            | (1u32) << Register::A4.0 as i32
            | (1u32) << Register::A5.0 as i32
            | (1u32) << Register::A6.0 as i32
            | (1u32) << Register::A7.0 as i32)
        != 0
    {
        flush_main(g);
    }
    nhp = 0u32;
    let mut k: u32 = 0u32;
    while (k as usize) < POOL {
        if (*sl).st.cached[k as usize] as i32 >= 32i32
            && rv32_contract[(*sl).call as usize].clobber
                & ((1u32) << Register::T3.0 as i32
                    | (1u32) << Register::T4.0 as i32
                    | (1u32) << Register::T5.0 as i32
                    | (1u32) << Register::T6.0 as i32
                    | (1u32) << Register::A4.0 as i32
                    | (1u32) << Register::A5.0 as i32
                    | (1u32) << Register::A6.0 as i32
                    | (1u32) << Register::A7.0 as i32)
                != 0
        {
            let previous26 = nhp;
            nhp = nhp.wrapping_add(1);
            hpk[previous26 as usize] = k;
        }
        k = k.wrapping_add(1);
    }
    let mut j: u32 = 0u32;
    while j < nhp {
        emit(
            g,
            s_type(
                ((44i32 + sp_push) as u32).wrapping_add((4u32).wrapping_mul(j)) as i32,
                pool[hpk[j as usize] as usize] as i32,
                Register::SP.0 as i32,
                2u32,
            ),
        );
        j = j.wrapping_add(1);
    }
    if (*sl).call as i32 == rv32_call::RV32_CALL_STORE.0 as i32
        || (*sl).call as i32 == rv32_call::RV32_CALL_PARTIAL.0 as i32
    {
        emit(
            g,
            i_type(
                0i32,
                Register::A2.0 as i32,
                0u32,
                Register::C2.0 as i32,
                0x13u32,
            ),
        );
    } else if (*sl).call as i32 == rv32_call::RV32_CALL_LWC2.0 as i32
        || (*sl).call as i32 == rv32_call::RV32_CALL_SWC2.0 as i32
    {
        emit(
            g,
            i_type(
                (*sl).value as i32,
                Register::X0.0 as i32,
                0u32,
                Register::C2.0 as i32,
                0x13u32,
            ),
        );
    }
    call_count(g, (*sl).call as i32, (*sl).st.pending.wrapping_add(1u32));
    call_to(g, (*sl).call as i32, (*sl).r#fn);
    let mut k_0: u32 = 0u32;
    while (k_0 as usize) < POOL {
        let mut t: i32 = (*sl).st.cached[k_0 as usize] as i32;
        if (0i32..32i32).contains(&t)
            && rv32_contract[(*sl).call as usize].clobber
                & ((1u32) << Register::T3.0 as i32
                    | (1u32) << Register::T4.0 as i32
                    | (1u32) << Register::T5.0 as i32
                    | (1u32) << Register::T6.0 as i32
                    | (1u32) << Register::A4.0 as i32
                    | (1u32) << Register::A5.0 as i32
                    | (1u32) << Register::A6.0 as i32
                    | (1u32) << Register::A7.0 as i32)
                != 0
        {
            emit(
                g,
                i_type(
                    64i32 + sp_push + 4i32 * t,
                    Register::S0.0 as i32,
                    2u32,
                    pool[k_0 as usize] as i32,
                    0x3u32,
                ),
            );
        }
        k_0 = k_0.wrapping_add(1);
    }
    let mut j_0: u32 = 0u32;
    while j_0 < nhp {
        emit(
            g,
            i_type(
                ((44i32 + sp_push) as u32).wrapping_add((4u32).wrapping_mul(j_0)) as i32,
                Register::SP.0 as i32,
                2u32,
                pool[hpk[j_0 as usize] as usize] as i32,
                0x3u32,
            ),
        );
        j_0 = j_0.wrapping_add(1);
    }
    if (*sl).exit != 0 {
        br = (*g).p;
        emit(
            g,
            b_type(0i32, Register::X0.0 as i32, Register::A0.0 as i32, 0u32),
        );
        flush_cycles(g, (*sl).st.pending.wrapping_add(1u32));
        if (*sl).st.dload != 0 {
            let mut p: pend = pend {
                reg: (*sl).st.dload,
                word: (*sl).st.dword,
            };
            pend_publish(g, &raw mut p, 0i32);
        }
        exit_pc(
            g,
            (*sl).next,
            (rv32rec_reason::RV32REC_X_DIRTY.0 as i32) << 1i32,
            0i32,
        );
        leave_ready((*sl).st.dload as i32);
        patch(br, (*g).p);
    }
    if !hit.is_null() {
        patch(hit, (*g).p);
    }
    if (*sl).ld != 0 {
        emit(
            g,
            i_type(0i32, Register::A0.0 as i32, 0u32, (*sl).ld as i32, 0x13u32),
        );
    }
    jump_back(g, (*sl).cont);
}
const DESC_RAM_END: u32 = 0x200000u32;
unsafe fn desc_encode(
    mut d: *mut u8,
    mut sl: *const slow,
    mut fk: i32,
    mut sk: i32,
    mut back: isize,
) -> u32 {
    let mut st: *const rv32_site = &raw const (*sl).st;
    let mut pc: u32 = (*st).pc;
    let mut ram: u32 = pc.wrapping_sub(0x80000000u32);
    let mut acc: u32 = 0u32;
    let mut pc3: i32 = (ram < DESC_RAM_END && pc & 3u32 == 0) as i32;
    let mut next: i32 = ((*sl).exit != 0 && (*sl).next != pc.wrapping_add(4u32)) as i32;
    let mut nd: u32 = 5u32;
    let mut used: u32 = 0u32;
    let mut bits: u32 = 0u32;
    let mut all: u32 = 0;
    let mut k: u32 = 0u32;
    while (k as usize) < POOL {
        used |= ((((*st).cached[k as usize] as i32 >= 0i32) as i32) << k) as u32;
        k = k.wrapping_add(1);
    }
    all = (used.count_ones() as i32 > 5i32) as i32 as u32;
    *d.offset(0isize) = ((*sl).call as i32 | fk << 4i32) as u8;
    *d.offset(1isize) = ((sk + 1i32) as u32 | all << 6i32 | (next << 7i32) as u32) as u8;
    *d.offset(2isize) = (if (*sl).call as i32 == rv32_call::RV32_CALL_LOAD.0 as i32 {
        (*sl).ld as i32
    } else {
        (*sl).value as i32
    } | (*sl).exit << 5i32
        | ((*sl).addr_known as i32) << 6i32
        | ((*st).dword as i32) << 7i32) as u8;
    *d.offset(3isize) = ((*st).dload as i32
        | ((*st).ddyn as i32) << 5i32
        | ((*st).busy as i32) << 6i32
        | ((pc3 == 0) as i32) << 7i32) as u8;
    *d.offset(4isize) = (*st).pending as u8;
    if (*st).busy != 0 {
        let previous32 = nd;
        nd = nd.wrapping_add(1);
        *d.offset(previous32 as isize) = (*st).busy_n as u8;
        let previous33 = nd;
        nd = nd.wrapping_add(1);
        *d.offset(previous33 as isize) =
            ((*st).busy_lat as i32 | ((*st).busy_chk as i32) << 7i32) as u8;
    }
    let previous34 = nd;
    nd = nd.wrapping_add(1);
    *d.offset(previous34 as isize) = (*st).dirty as u8;
    let previous35 = nd;
    nd = nd.wrapping_add(1);
    *d.offset(previous35 as isize) = back as u8;
    let previous36 = nd;
    nd = nd.wrapping_add(1);
    *d.offset(previous36 as isize) = (back >> 8i32) as u8;
    if pc3 != 0 {
        ram >>= 2i32;
        let previous37 = nd;
        nd = nd.wrapping_add(1);
        *d.offset(previous37 as isize) = ram as u8;
        let previous38 = nd;
        nd = nd.wrapping_add(1);
        *d.offset(previous38 as isize) = (ram >> 8i32) as u8;
        let previous39 = nd;
        nd = nd.wrapping_add(1);
        *d.offset(previous39 as isize) = (ram >> 16i32) as u8;
    } else {
        memcpy(
            d.offset(nd as isize) as *mut c_void,
            &raw mut pc as *const c_void,
            4usize,
        );
        nd = nd.wrapping_add(4u32);
    }
    if all == 0 {
        let previous40 = nd;
        nd = nd.wrapping_add(1);
        *d.offset(previous40 as isize) = used as u8;
    }
    let mut k_0: u32 = 0u32;
    while (k_0 as usize) < POOL {
        if !(all == 0 && used >> k_0 & 1u32 == 0) {
            acc |= (((*st).cached[k_0 as usize] as i32 + 1i32) as u32) << bits;
            bits = bits.wrapping_add(6u32);
            if bits >= 8u32 {
                let previous41 = nd;
                nd = nd.wrapping_add(1);
                *d.offset(previous41 as isize) = acc as u8;
                acc >>= 8i32;
                bits = bits.wrapping_sub(8u32);
            }
        }
        k_0 = k_0.wrapping_add(1);
    }
    if bits != 0 {
        let previous42 = nd;
        nd = nd.wrapping_add(1);
        *d.offset(previous42 as isize) = acc as u8;
    }
    if (*sl).addr_known != 0 {
        memcpy(
            d.offset(nd as isize) as *mut c_void,
            &raw const (*sl).addr as *const c_void,
            4usize,
        );
        nd = nd.wrapping_add(4u32);
    }
    if next != 0 {
        memcpy(
            d.offset(nd as isize) as *mut c_void,
            &raw const (*sl).next as *const c_void,
            4usize,
        );
        nd = nd.wrapping_add(4u32);
    }
    if nd & 1u32 != 0 {
        let previous43 = nd;
        nd = nd.wrapping_add(1);
        *d.offset(previous43 as isize) = 0u8;
    }
    nd
}
unsafe fn desc_emit(
    mut g: *mut Generator,
    mut sl: *const slow,
    mut fk: i32,
    mut sk: i32,
    mut back: isize,
) {
    let mut desc: [u8; 28] = [0; 28];
    let mut nd: u32 = desc_encode(&raw mut desc as *mut u8, sl, fk, sk, back);
    if emit_room(g, nd as usize) != 0 {
        memcpy(
            (*g).p as *mut c_void,
            &raw mut desc as *mut u8 as *const c_void,
            nd as usize,
        );
    }
    (*g).p = (*g).p.offset(nd as isize);
}
unsafe fn desc_decode(
    mut stub: *const c_void,
    mut sl: *mut slow,
    mut fk: *mut u32,
    mut sk: *mut u32,
) -> u32 {
    let mut d: *const u8 = (stub as *const u8).offset(RV32REC_STUB_BYTES as isize);
    let mut st: *mut rv32_site = &raw mut (*sl).st;
    let mut nd: u32 = 5u32;
    let mut used: u32 = 0;
    let mut bits: u32 = 0u32;
    let mut acc: u32 = 0u32;
    (*sl).call = (*d.offset(0isize) as i32 & 15i32) as u8;
    *fk = (*d.offset(0isize) as i32 >> 4i32) as u32;
    *sk = (*d.offset(1isize) as i32 & 15i32) as u32;
    (*sl).value = (*d.offset(2isize) as i32 & 31i32) as u8;
    (*sl).exit = *d.offset(2isize) as i32 >> 5i32 & 1i32;
    (*sl).addr_known = (*d.offset(2isize) as i32 >> 6i32 & 1i32) as u8;
    (*st).dword = (*d.offset(2isize) as i32 >> 7i32) as u8;
    (*st).dload = (*d.offset(3isize) as i32 & 31i32) as u8;
    (*st).ddyn = (*d.offset(3isize) as i32 >> 5i32 & 1i32) as u8;
    (*st).busy = (*d.offset(3isize) as i32 >> 6i32 & 1i32) as u8;
    (*st).pending = *d.offset(4isize) as u32;
    if (*st).busy != 0 {
        (*st).busy_n = *d.offset(nd as isize) as u32;
        (*st).busy_lat = (*d.offset(nd.wrapping_add(1u32) as isize) as i32 & 127i32) as u8;
        (*st).busy_chk = (*d.offset(nd.wrapping_add(1u32) as isize) as i32 >> 7i32) as u8;
        nd = nd.wrapping_add(2u32);
    }
    let previous27 = nd;
    nd = nd.wrapping_add(1);
    (*st).dirty = *d.offset(previous27 as isize) as u32;
    (*sl).cont = (stub as *mut u8).offset(
        (2i32
            * (*d.offset(nd as isize) as i32
                | (*d.offset(nd.wrapping_add(1u32) as isize) as i32) << 8i32) as i16
                as i32) as isize,
    );
    nd = nd.wrapping_add(2u32);
    if *d.offset(3isize) as i32 >> 7i32 != 0 {
        memcpy(
            &raw mut (*st).pc as *mut c_void,
            d.offset(nd as isize) as *const c_void,
            4usize,
        );
        nd = nd.wrapping_add(4u32);
    } else {
        (*st).pc = (0x80000000u32).wrapping_add(
            ((*d.offset(nd as isize) as i32
                | (*d.offset(nd.wrapping_add(1u32) as isize) as i32) << 8i32
                | (*d.offset(nd.wrapping_add(2u32) as isize) as i32) << 16i32) as u32)
                << 2i32,
        );
        nd = nd.wrapping_add(3u32);
    }
    used = (if *d.offset(1isize) as i32 >> 6i32 & 1i32 != 0 {
        0xffi32
    } else {
        let previous28 = nd;
        nd = nd.wrapping_add(1);
        *d.offset(previous28 as isize) as i32
    }) as u32;
    let mut k: u32 = 0u32;
    while (k as usize) < POOL {
        (*st).cached[k as usize] = -1_i8;
        if used >> k & 1u32 != 0 {
            if bits < 6u32 {
                let previous29 = nd;
                nd = nd.wrapping_add(1);
                acc |= (*d.offset(previous29 as isize) as u32) << bits;
                bits = bits.wrapping_add(8u32);
            }
            (*st).cached[k as usize] = (acc & 63u32).wrapping_sub(1u32) as i8;
            acc >>= 6i32;
            bits = bits.wrapping_sub(6u32);
        }
        k = k.wrapping_add(1);
    }
    if (*sl).addr_known != 0 {
        memcpy(
            &raw mut (*sl).addr as *mut c_void,
            d.offset(nd as isize) as *const c_void,
            4usize,
        );
        nd = nd.wrapping_add(4u32);
    }
    if (*sl).exit != 0 {
        if *d.offset(1isize) as i32 >> 7i32 != 0 {
            memcpy(
                &raw mut (*sl).next as *mut c_void,
                d.offset(nd as isize) as *const c_void,
                4usize,
            );
            nd = nd.wrapping_add(4u32);
        } else {
            (*sl).next = (*st).pc.wrapping_add(4u32);
        }
    }
    nd.wrapping_add(nd & 1u32)
}
unsafe fn env_index(mut t: *const usize, mut n: u32, mut r#fn: usize) -> i32 {
    let mut k: u32 = 0u32;
    while k < n {
        if *t.offset(k as isize) == r#fn {
            return k as i32;
        }
        k = k.wrapping_add(1);
    }
    -1i32
}
unsafe fn slow_table(
    mut env: *const rv32rec_env,
    mut call: i32,
    mut n: *mut u32,
    mut spad: *mut *const usize,
    mut nspad: *mut u32,
) -> *const usize {
    *spad = core::ptr::null::<usize>();
    *nspad = 0u32;
    match call {
        0 => {
            *n = 5u32;
            *spad = &raw const (*env).spad_load as *const usize;
            *nspad = 5u32;
            return &raw const (*env).load as *const usize;
        }
        1 => {
            *n = 3u32;
            *spad = &raw const (*env).spad_store as *const usize;
            *nspad = 3u32;
            return &raw const (*env).store as *const usize;
        }
        2 => {
            *n = 2u32;
            return &raw const (*env).store_partial as *const usize;
        }
        5 | 6 => {
            *n = 2u32;
            return &raw const (*env).cop2_mem as *const usize;
        }
        _ => {}
    }
    core::ptr::null::<usize>()
}
#[inline(always)]
unsafe fn slow_stub(mut g: *mut Generator, mut sl: *mut slow) -> i32 {
    let mut e: *const rv32rec_env = (*g).env;
    let mut t: *const usize = core::ptr::null::<usize>();
    let mut spad: *const usize = core::ptr::null::<usize>();
    let mut n: u32 = 0;
    let mut nspad: u32 = 0;
    let mut fk: i32 = 0;
    let mut sk: i32 = -1i32;
    let mut entry: *mut u8 = core::ptr::null_mut();
    let mut at: u32 = 0;
    let mut to: u32 = 0;
    let mut back: isize = 0;
    if (*e).lazy == 0
        || (*e).copy == 0
        || (*e).slow_build == 0
        || (*sl).st.pending > 255u32
        || (*g).step as i32 != 0
        || (*sl).st.ddyn as i32 != 0
        || (*sl).st.bd as i32 != 0
        || (*sl).st.busy_n > 255u32
    {
        return 0i32;
    }
    t = slow_table(
        e,
        (*sl).call as i32,
        &raw mut n,
        &raw mut spad,
        &raw mut nspad,
    );
    if t.is_null() || {
        fk = env_index(t, n, (*sl).r#fn);
        fk < 0i32
    } {
        return 0i32;
    }
    if (*sl).spad != 0 && {
        sk = env_index(spad, nspad, (*sl).spad);
        sk < 0i32
    } {
        return 0i32;
    }
    entry = (*g).p.offset(((*g).p as usize & 2usize) as isize);
    at = (*e)
        .code_seen
        .wrapping_add((entry as usize as usize).wrapping_sub((*e).code_host) as u32)
        as u32;
    to = (*e)
        .copy
        .wrapping_add((*e).slow_build.wrapping_sub((*e).shared));
    back = ((*sl).cont.offset_from(entry) / 2isize) as isize;
    if (to.wrapping_sub(at) as i32) < -((1i32) << 20i32)
        || to.wrapping_sub(at) as i32 >= (1i32) << 20i32
        || !(-32768isize..=32767isize).contains(&back)
    {
        return 0i32;
    }
    if entry != (*g).p {
        emit16(g, C_NOP as u16);
    }
    let mut k: u32 = 0u32;
    while k < SLOW_SITES as u32 {
        if !(*sl).site[k as usize].is_null() {
            patch((*sl).site[k as usize], entry);
        }
        k = k.wrapping_add(1);
    }
    site_note(SiteKind::RV32_SITE_SLOW.0 as i32, &raw mut (*sl).st);
    rv32rec_dyn = (*sl).st.ddyn;
    if (*sl).exit != 0 {
        leave_note(
            PcMode::RV32_PC_CONST.0 as i32,
            (*sl).next,
            0u32,
            HostEffect::RV32_FX_HOST.0 as i32,
            0i32,
            (rv32rec_reason::RV32REC_X_DIRTY.0 as i32) << 1i32,
            0i32,
        );
        leave_ready((*sl).st.dload as i32);
    }
    emit32(g, j_type(to.wrapping_sub(at) as i32, Register::T0.0 as i32));
    emit32(
        g,
        i_type(
            0i32,
            Register::X0.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x13u32,
        ),
    );
    desc_emit(g, sl, fk, sk, back);
    1i32
}
static mut plan_kept: i32 = 0;
unsafe fn pair_at(mut g: *const Generator, mut b: *const block, mut i: u32) -> u32 {
    let mut c0: u32 = *(*b).src.offset(i as isize);
    let mut c1: u32 = *(*b).src.offset(i.wrapping_add(1u32) as isize);
    let mut rt: u32 = c0 >> 16i32 & 31u32;
    let mut l: u32 = if c0 >> 26i32 == 0x22u32 { c0 } else { c1 };
    let mut r: u32 = if c0 >> 26i32 == 0x22u32 { c1 } else { c0 };
    if (*g).t1 == 0
        || (*g).r#dyn as i32 != 0
        || (*g).step as i32 != 0
        || plan[i.wrapping_add(1u32) as usize].target as i32 != 0
        || is_partial(c1) == 0
        || c0 >> 26i32 == c1 >> 26i32
    {
        return 0u32;
    }
    if rt == 0
        || c1 >> 16i32 & 31u32 != rt
        || c0 >> 21i32 & 31u32 == rt
        || c1 >> 21i32 & 31u32 != c0 >> 21i32 & 31u32
        || l as i16 as i32 != r as i16 as i32 + 3i32
        || (*g).delayed.reg as u32 == c0 >> 21i32 & 31u32
    {
        return 0u32;
    }
    if t1_failed(
        (*g).env,
        (*g).bpc,
        (*g).bpc.wrapping_add((4u32).wrapping_mul(i)),
    ) != 0
        || t1_failed((*g).env, (*g).bpc, RV32REC_T1_ALL) != 0
    {
        return 0u32;
    }
    r
}
static mut traps: *mut trap = core::ptr::null_mut::<trap>();
static mut slows: *mut slow = core::ptr::null_mut::<slow>();
static mut dues: *mut due = core::ptr::null_mut::<due>();
#[unsafe(no_mangle)]
unsafe extern "C" fn rv32rec_gen_free() {
    free(traps as *mut c_void);
    free(slows as *mut c_void);
    free(dues as *mut c_void);
    traps = core::ptr::null_mut();
    slows = core::ptr::null_mut();
    dues = core::ptr::null_mut();
}
unsafe fn translate(
    mut out: *mut c_void,
    mut room: usize,
    mut env: *const rv32rec_env,
    mut pc: u32,
    mut src: *const u32,
    mut count: u32,
    mut words: *mut u32,
    mut covered: *mut u32,
    mut exits: *mut rv32rec_exit,
    mut nexits: *mut u32,
    mut first: *mut i32,
    mut step: i32,
) -> usize {
    #[unsafe(link_section = ".bss.psram")]
    static mut b: block = block {
        src: core::ptr::null::<u32>(),
        pc: 0,
        count: 0,
        label: [core::ptr::null_mut(); 128],
        is_target: [0; 128],
        fix: [Fixup {
            site: core::ptr::null_mut(),
            to: 0,
            dest: core::ptr::null_mut(),
        }; 128],
        nfix: 0,
    };
    let mut end: *mut u8 = (out as *mut u8).offset(room as isize);
    if traps.is_null() {
        traps =
            malloc((TRAPS_MAX as usize).wrapping_mul(core::mem::size_of::<trap>())) as *mut trap;
        slows =
            malloc((SLOWS_MAX as usize).wrapping_mul(core::mem::size_of::<slow>())) as *mut slow;
        dues = malloc((DUES_MAX as usize).wrapping_mul(core::mem::size_of::<due>())) as *mut due;
        if traps.is_null() || slows.is_null() || dues.is_null() {
            rv32rec_gen_free();
            return 0;
        }
    }
    let mut g: Generator = Generator {
        p: out as *mut u8,
        base: out as *mut u8,
        c_call: core::ptr::null_mut(),
        env,
        exits,
        nexits: 0,
        trap: traps,
        ntrap: 0,
        slow: slows,
        nslow: 0,
        due: dues,
        ndue: 0,
        nsel: 0,
        nf_need: 0,
        at: FaultSite { pc: 0, bd: 0 },
        gte_clr: 0,
        ready: pend { reg: 0, word: 0 },
        delayed: pend { reg: 0, word: 0 },
        cur: pend { reg: 0, word: 0 },
        step: 0,
        r#dyn: 0,
        rvc: (*env).rvc,
        relax: (tail_far == 0) as i32 as u8,
        build: 0,
        seen: 0,
        cached: [0; 8],
        victim: 0,
        pinned: 0,
        dirty: 0,
        ld_to: 0,
        ld_in: 0,
        ld_host: 0,
        bpc: 0,
        hp_mask: 0,
        t1: 0,
        end: (out as *mut u8).offset(room as isize),
        gte: 0,
        gte_lat: 0,
        gte_pc: 0,
        md: 0,
        md_lat: 0,
        md_pc: 0,
        bz: 0,
        bz_lat: 0,
        bz_slow: 0,
        bz_n: 0,
        bz_pc: 0,
    };
    let mut i: u32 = 0u32;
    let mut pending: u32 = 0u32;
    let mut n: u32 = 0;
    let mut f: u32 = 0;
    let mut keep: u32 = 0;
    let mut ne: u32 = 0;
    let mut resident: i32 = 0;
    let mut k: kind = kind::K_NATIVE;
    let mut st: rv32_site = rv32_site {
        pc: 0,
        pending: 0,
        phase: 0,
        bd: 0,
        fixed: 0,
        dload: 0,
        dword: 0,
        ddyn: 0,
        cached: [0; 8],
        dirty: 0,
        busy: 0,
        busy_lat: 0,
        busy_chk: 0,
        busy_n: 0,
    };
    let mut to: i32 = 0;
    let mut dep: i32 = 0;
    let mut early: i32 = 0;
    let mut ret: i32 = 0;
    let mut target: u32 = 0;
    let mut rt: u32 = 0;
    let mut lwr: u32 = 0;
    let mut br: *mut u8 = core::ptr::null_mut();
    sp_push = 0i32;
    if count > RV32REC_BLOCK_INSNS as u32 {
        count = RV32REC_BLOCK_INSNS as u32;
    }
    if step == 0 && (*env).precise == 0 {
        let mut cut: u32 = count;
        let mut branch: u32 = 0;
        while cut != 0 {
            let mut code: u32 = *src.offset(cut.wrapping_sub(1u32) as isize);
            if cut > 1u32
                && slot_kind(env, code) != PlanFlags::SLOT_NONE.0 as i32
                && (branch_target(
                    *src.offset(cut.wrapping_sub(2u32) as isize),
                    pc.wrapping_add((4u32).wrapping_mul(cut.wrapping_sub(2u32))),
                    &raw mut branch,
                ) != 0
                    || *src.offset(cut.wrapping_sub(2u32) as isize) >> 26i32 == 0u32
                        && *src.offset(cut.wrapping_sub(2u32) as isize) & 0x3eu32 == 0x8u32)
            {
                break;
            }
            if load_index(code) < 0i32
                && is_partial(code) == 0
                && !((*env).cu2 as i32 != 0 && (cop2_index(code) as u32) < 2u32)
                && branch_target(
                    code,
                    pc.wrapping_add((4u32).wrapping_mul(cut.wrapping_sub(1u32))),
                    &raw mut branch,
                ) == 0
                && !(code >> 26i32 == 0u32 && code & 0x3eu32 == 0x8u32)
            {
                break;
            }
            cut = cut.wrapping_sub(1);
        }
        if cut != 0 {
            count = cut;
        }
    }
    patch_failed = 0i32;
    emit_over = 0u8;
    emit_unit = 0u32;
    rv32rec_ff_hi = 0u32;
    rv32rec_ff_lo = rv32rec_ff_hi;
    b.src = src;
    b.pc = pc;
    b.count = count;
    b.nfix = 0u32;
    i = 0u32;
    while i < count {
        b.label[i as usize] = core::ptr::null_mut();
        jk_back[i as usize] = 0u8;
        jk_need[i as usize] = jk_back[i as usize];
        jk_n[i as usize] = jk_need[i as usize];
        pj_back[i as usize] = 0u8;
        pj_need[i as usize] = pj_back[i as usize];
        pj_n[i as usize] = pj_need[i as usize];
        i = i.wrapping_add(1);
    }
    i = 0u32;
    while i < count {
        if branch_target(
            *src.offset(i as isize),
            pc.wrapping_add((4u32).wrapping_mul(i)),
            &raw mut target,
        ) != 0
            && {
                to = block_index(&raw mut b, target);
                to >= 0i32
            }
        {
            if to as u32 > i.wrapping_add(1u32) {
                pj_need[to as usize] = pj_need[to as usize].wrapping_add(1);
            } else {
                pj_back[to as usize] = 1u8;
            }
        }
        i = i.wrapping_add(1);
    }
    lab_again = 0i32;
    memset(
        &raw mut lab_has as *mut u8 as *mut c_void,
        0i32,
        count as usize,
    );
    if plan_kept == 0 {
        memset(
            &raw mut b.is_target as *mut u8 as *mut c_void,
            0i32,
            count as usize,
        );
        memset(
            &raw mut lab_back as *mut u8 as *mut c_void,
            0i32,
            count as usize,
        );
        i = 0u32;
        while i < count {
            if branch_target(
                *src.offset(i as isize),
                pc.wrapping_add((4u32).wrapping_mul(i)),
                &raw mut target,
            ) != 0
                && {
                    to = block_index(&raw mut b, target);
                    to >= 0i32
                }
            {
                b.is_target[to as usize] = 1u8;
                if to as u32 <= i {
                    lab_back[to as usize] = 1u8;
                }
            }
            i = i.wrapping_add(1);
        }
        plan_build(env, &raw mut b);
        t1_plan(env, &raw mut b);
        sp_predict(env, &raw mut b);
    }
    i = 0u32;
    while RV32REC_F3 != 0 && jk_any as i32 != 0 && i < count {
        if branch_target(
            *src.offset(i as isize),
            pc.wrapping_add((4u32).wrapping_mul(i)),
            &raw mut target,
        ) != 0
            && {
                to = block_index(&raw mut b, target);
                to >= 0i32
            }
        {
            if to as u32 > i.wrapping_add(1u32) {
                jk_need[to as usize] = jk_need[to as usize].wrapping_add(1);
            } else {
                jk_back[to as usize] = 1u8;
            }
        }
        i = i.wrapping_add(1);
    }
    i = 0u32;
    rv32rec_dyn = 0u8;
    if step != 0 && (count == 0 || room < STEP_BYTES as usize) {
        return 0usize;
    }
    if step != 0 {
        end = (out as *mut u8).offset(STEP_BYTES as isize);
        g.end = end;
    }
    head(&raw mut g, pc);
    cache_reset(&raw mut g);
    g.bpc = pc;
    g.t1 = (*env).t1;
    '_done: {
        if step != 0 {
            g.step = 1u8;
            dyn_commit(&raw mut g);
            emit(
                &raw mut g,
                i_type(
                    815usize as i32 + 64i32 + sp_push,
                    Register::S0.0 as i32,
                    4u32,
                    Register::T0.0 as i32,
                    0x3u32,
                ),
            );
            emit(
                &raw mut g,
                i_type(
                    1i32,
                    Register::T0.0 as i32,
                    4u32,
                    Register::T0.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                &raw mut g,
                s_type(
                    815usize as i32 + 64i32 + sp_push,
                    Register::T0.0 as i32,
                    Register::S0.0 as i32,
                    0u32,
                ),
            );
            rv32rec_dyn = 1u8;
            g.r#dyn = rv32rec_dyn;
            b.count = 0u32;
            if step_insn(&raw mut g, &raw mut b, pc, src, count, &raw mut i) == 0 {
                return 0usize;
            }
        } else {
            while i < count
                && g.nslow.wrapping_add(4u32) <= SLOWS_CAP as u32
                && g.ntrap.wrapping_add(2u32) <= TRAPS_MAX as u32
                && g.ndue.wrapping_add(4u32) <= DUES_MAX as u32
                && (end.offset_from(g.p) as usize
                    >= (RV32REC_INSN_ROOM as usize)
                        .wrapping_add((EXIT_BYTES as usize).wrapping_mul(b.nfix as usize))
                        .wrapping_add(TRAP_BYTES.wrapping_mul(g.ntrap as usize))
                        .wrapping_add(SLOW_BYTES.wrapping_mul(g.nslow as usize))
                        .wrapping_add((DUE_BYTES as usize).wrapping_mul(g.ndue as usize))
                        .wrapping_add((SEL_BYTES as usize).wrapping_mul(g.nsel as usize))
                    || {
                        rv32rec_room_short = 1u8;
                        false
                    })
            {
                let mut pi: *const plan_insn = (&raw mut plan as *mut plan_insn).offset(i as isize);
                emit_unit = i;
                if (*pi).target as i32 != 0
                    || (*pi).op as i32 == plan_op_0::PO_GTE.0 as i32
                    || (*pi).op as i32 == plan_op_0::PO_BRANCH.0 as i32
                {
                    g.gte_clr = 0u8;
                }
                if (*pi).target != 0 {
                    busy_store(&raw mut g);
                    flush_cycles(&raw mut g, pending);
                    pending = 0u32;
                    flush_main(&raw mut g);
                    b.label[i as usize] = g.p;
                    keep = 0u32;
                    if RV32REC_F3 != 0
                        && jk_any as i32 != 0
                        && jk_back[i as usize] == 0
                        && jk_need[i as usize] as i32 != 0
                        && jk_n[i as usize] as i32 == jk_need[i as usize] as i32
                    {
                        let mut m: u32 = 0u32;
                        while (m as usize) < POOL {
                            if g.hp_mask as i32 >> m & 1i32 != 0
                                && g.cached[m as usize] as i32
                                    == jk_tag[i as usize][m as usize] as i32
                                && jk_want[i as usize] >> g.cached[m as usize] as i32 - 31i32 & 1u32
                                    != 0
                            {
                                keep |= (1u32) << m;
                            }
                            m = m.wrapping_add(1);
                        }
                    }
                    let mut jc: [i8; 8] = [0; 8];
                    let mut jm: u32 = 0u32;
                    if pj_back[i as usize] == 0
                        && pj_need[i as usize] as i32 != 0
                        && pj_n[i as usize] as i32 == pj_need[i as usize] as i32
                        && pj_plain(&raw mut b, i) != 0
                    {
                        let mut m_0: u32 = 0u32;
                        while (m_0 as usize) < POOL {
                            if keep >> m_0 & 1u32 == 0
                                && g.cached[m_0 as usize] as i32 > 0i32
                                && (g.cached[m_0 as usize] as i32) < 32i32
                                && g.cached[m_0 as usize] as i32
                                    == pj_tag[i as usize][m_0 as usize] as i32
                            {
                                jm |= (1u32) << m_0;
                            }
                            m_0 = m_0.wrapping_add(1);
                        }
                    }
                    memcpy(
                        &raw mut jc as *mut i8 as *mut c_void,
                        &raw mut g.cached as *mut i8 as *const c_void,
                        core::mem::size_of::<[i8; 8]>(),
                    );
                    cache_reset(&raw mut g);
                    let mut m_1: u32 = 0u32;
                    while (m_1 as usize) < POOL {
                        if jm >> m_1 & 1u32 != 0 {
                            g.cached[m_1 as usize] = jc[m_1 as usize];
                        }
                        m_1 = m_1.wrapping_add(1);
                    }
                    let mut m_2: u32 = 0u32;
                    while (m_2 as usize) < POOL {
                        if keep >> m_2 & 1u32 != 0 {
                            g.cached[m_2 as usize] = jk_tag[i as usize][m_2 as usize];
                            g.hp_mask = (g.hp_mask as u32 | (1u32) << m_2) as u8;
                        }
                        m_2 = m_2.wrapping_add(1);
                    }
                    let mut sg: jstate = jstate {
                        kind: g.gte,
                        lat: g.gte_lat,
                        pc: g.gte_pc,
                    };
                    let mut sm: jstate = jstate {
                        kind: g.md,
                        lat: g.md_lat,
                        pc: g.md_pc,
                    };
                    if lab_has[i as usize] != 0 {
                        js_merge(
                            &raw mut sg,
                            lab_gte[i as usize].kind,
                            lab_gte[i as usize].lat,
                            lab_gte[i as usize].pc,
                        );
                        js_merge(
                            &raw mut sm,
                            lab_md[i as usize].kind,
                            lab_md[i as usize].lat,
                            lab_md[i as usize].pc,
                        );
                    }
                    if lab_unknown[i as usize] as i32 != 0
                        || i == 0 && lab_back[i as usize] as i32 != 0
                    {
                        sm.kind = GuestState::GS_UNKNOWN.0 as i32 as u8;
                        sg.kind = sm.kind;
                    }
                    lab_gte[i as usize] = sg;
                    lab_md[i as usize] = sm;
                    g.gte = sg.kind;
                    g.gte_lat = sg.lat;
                    g.gte_pc = sg.pc;
                    g.md = sm.kind;
                    g.md_lat = sm.lat;
                    g.md_pc = sm.pc;
                }
                g.at.pc = pc.wrapping_add((4u32).wrapping_mul(i));
                g.at.bd = 0u8;
                if RV32REC_F3 != 0
                    && t1_pre[i as usize] as i32 != 0
                    && (*g.env).t1 as i32 != 0
                    && t1_planned as i32 != 0
                    && g.step == 0
                    && g.r#dyn == 0
                    && plan_pc == g.bpc
                    && i < plan_n
                {
                    let mut r: i32 = t1_pre[i as usize] as i32 - 1i32;
                    let mut hh: i32 = 0;
                    let mut pp: i32 = 0;
                    if g.cur.reg as i32 != 0
                        || g.ready.reg as i32 != 0
                        || g.delayed.reg as i32 != 0
                        || i.wrapping_add(1u32) >= plan_n
                    {
                        hp_kill(&raw mut g, r);
                    } else {
                        busy_slow_ahead(&raw mut g);
                        cache_begin(&raw mut g);
                        if t1_guard(
                            &raw mut g,
                            i,
                            r as u32,
                            pending.wrapping_add(1u32),
                            plan[i.wrapping_add(1u32) as usize].klow as u32,
                            &raw mut hh,
                            &raw mut pp,
                        ) == 0
                        {
                            hp_kill(&raw mut g, r);
                        }
                    }
                }
                k = kind((*pi).kind as u32);
                if (*pi).op as i32 == plan_op_0::PO_NATIVE.0 as i32 {
                    pend_step(&raw mut g);
                    site_here(
                        &raw mut g,
                        &raw mut st,
                        pending,
                        CallPhase::RV32_PH_DURING.0 as i32,
                    );
                    emit_native(
                        &raw mut g,
                        *src.offset(i as isize),
                        &raw mut st,
                        core::ptr::null::<slot_branch>(),
                    );
                    pend_done(
                        &raw mut g,
                        if g.cur.reg as i32 != 0 {
                            native_dest(*src.offset(i as isize))
                        } else {
                            0u32
                        },
                    );
                    i = i.wrapping_add(1);
                    pending = pending.wrapping_add(1);
                } else {
                    rt = *src.offset(i as isize) >> 16i32 & 31u32;
                    if (*pi).op as i32 == plan_op_0::PO_LOAD.0 as i32
                        || (*pi).op as i32 == plan_op_0::PO_PARTIAL.0 as i32
                        || (*pi).op as i32 == plan_op_0::PO_COP2_MEM.0 as i32
                        || (*pi).op as i32 == plan_op_0::PO_STORE.0 as i32
                        || (*pi).op as i32 == plan_op_0::PO_STORE_PARTIAL.0 as i32
                        || (*pi).op as i32 == plan_op_0::PO_MULDIV.0 as i32
                    {
                        busy_slow_ahead(&raw mut g);
                    }
                    early = 0i32;
                    if (*pi).seen != 0 {
                        see(&raw mut g, (*pi).seen as u32);
                        early = ((*pi).early as i32 != 0
                            && end.offset_from(g.p) as usize
                                >= ((2i32 * RV32REC_INSN_ROOM) as usize)
                                    .wrapping_add(
                                        (EXIT_BYTES as usize).wrapping_mul(b.nfix as usize),
                                    )
                                    .wrapping_add(TRAP_BYTES.wrapping_mul(g.ntrap as usize))
                                    .wrapping_add(
                                        SLOW_BYTES
                                            .wrapping_mul((g.nslow as usize).wrapping_add(2usize)),
                                    )
                                    .wrapping_add(
                                        (DUE_BYTES as usize)
                                            .wrapping_mul((g.ndue as usize).wrapping_add(4usize)),
                                    )
                                    .wrapping_add(
                                        (SEL_BYTES as usize)
                                            .wrapping_mul((g.nsel as usize).wrapping_add(1usize)),
                                    )) as i32;
                        if (*pi).early != 0 {
                            br_choice = br_choice
                                .wrapping_mul(33u32)
                                .wrapping_add(1u32)
                                .wrapping_add(early as u32);
                        }
                        rv32rec_room_short = (rv32rec_room_short as i32
                            | ((*pi).early as i32 != 0 && early == 0) as i32)
                            as u8;
                    }
                    dep = ((*pi).dep as i32 != 0 && early == 0) as i32;
                    if (*pi).op as i32 == plan_op_0::PO_LOAD.0 as i32
                        && i.wrapping_add(1u32) < count
                        && (rt == 0 || early != 0 || dep != 0)
                    {
                        pend_step(&raw mut g);
                        g.ld_to = (if dep != 0 { 0u32 } else { rt }) as u8;
                        pending = pending.wrapping_add(1);
                        emit_load(&raw mut g, *src.offset(i as isize), pending);
                        load_done(&raw mut g, rt, dep);
                        if g.seen < i.wrapping_add(2u32) {
                            g.seen = i.wrapping_add(2u32);
                        }
                        i = i.wrapping_add(1);
                    } else {
                        if (*pi).op as i32 == plan_op_0::PO_PARTIAL.0 as i32
                            && i.wrapping_add(2u32) < count
                            && {
                                lwr = pair_at(&raw mut g, &raw mut b, i);
                                lwr != 0
                            }
                        {
                            let mut p1: *const plan_insn = (&raw mut plan as *mut plan_insn)
                                .offset(i.wrapping_add(1u32) as isize);
                            let mut early1: i32 = 0i32;
                            let mut dep1: i32 = 0;
                            if (*p1).seen != 0 {
                                see(&raw mut g, (*p1).seen as u32);
                                early1 = ((*p1).early as i32 != 0
                                    && end.offset_from(g.p) as usize
                                        >= ((3i32 * RV32REC_INSN_ROOM) as usize)
                                            .wrapping_add(
                                                (EXIT_BYTES as usize).wrapping_mul(b.nfix as usize),
                                            )
                                            .wrapping_add(TRAP_BYTES.wrapping_mul(g.ntrap as usize))
                                            .wrapping_add(SLOW_BYTES.wrapping_mul(
                                                (g.nslow as usize).wrapping_add(3usize),
                                            ))
                                            .wrapping_add((DUE_BYTES as usize).wrapping_mul(
                                                (g.ndue as usize).wrapping_add(4usize),
                                            ))
                                            .wrapping_add((SEL_BYTES as usize).wrapping_mul(
                                                (g.nsel as usize).wrapping_add(1usize),
                                            ))) as i32;
                                if (*p1).early != 0 {
                                    br_choice = br_choice
                                        .wrapping_mul(33u32)
                                        .wrapping_add(1u32)
                                        .wrapping_add(early1 as u32);
                                }
                                rv32rec_room_short = (rv32rec_room_short as i32
                                    | ((*p1).early as i32 != 0 && early1 == 0) as i32)
                                    as u8;
                            }
                            dep1 = ((*p1).dep as i32 != 0 && early1 == 0) as i32;
                            if early1 != 0 || dep1 != 0 {
                                pend_step(&raw mut g);
                                pending = pending.wrapping_add(1);
                                emit_pair(&raw mut g, lwr, pending);
                                pend_done(&raw mut g, rt);
                                i = i.wrapping_add(1);
                                emit_unit = i;
                                g.at.pc = pc.wrapping_add((4u32).wrapping_mul(i));
                                pend_step(&raw mut g);
                                pending = pending.wrapping_add(1);
                                load_done(&raw mut g, rt, dep1);
                                if g.seen < i.wrapping_add(2u32) {
                                    g.seen = i.wrapping_add(2u32);
                                }
                                i = i.wrapping_add(1);
                                continue;
                            }
                        }
                        if (*pi).op as i32 == plan_op_0::PO_PARTIAL.0 as i32
                            && i.wrapping_add(1u32) < count
                            && (rt == 0 || early != 0 || dep != 0)
                        {
                            pend_step(&raw mut g);
                            pending = pending.wrapping_add(1);
                            emit_partial(&raw mut g, *src.offset(i as isize), pending);
                            load_done(&raw mut g, rt, dep);
                            if g.seen < i.wrapping_add(2u32) {
                                g.seen = i.wrapping_add(2u32);
                            }
                            i = i.wrapping_add(1);
                        } else if (*pi).op as i32 == plan_op_0::PO_COP2.0 as i32 && {
                            n = (cop2_index(*src.offset(i as isize)) + 1i32) as u32;
                            n > 2u32
                                || i.wrapping_add(1u32) < count
                                    && (rt == 0 || early != 0 || dep != 0)
                        } {
                            pend_step(&raw mut g);
                            if n <= 2u32 {
                                g.ld_to = (if dep != 0 { 0u32 } else { rt }) as u8;
                            }
                            pending = pending.wrapping_add(1);
                            emit_cop2(&raw mut g, *src.offset(i as isize), pending);
                            if n <= 2u32 {
                                load_done(&raw mut g, rt, dep);
                                if g.seen < i.wrapping_add(2u32) {
                                    g.seen = i.wrapping_add(2u32);
                                }
                            } else {
                                pend_done(&raw mut g, 0u32);
                            }
                            i = i.wrapping_add(1);
                        } else if (*pi).op as i32 == plan_op_0::PO_GTE.0 as i32 {
                            let mut j: u32 =
                                if nf_off == 0 && (*env).gte_handler_nf.is_some() && g.step == 0 {
                                    flag_dead_until(src, i, count)
                                } else {
                                    0u32
                                };
                            let mut h_nf: u32 = if j != 0 {
                                (*env).gte_handler_nf.unwrap_or(no_handler)(*src.offset(i as isize))
                            } else {
                                0u32
                            };
                            if h_nf != 0 && j > g.nf_need {
                                g.nf_need = j;
                            }
                            pend_step(&raw mut g);
                            let previous30 = i;
                            i = i.wrapping_add(1);
                            pending = pending.wrapping_add(1);
                            emit_gte(&raw mut g, *src.offset(previous30 as isize), pending, h_nf);
                            pend_done(&raw mut g, 0u32);
                        } else if (*pi).op as i32 == plan_op_0::PO_COP2_MEM.0 as i32 {
                            pend_step(&raw mut g);
                            pending = pending.wrapping_add(1);
                            emit_cop2_mem(
                                &raw mut g,
                                *src.offset(i as isize),
                                pending,
                                0i32,
                                pc.wrapping_add((4u32).wrapping_mul(i.wrapping_add(1u32))),
                            );
                            pend_done(&raw mut g, 0u32);
                            i = i.wrapping_add(1);
                        } else if (*pi).op as i32 == plan_op_0::PO_MTHILO.0 as i32 {
                            pend_step(&raw mut g);
                            let previous31 = i;
                            i = i.wrapping_add(1);
                            emit_mthilo(&raw mut g, *src.offset(previous31 as isize));
                            pend_done(&raw mut g, 0u32);
                            pending = pending.wrapping_add(1);
                        } else if (*pi).op as i32 == plan_op_0::PO_MULDIV.0 as i32 {
                            n = (muldiv_index(*src.offset(i as isize)) + 1i32) as u32;
                            pend_step(&raw mut g);
                            pending = pending.wrapping_add(1);
                            emit_muldiv(&raw mut g, *src.offset(i as isize), pending);
                            rt = *src.offset(i as isize) >> 11i32 & 31u32;
                            if n <= 2u32 && rt != 0 {
                                put_new(&raw mut g, rt as i32, Register::A0.0 as i32);
                            }
                            pend_done(&raw mut g, if n <= 2u32 { rt } else { 0u32 });
                            i = i.wrapping_add(1);
                        } else if (*pi).op as i32 == plan_op_0::PO_STORE.0 as i32 {
                            pend_step(&raw mut g);
                            pending = pending.wrapping_add(1);
                            emit_store(
                                &raw mut g,
                                *src.offset(i as isize),
                                pending,
                                0i32,
                                pc.wrapping_add((4u32).wrapping_mul(i.wrapping_add(1u32))),
                            );
                            pend_done(&raw mut g, 0u32);
                            i = i.wrapping_add(1);
                        } else if (*pi).op as i32 == plan_op_0::PO_STORE_PARTIAL.0 as i32 {
                            pend_step(&raw mut g);
                            pending = pending.wrapping_add(1);
                            emit_store_partial(
                                &raw mut g,
                                *src.offset(i as isize),
                                pending,
                                0i32,
                                pc.wrapping_add((4u32).wrapping_mul(i.wrapping_add(1u32))),
                            );
                            pend_done(&raw mut g, 0u32);
                            i = i.wrapping_add(1);
                        } else if (*pi).op as i32 == plan_op_0::PO_BRANCH.0 as i32 {
                            busy_store(&raw mut g);
                            pend_step(&raw mut g);
                            emit_branch(
                                &raw mut g,
                                &raw mut b,
                                i,
                                *src.offset(i as isize),
                                *src.offset(i.wrapping_add(1u32) as isize),
                                pending,
                            );
                            cache_reset(&raw mut g);
                            pool_restore(&raw mut g, &raw mut fall_ps);
                            pending = 0u32;
                            i = i.wrapping_add(2u32);
                            if branch_always(*src.offset(i.wrapping_sub(2u32) as isize)) != 0 {
                                break '_done;
                            }
                        } else if (*pi).op as i32 == plan_op_0::PO_JUMP_REG.0 as i32 {
                            busy_store(&raw mut g);
                            pend_step(&raw mut g);
                            emit_jump_reg(
                                &raw mut g,
                                &raw mut b,
                                i,
                                *src.offset(i as isize),
                                *src.offset(i.wrapping_add(1u32) as isize),
                                pending,
                            );
                            i = i.wrapping_add(2u32);
                            break '_done;
                        } else if (*pi).op as i32 == plan_op_0::PO_LOAD.0 as i32
                            || (*pi).op as i32 == plan_op_0::PO_PARTIAL.0 as i32
                            || (*pi).op as i32 == plan_op_0::PO_COP2.0 as i32
                                && (cop2_index(*src.offset(i as isize)) as u32) < 2u32
                        {
                            pend_step(&raw mut g);
                            g.ld_to = 0u8;
                            if (*pi).op as i32 == plan_op_0::PO_LOAD.0 as i32 {
                                pending = pending.wrapping_add(1);
                                emit_load(&raw mut g, *src.offset(i as isize), pending);
                            } else if (*pi).op as i32 == plan_op_0::PO_PARTIAL.0 as i32 {
                                pending = pending.wrapping_add(1);
                                emit_partial(&raw mut g, *src.offset(i as isize), pending);
                            } else {
                                pending = pending.wrapping_add(1);
                                emit_cop2(&raw mut g, *src.offset(i as isize), pending);
                            }
                            load_done(&raw mut g, rt, (rt != 0u32) as i32);
                            i = i.wrapping_add(1);
                            break;
                        } else {
                            busy_store(&raw mut g);
                            site_here(
                                &raw mut g,
                                &raw mut st,
                                pending,
                                CallPhase::RV32_PH_BEFORE.0 as i32,
                            );
                            site_note(SiteKind::RV32_SITE_EXEC.0 as i32, &raw mut st);
                            flush_cycles(&raw mut g, pending);
                            pending = 0u32;
                            ret = request(env, *src.offset(i as isize), k);
                            resident =
                                (ret == ((rv32rec_reason::RV32REC_X_SYSCALL.0 as i32) << 1i32)
                                    && *src.offset(i as isize) == 0xcu32
                                    && (*env).resident != 0
                                    && (*env).hle as i32 != 0
                                    && g.ready.reg == 0
                                    && g.delayed.reg == 0) as i32;
                            if !first.is_null() && i == 0 {
                                *first = if resident != 0 { 0i32 } else { ret };
                            }
                            if resident != 0 {
                                emit_resident(&raw mut g, pc.wrapping_add((4u32).wrapping_mul(i)));
                            }
                            leave_pending(&raw mut g, pc.wrapping_add((4u32).wrapping_mul(i)), ret);
                            n = i.wrapping_add(1u32);
                            if i.wrapping_add(1u32) < count
                                && (branch_target(
                                    *src.offset(i as isize),
                                    pc.wrapping_add((4u32).wrapping_mul(i)),
                                    &raw mut target,
                                ) != 0
                                    || *src.offset(i as isize) >> 26i32 == 0u32
                                        && *src.offset(i as isize) & 0x3eu32 == 0x8u32)
                            {
                                n = i.wrapping_add(2u32);
                            }
                            if g.seen < n {
                                g.seen = n;
                            }
                            i = i.wrapping_add(resident as u32);
                            break '_done;
                        }
                    }
                }
            }
            busy_store(&raw mut g);
            flush_cycles(&raw mut g, pending);
            if g.ready.reg as i32 != 0 || g.delayed.reg as i32 != 0 {
                leave_pending(
                    &raw mut g,
                    pc.wrapping_add((4u32).wrapping_mul(i)),
                    (rv32rec_reason::RV32REC_X_CUT.0 as i32) << 1i32,
                );
            } else {
                exit_slot(&raw mut g, pc.wrapping_add((4u32).wrapping_mul(i)), 0i32);
            }
        }
    }
    if g.nf_need != 0 && i <= g.nf_need {
        nf_cut = 1u8;
        return 0usize;
    }
    piece_clean(&raw mut g);
    f = 0u32;
    while f < b.nfix {
        if !b.label[b.fix[f as usize].to as usize].is_null() {
            b.fix[f as usize].dest = b.label[b.fix[f as usize].to as usize];
            patch(b.fix[f as usize].site, b.fix[f as usize].dest);
        } else {
            b.fix[f as usize].dest = g.p;
            patch(b.fix[f as usize].site, g.p);
            exit_checked = 1i32;
            ne = g.nexits;
            exit_slot(
                &raw mut g,
                pc.wrapping_add((4u32).wrapping_mul(b.fix[f as usize].to)),
                1i32,
            );
            exit_checked = 0i32;
            if g.nexits > ne
                && (*g.exits.offset(ne as isize)).slot
                    == b.fix[f as usize].dest.offset_from(g.base) as u32
                && b.fix[f as usize].site.offset(4i32 as isize) <= g.end
                && b_dest(b.fix[f as usize].site) == b.fix[f as usize].dest
                && b.fix[f as usize].dest.offset_from(b.fix[f as usize].site) < 0x10000isize
            {
                (*g.exits.offset(ne as isize)).branch =
                    b.fix[f as usize].dest.offset_from(b.fix[f as usize].site) as u16;
            }
        }
        f = f.wrapping_add(1);
    }
    f = 0u32;
    while f < g.ntrap {
        let mut tr: *mut trap = g.trap.offset(f as isize);
        patch((*tr).site, g.p);
        site_note(SiteKind::RV32_SITE_TRAP.0 as i32, &raw mut (*tr).fault);
        piece_state(&raw mut g, &raw mut (*tr).fault);
        flush_main(&raw mut g);
        if (*tr).r#dyn != 0 {
            dyn_commit(&raw mut g);
        }
        rv32rec_dyn = 0u8;
        if (*tr).fault.dload != 0 {
            let mut p: pend = pend {
                reg: (*tr).fault.dload,
                word: (*tr).fault.dword,
            };
            pend_commit(&raw mut g, &raw mut p);
        }
        busy_store_site(&raw mut g, &raw mut (*tr).fault, 1i32);
        flush_cycles(&raw mut g, ((*tr).fault.pending as u32).wrapping_add(1u32));
        li(&raw mut g, Register::T0.0 as i32, (*tr).word);
        emit(
            &raw mut g,
            s_type(
                524usize as i32 + 64i32 + sp_push,
                Register::T0.0 as i32,
                Register::S0.0 as i32,
                2u32,
            ),
        );
        if (*tr).fault.bd != 0 {
            trap_branch(&raw mut g, &raw mut (*tr).br);
        }
        exit_pc(
            &raw mut g,
            (*tr).fault.pc,
            if (*tr).fault.bd as i32 != 0 {
                (rv32rec_reason::RV32REC_X_OVBD.0 as i32) << 1i32
            } else {
                (rv32rec_reason::RV32REC_X_OV.0 as i32) << 1i32
            },
            0i32,
        );
        piece_clean(&raw mut g);
        f = f.wrapping_add(1);
    }
    f = 0u32;
    while f < g.ndue {
        if (*g.due.offset(f as isize)).sel != 0 {
            sel_island(
                &raw mut g,
                g.due.offset(f as isize),
                b.fix[(*g.due.offset(f as isize)).fix as usize].dest,
            );
        } else {
            due_island(
                &raw mut g,
                (*g.due.offset(f as isize)).site,
                (*g.due.offset(f as isize)).target,
                (*g.due.offset(f as isize)).back,
            );
        }
        f = f.wrapping_add(1);
    }
    f = 0u32;
    while f < g.nslow {
        let mut sl: *mut slow = g.slow.offset(f as isize);
        piece_state(&raw mut g, &raw mut (*sl).st);
        if (*sl).guard != 0 {
            let mut fs: [*mut u8; 3] = [
                core::ptr::null_mut(),
                core::ptr::null_mut(),
                core::ptr::null_mut(),
            ];
            let mut gfs: *mut u8 = core::ptr::null_mut();
            patch((*sl).site[0usize], g.p);
            if (*sl).ar != 0 {
                emit(
                    &raw mut g,
                    i_type(0i32, (*sl).ar as i32, 0u32, Register::T0.0 as i32, 0x13u32),
                );
            } else if (*sl).img != 0 {
                emit(
                    &raw mut g,
                    i_type(
                        (*sl).t1_lo as i32,
                        (*sl).t1_v as i32,
                        0u32,
                        Register::T0.0 as i32,
                        0x13u32,
                    ),
                );
            }
            if (*sl).pair == 0 {
                if (*sl).t1_span as i32 <= 0x400i32 {
                    emit(
                        &raw mut g,
                        i_type(
                            10i32,
                            Register::T0.0 as i32,
                            5u32,
                            Register::T1.0 as i32,
                            0x13u32,
                        ),
                    );
                    br = g.p;
                    emit(
                        &raw mut g,
                        b_type(0i32, Register::P1.0 as i32, Register::T1.0 as i32, 1u32),
                    );
                    emit(
                        &raw mut g,
                        i_type(
                            0x3ffi32,
                            Register::T0.0 as i32,
                            7u32,
                            Register::T2.0 as i32,
                            0x13u32,
                        ),
                    );
                    li(
                        &raw mut g,
                        Register::T1.0 as i32,
                        (0x400i32 - (*sl).t1_span as i32) as u32,
                    );
                    fs[2usize] = g.p;
                    emit(
                        &raw mut g,
                        b_type(0i32, Register::T2.0 as i32, Register::T1.0 as i32, 6u32),
                    );
                    li(
                        &raw mut g,
                        Register::T1.0 as i32,
                        ((*env).hw as u32).wrapping_sub((*sl).t1_lo as i32 as u32),
                    );
                    emit(
                        &raw mut g,
                        r_type(
                            0u32,
                            Register::T1.0 as i32,
                            Register::T2.0 as i32,
                            0u32,
                            (*sl).t1_hp as i32,
                            0x33u32,
                        ),
                    );
                    emit_back(&raw mut g, (*sl).t1_cont);
                    patch(br, g.p);
                    emit(
                        &raw mut g,
                        i_type(
                            29i32,
                            Register::T0.0 as i32,
                            5u32,
                            Register::T1.0 as i32,
                            0x13u32,
                        ),
                    );
                    emit(
                        &raw mut g,
                        i_type(
                            -4i32,
                            Register::T1.0 as i32,
                            0u32,
                            Register::T2.0 as i32,
                            0x13u32,
                        ),
                    );
                    emit(
                        &raw mut g,
                        i_type(
                            2i32,
                            Register::T2.0 as i32,
                            3u32,
                            Register::T2.0 as i32,
                            0x13u32,
                        ),
                    );
                    br = g.p;
                    emit(
                        &raw mut g,
                        b_type(0i32, Register::X0.0 as i32, Register::T2.0 as i32, 0u32),
                    );
                    emit(
                        &raw mut g,
                        i_type(
                            3i32,
                            Register::T0.0 as i32,
                            1u32,
                            Register::T2.0 as i32,
                            0x13u32,
                        ),
                    );
                    emit(
                        &raw mut g,
                        i_type(
                            3i32,
                            Register::T2.0 as i32,
                            5u32,
                            Register::T2.0 as i32,
                            0x13u32,
                        ),
                    );
                    li(&raw mut g, Register::T1.0 as i32, 0x1f800000u32);
                    emit(
                        &raw mut g,
                        r_type(
                            0x20u32,
                            Register::T1.0 as i32,
                            Register::T2.0 as i32,
                            0u32,
                            Register::T2.0 as i32,
                            0x33u32,
                        ),
                    );
                    li(
                        &raw mut g,
                        Register::T1.0 as i32,
                        (0x400i32 - (*sl).t1_span as i32) as u32,
                    );
                    fs[0usize] = g.p;
                    emit(
                        &raw mut g,
                        b_type(0i32, Register::T2.0 as i32, Register::T1.0 as i32, 6u32),
                    );
                    li(
                        &raw mut g,
                        Register::T1.0 as i32,
                        ((*env).hw as u32).wrapping_sub((*sl).t1_lo as i32 as u32),
                    );
                    emit(
                        &raw mut g,
                        r_type(
                            0u32,
                            Register::T1.0 as i32,
                            Register::T2.0 as i32,
                            0u32,
                            (*sl).t1_hp as i32,
                            0x33u32,
                        ),
                    );
                    emit_back(&raw mut g, (*sl).t1_cont);
                    patch(br, g.p);
                    patch(fs[0usize], g.p);
                    fs[0usize] = core::ptr::null_mut();
                }
                if (*sl).img != 0 {
                    let mut at: u32 = 0;
                    let mut to_0: u32 = (*env)
                        .copy
                        .wrapping_add((*env).img_find.wrapping_sub((*env).shared as usize) as u32);
                    li(
                        &raw mut g,
                        Register::T1.0 as i32,
                        (0x80200001u32).wrapping_sub((*sl).t1_span as u32),
                    );
                    br = g.p;
                    emit(
                        &raw mut g,
                        b_type(0i32, Register::T1.0 as i32, Register::T0.0 as i32, 5u32),
                    );
                    li(
                        &raw mut g,
                        Register::T2.0 as i32,
                        ((*env).ram as u32).wrapping_sub(0x80000000u32),
                    );
                    emit(
                        &raw mut g,
                        r_type(
                            0u32,
                            Register::T2.0 as i32,
                            (*sl).t1_v as i32,
                            0u32,
                            (*sl).t1_hp as i32,
                            0x33u32,
                        ),
                    );
                    emit_back(&raw mut g, (*sl).cont);
                    patch(br, g.p);
                    li(
                        &raw mut g,
                        Register::T1.0 as i32,
                        (0x200000i32 - (*sl).t1_span as i32) as u32,
                    );
                    at = (*env)
                        .code_seen
                        .wrapping_add((g.p as usize as usize).wrapping_sub((*env).code_host) as u32)
                        as u32;
                    if g.build == 0
                        && (*env).copy != 0
                        && to_0.wrapping_sub(at) as i32 >= -((1i32) << 20i32)
                        && (to_0.wrapping_sub(at) as i32) < (1i32) << 20i32
                    {
                        emit(
                            &raw mut g,
                            j_type(to_0.wrapping_sub(at) as i32, Register::RA.0 as i32),
                        );
                    } else {
                        li(&raw mut g, Register::RA.0 as i32, (*env).img_find as u32);
                        emit(
                            &raw mut g,
                            i_type(
                                0i32,
                                Register::RA.0 as i32,
                                0u32,
                                Register::RA.0 as i32,
                                0x67u32,
                            ),
                        );
                    }
                    gfs = g.p;
                    emit32(&raw mut g, j_type(0i32, Register::X0.0 as i32));
                    emit(
                        &raw mut g,
                        r_type(
                            0u32,
                            Register::T2.0 as i32,
                            (*sl).t1_v as i32,
                            0u32,
                            (*sl).t1_hp as i32,
                            0x33u32,
                        ),
                    );
                    emit_back(&raw mut g, (*sl).cont);
                } else {
                    li(
                        &raw mut g,
                        Register::T1.0 as i32,
                        (0x200000i32 - (*sl).t1_span as i32) as u32,
                    );
                    fs[1usize] = g.p;
                    emit(
                        &raw mut g,
                        b_type(0i32, Register::T0.0 as i32, Register::T1.0 as i32, 6u32),
                    );
                    li(&raw mut g, Register::T2.0 as i32, (*env).ram as u32);
                    emit(
                        &raw mut g,
                        r_type(
                            0u32,
                            Register::T2.0 as i32,
                            (*sl).t1_v as i32,
                            0u32,
                            (*sl).t1_hp as i32,
                            0x33u32,
                        ),
                    );
                    emit_back(&raw mut g, (*sl).cont);
                    if (*sl).sp_first != 0 {
                        patch(fs[1usize], g.p);
                        li(
                            &raw mut g,
                            Register::T1.0 as i32,
                            (0x80200001u32).wrapping_sub((*sl).t1_span as u32),
                        );
                        fs[1usize] = g.p;
                        emit(
                            &raw mut g,
                            b_type(0i32, Register::T1.0 as i32, Register::T0.0 as i32, 5u32),
                        );
                        li(
                            &raw mut g,
                            Register::T2.0 as i32,
                            ((*env).ram as u32).wrapping_sub(0x80000000u32),
                        );
                        emit(
                            &raw mut g,
                            r_type(
                                0u32,
                                Register::T2.0 as i32,
                                (*sl).t1_v as i32,
                                0u32,
                                (*sl).t1_hp as i32,
                                0x33u32,
                            ),
                        );
                        emit_back(&raw mut g, (*sl).cont);
                    }
                }
            }
            let mut k_0: u32 = 0u32;
            while k_0 < 3u32 {
                if !fs[k_0 as usize].is_null() {
                    patch(fs[k_0 as usize], g.p);
                }
                k_0 = k_0.wrapping_add(1);
            }
            if !gfs.is_null() {
                patch(gfs, g.p);
            }
            let mut k_1: u32 = 1u32;
            while k_1 < SLOW_SITES as u32 {
                if !(*sl).site[k_1 as usize].is_null() {
                    patch((*sl).site[k_1 as usize], g.p);
                }
                k_1 = k_1.wrapping_add(1);
            }
            busy_store_site(&raw mut g, &raw mut (*sl).st, 1i32);
            flush_cycles(&raw mut g, (*sl).st.pending as u32);
            if (*sl).st.dload != 0 {
                let mut p_0: pend = pend {
                    reg: (*sl).st.dload,
                    word: (*sl).st.dword,
                };
                pend_publish(&raw mut g, &raw mut p_0, 1i32);
            }
            if (*env).guard_fail != 0 {
                leave_note(
                    PcMode::RV32_PC_CONST.0 as i32,
                    (*sl).st.pc,
                    0u32,
                    HostEffect::RV32_FX_HOST.0 as i32,
                    (*sl).st.dload as i32,
                    (rv32rec_reason::RV32REC_X_GUARD.0 as i32) << 1i32,
                    0i32,
                );
                flush_side(&raw mut g);
                li(&raw mut g, Register::T0.0 as i32, (*sl).st.pc);
                if fits12(pc.wrapping_sub((*sl).st.pc) as i32) != 0 {
                    emit(
                        &raw mut g,
                        i_type(
                            pc.wrapping_sub((*sl).st.pc) as i32,
                            Register::T0.0 as i32,
                            0u32,
                            Register::T1.0 as i32,
                            0x13u32,
                        ),
                    );
                } else {
                    li(&raw mut g, Register::T1.0 as i32, pc);
                }
                shared_jump(&raw mut g, (*env).guard_fail);
            } else {
                li(&raw mut g, Register::T1.0 as i32, (*env).t1_fail as u32);
                li(&raw mut g, Register::T0.0 as i32, pc);
                emit(
                    &raw mut g,
                    s_type(0i32, Register::T0.0 as i32, Register::T1.0 as i32, 2u32),
                );
                li(&raw mut g, Register::T0.0 as i32, (*sl).st.pc);
                emit(
                    &raw mut g,
                    s_type(4i32, Register::T0.0 as i32, Register::T1.0 as i32, 2u32),
                );
                exit_pc(
                    &raw mut g,
                    (*sl).st.pc,
                    (rv32rec_reason::RV32REC_X_GUARD.0 as i32) << 1i32,
                    (*sl).st.dload as i32,
                );
            }
        } else {
            if !(*sl).lut.is_null() && (*sl).call as i32 == rv32_call::RV32_CALL_PARTIAL.0 as i32 {
                let mut hw_lo: i32 = (((*env).hw as u32) << 20i32) as i32 >> 20i32;
                patch((*sl).lut, g.p);
                emit(
                    &raw mut g,
                    i_type(
                        10i32,
                        Register::A1.0 as i32,
                        5u32,
                        Register::T0.0 as i32,
                        0x13u32,
                    ),
                );
                (*sl).site[0usize] = g.p;
                emit(
                    &raw mut g,
                    b_type(0i32, Register::P1.0 as i32, Register::T0.0 as i32, 1u32),
                );
                emit(
                    &raw mut g,
                    i_type(
                        0x3fci32,
                        Register::A1.0 as i32,
                        7u32,
                        Register::T0.0 as i32,
                        0x13u32,
                    ),
                );
                emit(
                    &raw mut g,
                    ((*env).hw as u32).wrapping_sub(hw_lo as u32) & 0xfffff000u32
                        | ((Register::T1.0 as i32) << 7i32) as u32
                        | 0x37u32,
                );
                emit(
                    &raw mut g,
                    r_type(
                        0u32,
                        Register::T1.0 as i32,
                        Register::T0.0 as i32,
                        0u32,
                        Register::T0.0 as i32,
                        0x33u32,
                    ),
                );
                partial_merge(&raw mut g, (*sl).lut_k as i32, (*sl).value as i32, hw_lo);
                if (*sl).exit == 0 {
                    emit(
                        &raw mut g,
                        i_type(
                            0i32,
                            Register::X0.0 as i32,
                            0u32,
                            Register::A0.0 as i32,
                            0x13u32,
                        ),
                    );
                }
                emit_back(&raw mut g, (*sl).cont);
            } else if !(*sl).lut.is_null()
                && (*sl).call as i32 == rv32_call::RV32_CALL_STORE.0 as i32
            {
                let mut hw_lo_0: i32 = (((*env).hw as u32) << 20i32) as i32 >> 20i32;
                let mut k_2: i32 = (*sl).lut_k as i32;
                patch((*sl).lut, g.p);
                emit(
                    &raw mut g,
                    i_type(
                        10i32,
                        Register::A1.0 as i32,
                        5u32,
                        Register::T0.0 as i32,
                        0x13u32,
                    ),
                );
                (*sl).site[0usize] = g.p;
                emit(
                    &raw mut g,
                    b_type(0i32, Register::P1.0 as i32, Register::T0.0 as i32, 1u32),
                );
                emit(
                    &raw mut g,
                    i_type(
                        0x400i32 - ((1i32) << k_2),
                        Register::A1.0 as i32,
                        7u32,
                        Register::T0.0 as i32,
                        0x13u32,
                    ),
                );
                emit(
                    &raw mut g,
                    ((*env).hw as u32).wrapping_sub(hw_lo_0 as u32) & 0xfffff000u32
                        | ((Register::T1.0 as i32) << 7i32) as u32
                        | 0x37u32,
                );
                emit(
                    &raw mut g,
                    r_type(
                        0u32,
                        Register::T1.0 as i32,
                        Register::T0.0 as i32,
                        0u32,
                        Register::T0.0 as i32,
                        0x33u32,
                    ),
                );
                store_at(
                    &raw mut g,
                    k_2,
                    (*sl).value as i32,
                    Register::T0.0 as i32,
                    hw_lo_0,
                );
                if (*sl).exit == 0 {
                    emit(
                        &raw mut g,
                        i_type(
                            0i32,
                            Register::X0.0 as i32,
                            0u32,
                            Register::A0.0 as i32,
                            0x13u32,
                        ),
                    );
                }
                emit_back(&raw mut g, (*sl).cont);
            } else if !(*sl).lut.is_null() {
                let mut hw_lo_1: i32 = (((*env).hw as u32) << 20i32) as i32 >> 20i32;
                patch((*sl).lut, g.p);
                g.ld_host = (*sl).ld;
                emit(
                    &raw mut g,
                    i_type(
                        10i32,
                        if (*sl).ar as i32 != 0 {
                            (*sl).ar as i32
                        } else {
                            Register::A1.0 as i32
                        },
                        5u32,
                        Register::T0.0 as i32,
                        0x13u32,
                    ),
                );
                br = g.p;
                emit(
                    &raw mut g,
                    b_type(0i32, Register::P1.0 as i32, Register::T0.0 as i32, 1u32),
                );
                emit(
                    &raw mut g,
                    i_type(
                        0x3ffi32,
                        if (*sl).ar as i32 != 0 {
                            (*sl).ar as i32
                        } else {
                            Register::A1.0 as i32
                        },
                        7u32,
                        Register::T0.0 as i32,
                        0x13u32,
                    ),
                );
                emit(
                    &raw mut g,
                    ((*env).hw as u32).wrapping_sub(hw_lo_1 as u32) & 0xfffff000u32
                        | ((Register::T1.0 as i32) << 7i32) as u32
                        | 0x37u32,
                );
                emit(
                    &raw mut g,
                    r_type(
                        0u32,
                        Register::T1.0 as i32,
                        Register::T0.0 as i32,
                        0u32,
                        Register::T0.0 as i32,
                        0x33u32,
                    ),
                );
                load_at(&raw mut g, (*sl).lut_k as i32, hw_lo_1);
                emit_back(&raw mut g, (*sl).cont);
                patch(br, g.p);
                if (*sl).ar as i32 != 0 && (*sl).site[0usize].is_null() {
                    emit(
                        &raw mut g,
                        i_type(0i32, (*sl).ar as i32, 0u32, Register::A1.0 as i32, 0x13u32),
                    );
                    (*sl).ar = 0u8;
                }
                lut_addr(&raw mut g, sl, 0i32, 0u32);
                load_at(&raw mut g, (*sl).lut_k as i32, 0i32);
                emit_back(&raw mut g, (*sl).cont);
            }
            if (*sl).ar != 0 {
                if (g.p as usize as usize)
                    .wrapping_add((if g.rvc as i32 != 0 { 2i32 } else { 4i32 }) as usize)
                    & 2usize
                    != 0
                {
                    emit16(&raw mut g, C_NOP as u16);
                }
                let mut k_3: u32 = 0u32;
                while k_3 < SLOW_SITES as u32 {
                    if !(*sl).site[k_3 as usize].is_null() {
                        patch((*sl).site[k_3 as usize], g.p);
                        (*sl).site[k_3 as usize] = core::ptr::null_mut();
                    }
                    k_3 = k_3.wrapping_add(1);
                }
                emit(
                    &raw mut g,
                    i_type(0i32, (*sl).ar as i32, 0u32, Register::A1.0 as i32, 0x13u32),
                );
            }
            if slow_stub(&raw mut g, sl) == 0 {
                let mut k_4: u32 = 0u32;
                while k_4 < SLOW_SITES as u32 {
                    if !(*sl).site[k_4 as usize].is_null() {
                        patch((*sl).site[k_4 as usize], g.p);
                    }
                    k_4 = k_4.wrapping_add(1);
                }
                site_note(SiteKind::RV32_SITE_SLOW.0 as i32, &raw mut (*sl).st);
                slow_call(&raw mut g, sl);
            }
        }
        f = f.wrapping_add(1);
    }
    br_choice = br_choice.wrapping_mul(33u32).wrapping_add(i);
    *words = i;
    *covered = if i > g.seen { i } else { g.seen };
    *nexits = g.nexits;
    (if patch_failed != 0 || emit_over as i32 != 0 {
        0isize
    } else {
        g.p.offset_from(out as *mut u8)
    }) as usize
}
unsafe fn rej_add(mut rj: *mut rej, mut site: *mut u8) {
    let previous3 = (*rj).n;
    (*rj).n = (*rj).n.wrapping_add(1);
    (*rj).site[previous3 as usize] = site;
}
unsafe fn rej_branch(mut g: *mut Generator, mut rj: *mut rej, mut insn: u32) {
    rej_add(rj, (*g).p);
    emit(g, insn);
}
unsafe fn ram_lw(mut g: *mut Generator, mut rd: i32, mut off: u32) {
    if fits12(off as i32) != 0 {
        emit(
            g,
            i_type(off as i32, Register::A2.0 as i32, 2u32, rd, 0x3u32),
        );
    } else {
        li(g, Register::T2.0 as i32, off);
        emit(
            g,
            r_type(
                0u32,
                Register::T2.0 as i32,
                Register::A2.0 as i32,
                0u32,
                Register::T2.0 as i32,
                0x33u32,
            ),
        );
        emit(g, i_type(0i32, Register::T2.0 as i32, 2u32, rd, 0x3u32));
    };
}
unsafe fn ram_is(mut g: *mut Generator, mut rj: *mut rej, mut off: u32, mut v: u32) {
    ram_lw(g, Register::T0.0 as i32, off);
    li(g, Register::T1.0 as i32, v);
    rej_branch(
        g,
        rj,
        b_type(0i32, Register::T1.0 as i32, Register::T0.0 as i32, 1u32),
    );
}
unsafe fn ram_range(
    mut g: *mut Generator,
    mut rj: *mut rej,
    mut o: i32,
    mut v: i32,
    mut n: u32,
) {
    emit(g, i_type(3i32, v, 7u32, Register::T0.0 as i32, 0x13u32));
    rej_branch(
        g,
        rj,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
    );
    li(g, Register::T0.0 as i32, 0x5f800000u32);
    emit(
        g,
        r_type(
            0u32,
            Register::T0.0 as i32,
            v,
            7u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    rej_branch(
        g,
        rj,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
    );
    li(g, Register::T0.0 as i32, 0x1fffffu32);
    emit(g, r_type(0u32, Register::T0.0 as i32, v, 7u32, o, 0x33u32));
    li(g, Register::T0.0 as i32, (0x200000u32).wrapping_sub(n));
    rej_branch(g, rj, b_type(0i32, o, Register::T0.0 as i32, 6u32));
}
unsafe fn tcb_apart(
    mut g: *mut Generator,
    mut rj: *mut rej,
    mut breg: i32,
    mut bc: u32,
    mut m: u32,
) {
    let mut skip: *mut u8 = core::ptr::null_mut();
    if breg != 0 {
        emit(
            g,
            i_type(m as i32, breg, 0u32, Register::T0.0 as i32, 0x13u32),
        );
    } else {
        li(g, Register::T0.0 as i32, bc.wrapping_add(m));
    }
    skip = (*g).p;
    emit(
        g,
        b_type(0i32, Register::T0.0 as i32, Register::T3.0 as i32, 7u32),
    );
    emit(
        g,
        i_type(
            EmitFlags::B_TCB_SIZE.0 as i32,
            Register::T3.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    if breg == 0 {
        li(g, Register::T0.0 as i32, bc);
        breg = Register::T0.0 as i32;
    }
    rej_branch(g, rj, b_type(0i32, Register::T1.0 as i32, breg, 6u32));
    patch(skip, (*g).p);
}
unsafe fn regs_zero8(mut g: *mut Generator, mut rj: *mut rej, mut off: i32) {
    emit(
        g,
        i_type(
            off,
            Register::S0.0 as i32,
            4u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    rej_branch(
        g,
        rj,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
    );
}
unsafe fn regs_zero32(mut g: *mut Generator, mut rj: *mut rej, mut off: i32) {
    emit(
        g,
        i_type(
            off,
            Register::S0.0 as i32,
            2u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    rej_branch(
        g,
        rj,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
    );
}
#[unsafe(no_mangle)]
#[cold]
unsafe extern "C" fn rv32rec_resident(
    mut out: *mut c_void,
    mut room: usize,
    mut env: *const rv32rec_env,
    mut rs: *const rv32rec_resident,
) -> usize {
    let mut g: Generator = Generator {
        p: out as *mut u8,
        base: out as *mut u8,
        c_call: core::ptr::null_mut(),
        env,
        exits: core::ptr::null_mut::<rv32rec_exit>(),
        nexits: 0,
        trap: core::ptr::null_mut::<trap>(),
        ntrap: 0,
        slow: core::ptr::null_mut::<slow>(),
        nslow: 0,
        due: core::ptr::null_mut::<due>(),
        ndue: 0,
        nsel: 0,
        nf_need: 0,
        at: FaultSite { pc: 0, bd: 0 },
        gte_clr: 0,
        ready: pend { reg: 0, word: 0 },
        delayed: pend { reg: 0, word: 0 },
        cur: pend { reg: 0, word: 0 },
        step: 0,
        r#dyn: 0,
        rvc: 0,
        relax: 0,
        build: 0,
        seen: 0,
        cached: [0; 8],
        victim: 0,
        pinned: 0,
        dirty: 0,
        ld_to: 0,
        ld_in: 0,
        ld_host: 0,
        bpc: 0,
        hp_mask: 0,
        t1: 0,
        end: core::ptr::null_mut(),
        gte: 0,
        gte_lat: 0,
        gte_pc: 0,
        md: 0,
        md_lat: 0,
        md_pc: 0,
        bz: 0,
        bz_lat: 0,
        bz_slow: 0,
        bz_n: 0,
        bz_pc: 0,
    };
    let mut rj: rej = rej {
        site: [core::ptr::null_mut(); 160],
        n: 0u32,
    };
    let mut exit_case: *mut u8 = core::ptr::null_mut();
    let mut join: *mut u8 = core::ptr::null_mut();
    let mut r#loop: *mut u8 = core::ptr::null_mut();
    let mut done: *mut u8 = core::ptr::null_mut();
    let mut next: *mut u8 = core::ptr::null_mut();
    let mut t_off: *mut u8 = core::ptr::null_mut();
    let mut t_done: *mut u8 = core::ptr::null_mut();
    let mut k: u32 = 0;
    let mut i: u32 = 0;
    sp_push = 0i32;
    tick_live = (*env).tick_live;
    if room < 4096usize {
        return 0usize;
    }
    patch_failed = 0i32;
    emit(
        &raw mut g,
        i_type(
            -1i32,
            fixed_reg[4usize] as i32,
            0u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            2i32,
            Register::T0.0 as i32,
            3u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 0u32),
    );
    li(&raw mut g, Register::T0.0 as i32, 0x80001000u32);
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::T0.0 as i32, fixed_reg[31usize] as i32, 0u32),
    );
    regs_zero8(&raw mut g, &raw mut rj, 812usize as i32 + STATE_K + sp_push);
    regs_zero8(&raw mut g, &raw mut rj, 814usize as i32 + STATE_K + sp_push);
    regs_zero8(&raw mut g, &raw mut rj, 816usize as i32 + STATE_K + sp_push);
    regs_zero8(&raw mut g, &raw mut rj, 817usize as i32 + STATE_K + sp_push);
    regs_zero32(&raw mut g, &raw mut rj, 820usize as i32 + STATE_K + sp_push);
    regs_zero32(&raw mut g, &raw mut rj, 824usize as i32 + STATE_K + sp_push);
    regs_zero32(&raw mut g, &raw mut rj, 832usize as i32 + STATE_K + sp_push);
    emit(
        &raw mut g,
        i_type(
            184usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::A0.0 as i32,
            0x3u32,
        ),
    );
    li(
        &raw mut g,
        Register::T0.0 as i32,
        (1u32) << 16i32 | (1u32) << 22i32,
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T0.0 as i32,
            Register::A0.0 as i32,
            7u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
    );
    emit(
        &raw mut g,
        i_type(
            164usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            23i32,
            Register::T0.0 as i32,
            5u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            1i32,
            Register::T0.0 as i32,
            7u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
    );
    emit(
        &raw mut g,
        i_type(
            188usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0x300i32,
            Register::T0.0 as i32,
            7u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
    );
    li(
        &raw mut g,
        Register::T1.0 as i32,
        ((*env).hw as u32).wrapping_add(0x1070u32),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::T1.0 as i32,
            2u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            4i32,
            Register::T1.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            7u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
    );
    emit(
        &raw mut g,
        i_type(
            804usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::A6.0 as i32,
            0x3u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::X0.0 as i32, Register::A6.0 as i32, 0u32),
    );
    li(
        &raw mut g,
        Register::T0.0 as i32,
        ((4u32) << 16i32).wrapping_add(1u32),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::T0.0 as i32, Register::A6.0 as i32, 7u32),
    );
    emit(
        &raw mut g,
        i_type(
            800i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::A5.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            16i32,
            Register::A5.0 as i32,
            5u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
    );
    li(&raw mut g, Register::A2.0 as i32, (*env).ram as u32);
    li(&raw mut g, Register::T0.0 as i32, 0x1fffffu32);
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T0.0 as i32,
            Register::A1.0 as i32,
            7u32,
            Register::A3.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::A3.0 as i32,
            Register::A2.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::T0.0 as i32,
            2u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0xci32,
            Register::X0.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::T1.0 as i32, Register::T0.0 as i32, 1u32),
    );
    k = 0u32;
    while k < 4u32 {
        ram_is(
            &raw mut g,
            &raw mut rj,
            (0x80u32).wrapping_add((4u32).wrapping_mul(k)),
            (*rs).vector[k as usize],
        );
        k = k.wrapping_add(1);
    }
    li(&raw mut g, Register::A0.0 as i32, (*rs).handler_pc);
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::A0.0 as i32,
            Register::A2.0 as i32,
            0u32,
            Register::A0.0 as i32,
            0x33u32,
        ),
    );
    k = 0u32;
    while k < 45u32 {
        emit(
            &raw mut g,
            i_type(
                (4u32).wrapping_mul(k) as i32,
                Register::A0.0 as i32,
                2u32,
                Register::T0.0 as i32,
                0x3u32,
            ),
        );
        li(&raw mut g, Register::T1.0 as i32, (*rs).handler[k as usize]);
        rej_branch(
            &raw mut g,
            &raw mut rj,
            b_type(0i32, Register::T1.0 as i32, Register::T0.0 as i32, 1u32),
        );
        k = k.wrapping_add(1);
    }
    ram_is(
        &raw mut g,
        &raw mut rj,
        EmitFlags::B_CALLBACK.0 as i32 as u32,
        (*rs).callback_op,
    );
    ram_lw(
        &raw mut g,
        Register::T1.0 as i32,
        EmitFlags::B_EXCB.0 as i32 as u32,
    );
    ram_range(
        &raw mut g,
        &raw mut rj,
        Register::T6.0 as i32,
        Register::T1.0 as i32,
        32u32,
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T6.0 as i32,
            Register::A2.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::T0.0 as i32,
            2u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    li(
        &raw mut g,
        Register::T1.0 as i32,
        EmitFlags::B_ENTRY.0 as i32 as u32,
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::T1.0 as i32, Register::T0.0 as i32, 1u32),
    );
    ram_is(
        &raw mut g,
        &raw mut rj,
        EmitFlags::B_ENTRY.0 as i32 as u32,
        0u32,
    );
    ram_is(
        &raw mut g,
        &raw mut rj,
        (EmitFlags::B_ENTRY.0 as i32 + 4i32) as u32,
        0u32,
    );
    ram_is(
        &raw mut g,
        &raw mut rj,
        (EmitFlags::B_ENTRY.0 as i32 + 8i32) as u32,
        EmitFlags::B_CALLBACK.0 as i32 as u32,
    );
    ram_lw(
        &raw mut g,
        Register::T1.0 as i32,
        EmitFlags::B_PCB.0 as i32 as u32,
    );
    ram_range(
        &raw mut g,
        &raw mut rj,
        Register::T5.0 as i32,
        Register::T1.0 as i32,
        4u32,
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T5.0 as i32,
            Register::A2.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::T0.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    ram_range(
        &raw mut g,
        &raw mut rj,
        Register::T3.0 as i32,
        Register::T1.0 as i32,
        EmitFlags::B_TCB_SIZE.0 as i32 as u32,
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T3.0 as i32,
            Register::A2.0 as i32,
            0u32,
            Register::T4.0 as i32,
            0x33u32,
        ),
    );
    tcb_apart(&raw mut g, &raw mut rj, 0i32, 0x80u32, 16u32);
    tcb_apart(
        &raw mut g,
        &raw mut rj,
        0i32,
        (*rs).handler_pc,
        (4i32 * 45i32) as u32,
    );
    tcb_apart(
        &raw mut g,
        &raw mut rj,
        0i32,
        EmitFlags::B_PCB.0 as i32 as u32,
        4u32,
    );
    tcb_apart(
        &raw mut g,
        &raw mut rj,
        0i32,
        EmitFlags::B_EXCB.0 as i32 as u32,
        4u32,
    );
    tcb_apart(
        &raw mut g,
        &raw mut rj,
        0i32,
        EmitFlags::B_EXC_SP.0 as i32 as u32,
        4u32,
    );
    tcb_apart(
        &raw mut g,
        &raw mut rj,
        0i32,
        EmitFlags::B_EEXIT_PTR.0 as i32 as u32,
        4u32,
    );
    tcb_apart(&raw mut g, &raw mut rj, Register::T5.0 as i32, 0u32, 4u32);
    tcb_apart(&raw mut g, &raw mut rj, Register::T6.0 as i32, 0u32, 32u32);
    tcb_apart(
        &raw mut g,
        &raw mut rj,
        0i32,
        EmitFlags::B_ENTRY.0 as i32 as u32,
        12u32,
    );
    tcb_apart(
        &raw mut g,
        &raw mut rj,
        0i32,
        EmitFlags::B_CALLBACK.0 as i32 as u32,
        4u32,
    );
    tcb_apart(&raw mut g, &raw mut rj, Register::A3.0 as i32, 0u32, 4u32);
    li(&raw mut g, Register::T1.0 as i32, (*env).page_code as u32);
    emit(
        &raw mut g,
        i_type(
            12i32,
            Register::T3.0 as i32,
            5u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T0.0 as i32,
            Register::T1.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::T0.0 as i32,
            4u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
    );
    emit(
        &raw mut g,
        i_type(
            EmitFlags::B_TCB_SIZE.0 as i32 - 1i32,
            Register::T3.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            12i32,
            Register::T0.0 as i32,
            5u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T0.0 as i32,
            Register::T1.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::T0.0 as i32,
            4u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
    );
    li(
        &raw mut g,
        Register::T1.0 as i32,
        ((*env).blocks as u32).wrapping_add(EmitFlags::B_CALLBACK.0 as i32 as u32),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::T1.0 as i32,
            2u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 0u32),
    );
    emit(
        &raw mut g,
        i_type(
            -16i32,
            Register::T0.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    li(
        &raw mut g,
        Register::T2.0 as i32,
        EmitFlags::B_CALLBACK.0 as i32 as u32,
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::T2.0 as i32, Register::T1.0 as i32, 1u32),
    );
    emit(
        &raw mut g,
        i_type(
            -16i32 - 4i32,
            Register::T0.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            (rv32rec_reason::RV32REC_X_HLE.0 as i32) << 1i32,
            Register::X0.0 as i32,
            0u32,
            Register::T2.0 as i32,
            0x13u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::T2.0 as i32, Register::T1.0 as i32, 1u32),
    );
    if tick_live != 0 {
        t_off = tick_test(&raw mut g, Register::T0.0 as i32);
        emit(
            &raw mut g,
            i_type(
                tick_lo(1usize),
                Register::T2.0 as i32,
                4u32,
                Register::T2.0 as i32,
                0x3u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0u32,
                Register::T2.0 as i32,
                Register::S3.0 as i32,
                1u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                -1i32,
                Register::X0.0 as i32,
                0u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0u32,
                Register::T2.0 as i32,
                Register::T1.0 as i32,
                1u32,
                Register::T1.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0x20u32,
                Register::T1.0 as i32,
                Register::A5.0 as i32,
                7u32,
                Register::T1.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::T0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0x4u32,
                0i32,
                Register::T0.0 as i32,
                4u32,
                Register::A5.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                16i32,
                Register::T0.0 as i32,
                5u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
        t_done = g.p;
        emit(&raw mut g, j_type(0i32, Register::X0.0 as i32));
        patch(t_off, g.p);
    }
    emit(
        &raw mut g,
        r_type(
            0x1u32,
            Register::A6.0 as i32,
            Register::S3.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0x1u32,
            Register::A6.0 as i32,
            Register::S3.0 as i32,
            3u32,
            Register::T1.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::A5.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::A5.0 as i32,
            Register::T0.0 as i32,
            3u32,
            Register::T2.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T2.0 as i32,
            Register::T1.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0x4u32,
            0i32,
            Register::T0.0 as i32,
            4u32,
            Register::A5.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            16i32,
            Register::T0.0 as i32,
            5u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            16i32,
            Register::T1.0 as i32,
            1u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            6u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    if !t_done.is_null() {
        patch(t_done, g.p);
    }
    emit(
        &raw mut g,
        i_type(
            528usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::A4.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T0.0 as i32,
            Register::A4.0 as i32,
            0u32,
            Register::A4.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            1i32 + 48i32,
            Register::X0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0x1u32,
            Register::A6.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::A5.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            16i32,
            Register::T0.0 as i32,
            5u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            784usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0x20u32,
            Register::A4.0 as i32,
            Register::T1.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x33u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::T1.0 as i32, Register::T0.0 as i32, 5u32),
    );
    emit(
        &raw mut g,
        i_type(
            1i32 + 48i32 + 1i32,
            Register::X0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0x1u32,
            Register::A6.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::A5.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            16i32,
            Register::T0.0 as i32,
            5u32,
            Register::A7.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            16i32,
            Register::A6.0 as i32,
            5u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T0.0 as i32,
            Register::A7.0 as i32,
            0u32,
            Register::A7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            EmitFlags::B_SAVE_CYCLES.0 as i32 + EmitFlags::B_RETURN_CYCLES.0 as i32,
            Register::A7.0 as i32,
            0u32,
            Register::A7.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            780i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            776usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0x20u32,
            Register::T0.0 as i32,
            Register::A4.0 as i32,
            0u32,
            Register::T2.0 as i32,
            0x33u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::T1.0 as i32, Register::T2.0 as i32, 7u32),
    );
    emit(
        &raw mut g,
        r_type(
            0x20u32,
            Register::T2.0 as i32,
            Register::T1.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::T0.0 as i32, Register::A7.0 as i32, 7u32),
    );
    emit(
        &raw mut g,
        i_type(
            532usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            (*rs).events as i32,
            Register::T0.0 as i32,
            5u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 1u32),
    );
    emit(
        &raw mut g,
        i_type(
            696usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            0u32,
            Register::T2.0 as i32,
            0x13u32,
        ),
    );
    r#loop = g.p;
    done = g.p;
    emit(
        &raw mut g,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 0u32),
    );
    emit(
        &raw mut g,
        i_type(
            1i32,
            Register::T0.0 as i32,
            7u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    next = g.p;
    emit(
        &raw mut g,
        b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 0u32),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::T2.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0x20u32,
            Register::A4.0 as i32,
            Register::T1.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x33u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::T1.0 as i32, Register::A7.0 as i32, 5u32),
    );
    patch(next, g.p);
    emit(
        &raw mut g,
        i_type(
            1i32,
            Register::T0.0 as i32,
            5u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            4i32,
            Register::T2.0 as i32,
            0u32,
            Register::T2.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        j_type(r#loop.offset_from(g.p) as i32, Register::X0.0 as i32),
    );
    patch(done, g.p);
    emit(
        &raw mut g,
        i_type(
            828usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::A1.0 as i32, Register::T0.0 as i32, 0u32),
    );
    emit(
        &raw mut g,
        i_type(
            4i32,
            Register::A1.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::T1.0 as i32, Register::T0.0 as i32, 0u32),
    );
    li(
        &raw mut g,
        Register::T1.0 as i32,
        EmitFlags::B_CALLBACK.0 as i32 as u32,
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::T1.0 as i32, Register::T0.0 as i32, 0u32),
    );
    li(&raw mut g, Register::T1.0 as i32, 0x1fffffffu32);
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            7u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            -0x80i32,
            Register::T0.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            16i32,
            Register::T1.0 as i32,
            3u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 1u32),
    );
    li(&raw mut g, Register::T1.0 as i32, (*rs).handler_pc);
    emit(
        &raw mut g,
        r_type(
            0x20u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            4i32 * 45i32,
            Register::T1.0 as i32,
            3u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    rej_branch(
        &raw mut g,
        &raw mut rj,
        b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 1u32),
    );
    emit(
        &raw mut g,
        i_type(
            184usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::A0.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            -64i32,
            Register::A0.0 as i32,
            7u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            15i32,
            Register::A0.0 as i32,
            7u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            2i32,
            Register::T1.0 as i32,
            1u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            6u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    k = 0u32;
    while (k as usize) < FIXED {
        emit(
            &raw mut g,
            s_type(
                8i32 + 4i32 * fixed_guest[k as usize] as i32,
                fixed_host[k as usize] as i32,
                Register::T4.0 as i32,
                2u32,
            ),
        );
        k = k.wrapping_add(1);
    }
    i = 1u32;
    while i < 32u32 {
        if !(fixed_reg[i as usize] as i32 != 0 || i == 26u32) {
            emit(
                &raw mut g,
                i_type(
                    ((64i32 + sp_push) as u32).wrapping_add((4u32).wrapping_mul(i)) as i32,
                    Register::S0.0 as i32,
                    2u32,
                    Register::T1.0 as i32,
                    0x3u32,
                ),
            );
            emit(
                &raw mut g,
                s_type(
                    (8u32).wrapping_add((4u32).wrapping_mul(i)) as i32,
                    Register::T1.0 as i32,
                    Register::T4.0 as i32,
                    2u32,
                ),
            );
        }
        i = i.wrapping_add(1);
    }
    emit(
        &raw mut g,
        i_type(
            1i32,
            Register::X0.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    exit_case = g.p;
    emit(
        &raw mut g,
        b_type(0i32, Register::T1.0 as i32, fixed_reg[4usize] as i32, 1u32),
    );
    emit(
        &raw mut g,
        i_type(
            0x404i32,
            Register::T0.0 as i32,
            7u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0x404i32,
            Register::T1.0 as i32,
            4u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            1i32,
            Register::T1.0 as i32,
            3u32,
            fixed_reg[2usize] as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(
            8i32 + 4i32 * 2i32,
            fixed_reg[2usize] as i32,
            Register::T4.0 as i32,
            2u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            !(0x404i32),
            Register::T0.0 as i32,
            7u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    join = g.p;
    emit(&raw mut g, j_type(0i32, Register::X0.0 as i32));
    patch(exit_case, g.p);
    emit(
        &raw mut g,
        i_type(
            0x404i32,
            Register::T0.0 as i32,
            6u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    patch(join, g.p);
    emit(
        &raw mut g,
        i_type(
            4i32,
            Register::A1.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(136i32, Register::T1.0 as i32, Register::T4.0 as i32, 2u32),
    );
    emit(
        &raw mut g,
        s_type(
            64i32 + sp_push + 4i32 * 26i32,
            Register::T1.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            64i32 + sp_push + 4i32 * 33i32,
            Register::S0.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(140i32, Register::T1.0 as i32, Register::T4.0 as i32, 2u32),
    );
    emit(
        &raw mut g,
        i_type(
            64i32 + sp_push + 4i32 * 32i32,
            Register::S0.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(144i32, Register::T1.0 as i32, Register::T4.0 as i32, 2u32),
    );
    emit(
        &raw mut g,
        s_type(148i32, Register::T0.0 as i32, Register::T4.0 as i32, 2u32),
    );
    emit(
        &raw mut g,
        i_type(
            (R3000Aexception::R3000E_Syscall.0 as i32) << 2i32,
            Register::X0.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(152i32, Register::T1.0 as i32, Register::T4.0 as i32, 2u32),
    );
    emit(
        &raw mut g,
        s_type(
            188usize as i32 + 64i32 + sp_push,
            Register::T1.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(
            192usize as i32 + 64i32 + sp_push,
            Register::A1.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            -16i32,
            Register::T0.0 as i32,
            7u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0x3ci32,
            Register::T0.0 as i32,
            7u32,
            Register::T2.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            2i32,
            Register::T2.0 as i32,
            5u32,
            Register::T2.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T2.0 as i32,
            Register::T1.0 as i32,
            6u32,
            Register::T1.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(
            184usize as i32 + 64i32 + sp_push,
            Register::T1.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            1i32 + 48i32 + 1i32,
            Register::X0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0x1u32,
            Register::A6.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::A5.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            16i32,
            Register::T0.0 as i32,
            5u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T0.0 as i32,
            Register::A4.0 as i32,
            0u32,
            Register::A4.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            EmitFlags::B_SAVE_CYCLES.0 as i32,
            Register::A4.0 as i32,
            0u32,
            Register::A4.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(
            784usize as i32 + 64i32 + sp_push,
            Register::A4.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            16i32,
            Register::A6.0 as i32,
            5u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T0.0 as i32,
            Register::A4.0 as i32,
            0u32,
            Register::A4.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            EmitFlags::B_RETURN_CYCLES.0 as i32,
            Register::A4.0 as i32,
            0u32,
            Register::A4.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(
            528usize as i32 + 64i32 + sp_push,
            Register::A4.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0x4u32,
            0i32,
            Register::A6.0 as i32,
            4u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(
            800i32 + 64i32 + sp_push,
            Register::T0.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    li(&raw mut g, Register::T0.0 as i32, (*rs).callback_op);
    emit(
        &raw mut g,
        s_type(
            524usize as i32 + 64i32 + sp_push,
            Register::T0.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            1i32,
            Register::X0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(
            815usize as i32 + 64i32 + sp_push,
            Register::T0.0 as i32,
            Register::S0.0 as i32,
            0u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            R3000Abdt::R3000A_BRANCH_HLE_RETURN.0 as i32,
            Register::X0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(
            813usize as i32 + 64i32 + sp_push,
            Register::T0.0 as i32,
            Register::S0.0 as i32,
            0u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::X0.0 as i32,
            0u32,
            Register::S3.0 as i32,
            0x13u32,
        ),
    );
    if tick_live != 0 {
        t_off = tick_test(&raw mut g, Register::T1.0 as i32);
        emit(
            &raw mut g,
            i_type(
                tick_lo(1usize),
                Register::T2.0 as i32,
                4u32,
                Register::T1.0 as i32,
                0x3u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0x4u32,
                0i32,
                Register::A6.0 as i32,
                4u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::T0.0 as i32,
                5u32,
                Register::S3.0 as i32,
                0x33u32,
            ),
        );
        patch(t_off, g.p);
    }
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::X0.0 as i32,
            0u32,
            Register::S4.0 as i32,
            0x13u32,
        ),
    );
    li(&raw mut g, Register::T0.0 as i32, (*env).budget as u32);
    emit(
        &raw mut g,
        s_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 2u32),
    );
    if (*env).cb != 0 {
        li(
            &raw mut g,
            Register::T0.0 as i32,
            ((*env).cb as u32).wrapping_add(0u32),
        );
        emit(
            &raw mut g,
            s_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 2u32),
        );
    }
    emit(
        &raw mut g,
        i_type(
            1i32,
            Register::X0.0 as i32,
            0u32,
            Register::A0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    k = 0u32;
    while k < rj.n {
        patch(rj.site[k as usize], g.p);
        k = k.wrapping_add(1);
    }
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::X0.0 as i32,
            0u32,
            Register::A0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    if patch_failed != 0 || g.p.offset_from(out as *mut u8) as usize > room {
        return 0usize;
    }
    g.p.offset_from(out as *mut u8) as usize
}
unsafe fn translate_both(
    mut out: *mut c_void,
    mut room: usize,
    mut env: *const rv32rec_env,
    mut pc: u32,
    mut src: *const u32,
    mut count: u32,
    mut words: *mut u32,
    mut covered: *mut u32,
    mut exits: *mut rv32rec_exit,
    mut nexits: *mut u32,
    mut first: *mut i32,
    mut step: i32,
) -> usize {
    let mut n: usize = 0;
    tail_far = 0u8;
    nf_off = 0u8;
    rv32rec_room_short = 0u8;
    memset(
        &raw mut lab_unknown as *mut u8 as *mut c_void,
        0i32,
        core::mem::size_of::<[u8; 128]>(),
    );
    let mut lab_tries: u32 = 0u32;
    loop {
        memset(
            &raw mut rel.mark as *mut u8 as *mut c_void,
            0i32,
            rel.marked as usize,
        );
        rel.marked = 0u32;
        rel.pc = pc;
        rel.r#final = 0u8;
        rel.n = 0u32;
        br_choice = 0u32;
        let mut pass: u32 = 0u32;
        loop {
            let mut choice: u32 = br_choice;
            let mut n0: u32 = rel.n;
            let mut changed: i32 = 0;
            rel.base = out as *const u8;
            rel.n = 0u32;
            rel.moved = 0u8;
            rel.lost = rel.moved;
            rel.again = rel.lost;
            br_choice = 0u32;
            plan_kept = (pass > 0u32) as i32;
            n = translate(
                out, room, env, pc, src, count, words, covered, exits, nexits, first, step,
            );
            if emit_over as i32 != 0 || tail_far as i32 != 0 || rel.r#final as i32 != 0 {
                break;
            }
            changed =
                (pass != 0 && (rel.moved as i32 != 0 || rel.n != n0 || br_choice != choice)) as i32;
            if if n != 0 {
                (changed == 0) as i32
            } else {
                (rel.again == 0 && rel.lost == 0) as i32
            } != 0
            {
                break;
            }
            if pass != 0 || rel.lost as i32 != 0 || changed != 0 {
                rel.r#final = 1u8;
            }
            pass = pass.wrapping_add(1);
        }
        if lab_again != 0 && emit_over == 0 {
            lab_again = 0i32;
            lab_tries = lab_tries.wrapping_add(1);
            if lab_tries > 8u32 {
                memset(
                    &raw mut lab_unknown as *mut u8 as *mut c_void,
                    1i32,
                    core::mem::size_of::<[u8; 128]>(),
                );
            }
        } else if nf_cut != 0 {
            nf_cut = 0u8;
            nf_off = 1u8;
            emit_over = 0u8;
        } else {
            if emit_over == 0 {
                break;
            }
            emit_over = 0u8;
            rv32rec_emit_drops = rv32rec_emit_drops.wrapping_add(1);
            if emit_over_at != 0 && step == 0 && emit_over_at < count {
                count = emit_over_at;
            } else {
                n = 0usize;
                break;
            }
        }
    }
    rel.n = 0u32;
    tail_far = 0u8;
    n
}
#[unsafe(no_mangle)]
unsafe extern "C" fn rv32rec_translate(
    mut out: *mut c_void,
    mut room: usize,
    mut env: *const rv32rec_env,
    mut pc: u32,
    mut src: *const u32,
    mut count: u32,
    mut words: *mut u32,
    mut covered: *mut u32,
    mut exits: *mut rv32rec_exit,
    mut nexits: *mut u32,
    mut first: *mut i32,
) -> usize {
    if !first.is_null() {
        *first = 0i32;
    }
    translate_both(
        out, room, env, pc, src, count, words, covered, exits, nexits, first, 0i32,
    )
}
#[unsafe(no_mangle)]
unsafe extern "C" fn rv32rec_translate_step(
    mut out: *mut c_void,
    mut room: usize,
    mut env: *const rv32rec_env,
    mut pc: u32,
    mut src: *const u32,
    mut count: u32,
    mut words: *mut u32,
    mut covered: *mut u32,
) -> usize {
    let mut nexits: u32 = 0;
    translate_both(
        out,
        room,
        env,
        pc,
        src,
        count,
        words,
        covered,
        core::ptr::null_mut::<rv32rec_exit>(),
        &raw mut nexits,
        core::ptr::null_mut::<i32>(),
        1i32,
    )
}
#[unsafe(no_mangle)]
unsafe extern "C" fn rv32rec_translate_step_links(
    mut out: *mut c_void,
    mut room: usize,
    mut env: *const rv32rec_env,
    mut pc: u32,
    mut src: *const u32,
    mut count: u32,
    mut words: *mut u32,
    mut covered: *mut u32,
    mut exits: *mut rv32rec_exit,
    mut nexits: *mut u32,
) -> usize {
    translate_both(
        out,
        room,
        env,
        pc,
        src,
        count,
        words,
        covered,
        exits,
        nexits,
        core::ptr::null_mut::<i32>(),
        1i32,
    )
}
#[unsafe(no_mangle)]
unsafe extern "C" fn rv32rec_slow_site(
    mut stub: *const c_void,
    mut pc: *mut u32,
    mut pending: *mut u32,
    mut dload: *mut u32,
    mut dword: *mut u32,
) {
    let mut sl: slow = slow {
        site: [core::ptr::null_mut(); 6],
        lut: core::ptr::null_mut(),
        lut_k: 0,
        sp_first: 0,
        img: 0,
        ld: 0,
        cont: core::ptr::null_mut(),
        st: rv32_site {
            pc: 0,
            pending: 0,
            phase: 0,
            bd: 0,
            fixed: 0,
            dload: 0,
            dword: 0,
            ddyn: 0,
            cached: [0; 8],
            dirty: 0,
            busy: 0,
            busy_lat: 0,
            busy_chk: 0,
            busy_n: 0,
        },
        regs: 0,
        r#fn: 0,
        call: 0,
        exit: 0,
        next: 0,
        spad: 0,
        value: 0,
        addr_known: 0,
        ar: 0,
        addr: 0,
        guard: 0,
        pair: 0,
        t1_v: 0,
        t1_hp: 0,
        t1_lo: 0,
        t1_span: 0,
        t1_cont: core::ptr::null_mut(),
    };
    let mut fk: u32 = 0;
    let mut sk: u32 = 0;
    desc_decode(stub, &raw mut sl, &raw mut fk, &raw mut sk);
    *pc = sl.st.pc as u32;
    *pending = sl.st.pending as u32;
    *dload = sl.st.dload as u32;
    *dword = sl.st.dword as u32;
}
#[unsafe(no_mangle)]
unsafe extern "C" fn rv32rec_slow_build(
    mut out: *mut c_void,
    mut room: usize,
    mut env: *const rv32rec_env,
    mut stub: *const c_void,
) -> usize {
    let mut t: *const usize = core::ptr::null::<usize>();
    let mut spad: *const usize = core::ptr::null::<usize>();
    let mut g: Generator = Generator {
        p: out as *mut u8,
        base: out as *mut u8,
        c_call: core::ptr::null_mut(),
        env,
        exits: core::ptr::null_mut::<rv32rec_exit>(),
        nexits: 0,
        trap: core::ptr::null_mut::<trap>(),
        ntrap: 0,
        slow: core::ptr::null_mut::<slow>(),
        nslow: 0,
        due: core::ptr::null_mut::<due>(),
        ndue: 0,
        nsel: 0,
        nf_need: 0,
        at: FaultSite { pc: 0, bd: 0 },
        gte_clr: 0,
        ready: pend { reg: 0, word: 0 },
        delayed: pend { reg: 0, word: 0 },
        cur: pend { reg: 0, word: 0 },
        step: 0,
        r#dyn: 0,
        rvc: (*env).rvc,
        relax: 0,
        build: 1u8,
        seen: 0,
        cached: [0; 8],
        victim: 0,
        pinned: 0,
        dirty: 0,
        ld_to: 0,
        ld_in: 0,
        ld_host: 0,
        bpc: 0,
        hp_mask: 0,
        t1: 0,
        end: (out as *mut u8).offset(room as isize),
        gte: 0,
        gte_lat: 0,
        gte_pc: 0,
        md: 0,
        md_lat: 0,
        md_pc: 0,
        bz: 0,
        bz_lat: 0,
        bz_slow: 0,
        bz_n: 0,
        bz_pc: 0,
    };
    let mut sl: slow = slow {
        site: [core::ptr::null_mut(); 6],
        lut: core::ptr::null_mut(),
        lut_k: 0,
        sp_first: 0,
        img: 0,
        ld: 0,
        cont: core::ptr::null_mut(),
        st: rv32_site {
            pc: 0,
            pending: 0,
            phase: 0,
            bd: 0,
            fixed: 0,
            dload: 0,
            dword: 0,
            ddyn: 0,
            cached: [0; 8],
            dirty: 0,
            busy: 0,
            busy_lat: 0,
            busy_chk: 0,
            busy_n: 0,
        },
        regs: 0,
        r#fn: 0,
        call: 0,
        exit: 0,
        next: 0,
        spad: 0,
        value: 0,
        addr_known: 0,
        ar: 0,
        addr: 0,
        guard: 0,
        pair: 0,
        t1_v: 0,
        t1_hp: 0,
        t1_lo: 0,
        t1_span: 0,
        t1_cont: core::ptr::null_mut(),
    };
    let mut n: u32 = 0;
    let mut nspad: u32 = 0;
    let mut fk: u32 = 0;
    let mut sk: u32 = 0;
    sp_push = 0i32;
    if room > RV32REC_SLOW_MAX as usize {
        g.end = (out as *mut u8).offset(RV32REC_SLOW_MAX as isize);
    }
    memset(
        &raw mut sl as *mut c_void,
        0i32,
        core::mem::size_of::<slow>(),
    );
    desc_decode(stub, &raw mut sl, &raw mut fk, &raw mut sk);
    t = slow_table(
        env,
        sl.call as i32,
        &raw mut n,
        &raw mut spad,
        &raw mut nspad,
    );
    sl.r#fn = *t.offset(fk as isize);
    sl.spad = if sk != 0 {
        *spad.offset(sk.wrapping_sub(1u32) as isize)
    } else {
        0usize
    };
    if sl.call as i32 == rv32_call::RV32_CALL_LOAD.0 as i32 {
        sl.ld = sl.value;
        sl.value = Register::A2.0 as i32 as u8;
    }
    sl.regs = 1i32;
    patch_failed = 0i32;
    emit_over = 0u8;
    piece_state(&raw mut g, &raw mut sl.st);
    slow_call(&raw mut g, &raw mut sl);
    if emit_over != 0 {
        emit_over = 0u8;
        return 0usize;
    }
    g.p.offset_from(out as *mut u8) as usize
}
const BUILD_FRAME_SIZE: i32 = 64i32;
static build_saved: [u8; 15] = [
    Register::RA.0 as i32 as u8,
    Register::T1.0 as i32 as u8,
    Register::T2.0 as i32 as u8,
    Register::A0.0 as i32 as u8,
    Register::A1.0 as i32 as u8,
    Register::A2.0 as i32 as u8,
    Register::A3.0 as i32 as u8,
    Register::A4.0 as i32 as u8,
    Register::A5.0 as i32 as u8,
    Register::A6.0 as i32 as u8,
    Register::A7.0 as i32 as u8,
    Register::T3.0 as i32 as u8,
    Register::T4.0 as i32 as u8,
    Register::T5.0 as i32 as u8,
    Register::T6.0 as i32 as u8,
];
#[unsafe(no_mangle)]
unsafe extern "C" fn rv32rec_slow_spill(
    mut stub: *const c_void,
    mut frame: *const u32,
    mut gpr: *mut u32,
) {
    let mut sl: slow = slow {
        site: [core::ptr::null_mut(); 6],
        lut: core::ptr::null_mut(),
        lut_k: 0,
        sp_first: 0,
        img: 0,
        ld: 0,
        cont: core::ptr::null_mut(),
        st: rv32_site {
            pc: 0,
            pending: 0,
            phase: 0,
            bd: 0,
            fixed: 0,
            dload: 0,
            dword: 0,
            ddyn: 0,
            cached: [0; 8],
            dirty: 0,
            busy: 0,
            busy_lat: 0,
            busy_chk: 0,
            busy_n: 0,
        },
        regs: 0,
        r#fn: 0,
        call: 0,
        exit: 0,
        next: 0,
        spad: 0,
        value: 0,
        addr_known: 0,
        ar: 0,
        addr: 0,
        guard: 0,
        pair: 0,
        t1_v: 0,
        t1_hp: 0,
        t1_lo: 0,
        t1_span: 0,
        t1_cont: core::ptr::null_mut(),
    };
    let mut fk: u32 = 0;
    let mut sk: u32 = 0;
    desc_decode(stub, &raw mut sl, &raw mut fk, &raw mut sk);
    let mut m: u32 = sl.st.dirty as u32 & 0xffu32;
    while m != 0 {
        let mut k: u32 = m.trailing_zeros() as i32 as u32;
        let mut j: u32 = 0u32;
        while build_saved[j as usize] as i32 != pool[k as usize] as i32 {
            j = j.wrapping_add(1);
        }
        *gpr.offset(sl.st.cached[k as usize] as isize) = *frame.offset(j as isize);
        m &= m.wrapping_sub(1u32);
    }
}
const PIE_ZERO_XACC: u32 = 0x1bu32;
unsafe fn pie_rows(mut g: *mut Generator) {
    let mut q: i32 = 4i32;
    while q < 7i32 {
        emit32(g, 0x101bu32 | (q as u32) << 7i32);
        q += 1;
    }
    let mut h: i32 = 0i32;
    while h < 9i32 {
        emit(
            g,
            i_type(
                (offset_of!(PsxRegisters, cp2.c) + 4 * ((h / 2i32) as usize)) as i32
                    + 64i32
                    + sp_push
                    + 2i32 * (h & 1i32),
                Register::S0.0 as i32,
                1u32,
                TempReg::X10.0 as i32,
                0x3u32,
            ),
        );
        emit32(
            g,
            0xd0201bu32
                | ((4i32 + h / 3i32) as u32) << 26i32
                | ((TempReg::X10.0 as i32 >> 4i32 & 1i32) << 18i32
                    | (TempReg::X10.0 as i32 & 7i32) << 15i32) as u32
                | ((h % 3i32) as u32) << 7i32,
        );
        h += 1;
    }
}
#[cold]
unsafe fn range_matrix(
    mut g: *mut Generator,
    mut base: i32,
    mut off: i32,
    mut acc: i32,
    mut t: i32,
    mut u: i32,
    mut fail: *mut *mut u8,
) {
    emit(g, i_type(off, base, 2u32, t, 0x3u32));
    emit(g, i_type(1i32, t, 1u32, u, 0x13u32));
    emit(g, r_type(0u32, u, t, 4u32, acc, 0x33u32));
    let mut w: i32 = 1i32;
    while w < 4i32 {
        emit(g, i_type(off + 4i32 * w, base, 2u32, t, 0x3u32));
        emit(g, i_type(1i32, t, 1u32, u, 0x13u32));
        emit(g, r_type(0u32, u, t, 4u32, t, 0x33u32));
        emit(g, r_type(0u32, t, acc, 6u32, acc, 0x33u32));
        w += 1;
    }
    emit(g, i_type(off + 16i32, base, 2u32, t, 0x3u32));
    emit(g, i_type(16i32, t, 1u32, t, 0x13u32));
    emit(g, i_type(1i32, t, 1u32, u, 0x13u32));
    emit(g, r_type(0u32, u, t, 4u32, t, 0x33u32));
    emit(g, r_type(0u32, t, acc, 6u32, acc, 0x33u32));
    emit(
        g,
        0x80008000_u32 & 0xfffff000u32 | (t << 7i32) as u32 | 0x37u32,
    );
    emit(g, r_type(0u32, t, acc, 7u32, acc, 0x33u32));
    *fail = (*g).p;
    emit(g, b_type(0i32, Register::X0.0 as i32, acc, 1u32));
}
#[cold]
unsafe fn range_vector(
    mut g: *mut Generator,
    mut base: i32,
    mut off: i32,
    mut acc: i32,
    mut t: i32,
    mut u: i32,
    mut fail: *mut *mut u8,
) {
    emit(
        g,
        0x40000000i32 as u32 & 0xfffff000u32 | (u << 7i32) as u32 | 0x37u32,
    );
    emit(g, i_type(off, base, 2u32, acc, 0x3u32));
    emit(g, r_type(0u32, u, acc, 0u32, acc, 0x33u32));
    let mut w: i32 = 1i32;
    while w < 3i32 {
        emit(g, i_type(off + 4i32 * w, base, 2u32, t, 0x3u32));
        emit(g, r_type(0u32, u, t, 0u32, t, 0x33u32));
        emit(g, r_type(0u32, t, acc, 6u32, acc, 0x33u32));
        w += 1;
    }
    *fail = (*g).p;
    emit(g, b_type(0i32, Register::X0.0 as i32, acc, 4u32));
}
#[cold]
unsafe fn emit_rtps(mut g: *mut Generator, mut env: *const rv32rec_env) {
    let mut tab: u32 = ((*env).gte_divtab as u32).wrapping_sub(0x100u32);
    let mut tlo: i32 = (tab << 20i32) as i32 >> 20i32;
    let mut cold: *mut u8 = core::ptr::null_mut();
    let mut ranged: *mut u8 = core::ptr::null_mut();
    let mut to_c: [*mut u8; 8] = [core::ptr::null_mut(); 8];
    let mut to_g: [*mut u8; 8] = [core::ptr::null_mut(); 8];
    let mut sz_cold: *mut u8 = core::ptr::null_mut();
    let mut ovf: *mut u8 = core::ptr::null_mut();
    let mut divide: *mut u8 = core::ptr::null_mut();
    let mut sz_fifo: *mut u8 = core::ptr::null_mut();
    let mut nc: u32 = 0u32;
    let mut ng: u32 = 0u32;
    emit(
        g,
        i_type(
            880_i32 + 64i32 + sp_push,
            Register::SP.0 as i32,
            4u32,
            TempReg::X29.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            (0xfu32 | 0x10u32).wrapping_neg() as i32,
            TempReg::X29.0 as i32,
            0u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    cold = (*g).p;
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, TempReg::X10.0 as i32, 1u32),
    );
    ranged = (*g).p;
    emit(
        g,
        i_type(
            264usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            0u32,
            TempReg::X8.0 as i32,
            0x13u32,
        ),
    );
    emit32(
        g,
        0x360001fu32
            | ((0i32) as u32 >> 4i32 & 15u32) << 26i32
            | ((0i32) as u32 >> 3i32 & 1u32) << 23i32
            | ((0i32) as u32 & 7u32) << 7i32
            | (7i32 as u32) << 10i32
            | ((TempReg::X8.0 as i32 >> 4i32 & 1i32) << 18i32
                | (TempReg::X8.0 as i32 & 7i32) << 15i32) as u32,
    );
    emit(
        g,
        i_type(
            12i32,
            Register::X0.0 as i32,
            0u32,
            TempReg::X15.0 as i32,
            0x13u32,
        ),
    );
    let mut row: i32 = 0i32;
    while row < 3i32 {
        let mut mac: i32 = if row == 0i32 {
            TempReg::X28.0 as i32
        } else if row == 1i32 {
            TempReg::X29.0 as i32
        } else {
            TempReg::X14.0 as i32
        };
        emit32(g, PIE_ZERO_XACC);
        emit32(
            g,
            ((4i32 + row) as u32) << 29i32 | (7i32 as u32) << 26i32 | 0x2a3a01bu32,
        );
        emit32(
            g,
            0x9890201bu32
                | ((mac >> 4i32 & 1i32) << 10i32 | (mac & 7i32) << 7i32) as u32
                | ((TempReg::X15.0 as i32 >> 4i32 & 1i32) << 18i32
                    | (TempReg::X15.0 as i32 & 7i32) << 15i32) as u32,
        );
        emit(
            g,
            i_type(
                (offset_of!(PsxRegisters, cp2.c) + 4 * ((5i32 + row) as usize)) as i32
                    + 64i32
                    + sp_push,
                Register::S0.0 as i32,
                2u32,
                TempReg::X10.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            r_type(0u32, TempReg::X10.0 as i32, mac, 0u32, mac, 0x33u32),
        );
        row += 1;
    }
    emit(
        g,
        s_type(
            364usize as i32 + 64i32 + sp_push,
            TempReg::X28.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        s_type(
            368usize as i32 + 64i32 + sp_push,
            TempReg::X29.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        s_type(
            372usize as i32 + 64i32 + sp_push,
            TempReg::X14.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        0x8000i32 as u32 & 0xfffff000u32 | ((TempReg::X15.0 as i32) << 7i32) as u32 | 0x37u32,
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X15.0 as i32,
            TempReg::X28.0 as i32,
            0u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X15.0 as i32,
            TempReg::X29.0 as i32,
            0u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X11.0 as i32,
            TempReg::X10.0 as i32,
            6u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X14.0 as i32,
            TempReg::X10.0 as i32,
            6u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            16i32,
            TempReg::X10.0 as i32,
            5u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    sz_cold = (*g).p;
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, TempReg::X10.0 as i32, 1u32),
    );
    emit(
        g,
        s_type(
            300i32 + 64i32 + sp_push,
            TempReg::X28.0 as i32,
            Register::S0.0 as i32,
            1u32,
        ),
    );
    emit(
        g,
        s_type(
            304usize as i32 + 64i32 + sp_push,
            TempReg::X29.0 as i32,
            Register::S0.0 as i32,
            1u32,
        ),
    );
    emit(
        g,
        i_type(
            -1i32,
            TempReg::X15.0 as i32,
            0u32,
            TempReg::X15.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0x5u32,
            TempReg::X15.0 as i32,
            TempReg::X14.0 as i32,
            4u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        s_type(
            308usize as i32 + 64i32 + sp_push,
            TempReg::X7.0 as i32,
            Register::S0.0 as i32,
            1u32,
        ),
    );
    emit(
        g,
        i_type(
            15i32,
            TempReg::X14.0 as i32,
            5u32,
            TempReg::X15.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            22i32,
            TempReg::X15.0 as i32,
            1u32,
            TempReg::X15.0 as i32,
            0x13u32,
        ),
    );
    divide = (*g).p;
    emit(
        g,
        i_type(
            496usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            5u32,
            TempReg::X7.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            1i32,
            TempReg::X14.0 as i32,
            1u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    ovf = (*g).p;
    emit(
        g,
        b_type(0i32, TempReg::X10.0 as i32, TempReg::X7.0 as i32, 7u32),
    );
    emit(
        g,
        i_type(
            0x600i32,
            TempReg::X14.0 as i32,
            1u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            -1i32,
            TempReg::X10.0 as i32,
            0u32,
            TempReg::X8.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X8.0 as i32,
            TempReg::X7.0 as i32,
            1u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            -16i32,
            TempReg::X10.0 as i32,
            0u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X10.0 as i32,
            TempReg::X14.0 as i32,
            1u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            0x40i32,
            TempReg::X11.0 as i32,
            0u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            7i32,
            TempReg::X10.0 as i32,
            5u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        tab.wrapping_sub(tlo as u32) & 0xfffff000u32
            | ((TempReg::X8.0 as i32) << 7i32) as u32
            | 0x37u32,
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X8.0 as i32,
            TempReg::X10.0 as i32,
            0u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            tlo,
            TempReg::X10.0 as i32,
            4u32,
            TempReg::X10.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            0x101i32,
            TempReg::X10.0 as i32,
            0u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0x1u32,
            TempReg::X10.0 as i32,
            TempReg::X11.0 as i32,
            0u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            880_i32 + 64i32 + sp_push + 4i32,
            Register::SP.0 as i32,
            2u32,
            TempReg::X8.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0x20u32,
            TempReg::X11.0 as i32,
            TempReg::X8.0 as i32,
            0u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            8i32,
            TempReg::X11.0 as i32,
            5u32,
            TempReg::X11.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0x1u32,
            TempReg::X10.0 as i32,
            TempReg::X11.0 as i32,
            0u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            0x80i32,
            TempReg::X11.0 as i32,
            0u32,
            TempReg::X11.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            8i32,
            TempReg::X11.0 as i32,
            5u32,
            TempReg::X11.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            1i32,
            TempReg::X11.0 as i32,
            1u32,
            TempReg::X11.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0x1u32,
            TempReg::X11.0 as i32,
            TempReg::X7.0 as i32,
            0u32,
            TempReg::X8.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0x1u32,
            TempReg::X11.0 as i32,
            TempReg::X7.0 as i32,
            3u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            31i32,
            TempReg::X8.0 as i32,
            5u32,
            TempReg::X8.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X8.0 as i32,
            TempReg::X10.0 as i32,
            0u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            16i32,
            TempReg::X10.0 as i32,
            5u32,
            TempReg::X11.0 as i32,
            0x13u32,
        ),
    );
    let previous21 = ng;
    ng = ng.wrapping_add(1);
    to_g[previous21 as usize] = (*g).p;
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, TempReg::X11.0 as i32, 1u32),
    );
    emit(
        g,
        r_type(
            0x1u32,
            TempReg::X10.0 as i32,
            TempReg::X28.0 as i32,
            0u32,
            TempReg::X28.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0x1u32,
            TempReg::X10.0 as i32,
            TempReg::X29.0 as i32,
            0u32,
            TempReg::X29.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            488usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X7.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X28.0 as i32,
            0u32,
            TempReg::X28.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            492usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X7.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X29.0 as i32,
            0u32,
            TempReg::X29.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            0x400i32 | 16i32,
            TempReg::X28.0 as i32,
            5u32,
            TempReg::X28.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            0x400i32 | 16i32,
            TempReg::X29.0 as i32,
            5u32,
            TempReg::X29.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            0x400i32,
            TempReg::X28.0 as i32,
            0u32,
            TempReg::X7.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            0x400i32,
            TempReg::X29.0 as i32,
            0u32,
            TempReg::X11.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X11.0 as i32,
            TempReg::X7.0 as i32,
            6u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            11i32,
            TempReg::X7.0 as i32,
            5u32,
            TempReg::X7.0 as i32,
            0x13u32,
        ),
    );
    let previous22 = ng;
    ng = ng.wrapping_add(1);
    to_g[previous22 as usize] = (*g).p;
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, TempReg::X7.0 as i32, 1u32),
    );
    emit(
        g,
        i_type(
            500i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            1u32,
            TempReg::X7.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            504usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X11.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0x1u32,
            TempReg::X10.0 as i32,
            TempReg::X7.0 as i32,
            0u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X11.0 as i32,
            0u32,
            TempReg::X8.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        s_type(
            360i32 + 64i32 + sp_push,
            TempReg::X8.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        i_type(
            0x400i32 | 12i32,
            TempReg::X8.0 as i32,
            5u32,
            TempReg::X8.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        0x1000i32 as u32 & 0xfffff000u32 | ((TempReg::X11.0 as i32) << 7i32) as u32 | 0x37u32,
    );
    emit(
        g,
        r_type(
            0x5u32,
            TempReg::X11.0 as i32,
            TempReg::X8.0 as i32,
            4u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0x5u32,
            Register::X0.0 as i32,
            TempReg::X7.0 as i32,
            6u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X8.0 as i32,
            TempReg::X11.0 as i32,
            3u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            12i32,
            TempReg::X11.0 as i32,
            1u32,
            TempReg::X11.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X11.0 as i32,
            TempReg::X15.0 as i32,
            6u32,
            TempReg::X15.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        s_type(
            296usize as i32 + 64i32 + sp_push,
            TempReg::X7.0 as i32,
            Register::S0.0 as i32,
            1u32,
        ),
    );
    emit(
        g,
        i_type(
            316usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X7.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            320i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X10.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        s_type(
            312usize as i32 + 64i32 + sp_push,
            TempReg::X7.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        s_type(
            316usize as i32 + 64i32 + sp_push,
            TempReg::X10.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        s_type(
            320i32 + 64i32 + sp_push,
            TempReg::X28.0 as i32,
            Register::S0.0 as i32,
            1u32,
        ),
    );
    emit(
        g,
        s_type(
            320i32 + 64i32 + sp_push + 2i32,
            TempReg::X29.0 as i32,
            Register::S0.0 as i32,
            1u32,
        ),
    );
    sz_fifo = (*g).p;
    emit(
        g,
        i_type(
            332usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            5u32,
            TempReg::X7.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            336usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            5u32,
            TempReg::X10.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            340i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            5u32,
            TempReg::X11.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        s_type(
            328usize as i32 + 64i32 + sp_push,
            TempReg::X7.0 as i32,
            Register::S0.0 as i32,
            1u32,
        ),
    );
    emit(
        g,
        s_type(
            332usize as i32 + 64i32 + sp_push,
            TempReg::X10.0 as i32,
            Register::S0.0 as i32,
            1u32,
        ),
    );
    emit(
        g,
        s_type(
            336usize as i32 + 64i32 + sp_push,
            TempReg::X11.0 as i32,
            Register::S0.0 as i32,
            1u32,
        ),
    );
    emit(
        g,
        s_type(
            340i32 + 64i32 + sp_push,
            TempReg::X14.0 as i32,
            Register::S0.0 as i32,
            1u32,
        ),
    );
    emit(
        g,
        s_type(
            516usize as i32 + 64i32 + sp_push,
            TempReg::X15.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        (0x1f800000i32 >> 10i32) as u32 & 0xfffff000u32
            | ((TempReg::X7.0 as i32) << 7i32) as u32
            | 0x37u32,
    );
    emit(
        g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    patch(cold, (*g).p);
    pie_rows(g);
    emit(
        g,
        i_type(
            3i32,
            TempReg::X29.0 as i32,
            7u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            3i32,
            TempReg::X10.0 as i32,
            4u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    let mut have: *mut u8 = (*g).p;
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, TempReg::X10.0 as i32, 0u32),
    );
    let previous23 = nc;
    nc = nc.wrapping_add(1);
    range_matrix(
        g,
        Register::S0.0 as i32,
        392usize as i32 + STATE_K + sp_push,
        TempReg::X10.0 as i32,
        TempReg::X11.0 as i32,
        TempReg::X7.0 as i32,
        (&raw mut to_c as *mut *mut u8).offset(previous23 as isize),
    );
    let previous24 = nc;
    nc = nc.wrapping_add(1);
    range_vector(
        g,
        Register::S0.0 as i32,
        412usize as i32 + STATE_K + sp_push,
        TempReg::X10.0 as i32,
        TempReg::X11.0 as i32,
        TempReg::X7.0 as i32,
        (&raw mut to_c as *mut *mut u8).offset(previous24 as isize),
    );
    emit(
        g,
        i_type(
            3i32,
            TempReg::X29.0 as i32,
            6u32,
            TempReg::X29.0 as i32,
            0x13u32,
        ),
    );
    patch(have, (*g).p);
    emit(
        g,
        0x40000000i32 as u32 & 0xfffff000u32 | ((TempReg::X7.0 as i32) << 7i32) as u32 | 0x37u32,
    );
    emit(
        g,
        i_type(
            488usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X10.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X10.0 as i32,
            0u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            492usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X11.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X11.0 as i32,
            0u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X11.0 as i32,
            TempReg::X10.0 as i32,
            6u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            504usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X11.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X11.0 as i32,
            0u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X11.0 as i32,
            TempReg::X10.0 as i32,
            6u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            500i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            1u32,
            TempReg::X11.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            16i32,
            TempReg::X11.0 as i32,
            1u32,
            TempReg::X11.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X11.0 as i32,
            0u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X11.0 as i32,
            TempReg::X10.0 as i32,
            6u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    let previous25 = nc;
    nc = nc.wrapping_add(1);
    to_c[previous25 as usize] = (*g).p;
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, TempReg::X10.0 as i32, 4u32),
    );
    emit(
        g,
        i_type(
            (0xcu32 | 0x10u32) as i32,
            TempReg::X29.0 as i32,
            6u32,
            TempReg::X29.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        s_type(
            880_i32 + 64i32 + sp_push,
            TempReg::X29.0 as i32,
            Register::SP.0 as i32,
            0u32,
        ),
    );
    emit(
        g,
        j_type(ranged.offset_from((*g).p) as i32, Register::X0.0 as i32),
    );
    patch(sz_cold, (*g).p);
    emit(
        g,
        r_type(
            0u32,
            TempReg::X15.0 as i32,
            TempReg::X28.0 as i32,
            0u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X15.0 as i32,
            TempReg::X29.0 as i32,
            0u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X10.0 as i32,
            TempReg::X7.0 as i32,
            6u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            16i32,
            TempReg::X7.0 as i32,
            5u32,
            TempReg::X7.0 as i32,
            0x13u32,
        ),
    );
    let mut ir_cold: *mut u8 = (*g).p;
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, TempReg::X7.0 as i32, 1u32),
    );
    emit(
        g,
        s_type(
            300i32 + 64i32 + sp_push,
            TempReg::X28.0 as i32,
            Register::S0.0 as i32,
            1u32,
        ),
    );
    emit(
        g,
        s_type(
            304usize as i32 + 64i32 + sp_push,
            TempReg::X29.0 as i32,
            Register::S0.0 as i32,
            1u32,
        ),
    );
    emit(
        g,
        i_type(
            -1i32,
            TempReg::X15.0 as i32,
            0u32,
            TempReg::X7.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0x5u32,
            TempReg::X7.0 as i32,
            TempReg::X14.0 as i32,
            4u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0x20u32,
            TempReg::X15.0 as i32,
            Register::X0.0 as i32,
            0u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0x5u32,
            TempReg::X11.0 as i32,
            TempReg::X10.0 as i32,
            6u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        s_type(
            308usize as i32 + 64i32 + sp_push,
            TempReg::X10.0 as i32,
            Register::S0.0 as i32,
            1u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X14.0 as i32,
            TempReg::X10.0 as i32,
            4u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X10.0 as i32,
            Register::X0.0 as i32,
            3u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            22i32,
            TempReg::X10.0 as i32,
            1u32,
            TempReg::X15.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            0x400i32 | 31i32,
            TempReg::X14.0 as i32,
            5u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            -1i32,
            TempReg::X10.0 as i32,
            4u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0x4u32,
            0i32,
            TempReg::X10.0 as i32,
            4u32,
            TempReg::X14.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        ((1u32) << 31i32 | (1u32) << 18i32) & 0xfffff000u32
            | ((TempReg::X10.0 as i32) << 7i32) as u32
            | 0x37u32,
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X10.0 as i32,
            TempReg::X15.0 as i32,
            6u32,
            TempReg::X15.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        j_type(divide.offset_from((*g).p) as i32, Register::X0.0 as i32),
    );
    patch(ir_cold, (*g).p);
    emit(
        g,
        i_type(
            -1i32,
            TempReg::X15.0 as i32,
            0u32,
            TempReg::X7.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0x20u32,
            TempReg::X15.0 as i32,
            Register::X0.0 as i32,
            0u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    let mut i: i32 = 0i32;
    while i < 3i32 {
        let mut mac_0: i32 = if i == 0i32 {
            TempReg::X28.0 as i32
        } else if i == 1i32 {
            TempReg::X29.0 as i32
        } else {
            TempReg::X14.0 as i32
        };
        let mut t: i32 = if i == 0i32 {
            TempReg::X28.0 as i32
        } else {
            TempReg::X29.0 as i32
        };
        emit(
            g,
            r_type(
                0x5u32,
                TempReg::X7.0 as i32,
                mac_0,
                4u32,
                TempReg::X10.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0x5u32,
                TempReg::X11.0 as i32,
                TempReg::X10.0 as i32,
                6u32,
                TempReg::X10.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            s_type(
                (offset_of!(PsxRegisters, cp2.d) + 4 * ((9i32 + i) as usize)) as i32
                    + 64i32
                    + sp_push,
                TempReg::X10.0 as i32,
                Register::S0.0 as i32,
                1u32,
            ),
        );
        emit(
            g,
            r_type(0u32, mac_0, TempReg::X10.0 as i32, 4u32, t, 0x33u32),
        );
        emit(g, r_type(0u32, t, Register::X0.0 as i32, 3u32, t, 0x33u32));
        emit(g, i_type(24i32 - i, t, 1u32, t, 0x13u32));
        if i != 0 {
            emit(
                g,
                r_type(
                    0u32,
                    t,
                    TempReg::X28.0 as i32,
                    6u32,
                    TempReg::X28.0 as i32,
                    0x33u32,
                ),
            );
        }
        i += 1;
    }
    li(g, TempReg::X7.0 as i32, 0xffffu32);
    emit(
        g,
        r_type(
            0x5u32,
            TempReg::X7.0 as i32,
            TempReg::X14.0 as i32,
            4u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0x5u32,
            Register::X0.0 as i32,
            TempReg::X10.0 as i32,
            6u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X14.0 as i32,
            TempReg::X10.0 as i32,
            4u32,
            TempReg::X29.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X29.0 as i32,
            Register::X0.0 as i32,
            3u32,
            TempReg::X29.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            18i32,
            TempReg::X29.0 as i32,
            1u32,
            TempReg::X29.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X29.0 as i32,
            TempReg::X28.0 as i32,
            6u32,
            TempReg::X28.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            0i32,
            TempReg::X10.0 as i32,
            0u32,
            TempReg::X14.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        0x7f87e000i32 as u32 & 0xfffff000u32 | ((TempReg::X7.0 as i32) << 7i32) as u32 | 0x37u32,
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X28.0 as i32,
            7u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            Register::X0.0 as i32,
            3u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            31i32,
            TempReg::X7.0 as i32,
            1u32,
            TempReg::X7.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X28.0 as i32,
            6u32,
            TempReg::X15.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            300i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            1u32,
            TempReg::X28.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            304usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            1u32,
            TempReg::X29.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        j_type(divide.offset_from((*g).p) as i32, Register::X0.0 as i32),
    );
    patch(ovf, (*g).p);
    emit(
        g,
        ((1u32) << 17i32) & 0xfffff000u32 | ((TempReg::X7.0 as i32) << 7i32) as u32 | 0x37u32,
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X15.0 as i32,
            6u32,
            TempReg::X15.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            -1i32,
            TempReg::X7.0 as i32,
            0u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    let mut qset: *mut u8 = (*g).p;
    emit(g, j_type(0i32, Register::X0.0 as i32));
    while ng != 0 {
        ng = ng.wrapping_sub(1);
        patch(to_g[ng as usize], (*g).p);
    }
    emit(
        g,
        0x20000i32 as u32 & 0xfffff000u32 | ((TempReg::X7.0 as i32) << 7i32) as u32 | 0x37u32,
    );
    emit(
        g,
        i_type(
            -1i32,
            TempReg::X7.0 as i32,
            0u32,
            TempReg::X7.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0x5u32,
            TempReg::X7.0 as i32,
            TempReg::X10.0 as i32,
            4u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    patch(qset, (*g).p);
    emit(
        g,
        i_type(
            316usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X7.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            320i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X11.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        s_type(
            312usize as i32 + 64i32 + sp_push,
            TempReg::X7.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        s_type(
            316usize as i32 + 64i32 + sp_push,
            TempReg::X11.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    let mut wide: [*mut u8; 3] = [core::ptr::null_mut(); 3];
    let mut join: [*mut u8; 3] = [core::ptr::null_mut(); 3];
    let mut i_0: i32 = 0i32;
    while i_0 < 3i32 {
        if i_0 < 2i32 {
            emit(
                g,
                i_type(
                    (offset_of!(PsxRegisters, cp2.d) + 4 * ((9i32 + i_0) as usize)) as i32
                        + 64i32
                        + sp_push,
                    Register::S0.0 as i32,
                    1u32,
                    TempReg::X28.0 as i32,
                    0x3u32,
                ),
            );
            emit(
                g,
                i_type(
                    (offset_of!(PsxRegisters, cp2.c) + 4 * ((24i32 + i_0) as usize)) as i32
                        + 64i32
                        + sp_push,
                    Register::S0.0 as i32,
                    2u32,
                    TempReg::X7.0 as i32,
                    0x3u32,
                ),
            );
        } else {
            emit(
                g,
                i_type(
                    500i32 + 64i32 + sp_push,
                    Register::S0.0 as i32,
                    1u32,
                    TempReg::X28.0 as i32,
                    0x3u32,
                ),
            );
            emit(
                g,
                i_type(
                    504usize as i32 + 64i32 + sp_push,
                    Register::S0.0 as i32,
                    2u32,
                    TempReg::X7.0 as i32,
                    0x3u32,
                ),
            );
        }
        emit(
            g,
            r_type(
                0x1u32,
                TempReg::X10.0 as i32,
                TempReg::X28.0 as i32,
                1u32,
                TempReg::X29.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0x1u32,
                TempReg::X10.0 as i32,
                TempReg::X28.0 as i32,
                0u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X7.0 as i32,
                TempReg::X28.0 as i32,
                0u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X7.0 as i32,
                TempReg::X28.0 as i32,
                3u32,
                TempReg::X11.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X11.0 as i32,
                TempReg::X29.0 as i32,
                0u32,
                TempReg::X29.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                0x400i32 | 31i32,
                TempReg::X7.0 as i32,
                5u32,
                TempReg::X7.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X7.0 as i32,
                TempReg::X29.0 as i32,
                0u32,
                TempReg::X29.0 as i32,
                0x33u32,
            ),
        );
        if i_0 == 2i32 {
            emit(
                g,
                s_type(
                    360i32 + 64i32 + sp_push,
                    TempReg::X28.0 as i32,
                    Register::S0.0 as i32,
                    2u32,
                ),
            );
        }
        emit(
            g,
            i_type(
                0x400i32 | 31i32,
                TempReg::X28.0 as i32,
                5u32,
                TempReg::X11.0 as i32,
                0x13u32,
            ),
        );
        wide[i_0 as usize] = (*g).p;
        emit(
            g,
            b_type(0i32, TempReg::X29.0 as i32, TempReg::X11.0 as i32, 1u32),
        );
        emit(
            g,
            i_type(
                0x400i32 | if i_0 < 2i32 { 16i32 } else { 12i32 },
                TempReg::X28.0 as i32,
                5u32,
                TempReg::X28.0 as i32,
                0x13u32,
            ),
        );
        join[i_0 as usize] = (*g).p;
        if i_0 < 2i32 {
            emit(
                g,
                i_type(
                    0x3ffi32,
                    Register::X0.0 as i32,
                    0u32,
                    TempReg::X7.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                g,
                r_type(
                    0x5u32,
                    TempReg::X7.0 as i32,
                    TempReg::X28.0 as i32,
                    4u32,
                    TempReg::X11.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                i_type(
                    -0x400i32,
                    Register::X0.0 as i32,
                    0u32,
                    TempReg::X7.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                g,
                r_type(
                    0x5u32,
                    TempReg::X7.0 as i32,
                    TempReg::X11.0 as i32,
                    6u32,
                    TempReg::X11.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                s_type(
                    320i32 + 64i32 + sp_push + 2i32 * i_0,
                    TempReg::X11.0 as i32,
                    Register::S0.0 as i32,
                    1u32,
                ),
            );
            emit(
                g,
                r_type(
                    0u32,
                    TempReg::X28.0 as i32,
                    TempReg::X11.0 as i32,
                    4u32,
                    TempReg::X7.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                r_type(
                    0u32,
                    TempReg::X7.0 as i32,
                    Register::X0.0 as i32,
                    3u32,
                    TempReg::X7.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                i_type(
                    14i32 - i_0,
                    TempReg::X7.0 as i32,
                    1u32,
                    TempReg::X7.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                g,
                r_type(
                    0u32,
                    TempReg::X7.0 as i32,
                    TempReg::X15.0 as i32,
                    6u32,
                    TempReg::X15.0 as i32,
                    0x33u32,
                ),
            );
        } else {
            emit(
                g,
                0x1000i32 as u32 & 0xfffff000u32
                    | ((TempReg::X11.0 as i32) << 7i32) as u32
                    | 0x37u32,
            );
            emit(
                g,
                r_type(
                    0x5u32,
                    TempReg::X11.0 as i32,
                    TempReg::X28.0 as i32,
                    4u32,
                    TempReg::X7.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                r_type(
                    0x5u32,
                    Register::X0.0 as i32,
                    TempReg::X7.0 as i32,
                    6u32,
                    TempReg::X7.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                s_type(
                    296usize as i32 + 64i32 + sp_push,
                    TempReg::X7.0 as i32,
                    Register::S0.0 as i32,
                    1u32,
                ),
            );
            emit(
                g,
                r_type(
                    0u32,
                    TempReg::X28.0 as i32,
                    TempReg::X7.0 as i32,
                    4u32,
                    TempReg::X7.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                r_type(
                    0u32,
                    TempReg::X7.0 as i32,
                    Register::X0.0 as i32,
                    3u32,
                    TempReg::X7.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                i_type(
                    12i32,
                    TempReg::X7.0 as i32,
                    1u32,
                    TempReg::X7.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                g,
                r_type(
                    0u32,
                    TempReg::X7.0 as i32,
                    TempReg::X15.0 as i32,
                    6u32,
                    TempReg::X15.0 as i32,
                    0x33u32,
                ),
            );
        }
        i_0 += 1;
    }
    emit(
        g,
        0x7f87e000i32 as u32 & 0xfffff000u32 | ((TempReg::X7.0 as i32) << 7i32) as u32 | 0x37u32,
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X15.0 as i32,
            7u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            Register::X0.0 as i32,
            3u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            31i32,
            TempReg::X7.0 as i32,
            1u32,
            TempReg::X7.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X15.0 as i32,
            6u32,
            TempReg::X15.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        j_type(sz_fifo.offset_from((*g).p) as i32, Register::X0.0 as i32),
    );
    let mut i_1: i32 = 0i32;
    while i_1 < 3i32 {
        let mut sh: i32 = if i_1 < 2i32 { 16i32 } else { 12i32 };
        patch(wide[i_1 as usize], (*g).p);
        emit(
            g,
            i_type(
                31i32,
                TempReg::X29.0 as i32,
                5u32,
                TempReg::X11.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            ((1u32) << 16i32) & 0xfffff000u32 | ((TempReg::X7.0 as i32) << 7i32) as u32 | 0x37u32,
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X11.0 as i32,
                TempReg::X7.0 as i32,
                5u32,
                TempReg::X7.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X7.0 as i32,
                TempReg::X15.0 as i32,
                6u32,
                TempReg::X15.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                sh,
                TempReg::X28.0 as i32,
                5u32,
                TempReg::X28.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            i_type(
                32i32 - sh,
                TempReg::X29.0 as i32,
                1u32,
                TempReg::X29.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X29.0 as i32,
                TempReg::X28.0 as i32,
                6u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            j_type(
                join[i_1 as usize].offset_from((*g).p) as i32,
                Register::X0.0 as i32,
            ),
        );
        i_1 += 1;
    }
    while nc != 0 {
        nc = nc.wrapping_sub(1);
        patch(to_c[nc as usize], (*g).p);
    }
    sp_move(g, -48i32);
    emit(
        g,
        s_type(0i32, Register::RA.0 as i32, Register::SP.0 as i32, 2u32),
    );
    let mut k: u32 = 0u32;
    while (k as usize) < core::mem::size_of::<[u8; 8]>() {
        emit(
            g,
            s_type(
                (4u32).wrapping_add((4u32).wrapping_mul(k)) as i32,
                pool[k as usize] as i32,
                Register::SP.0 as i32,
                2u32,
            ),
        );
        k = k.wrapping_add(1);
    }
    emit(
        g,
        i_type(
            264usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            0u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    li(g, TempReg::X11.0 as i32, 0x4a080001u32);
    li(
        g,
        TempReg::X7.0 as i32,
        (*env).gte_handler.unwrap_or(no_handler)(0x4a080001u32),
    );
    c_call(g, TempReg::X7.0 as i32);
    emit(
        g,
        i_type(
            0i32,
            Register::SP.0 as i32,
            2u32,
            Register::RA.0 as i32,
            0x3u32,
        ),
    );
    let mut k_0: u32 = 0u32;
    while (k_0 as usize) < core::mem::size_of::<[u8; 8]>() {
        emit(
            g,
            i_type(
                (4u32).wrapping_add((4u32).wrapping_mul(k_0)) as i32,
                Register::SP.0 as i32,
                2u32,
                pool[k_0 as usize] as i32,
                0x3u32,
            ),
        );
        k_0 = k_0.wrapping_add(1);
    }
    sp_move(g, 48i32);
    emit(
        g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
}
#[cold]
unsafe fn emit_rtpt(
    mut g: *mut Generator,
    mut env: *mut rv32rec_env,
    mut addr: u32,
    mut base: *mut u8,
    mut lm: i32,
) {
    let mut tab: u32 = ((*env).gte_divtab as u32).wrapping_sub(0x100u32);
    let mut tlo: i32 = (tab << 20i32) as i32 >> 20i32;
    let mut code: u32 = 0x4a280030u32 | (lm as u32) << 10i32;
    let mut fail: [*mut u8; 24] = [core::ptr::null_mut(); 24];
    let mut nfail: u32 = 0u32;
    (*env).rtpt[lm as usize] = addr.wrapping_add((*g).p.offset_from(base) as u32) as usize;
    emit(
        g,
        i_type(
            880_i32 + 64i32 + sp_push,
            Register::SP.0 as i32,
            4u32,
            TempReg::X29.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            (0xfu32 | 0x10u32).wrapping_neg() as i32,
            TempReg::X29.0 as i32,
            0u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    let mut cold: *mut u8 = (*g).p;
    let mut ranged: *mut u8 = core::ptr::null_mut();
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, TempReg::X10.0 as i32, 1u32),
    );
    ranged = (*g).p;
    emit(
        g,
        i_type(
            412usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X6.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            416usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X12.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            420i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X13.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            496usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            5u32,
            TempReg::X16.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            488usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X17.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            492usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X30.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            264usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            0u32,
            TempReg::X31.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            880_i32 + 64i32 + sp_push + 4i32,
            Register::SP.0 as i32,
            2u32,
            TempReg::X8.0 as i32,
            0x3u32,
        ),
    );
    let mut v: i32 = 0i32;
    while v < 3i32 {
        emit32(
            g,
            0x360001fu32
                | ((1i32) as u32 >> 4i32 & 15u32) << 26i32
                | ((1i32) as u32 >> 3i32 & 1u32) << 23i32
                | ((1i32) as u32 & 7u32) << 7i32
                | (7i32 as u32) << 10i32
                | ((TempReg::X31.0 as i32 >> 4i32 & 1i32) << 18i32
                    | (TempReg::X31.0 as i32 & 7i32) << 15i32) as u32,
        );
        emit(
            g,
            i_type(
                12i32,
                Register::X0.0 as i32,
                0u32,
                TempReg::X10.0 as i32,
                0x13u32,
            ),
        );
        let mut row: i32 = 0i32;
        while row < 3i32 {
            let mut mac: i32 = if row == 0i32 {
                TempReg::X28.0 as i32
            } else if row == 1i32 {
                TempReg::X29.0 as i32
            } else {
                TempReg::X14.0 as i32
            };
            emit32(g, PIE_ZERO_XACC);
            emit32(
                g,
                ((4i32 + row) as u32) << 29i32 | (7i32 as u32) << 26i32 | 0x2a3a01bu32,
            );
            emit32(
                g,
                0x9890201bu32
                    | ((mac >> 4i32 & 1i32) << 10i32 | (mac & 7i32) << 7i32) as u32
                    | ((TempReg::X10.0 as i32 >> 4i32 & 1i32) << 18i32
                        | (TempReg::X10.0 as i32 & 7i32) << 15i32) as u32,
            );
            emit(
                g,
                r_type(
                    0u32,
                    if row == 0i32 {
                        TempReg::X6.0 as i32
                    } else if row == 1i32 {
                        TempReg::X12.0 as i32
                    } else {
                        TempReg::X13.0 as i32
                    },
                    mac,
                    0u32,
                    mac,
                    0x33u32,
                ),
            );
            row += 1;
        }
        if v == 2i32 {
            emit(
                g,
                s_type(
                    364usize as i32 + 64i32 + sp_push,
                    TempReg::X28.0 as i32,
                    Register::S0.0 as i32,
                    2u32,
                ),
            );
            emit(
                g,
                s_type(
                    368usize as i32 + 64i32 + sp_push,
                    TempReg::X29.0 as i32,
                    Register::S0.0 as i32,
                    2u32,
                ),
            );
            emit(
                g,
                s_type(
                    372usize as i32 + 64i32 + sp_push,
                    TempReg::X14.0 as i32,
                    Register::S0.0 as i32,
                    2u32,
                ),
            );
        }
        if lm != 0 {
            emit(
                g,
                r_type(
                    0u32,
                    TempReg::X29.0 as i32,
                    TempReg::X28.0 as i32,
                    6u32,
                    TempReg::X7.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                i_type(
                    15i32,
                    TempReg::X7.0 as i32,
                    5u32,
                    TempReg::X7.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                g,
                i_type(
                    16i32,
                    TempReg::X14.0 as i32,
                    5u32,
                    TempReg::X10.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                g,
                r_type(
                    0u32,
                    TempReg::X10.0 as i32,
                    TempReg::X7.0 as i32,
                    6u32,
                    TempReg::X7.0 as i32,
                    0x33u32,
                ),
            );
        } else {
            emit(
                g,
                0x8000i32 as u32 & 0xfffff000u32
                    | ((TempReg::X7.0 as i32) << 7i32) as u32
                    | 0x37u32,
            );
            emit(
                g,
                r_type(
                    0u32,
                    TempReg::X7.0 as i32,
                    TempReg::X28.0 as i32,
                    0u32,
                    TempReg::X10.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                r_type(
                    0u32,
                    TempReg::X7.0 as i32,
                    TempReg::X29.0 as i32,
                    0u32,
                    TempReg::X7.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                r_type(
                    0u32,
                    TempReg::X10.0 as i32,
                    TempReg::X7.0 as i32,
                    6u32,
                    TempReg::X7.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                r_type(
                    0u32,
                    TempReg::X14.0 as i32,
                    TempReg::X7.0 as i32,
                    6u32,
                    TempReg::X7.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                i_type(
                    16i32,
                    TempReg::X7.0 as i32,
                    5u32,
                    TempReg::X7.0 as i32,
                    0x13u32,
                ),
            );
        }
        let previous13 = nfail;
        nfail = nfail.wrapping_add(1);
        fail[previous13 as usize] = (*g).p;
        emit(
            g,
            b_type(0i32, Register::X0.0 as i32, TempReg::X7.0 as i32, 1u32),
        );
        if v == 2i32 {
            emit(
                g,
                s_type(
                    300i32 + 64i32 + sp_push,
                    TempReg::X28.0 as i32,
                    Register::S0.0 as i32,
                    1u32,
                ),
            );
            emit(
                g,
                s_type(
                    304usize as i32 + 64i32 + sp_push,
                    TempReg::X29.0 as i32,
                    Register::S0.0 as i32,
                    1u32,
                ),
            );
            emit(
                g,
                0x8000i32 as u32 & 0xfffff000u32
                    | ((TempReg::X7.0 as i32) << 7i32) as u32
                    | 0x37u32,
            );
            emit(
                g,
                i_type(
                    -1i32,
                    TempReg::X7.0 as i32,
                    0u32,
                    TempReg::X7.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                g,
                r_type(
                    0x5u32,
                    TempReg::X7.0 as i32,
                    TempReg::X14.0 as i32,
                    4u32,
                    TempReg::X10.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                s_type(
                    308usize as i32 + 64i32 + sp_push,
                    TempReg::X10.0 as i32,
                    Register::S0.0 as i32,
                    1u32,
                ),
            );
        }
        if v == 0i32 {
            emit(
                g,
                i_type(
                    0i32,
                    TempReg::X14.0 as i32,
                    0u32,
                    TempReg::X5.0 as i32,
                    0x13u32,
                ),
            );
        } else {
            emit(
                g,
                r_type(
                    0u32,
                    TempReg::X14.0 as i32,
                    TempReg::X5.0 as i32,
                    6u32,
                    TempReg::X5.0 as i32,
                    0x33u32,
                ),
            );
        }
        emit(
            g,
            i_type(
                1i32,
                TempReg::X14.0 as i32,
                1u32,
                TempReg::X10.0 as i32,
                0x13u32,
            ),
        );
        let previous14 = nfail;
        nfail = nfail.wrapping_add(1);
        fail[previous14 as usize] = (*g).p;
        emit(
            g,
            b_type(0i32, TempReg::X10.0 as i32, TempReg::X16.0 as i32, 7u32),
        );
        emit(
            g,
            i_type(
                0x600i32,
                TempReg::X14.0 as i32,
                1u32,
                TempReg::X10.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            i_type(
                -1i32,
                TempReg::X10.0 as i32,
                0u32,
                TempReg::X11.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X11.0 as i32,
                TempReg::X16.0 as i32,
                1u32,
                TempReg::X7.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                -16i32,
                TempReg::X10.0 as i32,
                0u32,
                TempReg::X10.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X10.0 as i32,
                TempReg::X14.0 as i32,
                1u32,
                TempReg::X11.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                0x40i32,
                TempReg::X11.0 as i32,
                0u32,
                TempReg::X10.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            i_type(
                7i32,
                TempReg::X10.0 as i32,
                5u32,
                TempReg::X10.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            tab.wrapping_sub(tlo as u32) & 0xfffff000u32
                | ((TempReg::X15.0 as i32) << 7i32) as u32
                | 0x37u32,
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X15.0 as i32,
                TempReg::X10.0 as i32,
                0u32,
                TempReg::X10.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                tlo,
                TempReg::X10.0 as i32,
                4u32,
                TempReg::X10.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            i_type(
                0x101i32,
                TempReg::X10.0 as i32,
                0u32,
                TempReg::X10.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0x1u32,
                TempReg::X11.0 as i32,
                TempReg::X10.0 as i32,
                0u32,
                TempReg::X15.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0x20u32,
                TempReg::X15.0 as i32,
                TempReg::X8.0 as i32,
                0u32,
                TempReg::X15.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                8i32,
                TempReg::X15.0 as i32,
                5u32,
                TempReg::X15.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0x1u32,
                TempReg::X15.0 as i32,
                TempReg::X10.0 as i32,
                0u32,
                TempReg::X15.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                0x80i32,
                TempReg::X15.0 as i32,
                0u32,
                TempReg::X15.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            i_type(
                8i32,
                TempReg::X15.0 as i32,
                5u32,
                TempReg::X15.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            i_type(
                1i32,
                TempReg::X15.0 as i32,
                1u32,
                TempReg::X15.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0x1u32,
                TempReg::X15.0 as i32,
                TempReg::X7.0 as i32,
                0u32,
                TempReg::X11.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0x1u32,
                TempReg::X15.0 as i32,
                TempReg::X7.0 as i32,
                3u32,
                TempReg::X10.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                31i32,
                TempReg::X11.0 as i32,
                5u32,
                TempReg::X11.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X11.0 as i32,
                TempReg::X10.0 as i32,
                0u32,
                TempReg::X10.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                16i32,
                TempReg::X10.0 as i32,
                5u32,
                TempReg::X11.0 as i32,
                0x13u32,
            ),
        );
        let previous15 = nfail;
        nfail = nfail.wrapping_add(1);
        fail[previous15 as usize] = (*g).p;
        emit(
            g,
            b_type(0i32, Register::X0.0 as i32, TempReg::X11.0 as i32, 1u32),
        );
        emit(
            g,
            r_type(
                0x1u32,
                TempReg::X10.0 as i32,
                TempReg::X28.0 as i32,
                0u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0x1u32,
                TempReg::X10.0 as i32,
                TempReg::X29.0 as i32,
                0u32,
                TempReg::X29.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X17.0 as i32,
                TempReg::X28.0 as i32,
                0u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X30.0 as i32,
                TempReg::X29.0 as i32,
                0u32,
                TempReg::X29.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                0x400i32 | 16i32,
                TempReg::X28.0 as i32,
                5u32,
                TempReg::X28.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            i_type(
                0x400i32 | 16i32,
                TempReg::X29.0 as i32,
                5u32,
                TempReg::X29.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            i_type(
                0x400i32,
                TempReg::X28.0 as i32,
                0u32,
                TempReg::X7.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            i_type(
                0x400i32,
                TempReg::X29.0 as i32,
                0u32,
                TempReg::X11.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X11.0 as i32,
                TempReg::X7.0 as i32,
                6u32,
                TempReg::X7.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                11i32,
                TempReg::X7.0 as i32,
                5u32,
                TempReg::X7.0 as i32,
                0x13u32,
            ),
        );
        let previous16 = nfail;
        nfail = nfail.wrapping_add(1);
        fail[previous16 as usize] = (*g).p;
        emit(
            g,
            b_type(0i32, Register::X0.0 as i32, TempReg::X7.0 as i32, 1u32),
        );
        if v < 2i32 {
            emit(
                g,
                s_type(
                    (offset_of!(PsxRegisters, cp2.d) + 4 * ((17i32 + v) as usize)) as i32
                        + 64i32
                        + sp_push,
                    TempReg::X14.0 as i32,
                    Register::S0.0 as i32,
                    1u32,
                ),
            );
            emit(
                g,
                s_type(
                    (offset_of!(PsxRegisters, cp2.d) + 4 * ((12i32 + v) as usize)) as i32
                        + 64i32
                        + sp_push,
                    TempReg::X28.0 as i32,
                    Register::S0.0 as i32,
                    1u32,
                ),
            );
            emit(
                g,
                s_type(
                    (offset_of!(PsxRegisters, cp2.d) + 4 * ((12i32 + v) as usize)) as i32
                        + 64i32
                        + sp_push
                        + 2i32,
                    TempReg::X29.0 as i32,
                    Register::S0.0 as i32,
                    1u32,
                ),
            );
        }
        v += 1;
    }
    emit(
        g,
        i_type(
            500i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            1u32,
            TempReg::X7.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            504usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X11.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0x1u32,
            TempReg::X10.0 as i32,
            TempReg::X7.0 as i32,
            0u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X11.0 as i32,
            0u32,
            TempReg::X15.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            340i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            5u32,
            TempReg::X7.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        s_type(
            328usize as i32 + 64i32 + sp_push,
            TempReg::X7.0 as i32,
            Register::S0.0 as i32,
            1u32,
        ),
    );
    emit(
        g,
        s_type(
            340i32 + 64i32 + sp_push,
            TempReg::X14.0 as i32,
            Register::S0.0 as i32,
            1u32,
        ),
    );
    emit(
        g,
        s_type(
            320i32 + 64i32 + sp_push,
            TempReg::X28.0 as i32,
            Register::S0.0 as i32,
            1u32,
        ),
    );
    emit(
        g,
        s_type(
            320i32 + 64i32 + sp_push + 2i32,
            TempReg::X29.0 as i32,
            Register::S0.0 as i32,
            1u32,
        ),
    );
    emit(
        g,
        s_type(
            360i32 + 64i32 + sp_push,
            TempReg::X15.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        i_type(
            0x400i32 | 12i32,
            TempReg::X15.0 as i32,
            5u32,
            TempReg::X15.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        0x1000i32 as u32 & 0xfffff000u32 | ((TempReg::X11.0 as i32) << 7i32) as u32 | 0x37u32,
    );
    emit(
        g,
        r_type(
            0x5u32,
            TempReg::X11.0 as i32,
            TempReg::X15.0 as i32,
            4u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0x5u32,
            Register::X0.0 as i32,
            TempReg::X7.0 as i32,
            6u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X15.0 as i32,
            TempReg::X11.0 as i32,
            3u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            12i32,
            TempReg::X11.0 as i32,
            1u32,
            TempReg::X11.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        s_type(
            296usize as i32 + 64i32 + sp_push,
            TempReg::X7.0 as i32,
            Register::S0.0 as i32,
            1u32,
        ),
    );
    emit(
        g,
        i_type(
            15i32,
            TempReg::X5.0 as i32,
            5u32,
            TempReg::X5.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            22i32,
            TempReg::X5.0 as i32,
            1u32,
            TempReg::X5.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X11.0 as i32,
            TempReg::X5.0 as i32,
            6u32,
            TempReg::X5.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        s_type(
            516usize as i32 + 64i32 + sp_push,
            TempReg::X5.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        (0x1f800000i32 >> 10i32) as u32 & 0xfffff000u32
            | ((TempReg::X7.0 as i32) << 7i32) as u32
            | 0x37u32,
    );
    emit(
        g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    patch(cold, (*g).p);
    pie_rows(g);
    emit(
        g,
        i_type(
            3i32,
            TempReg::X29.0 as i32,
            7u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            3i32,
            TempReg::X10.0 as i32,
            4u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    let mut have: *mut u8 = (*g).p;
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, TempReg::X10.0 as i32, 0u32),
    );
    let previous17 = nfail;
    nfail = nfail.wrapping_add(1);
    range_matrix(
        g,
        Register::S0.0 as i32,
        392usize as i32 + STATE_K + sp_push,
        TempReg::X10.0 as i32,
        TempReg::X11.0 as i32,
        TempReg::X7.0 as i32,
        (&raw mut fail as *mut *mut u8).offset(previous17 as isize),
    );
    let previous18 = nfail;
    nfail = nfail.wrapping_add(1);
    range_vector(
        g,
        Register::S0.0 as i32,
        412usize as i32 + STATE_K + sp_push,
        TempReg::X10.0 as i32,
        TempReg::X11.0 as i32,
        TempReg::X7.0 as i32,
        (&raw mut fail as *mut *mut u8).offset(previous18 as isize),
    );
    emit(
        g,
        i_type(
            3i32,
            TempReg::X29.0 as i32,
            6u32,
            TempReg::X29.0 as i32,
            0x13u32,
        ),
    );
    patch(have, (*g).p);
    emit(
        g,
        0x40000000i32 as u32 & 0xfffff000u32 | ((TempReg::X7.0 as i32) << 7i32) as u32 | 0x37u32,
    );
    emit(
        g,
        i_type(
            488usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X10.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X10.0 as i32,
            0u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            492usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X11.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X11.0 as i32,
            0u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X11.0 as i32,
            TempReg::X10.0 as i32,
            6u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            504usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X11.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X11.0 as i32,
            0u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X11.0 as i32,
            TempReg::X10.0 as i32,
            6u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            500i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            1u32,
            TempReg::X11.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            16i32,
            TempReg::X11.0 as i32,
            1u32,
            TempReg::X11.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X11.0 as i32,
            0u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X11.0 as i32,
            TempReg::X10.0 as i32,
            6u32,
            TempReg::X10.0 as i32,
            0x33u32,
        ),
    );
    let previous19 = nfail;
    nfail = nfail.wrapping_add(1);
    fail[previous19 as usize] = (*g).p;
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, TempReg::X10.0 as i32, 4u32),
    );
    emit(
        g,
        i_type(
            (0xcu32 | 0x10u32) as i32,
            TempReg::X29.0 as i32,
            6u32,
            TempReg::X29.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        s_type(
            880_i32 + 64i32 + sp_push,
            TempReg::X29.0 as i32,
            Register::SP.0 as i32,
            0u32,
        ),
    );
    emit(
        g,
        j_type(ranged.offset_from((*g).p) as i32, Register::X0.0 as i32),
    );
    while nfail != 0 {
        nfail = nfail.wrapping_sub(1);
        patch(fail[nfail as usize], (*g).p);
    }
    sp_move(g, -16i32);
    emit(
        g,
        s_type(0i32, Register::RA.0 as i32, Register::SP.0 as i32, 2u32),
    );
    emit(
        g,
        i_type(
            264usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            0u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    li(g, TempReg::X11.0 as i32, code);
    li(
        g,
        TempReg::X7.0 as i32,
        (*env).gte_handler.unwrap_or(no_handler)(code),
    );
    c_call(g, TempReg::X7.0 as i32);
    emit(
        g,
        i_type(
            0i32,
            Register::SP.0 as i32,
            2u32,
            Register::RA.0 as i32,
            0x3u32,
        ),
    );
    sp_move(g, 16i32);
    emit(
        g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
}
#[cold]
unsafe fn emit_mvmva_entry(
    mut g: *mut Generator,
    mut env: *mut rv32rec_env,
    mut ir: i32,
) -> *mut u8 {
    let mut slow: *mut u8 = core::ptr::null_mut();
    emit(
        g,
        i_type(
            880_i32 + 64i32 + sp_push,
            Register::SP.0 as i32,
            2u32,
            TempReg::X8.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X14.0 as i32,
            TempReg::X8.0 as i32,
            7u32,
            TempReg::X8.0 as i32,
            0x33u32,
        ),
    );
    slow = (*g).p;
    emit(
        g,
        b_type(0i32, TempReg::X14.0 as i32, TempReg::X8.0 as i32, 1u32),
    );
    emit(
        g,
        s_type(
            516usize as i32 + 64i32 + sp_push,
            Register::X0.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        i_type(
            0i32,
            TempReg::X29.0 as i32,
            1u32,
            TempReg::X8.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            if ir != 0 { 4i32 } else { 2i32 },
            TempReg::X29.0 as i32,
            1u32,
            TempReg::X14.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            if ir != 0 { 8i32 } else { 4i32 },
            TempReg::X29.0 as i32,
            1u32,
            TempReg::X29.0 as i32,
            0x3u32,
        ),
    );
    slow
}
#[cold]
unsafe fn emit_mvmva(
    mut g: *mut Generator,
    mut env: *mut rv32rec_env,
    mut addr: u32,
    mut base: *mut u8,
) {
    let mut sat: [*mut u8; 3] = [core::ptr::null_mut(); 3];
    let mut back: [*mut u8; 3] = [core::ptr::null_mut(); 3];
    let mut to_fix: [*mut u8; 16] = [core::ptr::null_mut(); 16];
    let mut fix_fail: [*mut u8; 3] = [core::ptr::null_mut(); 3];
    let mut slow: *mut u8 = core::ptr::null_mut();
    let mut at: *mut u8 = core::ptr::null_mut();
    let mut cut: [*mut u8; 3] = [core::ptr::null_mut(); 3];
    let mut body: [*mut u8; 8] = [core::ptr::null_mut(); 8];
    let mut nfix: u32 = 0u32;
    slow = (*g).p;
    li(g, TempReg::X11.0 as i32, 0x4a000012u32);
    emit32(g, j_type(4i32, TempReg::X8.0 as i32));
    at = (*g).p;
    emit(
        g,
        r_type(
            0x20u32,
            TempReg::X8.0 as i32,
            TempReg::X7.0 as i32,
            0u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            1i32,
            TempReg::X7.0 as i32,
            5u32,
            TempReg::X7.0 as i32,
            0x13u32,
        ),
    );
    cut[0usize] = (*g).p;
    emit32(
        g,
        i_type(
            0i32,
            TempReg::X7.0 as i32,
            3u32,
            TempReg::X8.0 as i32,
            0x13u32,
        ),
    );
    cut[1usize] = (*g).p;
    emit32(
        g,
        i_type(
            0i32,
            TempReg::X7.0 as i32,
            3u32,
            TempReg::X15.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X8.0 as i32,
            TempReg::X15.0 as i32,
            4u32,
            TempReg::X15.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            1i32,
            TempReg::X8.0 as i32,
            4u32,
            TempReg::X8.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            19i32,
            TempReg::X8.0 as i32,
            1u32,
            TempReg::X8.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X8.0 as i32,
            TempReg::X11.0 as i32,
            6u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    cut[2usize] = (*g).p;
    emit32(
        g,
        i_type(
            0i32,
            TempReg::X7.0 as i32,
            3u32,
            TempReg::X8.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            1i32,
            TempReg::X8.0 as i32,
            4u32,
            TempReg::X8.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X8.0 as i32,
            TempReg::X15.0 as i32,
            6u32,
            TempReg::X15.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            10i32,
            TempReg::X15.0 as i32,
            1u32,
            TempReg::X15.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X15.0 as i32,
            TempReg::X11.0 as i32,
            6u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            392usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            0u32,
            TempReg::X7.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0x20u32,
            TempReg::X7.0 as i32,
            TempReg::X28.0 as i32,
            0u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            12i32,
            TempReg::X7.0 as i32,
            1u32,
            TempReg::X7.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X11.0 as i32,
            6u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            264usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            0u32,
            TempReg::X7.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0x20u32,
            TempReg::X7.0 as i32,
            TempReg::X29.0 as i32,
            0u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            3i32,
            TempReg::X7.0 as i32,
            5u32,
            TempReg::X7.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            3i32,
            Register::X0.0 as i32,
            0u32,
            TempReg::X8.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0x5u32,
            TempReg::X8.0 as i32,
            TempReg::X7.0 as i32,
            4u32,
            TempReg::X7.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            15i32,
            TempReg::X7.0 as i32,
            1u32,
            TempReg::X7.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X11.0 as i32,
            6u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            (2u32 | (1u32) << if true { 6i32 + 2i32 } else { 0i32 } << 1i32) as i32,
            TempReg::X14.0 as i32,
            7u32,
            TempReg::X7.0 as i32,
            0x13u32,
        ),
    );
    let mut cv3: *mut u8 = (*g).p;
    let mut cv_done: *mut u8 = core::ptr::null_mut();
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, TempReg::X7.0 as i32, 0u32),
    );
    emit(
        g,
        i_type(
            9i32,
            TempReg::X7.0 as i32,
            5u32,
            TempReg::X7.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        i_type(
            13i32,
            TempReg::X7.0 as i32,
            1u32,
            TempReg::X7.0 as i32,
            0x13u32,
        ),
    );
    cv_done = (*g).p;
    emit(g, j_type(0i32, Register::X0.0 as i32));
    patch(cv3, (*g).p);
    emit(
        g,
        ((3u32) << 13i32) & 0xfffff000u32 | ((TempReg::X7.0 as i32) << 7i32) as u32 | 0x37u32,
    );
    patch(cv_done, (*g).p);
    emit(
        g,
        r_type(
            0u32,
            TempReg::X7.0 as i32,
            TempReg::X11.0 as i32,
            6u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    sp_move(g, -48i32);
    emit(
        g,
        s_type(0i32, Register::RA.0 as i32, Register::SP.0 as i32, 2u32),
    );
    let mut k: u32 = 0u32;
    while (k as usize) < core::mem::size_of::<[u8; 8]>() {
        emit(
            g,
            s_type(
                (4u32).wrapping_add((4u32).wrapping_mul(k)) as i32,
                pool[k as usize] as i32,
                Register::SP.0 as i32,
                2u32,
            ),
        );
        k = k.wrapping_add(1);
    }
    emit(
        g,
        i_type(
            264usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            0u32,
            TempReg::X10.0 as i32,
            0x13u32,
        ),
    );
    li(
        g,
        TempReg::X15.0 as i32,
        (*env).gte_handler.unwrap_or(no_handler)(0x4a000012u32 | (3u32) << 17i32),
    );
    c_call(g, TempReg::X15.0 as i32);
    emit(
        g,
        i_type(
            0i32,
            Register::SP.0 as i32,
            2u32,
            Register::RA.0 as i32,
            0x3u32,
        ),
    );
    let mut k_0: u32 = 0u32;
    while (k_0 as usize) < core::mem::size_of::<[u8; 8]>() {
        emit(
            g,
            i_type(
                (4u32).wrapping_add((4u32).wrapping_mul(k_0)) as i32,
                Register::SP.0 as i32,
                2u32,
                pool[k_0 as usize] as i32,
                0x3u32,
            ),
        );
        k_0 = k_0.wrapping_add(1);
    }
    sp_move(g, 48i32);
    emit(
        g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    let mut b: i32 = 0i32;
    while b < 8i32 {
        let mut sf: i32 = b >> 2i32;
        let mut lm: i32 = b >> 1i32 & 1i32;
        let mut tr: i32 = (b & 1i32 == 0) as i32;
        let mut to_rows: *mut u8 = core::ptr::null_mut();
        body[b as usize] = (*g).p;
        let mut cold: [*mut u8; 2] = [core::ptr::null_mut(); 2];
        (*env).mvmva[(b << 1i32 | 1i32) as usize] =
            addr.wrapping_add((*g).p.offset_from(base) as u32) as usize;
        cold[1usize] = emit_mvmva_entry(g, env, 1i32);
        to_rows = (*g).p;
        emit(g, j_type(0i32, Register::X0.0 as i32));
        (*env).mvmva[(b << 1i32) as usize] =
            addr.wrapping_add((*g).p.offset_from(base) as u32) as usize;
        cold[0usize] = emit_mvmva_entry(g, env, 0i32);
        patch(to_rows, (*g).p);
        let mut r: i32 = 0i32;
        while r < 3i32 {
            emit(
                g,
                i_type(
                    6i32 * r,
                    TempReg::X28.0 as i32,
                    1u32,
                    TempReg::X11.0 as i32,
                    0x3u32,
                ),
            );
            emit(
                g,
                r_type(
                    0x1u32,
                    TempReg::X8.0 as i32,
                    TempReg::X11.0 as i32,
                    0u32,
                    TempReg::X11.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                i_type(
                    6i32 * r + 2i32,
                    TempReg::X28.0 as i32,
                    1u32,
                    TempReg::X15.0 as i32,
                    0x3u32,
                ),
            );
            emit(
                g,
                r_type(
                    0x1u32,
                    TempReg::X14.0 as i32,
                    TempReg::X15.0 as i32,
                    0u32,
                    TempReg::X15.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                r_type(
                    0u32,
                    TempReg::X15.0 as i32,
                    TempReg::X11.0 as i32,
                    0u32,
                    TempReg::X11.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                i_type(
                    6i32 * r + 4i32,
                    TempReg::X28.0 as i32,
                    1u32,
                    TempReg::X15.0 as i32,
                    0x3u32,
                ),
            );
            emit(
                g,
                r_type(
                    0x1u32,
                    TempReg::X29.0 as i32,
                    TempReg::X15.0 as i32,
                    0u32,
                    TempReg::X15.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                r_type(
                    0u32,
                    TempReg::X15.0 as i32,
                    TempReg::X11.0 as i32,
                    0u32,
                    TempReg::X11.0 as i32,
                    0x33u32,
                ),
            );
            if sf != 0 {
                emit(
                    g,
                    i_type(
                        0x400i32 | 12i32,
                        TempReg::X11.0 as i32,
                        5u32,
                        TempReg::X11.0 as i32,
                        0x13u32,
                    ),
                );
            }
            if tr != 0 {
                emit(
                    g,
                    i_type(
                        4i32 * r,
                        TempReg::X10.0 as i32,
                        2u32,
                        TempReg::X15.0 as i32,
                        0x3u32,
                    ),
                );
                if sf == 0 {
                    emit(
                        g,
                        i_type(
                            12i32,
                            TempReg::X15.0 as i32,
                            1u32,
                            TempReg::X15.0 as i32,
                            0x13u32,
                        ),
                    );
                }
                emit(
                    g,
                    r_type(
                        0u32,
                        TempReg::X15.0 as i32,
                        TempReg::X11.0 as i32,
                        0u32,
                        TempReg::X11.0 as i32,
                        0x33u32,
                    ),
                );
            }
            emit(
                g,
                s_type(
                    (offset_of!(PsxRegisters, cp2.d) + 4 * ((25i32 + r) as usize)) as i32
                        + 64i32
                        + sp_push,
                    TempReg::X11.0 as i32,
                    Register::S0.0 as i32,
                    2u32,
                ),
            );
            if lm != 0 {
                emit(
                    g,
                    i_type(
                        15i32,
                        TempReg::X11.0 as i32,
                        5u32,
                        TempReg::X15.0 as i32,
                        0x13u32,
                    ),
                );
            } else {
                emit(
                    g,
                    i_type(
                        0x605i32,
                        TempReg::X11.0 as i32,
                        1u32,
                        TempReg::X15.0 as i32,
                        0x13u32,
                    ),
                );
                emit(
                    g,
                    r_type(
                        0u32,
                        TempReg::X11.0 as i32,
                        TempReg::X15.0 as i32,
                        4u32,
                        TempReg::X15.0 as i32,
                        0x33u32,
                    ),
                );
            }
            sat[r as usize] = (*g).p;
            emit(
                g,
                b_type(0i32, Register::X0.0 as i32, TempReg::X15.0 as i32, 1u32),
            );
            emit(
                g,
                s_type(
                    (offset_of!(PsxRegisters, cp2.d) + 4 * ((9i32 + r) as usize)) as i32
                        + 64i32
                        + sp_push,
                    TempReg::X11.0 as i32,
                    Register::S0.0 as i32,
                    1u32,
                ),
            );
            back[r as usize] = (*g).p;
            r += 1;
        }
        emit(
            g,
            i_type(
                0i32,
                Register::RA.0 as i32,
                0u32,
                Register::X0.0 as i32,
                0x67u32,
            ),
        );
        let mut k_1: i32 = 0i32;
        while k_1 < 2i32 {
            let mut after: *mut u8 = cold[k_1 as usize].offset(4i32 as isize);
            patch(cold[k_1 as usize], (*g).p);
            let previous20 = nfix;
            nfix = nfix.wrapping_add(1);
            to_fix[previous20 as usize] = (*g).p;
            emit(g, j_type(0i32, TempReg::X7.0 as i32));
            emit(
                g,
                (0x1f800000i32 >> 10i32) as u32 & 0xfffff000u32
                    | ((TempReg::X7.0 as i32) << 7i32) as u32
                    | 0x37u32,
            );
            emit(
                g,
                j_type(after.offset_from((*g).p) as i32, Register::X0.0 as i32),
            );
            k_1 += 1;
        }
        let mut r_0: i32 = 0i32;
        while r_0 < 3i32 {
            let mut neg: *mut u8 = core::ptr::null_mut();
            let mut store: *mut u8 = core::ptr::null_mut();
            patch(sat[r_0 as usize], (*g).p);
            neg = (*g).p;
            emit(
                g,
                b_type(0i32, Register::X0.0 as i32, TempReg::X11.0 as i32, 4u32),
            );
            li(g, TempReg::X15.0 as i32, 0x7fffu32);
            store = (*g).p;
            emit(g, j_type(0i32, Register::X0.0 as i32));
            patch(neg, (*g).p);
            li(
                g,
                TempReg::X15.0 as i32,
                if lm != 0 { 0u32 } else { -0x8000i32 as u32 },
            );
            patch(store, (*g).p);
            emit(
                g,
                s_type(
                    (offset_of!(PsxRegisters, cp2.d) + 4 * ((9i32 + r_0) as usize)) as i32
                        + 64i32
                        + sp_push,
                    TempReg::X15.0 as i32,
                    Register::S0.0 as i32,
                    1u32,
                ),
            );
            emit(
                g,
                i_type(
                    516usize as i32 + 64i32 + sp_push,
                    Register::S0.0 as i32,
                    2u32,
                    TempReg::X15.0 as i32,
                    0x3u32,
                ),
            );
            emit(
                g,
                ((1u32) << 24i32 - r_0 | if r_0 < 2i32 { (1u32) << 31i32 } else { 0u32 })
                    & 0xfffff000u32
                    | ((TempReg::X11.0 as i32) << 7i32) as u32
                    | 0x37u32,
            );
            emit(
                g,
                r_type(
                    0u32,
                    TempReg::X11.0 as i32,
                    TempReg::X15.0 as i32,
                    6u32,
                    TempReg::X15.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                g,
                s_type(
                    516usize as i32 + 64i32 + sp_push,
                    TempReg::X15.0 as i32,
                    Register::S0.0 as i32,
                    2u32,
                ),
            );
            emit(
                g,
                j_type(
                    back[r_0 as usize].offset_from((*g).p) as i32,
                    Register::X0.0 as i32,
                ),
            );
            r_0 += 1;
        }
        b += 1;
    }
    let mut k_2: u32 = 0u32;
    while k_2 < nfix {
        patch(to_fix[k_2 as usize], (*g).p);
        k_2 = k_2.wrapping_add(1);
    }
    range_matrix(
        g,
        TempReg::X28.0 as i32,
        0i32,
        TempReg::X11.0 as i32,
        TempReg::X15.0 as i32,
        TempReg::X8.0 as i32,
        (&raw mut fix_fail as *mut *mut u8).offset(0isize),
    );
    emit(
        g,
        i_type(
            (2u32 | (1u32) << if true { 6i32 + 2i32 } else { 0i32 } << 1i32) as i32,
            TempReg::X14.0 as i32,
            7u32,
            TempReg::X15.0 as i32,
            0x13u32,
        ),
    );
    let mut no_vector: *mut u8 = (*g).p;
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, TempReg::X15.0 as i32, 0u32),
    );
    range_vector(
        g,
        TempReg::X10.0 as i32,
        0i32,
        TempReg::X11.0 as i32,
        TempReg::X15.0 as i32,
        TempReg::X8.0 as i32,
        (&raw mut fix_fail as *mut *mut u8).offset(1isize),
    );
    patch(no_vector, (*g).p);
    emit(
        g,
        i_type(
            880_i32 + 64i32 + sp_push,
            Register::SP.0 as i32,
            2u32,
            TempReg::X8.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X14.0 as i32,
            TempReg::X8.0 as i32,
            6u32,
            TempReg::X8.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        s_type(
            880_i32 + 64i32 + sp_push,
            TempReg::X8.0 as i32,
            Register::SP.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        i_type(
            0i32,
            TempReg::X7.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    patch(fix_fail[0usize], (*g).p);
    patch(fix_fail[1usize], (*g).p);
    emit(
        g,
        j_type(slow.offset_from((*g).p) as i32, Register::X0.0 as i32),
    );
    if emit_over == 0 {
        static rd: [u8; 3] = [
            TempReg::X8.0 as i32 as u8,
            TempReg::X15.0 as i32 as u8,
            TempReg::X8.0 as i32 as u8,
        ];
        static to: [u8; 3] = [4u8, 2u8, 6u8];
        let mut c: i32 = 0i32;
        while c < 3i32 {
            write32(
                cut[c as usize],
                i_type(
                    body[to[c as usize] as usize].offset_from(at) as i32 / 2i32,
                    TempReg::X7.0 as i32,
                    3u32,
                    rd[c as usize] as i32,
                    0x13u32,
                ),
            );
            c += 1;
        }
    }
}
#[cold]
unsafe fn emit_dpcs(
    mut g: *mut Generator,
    mut env: *mut rv32rec_env,
    mut addr: u32,
    mut base: *mut u8,
    mut lm: i32,
) {
    let mut code: u32 = 0x80010u32 | (lm as u32) << 10i32;
    let mut cold: *mut u8 = core::ptr::null_mut();
    let mut ranged: *mut u8 = core::ptr::null_mut();
    let mut fail: *mut u8 = core::ptr::null_mut();
    (*env).dpcs[lm as usize] = addr.wrapping_add((*g).p.offset_from(base) as u32) as usize;
    emit(
        g,
        i_type(
            880_i32 + 64i32 + sp_push + 1i32,
            Register::SP.0 as i32,
            4u32,
            TempReg::X29.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            ((1u32) << if 2i32 != 0 { 6i32 + 2i32 * 2i32 } else { 0i32 } << 1i32 >> 8i32) as i32,
            TempReg::X29.0 as i32,
            7u32,
            TempReg::X11.0 as i32,
            0x13u32,
        ),
    );
    cold = (*g).p;
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, TempReg::X11.0 as i32, 0u32),
    );
    ranged = (*g).p;
    emit(
        g,
        i_type(
            348usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X11.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            352usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X28.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        s_type(
            344usize as i32 + 64i32 + sp_push,
            TempReg::X11.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        s_type(
            348usize as i32 + 64i32 + sp_push,
            TempReg::X28.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        i_type(
            288usize as i32 + 64i32 + sp_push + 3i32,
            Register::S0.0 as i32,
            4u32,
            TempReg::X11.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        s_type(
            352usize as i32 + 64i32 + sp_push + 3i32,
            TempReg::X11.0 as i32,
            Register::S0.0 as i32,
            0u32,
        ),
    );
    li(g, TempReg::X7.0 as i32, 0x7fffu32);
    li(g, TempReg::X14.0 as i32, -0x8000i32 as u32);
    emit(
        g,
        i_type(
            296usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            1u32,
            TempReg::X10.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            0i32,
            Register::X0.0 as i32,
            0u32,
            TempReg::X15.0 as i32,
            0x13u32,
        ),
    );
    let mut i: i32 = 0i32;
    while i < 3i32 {
        emit(
            g,
            i_type(
                (offset_of!(PsxRegisters, cp2.c) + 4 * ((21i32 + i) as usize)) as i32
                    + 64i32
                    + sp_push,
                Register::S0.0 as i32,
                2u32,
                TempReg::X28.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            i_type(
                288usize as i32 + 64i32 + sp_push + i,
                Register::S0.0 as i32,
                4u32,
                TempReg::X29.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            i_type(
                4i32,
                TempReg::X29.0 as i32,
                1u32,
                TempReg::X29.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0x20u32,
                TempReg::X29.0 as i32,
                TempReg::X28.0 as i32,
                0u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0x5u32,
                TempReg::X7.0 as i32,
                TempReg::X28.0 as i32,
                4u32,
                TempReg::X11.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0x5u32,
                TempReg::X14.0 as i32,
                TempReg::X11.0 as i32,
                6u32,
                TempReg::X11.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X28.0 as i32,
                TempReg::X11.0 as i32,
                4u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X28.0 as i32,
                Register::X0.0 as i32,
                3u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                24i32 - i,
                TempReg::X28.0 as i32,
                1u32,
                TempReg::X28.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X28.0 as i32,
                TempReg::X15.0 as i32,
                6u32,
                TempReg::X15.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0x1u32,
                TempReg::X10.0 as i32,
                TempReg::X11.0 as i32,
                0u32,
                TempReg::X11.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                12i32,
                TempReg::X29.0 as i32,
                1u32,
                TempReg::X29.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X29.0 as i32,
                TempReg::X11.0 as i32,
                0u32,
                TempReg::X11.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                0x400i32 | 12i32,
                TempReg::X11.0 as i32,
                5u32,
                TempReg::X11.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            s_type(
                (offset_of!(PsxRegisters, cp2.d) + 4 * ((25i32 + i) as usize)) as i32
                    + 64i32
                    + sp_push,
                TempReg::X11.0 as i32,
                Register::S0.0 as i32,
                2u32,
            ),
        );
        emit(
            g,
            r_type(
                0x5u32,
                TempReg::X7.0 as i32,
                TempReg::X11.0 as i32,
                4u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0x5u32,
                if lm != 0 {
                    Register::X0.0 as i32
                } else {
                    TempReg::X14.0 as i32
                },
                TempReg::X28.0 as i32,
                6u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            s_type(
                (offset_of!(PsxRegisters, cp2.d) + 4 * ((9i32 + i) as usize)) as i32
                    + 64i32
                    + sp_push,
                TempReg::X28.0 as i32,
                Register::S0.0 as i32,
                1u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X11.0 as i32,
                TempReg::X28.0 as i32,
                4u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X28.0 as i32,
                Register::X0.0 as i32,
                3u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                24i32 - i,
                TempReg::X28.0 as i32,
                1u32,
                TempReg::X28.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X28.0 as i32,
                TempReg::X15.0 as i32,
                6u32,
                TempReg::X15.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                0x400i32 | 4i32,
                TempReg::X11.0 as i32,
                5u32,
                TempReg::X11.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            i_type(
                8i32,
                TempReg::X11.0 as i32,
                5u32,
                TempReg::X28.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X28.0 as i32,
                Register::X0.0 as i32,
                3u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                21i32 - i,
                TempReg::X28.0 as i32,
                1u32,
                TempReg::X28.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X28.0 as i32,
                TempReg::X15.0 as i32,
                6u32,
                TempReg::X15.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0x5u32,
                Register::X0.0 as i32,
                TempReg::X11.0 as i32,
                6u32,
                TempReg::X11.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                0xffi32,
                Register::X0.0 as i32,
                0u32,
                TempReg::X28.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0x5u32,
                TempReg::X28.0 as i32,
                TempReg::X11.0 as i32,
                4u32,
                TempReg::X11.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            s_type(
                352usize as i32 + 64i32 + sp_push + i,
                TempReg::X11.0 as i32,
                Register::S0.0 as i32,
                0u32,
            ),
        );
        i += 1;
    }
    emit(
        g,
        i_type(
            23i32,
            TempReg::X15.0 as i32,
            5u32,
            TempReg::X11.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X11.0 as i32,
            Register::X0.0 as i32,
            3u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            31i32,
            TempReg::X11.0 as i32,
            1u32,
            TempReg::X11.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X11.0 as i32,
            TempReg::X15.0 as i32,
            6u32,
            TempReg::X15.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        s_type(
            516usize as i32 + 64i32 + sp_push,
            TempReg::X15.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        (0x1f800000i32 >> 10i32) as u32 & 0xfffff000u32
            | ((TempReg::X7.0 as i32) << 7i32) as u32
            | 0x37u32,
    );
    emit(
        g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    patch(cold, (*g).p);
    range_vector(
        g,
        Register::S0.0 as i32,
        476usize as i32 + STATE_K + sp_push,
        TempReg::X10.0 as i32,
        TempReg::X11.0 as i32,
        TempReg::X7.0 as i32,
        &raw mut fail,
    );
    emit(
        g,
        i_type(
            ((1u32) << if 2i32 != 0 { 6i32 + 2i32 * 2i32 } else { 0i32 } << 1i32 >> 8i32) as i32,
            TempReg::X29.0 as i32,
            6u32,
            TempReg::X29.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        s_type(
            880_i32 + 64i32 + sp_push + 1i32,
            TempReg::X29.0 as i32,
            Register::SP.0 as i32,
            0u32,
        ),
    );
    emit(
        g,
        j_type(ranged.offset_from((*g).p) as i32, Register::X0.0 as i32),
    );
    patch(fail, (*g).p);
    sp_move(g, -48i32);
    emit(
        g,
        s_type(0i32, Register::RA.0 as i32, Register::SP.0 as i32, 2u32),
    );
    let mut k: u32 = 0u32;
    while (k as usize) < core::mem::size_of::<[u8; 8]>() {
        emit(
            g,
            s_type(
                (4u32).wrapping_add((4u32).wrapping_mul(k)) as i32,
                pool[k as usize] as i32,
                Register::SP.0 as i32,
                2u32,
            ),
        );
        k = k.wrapping_add(1);
    }
    emit(
        g,
        i_type(
            264usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            0u32,
            Register::A0.0 as i32,
            0x13u32,
        ),
    );
    li(g, Register::A1.0 as i32, code);
    li(
        g,
        Register::T5.0 as i32,
        (*env).gte_handler.unwrap_or(no_handler)(code),
    );
    c_call(g, Register::T5.0 as i32);
    emit(
        g,
        i_type(
            0i32,
            Register::SP.0 as i32,
            2u32,
            Register::RA.0 as i32,
            0x3u32,
        ),
    );
    let mut k_0: u32 = 0u32;
    while (k_0 as usize) < core::mem::size_of::<[u8; 8]>() {
        emit(
            g,
            i_type(
                (4u32).wrapping_add((4u32).wrapping_mul(k_0)) as i32,
                Register::SP.0 as i32,
                2u32,
                pool[k_0 as usize] as i32,
                0x3u32,
            ),
        );
        k_0 = k_0.wrapping_add(1);
    }
    sp_move(g, 48i32);
    emit(
        g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
}
#[cold]
unsafe fn emit_dcpl(
    mut g: *mut Generator,
    mut env: *mut rv32rec_env,
    mut addr: u32,
    mut base: *mut u8,
    mut lm: i32,
) {
    let mut code: u32 = 0x80029u32 | (lm as u32) << 10i32;
    let mut cold: *mut u8 = core::ptr::null_mut();
    let mut ranged: *mut u8 = core::ptr::null_mut();
    let mut fail: *mut u8 = core::ptr::null_mut();
    (*env).dcpl[lm as usize] = addr.wrapping_add((*g).p.offset_from(base) as u32) as usize;
    emit(
        g,
        i_type(
            880_i32 + 64i32 + sp_push + 1i32,
            Register::SP.0 as i32,
            4u32,
            TempReg::X29.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            ((1u32) << if 2i32 != 0 { 6i32 + 2i32 * 2i32 } else { 0i32 } << 1i32 >> 8i32) as i32,
            TempReg::X29.0 as i32,
            7u32,
            TempReg::X11.0 as i32,
            0x13u32,
        ),
    );
    cold = (*g).p;
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, TempReg::X11.0 as i32, 0u32),
    );
    ranged = (*g).p;
    emit(
        g,
        i_type(
            348usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X11.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            352usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X28.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        s_type(
            344usize as i32 + 64i32 + sp_push,
            TempReg::X11.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        s_type(
            348usize as i32 + 64i32 + sp_push,
            TempReg::X28.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        i_type(
            288usize as i32 + 64i32 + sp_push + 3i32,
            Register::S0.0 as i32,
            4u32,
            TempReg::X11.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        s_type(
            352usize as i32 + 64i32 + sp_push + 3i32,
            TempReg::X11.0 as i32,
            Register::S0.0 as i32,
            0u32,
        ),
    );
    li(g, TempReg::X7.0 as i32, 0x7fffu32);
    li(g, TempReg::X14.0 as i32, -0x8000i32 as u32);
    emit(
        g,
        i_type(
            296usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            1u32,
            TempReg::X10.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            0i32,
            Register::X0.0 as i32,
            0u32,
            TempReg::X15.0 as i32,
            0x13u32,
        ),
    );
    let mut i: i32 = 0i32;
    while i < 3i32 {
        emit(
            g,
            i_type(
                (offset_of!(PsxRegisters, cp2.c) + 4 * ((21i32 + i) as usize)) as i32
                    + 64i32
                    + sp_push,
                Register::S0.0 as i32,
                2u32,
                TempReg::X28.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            i_type(
                288usize as i32 + 64i32 + sp_push + i,
                Register::S0.0 as i32,
                4u32,
                TempReg::X29.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            i_type(
                (offset_of!(PsxRegisters, cp2.d) + 4 * ((9i32 + i) as usize)) as i32
                    + 64i32
                    + sp_push,
                Register::S0.0 as i32,
                1u32,
                TempReg::X11.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            r_type(
                0x1u32,
                TempReg::X11.0 as i32,
                TempReg::X29.0 as i32,
                0u32,
                TempReg::X29.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                4i32,
                TempReg::X29.0 as i32,
                1u32,
                TempReg::X29.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0x20u32,
                TempReg::X29.0 as i32,
                Register::X0.0 as i32,
                0u32,
                TempReg::X11.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                0x400i32 | 12i32,
                TempReg::X11.0 as i32,
                5u32,
                TempReg::X11.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X11.0 as i32,
                TempReg::X28.0 as i32,
                0u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0x5u32,
                TempReg::X7.0 as i32,
                TempReg::X28.0 as i32,
                4u32,
                TempReg::X11.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0x5u32,
                TempReg::X14.0 as i32,
                TempReg::X11.0 as i32,
                6u32,
                TempReg::X11.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X28.0 as i32,
                TempReg::X11.0 as i32,
                4u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X28.0 as i32,
                Register::X0.0 as i32,
                3u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                24i32 - i,
                TempReg::X28.0 as i32,
                1u32,
                TempReg::X28.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X28.0 as i32,
                TempReg::X15.0 as i32,
                6u32,
                TempReg::X15.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0x1u32,
                TempReg::X10.0 as i32,
                TempReg::X11.0 as i32,
                0u32,
                TempReg::X11.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X29.0 as i32,
                TempReg::X11.0 as i32,
                0u32,
                TempReg::X11.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                0x400i32 | 12i32,
                TempReg::X11.0 as i32,
                5u32,
                TempReg::X11.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            s_type(
                (offset_of!(PsxRegisters, cp2.d) + 4 * ((25i32 + i) as usize)) as i32
                    + 64i32
                    + sp_push,
                TempReg::X11.0 as i32,
                Register::S0.0 as i32,
                2u32,
            ),
        );
        emit(
            g,
            r_type(
                0x5u32,
                TempReg::X7.0 as i32,
                TempReg::X11.0 as i32,
                4u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0x5u32,
                if lm != 0 {
                    Register::X0.0 as i32
                } else {
                    TempReg::X14.0 as i32
                },
                TempReg::X28.0 as i32,
                6u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            s_type(
                (offset_of!(PsxRegisters, cp2.d) + 4 * ((9i32 + i) as usize)) as i32
                    + 64i32
                    + sp_push,
                TempReg::X28.0 as i32,
                Register::S0.0 as i32,
                1u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X11.0 as i32,
                TempReg::X28.0 as i32,
                4u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X28.0 as i32,
                Register::X0.0 as i32,
                3u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                24i32 - i,
                TempReg::X28.0 as i32,
                1u32,
                TempReg::X28.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X28.0 as i32,
                TempReg::X15.0 as i32,
                6u32,
                TempReg::X15.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                0x400i32 | 4i32,
                TempReg::X11.0 as i32,
                5u32,
                TempReg::X11.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            i_type(
                8i32,
                TempReg::X11.0 as i32,
                5u32,
                TempReg::X28.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X28.0 as i32,
                Register::X0.0 as i32,
                3u32,
                TempReg::X28.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                21i32 - i,
                TempReg::X28.0 as i32,
                1u32,
                TempReg::X28.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                TempReg::X28.0 as i32,
                TempReg::X15.0 as i32,
                6u32,
                TempReg::X15.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0x5u32,
                Register::X0.0 as i32,
                TempReg::X11.0 as i32,
                6u32,
                TempReg::X11.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                0xffi32,
                Register::X0.0 as i32,
                0u32,
                TempReg::X28.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            r_type(
                0x5u32,
                TempReg::X28.0 as i32,
                TempReg::X11.0 as i32,
                4u32,
                TempReg::X11.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            s_type(
                352usize as i32 + 64i32 + sp_push + i,
                TempReg::X11.0 as i32,
                Register::S0.0 as i32,
                0u32,
            ),
        );
        i += 1;
    }
    emit(
        g,
        i_type(
            23i32,
            TempReg::X15.0 as i32,
            5u32,
            TempReg::X11.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X11.0 as i32,
            Register::X0.0 as i32,
            3u32,
            TempReg::X11.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            31i32,
            TempReg::X11.0 as i32,
            1u32,
            TempReg::X11.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X11.0 as i32,
            TempReg::X15.0 as i32,
            6u32,
            TempReg::X15.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        s_type(
            516usize as i32 + 64i32 + sp_push,
            TempReg::X15.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        (0x1f800000i32 >> 10i32) as u32 & 0xfffff000u32
            | ((TempReg::X7.0 as i32) << 7i32) as u32
            | 0x37u32,
    );
    emit(
        g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    patch(cold, (*g).p);
    range_vector(
        g,
        Register::S0.0 as i32,
        476usize as i32 + STATE_K + sp_push,
        TempReg::X10.0 as i32,
        TempReg::X11.0 as i32,
        TempReg::X7.0 as i32,
        &raw mut fail,
    );
    emit(
        g,
        i_type(
            ((1u32) << if 2i32 != 0 { 6i32 + 2i32 * 2i32 } else { 0i32 } << 1i32 >> 8i32) as i32,
            TempReg::X29.0 as i32,
            6u32,
            TempReg::X29.0 as i32,
            0x13u32,
        ),
    );
    emit(
        g,
        s_type(
            880_i32 + 64i32 + sp_push + 1i32,
            TempReg::X29.0 as i32,
            Register::SP.0 as i32,
            0u32,
        ),
    );
    emit(
        g,
        j_type(ranged.offset_from((*g).p) as i32, Register::X0.0 as i32),
    );
    patch(fail, (*g).p);
    sp_move(g, -48i32);
    emit(
        g,
        s_type(0i32, Register::RA.0 as i32, Register::SP.0 as i32, 2u32),
    );
    let mut k: u32 = 0u32;
    while (k as usize) < core::mem::size_of::<[u8; 8]>() {
        emit(
            g,
            s_type(
                (4u32).wrapping_add((4u32).wrapping_mul(k)) as i32,
                pool[k as usize] as i32,
                Register::SP.0 as i32,
                2u32,
            ),
        );
        k = k.wrapping_add(1);
    }
    emit(
        g,
        i_type(
            264usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            0u32,
            Register::A0.0 as i32,
            0x13u32,
        ),
    );
    li(g, Register::A1.0 as i32, code);
    li(
        g,
        Register::T5.0 as i32,
        (*env).gte_handler.unwrap_or(no_handler)(code),
    );
    c_call(g, Register::T5.0 as i32);
    emit(
        g,
        i_type(
            0i32,
            Register::SP.0 as i32,
            2u32,
            Register::RA.0 as i32,
            0x3u32,
        ),
    );
    let mut k_0: u32 = 0u32;
    while (k_0 as usize) < core::mem::size_of::<[u8; 8]>() {
        emit(
            g,
            i_type(
                (4u32).wrapping_add((4u32).wrapping_mul(k_0)) as i32,
                Register::SP.0 as i32,
                2u32,
                pool[k_0 as usize] as i32,
                0x3u32,
            ),
        );
        k_0 = k_0.wrapping_add(1);
    }
    sp_move(g, 48i32);
    emit(
        g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
}
#[cold]
unsafe fn emit_gpf(
    mut g: *mut Generator,
    mut env: *mut rv32rec_env,
    mut addr: u32,
    mut base: *mut u8,
    mut lm: i32,
) {
    let mut code: u32 = 0x8003du32 | (lm as u32) << 10i32;
    static mac: [u8; 3] = [
        TempReg::X11.0 as i32 as u8,
        TempReg::X28.0 as i32 as u8,
        TempReg::X29.0 as i32 as u8,
    ];
    let mut slow: *mut u8 = core::ptr::null_mut();
    (*env).gpf[lm as usize] = addr.wrapping_add((*g).p.offset_from(base) as u32) as usize;
    emit(
        g,
        i_type(
            296usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            1u32,
            TempReg::X10.0 as i32,
            0x3u32,
        ),
    );
    let mut i: i32 = 0i32;
    while i < 3i32 {
        emit(
            g,
            i_type(
                (offset_of!(PsxRegisters, cp2.d) + 4 * ((9i32 + i) as usize)) as i32
                    + 64i32
                    + sp_push,
                Register::S0.0 as i32,
                1u32,
                mac[i as usize] as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            r_type(
                0x1u32,
                TempReg::X10.0 as i32,
                mac[i as usize] as i32,
                0u32,
                mac[i as usize] as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                0x400i32 | 12i32,
                mac[i as usize] as i32,
                5u32,
                mac[i as usize] as i32,
                0x13u32,
            ),
        );
        i += 1;
    }
    emit(
        g,
        r_type(
            0u32,
            TempReg::X28.0 as i32,
            TempReg::X11.0 as i32,
            6u32,
            TempReg::X14.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        r_type(
            0u32,
            TempReg::X29.0 as i32,
            TempReg::X14.0 as i32,
            6u32,
            TempReg::X14.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            12i32,
            TempReg::X14.0 as i32,
            5u32,
            TempReg::X14.0 as i32,
            0x13u32,
        ),
    );
    slow = (*g).p;
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, TempReg::X14.0 as i32, 1u32),
    );
    emit(
        g,
        i_type(
            348usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X14.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        i_type(
            352usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            TempReg::X15.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        s_type(
            344usize as i32 + 64i32 + sp_push,
            TempReg::X14.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        s_type(
            348usize as i32 + 64i32 + sp_push,
            TempReg::X15.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        i_type(
            288usize as i32 + 64i32 + sp_push + 3i32,
            Register::S0.0 as i32,
            4u32,
            TempReg::X14.0 as i32,
            0x3u32,
        ),
    );
    emit(
        g,
        s_type(
            352usize as i32 + 64i32 + sp_push + 3i32,
            TempReg::X14.0 as i32,
            Register::S0.0 as i32,
            0u32,
        ),
    );
    let mut i_0: i32 = 0i32;
    while i_0 < 3i32 {
        emit(
            g,
            s_type(
                (offset_of!(PsxRegisters, cp2.d) + 4 * ((25i32 + i_0) as usize)) as i32
                    + 64i32
                    + sp_push,
                mac[i_0 as usize] as i32,
                Register::S0.0 as i32,
                2u32,
            ),
        );
        emit(
            g,
            s_type(
                (offset_of!(PsxRegisters, cp2.d) + 4 * ((9i32 + i_0) as usize)) as i32
                    + 64i32
                    + sp_push,
                mac[i_0 as usize] as i32,
                Register::S0.0 as i32,
                1u32,
            ),
        );
        emit(
            g,
            i_type(
                4i32,
                mac[i_0 as usize] as i32,
                5u32,
                mac[i_0 as usize] as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            s_type(
                352usize as i32 + 64i32 + sp_push + i_0,
                mac[i_0 as usize] as i32,
                Register::S0.0 as i32,
                0u32,
            ),
        );
        i_0 += 1;
    }
    emit(
        g,
        s_type(
            516usize as i32 + 64i32 + sp_push,
            Register::X0.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    patch(slow, (*g).p);
    sp_move(g, -48i32);
    emit(
        g,
        s_type(0i32, Register::RA.0 as i32, Register::SP.0 as i32, 2u32),
    );
    let mut k: u32 = 0u32;
    while (k as usize) < core::mem::size_of::<[u8; 8]>() {
        emit(
            g,
            s_type(
                (4u32).wrapping_add((4u32).wrapping_mul(k)) as i32,
                pool[k as usize] as i32,
                Register::SP.0 as i32,
                2u32,
            ),
        );
        k = k.wrapping_add(1);
    }
    emit(
        g,
        i_type(
            264usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            0u32,
            Register::A0.0 as i32,
            0x13u32,
        ),
    );
    li(g, Register::A1.0 as i32, code);
    li(
        g,
        Register::T5.0 as i32,
        (*env).gte_handler.unwrap_or(no_handler)(code),
    );
    c_call(g, Register::T5.0 as i32);
    emit(
        g,
        i_type(
            0i32,
            Register::SP.0 as i32,
            2u32,
            Register::RA.0 as i32,
            0x3u32,
        ),
    );
    let mut k_0: u32 = 0u32;
    while (k_0 as usize) < core::mem::size_of::<[u8; 8]>() {
        emit(
            g,
            i_type(
                (4u32).wrapping_add((4u32).wrapping_mul(k_0)) as i32,
                Register::SP.0 as i32,
                2u32,
                pool[k_0 as usize] as i32,
                0x3u32,
            ),
        );
        k_0 = k_0.wrapping_add(1);
    }
    sp_move(g, 48i32);
    emit(
        g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
}
#[cold]
unsafe fn shared_io_read(
    mut g: *mut Generator,
    mut env: *const rv32rec_env,
    mut k: i32,
) {
    let mut page: [*mut u8; 3] = [core::ptr::null_mut(); 3];
    let mut irq: *mut u8 = core::ptr::null_mut();
    let mut miss: [*mut u8; 5] = [core::ptr::null_mut(); 5];
    let mut mode: *mut u8 = core::ptr::null_mut();
    let mut done: *mut u8 = core::ptr::null_mut();
    let mut one: *mut u8 = core::ptr::null_mut();
    let mut nm: u32 = 0u32;
    static pages: [u32; 3] = [0x1f80u32, 0x9f80u32, 0xbf80u32];
    emit(
        g,
        i_type(
            16i32,
            Register::A1.0 as i32,
            5u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    let mut i: u32 = 0u32;
    while i < 3u32 {
        li(g, Register::T1.0 as i32, pages[i as usize]);
        page[i as usize] = (*g).p;
        emit(
            g,
            b_type(0i32, Register::T1.0 as i32, Register::T0.0 as i32, 0u32),
        );
        i = i.wrapping_add(1);
    }
    emit(
        g,
        i_type(
            4i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    let mut i_0: u32 = 0u32;
    while i_0 < 3u32 {
        patch(page[i_0 as usize], (*g).p);
        i_0 = i_0.wrapping_add(1);
    }
    emit(
        g,
        r_type(
            0x4u32,
            0i32,
            Register::A1.0 as i32,
            4u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    li(g, Register::T1.0 as i32, 0x1070u32);
    emit(
        g,
        r_type(
            0x20u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        g,
        i_type(
            8i32,
            Register::T0.0 as i32,
            3u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    irq = (*g).p;
    emit(
        g,
        b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 1u32),
    );
    if (*env).rcnts != 0 {
        emit(
            g,
            i_type(
                0x1070i32 - 0x1100i32,
                Register::T0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
        emit(
            g,
            i_type(
                0x30i32,
                Register::T0.0 as i32,
                3u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
        let previous4 = nm;
        nm = nm.wrapping_add(1);
        miss[previous4 as usize] = (*g).p;
        emit(
            g,
            b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 0u32),
        );
        emit(
            g,
            i_type(
                if k < 2i32 { 14i32 } else { 15i32 },
                Register::T0.0 as i32,
                7u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
        mode = (*g).p;
        emit(
            g,
            b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 0u32),
        );
        emit(
            g,
            i_type(
                4i32,
                Register::T1.0 as i32,
                4u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
        let previous5 = nm;
        nm = nm.wrapping_add(1);
        miss[previous5 as usize] = (*g).p;
        emit(
            g,
            b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 1u32),
        );
        emit(
            g,
            i_type(
                4i32,
                Register::T0.0 as i32,
                5u32,
                Register::A0.0 as i32,
                0x13u32,
            ),
        );
        li(
            g,
            Register::T1.0 as i32,
            core::mem::size_of::<Rcnt>() as u32,
        );
        emit(
            g,
            r_type(
                0x1u32,
                Register::T1.0 as i32,
                Register::A0.0 as i32,
                0u32,
                Register::A0.0 as i32,
                0x33u32,
            ),
        );
        li(g, Register::T1.0 as i32, (*env).rcnts as u32);
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::A0.0 as i32,
                0u32,
                Register::A0.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                0usize as i32,
                Register::A0.0 as i32,
                5u32,
                Register::T0.0 as i32,
                0x3u32,
            ),
        );
        li(g, Register::T1.0 as i32, 0x1800u32);
        emit(
            g,
            r_type(
                0x20u32,
                Register::T1.0 as i32,
                Register::T0.0 as i32,
                7u32,
                Register::T1.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            s_type(
                0usize as i32,
                Register::T1.0 as i32,
                Register::A0.0 as i32,
                1u32,
            ),
        );
        emit(
            g,
            i_type(
                0i32,
                Register::T0.0 as i32,
                0u32,
                Register::A0.0 as i32,
                0x13u32,
            ),
        );
        done = (*g).p;
        emit(g, j_type(0i32, Register::X0.0 as i32));
        patch(mode, (*g).p);
        emit(
            g,
            i_type(
                0x10i32,
                Register::T0.0 as i32,
                3u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
        let previous6 = nm;
        nm = nm.wrapping_add(1);
        miss[previous6 as usize] = (*g).p;
        emit(
            g,
            b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 1u32),
        );
        emit(
            g,
            i_type(
                4i32,
                Register::T0.0 as i32,
                5u32,
                Register::A0.0 as i32,
                0x13u32,
            ),
        );
        li(
            g,
            Register::T1.0 as i32,
            core::mem::size_of::<Rcnt>() as u32,
        );
        emit(
            g,
            r_type(
                0x1u32,
                Register::T1.0 as i32,
                Register::A0.0 as i32,
                0u32,
                Register::A0.0 as i32,
                0x33u32,
            ),
        );
        li(g, Register::T1.0 as i32, (*env).rcnts as u32);
        emit(
            g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::A0.0 as i32,
                0u32,
                Register::A0.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            r_type(
                0u32,
                Register::T2.0 as i32,
                Register::S3.0 as i32,
                0u32,
                Register::T1.0 as i32,
                0x33u32,
            ),
        );
        cycle_at_rt(g, 0i32);
        emit(
            g,
            i_type(
                24usize as i32,
                Register::A0.0 as i32,
                2u32,
                Register::T1.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            r_type(
                0x20u32,
                Register::T1.0 as i32,
                Register::T0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        emit(
            g,
            i_type(
                4usize as i32,
                Register::A0.0 as i32,
                2u32,
                Register::T2.0 as i32,
                0x3u32,
            ),
        );
        emit(
            g,
            i_type(
                1i32,
                Register::X0.0 as i32,
                0u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
        one = (*g).p;
        emit(
            g,
            b_type(0i32, Register::T2.0 as i32, Register::T1.0 as i32, 7u32),
        );
        emit(
            g,
            r_type(
                0x1u32,
                Register::T2.0 as i32,
                Register::T0.0 as i32,
                5u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        patch(one, (*g).p);
        emit(
            g,
            r_type(
                0x4u32,
                0i32,
                Register::T0.0 as i32,
                4u32,
                Register::A0.0 as i32,
                0x33u32,
            ),
        );
        patch(done, (*g).p);
        if k < 2i32 {
            emit(
                g,
                i_type(
                    1i32,
                    Register::A1.0 as i32,
                    7u32,
                    Register::T1.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                g,
                i_type(
                    3i32,
                    Register::T1.0 as i32,
                    1u32,
                    Register::T1.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                g,
                r_type(
                    0u32,
                    Register::T1.0 as i32,
                    Register::A0.0 as i32,
                    5u32,
                    Register::A0.0 as i32,
                    0x33u32,
                ),
            );
            if k == 0i32 {
                emit(
                    g,
                    i_type(
                        24i32,
                        Register::A0.0 as i32,
                        1u32,
                        Register::A0.0 as i32,
                        0x13u32,
                    ),
                );
                emit(
                    g,
                    i_type(
                        0x400i32 | 24i32,
                        Register::A0.0 as i32,
                        5u32,
                        Register::A0.0 as i32,
                        0x13u32,
                    ),
                );
            } else {
                emit(
                    g,
                    i_type(
                        255i32,
                        Register::A0.0 as i32,
                        7u32,
                        Register::A0.0 as i32,
                        0x13u32,
                    ),
                );
            }
        } else if k == 2i32 {
            emit(
                g,
                i_type(
                    0x605i32,
                    Register::A0.0 as i32,
                    1u32,
                    Register::A0.0 as i32,
                    0x13u32,
                ),
            );
        }
        emit(
            g,
            i_type(
                0i32,
                Register::RA.0 as i32,
                0u32,
                Register::X0.0 as i32,
                0x67u32,
            ),
        );
    }
    while nm != 0 {
        nm = nm.wrapping_sub(1);
        patch(miss[nm as usize], (*g).p);
    }
    emit(
        g,
        i_type(
            4i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    patch(irq, (*g).p);
    li(
        g,
        Register::T1.0 as i32,
        ((*env).hw as u32).wrapping_add(0x1070u32),
    );
    emit(
        g,
        r_type(
            0u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(g, load_insn(k, 0i32));
    emit(
        g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
}
#[unsafe(no_mangle)]
#[cold]
unsafe extern "C" fn rv32rec_shared(
    mut out: *mut c_void,
    mut addr: u32,
    mut room: usize,
    mut env: *mut rv32rec_env,
) -> usize {
    static pages: [u32; 3] = [0x1f800000u32, 0x9f800000u32, 0xbf800000u32];
    let mut g: Generator = Generator {
        p: out as *mut u8,
        base: out as *mut u8,
        c_call: core::ptr::null_mut(),
        env: core::ptr::null::<rv32rec_env>(),
        exits: core::ptr::null_mut::<rv32rec_exit>(),
        nexits: 0,
        trap: core::ptr::null_mut::<trap>(),
        ntrap: 0,
        slow: core::ptr::null_mut::<slow>(),
        nslow: 0,
        due: core::ptr::null_mut::<due>(),
        ndue: 0,
        nsel: 0,
        nf_need: 0,
        at: FaultSite { pc: 0, bd: 0 },
        gte_clr: 0,
        ready: pend { reg: 0, word: 0 },
        delayed: pend { reg: 0, word: 0 },
        cur: pend { reg: 0, word: 0 },
        step: 0,
        r#dyn: 0,
        rvc: (*env).rvc,
        relax: 0,
        build: 0,
        seen: 0,
        cached: [0; 8],
        victim: 0,
        pinned: 0,
        dirty: 0,
        ld_to: 0,
        ld_in: 0,
        ld_host: 0,
        bpc: 0,
        hp_mask: 0,
        t1: 0,
        end: (out as *mut u8).offset(room as isize),
        gte: 0,
        gte_lat: 0,
        gte_pc: 0,
        md: 0,
        md_lat: 0,
        md_pc: 0,
        bz: 0,
        bz_lat: 0,
        bz_slow: 0,
        bz_n: 0,
        bz_pc: 0,
    };
    let mut n: usize = 0;
    let mut lo: i32 = (((*env).hw as u32) << 20i32) as i32 >> 20i32;
    let mut b: *mut u8 = core::ptr::null_mut();
    let mut add: [*mut u8; 4] = [core::ptr::null_mut(); 4];
    let mut zero: *mut u8 = core::ptr::null_mut();
    let mut cap: *mut u8 = core::ptr::null_mut();
    let mut store: *mut u8 = core::ptr::null_mut();
    let mut nb: *mut u8 = core::ptr::null_mut();
    let mut nb2: *mut u8 = core::ptr::null_mut();
    let mut cb: *mut u8 = core::ptr::null_mut();
    let mut set: *mut u8 = core::ptr::null_mut();
    let mut io: [*mut u8; 5] = [
        core::ptr::null_mut(),
        core::ptr::null_mut(),
        core::ptr::null_mut(),
        core::ptr::null_mut(),
        core::ptr::null_mut(),
    ];
    sp_push = 0i32;
    tick_live = (*env).tick_live;
    if room < 2048usize {
        return 0usize;
    }
    patch_failed = 0i32;
    emit_over = 0u8;
    g.c_call = g.p;
    (*env).c_call = addr.wrapping_add(g.p.offset_from(out as *mut u8) as u32) as usize;
    li(&raw mut g, Register::RA.0 as i32, (*env).slots as u32);
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            2u32,
            Register::RA.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            -16i32,
            Register::RA.0 as i32,
            0u32,
            Register::RA.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(0i32, Register::SP.0 as i32, Register::RA.0 as i32, 2u32),
    );
    emit(
        &raw mut g,
        s_type(4i32, Register::T6.0 as i32, Register::RA.0 as i32, 2u32),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::SP.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::T5.0 as i32,
            0u32,
            Register::RA.0 as i32,
            0x67u32,
        ),
    );
    emit(
        &raw mut g,
        (0x1f800000i32 >> 10i32) as u32 & 0xfffff000u32
            | ((Register::P1.0 as i32) << 7i32) as u32
            | 0x37u32,
    );
    emit(
        &raw mut g,
        i_type(
            4i32,
            Register::SP.0 as i32,
            2u32,
            Register::T6.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::SP.0 as i32,
            2u32,
            Register::SP.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::T6.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    (*env).c_call0 = addr.wrapping_add(g.p.offset_from(out as *mut u8) as u32) as usize;
    emit(
        &raw mut g,
        i_type(
            0i32 + sp_push,
            Register::SP.0 as i32,
            2u32,
            Register::SP.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(60i32, Register::T6.0 as i32, Register::SP.0 as i32, 2u32),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::T5.0 as i32,
            0u32,
            Register::RA.0 as i32,
            0x67u32,
        ),
    );
    emit(
        &raw mut g,
        (0x1f800000i32 >> 10i32) as u32 & 0xfffff000u32
            | ((Register::P1.0 as i32) << 7i32) as u32
            | 0x37u32,
    );
    emit(
        &raw mut g,
        i_type(
            60i32,
            Register::SP.0 as i32,
            2u32,
            Register::T6.0 as i32,
            0x3u32,
        ),
    );
    let mut lo_0: i32 = (((*env).slots as u32) << 20i32) as i32 >> 20i32;
    emit(
        &raw mut g,
        ((*env).slots as u32).wrapping_sub(lo_0 as u32) & 0xfffff000u32
            | ((Register::T5.0 as i32) << 7i32) as u32
            | 0x37u32,
    );
    emit(
        &raw mut g,
        i_type(
            lo_0,
            Register::T5.0 as i32,
            0u32,
            Register::SP.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::T6.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    let mut k: i32 = 0i32;
    while k < 8i32 {
        let mut store_0: i32 = (k >= 5i32) as i32;
        let mut size: i32 = if store_0 != 0 {
            (1i32) << k - 5i32
        } else if k < 2i32 {
            1i32
        } else if k < 4i32 {
            2i32
        } else {
            4i32
        };
        let mut hit: [*mut u8; 3] = [core::ptr::null_mut(); 3];
        let mut miss: [*mut u8; 3] = [core::ptr::null_mut(); 3];
        if store_0 != 0 {
            (*env).spad_store[(k - 5i32) as usize] =
                addr.wrapping_add(g.p.offset_from(out as *mut u8) as u32) as usize;
        } else {
            (*env).spad_load[k as usize] =
                addr.wrapping_add(g.p.offset_from(out as *mut u8) as u32) as usize;
        }
        emit(
            &raw mut g,
            i_type(
                10i32,
                Register::A1.0 as i32,
                5u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
        hit[0usize] = g.p;
        emit(
            &raw mut g,
            b_type(0i32, Register::P1.0 as i32, Register::T0.0 as i32, 0u32),
        );
        let mut i: u32 = 1u32;
        while i < 3u32 {
            emit(
                &raw mut g,
                pages[i as usize] >> 10i32 & 0xfffff000u32
                    | ((Register::T1.0 as i32) << 7i32) as u32
                    | 0x37u32,
            );
            hit[i as usize] = g.p;
            emit(
                &raw mut g,
                b_type(0i32, Register::T1.0 as i32, Register::T0.0 as i32, 0u32),
            );
            i = i.wrapping_add(1);
        }
        if store_0 != 0 {
            let mut plo: i32 = (((*env).page_code as u32) << 20i32) as i32 >> 20i32;
            emit(
                &raw mut g,
                i_type(
                    19i32,
                    Register::A1.0 as i32,
                    5u32,
                    Register::T0.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                &raw mut g,
                i_type(
                    offset_of!(PsxRegisters, ptrs.mem_wlut) as i32 + 64i32 + sp_push,
                    Register::S0.0 as i32,
                    2u32,
                    Register::T1.0 as i32,
                    0x3u32,
                ),
            );
            emit(
                &raw mut g,
                r_type(
                    0x10u32,
                    Register::T1.0 as i32,
                    Register::T0.0 as i32,
                    4u32,
                    Register::T0.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                &raw mut g,
                i_type(
                    0i32,
                    Register::T0.0 as i32,
                    2u32,
                    Register::T0.0 as i32,
                    0x3u32,
                ),
            );
            emit(
                &raw mut g,
                i_type(
                    1i32,
                    Register::T0.0 as i32,
                    0u32,
                    Register::T1.0 as i32,
                    0x13u32,
                ),
            );
            miss[0usize] = g.p;
            emit(
                &raw mut g,
                b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 0u32),
            );
            miss[1usize] = core::ptr::null_mut();
            if size > 1i32 {
                emit(
                    &raw mut g,
                    i_type(
                        size - 1i32,
                        Register::A1.0 as i32,
                        7u32,
                        Register::T1.0 as i32,
                        0x13u32,
                    ),
                );
                miss[1usize] = g.p;
                emit(
                    &raw mut g,
                    b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 1u32),
                );
            }
            emit(
                &raw mut g,
                i_type(
                    12i32,
                    Register::A1.0 as i32,
                    5u32,
                    Register::T1.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                &raw mut g,
                i_type(
                    511i32,
                    Register::T1.0 as i32,
                    7u32,
                    Register::T1.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                &raw mut g,
                ((*env).page_code as u32).wrapping_sub(plo as u32) & 0xfffff000u32
                    | ((Register::A0.0 as i32) << 7i32) as u32
                    | 0x37u32,
            );
            emit(
                &raw mut g,
                r_type(
                    0u32,
                    Register::A0.0 as i32,
                    Register::T1.0 as i32,
                    0u32,
                    Register::T1.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                &raw mut g,
                i_type(
                    plo,
                    Register::T1.0 as i32,
                    4u32,
                    Register::T1.0 as i32,
                    0x3u32,
                ),
            );
            miss[2usize] = g.p;
            emit(
                &raw mut g,
                b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 1u32),
            );
            emit(
                &raw mut g,
                r_type(
                    0u32,
                    Register::A1.0 as i32,
                    Register::T0.0 as i32,
                    0u32,
                    Register::T0.0 as i32,
                    0x33u32,
                ),
            );
            store_at(
                &raw mut g,
                k - 5i32,
                Register::A2.0 as i32,
                Register::T0.0 as i32,
                0i32,
            );
            emit(
                &raw mut g,
                i_type(
                    0i32,
                    Register::X0.0 as i32,
                    0u32,
                    Register::A0.0 as i32,
                    0x13u32,
                ),
            );
            emit(
                &raw mut g,
                i_type(
                    0i32,
                    Register::RA.0 as i32,
                    0u32,
                    Register::X0.0 as i32,
                    0x67u32,
                ),
            );
            if (*env).code_bits != 0 {
                let mut cm: [*mut u8; 3] = [core::ptr::null_mut(); 3];
                let mut slo: i32 = (((*env).dirty as u32) << 20i32) as i32 >> 20i32;
                let mut clo: i32 = (((*env).code_bits as u32) << 20i32) as i32 >> 20i32;
                patch(miss[2usize], g.p);
                miss[2usize] = core::ptr::null_mut();
                emit(
                    &raw mut g,
                    i_type(
                        -1i32,
                        Register::T1.0 as i32,
                        0u32,
                        Register::T1.0 as i32,
                        0x13u32,
                    ),
                );
                cm[0usize] = g.p;
                emit(
                    &raw mut g,
                    b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 1u32),
                );
                emit(
                    &raw mut g,
                    i_type(
                        812usize as i32 + 64i32 + sp_push,
                        Register::S0.0 as i32,
                        4u32,
                        Register::A0.0 as i32,
                        0x3u32,
                    ),
                );
                emit(
                    &raw mut g,
                    ((*env).dirty as u32).wrapping_sub(slo as u32) & 0xfffff000u32
                        | ((Register::T1.0 as i32) << 7i32) as u32
                        | 0x37u32,
                );
                emit(
                    &raw mut g,
                    i_type(
                        slo,
                        Register::T1.0 as i32,
                        4u32,
                        Register::T1.0 as i32,
                        0x3u32,
                    ),
                );
                emit(
                    &raw mut g,
                    r_type(
                        0u32,
                        Register::T1.0 as i32,
                        Register::A0.0 as i32,
                        6u32,
                        Register::A0.0 as i32,
                        0x33u32,
                    ),
                );
                cm[1usize] = g.p;
                emit(
                    &raw mut g,
                    b_type(0i32, Register::X0.0 as i32, Register::A0.0 as i32, 1u32),
                );
                emit(
                    &raw mut g,
                    i_type(
                        11i32,
                        Register::A1.0 as i32,
                        1u32,
                        Register::T1.0 as i32,
                        0x13u32,
                    ),
                );
                emit(
                    &raw mut g,
                    i_type(
                        18i32,
                        Register::T1.0 as i32,
                        5u32,
                        Register::T1.0 as i32,
                        0x13u32,
                    ),
                );
                emit(
                    &raw mut g,
                    ((*env).code_bits as u32).wrapping_sub(clo as u32) & 0xfffff000u32
                        | ((Register::A0.0 as i32) << 7i32) as u32
                        | 0x37u32,
                );
                emit(
                    &raw mut g,
                    r_type(
                        0x10u32,
                        Register::A0.0 as i32,
                        Register::T1.0 as i32,
                        4u32,
                        Register::T1.0 as i32,
                        0x33u32,
                    ),
                );
                emit(
                    &raw mut g,
                    i_type(
                        clo,
                        Register::T1.0 as i32,
                        2u32,
                        Register::T1.0 as i32,
                        0x3u32,
                    ),
                );
                emit(
                    &raw mut g,
                    i_type(
                        2i32,
                        Register::A1.0 as i32,
                        5u32,
                        Register::A0.0 as i32,
                        0x13u32,
                    ),
                );
                emit(
                    &raw mut g,
                    r_type(
                        0u32,
                        Register::A0.0 as i32,
                        Register::T1.0 as i32,
                        5u32,
                        Register::T1.0 as i32,
                        0x33u32,
                    ),
                );
                emit(
                    &raw mut g,
                    i_type(
                        1i32,
                        Register::T1.0 as i32,
                        7u32,
                        Register::T1.0 as i32,
                        0x13u32,
                    ),
                );
                cm[2usize] = g.p;
                emit(
                    &raw mut g,
                    b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 1u32),
                );
                emit(
                    &raw mut g,
                    r_type(
                        0u32,
                        Register::A1.0 as i32,
                        Register::T0.0 as i32,
                        0u32,
                        Register::T0.0 as i32,
                        0x33u32,
                    ),
                );
                store_at(
                    &raw mut g,
                    k - 5i32,
                    Register::A2.0 as i32,
                    Register::T0.0 as i32,
                    0i32,
                );
                emit(
                    &raw mut g,
                    i_type(
                        0i32,
                        Register::X0.0 as i32,
                        0u32,
                        Register::A0.0 as i32,
                        0x13u32,
                    ),
                );
                emit(
                    &raw mut g,
                    i_type(
                        0i32,
                        Register::RA.0 as i32,
                        0u32,
                        Register::X0.0 as i32,
                        0x67u32,
                    ),
                );
                let mut i_0: u32 = 0u32;
                while i_0 < 3u32 {
                    patch(cm[i_0 as usize], g.p);
                    i_0 = i_0.wrapping_add(1);
                }
            }
            let mut i_1: u32 = 0u32;
            while i_1 < 3u32 {
                if !miss[i_1 as usize].is_null() {
                    patch(miss[i_1 as usize], g.p);
                }
                i_1 = i_1.wrapping_add(1);
            }
        }
        if store_0 != 0 || k == 0i32 || k == 2i32 {
            emit(
                &raw mut g,
                i_type(
                    4i32,
                    Register::RA.0 as i32,
                    0u32,
                    Register::X0.0 as i32,
                    0x67u32,
                ),
            );
        } else if (*env).io_read[k as usize] != 0 {
            let mut ilo: i32 = (((*env).io_read[k as usize] as u32) << 20i32) as i32 >> 20i32;
            emit32(
                &raw mut g,
                ((*env).io_read[k as usize] as u32).wrapping_sub(ilo as u32) & 0xfffff000u32
                    | ((Register::T1.0 as i32) << 7i32) as u32
                    | 0x37u32,
            );
            emit32(
                &raw mut g,
                i_type(
                    ilo,
                    Register::T1.0 as i32,
                    0u32,
                    Register::X0.0 as i32,
                    0x67u32,
                ),
            );
        } else {
            io[k as usize] = g.p;
            emit32(
                &raw mut g,
                i_type(
                    0i32,
                    Register::X0.0 as i32,
                    0u32,
                    Register::X0.0 as i32,
                    0x13u32,
                ),
            );
            emit32(
                &raw mut g,
                i_type(
                    0i32,
                    Register::X0.0 as i32,
                    0u32,
                    Register::X0.0 as i32,
                    0x13u32,
                ),
            );
        }
        let mut i_2: u32 = 0u32;
        while i_2 < 3u32 {
            patch(hit[i_2 as usize], g.p);
            i_2 = i_2.wrapping_add(1);
        }
        emit(
            &raw mut g,
            i_type(
                0x400i32 - size,
                Register::A1.0 as i32,
                7u32,
                Register::T0.0 as i32,
                0x13u32,
            ),
        );
        emit(
            &raw mut g,
            ((*env).hw as u32).wrapping_sub(lo as u32) & 0xfffff000u32
                | ((Register::T1.0 as i32) << 7i32) as u32
                | 0x37u32,
        );
        emit(
            &raw mut g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::T0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        if store_0 == 0 {
            emit(&raw mut g, load_insn(k, lo));
        } else {
            emit(
                &raw mut g,
                if size == 1i32 {
                    s_type(lo, Register::A2.0 as i32, Register::T0.0 as i32, 0u32)
                } else if size == 2i32 {
                    s_type(lo, Register::A2.0 as i32, Register::T0.0 as i32, 1u32)
                } else {
                    s_type(lo, Register::A2.0 as i32, Register::T0.0 as i32, 2u32)
                },
            );
            emit(
                &raw mut g,
                i_type(
                    0i32,
                    Register::X0.0 as i32,
                    0u32,
                    Register::A0.0 as i32,
                    0x13u32,
                ),
            );
        }
        emit(
            &raw mut g,
            i_type(
                0i32,
                Register::RA.0 as i32,
                0u32,
                Register::X0.0 as i32,
                0x67u32,
            ),
        );
        k += 1;
    }
    let mut wide: i32 = 0i32;
    while wide < 2i32 {
        let mut cmd: i32 = 0i32;
        while cmd < 2i32 {
            *if cmd != 0 {
                (&raw mut (*env).stall_cmd_at as *mut usize).offset(wide as isize)
            } else {
                (&raw mut (*env).stall_at as *mut usize).offset(wide as isize)
            } = addr.wrapping_add(g.p.offset_from(out as *mut u8) as u32) as usize;
            emit(
                &raw mut g,
                r_type(
                    0u32,
                    Register::T0.0 as i32,
                    Register::S3.0 as i32,
                    0u32,
                    Register::T1.0 as i32,
                    0x33u32,
                ),
            );
            if wide != 0 {
                cycle_at(&raw mut g);
            } else {
                cycle_at_rt(&raw mut g, 1i32);
            }
            emit(
                &raw mut g,
                i_type(
                    792usize as i32 + 64i32 + sp_push,
                    Register::S0.0 as i32,
                    2u32,
                    Register::T1.0 as i32,
                    0x3u32,
                ),
            );
            emit(
                &raw mut g,
                r_type(
                    0x20u32,
                    Register::T0.0 as i32,
                    Register::T1.0 as i32,
                    0u32,
                    Register::T1.0 as i32,
                    0x33u32,
                ),
            );
            emit(
                &raw mut g,
                i_type(
                    45i32,
                    Register::T1.0 as i32,
                    3u32,
                    Register::T2.0 as i32,
                    0x13u32,
                ),
            );
            b = g.p;
            emit(
                &raw mut g,
                b_type(0i32, Register::X0.0 as i32, Register::T2.0 as i32, 0u32),
            );
            if cmd != 0 {
                emit(
                    &raw mut g,
                    r_type(
                        0u32,
                        Register::T1.0 as i32,
                        Register::T0.0 as i32,
                        0u32,
                        Register::T0.0 as i32,
                        0x33u32,
                    ),
                );
                emit(
                    &raw mut g,
                    r_type(
                        0u32,
                        Register::A2.0 as i32,
                        Register::T0.0 as i32,
                        0u32,
                        Register::T0.0 as i32,
                        0x33u32,
                    ),
                );
                emit(
                    &raw mut g,
                    s_type(
                        792usize as i32 + 64i32 + sp_push,
                        Register::T0.0 as i32,
                        Register::S0.0 as i32,
                        2u32,
                    ),
                );
            }
            add[(2i32 * wide + cmd) as usize] = g.p;
            emit(&raw mut g, j_type(0i32, Register::X0.0 as i32));
            patch(b, g.p);
            if cmd != 0 {
                emit(
                    &raw mut g,
                    r_type(
                        0u32,
                        Register::A2.0 as i32,
                        Register::T0.0 as i32,
                        0u32,
                        Register::T0.0 as i32,
                        0x33u32,
                    ),
                );
            }
            emit(
                &raw mut g,
                s_type(
                    792usize as i32 + 64i32 + sp_push,
                    Register::T0.0 as i32,
                    Register::S0.0 as i32,
                    2u32,
                ),
            );
            emit(
                &raw mut g,
                i_type(
                    0i32,
                    Register::RA.0 as i32,
                    0u32,
                    Register::X0.0 as i32,
                    0x67u32,
                ),
            );
            cmd += 1;
        }
        wide += 1;
    }
    (*env).stall_add = addr.wrapping_add(g.p.offset_from(out as *mut u8) as u32) as usize;
    let mut k_0: u32 = 0u32;
    while k_0 < 4u32 {
        patch(add[k_0 as usize], g.p);
        k_0 = k_0.wrapping_add(1);
    }
    if tick_live != 0 {
        b = tick_test(&raw mut g, Register::T0.0 as i32);
        emit(
            &raw mut g,
            i_type(
                tick_lo(2usize),
                Register::T2.0 as i32,
                4u32,
                Register::T0.0 as i32,
                0x3u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0u32,
                Register::T0.0 as i32,
                Register::T1.0 as i32,
                1u32,
                Register::T1.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0u32,
                Register::T1.0 as i32,
                Register::S3.0 as i32,
                0u32,
                Register::S3.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                0i32,
                Register::RA.0 as i32,
                0u32,
                Register::X0.0 as i32,
                0x67u32,
            ),
        );
        patch(b, g.p);
    }
    emit(
        &raw mut g,
        i_type(
            528usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::T2.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T1.0 as i32,
            Register::T2.0 as i32,
            0u32,
            Register::T2.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(
            528usize as i32 + 64i32 + sp_push,
            Register::T2.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    b = g.p;
    emit(
        &raw mut g,
        b_type(0i32, Register::X0.0 as i32, Register::S4.0 as i32, 0u32),
    );
    emit(
        &raw mut g,
        i_type(
            784usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0x20u32,
            Register::T2.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    zero = g.p;
    emit(
        &raw mut g,
        b_type(0i32, Register::T0.0 as i32, Register::X0.0 as i32, 5u32),
    );
    li(
        &raw mut g,
        Register::T1.0 as i32,
        RV32REC_BUDGET_CYCLES as u32,
    );
    cap = g.p;
    emit(
        &raw mut g,
        b_type(0i32, Register::T0.0 as i32, Register::T1.0 as i32, 4u32),
    );
    emit(
        &raw mut g,
        i_type(
            16i32,
            Register::T0.0 as i32,
            1u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            800i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0x20u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            804usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            -1i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0x1u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            5u32,
            Register::S4.0 as i32,
            0x33u32,
        ),
    );
    store = g.p;
    emit(&raw mut g, j_type(0i32, Register::X0.0 as i32));
    patch(zero, g.p);
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::X0.0 as i32,
            0u32,
            Register::S4.0 as i32,
            0x13u32,
        ),
    );
    patch(store, g.p);
    li(&raw mut g, Register::T0.0 as i32, (*env).budget as u32);
    emit(
        &raw mut g,
        s_type(0i32, Register::S4.0 as i32, Register::T0.0 as i32, 2u32),
    );
    patch(cap, g.p);
    if (*env).cb != 0 {
        emit(
            &raw mut g,
            i_type(
                0i32,
                Register::RA.0 as i32,
                0u32,
                Register::X0.0 as i32,
                0x67u32,
            ),
        );
        patch(b, g.p);
        li(
            &raw mut g,
            Register::T0.0 as i32,
            ((*env).cb as u32).wrapping_add(0u32),
        );
        emit(
            &raw mut g,
            s_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 2u32),
        );
    } else {
        patch(b, g.p);
    }
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    (*env).rtps = 0usize;
    memset(
        &raw mut (*env).mvmva as *mut usize as *mut c_void,
        0i32,
        core::mem::size_of::<[usize; 16]>(),
    );
    memset(
        &raw mut (*env).rtpt as *mut usize as *mut c_void,
        0i32,
        core::mem::size_of::<[usize; 2]>(),
    );
    if (*env).gte_rtps as i32 != 0 && (*env).gte_handler.is_some() && (*env).gte_divtab != 0 {
        (*env).rtps = addr.wrapping_add(g.p.offset_from(out as *mut u8) as u32) as usize;
        emit_rtps(&raw mut g, env);
        emit_mvmva(&raw mut g, env, addr, out as *mut u8);
        emit_rtpt(&raw mut g, env, addr, out as *mut u8, 0i32);
        emit_rtpt(&raw mut g, env, addr, out as *mut u8, 1i32);
    }
    (*env).nclip = 0usize;
    if (*env).gte_handler.is_some() {
        static saved: [u8; 9] = [
            Register::RA.0 as i32 as u8,
            Register::T3.0 as i32 as u8,
            Register::T4.0 as i32 as u8,
            Register::T5.0 as i32 as u8,
            Register::T6.0 as i32 as u8,
            Register::A4.0 as i32 as u8,
            Register::A5.0 as i32 as u8,
            Register::A6.0 as i32 as u8,
            Register::A7.0 as i32 as u8,
        ];
        (*env).nclip = addr.wrapping_add(g.p.offset_from(out as *mut u8) as u32) as usize;
        emit(
            &raw mut g,
            i_type(
                312usize as i32 + 64i32 + sp_push,
                Register::S0.0 as i32,
                1u32,
                Register::T0.0 as i32,
                0x3u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                312usize as i32 + 64i32 + sp_push + 2i32,
                Register::S0.0 as i32,
                1u32,
                Register::T1.0 as i32,
                0x3u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                316usize as i32 + 64i32 + sp_push,
                Register::S0.0 as i32,
                1u32,
                Register::T2.0 as i32,
                0x3u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                316usize as i32 + 64i32 + sp_push + 2i32,
                Register::S0.0 as i32,
                1u32,
                Register::A0.0 as i32,
                0x3u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                320i32 + 64i32 + sp_push,
                Register::S0.0 as i32,
                1u32,
                Register::A1.0 as i32,
                0x3u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                320i32 + 64i32 + sp_push + 2i32,
                Register::S0.0 as i32,
                1u32,
                Register::A2.0 as i32,
                0x3u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0x20u32,
                Register::A2.0 as i32,
                Register::A0.0 as i32,
                0u32,
                Register::A3.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0x1u32,
                Register::A3.0 as i32,
                Register::T0.0 as i32,
                0u32,
                Register::A3.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0x20u32,
                Register::T1.0 as i32,
                Register::A2.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0x1u32,
                Register::T0.0 as i32,
                Register::T2.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0x20u32,
                Register::A0.0 as i32,
                Register::T1.0 as i32,
                0u32,
                Register::T2.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0x1u32,
                Register::T2.0 as i32,
                Register::A1.0 as i32,
                0u32,
                Register::T2.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                0x400i32 | 2i32,
                Register::A3.0 as i32,
                5u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                0x400i32 | 2i32,
                Register::T0.0 as i32,
                5u32,
                Register::A0.0 as i32,
                0x13u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0u32,
                Register::A0.0 as i32,
                Register::T1.0 as i32,
                0u32,
                Register::T1.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                0x400i32 | 2i32,
                Register::T2.0 as i32,
                5u32,
                Register::A0.0 as i32,
                0x13u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0u32,
                Register::A0.0 as i32,
                Register::T1.0 as i32,
                0u32,
                Register::T1.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                3i32,
                Register::T1.0 as i32,
                1u32,
                Register::A0.0 as i32,
                0x13u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                0x400i32 | 3i32,
                Register::A0.0 as i32,
                5u32,
                Register::A0.0 as i32,
                0x13u32,
            ),
        );
        b = g.p;
        emit(
            &raw mut g,
            b_type(0i32, Register::T1.0 as i32, Register::A0.0 as i32, 1u32),
        );
        emit(
            &raw mut g,
            r_type(
                0u32,
                Register::T0.0 as i32,
                Register::A3.0 as i32,
                0u32,
                Register::A3.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0u32,
                Register::T2.0 as i32,
                Register::A3.0 as i32,
                0u32,
                Register::A3.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            s_type(
                360i32 + 64i32 + sp_push,
                Register::A3.0 as i32,
                Register::S0.0 as i32,
                2u32,
            ),
        );
        emit(
            &raw mut g,
            s_type(
                516usize as i32 + 64i32 + sp_push,
                Register::X0.0 as i32,
                Register::S0.0 as i32,
                2u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                0i32,
                Register::RA.0 as i32,
                0u32,
                Register::X0.0 as i32,
                0x67u32,
            ),
        );
        patch(b, g.p);
        sp_move(&raw mut g, -48i32);
        let mut k_1: u32 = 0u32;
        while (k_1 as usize) < core::mem::size_of::<[u8; 9]>() {
            emit(
                &raw mut g,
                s_type(
                    (4u32).wrapping_mul(k_1) as i32,
                    saved[k_1 as usize] as i32,
                    Register::SP.0 as i32,
                    2u32,
                ),
            );
            k_1 = k_1.wrapping_add(1);
        }
        emit(
            &raw mut g,
            i_type(
                0x6i32,
                Register::X0.0 as i32,
                0u32,
                Register::A1.0 as i32,
                0x13u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                264usize as i32 + 64i32 + sp_push,
                Register::S0.0 as i32,
                0u32,
                Register::A0.0 as i32,
                0x13u32,
            ),
        );
        li(
            &raw mut g,
            Register::T0.0 as i32,
            (*env).gte_handler.unwrap_or(no_handler)(0x6u32),
        );
        c_call(&raw mut g, Register::T0.0 as i32);
        let mut k_2: u32 = 0u32;
        while (k_2 as usize) < core::mem::size_of::<[u8; 9]>() {
            emit(
                &raw mut g,
                i_type(
                    (4u32).wrapping_mul(k_2) as i32,
                    Register::SP.0 as i32,
                    2u32,
                    saved[k_2 as usize] as i32,
                    0x3u32,
                ),
            );
            k_2 = k_2.wrapping_add(1);
        }
        sp_move(&raw mut g, 48i32);
        emit(
            &raw mut g,
            i_type(
                0i32,
                Register::RA.0 as i32,
                0u32,
                Register::X0.0 as i32,
                0x67u32,
            ),
        );
    }
    emit32(
        &raw mut g,
        i_type(
            20i32 + sp_push,
            Register::SP.0 as i32,
            2u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    set = g.p;
    emit32(
        &raw mut g,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 1u32),
    );
    (*env).busy_set = addr.wrapping_add(g.p.offset_from(out as *mut u8) as u32) as usize;
    if tick_live != 0 {
        emit(
            &raw mut g,
            i_type(
                16i32,
                Register::T1.0 as i32,
                5u32,
                Register::T2.0 as i32,
                0x13u32,
            ),
        );
        emit(
            &raw mut g,
            s_type(
                792usize as i32 + 64i32 + sp_push,
                Register::T2.0 as i32,
                Register::S0.0 as i32,
                2u32,
            ),
        );
        emit(
            &raw mut g,
            r_type(
                0x4u32,
                0i32,
                Register::T1.0 as i32,
                4u32,
                Register::T1.0 as i32,
                0x33u32,
            ),
        );
    } else {
        emit(
            &raw mut g,
            i_type(
                8i32,
                Register::T1.0 as i32,
                5u32,
                Register::T2.0 as i32,
                0x13u32,
            ),
        );
        emit(
            &raw mut g,
            s_type(
                792usize as i32 + 64i32 + sp_push,
                Register::T2.0 as i32,
                Register::S0.0 as i32,
                2u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                255i32,
                Register::T1.0 as i32,
                7u32,
                Register::T1.0 as i32,
                0x13u32,
            ),
        );
    }
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T1.0 as i32,
            Register::S3.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x33u32,
        ),
    );
    cycle_at_rt(&raw mut g, 0i32);
    emit(
        &raw mut g,
        i_type(
            792usize as i32 + 64i32 + sp_push,
            Register::S0.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T1.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(
            792usize as i32 + 64i32 + sp_push,
            Register::T0.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            1i32,
            Register::X0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(
            20i32 + sp_push,
            Register::T0.0 as i32,
            Register::SP.0 as i32,
            2u32,
        ),
    );
    patch(set, g.p);
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    (*env).img_find = 0usize;
    if (*env).img != 0 {
        let mut ok: *mut u8 = core::ptr::null_mut();
        let mut no: [*mut u8; 3] = [core::ptr::null_mut(); 3];
        (*env).img_find = addr.wrapping_add(g.p.offset_from(out as *mut u8) as u32) as usize;
        emit(
            &raw mut g,
            i_type(
                29i32,
                Register::T0.0 as i32,
                5u32,
                Register::T2.0 as i32,
                0x13u32,
            ),
        );
        ok = g.p;
        emit(
            &raw mut g,
            b_type(0i32, Register::X0.0 as i32, Register::T2.0 as i32, 0u32),
        );
        emit(
            &raw mut g,
            i_type(
                -4i32,
                Register::T2.0 as i32,
                0u32,
                Register::T2.0 as i32,
                0x13u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                2i32,
                Register::T2.0 as i32,
                3u32,
                Register::T2.0 as i32,
                0x13u32,
            ),
        );
        no[0usize] = g.p;
        emit(
            &raw mut g,
            b_type(0i32, Register::X0.0 as i32, Register::T2.0 as i32, 0u32),
        );
        patch(ok, g.p);
        emit(
            &raw mut g,
            i_type(
                3i32,
                Register::T0.0 as i32,
                1u32,
                Register::T2.0 as i32,
                0x13u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                26i32,
                Register::T2.0 as i32,
                5u32,
                Register::T2.0 as i32,
                0x13u32,
            ),
        );
        no[1usize] = g.p;
        emit(
            &raw mut g,
            b_type(0i32, Register::X0.0 as i32, Register::T2.0 as i32, 1u32),
        );
        emit(
            &raw mut g,
            i_type(
                11i32,
                Register::T0.0 as i32,
                1u32,
                Register::T2.0 as i32,
                0x13u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                11i32,
                Register::T2.0 as i32,
                5u32,
                Register::T2.0 as i32,
                0x13u32,
            ),
        );
        no[2usize] = g.p;
        emit(
            &raw mut g,
            b_type(0i32, Register::T2.0 as i32, Register::T1.0 as i32, 6u32),
        );
        emit(
            &raw mut g,
            r_type(
                0x20u32,
                Register::T2.0 as i32,
                Register::T0.0 as i32,
                0u32,
                Register::T2.0 as i32,
                0x33u32,
            ),
        );
        li(&raw mut g, Register::T1.0 as i32, (*env).ram as u32);
        emit(
            &raw mut g,
            r_type(
                0x20u32,
                Register::T2.0 as i32,
                Register::T1.0 as i32,
                0u32,
                Register::T2.0 as i32,
                0x33u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                4i32,
                Register::RA.0 as i32,
                0u32,
                Register::X0.0 as i32,
                0x67u32,
            ),
        );
        let mut k_3: u32 = 0u32;
        while k_3 < 3u32 {
            patch(no[k_3 as usize], g.p);
            k_3 = k_3.wrapping_add(1);
        }
        emit(
            &raw mut g,
            i_type(
                0i32,
                Register::RA.0 as i32,
                0u32,
                Register::X0.0 as i32,
                0x67u32,
            ),
        );
    }
    if (*env).t1_fail != 0 {
        (*env).guard_fail = addr.wrapping_add(g.p.offset_from(out as *mut u8) as u32) as usize;
        li(&raw mut g, Register::T2.0 as i32, (*env).t1_fail as u32);
        emit(
            &raw mut g,
            s_type(0i32, Register::T1.0 as i32, Register::T2.0 as i32, 2u32),
        );
        emit(
            &raw mut g,
            s_type(4i32, Register::T0.0 as i32, Register::T2.0 as i32, 2u32),
        );
        emit(
            &raw mut g,
            s_type(
                520i32 + 64i32 + sp_push,
                Register::T0.0 as i32,
                Register::S0.0 as i32,
                2u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                (rv32rec_reason::RV32REC_X_GUARD.0 as i32) << 1i32,
                Register::X0.0 as i32,
                0u32,
                Register::A0.0 as i32,
                0x13u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                0i32,
                Register::S1.0 as i32,
                0u32,
                Register::X0.0 as i32,
                0x67u32,
            ),
        );
    } else {
        (*env).guard_fail = 0usize;
    }
    (*env).slow_build = addr.wrapping_add(g.p.offset_from(out as *mut u8) as u32) as u32;
    sp_move(&raw mut g, -BUILD_FRAME_SIZE);
    let mut k_4: u32 = 0u32;
    while (k_4 as usize) < core::mem::size_of::<[u8; 15]>() {
        emit(
            &raw mut g,
            s_type(
                (4u32).wrapping_mul(k_4) as i32,
                build_saved[k_4 as usize] as i32,
                Register::SP.0 as i32,
                2u32,
            ),
        );
        k_4 = k_4.wrapping_add(1);
    }
    emit(
        &raw mut g,
        s_type(
            64i32 - 4i32,
            Register::T0.0 as i32,
            Register::SP.0 as i32,
            2u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::T0.0 as i32,
            0u32,
            Register::A0.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::SP.0 as i32,
            0u32,
            Register::A1.0 as i32,
            0x13u32,
        ),
    );
    li(
        &raw mut g,
        Register::T0.0 as i32,
        (*env).slow_build_fn as u32,
    );
    c_call(&raw mut g, Register::T0.0 as i32);
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::A0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x13u32,
        ),
    );
    b = g.p;
    emit(
        &raw mut g,
        b_type(0i32, Register::X0.0 as i32, Register::T0.0 as i32, 0u32),
    );
    let mut k_5: u32 = 0u32;
    while (k_5 as usize) < core::mem::size_of::<[u8; 15]>() {
        emit(
            &raw mut g,
            i_type(
                (4u32).wrapping_mul(k_5) as i32,
                Register::SP.0 as i32,
                2u32,
                build_saved[k_5 as usize] as i32,
                0x3u32,
            ),
        );
        k_5 = k_5.wrapping_add(1);
    }
    sp_move(&raw mut g, BUILD_FRAME_SIZE);
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::T0.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    sp_push += BUILD_FRAME_SIZE;
    patch(b, g.p);
    emit(
        &raw mut g,
        i_type(
            64i32 - 4i32,
            Register::SP.0 as i32,
            2u32,
            Register::A4.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            8i32 - 4i32 + 3i32,
            Register::A4.0 as i32,
            4u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            (1i32) << 6i32,
            Register::T1.0 as i32,
            7u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    nb = g.p;
    emit(
        &raw mut g,
        b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 0u32),
    );
    emit(
        &raw mut g,
        i_type(
            8i32 - 4i32 + 5i32 + 1i32,
            Register::A4.0 as i32,
            4u32,
            Register::A3.0 as i32,
            0x3u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            7i32,
            Register::A3.0 as i32,
            5u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    cb = g.p;
    emit(
        &raw mut g,
        b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 0u32),
    );
    emit(
        &raw mut g,
        i_type(
            20i32 + sp_push,
            Register::SP.0 as i32,
            2u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    nb2 = g.p;
    emit(
        &raw mut g,
        b_type(0i32, Register::X0.0 as i32, Register::T1.0 as i32, 1u32),
    );
    patch(cb, g.p);
    emit(
        &raw mut g,
        i_type(
            127i32,
            Register::A3.0 as i32,
            7u32,
            Register::A3.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            8i32 - 4i32 + 5i32,
            Register::A4.0 as i32,
            4u32,
            Register::T1.0 as i32,
            0x3u32,
        ),
    );
    if tick_live != 0 {
        tick_st(&raw mut g, Register::T2.0 as i32);
        emit(
            &raw mut g,
            r_type(
                0x1u32,
                Register::T2.0 as i32,
                Register::T1.0 as i32,
                0u32,
                Register::T1.0 as i32,
                0x33u32,
            ),
        );
    }
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T1.0 as i32,
            Register::S3.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x33u32,
        ),
    );
    cycle_at_rt(&raw mut g, 0i32);
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::A3.0 as i32,
            Register::T0.0 as i32,
            0u32,
            Register::T0.0 as i32,
            0x33u32,
        ),
    );
    emit(
        &raw mut g,
        s_type(
            792usize as i32 + 64i32 + sp_push,
            Register::T0.0 as i32,
            Register::S0.0 as i32,
            2u32,
        ),
    );
    patch(nb, g.p);
    patch(nb2, g.p);
    emit(
        &raw mut g,
        i_type(
            8i32,
            Register::A4.0 as i32,
            4u32,
            Register::T0.0 as i32,
            0x3u32,
        ),
    );
    if tick_live != 0 {
        tick_st(&raw mut g, Register::T2.0 as i32);
        emit(
            &raw mut g,
            r_type(
                0x1u32,
                Register::T2.0 as i32,
                Register::T0.0 as i32,
                0u32,
                Register::T0.0 as i32,
                0x33u32,
            ),
        );
    }
    let mut k_6: u32 = 0u32;
    while (k_6 as usize) < core::mem::size_of::<[u8; 15]>() {
        emit(
            &raw mut g,
            i_type(
                (4u32).wrapping_mul(k_6) as i32,
                Register::SP.0 as i32,
                2u32,
                build_saved[k_6 as usize] as i32,
                0x3u32,
            ),
        );
        k_6 = k_6.wrapping_add(1);
    }
    sp_move(&raw mut g, BUILD_FRAME_SIZE);
    emit(
        &raw mut g,
        r_type(
            0u32,
            Register::T0.0 as i32,
            Register::S3.0 as i32,
            0u32,
            Register::S3.0 as i32,
            0x33u32,
        ),
    );
    exit_now(
        &raw mut g,
        (rv32rec_reason::RV32REC_X_EXEC.0 as i32) << 1i32,
    );
    let mut k_7: i32 = 0i32;
    while k_7 < 2i32 {
        (*env).exit_tail[k_7 as usize] =
            addr.wrapping_add(g.p.offset_from(out as *mut u8) as u32) as usize;
        emit(
            &raw mut g,
            i_type(
                0i32,
                Register::RA.0 as i32,
                2u32,
                Register::T0.0 as i32,
                0x3u32,
            ),
        );
        emit(
            &raw mut g,
            s_type(
                520i32 + 64i32 + sp_push,
                Register::T0.0 as i32,
                Register::S0.0 as i32,
                2u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                if k_7 != 0 {
                    (rv32rec_reason::RV32REC_X_CUT.0 as i32) << 1i32
                } else {
                    (rv32rec_reason::RV32REC_X_BRANCH.0 as i32) << 1i32 | 1i32
                },
                Register::X0.0 as i32,
                0u32,
                Register::A0.0 as i32,
                0x13u32,
            ),
        );
        emit(
            &raw mut g,
            i_type(
                0i32,
                Register::S1.0 as i32,
                0u32,
                Register::X0.0 as i32,
                0x67u32,
            ),
        );
        k_7 += 1;
    }
    let mut miss_0: [*mut u8; 6] = [core::ptr::null_mut(); 6];
    let mut n_0: u32 = 0;
    (*env).jlook = addr.wrapping_add(g.p.offset_from(out as *mut u8) as u32) as usize;
    n_0 = jlook_body(&raw mut g, env, &raw mut miss_0 as *mut *mut u8, 1i32);
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    while n_0 != 0 {
        n_0 = n_0.wrapping_sub(1);
        patch(miss_0[n_0 as usize], g.p);
    }
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::X0.0 as i32,
            0u32,
            Register::T1.0 as i32,
            0x13u32,
        ),
    );
    emit(
        &raw mut g,
        i_type(
            0i32,
            Register::RA.0 as i32,
            0u32,
            Register::X0.0 as i32,
            0x67u32,
        ),
    );
    let mut k_8: i32 = 0i32;
    while k_8 < 5i32 {
        let mut at: u32 = 0;
        let mut ilo_0: i32 = 0;
        if !io[k_8 as usize].is_null() {
            at = addr.wrapping_add(g.p.offset_from(out as *mut u8) as u32);
            ilo_0 = (at << 20i32) as i32 >> 20i32;
            if io[k_8 as usize].offset(8i32 as isize) <= g.end {
                write32(
                    io[k_8 as usize],
                    at.wrapping_sub(ilo_0 as u32) & 0xfffff000u32
                        | ((Register::T1.0 as i32) << 7i32) as u32
                        | 0x37u32,
                );
                write32(
                    io[k_8 as usize].offset(4i32 as isize),
                    i_type(
                        ilo_0,
                        Register::T1.0 as i32,
                        0u32,
                        Register::X0.0 as i32,
                        0x67u32,
                    ),
                );
            }
            shared_io_read(&raw mut g, env, k_8);
            (*env).io_read[k_8 as usize] = at as usize;
        }
        k_8 += 1;
    }
    if (*env).shared_size == 0 {
        memset(
            &raw mut (*env).dpcs as *mut usize as *mut c_void,
            0i32,
            core::mem::size_of::<[usize; 2]>(),
        );
        if (*env).rtps != 0 {
            emit_dpcs(&raw mut g, env, addr, out as *mut u8, 0i32);
        }
        memset(
            &raw mut (*env).dcpl as *mut usize as *mut c_void,
            0i32,
            core::mem::size_of::<[usize; 2]>(),
        );
        if (*env).rtps != 0 {
            emit_dcpl(&raw mut g, env, addr, out as *mut u8, 0i32);
            emit_dcpl(&raw mut g, env, addr, out as *mut u8, 1i32);
        }
        memset(
            &raw mut (*env).gpf as *mut usize as *mut c_void,
            0i32,
            core::mem::size_of::<[usize; 2]>(),
        );
        if (*env).gte_handler.is_some() {
            emit_gpf(&raw mut g, env, addr, out as *mut u8, 0i32);
            emit_gpf(&raw mut g, env, addr, out as *mut u8, 1i32);
        }
    }
    n = (if patch_failed != 0 || emit_over as i32 != 0 {
        0isize
    } else {
        g.p.offset_from(out as *mut u8)
    }) as usize;
    emit_over = 0u8;
    n
}
