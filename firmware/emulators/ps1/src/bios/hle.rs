// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2019 Ryan Schultz, PCSX-df Team, PCSX team, gameblabla,
// dmitrysmagin, senquack

//! HLE boot, interrupt handlers and BIOS dispatch.
#![allow(
    non_snake_case,
    non_upper_case_globals,
    non_camel_case_types,
    unused_assignments,
    unused_mut,
    unsafe_op_in_unsafe_fn,
    overflowing_literals
)]
use super::*;
use crate::counters::{
    psxRcntRcount0, psxRcntRcount1, psxRcntRcount2, psxRcntWcount, psxRcntWmode, psxRcntWtarget,
};
use crate::events::{irq_test, schedule_timeslice};
use crate::hw::{psxHwRead32, psxHwWrite16, psxHwWrite32};
use crate::pad_sio::{PAD1_poll, PAD1_startPoll, PAD2_poll, PAD2_startPoll};
use crate::r3000a::{psxBranchTest, psxCpu};
use crate::regs::psxRegs;
use core::ffi::{c_char, c_void};
unsafe fn psxm(mem: u32) -> *mut c_void {
    bios_ptr(registers(), mem).map_or(core::ptr::null_mut(), |p| p.cast())
}
unsafe fn cdrom_cmd_and_wait(cmd: u8, args: &[u8], resp_cnt: i32) {
    cdrom_sync(0);
    cdrWrite0(0);
    for &arg in args {
        cdrWrite2(arg);
    }
    cdrWrite1(cmd);
    for _ in 0..resp_cnt {
        cdrom_sync(1);
        cdrRead1();
    }
}
unsafe extern "C" {
    fn getchar() -> i32;
    fn snprintf(_: *mut c_char, _: usize, _: *const c_char, ...) -> i32;
    fn printf(_: *const c_char, ...) -> i32;
    fn memcpy(_: *mut c_void, _: *const c_void, _: usize) -> *mut c_void;
    fn memset(_: *mut c_void, _: i32, _: usize) -> *mut c_void;
    fn strcmp(_: *const c_char, _: *const c_char) -> i32;
    fn strncmp(_: *const c_char, _: *const c_char, _: usize) -> i32;
    fn strlen(_: *const c_char) -> usize;
    fn strcpy(_: *mut c_char, _: *const c_char) -> *mut c_char;
    fn strchr(_: *const c_char, _: i32) -> *mut c_char;
    static mut Config: PcsxConfig;

    static mut GPU_readStatus: GPUreadStatus;
    static mut GPU_writeStatus: GPUwriteStatus;
    static mut GPU_writeData: GPUwriteData;
    static mut SPU_writeRegister: SPUwriteRegister;
    static mut SPU_writeDMAMem: SPUwriteDMAMem;
    fn LoadCdromMainExe(exe_save_path: *const c_char) -> i32;
    fn LoadCdromFile(
        filename: *const c_char,
        full: i32,
        head: *mut EXE_HEADER,
        time_bcd_out: *mut u8,
    ) -> i32;
    fn CheckCdrom() -> i32;
    static mut Mcd1Data: *mut c_char;
    static mut Mcd2Data: *mut c_char;
    static mut McdDisable: [u8; 2];
    static mut McdFlag: [u8; 2];
    fn LoadMcd(mcd: i32, str: *mut c_char);
    fn SaveMcd(mcd: *mut c_char, data: *mut c_char, adr: u32, size: i32);
    fn CreateMcd(mcd: *mut c_char);
    fn execI(regs: *mut PsxRegisters);
    fn MTC0(regs: *mut PsxRegisters, reg: i32, val: u32);
    fn cdrRead1() -> u8;
    fn cdrRead3() -> u8;
    fn cdrWrite0(rt: u8);
    fn cdrWrite1(rt: u8);
    fn cdrWrite2(rt: u8);
    fn cdrWrite3(rt: u8);
    fn mz_uncompress(
        dest: *mut u8,
        dest_len: *mut mz_ulong,
        source: *const u8,
        source_len: mz_ulong,
    ) -> i32;
}
#[repr(C)]
// Prefix of PcsxConfig in psxcommon.h, through PsxStdIn.
struct PcsxConfig {
    Gpu: [c_char; 256],
    Spu: [c_char; 256],
    Sio1: [c_char; 256],
    Mcd1: [c_char; 256],
    Mcd2: [c_char; 256],
    Bios: [[c_char; 64]; 3],
    BiosDir: [c_char; 256],
    PluginsDir: [c_char; 256],
    PatchesDir: [c_char; 256],
    Xa: u8,
    Mdec: u8,
    PsxAuto: u8,
    Cdda: u8,
    CHD_Precache: u8,
    HLE: u8,
    SlowBoot: u8,
    Debug: u8,
    PsxStdOut: u8,
    PsxStdIn: u8,
}
type GPUwriteStatus = Option<unsafe extern "C" fn(u32) -> ()>;
type GPUwriteData = Option<unsafe extern "C" fn(u32) -> ()>;
type GPUreadStatus = Option<unsafe extern "C" fn() -> u32>;
type SPUwriteRegister = Option<unsafe extern "C" fn(core::ffi::c_ulong, u16, u32) -> ()>;
type SPUwriteDMAMem = Option<unsafe extern "C" fn(*mut u16, i32, u32) -> ()>;
#[derive(Copy, Clone)]
#[repr(C)]
struct EXE_HEADER {
    id: [u8; 8],
    text: u32,
    data: u32,
    pc0: u32,
    gp0: u32,
    t_addr: u32,
    t_size: u32,
    d_addr: u32,
    d_size: u32,
    b_addr: u32,
    b_size: u32,
    s_addr: u32,
    s_size: u32,
    SavedSP: u32,
    SavedFP: u32,
    SavedGP: u32,
    SavedRA: u32,
    SavedS0: u32,
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct hle_op(pub u32);
impl hle_op {
    const hleop_dummy: Self = Self(0);
    const hleop_a0: Self = Self(1);
    const hleop_b0: Self = Self(2);
    const hleop_c0: Self = Self(3);
    const hleop_execret: Self = Self(5);
    const hleop_exception: Self = Self(6);
    const hleop_exc0_0_1: Self = Self(8);
    const hleop_exc0_0_2: Self = Self(9);
    const hleop_exc0_1_1: Self = Self(10);
    const hleop_exc0_1_2: Self = Self(11);
    const hleop_exc0_2_2: Self = Self(12);
    const hleop_exc1_0_1: Self = Self(13);
    const hleop_exc1_0_2: Self = Self(14);
    const hleop_exc1_1_1: Self = Self(15);
    const hleop_exc1_1_2: Self = Self(16);
    const hleop_exc1_2_1: Self = Self(17);
    const hleop_exc1_2_2: Self = Self(18);
    const hleop_exc1_3_1: Self = Self(19);
    const hleop_exc1_3_2: Self = Self(20);
    const hleop_exc3_0_2: Self = Self(21);
    const hleop_exc_padcard1: Self = Self(22);
    const hleop_exc_padcard2: Self = Self(23);
    const hleop_a0t: Self = Self(24);
    const hleop_b0t: Self = Self(25);
    const hleop_c0t: Self = Self(26);
}
#[derive(Copy, Clone)]
#[repr(C)]
struct ChainEntry {
    addr: u32,
    op: hle_op,
}
#[derive(Copy, Clone)]
#[repr(C)]
struct EvCB {
    class: u32,
    status: u32,
    spec: u32,
    mode: u32,
    fhandler: u32,
    unused: [u32; 2],
}
#[derive(Copy, Clone)]
#[repr(C)]
struct TCB {
    status: u32,
    mode: u32,
    reg: [u32; 32],
    epc: u32,
    hi: u32,
    lo: u32,
    sr: u32,
    cause: u32,
    unused: [u32; 9],
}
type mz_ulong = core::ffi::c_ulong;
type uLongf = core::ffi::c_ulong;
#[derive(Copy, Clone)]
#[repr(C)]
struct FileDesc {
    name: [c_char; 32],
    mode: u32,
    offset: u32,
    size: u32,
    mcfile: u32,
}
#[derive(Copy, Clone)]
#[repr(C)]
struct DIRENTRY {
    name: [c_char; 20],
    attr: i32,
    size: i32,
    next: u32,
    head: i32,
    system: [c_char; 4],
}
#[derive(Copy, Clone)]
#[repr(C)]
struct EXEC {
    _pc0: u32,
    gp0: u32,
    t_addr: u32,
    t_size: u32,
    d_addr: u32,
    d_size: u32,
    b_addr: u32,
    b_size: u32,
    S_addr: u32,
    s_size: u32,
    _sp: u32,
    _fp: u32,
    _gp: u32,
    ret: u32,
    base: u32,
}
#[derive(Copy, Clone)]
#[repr(C)]
struct EventIrq {
    ev: u8,
    irqbit: u8,
}
#[derive(Copy, Clone)]
#[repr(C)]
struct card_hlvl_func(pub u32);
impl card_hlvl_func {
    const card_hlvl_func_info: Self = Self(1);
    const card_hlvl_func_read: Self = Self(2);
    const card_hlvl_func_write: Self = Self(3);
    const card_hlvl_func_load_dir: Self = Self(4);
}
// CPU notification payload, interpreted as a flag.
const PTR_1: *mut c_void = core::ptr::dangling_mut();
#[unsafe(no_mangle)]
pub static mut biosA0n: [*const c_char; 256] = [
    c"open".as_ptr(),
    c"lseek".as_ptr(),
    c"read".as_ptr(),
    c"write".as_ptr(),
    c"close".as_ptr(),
    c"ioctl".as_ptr(),
    c"exit".as_ptr(),
    c"sys_a0_07".as_ptr(),
    c"getc".as_ptr(),
    c"putc".as_ptr(),
    c"todigit".as_ptr(),
    c"atof".as_ptr(),
    c"strtoul".as_ptr(),
    c"strtol".as_ptr(),
    c"abs".as_ptr(),
    c"labs".as_ptr(),
    c"atoi".as_ptr(),
    c"atol".as_ptr(),
    c"atob".as_ptr(),
    c"setjmp".as_ptr(),
    c"longjmp".as_ptr(),
    c"strcat".as_ptr(),
    c"strncat".as_ptr(),
    c"strcmp".as_ptr(),
    c"strncmp".as_ptr(),
    c"strcpy".as_ptr(),
    c"strncpy".as_ptr(),
    c"strlen".as_ptr(),
    c"index".as_ptr(),
    c"rindex".as_ptr(),
    c"strchr".as_ptr(),
    c"strrchr".as_ptr(),
    c"strpbrk".as_ptr(),
    c"strspn".as_ptr(),
    c"strcspn".as_ptr(),
    c"strtok".as_ptr(),
    c"strstr".as_ptr(),
    c"toupper".as_ptr(),
    c"tolower".as_ptr(),
    c"bcopy".as_ptr(),
    c"bzero".as_ptr(),
    c"bcmp".as_ptr(),
    c"memcpy".as_ptr(),
    c"memset".as_ptr(),
    c"memmove".as_ptr(),
    c"memcmp".as_ptr(),
    c"memchr".as_ptr(),
    c"rand".as_ptr(),
    c"srand".as_ptr(),
    c"qsort".as_ptr(),
    c"strtod".as_ptr(),
    c"malloc".as_ptr(),
    c"free".as_ptr(),
    c"lsearch".as_ptr(),
    c"bsearch".as_ptr(),
    c"calloc".as_ptr(),
    c"realloc".as_ptr(),
    c"InitHeap".as_ptr(),
    c"_exit".as_ptr(),
    c"getchar".as_ptr(),
    c"putchar".as_ptr(),
    c"gets".as_ptr(),
    c"puts".as_ptr(),
    c"printf".as_ptr(),
    c"SystemErrorUnresolvedException".as_ptr(),
    c"LoadHeader".as_ptr(),
    c"Load".as_ptr(),
    c"Exec".as_ptr(),
    c"FlushCache".as_ptr(),
    c"InstallInterruptHandler".as_ptr(),
    c"GPU_dw".as_ptr(),
    c"mem2vram".as_ptr(),
    c"SendGPUStatus".as_ptr(),
    c"GPU_cw".as_ptr(),
    c"GPU_cwb".as_ptr(),
    c"SendPackets".as_ptr(),
    c"sys_a0_4c".as_ptr(),
    c"GetGPUStatus".as_ptr(),
    c"GPU_sync".as_ptr(),
    c"sys_a0_4f".as_ptr(),
    c"sys_a0_50".as_ptr(),
    c"LoadExec".as_ptr(),
    c"GetSysSp".as_ptr(),
    c"sys_a0_53".as_ptr(),
    c"_96_init()".as_ptr(),
    c"_bu_init()".as_ptr(),
    c"_96_remove()".as_ptr(),
    c"sys_a0_57".as_ptr(),
    c"sys_a0_58".as_ptr(),
    c"sys_a0_59".as_ptr(),
    c"sys_a0_5a".as_ptr(),
    c"dev_tty_init".as_ptr(),
    c"dev_tty_open".as_ptr(),
    c"sys_a0_5d".as_ptr(),
    c"dev_tty_ioctl".as_ptr(),
    c"dev_cd_open".as_ptr(),
    c"dev_cd_read".as_ptr(),
    c"dev_cd_close".as_ptr(),
    c"dev_cd_firstfile".as_ptr(),
    c"dev_cd_nextfile".as_ptr(),
    c"dev_cd_chdir".as_ptr(),
    c"dev_card_open".as_ptr(),
    c"dev_card_read".as_ptr(),
    c"dev_card_write".as_ptr(),
    c"dev_card_close".as_ptr(),
    c"dev_card_firstfile".as_ptr(),
    c"dev_card_nextfile".as_ptr(),
    c"dev_card_erase".as_ptr(),
    c"dev_card_undelete".as_ptr(),
    c"dev_card_format".as_ptr(),
    c"dev_card_rename".as_ptr(),
    c"dev_card_6f".as_ptr(),
    c"_bu_init".as_ptr(),
    c"CdInit".as_ptr(),
    c"CdRemove".as_ptr(),
    c"sys_a0_73".as_ptr(),
    c"sys_a0_74".as_ptr(),
    c"sys_a0_75".as_ptr(),
    c"sys_a0_76".as_ptr(),
    c"sys_a0_77".as_ptr(),
    c"_96_CdSeekL".as_ptr(),
    c"sys_a0_79".as_ptr(),
    c"sys_a0_7a".as_ptr(),
    c"sys_a0_7b".as_ptr(),
    c"_96_CdGetStatus".as_ptr(),
    c"sys_a0_7d".as_ptr(),
    c"_96_CdRead".as_ptr(),
    c"sys_a0_7f".as_ptr(),
    c"sys_a0_80".as_ptr(),
    c"sys_a0_81".as_ptr(),
    c"sys_a0_82".as_ptr(),
    c"sys_a0_83".as_ptr(),
    c"sys_a0_84".as_ptr(),
    c"_96_CdStop".as_ptr(),
    c"sys_a0_86".as_ptr(),
    c"sys_a0_87".as_ptr(),
    c"sys_a0_88".as_ptr(),
    c"sys_a0_89".as_ptr(),
    c"sys_a0_8a".as_ptr(),
    c"sys_a0_8b".as_ptr(),
    c"sys_a0_8c".as_ptr(),
    c"sys_a0_8d".as_ptr(),
    c"sys_a0_8e".as_ptr(),
    c"sys_a0_8f".as_ptr(),
    c"sys_a0_90".as_ptr(),
    c"sys_a0_91".as_ptr(),
    c"sys_a0_92".as_ptr(),
    c"sys_a0_93".as_ptr(),
    c"sys_a0_94".as_ptr(),
    c"CdReset".as_ptr(),
    c"AddCDROMDevice".as_ptr(),
    c"AddMemCardDevide".as_ptr(),
    c"DisableKernelIORedirection".as_ptr(),
    c"EnableKernelIORedirection".as_ptr(),
    c"sys_a0_9a".as_ptr(),
    c"sys_a0_9b".as_ptr(),
    c"SetConf".as_ptr(),
    c"GetConf".as_ptr(),
    c"sys_a0_9e".as_ptr(),
    c"SetMem".as_ptr(),
    c"_boot".as_ptr(),
    c"SystemError".as_ptr(),
    c"EnqueueCdIntr".as_ptr(),
    c"DequeueCdIntr".as_ptr(),
    c"sys_a0_a4".as_ptr(),
    c"CdReadSector".as_ptr(),
    c"CdGetStatus".as_ptr(),
    c"bu_cb_ok".as_ptr(),
    c"bu_cb_err_write".as_ptr(),
    c"bu_cb_err_busy".as_ptr(),
    c"bu_cb_err_eject".as_ptr(),
    c"_card_info".as_ptr(),
    c"_card_load_dir".as_ptr(),
    c"_card_auto".as_ptr(),
    c"bufs_cd_4".as_ptr(),
    c"sys_a0_af".as_ptr(),
    c"sys_a0_b0".as_ptr(),
    c"sys_a0_b1".as_ptr(),
    c"do_a_long_jmp".as_ptr(),
    c"sys_a0_b3".as_ptr(),
    c"GetSystemInfo".as_ptr(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
];
#[unsafe(no_mangle)]
pub static mut biosB0n: [*const c_char; 256] = [
    c"SysMalloc".as_ptr(),
    c"sys_b0_01".as_ptr(),
    c"sys_b0_02".as_ptr(),
    c"sys_b0_03".as_ptr(),
    c"sys_b0_04".as_ptr(),
    c"sys_b0_05".as_ptr(),
    c"sys_b0_06".as_ptr(),
    c"DeliverEvent".as_ptr(),
    c"OpenEvent".as_ptr(),
    c"CloseEvent".as_ptr(),
    c"WaitEvent".as_ptr(),
    c"TestEvent".as_ptr(),
    c"EnableEvent".as_ptr(),
    c"DisableEvent".as_ptr(),
    c"OpenTh".as_ptr(),
    c"CloseTh".as_ptr(),
    c"ChangeTh".as_ptr(),
    c"sys_b0_11".as_ptr(),
    c"InitPAD".as_ptr(),
    c"StartPAD".as_ptr(),
    c"StopPAD".as_ptr(),
    c"PAD_init".as_ptr(),
    c"PAD_dr".as_ptr(),
    c"ReturnFromException".as_ptr(),
    c"ResetEntryInt".as_ptr(),
    c"HookEntryInt".as_ptr(),
    c"sys_b0_1a".as_ptr(),
    c"sys_b0_1b".as_ptr(),
    c"sys_b0_1c".as_ptr(),
    c"sys_b0_1d".as_ptr(),
    c"sys_b0_1e".as_ptr(),
    c"sys_b0_1f".as_ptr(),
    c"UnDeliverEvent".as_ptr(),
    c"sys_b0_21".as_ptr(),
    c"sys_b0_22".as_ptr(),
    c"sys_b0_23".as_ptr(),
    c"sys_b0_24".as_ptr(),
    c"sys_b0_25".as_ptr(),
    c"sys_b0_26".as_ptr(),
    c"sys_b0_27".as_ptr(),
    c"sys_b0_28".as_ptr(),
    c"sys_b0_29".as_ptr(),
    c"sys_b0_2a".as_ptr(),
    c"sys_b0_2b".as_ptr(),
    c"sys_b0_2c".as_ptr(),
    c"sys_b0_2d".as_ptr(),
    c"sys_b0_2e".as_ptr(),
    c"sys_b0_2f".as_ptr(),
    c"sys_b0_30".as_ptr(),
    c"sys_b0_31".as_ptr(),
    c"open".as_ptr(),
    c"lseek".as_ptr(),
    c"read".as_ptr(),
    c"write".as_ptr(),
    c"close".as_ptr(),
    c"ioctl".as_ptr(),
    c"exit".as_ptr(),
    c"sys_b0_39".as_ptr(),
    c"getc".as_ptr(),
    c"putc".as_ptr(),
    c"getchar".as_ptr(),
    c"putchar".as_ptr(),
    c"gets".as_ptr(),
    c"puts".as_ptr(),
    c"cd".as_ptr(),
    c"format".as_ptr(),
    c"firstfile".as_ptr(),
    c"nextfile".as_ptr(),
    c"rename".as_ptr(),
    c"delete".as_ptr(),
    c"undelete".as_ptr(),
    c"AddDevice".as_ptr(),
    c"RemoteDevice".as_ptr(),
    c"PrintInstalledDevices".as_ptr(),
    c"InitCARD".as_ptr(),
    c"StartCARD".as_ptr(),
    c"StopCARD".as_ptr(),
    c"sys_b0_4d".as_ptr(),
    c"_card_write_sector".as_ptr(),
    c"_card_read_sector".as_ptr(),
    c"_new_card".as_ptr(),
    c"Krom2RawAdd".as_ptr(),
    c"sys_b0_52".as_ptr(),
    c"sys_b0_53".as_ptr(),
    c"_get_errno".as_ptr(),
    c"_get_error".as_ptr(),
    c"GetC0Table".as_ptr(),
    c"GetB0Table".as_ptr(),
    c"_card_chan".as_ptr(),
    c"sys_b0_59".as_ptr(),
    c"sys_b0_5a".as_ptr(),
    c"ChangeClearPAD".as_ptr(),
    c"_card_status".as_ptr(),
    c"_card_wait".as_ptr(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
];
#[unsafe(no_mangle)]
pub static mut biosC0n: [*const c_char; 256] = [
    c"InitRCnt".as_ptr(),
    c"InitException".as_ptr(),
    c"SysEnqIntRP".as_ptr(),
    c"SysDeqIntRP".as_ptr(),
    c"get_free_EvCB_slot".as_ptr(),
    c"get_free_TCB_slot".as_ptr(),
    c"ExceptionHandler".as_ptr(),
    c"InstallExeptionHandler".as_ptr(),
    c"SysInitMemory".as_ptr(),
    c"SysInitKMem".as_ptr(),
    c"ChangeClearRCnt".as_ptr(),
    c"SystemError".as_ptr(),
    c"InitDefInt".as_ptr(),
    c"sys_c0_0d".as_ptr(),
    c"sys_c0_0e".as_ptr(),
    c"sys_c0_0f".as_ptr(),
    c"sys_c0_10".as_ptr(),
    c"sys_c0_11".as_ptr(),
    c"InstallDevices".as_ptr(),
    c"FlushStfInOutPut".as_ptr(),
    c"sys_c0_14".as_ptr(),
    c"_cdevinput".as_ptr(),
    c"_cdevscan".as_ptr(),
    c"_circgetc".as_ptr(),
    c"_circputc".as_ptr(),
    c"ioabort".as_ptr(),
    c"sys_c0_1a".as_ptr(),
    c"KernelRedirect".as_ptr(),
    c"PatchAOTable".as_ptr(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
    core::ptr::null::<c_char>(),
];
const EvStUNUSED: i32 = 0;
const EvStDISABLED: i32 = 0x1000;
const EvStACTIVE: i32 = 0x2000;
const EvStALREADY: i32 = 0x4000;
const EvMdCALL: i32 = 0x1000;
const EvMdMARK: i32 = 0x2000;
static mut FDesc: [FileDesc; 32] = [FileDesc {
    name: [0; 32],
    mode: 0,
    offset: 0,
    size: 0,
    mcfile: 0,
}; 32];
static mut ffile: [c_char; 64] = [0; 64];
static mut nfile: i32 = 0;
static mut cdir: [c_char; 72] = [0; 72];
static mut floodchk: u32 = 0;
static mut card_io_delay: i32 = 0;
const A_TT_ExCB: i32 = 0x100;
const A_TT_PCB: i32 = 0x108;
const A_TT_TCB: i32 = 0x110;
const A_TT_EvCB: i32 = 0x120;
const A_A0_TABLE: i32 = 0x200;
const A_B0_TABLE: i32 = 0x874;
const A_C0_TABLE: i32 = 0x674;
const A_SYSCALL: i32 = 0x650;
const A_EXCEPTION: i32 = 0xc80;
const A_EXC_SP: i32 = 0x6cf0;
const A_EEXIT_DEF: i32 = 0x6cf4;
const A_CARD_ISLOT: i32 = 0x7264;
const A_KMALLOC_PTR: i32 = 0x7460;
const A_KMALLOC_SIZE: i32 = 0x7464;
const A_KMALLOC_END: i32 = 0x7468;
const A_PADCRD_CHN_E: i32 = 0x74a8;
const A_PAD_IRQR_ENA: i32 = 0x74b8;
const A_CARD_IRQR_ENA: i32 = 0x74bc;
const A_PAD_INBUF: i32 = 0x74c8;
const A_PAD_OUTBUF: i32 = 0x74d0;
const A_PAD_IN_LEN: i32 = 0x74d8;
const A_PAD_OUT_LEN: i32 = 0x74e0;
const A_PAD_DR_DST: i32 = 0x74c4;
const A_CARD_ACHAN: i32 = 0x7500;
const A_CARD_HANDLER: i32 = 0x7528;
const A_CARD_STATUS1: i32 = 0x7568;
const A_CARD_STATUS2: i32 = 0x7569;
const A_PAD_DR_BUF1: i32 = 0x7570;
const A_PAD_DR_BUF2: i32 = 0x7598;
const A_EEXIT_PTR: i32 = 0x75d0;
const A_RCNT_VBL_ACK: i32 = 0x8600;
const A_PAD_ACK_VBL: i32 = 0x8914;
const A_HEAP_BASE: i32 = 0x9000;
const A_HEAP_SIZE: i32 = 0x9004;
const A_HEAP_END: i32 = 0x9008;
const A_HEAP_INIT_FLG: i32 = 0x900c;
const A_RND_SEED: i32 = 0x9010;
const A_CARD_HLVL_FN: i32 = 0x9f20;
const A_CARD_HLVL_SFN: i32 = 0x9f28;
const A_CARD_SCTR_LFT: i32 = 0x9f58;
const A_HEAP_FRSTCHNK: i32 = 0xb060;
const A_HEAP_CURCHNK: i32 = 0xb064;
const A_CONF_TCB: i32 = 0xb940;
const A_CONF_EvCB: i32 = 0xb944;
const A_CONF_SP: i32 = 0xb948;
const A_CD_EVENTS: i32 = 0xb9b8;
const A_EXC_GP: i32 = 0xf450;
const A_A0_TRAPS: i32 = 0x1010;
const A_B0_TRAPS: i32 = 0x2010;
const A_C0_TRAPS: i32 = 0x3010;
const A_B0_5B_TRAP: i32 = 0x43d0;
const CARD_HARDLER_WRITE: i32 = 0x51f4;
const CARD_HARDLER_READ: i32 = 0x5688;
const CARD_HARDLER_INFO: i32 = 0x5b64;
unsafe extern "C" fn loadRam8(mut addr: u32) -> u8 {
    *psxRegs.ptrs.psx_m.offset((addr & 0x1fffff) as isize)
}
#[inline(always)]
unsafe fn loadRam32(addr: u32) -> u32 {
    *(psxRegs.ptrs.psx_m as *mut u32).offset(((addr & 0x1fffff) >> 2) as isize)
}
#[inline(always)]
unsafe fn castRam8ptr(addr: u32) -> *mut c_void {
    psxRegs.ptrs.psx_m.offset((addr & 0x1fffff) as isize) as *mut c_void
}
#[inline(always)]
unsafe fn castRam32ptr(addr: u32) -> *mut c_void {
    psxRegs.ptrs.psx_m.offset((addr & 0x1ffffc) as isize) as *mut c_void
}
#[inline(always)]
unsafe fn loadRam8ptr(addr: u32) -> *mut c_void {
    castRam8ptr(loadRam32(addr))
}
#[inline(always)]
unsafe fn loadRam32ptr(addr: u32) -> *mut c_void {
    castRam32ptr(loadRam32(addr))
}
#[inline(always)]
unsafe fn storeRam8(addr: u32, d: u8) {
    *psxRegs.ptrs.psx_m.offset((addr & 0x1fffff) as isize) = d;
}
#[inline(always)]
unsafe fn storeRam32(addr: u32, d: u32) {
    *(psxRegs.ptrs.psx_m as *mut u32).offset(((addr & 0x1fffff) >> 2) as isize) = d;
}
#[inline(always)]
unsafe fn mips_return(val: u32) {
    psxRegs.gpr[2] = val;
    psxRegs.pc = psxRegs.gpr[31];
}
#[inline(always)]
unsafe fn mips_return_void() {
    psxRegs.pc = psxRegs.gpr[31];
}
#[inline(always)]
unsafe fn use_cycles(cycle: u32) {
    registers().gte_busy_refresh(cycle.wrapping_mul(2));
    psxRegs.cycle = psxRegs.cycle.wrapping_add(cycle.wrapping_mul(2));
}
#[inline(always)]
unsafe fn mips_return_c(val: u32, cycle: u32) {
    use_cycles(cycle);
    mips_return(val);
}
#[inline(always)]
unsafe fn mips_return_void_c(cycle: u32) {
    use_cycles(cycle);
    psxRegs.pc = psxRegs.gpr[31];
}
#[inline(always)]
unsafe fn returned_from_exception() -> i32 {
    (psxRegs.pc == psxRegs.gpr[26] || psxRegs.pc == 0x80000080) as i32
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxBiosSoftcallEnded() -> i32 {
    (psxRegs.pc == 0x80001000 || returned_from_exception() != 0) as i32
}
unsafe extern "C" fn softCallRun(mut lim: *mut u32) {
    while psxBiosSoftcallEnded() == 0 && {
        *lim = (*lim).wrapping_add(1);
        *lim < 0x100000
    } {
        if let Some(execute_blocks) = (*psxCpu).execute_blocks {
            let mut ran: u32 = execute_blocks(&raw mut psxRegs, 0x100000u32.wrapping_sub(*lim));
            *lim = (*lim).wrapping_add(ran.wrapping_sub(1));
        } else {
            if let Some(callback) = (*psxCpu).execute_block {
                callback(&raw mut psxRegs, 1);
            }
        }
    }
}
#[inline]
unsafe extern "C" fn softCall(mut pc: u32) {
    let mut sra: u32 = psxRegs.gpr[31];
    let mut ssr: u32 = psxRegs.cp0.r[12];
    let mut lim: u32 = 0;
    psxRegs.pc = pc;
    psxRegs.gpr[31] = 0x80001000;
    psxRegs.cp0.r[12] &= !0x404_u32;
    psxRegs.cpu_in_recursion = psxRegs.cpu_in_recursion.wrapping_add(1);
    if let Some(callback) = (*psxCpu).notify {
        callback(3, PTR_1);
    }
    softCallRun(&raw mut lim);
    if let Some(callback) = (*psxCpu).notify {
        callback(2, PTR_1);
    }
    psxRegs.cpu_in_recursion = psxRegs.cpu_in_recursion.wrapping_sub(1);
    psxRegs.gpr[31] = sra;
    psxRegs.cp0.r[12] |= ssr & 0x404;
}
#[inline]
unsafe extern "C" fn softCallInException(mut pc: u32) {
    let mut sra: u32 = psxRegs.gpr[31];
    let mut lim: u32 = 0;
    psxRegs.pc = pc;
    if psxRegs.gpr[31] == 0x80001000 {
        return;
    }
    psxRegs.gpr[31] = 0x80001000;
    psxRegs.cpu_in_recursion = psxRegs.cpu_in_recursion.wrapping_add(1);
    if let Some(callback) = (*psxCpu).notify {
        callback(3, PTR_1);
    }
    softCallRun(&raw mut lim);
    if let Some(callback) = (*psxCpu).notify {
        callback(2, PTR_1);
    }
    psxRegs.cpu_in_recursion = psxRegs.cpu_in_recursion.wrapping_sub(1);
    if psxRegs.pc == 0x80001000 {
        psxRegs.gpr[31] = sra;
    }
}
unsafe extern "C" fn card_buf_io(
    mut is_write: i32,
    mut port: i32,
    mut buf: *mut c_void,
    mut size: u32,
) -> i32 {
    let mut mcdptr: *mut c_char = if port != 0 { Mcd2Data } else { Mcd1Data };
    let mut desc: *mut FileDesc = (&raw mut FDesc as *mut FileDesc).offset((2 + port) as isize);
    let mut offset: u32 = 8192u32
        .wrapping_mul((*desc).mcfile)
        .wrapping_add((*desc).offset);
    if loadRam8((A_CARD_STATUS1 + port) as u32) as i32 & 1 == 0 {
        return -1;
    }
    UnDeliverEvent(0xf4000001, 0x4);
    UnDeliverEvent(0xf4000001, 0x8000);
    UnDeliverEvent(0xf4000001, 0x2000);
    UnDeliverEvent(0xf4000001, 0x100);
    if offset >= 128u32.wrapping_mul(1024) {
        DeliverEvent(0xf4000001, 0x8000);
        return -1;
    }
    if offset.wrapping_add(size) >= 128u32.wrapping_mul(1024) {
        size = ((128 * 1024) as u32).wrapping_sub(offset);
    }
    if is_write != 0 {
        memcpy(
            mcdptr.offset(offset as isize) as *mut c_void,
            buf,
            size as usize,
        );
        if port == 0 {
            SaveMcd(
                &raw mut Config.Mcd1 as *mut c_char,
                Mcd1Data,
                offset,
                size as i32,
            );
            McdFlag[0] = (McdFlag[0] as i32 & !(8)) as u8;
        } else {
            SaveMcd(
                &raw mut Config.Mcd2 as *mut c_char,
                Mcd2Data,
                offset,
                size as i32,
            );
            McdFlag[1] = (McdFlag[1] as i32 & !(8)) as u8;
        }
    } else {
        let mut ram_offset: usize = (buf as *mut u8).offset_from(psxRegs.ptrs.psx_m) as usize;
        memcpy(
            buf,
            mcdptr.offset(offset as isize) as *const c_void,
            size as usize,
        );
        if ram_offset < 0x200000
            && let Some(callback) = (*psxCpu).clear
        {
            callback(ram_offset as u32, size.wrapping_add(3).wrapping_div(4));
        }
    }
    if (*desc).mode & 0x8000 == 0 || is_write != 0 {
        (*desc).offset = (*desc).offset.wrapping_add(size);
    }
    if (*desc).mode & 0x8000 != 0 {
        storeRam32(A_CARD_ACHAN as u32, (port * 0x10) as u32);
        storeRam32(
            (A_CARD_HLVL_FN + port * 4) as u32,
            (if is_write != 0 {
                card_hlvl_func::card_hlvl_func_write.0 as i32
            } else {
                card_hlvl_func::card_hlvl_func_read.0 as i32
            }) as u32,
        );
        storeRam8(
            (A_CARD_STATUS1 + port) as u32,
            (if is_write != 0 { 4 } else { 2 }) as u8,
        );
        storeRam32(A_CARD_SCTR_LFT as u32, size.wrapping_add(0x7f) >> 7);
        storeRam32(
            A_CARD_HANDLER as u32,
            (if is_write != 0 {
                CARD_HARDLER_WRITE
            } else {
                CARD_HARDLER_READ
            }) as u32,
        );
        card_io_delay = 2;
        return 0;
    }
    size as i32
}
unsafe extern "C" fn check_bad_deref(mut p: *mut c_void) -> i32 {
    if p.is_null() {
        psxRegs.pc = psxRegs.gpr[31];
        return 1;
    }
    0
}
unsafe extern "C" fn psxBios_getc() {
    let mut buf: [i8; 1] = [-1i8];
    let mut ret: i32 = -1;
    if psxRegs.gpr[4] == 1 {
        ret = -1;
    } else if psxRegs.gpr[4] == 2 || psxRegs.gpr[4] == 3 {
        card_buf_io(
            0,
            psxRegs.gpr[4].wrapping_sub(2) as i32,
            &raw mut buf as *mut i8 as *mut c_void,
            1,
        );
        ret = buf[0] as i32;
    }
    mips_return_c(ret as u32, 100);
}
unsafe extern "C" fn psxBios_putc() {
    let mut buf: [u8; 1] = [psxRegs.gpr[4] as u8];
    let mut ret: i32 = -1;
    if psxRegs.gpr[5] == 1 {
        if Config.PsxStdOut != 0 {
            printf(c"%c".as_ptr(), psxRegs.gpr[4] as c_char as i32);
        }
    } else if psxRegs.gpr[5] == 2 || psxRegs.gpr[5] == 3 {
        ret = card_buf_io(
            1,
            psxRegs.gpr[5].wrapping_sub(2) as i32,
            &raw mut buf as *mut u8 as *mut c_void,
            1,
        );
    }
    mips_return_c(ret as u32, 100);
}
static mut qswidth: u32 = 0;
static mut qscmpfunc: u32 = 0;
#[inline]
unsafe extern "C" fn qscmp(mut a: *mut c_char, mut b: *mut c_char) -> i32 {
    let mut sa0: u32 = psxRegs.gpr[4];
    psxRegs.gpr[4] = sa0.wrapping_add(a.offset_from(psxm(sa0) as *mut c_char) as u32);
    psxRegs.gpr[5] = sa0.wrapping_add(b.offset_from(psxm(sa0) as *mut c_char) as u32);
    softCall(qscmpfunc);
    psxRegs.gpr[4] = sa0;
    psxRegs.gpr[2] as i32
}
#[inline]
unsafe extern "C" fn qexchange(mut i: *mut c_char, mut j: *mut c_char) {
    let mut t: c_char = 0;
    let mut n: i32 = qswidth as i32;
    loop {
        t = *i;
        let previous16 = i;
        i = i.offset(1);
        *previous16 = *j;
        let previous17 = j;
        j = j.offset(1);
        *previous17 = t;
        n -= 1;
        if n == 0 {
            break;
        }
    }
}
#[inline]
unsafe extern "C" fn q3exchange(mut i: *mut c_char, mut j: *mut c_char, mut k: *mut c_char) {
    let mut t: c_char = 0;
    let mut n: i32 = qswidth as i32;
    loop {
        t = *i;
        let previous13 = i;
        i = i.offset(1);
        *previous13 = *k;
        let previous14 = k;
        k = k.offset(1);
        *previous14 = *j;
        let previous15 = j;
        j = j.offset(1);
        *previous15 = t;
        n -= 1;
        if n == 0 {
            break;
        }
    }
}
unsafe extern "C" fn qsort_main(mut a: *mut c_char, mut l: *mut c_char) {
    let mut i: *mut c_char = core::ptr::null_mut::<c_char>();
    let mut j: *mut c_char = core::ptr::null_mut::<c_char>();
    let mut lp: *mut c_char = core::ptr::null_mut::<c_char>();
    let mut hp: *mut c_char = core::ptr::null_mut::<c_char>();
    let mut c: i32 = 0;
    let mut n: u32 = 0;
    '_start: loop {
        n = l.offset_from(a) as u32;
        if n <= qswidth {
            return;
        }
        n = qswidth.wrapping_mul(n.wrapping_div(2u32.wrapping_mul(qswidth)));
        lp = a.offset(n as isize);
        hp = lp;
        i = a;
        j = l.offset(-(qswidth as isize));
        loop {
            if i < lp {
                c = qscmp(i, lp);
                if c == 0 {
                    lp = lp.offset(-(qswidth as isize));
                    qexchange(i, lp);
                    continue;
                } else if c < 0 {
                    i = i.offset(qswidth as isize);
                    continue;
                }
            }
            loop {
                if j > hp {
                    c = qscmp(hp, j);
                    if c == 0 {
                        hp = hp.offset(qswidth as isize);
                        qexchange(hp, j);
                    } else if c > 0 {
                        if i == lp {
                            hp = hp.offset(qswidth as isize);
                            q3exchange(i, hp, j);
                            lp = lp.offset(qswidth as isize);
                            i = lp;
                        } else {
                            qexchange(i, j);
                            j = j.offset(-(qswidth as isize));
                            i = i.offset(qswidth as isize);
                            break;
                        }
                    } else {
                        j = j.offset(-(qswidth as isize));
                    }
                } else if i == lp {
                    if lp.offset_from(a) >= l.offset_from(hp) {
                        qsort_main(hp.offset(qswidth as isize), l);
                        l = lp;
                    } else {
                        qsort_main(a, lp);
                        a = hp.offset(qswidth as isize);
                    }
                    continue '_start;
                } else {
                    lp = lp.offset(-(qswidth as isize));
                    q3exchange(j, lp, i);
                    hp = hp.offset(-(qswidth as isize));
                    j = hp;
                    break;
                }
            }
        }
    }
}
unsafe extern "C" fn psxBios_qsort() {
    let mut p: *mut c_char = psxm(psxRegs.gpr[4]) as *mut c_char;
    if check_bad_deref(p as *mut c_void) != 0 {
        return;
    }
    qswidth = psxRegs.gpr[6];
    qscmpfunc = psxRegs.gpr[7];
    qsort_main(
        p,
        p.offset(psxRegs.gpr[5].wrapping_mul(psxRegs.gpr[6]) as isize),
    );
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn malloc_heap_grow(mut size: u32) -> i32 {
    let mut heap_addr: u32 = 0;
    let mut heap_end: u32 = 0;
    let mut heap_addr_new: u32 = 0;
    heap_addr = loadRam32(A_HEAP_BASE as u32);
    heap_end = loadRam32(A_HEAP_END as u32);
    heap_addr_new = heap_addr.wrapping_add(size).wrapping_add(4);
    if heap_addr_new >= heap_end {
        return -1;
    }
    storeRam32(A_HEAP_BASE as u32, heap_addr_new);
    storeRam32(heap_addr.wrapping_sub(4), size | 1);
    storeRam32(heap_addr.wrapping_add(size), !1_u32);
    0
}
unsafe extern "C" fn psxBios_malloc() {
    let mut size: u32 = psxRegs.gpr[4].wrapping_add(3) & !3_u32;
    let mut limit: u32 = (32 * 1024) as u32;
    let mut tries: u32 = 2;
    let mut i: u32 = 0;
    let mut ret: u32 = 0;
    if loadRam32(A_HEAP_INIT_FLG as u32) == 0 {
        let mut heap_addr: u32 = loadRam32(A_HEAP_BASE as u32);
        storeRam32(heap_addr, !1_u32);
        storeRam32(A_HEAP_FRSTCHNK as u32, heap_addr);
        storeRam32(A_HEAP_CURCHNK as u32, heap_addr);
        storeRam32(A_HEAP_BASE as u32, heap_addr.wrapping_add(4));
        if malloc_heap_grow(size) != 0 {
            mips_return_c(0, 20);
            return;
        }
        storeRam32(A_HEAP_INIT_FLG as u32, 1);
    }
    i = 0;
    's_163: while tries > 0 && i < limit {
        let mut chunk: u32 = loadRam32(A_HEAP_CURCHNK as u32);
        let mut chunk_hdr: u32 = loadRam32(chunk);
        let mut next_chunk: u32 = chunk.wrapping_add(4).wrapping_add(chunk_hdr & !3_u32);
        let mut next_chunk_hdr: u32 = loadRam32(next_chunk);
        use_cycles(20);
        's_57: {
            if chunk_hdr & 1 != 0 {
                if chunk_hdr > size | 1 {
                    let mut p2size: u32 = (chunk_hdr & !3_u32).wrapping_sub(size).wrapping_sub(4);
                    storeRam32(chunk.wrapping_add(4).wrapping_add(size), p2size | 1);
                    chunk_hdr = size | 1;
                }
                if chunk_hdr == size | 1 {
                    storeRam32(chunk, size);
                    break 's_163;
                } else if next_chunk_hdr == !1_u32 {
                    storeRam32(A_HEAP_BASE as u32, chunk.wrapping_add(4));
                    storeRam32(chunk, !1_u32);
                    break 's_57;
                } else if next_chunk_hdr & 1 != 0 {
                    let mut msize: u32 = (chunk_hdr & !3_u32)
                        .wrapping_add(4)
                        .wrapping_add(next_chunk_hdr & !3_u32);
                    storeRam32(chunk, msize | 1);
                    break 's_57;
                }
            }
            if chunk_hdr == !1_u32 {
                if tries == 2 {
                    storeRam32(A_HEAP_CURCHNK as u32, loadRam32(A_HEAP_FRSTCHNK as u32));
                }
                tries = tries.wrapping_sub(1);
            } else {
                storeRam32(A_HEAP_CURCHNK as u32, next_chunk);
            }
        }
        i = i.wrapping_add(1);
    }
    if i == limit || (tries == 0 && malloc_heap_grow(size) != 0) {
        ret = 0;
    } else {
        let mut chunk_0: u32 = loadRam32(A_HEAP_CURCHNK as u32);
        storeRam32(chunk_0, loadRam32(chunk_0) & !3_u32);
        ret = chunk_0.wrapping_add(4);
    }
    mips_return_c(ret, 40);
}
unsafe extern "C" fn psxBios_free() {
    storeRam32(
        psxRegs.gpr[4].wrapping_sub(4),
        loadRam32(psxRegs.gpr[4].wrapping_sub(4)) | 1,
    );
    mips_return_void_c(5);
}
unsafe extern "C" fn psxBios_calloc() {
    let mut ret: u32 = 0;
    let mut size: u32 = 0;
    size = psxRegs.gpr[4].wrapping_mul(psxRegs.gpr[5]);
    psxRegs.gpr[4] = size;
    psxBios_malloc();
    ret = psxRegs.gpr[2];
    if ret != 0 {
        psxRegs.gpr[4] = ret;
        psxRegs.gpr[5] = size;
        psxBios_bzero();
    }
    mips_return_c(ret, 21);
}
unsafe extern "C" fn psxBios_realloc() {
    let mut block: u32 = psxRegs.gpr[4];
    let mut size: u32 = psxRegs.gpr[5];
    psxRegs.gpr[4] = block;
    if block == 0 {
        psxBios_malloc();
    } else if size == 0 {
        psxBios_free();
    } else {
        psxBios_free();
        psxRegs.gpr[4] = size;
        psxBios_malloc();
    };
}
unsafe extern "C" fn psxBios_InitHeap() {
    storeRam32(A_HEAP_BASE as u32, psxRegs.gpr[4]);
    storeRam32(A_HEAP_SIZE as u32, psxRegs.gpr[5]);
    storeRam32(
        A_HEAP_END as u32,
        psxRegs.gpr[4]
            .wrapping_add(psxRegs.gpr[5] & !3_u32)
            .wrapping_add(4),
    );
    storeRam32(A_HEAP_INIT_FLG as u32, 0);
    storeRam32(psxRegs.gpr[4], 0);
    mips_return_void_c(14);
}
unsafe extern "C" fn psxBios_printf_n() {
    let mut tmp: [c_char; 1024] = [0; 1024];
    let mut tmp2: [c_char; 1024] = [0; 1024];
    let mut save: [u32; 4] = [0, 0, 0, 0];
    let mut ptmp: *mut c_char = &raw mut tmp as *mut c_char;
    let mut n: i32 = 1;
    let mut i: i32 = 0;
    let mut j: i32 = 0;
    let mut psp: *mut c_void = core::ptr::null_mut::<c_void>();
    let mut ra0: *mut c_char = psxm(psxRegs.gpr[4]) as *mut c_char;
    if check_bad_deref(ra0 as *mut c_void) != 0 {
        return;
    }
    psp = psxm(psxRegs.gpr[29]);
    if !psp.is_null() {
        memcpy(
            &raw mut save as *mut u32 as *mut c_void,
            psp,
            (4 * 4) as usize,
        );
        *(psxRegs
            .ptrs
            .psx_m
            .offset((psxRegs.gpr[29] & 0x1fffff) as isize) as *mut u32) = psxRegs.gpr[4];
        *(psxRegs
            .ptrs
            .psx_m
            .offset((psxRegs.gpr[29].wrapping_add(4) & 0x1fffff) as isize) as *mut u32) =
            psxRegs.gpr[5];
        *(psxRegs
            .ptrs
            .psx_m
            .offset((psxRegs.gpr[29].wrapping_add(8) & 0x1fffff) as isize) as *mut u32) =
            psxRegs.gpr[6];
        *(psxRegs
            .ptrs
            .psx_m
            .offset((psxRegs.gpr[29].wrapping_add(12) & 0x1fffff) as isize)
            as *mut u32) = psxRegs.gpr[7];
    }
    while *ra0.offset(i as isize) != 0 {
        let mut space: usize = core::mem::size_of::<[c_char; 1024]>()
            .wrapping_sub(ptmp.offset_from(&raw mut tmp as *mut c_char) as usize);
        let mut ptr: *mut c_char = core::ptr::null_mut::<c_char>();
        let mut sparg: u32 = 0;
        match *ra0.offset(i as isize) as i32 {
            37 => {
                j = 0;
                let previous6 = j;
                j += 1;
                tmp2[previous6 as usize] = '%' as c_char;
                loop {
                    i += 1;
                    match *ra0.offset(i as isize) as i32 {
                        46 | 108 => {
                            let previous7 = j;
                            j += 1;
                            tmp2[previous7 as usize] = *ra0.offset(i as isize);
                        }
                        _ => {
                            if !(*ra0.offset(i as isize) as i32 >= '0' as i32
                                && *ra0.offset(i as isize) as i32 <= '9' as i32)
                            {
                                break;
                            }
                            let previous8 = j;
                            j += 1;
                            tmp2[previous8 as usize] = *ra0.offset(i as isize);
                        }
                    }
                }
                let previous9 = j;
                j += 1;
                tmp2[previous9 as usize] = *ra0.offset(i as isize);
                tmp2[j as usize] = 0 as c_char;
                sparg = *(psxRegs
                    .ptrs
                    .psx_m
                    .offset((psxRegs.gpr[29].wrapping_add((n * 4) as u32) & 0x1fffff) as isize)
                    as *mut u32);
                match *ra0.offset(i as isize) as i32 {
                    102 | 70 | 97 | 65 | 101 | 69 | 103 | 71 => {
                        ptmp = ptmp.offset(snprintf(
                            ptmp,
                            space,
                            c"(%%%c)".as_ptr(),
                            *ra0.offset(i as isize) as i32,
                        ) as isize);
                        n += 1;
                    }
                    112 | 105 | 117 | 100 | 68 | 111 | 79 | 120 | 88 => {
                        ptmp =
                            ptmp.offset(
                                snprintf(ptmp, space, &raw mut tmp2 as *mut c_char, sparg) as isize
                            );
                        n += 1;
                    }
                    99 => {
                        ptmp = ptmp.offset(snprintf(
                            ptmp,
                            space,
                            &raw mut tmp2 as *mut c_char,
                            sparg as c_char as i32,
                        ) as isize);
                        n += 1;
                    }
                    115 => {
                        ptr = psxm(sparg) as *mut c_char;
                        if ptr.is_null() {
                            ptmp =
                                ptmp.offset(
                                    snprintf(ptmp, space, c"%%s=%08x".as_ptr(), sparg) as isize
                                );
                        } else {
                            ptmp =
                                ptmp.offset(
                                    snprintf(ptmp, space, &raw mut tmp2 as *mut c_char, ptr)
                                        as isize,
                                );
                        }
                        n += 1;
                    }
                    37 => {
                        let previous10 = ptmp;
                        ptmp = ptmp.offset(1);
                        *previous10 = *ra0.offset(i as isize);
                    }
                    _ => {}
                }
                i += 1;
            }
            _ => {
                let previous11 = i;
                i += 1;
                let previous12 = ptmp;
                ptmp = ptmp.offset(1);
                *previous12 = *ra0.offset(previous11 as isize);
            }
        }
    }
    *ptmp = 0 as c_char;
    if !psp.is_null() {
        memcpy(
            psp,
            &raw mut save as *mut u32 as *const c_void,
            (4 * 4) as usize,
        );
    }
    if Config.PsxStdOut != 0 {
        let _ = &raw mut tmp;
    }
}
unsafe extern "C" fn psxBios_printf() {
    psxBios_printf_n();
    mips_return_void_c(100);
}
unsafe extern "C" fn psxBios_cd() {
    let mut p: *const c_char = core::ptr::null::<c_char>();
    let mut dir: *const c_char = psxm(psxRegs.gpr[4]) as *mut c_char;
    if !dir.is_null() {
        p = strchr(dir, ':' as i32);
        if !p.is_null() {
            p = p.offset(1);
            dir = p;
        }
        if *dir as i32 == '\\' as i32 {
            dir = dir.offset(1);
        }
        snprintf(
            &raw mut cdir as *mut c_char,
            core::mem::size_of::<[c_char; 72]>(),
            c"%s".as_ptr(),
            dir,
        );
    }
    mips_return_c(1, 100);
}
unsafe extern "C" fn psxBios_format() {
    if strcmp(psxm(psxRegs.gpr[4]) as *mut c_char, c"bu00:".as_ptr()) == 0
        && Config.Mcd1[0] as i32 != '\0' as i32
    {
        CreateMcd(&raw mut Config.Mcd1 as *mut c_char);
        LoadMcd(1, &raw mut Config.Mcd1 as *mut c_char);
        psxRegs.gpr[2] = 1;
    } else if strcmp(psxm(psxRegs.gpr[4]) as *mut c_char, c"bu10:".as_ptr()) == 0
        && Config.Mcd2[0] as i32 != '\0' as i32
    {
        CreateMcd(&raw mut Config.Mcd2 as *mut c_char);
        LoadMcd(2, &raw mut Config.Mcd2 as *mut c_char);
        psxRegs.gpr[2] = 1;
    } else {
        psxRegs.gpr[2] = 0;
    }
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_SystemErrorUnresolvedException() {
    if floodchk != 0x12340a40 {
        let _ = biosA0n[0x40];
        floodchk = 0x12340a40;
    }
    mips_return_void_c(1000);
}
unsafe extern "C" fn psxBios__exit() {
    if Config.PsxStdOut as i32 != 0 && Config.PsxStdIn as i32 != 0 {
        psxRegs.stop = 0xf0;
    } else if floodchk != 0x12340a3a {
        let _ = biosA0n[0x3a];
        floodchk = 0x12340a3a;
    }
    mips_return_void_c(1000);
}
unsafe extern "C" fn FlushCache() {
    if let Some(callback) = (*psxCpu).notify {
        callback(0, core::ptr::null_mut());
    }
    if let Some(callback) = (*psxCpu).notify {
        callback(1, core::ptr::null_mut());
    }
    psxRegs.gpr[26] = 0xbfc0193c;
    use_cycles(500);
}
unsafe extern "C" fn cdrom_sync(mut do_ack: i32) -> u8 {
    let mut r: u8 = 0;
    if psxRegs.interrupt & (1) << crate::regs::PSXINT_CDR as i32 != 0 {
        if (psxRegs
            .cycle
            .wrapping_sub(psxRegs.event_cycles[crate::regs::PSXINT_CDR as i32 as usize])
            as i32)
            < 0
        {
            psxRegs.cycle =
                psxRegs.event_cycles[crate::regs::PSXINT_CDR as i32 as usize].wrapping_add(1);
        }
        irq_test(&raw mut psxRegs.cp0);
    }
    if do_ack != 0 {
        cdrWrite0(1);
        r = (cdrRead3() as i32 & 0x1f) as u8;
        cdrWrite3(0x5f);
    }
    r
}
unsafe extern "C" fn psxBios_Load_(mut full: u8) {
    let mut time: [u8; 3] = [2, 0, 0x16];
    let mut eheader: EXE_HEADER = EXE_HEADER {
        id: [0; 8],
        text: 0,
        data: 0,
        pc0: 0,
        gp0: 0,
        t_addr: 0,
        t_size: 0,
        d_addr: 0,
        d_size: 0,
        b_addr: 0,
        b_size: 0,
        s_addr: 0,
        s_size: 0,
        SavedSP: 0,
        SavedFP: 0,
        SavedGP: 0,
        SavedRA: 0,
        SavedS0: 0,
    };
    let mut path: [c_char; 256] = [0; 256];
    let mut pa0: *mut c_char = core::ptr::null_mut::<c_char>();
    let mut p: *mut c_char = core::ptr::null_mut::<c_char>();
    let mut pa1: *mut c_void = core::ptr::null_mut::<c_void>();
    pa0 = psxm(psxRegs.gpr[4]) as *mut c_char;
    pa1 = psxm(psxRegs.gpr[5]) as *mut c_char as *mut c_void;
    if pa0.is_null() || pa1.is_null() {
        mips_return(0);
        return;
    }
    p = strchr(pa0, ':' as i32);
    if !p.is_null() {
        p = p.offset(1);
        pa0 = p;
    }
    if *pa0 as i32 == '\\' as i32 {
        pa0 = pa0.offset(1);
    }
    if cdir[0] != 0 {
        snprintf(
            &raw mut path as *mut c_char,
            core::mem::size_of::<[c_char; 256]>(),
            c"%s\\%s".as_ptr(),
            &raw mut cdir as *mut c_char,
            pa0,
        );
    } else {
        snprintf(
            &raw mut path as *mut c_char,
            core::mem::size_of::<[c_char; 256]>(),
            c"%s".as_ptr(),
            pa0,
        );
    }
    if LoadCdromFile(
        &raw mut path as *mut c_char,
        full as i32,
        &raw mut eheader,
        &raw mut time as *mut u8,
    ) == 0
    {
        memcpy(
            pa1,
            (&raw mut eheader as *mut c_char).offset(16) as *const c_void,
            core::mem::size_of::<EXEC>(),
        );
        if let Some(callback) = (*psxCpu).clear {
            callback(
                psxRegs.gpr[5],
                (core::mem::size_of::<EXEC>() as u32).wrapping_div(4),
            );
        }
        if full != 0 {
            FlushCache();
        }
        psxRegs.gpr[2] = 1;
    } else {
        psxRegs.gpr[2] = 0;
    }
    psxRegs.pc = psxRegs.gpr[31];
    psxRegs.cp0.r[12] &= !0x404_u32;
    cdrom_sync(1);
    cdrWrite0(1);
    cdrWrite2(0x1f);
    cdrom_cmd_and_wait(0xe, &[0x80], 1);
    cdrom_cmd_and_wait(0x2, &[time[0], time[1], time[2]], 1);
    cdrom_cmd_and_wait(0x15, &[], 2);
    psxHwWrite16(&raw mut psxRegs, 0x1f801070, !4_u32);
    MTC0(&raw mut psxRegs, 12, psxRegs.cp0.r[12] | 0x404);
}
unsafe extern "C" fn psxBios_LoadHeader() {
    psxBios_Load_(0);
}
unsafe extern "C" fn psxBios_Load() {
    psxBios_Load_(1);
}
unsafe extern "C" fn psxBios_Exec() {
    let mut header: *mut EXEC = castRam32ptr(psxRegs.gpr[4]) as *mut EXEC;
    let mut ptr: u32 = 0;
    let mut len: i32 = 0;
    (*header)._sp = psxRegs.gpr[29];
    (*header)._fp = psxRegs.gpr[30];
    (*header)._sp = psxRegs.gpr[29];
    (*header)._gp = psxRegs.gpr[28];
    (*header).ret = psxRegs.gpr[31];
    (*header).base = psxRegs.gpr[16];
    ptr = (*header).b_addr;
    len = (*header).b_size as i32;
    if len != 0 {
        loop {
            storeRam32(ptr, 0);
            len -= 4;
            ptr = ptr.wrapping_add(4);
            if len <= 0 {
                break;
            }
        }
    }
    if (*header).S_addr != 0 {
        psxRegs.gpr[30] = (*header).S_addr.wrapping_add((*header).s_size);
        psxRegs.gpr[29] = psxRegs.gpr[30];
    }
    psxRegs.gpr[28] = (*header).gp0;
    psxRegs.gpr[16] = psxRegs.gpr[4];
    psxRegs.gpr[4] = psxRegs.gpr[5];
    psxRegs.gpr[5] = psxRegs.gpr[6];
    psxRegs.gpr[31] = 0x8000;
    psxRegs.pc = (*header)._pc0;
}
unsafe extern "C" fn psxBios_FlushCache() {
    FlushCache();
    mips_return_void();
}
unsafe extern "C" fn psxBios_GPU_dw() {
    let mut size: i32 = 0;
    let mut ptr: u32 = 0;
    if let Some(callback) = GPU_writeData {
        callback(0xa0000000);
    }
    if let Some(callback) = GPU_writeData {
        callback(psxRegs.gpr[5] << 0x10 | psxRegs.gpr[4] & 0xffff);
    }
    if let Some(callback) = GPU_writeData {
        callback(psxRegs.gpr[7] << 0x10 | psxRegs.gpr[6] & 0xffff);
    }
    size = psxRegs.gpr[6].wrapping_mul(psxRegs.gpr[7]).wrapping_div(2) as i32;
    ptr = *(psxm(psxRegs.gpr[29]) as *mut c_char).offset(4) as u32;
    loop {
        let previous5 = size;
        size -= 1;
        if previous5 == 0 {
            break;
        }
        if let Some(callback) = GPU_writeData {
            callback(loadRam32(ptr));
        }
        ptr = ptr.wrapping_add(4);
    }
    *(psxm(psxRegs.gpr[29]) as *mut c_char).offset(4) = ptr as c_char;
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn gpu_sync() {
    mips_return_c(0, 21);
}
unsafe extern "C" fn psxBios_mem2vram() {
    let mut size: i32 = 0;
    *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32) =
        *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32)
            & ((1) << 31 | (1) << 26 | (1) << 13);
    *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32) =
        *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32)
            | (GPU_readStatus.map_or(0, |read| read()) & !((1) << 31 | (1) << 26 | (1) << 13));
    if let Some(callback) = GPU_writeData {
        callback(0xa0000000);
    }
    if let Some(callback) = GPU_writeData {
        callback(psxRegs.gpr[5] << 0x10 | psxRegs.gpr[4] & 0xffff);
    }
    if let Some(callback) = GPU_writeData {
        callback(psxRegs.gpr[7] << 0x10 | psxRegs.gpr[6] & 0xffff);
    }
    size = ((psxRegs.gpr[6].wrapping_mul(psxRegs.gpr[7]).wrapping_div(2) >> 4) << 16) as i32;
    if let Some(callback) = GPU_writeStatus {
        callback(0x4000002);
    }
    psxHwWrite32(&raw mut psxRegs, 0x1f8010f4, 0);
    psxHwWrite32(
        &raw mut psxRegs,
        0x1f8010f0,
        psxHwRead32(&raw mut psxRegs, 0x1f8010f0) | 0x800,
    );
    psxHwWrite32(
        &raw mut psxRegs,
        0x1f8010a0,
        *(psxm(psxRegs.gpr[29]) as *mut c_char).offset(4) as u32,
    );
    psxHwWrite32(&raw mut psxRegs, 0x1f8010a4, (size | 0x10) as u32);
    psxHwWrite32(&raw mut psxRegs, 0x1f8010a8, 0x1000201);
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_SendGPU() {
    if let Some(callback) = GPU_writeStatus {
        callback(psxRegs.gpr[4]);
    }
    *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32) =
        *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32)
            & ((1) << 31 | (1) << 26 | (1) << 13);
    *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32) =
        *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32)
            | (GPU_readStatus.map_or(0, |read| read()) & !((1) << 31 | (1) << 26 | (1) << 13));
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_GPU_cw() {
    if let Some(callback) = GPU_writeData {
        callback(psxRegs.gpr[4]);
    }
    *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32) =
        *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32)
            & ((1) << 31 | (1) << 26 | (1) << 13);
    *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32) =
        *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32)
            | (GPU_readStatus.map_or(0, |read| read()) & !((1) << 31 | (1) << 26 | (1) << 13));
    use_cycles(13);
    gpu_sync();
}
unsafe extern "C" fn psxBios_GPU_cwb() {
    let mut ptr: u32 = psxRegs.gpr[4];
    let mut size: i32 = psxRegs.gpr[5] as i32;
    *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32) =
        *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32)
            & ((1) << 31 | (1) << 26 | (1) << 13);
    *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32) =
        *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32)
            | (GPU_readStatus.map_or(0, |read| read()) & !((1) << 31 | (1) << 26 | (1) << 13));
    loop {
        let previous4 = size;
        size -= 1;
        if previous4 == 0 {
            break;
        }
        if let Some(callback) = GPU_writeData {
            callback(loadRam32(ptr));
        }
        ptr = ptr.wrapping_add(4);
    }
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_GPU_SendPackets() {
    *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32) =
        *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32)
            & ((1) << 31 | (1) << 26 | (1) << 13);
    *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32) =
        *(psxRegs.ptrs.psx_h.offset((0x1814 & 0xffff) as isize) as *mut u32)
            | (GPU_readStatus.map_or(0, |read| read()) & !((1) << 31 | (1) << 26 | (1) << 13));
    if let Some(callback) = GPU_writeStatus {
        callback(0x4000002);
    }
    psxHwWrite32(&raw mut psxRegs, 0x1f8010f4, 0);
    psxHwWrite32(
        &raw mut psxRegs,
        0x1f8010f0,
        psxHwRead32(&raw mut psxRegs, 0x1f8010f0) | 0x800,
    );
    psxHwWrite32(&raw mut psxRegs, 0x1f8010a0, psxRegs.gpr[4]);
    psxHwWrite32(&raw mut psxRegs, 0x1f8010a4, 0);
    psxHwWrite32(&raw mut psxRegs, 0x1f8010a8, 0x10000401);
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_sys_a0_4c() {
    psxHwWrite32(&raw mut psxRegs, 0x1f8010a8, 0x401);
    if let Some(callback) = GPU_writeData {
        callback(0x400000);
    }
    if let Some(callback) = GPU_writeData {
        callback(0x200000);
    }
    if let Some(callback) = GPU_writeData {
        callback(0x100000);
    }
    psxRegs.gpr[2] = 0x1f801814;
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_GPU_GetGPUStatus() {
    psxRegs.gpr[2] = GPU_readStatus.map_or(0, |read| read());
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_LoadExec() {
    let mut header: *mut EXEC = psxm(0xf000) as *mut EXEC;
    let mut s_addr: u32 = 0;
    let mut s_size: u32 = 0;
    s_addr = psxRegs.gpr[5];
    s_size = psxRegs.gpr[6];
    psxRegs.gpr[5] = 0xf000;
    psxBios_Load();
    (*header).S_addr = s_addr;
    (*header).s_size = s_size;
    psxRegs.gpr[4] = 0xf000;
    psxRegs.gpr[5] = 0;
    psxRegs.gpr[6] = 0;
    psxBios_Exec();
}
unsafe extern "C" fn psxBios__bu_init() {
    storeRam32(A_CARD_HLVL_FN as u32, 0);
    storeRam32((A_CARD_HLVL_FN + 4) as u32, 0);
    DeliverEvent(0xf0000011, 0x4);
    DeliverEvent(0xf4000001, 0x4);
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_EnqueueCdIntr_() {
    let mut ram32: *mut u32 = psxRegs.ptrs.psx_m as *mut u32;
    *ram32.offset((0x91d0 / 4) as isize) = 0;
    *ram32.offset((0x91d4 / 4) as isize) = 0xbfc0506c;
    *ram32.offset((0x91d8 / 4) as isize) = 0xbfc04dec;
    psxBios_SysEnqIntRP_(0, 0x91d0);
    *ram32.offset((0x91e0 / 4) as isize) = 0;
    *ram32.offset((0x91e4 / 4) as isize) = 0xbfc050a4;
    *ram32.offset((0x91e8 / 4) as isize) = 0xbfc04fbc;
    psxBios_SysEnqIntRP_(0, 0x91e0);
    use_cycles(31);
}
unsafe extern "C" fn setup_cd_irq_and_events() {
    let mut specs: [u16; 5] = [0x10u16, 0x20u16, 0x40u16, 0x80u16, 0x8000u16];
    let mut i: usize = 0;
    psxBios_EnqueueCdIntr_();
    i = 0;
    while i < core::mem::size_of::<[u16; 5]>().wrapping_div(core::mem::size_of::<u16>()) {
        let mut h: u32 = OpenEvent(0xf0000003, specs[i] as u32, EvMdMARK as u32, 0);
        storeRam32(
            (A_CD_EVENTS as u32).wrapping_add((i as u32).wrapping_mul(4)),
            h,
        );
        EnableEvent(h, 0);
        i = i.wrapping_add(1);
    }
}
unsafe extern "C" fn psxBios_CdReset_() {
    psxRegs.cp0.r[12] &= !0x404_u32;
    cdrom_sync(1);
    cdrWrite0(1);
    cdrWrite2(0x1f);
    cdrom_cmd_and_wait(0xa, &[], 2);
    cdrom_cmd_and_wait(0xe, &[0x80], 1);
    mips_return(1);
    psxHwWrite16(&raw mut psxRegs, 0x1f801070, !4_u32);
    MTC0(&raw mut psxRegs, 12, psxRegs.cp0.r[12] | 0x404);
    DeliverEvent(0xf0000003, 0x20);
}
unsafe extern "C" fn psxBios_CdInit() {
    setup_cd_irq_and_events();
    psxBios_CdReset_();
    mips_return_c(0, (50000 * 11) as u32);
}
unsafe extern "C" fn psxBios_DequeueCdIntr_() {
    psxBios_SysDeqIntRP_(0, 0x91d0);
    psxBios_SysDeqIntRP_(0, 0x91e0);
    use_cycles(16);
}
unsafe extern "C" fn psxBios_CdReset() {
    psxBios_CdReset_();
}
unsafe extern "C" fn psxBios_EnqueueCdIntr() {
    psxBios_EnqueueCdIntr_();
}
unsafe extern "C" fn psxBios_DequeueCdIntr() {
    psxBios_DequeueCdIntr_();
}
unsafe extern "C" fn psxBios_CdRemove() {
    CloseEvent(loadRam32(A_CD_EVENTS as u32));
    CloseEvent(loadRam32((A_CD_EVENTS + 0x4) as u32));
    CloseEvent(loadRam32((A_CD_EVENTS + 0x8) as u32));
    CloseEvent(loadRam32((A_CD_EVENTS + 0xc) as u32));
    CloseEvent(loadRam32((A_CD_EVENTS + 0x10) as u32));
    psxBios_DequeueCdIntr_();
    psxRegs.gpr[4] = 1;
    psxRegs.pc = A_SYSCALL as u32;
    use_cycles(30);
}
unsafe extern "C" fn psxBios_SetConf() {
    setup_tt(psxRegs.gpr[5], psxRegs.gpr[4], psxRegs.gpr[6]);
    psxRegs.cp0.r[12] |= 0x401;
    mips_return_void_c(500);
}
unsafe extern "C" fn psxBios_GetConf() {
    storeRam32(psxRegs.gpr[4], loadRam32(A_CONF_EvCB as u32));
    storeRam32(psxRegs.gpr[5], loadRam32(A_CONF_TCB as u32));
    storeRam32(psxRegs.gpr[6], loadRam32(A_CONF_SP as u32));
    mips_return_void_c(10);
}
unsafe extern "C" fn psxBios_SetMem() {
    let mut new: u32 = *(psxRegs.ptrs.psx_h.offset((0x1060 & 0xffff) as isize) as *mut u32);
    match psxRegs.gpr[4] {
        2 => {
            *(psxRegs.ptrs.psx_h.offset((0x1060 & 0xffff) as isize) as *mut u32) = new;
            *(psxRegs.ptrs.psx_m.offset((0x60 & 0x1fffff) as isize) as *mut u32) = psxRegs.gpr[4];
        }
        8 => {
            *(psxRegs.ptrs.psx_h.offset((0x1060 & 0xffff) as isize) as *mut u32) = new | 0x300;
            *(psxRegs.ptrs.psx_m.offset((0x60 & 0x1fffff) as isize) as *mut u32) = psxRegs.gpr[4];
        }
        _ => {}
    }
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_get_cd_status() {
    psxRegs.gpr[2] = 1;
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_GetSystemInfo() {
    let mut ret: u32 = 0;
    let _ = biosA0n[0xb4];
    match psxRegs.gpr[4] {
        0 | 1 => {
            ret = *(psxRegs.ptrs.psx_r as *mut u32)
                .offset(((0x100 / 4) as u32).wrapping_add(psxRegs.gpr[4]) as isize);
        }
        2 => {
            ret = 0xbfc0012c;
        }
        5 => {
            ret = loadRam32(0x60) << 10;
        }
        _ => {}
    }
    mips_return_c(ret, 20);
}
unsafe extern "C" fn psxBios_SysMalloc() {
    let mut ret: u32 = psxBios_SysMalloc_(psxRegs.gpr[4]);
    mips_return_c(ret, 33);
}
unsafe extern "C" fn psxBios_SetRCnt() {
    psxRegs.gpr[4] &= 0x3;
    if psxRegs.gpr[4] != 3 {
        let mut mode: u32 = 0;
        psxRcntWtarget(psxRegs.gpr[4], psxRegs.gpr[5]);
        if psxRegs.gpr[6] & 0x1000 != 0 {
            mode |= 0x50;
        }
        if psxRegs.gpr[6] & 0x100 != 0 {
            mode |= 0x8;
        }
        if psxRegs.gpr[6] & 0x10 != 0 {
            mode |= 0x1;
        }
        if psxRegs.gpr[4] == 2 {
            if psxRegs.gpr[6] & 0x1 != 0 {
                mode |= 0x200;
            }
        } else if psxRegs.gpr[6] & 0x1 != 0 {
            mode |= 0x100;
        }
        psxRcntWmode(psxRegs.gpr[4], mode);
    }
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_GetRCnt() {
    match psxRegs.gpr[4] & 0x3 {
        0 => {
            psxRegs.gpr[2] = psxRcntRcount0();
        }
        1 => {
            psxRegs.gpr[2] = psxRcntRcount1();
        }
        2 => {
            psxRegs.gpr[2] = psxRcntRcount2();
        }
        3 => {
            psxRegs.gpr[2] = 0;
        }
        _ => {}
    }
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_StartRCnt() {
    psxRegs.gpr[4] &= 0x3;
    if psxRegs.gpr[4] != 3 {
        *(psxRegs.ptrs.psx_h.offset((0x1074 & 0xffff) as isize) as *mut u32) |=
            ((1) << psxRegs.gpr[4].wrapping_add(4)) as u32;
    } else {
        *(psxRegs.ptrs.psx_h.offset((0x1074 & 0xffff) as isize) as *mut u32) |= 0x1;
    }
    psxRegs.gpr[2] = 1;
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_StopRCnt() {
    psxRegs.gpr[4] &= 0x3;
    if psxRegs.gpr[4] != 3 {
        *(psxRegs.ptrs.psx_h.offset((0x1074 & 0xffff) as isize) as *mut u32) &=
            !((1) << psxRegs.gpr[4].wrapping_add(4)) as u32;
    } else {
        *(psxRegs.ptrs.psx_h.offset((0x1074 & 0xffff) as isize) as *mut u32) &= !0x1_u32;
    }
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_ResetRCnt() {
    psxRegs.gpr[4] &= 0x3;
    if psxRegs.gpr[4] != 3 {
        psxRcntWmode(psxRegs.gpr[4], 0);
        psxRcntWtarget(psxRegs.gpr[4], 0);
        psxRcntWcount(psxRegs.gpr[4], 0);
    }
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn DeliverEvent(mut class: u32, mut spec: u32) -> u32 {
    let mut ev: *mut EvCB = core::ptr::null_mut::<EvCB>();
    let mut ev_first: *mut EvCB = loadRam32ptr(A_TT_EvCB as u32) as *mut EvCB;
    let mut evcb_len: u32 = loadRam32((A_TT_EvCB + 4) as u32);
    let mut ret: u32 = loadRam32(A_TT_EvCB as u32).wrapping_add(evcb_len);
    let mut i: u32 = 0;
    let mut lim: u32 = evcb_len.wrapping_div(0x1c);
    let mut cyc: u32 = 0;
    i = 0;
    ev = ev_first;
    while i < lim {
        cyc = cyc.wrapping_add(8);
        if (*ev).status == EvStACTIVE as u32 {
            cyc = cyc.wrapping_add(4);
            if (*ev).class == class {
                cyc = cyc.wrapping_add(4);
                if (*ev).spec == spec {
                    cyc = cyc.wrapping_add(6);
                    ret = (*ev).mode;
                    if ret == EvMdMARK as u32 {
                        (*ev).status = 0x4000;
                    } else {
                        cyc = cyc.wrapping_add(8);
                        if ret == EvMdCALL as u32 {
                            ret = (*ev).fhandler;
                            if ret != 0 {
                                use_cycles(cyc);
                                cyc = 0;
                                psxRegs.gpr[2] = ret;
                                softCall(ret);
                                ret = psxRegs.gpr[2];
                            }
                        }
                    }
                }
            }
        }
        i = i.wrapping_add(1);
        ev = ev.offset(1);
    }
    floodchk = 0;
    use_cycles(cyc.wrapping_add(29));
    ret
}
unsafe extern "C" fn UnDeliverEvent(mut class: u32, mut spec: u32) -> u32 {
    let mut ev: *mut EvCB = loadRam32ptr(A_TT_EvCB as u32) as *mut EvCB;
    let mut evcb_len: u32 = loadRam32((A_TT_EvCB + 4) as u32);
    let mut ret: u32 = loadRam32(A_TT_EvCB as u32).wrapping_add(evcb_len);
    let mut i: u32 = 0;
    let mut lim: u32 = evcb_len.wrapping_div(0x1c);
    i = 0;
    while i < lim {
        use_cycles(8);
        if (*ev).status == EvStALREADY as u32 {
            use_cycles(4);
            if (*ev).class == class {
                use_cycles(4);
                if (*ev).spec == spec {
                    use_cycles(6);
                    if (*ev).mode == EvMdMARK as u32 {
                        (*ev).status = 0x2000;
                    }
                }
            }
        }
        i = i.wrapping_add(1);
        ev = ev.offset(1);
    }
    use_cycles(28);
    ret
}
unsafe extern "C" fn psxBios_DeliverEvent() {
    let mut ret: u32 = 0;
    ret = DeliverEvent(psxRegs.gpr[4], psxRegs.gpr[5]);
    mips_return(ret);
}
unsafe extern "C" fn get_free_EvCB_slot() -> i32 {
    let mut ev: *mut EvCB = loadRam32ptr(A_TT_EvCB as u32) as *mut EvCB;
    let mut i: u32 = 0;
    let mut lim: u32 = loadRam32((A_TT_EvCB + 4) as u32).wrapping_div(0x1c);
    use_cycles(19);
    i = 0;
    while i < lim {
        use_cycles(8);
        if (*ev).status == 0 {
            return i as i32;
        }
        i = i.wrapping_add(1);
        ev = ev.offset(1);
    }
    -1
}
unsafe extern "C" fn OpenEvent(mut class: u32, mut spec: u32, mut mode: u32, mut func: u32) -> u32 {
    let mut ret: u32 = get_free_EvCB_slot() as u32;
    if ret as i32 >= 0 {
        let mut ev: *mut EvCB = (loadRam32ptr(A_TT_EvCB as u32) as *mut EvCB).offset(ret as isize);
        (*ev).class = class;
        (*ev).status = 0x1000;
        (*ev).spec = spec;
        (*ev).mode = mode;
        (*ev).fhandler = func;
        ret |= 0xf1000000;
    }
    ret
}
unsafe extern "C" fn psxBios_OpenEvent() {
    let mut ret: u32 = OpenEvent(
        psxRegs.gpr[4],
        psxRegs.gpr[5],
        psxRegs.gpr[6],
        psxRegs.gpr[7],
    );
    mips_return_c(ret, 36);
}
unsafe extern "C" fn CloseEvent(mut ev: u32) {
    let mut base: u32 = loadRam32(A_TT_EvCB as u32);
    storeRam32(
        base.wrapping_add((ev & 0xffff).wrapping_mul(core::mem::size_of::<EvCB>() as u32))
            .wrapping_add(4),
        EvStUNUSED as u32,
    );
}
unsafe extern "C" fn psxBios_CloseEvent() {
    CloseEvent(psxRegs.gpr[4]);
    mips_return_c(1, 10);
}
unsafe extern "C" fn psxBios_WaitEvent() {
    let mut base: u32 = loadRam32(A_TT_EvCB as u32);
    let mut status: u32 = loadRam32(
        base.wrapping_add(
            (psxRegs.gpr[4] & 0xffff).wrapping_mul(core::mem::size_of::<EvCB>() as u32),
        )
        .wrapping_add(4),
    );
    use_cycles(15);
    if status == EvStALREADY as u32 {
        storeRam32(
            base.wrapping_add(
                (psxRegs.gpr[4] & 0xffff).wrapping_mul(core::mem::size_of::<EvCB>() as u32),
            )
            .wrapping_add(4),
            EvStACTIVE as u32,
        );
        mips_return(1);
        return;
    }
    if status != EvStACTIVE as u32 {
        mips_return_c(0, 2);
        return;
    }
    psxRegs.pc = psxRegs.pc.wrapping_sub(4);
    if psxRegs.next_interupt.wrapping_sub(psxRegs.cycle) as i32 > 0 {
        psxRegs.cycle = psxRegs.next_interupt;
    }
    psxBranchTest(&raw mut psxRegs);
}
unsafe extern "C" fn psxBios_TestEvent() {
    let mut base: u32 = loadRam32(A_TT_EvCB as u32);
    let mut status: u32 = loadRam32(
        base.wrapping_add(
            (psxRegs.gpr[4] & 0xffff).wrapping_mul(core::mem::size_of::<EvCB>() as u32),
        )
        .wrapping_add(4),
    );
    let mut ret: u32 = 0;
    if status == EvStALREADY as u32
        || psxRegs.cycle.wrapping_sub(floodchk) > 16u32.wrapping_mul(1024)
    {
        floodchk = psxRegs.cycle;
    }
    if status == EvStALREADY as u32 {
        storeRam32(
            base.wrapping_add(
                (psxRegs.gpr[4] & 0xffff).wrapping_mul(core::mem::size_of::<EvCB>() as u32),
            )
            .wrapping_add(4),
            EvStACTIVE as u32,
        );
        ret = 1;
    }
    mips_return_c(ret, 15);
}
unsafe extern "C" fn EnableEvent(mut ev: u32, mut _do_log: i32) {
    let mut base: u32 = loadRam32(A_TT_EvCB as u32);
    let mut status: u32 = loadRam32(
        base.wrapping_add((ev & 0xffff).wrapping_mul(core::mem::size_of::<EvCB>() as u32))
            .wrapping_add(4),
    );
    if status != EvStUNUSED as u32 {
        storeRam32(
            base.wrapping_add((ev & 0xffff).wrapping_mul(core::mem::size_of::<EvCB>() as u32))
                .wrapping_add(4),
            EvStACTIVE as u32,
        );
    }
}
unsafe extern "C" fn psxBios_EnableEvent() {
    EnableEvent(psxRegs.gpr[4], 1);
    mips_return_c(1, 15);
}
unsafe extern "C" fn psxBios_DisableEvent() {
    let mut base: u32 = loadRam32(A_TT_EvCB as u32);
    let mut status: u32 = loadRam32(
        base.wrapping_add(
            (psxRegs.gpr[4] & 0xffff).wrapping_mul(core::mem::size_of::<EvCB>() as u32),
        )
        .wrapping_add(4),
    );
    if status != EvStUNUSED as u32 {
        storeRam32(
            base.wrapping_add(
                (psxRegs.gpr[4] & 0xffff).wrapping_mul(core::mem::size_of::<EvCB>() as u32),
            )
            .wrapping_add(4),
            EvStDISABLED as u32,
        );
    }
    mips_return_c(1, 15);
}
unsafe extern "C" fn psxBios_OpenTh() {
    let mut tcb: *mut TCB = loadRam32ptr(A_TT_TCB as u32) as *mut TCB;
    let mut limit: u32 = loadRam32((A_TT_TCB + 4) as u32).wrapping_div(0xc0);
    let mut th: i32 = 0;
    th = 1;
    while (th as u32) < limit {
        if (*tcb.offset(th as isize)).status != 0x4000 {
            break;
        }
        th += 1;
    }
    if th as u32 == limit {
        mips_return_c(0xffffffff, 20);
        return;
    }
    (*tcb.offset(th as isize)).status = 0x4000;
    (*tcb.offset(th as isize)).mode = 0x1000;
    (*tcb.offset(th as isize)).epc = psxRegs.gpr[4];
    (*tcb.offset(th as isize)).reg[30] = psxRegs.gpr[5];
    (*tcb.offset(th as isize)).reg[29] = psxRegs.gpr[5];
    (*tcb.offset(th as isize)).reg[28] = psxRegs.gpr[6];
    mips_return_c(0xff000000u32.wrapping_add(th as u32), 34);
}
unsafe extern "C" fn psxBios_CloseTh() {
    let mut tcb: u32 = loadRam32(A_TT_TCB as u32);
    let mut th: u32 = psxRegs.gpr[4] & 0xffff;
    storeRam32(
        tcb.wrapping_add(th.wrapping_mul(core::mem::size_of::<TCB>() as u32)),
        0x1000,
    );
    mips_return_c(1, 11);
}
unsafe extern "C" fn psxBios_ChangeTh() {
    let mut tcbBase: u32 = loadRam32(A_TT_TCB as u32);
    let mut th: u32 = psxRegs.gpr[4] & 0xffff;
    psxRegs.gpr[4] = 3;
    psxRegs.gpr[5] = tcbBase.wrapping_add(th.wrapping_mul(core::mem::size_of::<TCB>() as u32));
    psxRegs.pc = A_SYSCALL as u32;
    use_cycles(15);
}
unsafe extern "C" fn psxBios_InitPAD() {
    let mut i: u32 = 0;
    let mut ram32: *mut u32 = psxRegs.ptrs.psx_m as *mut u32;
    *ram32.offset((A_PAD_DR_DST / 4) as isize) = 0;
    *ram32.offset((A_PAD_OUTBUF / 4) as isize) = 0;
    *ram32.offset((A_PAD_OUTBUF / 4 + 1) as isize) = 0;
    *ram32.offset((A_PAD_OUT_LEN / 4) as isize) = 0;
    *ram32.offset((A_PAD_OUT_LEN / 4 + 1) as isize) = 0;
    *ram32.offset((A_PAD_INBUF / 4) as isize) = psxRegs.gpr[4];
    *ram32.offset((A_PAD_INBUF / 4 + 1) as isize) = psxRegs.gpr[6];
    *ram32.offset((A_PAD_IN_LEN / 4) as isize) = psxRegs.gpr[5];
    *ram32.offset((A_PAD_IN_LEN / 4 + 1) as isize) = psxRegs.gpr[7];
    i = 0;
    while i < psxRegs.gpr[5] {
        use_cycles(4);
        storeRam8(psxRegs.gpr[4].wrapping_add(i), 0);
        i = i.wrapping_add(1);
    }
    i = 0;
    while i < psxRegs.gpr[7] {
        use_cycles(4);
        storeRam8(psxRegs.gpr[6].wrapping_add(i), 0);
        i = i.wrapping_add(1);
    }
    write_chain(
        ram32.offset((A_PADCRD_CHN_E / 4) as isize),
        0,
        0x49bc,
        0x4a4c,
    );
    *ram32.offset((A_PAD_IRQR_ENA / 4) as isize) = 1;
    mips_return_c(1, 200);
}
unsafe extern "C" fn psxBios_StartPAD() {
    psxBios_SysDeqIntRP_(2, A_PADCRD_CHN_E as u32);
    psxBios_SysEnqIntRP_(2, A_PADCRD_CHN_E as u32);
    psxHwWrite16(&raw mut psxRegs, 0x1f801070, !1_u32);
    psxHwWrite16(
        &raw mut psxRegs,
        0x1f801074,
        *(psxRegs.ptrs.psx_h.offset((0x1074 & 0xffff) as isize) as *mut u32) | 1,
    );
    storeRam32(A_PAD_ACK_VBL as u32, 1);
    storeRam32((A_RCNT_VBL_ACK + ((3) << 2)) as u32, 0);
    psxRegs.cp0.r[12] |= 0x401;
    mips_return_c(1, 300);
}
unsafe extern "C" fn psxBios_StopPAD() {
    storeRam32((A_RCNT_VBL_ACK + ((3) << 2)) as u32, 1);
    psxBios_SysDeqIntRP_(2, A_PADCRD_CHN_E as u32);
    psxRegs.cp0.r[12] |= 0x401;
    mips_return_void_c(200);
}
unsafe extern "C" fn psxBios_PAD_init() {
    let mut ret: u32 = 0;
    if psxRegs.gpr[4] == 0x20000000 || psxRegs.gpr[4] == 0x20000001 {
        let mut dst: u32 = psxRegs.gpr[5];
        psxRegs.gpr[4] = A_PAD_DR_BUF1 as u32;
        psxRegs.gpr[5] = 0x22;
        psxRegs.gpr[6] = A_PAD_DR_BUF2 as u32;
        psxRegs.gpr[7] = 0x22;
        psxBios_InitPAD();
        psxBios_StartPAD();
        storeRam32(A_PAD_DR_DST as u32, dst);
        ret = 2;
    }
    mips_return_c(ret, 100);
}
unsafe extern "C" fn psxBios_PAD_dr_() -> u32 {
    let mut dst: *mut u8 = loadRam32ptr(A_PAD_DR_DST as u32) as *mut u8;
    let mut buf1: *mut u8 = castRam8ptr(A_PAD_DR_BUF1 as u32) as *mut u8;
    let mut buf2: *mut u8 = castRam8ptr(A_PAD_DR_BUF2 as u32) as *mut u8;
    *dst.offset(3) = !0_u8;
    *dst.offset(2) = *dst.offset(3);
    *dst.offset(1) = *dst.offset(2);
    *dst.offset(0) = *dst.offset(1);
    if *buf1.offset(0) as i32 == 0
        && (*buf1.offset(1) as i32 == 0x23 || *buf1.offset(1) as i32 == 0x41)
    {
        *dst.offset(0) = *buf1.offset(3);
        *dst.offset(1) = *buf1.offset(2);
        if *buf1.offset(1) as i32 == 0x23 {
            *dst.offset(0) = (*dst.offset(0) as i32 | 0xc7) as u8;
            *dst.offset(1) = (*dst.offset(1) as i32 | 7) as u8;
            if *buf1.offset(5) as i32 >= 0x10 {
                *dst.offset(0) = (*dst.offset(0) as u32 & !((1) << 6)) as u8;
            }
            if *buf1.offset(6) as i32 >= 0x10 {
                *dst.offset(0) = (*dst.offset(0) as u32 & !((1) << 7)) as u8;
            }
        }
    }
    if *buf2.offset(0) as i32 == 0
        && (*buf2.offset(1) as i32 == 0x23 || *buf2.offset(1) as i32 == 0x41)
    {
        *dst.offset(2) = *buf2.offset(3);
        *dst.offset(3) = *buf2.offset(2);
        if *buf2.offset(1) as i32 == 0x23 {
            *dst.offset(2) = (*dst.offset(2) as i32 | 0xc7) as u8;
            *dst.offset(3) = (*dst.offset(3) as i32 | 7) as u8;
            if *buf2.offset(5) as i32 >= 0x10 {
                *dst.offset(2) = (*dst.offset(2) as u32 & !((1) << 6)) as u8;
            }
            if *buf2.offset(6) as i32 >= 0x10 {
                *dst.offset(2) = (*dst.offset(2) as u32 & !((1) << 7)) as u8;
            }
        }
    }
    use_cycles(55);
    *(dst as *mut u32)
}
unsafe extern "C" fn psxBios_PAD_dr() {
    let mut ret: u32 = psxBios_PAD_dr_();
    mips_return(ret);
}
#[inline(always)]
unsafe extern "C" fn psxBios_ReturnFromException() {
    let tcbPtr: u32 = loadRam32(A_TT_PCB as u32);
    let tcb: *const TCB = loadRam32ptr(tcbPtr) as *const TCB;
    core::ptr::copy_nonoverlapping(
        (*tcb).reg.as_ptr().add(1),
        (&raw mut psxRegs.gpr).cast::<u32>().add(1),
        31,
    );
    psxRegs.gpr[32] = (*tcb).lo;
    psxRegs.gpr[33] = (*tcb).hi;
    let mut sr = (*tcb).sr;
    psxRegs.gpr[26] = (*tcb).epc;
    psxRegs.pc = psxRegs.gpr[26];
    sr = sr & !0xf_u32 | (sr & 0x3c) >> 2;
    MTC0(&raw mut psxRegs, 12, sr);
    use_cycles(53);
    psxBranchTest(&raw mut psxRegs);
}
unsafe extern "C" fn psxBios_ResetEntryInt() {
    storeRam32(A_EEXIT_PTR as u32, A_EEXIT_DEF as u32);
    mips_return_void_c(5);
}
unsafe extern "C" fn psxBios_HookEntryInt() {
    storeRam32(A_EEXIT_PTR as u32, psxRegs.gpr[4]);
    mips_return_void_c(3);
}
unsafe extern "C" fn psxBios_UnDeliverEvent() {
    let mut ret: u32 = 0;
    ret = UnDeliverEvent(psxRegs.gpr[4], psxRegs.gpr[5]);
    mips_return(ret);
}
unsafe extern "C" fn buopen(mut mcd: i32, mut ptr: *mut c_char, mut cfg: *mut c_char) {
    let mut i: i32 = 0;
    let mut mcd_data: *mut c_char = ptr;
    strcpy(
        &raw mut (*(&raw mut FDesc as *mut FileDesc).offset((1 + mcd) as isize)).name
            as *mut c_char,
        (psxm(psxRegs.gpr[4]) as *mut c_char).offset(5),
    );
    FDesc[(1 + mcd) as usize].offset = 0;
    FDesc[(1 + mcd) as usize].mode = psxRegs.gpr[5];
    i = 1;
    while i < 16 {
        let mut fptr: *const c_char = mcd_data.offset((128 * i) as isize);
        if *fptr as i32 & 0xf0 == 0x50
            && strcmp(
                &raw mut (*(&raw mut FDesc as *mut FileDesc).offset((1 + mcd) as isize)).name
                    as *mut c_char,
                fptr.offset(0xa),
            ) == 0
        {
            FDesc[(1 + mcd) as usize].mcfile = i as u32;
            psxRegs.gpr[2] = (1 + mcd) as u32;
            break;
        }
        i += 1;
    }
    if psxRegs.gpr[5] & 0x200 != 0 && psxRegs.gpr[2] == u32::MAX {
        i = 1;
        while i < 16 {
            let mut j: i32 = 0;
            let mut xor: i32 = 0;
            let mut nblk: i32 = (psxRegs.gpr[5] >> 16) as i32;
            let mut pptr: *mut c_char = core::ptr::null_mut::<c_char>();
            let mut fptr2: *mut c_char = core::ptr::null_mut::<c_char>();
            let mut fptr_0: *mut c_char = mcd_data.offset((128 * i) as isize);
            if *fptr_0 as i32 & 0xf0 != 0xa0 {
                i += 1;
            } else {
                FDesc[(1 + mcd) as usize].mcfile = i as u32;
                *fptr_0.offset(0) = 0x51 as c_char;
                *fptr_0.offset(4) = 0 as c_char;
                *fptr_0.offset(5) = (0x20 * nblk) as c_char;
                *fptr_0.offset(6) = 0 as c_char;
                *fptr_0.offset(7) = 0 as c_char;
                strcpy(
                    fptr_0.offset(0xa),
                    &raw mut (*(&raw mut FDesc as *mut FileDesc).offset((1 + mcd) as isize)).name
                        as *mut c_char,
                );
                fptr2 = fptr_0;
                pptr = fptr2;
                j = 2;
                while j <= nblk {
                    let mut k: i32 = 0;
                    i += 1;
                    if i < 16 {
                        fptr2 = fptr2.offset(128);
                        memset(fptr2 as *mut c_void, 0, 128);
                        *fptr2.offset(0) = (if j < nblk { 0x52 } else { 0x53 }) as c_char;
                        *pptr.offset(8) = (i - 1) as c_char;
                        *pptr.offset(9) = 0 as c_char;
                        k = 0;
                        xor = 0;
                        while k < 127 {
                            xor ^= *pptr.offset(k as isize) as i32;
                            k += 1;
                        }
                        *pptr.offset(127) = xor as c_char;
                        pptr = fptr2;
                    }
                    j += 1;
                }
                *pptr.offset(9) = 0xff as c_char;
                *pptr.offset(8) = *pptr.offset(9);
                j = 0;
                xor = 0;
                while j < 127 {
                    xor ^= *pptr.offset(j as isize) as i32;
                    j += 1;
                }
                *pptr.offset(127) = xor as c_char;
                psxRegs.gpr[2] = (1 + mcd) as u32;
                SaveMcd(cfg, ptr, 128, 128 * 15);
                McdFlag[(mcd - 1) as usize] = (McdFlag[(mcd - 1) as usize] as i32 & !(8)) as u8;
                break;
            }
        }
    }
}
unsafe extern "C" fn psxBios_open() {
    let mut pa0: *mut c_void = psxm(psxRegs.gpr[4]) as *mut c_char as *mut c_void;
    psxRegs.gpr[2] = u32::MAX;
    if !pa0.is_null() {
        if strncmp(pa0 as *const c_char, c"bu00".as_ptr(), 4) == 0 {
            buopen(1, Mcd1Data, &raw mut Config.Mcd1 as *mut c_char);
        }
        if strncmp(pa0 as *const c_char, c"bu10".as_ptr(), 4) == 0 {
            buopen(2, Mcd2Data, &raw mut Config.Mcd2 as *mut c_char);
        }
    }
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_lseek() {
    match psxRegs.gpr[6] {
        0 => {
            FDesc[psxRegs.gpr[4] as usize].offset = psxRegs.gpr[5];
            psxRegs.gpr[2] = psxRegs.gpr[5];
        }
        1 => {
            FDesc[psxRegs.gpr[4] as usize].offset = FDesc[psxRegs.gpr[4] as usize]
                .offset
                .wrapping_add(psxRegs.gpr[5]);
            psxRegs.gpr[2] = FDesc[psxRegs.gpr[4] as usize].offset;
        }
        _ => {}
    }
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_read() {
    let mut pa1: *mut c_void = psxm(psxRegs.gpr[5]) as *mut c_char as *mut c_void;
    let mut ret: i32 = -1;
    if !pa1.is_null() && (psxRegs.gpr[4] == 2 || psxRegs.gpr[4] == 3) {
        ret = card_buf_io(
            0,
            psxRegs.gpr[4].wrapping_sub(2) as i32,
            pa1,
            psxRegs.gpr[6],
        );
    }
    mips_return_c(ret as u32, 100);
}
unsafe extern "C" fn psxBios_write() {
    let mut pa1: *mut c_void = psxm(psxRegs.gpr[5]) as *mut c_char as *mut c_void;
    let mut ret: i32 = -1;
    if !pa1.is_null() {
        if psxRegs.gpr[4] == 1 {
            let mut ptr: *mut c_char = pa1 as *mut c_char;
            psxRegs.gpr[2] = psxRegs.gpr[6];
            if Config.PsxStdOut != 0 {
                while psxRegs.gpr[6] > 0 {
                    let previous2 = ptr;
                    ptr = ptr.offset(1);
                    let _ = *previous2;
                    psxRegs.gpr[6] = psxRegs.gpr[6].wrapping_sub(1);
                }
            }
            psxRegs.pc = psxRegs.gpr[31];
            return;
        } else if psxRegs.gpr[4] == 2 || psxRegs.gpr[4] == 3 {
            ret = card_buf_io(
                1,
                psxRegs.gpr[4].wrapping_sub(2) as i32,
                pa1,
                psxRegs.gpr[6],
            );
        }
    }
    mips_return_c(ret as u32, 100);
}
unsafe extern "C" fn psxBios_write_n() {
    if psxRegs.gpr[4] == 1 {
        let mut ptr: u32 = psxRegs.gpr[5];
        let mut len: i32 = psxRegs.gpr[6] as i32;
        loop {
            let previous18 = len;
            len -= 1;
            if previous18 <= 0 {
                break;
            }
            let previous19 = ptr;
            ptr = ptr.wrapping_add(1);
            let _ = psxMemRead8(&raw mut psxRegs, previous19);
        }
    }
}
unsafe extern "C" fn psxBios_putchar_n() {
    let _ = psxRegs.gpr[4];
}
unsafe extern "C" fn psxBios_puts_n() {
    let mut p: *mut c_char = psxm(psxRegs.gpr[4]) as *mut c_char;
    if !p.is_null() {
        let _ = p;
    }
}
unsafe extern "C" fn psxBios_puts() {
    if Config.PsxStdOut != 0 {
        psxBios_puts_n();
    }
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_getchar() {
    let mut c: i32 = 0x7f;
    if Config.PsxStdIn != 0 {
        c = getchar();
    }
    mips_return_c(c as u32, 100);
}
unsafe extern "C" fn psxBios_gets() {
    let mut ret: u32 = 0;
    if Config.PsxStdIn as i32 != 0 && psxRegs.gpr[4] & 0x5f800000 == 0 {
        let mut i: u32 = 0;
        let mut start: u32 = 0;
        let mut c: i32 = 1;
        ret = psxRegs.gpr[4];
        start = ret & 0x1fffff;
        i = start;
        while i < 0x200000 {
            c = getchar() & 0x7f;
            if c == 0 || c == 0x7f || c == 0xa || c == 0xd {
                break;
            }
            if c == 0x8 {
                if i > start {
                    i = i.wrapping_sub(1);
                }
            } else {
                let previous1 = i;
                i = i.wrapping_add(1);
                *psxRegs.ptrs.psx_m.offset(previous1 as isize) = c as u8;
            }
        }
        if i < 0x200000 {
            *psxRegs.ptrs.psx_m.offset(i as isize) = 0;
        }
    }
    mips_return_c(ret, 100);
}
unsafe extern "C" fn psxBios_close() {
    psxRegs.gpr[2] = psxRegs.gpr[4];
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_putchar() {
    if Config.PsxStdOut != 0 {
        psxBios_putchar_n();
    }
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn bufile(mut mcd_data: *const u8, mut dir_: u32) {
    let mut dir: *mut DIRENTRY = psxm(dir_) as *mut DIRENTRY;
    let mut pfile: *const c_char = (&raw mut ffile as *mut c_char).offset(5);
    let mut data: *const u8 = mcd_data;
    let mut i: i32 = 0;
    let mut r#match: i32 = 0;
    let mut blocks: i32 = 1;
    let mut head: u32 = 0;
    psxRegs.gpr[2] = 0;
    if dir.is_null() {
        return;
    }
    while nfile <= 15 && r#match == 0 {
        let mut name: *const c_char = core::ptr::null::<c_char>();
        head = (nfile * 0x40) as u32;
        data = mcd_data.offset((128 * nfile) as isize);
        name = (data as *const c_char).offset(0xa);
        if *data.offset(0) as i32 & 0xf0 == 0x50 && *name.offset(0) != 0 {
            r#match = 1;
            i = 0;
            while i < 20 {
                if *pfile.offset(i as isize) as i32 == *name.offset(i as isize) as i32
                    || *pfile.offset(i as isize) as i32 == '?' as i32
                {
                    (*dir).name[i as usize] = *name.offset(i as isize);
                    if *name.offset(i as isize) == 0 {
                        break;
                    }
                    i += 1;
                } else if *pfile.offset(i as isize) as i32 == '*' as i32 {
                    let mut len: i32 = strlen(name.offset(i as isize)) as i32;
                    if i + len > 20 {
                        len = 20 - i;
                    }
                    memcpy(
                        (&raw mut (*dir).name as *mut c_char).offset(i as isize) as *mut c_void,
                        name.offset(i as isize) as *const c_void,
                        (len + 1) as usize,
                    );
                    i += len;
                    break;
                } else {
                    r#match = 0;
                    break;
                }
            }
        }
        nfile += 1;
    }
    while nfile <= 15 {
        let mut data2: *const u8 = mcd_data.offset((128 * nfile) as isize);
        let mut name_0: *const c_char = (data2 as *const c_char).offset(0xa);
        if *data2.offset(0) as i32 & 0xf0 != 0x50 || *name_0.offset(0) as i32 != 0 {
            break;
        }
        nfile += 1;
        blocks += 1;
    }
    if r#match != 0 {
        (*dir).attr = if i < 20 {
            *data.offset(0) as i32 & 0xf0
        } else {
            0
        };
        (*dir).size = 8192 * blocks;
        (*dir).head = head as i32;
        psxRegs.gpr[2] = dir_;
    }
}
unsafe extern "C" fn psxBios_firstfile() {
    let mut pa0: *mut c_char = psxm(psxRegs.gpr[4]) as *mut c_char;
    psxRegs.gpr[2] = 0;
    if !pa0.is_null() {
        snprintf(
            &raw mut ffile as *mut c_char,
            core::mem::size_of::<[c_char; 64]>(),
            c"%s".as_ptr(),
            pa0,
        );
        if ffile[5] as i32 == 0 {
            strcpy((&raw mut ffile as *mut c_char).offset(5), c"*".as_ptr());
        }
        nfile = 1;
        if strncmp(pa0, c"bu00".as_ptr(), 4) == 0 {
            DeliverEvent(0xf0000011, 0x4);
            bufile(Mcd1Data as *mut u8, psxRegs.gpr[5]);
        } else if strncmp(pa0, c"bu10".as_ptr(), 4) == 0 {
            DeliverEvent(0xf0000011, 0x4);
            bufile(Mcd2Data as *mut u8, psxRegs.gpr[5]);
        }
    }
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_nextfile() {
    psxRegs.gpr[2] = 0;
    if strncmp(&raw mut ffile as *mut c_char, c"bu00".as_ptr(), 4) == 0 {
        bufile(Mcd1Data as *mut u8, psxRegs.gpr[4]);
    } else if strncmp(&raw mut ffile as *mut c_char, c"bu10".as_ptr(), 4) == 0 {
        bufile(Mcd2Data as *mut u8, psxRegs.gpr[4]);
    }
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_rename() {
    let mut pa0: *mut c_void = psxm(psxRegs.gpr[4]) as *mut c_char as *mut c_void;
    let mut pa1: *mut c_void = psxm(psxRegs.gpr[5]) as *mut c_char as *mut c_void;
    let mut ptr: *mut c_char = core::ptr::null_mut::<c_char>();
    let mut i: i32 = 0;
    psxRegs.gpr[2] = 0;
    if !pa0.is_null() && !pa1.is_null() {
        if strncmp(pa0 as *const c_char, c"bu00".as_ptr(), 4) == 0
            && strncmp(pa1 as *const c_char, c"bu00".as_ptr(), 4) == 0
        {
            let mut pa0_0: *mut c_char = psxm(psxRegs.gpr[4]) as *mut c_char;
            let mut pa1_0: *mut c_char = psxm(psxRegs.gpr[5]) as *mut c_char;
            if !pa0_0.is_null() && !pa1_0.is_null() {
                i = 1;
                while i < 16 {
                    let mut namelen: i32 = 0;
                    let mut j: i32 = 0;
                    let mut xor: i32 = 0;
                    ptr = Mcd1Data.offset((128 * i) as isize);
                    if *ptr as i32 & 0xf0 == 0x50 && strcmp(pa0_0.offset(5), ptr.offset(0xa)) == 0 {
                        namelen = strlen(pa1_0.offset(5)) as i32;
                        memcpy(
                            ptr.offset(0xa) as *mut c_void,
                            pa1_0.offset(5) as *const c_void,
                            namelen as usize,
                        );
                        memset(
                            ptr.offset(0xa).offset(namelen as isize) as *mut c_void,
                            0,
                            (0x75 - namelen) as usize,
                        );
                        j = 0;
                        while j < 127 {
                            xor ^= *ptr.offset(j as isize) as i32;
                            j += 1;
                        }
                        *ptr.offset(127) = xor as c_char;
                        SaveMcd(
                            &raw mut Config.Mcd1 as *mut c_char,
                            Mcd1Data,
                            (128 * i + 0xa) as u32,
                            0x76,
                        );
                        psxRegs.gpr[2] = 1;
                        break;
                    }
                    i += 1;
                }
            }
        }
        if strncmp(pa0 as *const c_char, c"bu10".as_ptr(), 4) == 0
            && strncmp(pa1 as *const c_char, c"bu10".as_ptr(), 4) == 0
        {
            let mut pa0_1: *mut c_char = psxm(psxRegs.gpr[4]) as *mut c_char;
            let mut pa1_1: *mut c_char = psxm(psxRegs.gpr[5]) as *mut c_char;
            if !pa0_1.is_null() && !pa1_1.is_null() {
                i = 1;
                while i < 16 {
                    let mut namelen_0: i32 = 0;
                    let mut j_0: i32 = 0;
                    let mut xor_0: i32 = 0;
                    ptr = Mcd2Data.offset((128 * i) as isize);
                    if *ptr as i32 & 0xf0 == 0x50 && strcmp(pa0_1.offset(5), ptr.offset(0xa)) == 0 {
                        namelen_0 = strlen(pa1_1.offset(5)) as i32;
                        memcpy(
                            ptr.offset(0xa) as *mut c_void,
                            pa1_1.offset(5) as *const c_void,
                            namelen_0 as usize,
                        );
                        memset(
                            ptr.offset(0xa).offset(namelen_0 as isize) as *mut c_void,
                            0,
                            (0x75 - namelen_0) as usize,
                        );
                        j_0 = 0;
                        while j_0 < 127 {
                            xor_0 ^= *ptr.offset(j_0 as isize) as i32;
                            j_0 += 1;
                        }
                        *ptr.offset(127) = xor_0 as c_char;
                        SaveMcd(
                            &raw mut Config.Mcd2 as *mut c_char,
                            Mcd2Data,
                            (128 * i + 0xa) as u32,
                            0x76,
                        );
                        psxRegs.gpr[2] = 1;
                        break;
                    }
                    i += 1;
                }
            }
        }
    }
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_delete() {
    let mut pa0: *mut c_void = psxm(psxRegs.gpr[4]) as *mut c_char as *mut c_void;
    let mut ptr: *mut c_char = core::ptr::null_mut::<c_char>();
    let mut i: i32 = 0;
    psxRegs.gpr[2] = 0;
    if !pa0.is_null() {
        if strncmp(pa0 as *const c_char, c"bu00".as_ptr(), 4) == 0 {
            i = 1;
            while i < 16 {
                ptr = Mcd1Data.offset((128 * i) as isize);
                if *ptr as i32 & 0xf0 == 0x50
                    && strcmp(
                        (psxm(psxRegs.gpr[4]) as *mut c_char).offset(5),
                        ptr.offset(0xa),
                    ) == 0
                {
                    *ptr = (*ptr as i32 & 0xf | 0xa0) as c_char;
                    SaveMcd(
                        &raw mut Config.Mcd1 as *mut c_char,
                        Mcd1Data,
                        (128 * i) as u32,
                        1,
                    );
                    psxRegs.gpr[2] = 1;
                    break;
                }
                i += 1;
            }
        }
        if strncmp(pa0 as *const c_char, c"bu10".as_ptr(), 4) == 0 {
            i = 1;
            while i < 16 {
                ptr = Mcd2Data.offset((128 * i) as isize);
                if *ptr as i32 & 0xf0 == 0x50
                    && strcmp(
                        (psxm(psxRegs.gpr[4]) as *mut c_char).offset(5),
                        ptr.offset(0xa),
                    ) == 0
                {
                    *ptr = (*ptr as i32 & 0xf | 0xa0) as c_char;
                    SaveMcd(
                        &raw mut Config.Mcd2 as *mut c_char,
                        Mcd2Data,
                        (128 * i) as u32,
                        1,
                    );
                    psxRegs.gpr[2] = 1;
                    break;
                }
                i += 1;
            }
        }
    }
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_InitCARD() {
    let mut ram8: *mut u8 = psxRegs.ptrs.psx_m;
    let mut ram32: *mut u32 = psxRegs.ptrs.psx_m as *mut u32;
    write_chain(
        ram32.offset((A_PADCRD_CHN_E / 4) as isize),
        0,
        0x49bc,
        0x4a4c,
    );
    *ram8.offset(A_CARD_ISLOT as isize) = 0;
    *ram8.offset(A_CARD_STATUS1 as isize) = 1;
    *ram8.offset(A_CARD_STATUS2 as isize) = 1;
    *ram32.offset((A_PAD_IRQR_ENA / 4) as isize) = psxRegs.gpr[4];
    psxBios_FlushCache();
    mips_return_c(0, (34 + 13 + 15 + 6) as u32);
}
unsafe extern "C" fn psxBios_StartCARD() {
    psxBios_SysDeqIntRP_(2, A_PADCRD_CHN_E as u32);
    psxBios_SysEnqIntRP_(2, A_PADCRD_CHN_E as u32);
    psxHwWrite16(
        &raw mut psxRegs,
        0x1f801074,
        *(psxRegs.ptrs.psx_h.offset((0x1074 & 0xffff) as isize) as *mut u32) | 1,
    );
    storeRam32(A_PAD_ACK_VBL as u32, 1);
    storeRam32((A_RCNT_VBL_ACK + ((3) << 2)) as u32, 0);
    storeRam32(A_CARD_IRQR_ENA as u32, 1);
    psxRegs.cp0.r[12] |= 0x401;
    mips_return_c(1, 200);
}
unsafe extern "C" fn psxBios_StopCARD() {
    storeRam32((A_RCNT_VBL_ACK + ((3) << 2)) as u32, 1);
    psxBios_SysDeqIntRP_(2, A_PADCRD_CHN_E as u32);
    storeRam32(A_CARD_IRQR_ENA as u32, 0);
    psxRegs.cp0.r[12] |= 0x401;
    mips_return_void_c(200);
}
unsafe extern "C" fn card_get_port(mut arg: i32) -> i32 {
    let mut port: i32 = arg;
    if port < 0 {
        port += 0xf;
    }
    port >>= 4;
    port
}
unsafe extern "C" fn psxBios__card_write_sector() {
    let mut pa2: *mut c_void = psxm(psxRegs.gpr[6]) as *mut c_char as *mut c_void;
    let mut port: i32 = 0;
    if psxRegs.gpr[5] > 0x400 {
        psxRegs.gpr[2] = 0;
        psxRegs.pc = psxRegs.gpr[31];
        return;
    }
    port = card_get_port(psxRegs.gpr[4] as i32);
    if !pa2.is_null() && psxRegs.gpr[5] < 0x400 {
        if port == 0 {
            memcpy(
                Mcd1Data.offset(psxRegs.gpr[5].wrapping_mul(128) as isize) as *mut c_void,
                pa2,
                128,
            );
            SaveMcd(
                &raw mut Config.Mcd1 as *mut c_char,
                Mcd1Data,
                psxRegs.gpr[5].wrapping_mul(128),
                128,
            );
            McdFlag[0] = (McdFlag[0] as i32 & !(8)) as u8;
        } else {
            memcpy(
                Mcd2Data.offset(psxRegs.gpr[5].wrapping_mul(128) as isize) as *mut c_void,
                pa2,
                128,
            );
            SaveMcd(
                &raw mut Config.Mcd2 as *mut c_char,
                Mcd2Data,
                psxRegs.gpr[5].wrapping_mul(128),
                128,
            );
            McdFlag[1] = (McdFlag[1] as i32 & !(8)) as u8;
        }
    }
    storeRam32(A_CARD_ACHAN as u32, psxRegs.gpr[4]);
    storeRam8((A_CARD_STATUS1 + port) as u32, 4);
    storeRam32(A_CARD_SCTR_LFT as u32, 1);
    storeRam32(A_CARD_HANDLER as u32, CARD_HARDLER_WRITE as u32);
    psxRegs.gpr[2] = 1;
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios__card_read_sector() {
    let mut pa2: *mut c_void = psxm(psxRegs.gpr[6]) as *mut c_char as *mut c_void;
    let mut port: i32 = 0;
    if psxRegs.gpr[5] > 0x400 {
        psxRegs.gpr[2] = 0;
        psxRegs.pc = psxRegs.gpr[31];
        return;
    }
    port = card_get_port(psxRegs.gpr[4] as i32);
    if !pa2.is_null() && psxRegs.gpr[5] < 0x400 {
        if port == 0 {
            memcpy(
                pa2,
                Mcd1Data.offset(psxRegs.gpr[5].wrapping_mul(128) as isize) as *const c_void,
                128,
            );
        } else {
            memcpy(
                pa2,
                Mcd2Data.offset(psxRegs.gpr[5].wrapping_mul(128) as isize) as *const c_void,
                128,
            );
        }
    }
    storeRam32(A_CARD_ACHAN as u32, psxRegs.gpr[4]);
    storeRam8((A_CARD_STATUS1 + port) as u32, 2);
    storeRam32(A_CARD_SCTR_LFT as u32, 1);
    storeRam32(A_CARD_HANDLER as u32, CARD_HARDLER_READ as u32);
    psxRegs.gpr[2] = 1;
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios__new_card() {
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios__get_error() {
    psxRegs.gpr[2] = 0;
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_Krom2RawAdd() {
    let mut i: i32 = 0;
    let table_8140: [[u32; 2]; 37] = [
        [0x8140, 0],
        [0x8180, 0x762],
        [0x81ad, 0xcc6],
        [0x81b8, 0xca8],
        [0x81c0, 0xf00],
        [0x81c8, 0xd98],
        [0x81cf, 0x10c2],
        [0x81da, 0xe6a],
        [0x81e9, 0x13ce],
        [0x81f0, 0x102c],
        [0x81f8, 0x1590],
        [0x81fc, 0x111c],
        [0x81fd, 0x1626],
        [0x824f, 0x113a],
        [0x8259, 0x20ee],
        [0x8260, 0x1266],
        [0x827a, 0x24cc],
        [0x8281, 0x1572],
        [0x829b, 0x28aa],
        [0x829f, 0x187e],
        [0x82f2, 0x32dc],
        [0x8340, 0x2238],
        [0x837f, 0x4362],
        [0x8380, 0x299a],
        [0x8397, 0x4632],
        [0x839f, 0x2c4c],
        [0x83b7, 0x49f2],
        [0x83bf, 0x2f1c],
        [0x83d7, 0x4db2],
        [0x8440, 0x31ec],
        [0x8461, 0x5dde],
        [0x8470, 0x35ca],
        [0x847f, 0x6162],
        [0x8480, 0x378c],
        [0x8492, 0x639c],
        [0x849f, 0x39a8],
        [0xffff, 0],
    ];
    let table_889f: [[u32; 2]; 33] = [
        [0x889f, 0x3d68],
        [0x8900, 0x40ec],
        [0x897f, 0x4fb0],
        [0x8a00, 0x56f4],
        [0x8a7f, 0x65b8],
        [0x8b00, 0x6cfc],
        [0x8b7f, 0x7bc0],
        [0x8c00, 0x8304],
        [0x8c7f, 0x91c8],
        [0x8d00, 0x990c],
        [0x8d7f, 0xa7d0],
        [0x8e00, 0xaf14],
        [0x8e7f, 0xbdd8],
        [0x8f00, 0xc51c],
        [0x8f7f, 0xd3e0],
        [0x9000, 0xdb24],
        [0x907f, 0xe9e8],
        [0x9100, 0xf12c],
        [0x917f, 0xfff0],
        [0x9200, 0x10734],
        [0x927f, 0x115f8],
        [0x9300, 0x11d3c],
        [0x937f, 0x12c00],
        [0x9400, 0x13344],
        [0x947f, 0x14208],
        [0x9500, 0x1494c],
        [0x957f, 0x15810],
        [0x9600, 0x15f54],
        [0x967f, 0x16e18],
        [0x9700, 0x1755c],
        [0x977f, 0x18420],
        [0x9800, 0x18b64],
        [0xffff, 0],
    ];
    if psxRegs.gpr[4] >= 0x8140 && psxRegs.gpr[4] <= 0x84be {
        while table_8140[i as usize][0] <= psxRegs.gpr[4] {
            i += 1;
        }
        psxRegs.gpr[4] = psxRegs.gpr[4].wrapping_sub(table_8140[(i - 1) as usize][0]);
        psxRegs.gpr[2] = 0xbfc66000u32.wrapping_add(
            psxRegs.gpr[4]
                .wrapping_mul(0x1e)
                .wrapping_add(table_8140[(i - 1) as usize][1]),
        );
    } else if psxRegs.gpr[4] >= 0x889f && psxRegs.gpr[4] <= 0x9872 {
        while table_889f[i as usize][0] <= psxRegs.gpr[4] {
            i += 1;
        }
        psxRegs.gpr[4] = psxRegs.gpr[4].wrapping_sub(table_889f[(i - 1) as usize][0]);
        psxRegs.gpr[2] = 0xbfc66000u32.wrapping_add(
            psxRegs.gpr[4]
                .wrapping_mul(0x1e)
                .wrapping_add(table_889f[(i - 1) as usize][1]),
        );
    } else {
        psxRegs.gpr[2] = 0xffffffff;
    }
    psxRegs.pc = psxRegs.gpr[31];
}
unsafe extern "C" fn psxBios_GetC0Table() {
    mips_return_c(A_C0_TABLE as u32, 3);
}
unsafe extern "C" fn psxBios_GetB0Table() {
    mips_return_c(A_B0_TABLE as u32, 3);
}
unsafe extern "C" fn psxBios__card_chan() {
    let mut ret: u32 = loadRam32(A_CARD_ACHAN as u32);
    mips_return_c(ret, 8);
}
unsafe extern "C" fn psxBios_ChangeClearPad() {
    let mut ret: u32 = 0;
    ret = loadRam32(A_PAD_ACK_VBL as u32);
    storeRam32(A_PAD_ACK_VBL as u32, psxRegs.gpr[4]);
    mips_return_c(ret, 6);
}
unsafe extern "C" fn psxBios__card_status() {
    let mut s: u8 = loadRam8((A_CARD_STATUS1 as u32).wrapping_add(psxRegs.gpr[4]));
    mips_return_c(s as u32, 5);
}
unsafe extern "C" fn psxBios__card_wait() {
    let mut s: u8 = loadRam8((A_CARD_STATUS1 as u32).wrapping_add(psxRegs.gpr[4]));
    mips_return_c(s as u32, 11);
}
unsafe extern "C" fn psxBios__card_info() {
    let mut port: i32 = 0;
    port = card_get_port(psxRegs.gpr[4] as i32);
    if loadRam8((A_CARD_STATUS1 + port) as u32) as i32 & 1 == 0 {
        mips_return(0);
        return;
    }
    storeRam32(A_CARD_ACHAN as u32, psxRegs.gpr[4]);
    storeRam32(
        (A_CARD_HLVL_FN + port * 4) as u32,
        card_hlvl_func::card_hlvl_func_info.0 as i32 as u32,
    );
    storeRam8((A_CARD_STATUS1 + port) as u32, 8);
    storeRam32(A_CARD_HANDLER as u32, CARD_HARDLER_INFO as u32);
    mips_return(1);
}
unsafe extern "C" fn psxBios__card_load_dir() {
    let mut port: i32 = 0;
    port = card_get_port(psxRegs.gpr[4] as i32);
    storeRam32(
        (A_CARD_HLVL_FN + port * 4) as u32,
        card_hlvl_func::card_hlvl_func_load_dir.0 as i32 as u32,
    );
    storeRam32((A_CARD_HLVL_SFN + port * 4) as u32, 1);
    storeRam32(A_CARD_ACHAN as u32, psxRegs.gpr[4]);
    storeRam8((A_CARD_STATUS1 + port) as u32, 2);
    storeRam32(A_CARD_SCTR_LFT as u32, 3);
    storeRam32(A_CARD_HANDLER as u32, CARD_HARDLER_READ as u32);
    mips_return(1);
}
unsafe extern "C" fn card_vint_handler() {
    let mut handler: u32 = 0;
    let mut spec: u32 = 0;
    let mut port: u8 = 0;
    let mut status: u8 = 0;
    let mut finish: i32 = 1;
    if card_io_delay != 0 {
        card_io_delay -= 1;
        return;
    }
    UnDeliverEvent(0xf0000011, 0x4);
    UnDeliverEvent(0xf0000011, 0x8000);
    UnDeliverEvent(0xf0000011, 0x100);
    UnDeliverEvent(0xf0000011, 0x200);
    UnDeliverEvent(0xf0000011, 0x2000);
    port = (loadRam32(A_CARD_ACHAN as u32) >> 4 & 1) as u8;
    status = loadRam8((A_CARD_STATUS1 + port as i32) as u32);
    if status as i32 & 1 != 0 {
        port = (port as i32 ^ 1) as u8;
        status = loadRam8((A_CARD_STATUS1 + port as i32) as u32);
        if status as i32 & 1 != 0 {
            return;
        }
        storeRam32(A_CARD_ACHAN as u32, (port as i32 * 0x10) as u32);
    }
    storeRam8(A_CARD_ISLOT as u32, port);
    handler = loadRam32(A_CARD_HANDLER as u32);
    if handler == 0 {
        return;
    }
    let mut hlvl_func: u32 = 0;
    let mut sectors_left: i32 = 0;
    match handler {
        0x5b64 => {
            if McdDisable[port as usize] != 0 {
                spec = 0x100;
            } else if McdFlag[port as usize] as i32 & 8 != 0 {
                spec = 0x2000;
            } else {
                spec = 4;
            }
            DeliverEvent(0xf4000001, spec);
        }
        0x51f4 | 0x5688 => {
            spec = 4;
            sectors_left = loadRam32(A_CARD_SCTR_LFT as u32).wrapping_sub(1) as i32;
            if sectors_left > 0 {
                storeRam32(A_CARD_SCTR_LFT as u32, sectors_left as u32);
                finish = 0;
            } else {
                storeRam32(A_CARD_SCTR_LFT as u32, 0);
                hlvl_func = loadRam32((A_CARD_HLVL_FN + port as i32 * 4) as u32);
                if hlvl_func != 0 {
                    DeliverEvent(0xf4000001, 4);
                }
            }
        }
        _ => {
            spec = 0x8000;
        }
    }
    if finish != 0 {
        storeRam32((A_CARD_HLVL_FN + port as i32 * 4) as u32, 0);
        storeRam32((A_CARD_HLVL_SFN + port as i32 * 4) as u32, 0);
        storeRam8((A_CARD_STATUS1 + port as i32) as u32, 1);
    }
    DeliverEvent(0xf0000011, spec);
}
unsafe extern "C" fn psxBios_InitRCnt() {
    let mut i: i32;
    psxHwWrite16(
        &raw mut psxRegs,
        0x1f801074,
        *(psxRegs.ptrs.psx_h.offset((0x1074 & 0xffff) as isize) as *mut u32) & !0x71_u32,
    );
    i = 0;
    while i < 3 {
        psxHwWrite16(&raw mut psxRegs, (0x1f801100 + i * 0x10 + 4) as u32, 0);
        psxHwWrite16(&raw mut psxRegs, (0x1f801100 + i * 0x10 + 8) as u32, 0);
        psxHwWrite16(&raw mut psxRegs, (0x1f801100 + i * 0x10) as u32, 0);
        i += 1;
    }
    i = 0;
    while i < 4 {
        psxBios_SysEnqIntRP_(psxRegs.gpr[4], (0x6d58 + i * 0x10) as u32);
        i += 1;
    }
    mips_return_c(0, 9);
}
unsafe extern "C" fn psxBios_InitException() {
    psxBios_SysEnqIntRP_(psxRegs.gpr[4], 0x6da8);
    mips_return_c(0, 9);
}
unsafe extern "C" fn psxBios_SysEnqIntRP_(mut priority: u32, mut chain_eptr: u32) {
    let mut old: u32 = 0;
    let mut base: u32 = loadRam32(A_TT_ExCB as u32);
    old = loadRam32(base.wrapping_add(priority << 3));
    storeRam32(base.wrapping_add(priority << 3), chain_eptr);
    storeRam32(chain_eptr, old);
    mips_return_c(0, 9);
}
unsafe extern "C" fn psxBios_SysEnqIntRP() {
    psxBios_SysEnqIntRP_(psxRegs.gpr[4], psxRegs.gpr[5]);
}
unsafe extern "C" fn psxBios_SysDeqIntRP_(mut priority: u32, mut chain_rm_eptr: u32) {
    let mut ptr: u32 = 0;
    let mut next: u32 = 0;
    let mut base: u32 = loadRam32(A_TT_ExCB as u32);
    let mut lim: u32 = 0;
    let mut ret: u32 = 0;
    ptr = loadRam32(base.wrapping_add(priority << 3));
    if ptr != 0 {
        next = loadRam32(ptr);
        if ptr == chain_rm_eptr {
            storeRam32(base.wrapping_add(priority << 3), next);
            ret = ptr;
            use_cycles(6);
        } else {
            while next != 0 && next != chain_rm_eptr && {
                let previous0 = lim;
                lim = lim.wrapping_add(1);
                previous0 < 100
            } {
                ptr = next;
                next = loadRam32(ptr);
                use_cycles(8);
            }
            if next == chain_rm_eptr {
                next = loadRam32(next);
                storeRam32(ptr, next);
                ret = ptr;
                use_cycles(6);
            }
        }
    }
    mips_return_c(ret, 12);
}
unsafe extern "C" fn psxBios_SysDeqIntRP() {
    psxBios_SysDeqIntRP_(psxRegs.gpr[4], psxRegs.gpr[5]);
}
unsafe extern "C" fn psxBios_get_free_EvCB_slot() {
    let mut ret: i32 = get_free_EvCB_slot();
    mips_return_c(ret as u32, 0);
}
unsafe extern "C" fn psxBios_SysInitMemory_(mut base: u32, mut size: u32) {
    storeRam32(base, 0);
    storeRam32(A_KMALLOC_PTR as u32, base);
    storeRam32(A_KMALLOC_SIZE as u32, size);
    storeRam32(
        A_KMALLOC_END as u32,
        base.wrapping_add(size & !3_u32).wrapping_add(4),
    );
}
unsafe extern "C" fn psxBios_SysMalloc_(mut size: u32) -> u32 {
    let mut ptr: u32 = loadRam32(A_KMALLOC_PTR as u32);
    size = size.wrapping_add(3) & !3_u32;
    storeRam32(A_KMALLOC_PTR as u32, ptr.wrapping_add(4).wrapping_add(size));
    storeRam32(ptr, size);
    ptr.wrapping_add(4)
}
unsafe extern "C" fn psxBios_SysInitMemory() {
    psxBios_SysInitMemory_(psxRegs.gpr[4], psxRegs.gpr[5]);
    mips_return_void_c(12);
}
unsafe extern "C" fn psxBios_ChangeClearRCnt() {
    let mut ret: u32 = 0;
    ret = loadRam32((A_RCNT_VBL_ACK as u32).wrapping_add(psxRegs.gpr[4] << 2));
    storeRam32(
        (A_RCNT_VBL_ACK as u32).wrapping_add(psxRegs.gpr[4] << 2),
        psxRegs.gpr[5],
    );
    mips_return_c(ret, 8);
}
unsafe extern "C" fn psxBios_InitDefInt() {
    psxBios_SysEnqIntRP_(psxRegs.gpr[4], 0x6d98);
    mips_return_c(0, (20 + 6 * 2) as u32);
}
unsafe extern "C" fn psxBios_dummy() {
    mips_return_c(0, 100);
}
#[unsafe(no_mangle)]
pub static mut biosA0: [Option<unsafe extern "C" fn()>; 256] = [None; 256];
#[unsafe(no_mangle)]
// B0 occupies the last 256 slots of C0. The first 128 slots hold C0 calls.
pub static mut biosC0: [Option<unsafe extern "C" fn()>; 384] = [None; 384];
#[unsafe(no_mangle)]
pub static mut biosB0: *mut Option<unsafe extern "C" fn()> = unsafe {
    (&raw mut biosC0)
        .cast::<Option<unsafe extern "C" fn()>>()
        .add(128)
};
unsafe extern "C" fn setup_mips_code() {
    let mut ptr: *mut u32;
    ptr = psxRegs.ptrs.psx_m.offset(A_SYSCALL as isize) as *mut u32;
    *ptr.offset(0) = 0xc;
    *ptr.offset(1) = 0x3e00008;
    *ptr.offset((0x8 / 4) as isize) = 0;
    ptr = psxRegs.ptrs.psx_m.offset(A_EXCEPTION as isize) as *mut u32;
    memset(ptr as *mut c_void, 0, 0xc0);
    *ptr.offset((0x10 / 4) as isize) = 0x8c1a0108;
    *ptr.offset((0x14 / 4) as isize) = 0;
    *ptr.offset((0x18 / 4) as isize) = 0x8f5a0000;
    *ptr.offset((0x1c / 4) as isize) = 0;
    *ptr.offset((0x20 / 4) as isize) = 0x275a0008;
    *ptr.offset((0x24 / 4) as isize) = 0xaf5f007c;
    *ptr.offset((0x28 / 4) as isize) = 0xaf410004;
    *ptr.offset((0x2c / 4) as isize) = 0xaf420008;
    *ptr.offset((0x30 / 4) as isize) = 0xaf43000c;
    *ptr.offset((0x60 / 4) as isize) = 0x40037000;
    *ptr.offset((0x64 / 4) as isize) = 0x40026800;
    *ptr.offset((0x6c / 4) as isize) = 0xaf430080;
    *ptr.offset((0xb0 / 4) as isize) = (0x3b) << 26 | hle_op::hleop_exception.0;
}
static mut chainfns: [ChainEntry; 16] = [
    ChainEntry {
        addr: 0xbfc050a4,
        op: hle_op::hleop_exc0_0_1,
    },
    ChainEntry {
        addr: 0xbfc04fbc,
        op: hle_op::hleop_exc0_0_2,
    },
    ChainEntry {
        addr: 0xbfc0506c,
        op: hle_op::hleop_exc0_1_1,
    },
    ChainEntry {
        addr: 0xbfc04dec,
        op: hle_op::hleop_exc0_1_2,
    },
    ChainEntry {
        addr: 0x1a00,
        op: hle_op::hleop_exc0_2_2,
    },
    ChainEntry {
        addr: 0x19c8,
        op: hle_op::hleop_exc1_0_1,
    },
    ChainEntry {
        addr: 0x18bc,
        op: hle_op::hleop_exc1_0_2,
    },
    ChainEntry {
        addr: 0x1990,
        op: hle_op::hleop_exc1_1_1,
    },
    ChainEntry {
        addr: 0x1858,
        op: hle_op::hleop_exc1_1_2,
    },
    ChainEntry {
        addr: 0x1958,
        op: hle_op::hleop_exc1_2_1,
    },
    ChainEntry {
        addr: 0x17f4,
        op: hle_op::hleop_exc1_2_2,
    },
    ChainEntry {
        addr: 0x1920,
        op: hle_op::hleop_exc1_3_1,
    },
    ChainEntry {
        addr: 0x1794,
        op: hle_op::hleop_exc1_3_2,
    },
    ChainEntry {
        addr: 0x2458,
        op: hle_op::hleop_exc3_0_2,
    },
    ChainEntry {
        addr: 0x49bc,
        op: hle_op::hleop_exc_padcard1,
    },
    ChainEntry {
        addr: 0x4a4c,
        op: hle_op::hleop_exc_padcard2,
    },
];
unsafe extern "C" fn chain_hle_op(mut handler: u32) -> i32 {
    let mut i: usize = 0;
    i = 0;
    while i < core::mem::size_of::<[ChainEntry; 16]>()
        .wrapping_div(core::mem::size_of::<ChainEntry>())
    {
        if chainfns[i].addr == handler {
            return chainfns[i].op.0 as i32;
        }
        i = i.wrapping_add(1);
    }
    hle_op::hleop_dummy.0 as i32
}
unsafe extern "C" fn write_chain(
    mut d: *mut u32,
    mut next: u32,
    mut handler1: u32,
    mut handler2: u32,
) {
    *d.offset(0) = next;
    *d.offset(1) = handler1;
    *d.offset(2) = handler2;
    if handler1 != 0 {
        *(psxm(handler1) as *mut u32) = (0x3b) << 26 | chain_hle_op(handler1) as u32;
    }
    if handler2 != 0 {
        *(psxm(handler2) as *mut u32) = (0x3b) << 26 | chain_hle_op(handler2) as u32;
    }
}
unsafe extern "C" fn setup_tt(mut tcb_cnt: u32, mut evcb_cnt: u32, mut stack: u32) {
    let mut ram32: *mut u32 = psxRegs.ptrs.psx_m as *mut u32;
    let mut s_excb: u32 = 0x20;
    let mut s_evcb: u32 = 0;
    let mut s_pcb: u32 = 4;
    let mut s_tcb: u32 = 0;
    let mut p_excb: u32 = 0;
    let mut p_evcb: u32 = 0;
    let mut p_pcb: u32 = 0;
    let mut p_tcb: u32 = 0;
    let mut i: u32 = 0;
    if tcb_cnt > 1024 {
        tcb_cnt = 1024;
    }
    if evcb_cnt > 1024 {
        evcb_cnt = 1024;
    }
    s_evcb = 0x1cu32.wrapping_mul(evcb_cnt);
    s_tcb = 0xc0u32.wrapping_mul(tcb_cnt);
    memset(
        ram32.offset((0xe000 / 4) as isize) as *mut c_void,
        0,
        (s_excb as usize)
            .wrapping_add(s_evcb as usize)
            .wrapping_add(s_pcb as usize)
            .wrapping_add(s_tcb as usize)
            .wrapping_add((5 * 4) as usize),
    );
    psxBios_SysInitMemory_(0xa000e000, 0x2000);
    p_excb = psxBios_SysMalloc_(s_excb);
    p_evcb = psxBios_SysMalloc_(s_evcb);
    p_pcb = psxBios_SysMalloc_(s_pcb);
    p_tcb = psxBios_SysMalloc_(s_tcb);
    *ram32.offset((0x100 / 4) as isize) = p_excb;
    *ram32.offset((0x104 / 4) as isize) = s_excb;
    *ram32.offset((0x108 / 4) as isize) = p_pcb;
    *ram32.offset((0x10c / 4) as isize) = s_pcb;
    *ram32.offset((0x110 / 4) as isize) = p_tcb;
    *ram32.offset((0x114 / 4) as isize) = s_tcb;
    *ram32.offset((0x120 / 4) as isize) = p_evcb;
    *ram32.offset((0x124 / 4) as isize) = s_evcb;
    *ram32.offset((0x140 / 4) as isize) = 0x8648;
    *ram32.offset((0x144 / 4) as isize) = 0x2c0;
    *ram32.offset((0x150 / 4) as isize) = 0x6ee0;
    *ram32.offset((0x154 / 4) as isize) = 0x320;
    storeRam32(p_excb, 0);
    storeRam32(p_excb.wrapping_add((2 * 4) as u32), 0x6d88);
    storeRam32(p_excb.wrapping_add((4 * 4) as u32), 0);
    storeRam32(p_excb.wrapping_add((6 * 4) as u32), 0x6d98);
    storeRam32(p_pcb, p_tcb);
    storeRam32(p_tcb, 0x4000);
    i = 1;
    while i < tcb_cnt {
        storeRam32(
            p_tcb.wrapping_add((core::mem::size_of::<TCB>() as u32).wrapping_mul(i)),
            0x1000,
        );
        i = i.wrapping_add(1);
    }
    psxBios_SysEnqIntRP_(0, 0x6da8);
    setup_cd_irq_and_events();
    storeRam32(A_CONF_EvCB as u32, evcb_cnt);
    storeRam32(A_CONF_TCB as u32, tcb_cnt);
    storeRam32(A_CONF_SP as u32, stack);
}
static mut gpu_ctl_def: [u32; 8] = [
    0, 0x1000000, 0x3000000, 0x4000000, 0x5000800, 0x6c60260, 0x703fc10, 0x8000027,
];
static mut gpu_data_def: [u32; 12] = [
    0xe100360b, 0xe2000000, 0xe3000800, 0xe4077e7f, 0xe5001000, 0xe6000000, 0x2000000, 0,
    0x10003ff, 0x2000000, 0x1000000, 0x10003ff,
];
static mut spu_config: [u16; 64] = [
    0x3fffu16, 0x37efu16, 0x5ebcu16, 0x5ebcu16, 0u16, 0u16, 0xffffu16, 0xffu16, 0u16, 0u16, 0u16,
    0u16, 0xffffu16, 0xffu16, 0u16, 0u16, 0u16, 0xe128u16, 0u16, 0x200u16, 0xf0f0u16, 0xc085u16,
    0x4u16, 0u16, 0u16, 0u16, 0u16, 0u16, 0u16, 0u16, 0u16, 0u16, 0x33du16, 0x231u16, 0x7e00u16,
    0x5000u16, 0xb400u16, 0xb000u16, 0x4c00u16, 0xb000u16, 0x6000u16, 0x5400u16, 0x1ed6u16,
    0x1a31u16, 0x1d14u16, 0x183bu16, 0x1bc2u16, 0x16b2u16, 0x1a32u16, 0x15efu16, 0x15eeu16,
    0x1055u16, 0x1334u16, 0xf2du16, 0x11f6u16, 0xc5du16, 0x1056u16, 0xae1u16, 0xae0u16, 0x7a2u16,
    0x464u16, 0x232u16, 0x8000u16, 0x8000u16,
];
unsafe extern "C" fn spu_clear_mem(mut addr: u32, mut size: u32) {
    let mut buf: [u16; 8192] = [0; 8192];
    let mut i: u32 = 0;
    if let Some(callback) = SPU_writeRegister {
        callback(
            0x1f801da6 as core::ffi::c_ulong,
            (addr >> 3) as u16,
            psxRegs.cycle,
        );
    }
    if let Some(callback) = SPU_writeRegister {
        callback(0x1f801dac as core::ffi::c_ulong, 4u16, psxRegs.cycle);
    }
    memset(
        &raw mut buf as *mut u16 as *mut c_void,
        0,
        core::mem::size_of::<[u16; 8192]>(),
    );
    i = 0;
    while i < size {
        let mut left: u32 = size.wrapping_sub(i);
        if left > core::mem::size_of::<[u16; 8192]>() as u32 {
            left = core::mem::size_of::<[u16; 8192]>() as u32;
        }
        if let Some(callback) = SPU_writeDMAMem {
            callback(
                &raw mut buf as *mut u16,
                left.wrapping_div(2) as i32,
                psxRegs.cycle,
            );
        }
        i = i.wrapping_add(core::mem::size_of::<[u16; 8192]>() as u32) as u32;
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxBiosSetupBootState() {
    let mut hle: u8 = Config.HLE;
    let mut hw: *mut u32 = psxRegs.ptrs.psx_h as *mut u32;
    let mut i: i32 = 0;
    if hle != 0 {
        psxRegs.gpr[2] = 1;
        psxRegs.gpr[3] = 4;
        psxRegs.gpr[4] = 1;
        psxRegs.gpr[7] = 0;
        psxRegs.gpr[6] = psxRegs.gpr[7];
        psxRegs.gpr[7] = 0x2a;
        psxRegs.gpr[10] = 0x2d;
        psxRegs.gpr[12] = 0x23;
        psxRegs.gpr[13] = 0x2b;
        psxRegs.gpr[14] = 0xa0010000;
        psxRegs.gpr[16] = 0xa000b870;
        psxRegs.gpr[26] = 0xbfc0d968;
        psxRegs.gpr[27] = 0xf1c;
        psxRegs.gpr[31] = 0xf0001234;
        psxRegs.cp0.r[13] = 0x20;
        psxRegs.cp0.r[14] = 0xbfc0d964;
        *hw.offset((0x1000 / 4) as isize) = 0x1f000000;
        *hw.offset((0x1004 / 4) as isize) = 0x1f802000;
        *hw.offset((0x1008 / 4) as isize) = 0x13243f;
        *hw.offset((0x100c / 4) as isize) = 0x3022;
        *hw.offset((0x1010 / 4) as isize) = 0x13243f;
        *hw.offset((0x1014 / 4) as isize) = 0x200931e1;
        *hw.offset((0x1018 / 4) as isize) = 0x20943;
        *hw.offset((0x101c / 4) as isize) = 0x70777;
        *hw.offset((0x1020 / 4) as isize) = 0x132c;
        *hw.offset((0x1060 / 4) as isize) = 0xb88;
        *hw.offset((0x1070 / 4) as isize) = 0x1;
        *hw.offset((0x1074 / 4) as isize) = 0xc;
        *hw.offset((0x2040 / 4) as isize) = 0x900;
    }
    *hw.offset((0x10a0 / 4) as isize) = 0xffffff;
    *hw.offset((0x10a8 / 4) as isize) = 0x401;
    *hw.offset((0x10b0 / 4) as isize) = 0x8b000;
    *hw.offset((0x10b4 / 4) as isize) = 0x10200;
    *hw.offset((0x10e0 / 4) as isize) = 0xeccf4;
    *hw.offset((0x10e4 / 4) as isize) = 0x400;
    *hw.offset((0x10e8 / 4) as isize) = 0x2;
    *hw.offset((0x10f0 / 4) as isize) = 0x9099;
    *hw.offset((0x10f4 / 4) as isize) = 0x8c8c0000;
    if hle != 0 {
        psxRcntWmode(0, 0);
        psxRcntWmode(1, 0);
        psxRcntWmode(2, 0);
    }
    i = 0;
    while (i as usize) < core::mem::size_of::<[u32; 8]>().wrapping_div(core::mem::size_of::<u32>())
    {
        if let Some(callback) = GPU_writeStatus {
            callback(gpu_ctl_def[i as usize]);
        }
        i += 1;
    }
    i = 0;
    while (i as usize) < core::mem::size_of::<[u32; 12]>().wrapping_div(core::mem::size_of::<u32>())
    {
        if let Some(callback) = GPU_writeData {
            callback(gpu_data_def[i as usize]);
        }
        i += 1;
    }
    spu_clear_mem(0x1000, (0x4490 - 0x1000 + 0x10) as u32);
    let mut flags: u16 = 0x300u16;
    if let Some(callback) = SPU_writeRegister {
        callback(
            0x1f801da6 as core::ffi::c_ulong,
            (0x4490 >> 3) as u16,
            psxRegs.cycle,
        );
    }
    if let Some(callback) = SPU_writeDMAMem {
        callback(&raw mut flags, 1, psxRegs.cycle);
    }
    spu_clear_mem(
        ((spu_config[(0x22 / 2) as usize] as i32) << 3) as u32,
        (0x80000 - ((spu_config[(0x22 / 2) as usize] as i32) << 3)) as u32,
    );
    i = 0x1f801d80;
    while (i as usize) < core::mem::size_of::<[u16; 64]>().wrapping_div(core::mem::size_of::<u16>())
    {
        if let Some(callback) = SPU_writeRegister {
            callback(
                (0x1f801d80 + i * 2) as core::ffi::c_ulong,
                spu_config[i as usize],
                psxRegs.cycle,
            );
        }
        i += 1;
    }
    i = 0;
    while i < 24 {
        if let Some(callback) = SPU_writeRegister {
            callback(
                (0x1f801c06 + i * 0x10) as core::ffi::c_ulong,
                (0x1000 >> 3) as u16,
                psxRegs.cycle,
            );
        }
        if let Some(callback) = SPU_writeRegister {
            callback(
                (0x1f801c0e + i * 0x10) as core::ffi::c_ulong,
                (0x1a60 >> 3) as u16,
                psxRegs.cycle,
            );
        }
        i += 1;
    }
}
// Shinonome 14-dot JIS fonts. See core/libpcsxcore/sjisfont.h for attribution.
const font_8140: &[u8; 4748] = include_bytes!("font_8140.zlib");
const font_889f: &[u8; 50671] = include_bytes!("font_889f.zlib");
#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxBiosSetupStdio() {
    let mut out: i32 = Config.PsxStdOut as i32;
    let mut r#in: i32 = Config.PsxStdIn as i32;
    if Config.HLE != 0 {
        psxRegs.bios_funcs_hooked = 0;
        return;
    }
    biosC0[0xb5] = if out != 0 {
        Some(psxBios_write_n)
    } else {
        None
    };
    biosA0[0x3] = biosC0[0xb5];
    biosC0[0xbd] = if out != 0 {
        Some(psxBios_putchar_n)
    } else {
        None
    };
    biosA0[0x3c] = biosC0[0xbd];
    biosC0[0xbf] = if out != 0 { Some(psxBios_puts_n) } else { None };
    biosA0[0x3e] = biosC0[0xbf];
    biosC0[0xbc] = if r#in != 0 {
        Some(psxBios_getchar)
    } else {
        None
    };
    biosA0[0x3b] = biosC0[0xbc];
    biosC0[0xbe] = if r#in != 0 { Some(psxBios_gets) } else { None };
    biosA0[0x3d] = biosC0[0xbe];
    if out != 0 && r#in != 0 {
        biosA0[0x3a] = Some(psxBios__exit);
    }
    psxRegs.bios_funcs_hooked = (out != 0 || r#in != 0) as i32 as u8;
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxBiosResetTables() {
    memset(
        &raw mut biosA0 as *mut Option<unsafe extern "C" fn()> as *mut c_void,
        0,
        core::mem::size_of::<[Option<unsafe extern "C" fn()>; 256]>(),
    );
    memset(
        &raw mut biosC0 as *mut Option<unsafe extern "C" fn()> as *mut c_void,
        0,
        core::mem::size_of::<[Option<unsafe extern "C" fn()>; 384]>(),
    );
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxBiosInit() {
    let mut ptr: *mut u32;
    let ram32: *mut u32;
    let rom32: *mut u32;
    let romc: *mut c_char;
    let mut i: i32 = 0;
    let mut len: uLongf;
    psxRegs.bios_branch_check = !0_u32;
    psxBiosResetTables();
    psxBiosSetupStdio();
    if Config.HLE == 0 {
        let mut verstr: [c_char; 37] = [0; 37];
        rom32 = psxRegs.ptrs.psx_r as *mut u32;
        memcpy(
            &raw mut verstr as *mut c_char as *mut c_void,
            psxRegs.ptrs.psx_r.offset(0x12c) as *const c_void,
            0x24,
        );
        verstr[0x24] = 0 as c_char;
        let _ = (&raw mut verstr, *rom32.offset((0x100 / 4) as isize));
        return;
    }
    memset(psxRegs.ptrs.psx_m as *mut c_void, 0, 0x200000);
    i = 0;
    while i < 256 {
        if biosA0[i as usize].is_none() {
            biosA0[i as usize] = Some(psxBios_dummy);
        }
        if (biosC0[128 + i as usize]).is_none() {
            biosC0[128 + i as usize] = Some(psxBios_dummy);
        }
        if biosC0[i as usize].is_none() {
            biosC0[i as usize] = Some(psxBios_dummy);
        }
        i += 1;
    }
    biosA0[0] = Some(psxBios_open);
    biosA0[0x1] = Some(psxBios_lseek);
    biosA0[0x2] = Some(psxBios_read);
    biosA0[0x3] = Some(psxBios_write);
    biosA0[0x4] = Some(psxBios_close);
    biosA0[0x8] = Some(psxBios_getc);
    biosA0[0x9] = Some(psxBios_putc);
    biosA0[0xa] = Some(psxBios_todigit);
    biosA0[0xc] = Some(psxBios_strtoul);
    biosA0[0xd] = Some(psxBios_strtol);
    biosA0[0xe] = Some(psxBios_abs);
    biosA0[0xf] = Some(psxBios_labs);
    biosA0[0x10] = Some(psxBios_atoi);
    biosA0[0x11] = Some(psxBios_atol);
    biosA0[0x13] = Some(psxBios_setjmp);
    biosA0[0x14] = Some(psxBios_longjmp);
    biosA0[0x15] = Some(psxBios_strcat);
    biosA0[0x16] = Some(psxBios_strncat);
    biosA0[0x17] = Some(psxBios_strcmp);
    biosA0[0x18] = Some(psxBios_strncmp);
    biosA0[0x19] = Some(psxBios_strcpy);
    biosA0[0x1a] = Some(psxBios_strncpy);
    biosA0[0x1b] = Some(psxBios_strlen);
    biosA0[0x1c] = Some(psxBios_index);
    biosA0[0x1d] = Some(psxBios_rindex);
    biosA0[0x1e] = Some(psxBios_strchr);
    biosA0[0x1f] = Some(psxBios_strrchr);
    biosA0[0x20] = Some(psxBios_strpbrk);
    biosA0[0x21] = Some(psxBios_strspn);
    biosA0[0x22] = Some(psxBios_strcspn);
    biosA0[0x23] = Some(psxBios_strtok);
    biosA0[0x24] = Some(psxBios_strstr);
    biosA0[0x25] = Some(psxBios_toupper);
    biosA0[0x26] = Some(psxBios_tolower);
    biosA0[0x27] = Some(psxBios_bcopy);
    biosA0[0x28] = Some(psxBios_bzero);
    biosA0[0x29] = Some(psxBios_bcmp);
    biosA0[0x2a] = Some(psxBios_memcpy);
    biosA0[0x2b] = Some(psxBios_memset);
    biosA0[0x2c] = Some(psxBios_memmove);
    biosA0[0x2d] = Some(psxBios_memcmp);
    biosA0[0x2e] = Some(psxBios_memchr);
    biosA0[0x2f] = Some(psxBios_rand);
    biosA0[0x30] = Some(psxBios_srand);
    biosA0[0x31] = Some(psxBios_qsort);
    biosA0[0x33] = Some(psxBios_malloc);
    biosA0[0x34] = Some(psxBios_free);
    biosA0[0x37] = Some(psxBios_calloc);
    biosA0[0x38] = Some(psxBios_realloc);
    biosA0[0x39] = Some(psxBios_InitHeap);
    biosA0[0x3a] = Some(psxBios__exit);
    biosA0[0x3b] = Some(psxBios_getchar);
    biosA0[0x3c] = Some(psxBios_putchar);
    biosA0[0x3d] = Some(psxBios_gets);
    biosA0[0x3e] = Some(psxBios_puts);
    biosA0[0x3f] = Some(psxBios_printf);
    biosA0[0x40] = Some(psxBios_SystemErrorUnresolvedException);
    biosA0[0x41] = Some(psxBios_LoadHeader);
    biosA0[0x42] = Some(psxBios_Load);
    biosA0[0x43] = Some(psxBios_Exec);
    biosA0[0x44] = Some(psxBios_FlushCache);
    biosA0[0x46] = Some(psxBios_GPU_dw);
    biosA0[0x47] = Some(psxBios_mem2vram);
    biosA0[0x48] = Some(psxBios_SendGPU);
    biosA0[0x49] = Some(psxBios_GPU_cw);
    biosA0[0x4a] = Some(psxBios_GPU_cwb);
    biosA0[0x4b] = Some(psxBios_GPU_SendPackets);
    biosA0[0x4c] = Some(psxBios_sys_a0_4c);
    biosA0[0x4d] = Some(psxBios_GPU_GetGPUStatus);
    biosA0[0x51] = Some(psxBios_LoadExec);
    biosA0[0x54] = Some(psxBios_CdInit);
    biosA0[0x55] = Some(psxBios__bu_init);
    biosA0[0x56] = Some(psxBios_CdRemove);
    biosA0[0x70] = Some(psxBios__bu_init);
    biosA0[0x71] = Some(psxBios_CdInit);
    biosA0[0x72] = Some(psxBios_CdRemove);
    biosA0[0x90] = Some(hleExc0_1_2);
    biosA0[0x91] = Some(hleExc0_0_2);
    biosA0[0x92] = Some(hleExc0_1_1);
    biosA0[0x93] = Some(hleExc0_0_1);
    biosA0[0x95] = Some(psxBios_CdReset);
    biosA0[0x9c] = Some(psxBios_SetConf);
    biosA0[0x9d] = Some(psxBios_GetConf);
    biosA0[0x9f] = Some(psxBios_SetMem);
    biosA0[0xa2] = Some(psxBios_EnqueueCdIntr);
    biosA0[0xa3] = Some(psxBios_DequeueCdIntr);
    biosA0[0xa6] = Some(psxBios_get_cd_status);
    biosA0[0xab] = Some(psxBios__card_info);
    biosA0[0xac] = Some(psxBios__card_load_dir);
    biosA0[0xb4] = Some(psxBios_GetSystemInfo);
    *biosB0.offset(0) = Some(psxBios_SysMalloc);
    biosC0[0x82] = Some(psxBios_SetRCnt);
    biosC0[0x83] = Some(psxBios_GetRCnt);
    biosC0[0x84] = Some(psxBios_StartRCnt);
    biosC0[0x85] = Some(psxBios_StopRCnt);
    biosC0[0x86] = Some(psxBios_ResetRCnt);
    biosC0[0x87] = Some(psxBios_DeliverEvent);
    biosC0[0x88] = Some(psxBios_OpenEvent);
    biosC0[0x89] = Some(psxBios_CloseEvent);
    biosC0[0x8a] = Some(psxBios_WaitEvent);
    biosC0[0x8b] = Some(psxBios_TestEvent);
    biosC0[0x8c] = Some(psxBios_EnableEvent);
    biosC0[0x8d] = Some(psxBios_DisableEvent);
    biosC0[0x8e] = Some(psxBios_OpenTh);
    biosC0[0x8f] = Some(psxBios_CloseTh);
    biosC0[0x90] = Some(psxBios_ChangeTh);
    biosC0[0x92] = Some(psxBios_InitPAD);
    biosC0[0x93] = Some(psxBios_StartPAD);
    biosC0[0x94] = Some(psxBios_StopPAD);
    biosC0[0x95] = Some(psxBios_PAD_init);
    biosC0[0x96] = Some(psxBios_PAD_dr);
    biosC0[0x97] = Some(psxBios_ReturnFromException);
    biosC0[0x98] = Some(psxBios_ResetEntryInt);
    biosC0[0x99] = Some(psxBios_HookEntryInt);
    biosC0[0xa0] = Some(psxBios_UnDeliverEvent);
    biosC0[0xb2] = Some(psxBios_open);
    biosC0[0xb3] = Some(psxBios_lseek);
    biosC0[0xb4] = Some(psxBios_read);
    biosC0[0xb5] = Some(psxBios_write);
    biosC0[0xb6] = Some(psxBios_close);
    biosC0[0xba] = Some(psxBios_getc);
    biosC0[0xbb] = Some(psxBios_putc);
    biosC0[0xbc] = Some(psxBios_getchar);
    biosC0[0xbd] = Some(psxBios_putchar);
    biosC0[0xbe] = Some(psxBios_gets);
    biosC0[0xbf] = Some(psxBios_puts);
    biosC0[0xc0] = Some(psxBios_cd);
    biosC0[0xc1] = Some(psxBios_format);
    biosC0[0xc2] = Some(psxBios_firstfile);
    biosC0[0xc3] = Some(psxBios_nextfile);
    biosC0[0xc4] = Some(psxBios_rename);
    biosC0[0xc5] = Some(psxBios_delete);
    biosC0[0xca] = Some(psxBios_InitCARD);
    biosC0[0xcb] = Some(psxBios_StartCARD);
    biosC0[0xcc] = Some(psxBios_StopCARD);
    biosC0[0xce] = Some(psxBios__card_write_sector);
    biosC0[0xcf] = Some(psxBios__card_read_sector);
    biosC0[0xd0] = Some(psxBios__new_card);
    biosC0[0xd1] = Some(psxBios_Krom2RawAdd);
    biosC0[0xd5] = Some(psxBios__get_error);
    biosC0[0xd6] = Some(psxBios_GetC0Table);
    biosC0[0xd7] = Some(psxBios_GetB0Table);
    biosC0[0xd8] = Some(psxBios__card_chan);
    biosC0[0xdb] = Some(psxBios_ChangeClearPad);
    biosC0[0xdc] = Some(psxBios__card_status);
    biosC0[0xdd] = Some(psxBios__card_wait);
    biosC0[0] = Some(psxBios_InitRCnt);
    biosC0[0x1] = Some(psxBios_InitException);
    biosC0[0x2] = Some(psxBios_SysEnqIntRP);
    biosC0[0x3] = Some(psxBios_SysDeqIntRP);
    biosC0[0x4] = Some(psxBios_get_free_EvCB_slot);
    biosC0[0x8] = Some(psxBios_SysInitMemory);
    biosC0[0xa] = Some(psxBios_ChangeClearRCnt);
    biosC0[0xc] = Some(psxBios_InitDefInt);
    memset(
        &raw mut FDesc as *mut FileDesc as *mut c_void,
        0,
        core::mem::size_of::<[FileDesc; 32]>(),
    );
    memset(
        &raw mut cdir as *mut c_char as *mut c_void,
        0,
        core::mem::size_of::<[c_char; 72]>(),
    );
    floodchk = 0;
    rom32 = psxRegs.ptrs.psx_r as *mut u32;
    *rom32.offset((0x100 / 4) as isize) = 0x19951204;
    *rom32.offset((0x104 / 4) as isize) = 3;
    romc = psxRegs.ptrs.psx_r as *mut c_char;
    strcpy(romc.offset(0x108), c"PCSX authors".as_ptr());
    strcpy(romc.offset(0x12c), c"CEX-3000 PCSX HLE".as_ptr());
    strcpy(
        romc.offset(0x7ff32),
        c"System ROM Version 2.2 12/04/95 A".as_ptr(),
    );
    strcpy(romc.offset(0x7ff54), c"GPL-2.0-or-later".as_ptr());
    len = (0x80000 - 0x66000) as uLongf;
    mz_uncompress(
        romc.offset(0x66000) as *mut u8,
        &raw mut len,
        font_8140.as_ptr(),
        font_8140.len() as mz_ulong,
    );
    len = (0x80000 - 0x69d68) as uLongf;
    mz_uncompress(
        romc.offset(0x69d68) as *mut u8,
        &raw mut len,
        font_889f.as_ptr(),
        font_889f.len() as mz_ulong,
    );
    *rom32.offset(0) = (0x3b) << 26 | hle_op::hleop_dummy.0;
    *rom32.offset((0x180 / 4) as isize) = (0x3b) << 26 | hle_op::hleop_dummy.0;
    *rom32.offset((0x3fffc / 4) as isize) = (0x3b) << 26 | hle_op::hleop_dummy.0;
    *rom32.offset((0x65ffc / 4) as isize) = (0x3b) << 26 | hle_op::hleop_dummy.0;
    *rom32.offset((0x7ff2c / 4) as isize) = (0x3b) << 26 | hle_op::hleop_dummy.0;
    ram32 = psxRegs.ptrs.psx_m as *mut u32;
    *ram32.offset(0) = 0x3;
    *ram32.offset(1) = (0x275a0000 + 0xc80) as u32;
    *ram32.offset((0x8 / 4) as isize) = 0x3400008;
    *ram32.offset((0xc / 4) as isize) = 0;
    *ram32.offset((0x60 / 4) as isize) = 0x2;
    *ram32.offset((0x68 / 4) as isize) = 0xff;
    *ram32.offset((0x80 / 4) as isize) = 0x3c1a0000;
    *ram32.offset((0x84 / 4) as isize) = (0x275a0000 + 0xc80) as u32;
    *ram32.offset((0x88 / 4) as isize) = 0x3400008;
    *ram32.offset((0x8c / 4) as isize) = 0;
    *ram32.offset((0xa0 / 4) as isize) = (0x3b) << 26 | hle_op::hleop_a0.0;
    *ram32.offset((0xb0 / 4) as isize) = (0x3b) << 26 | hle_op::hleop_b0.0;
    *ram32.offset((0xc0 / 4) as isize) = (0x3b) << 26 | hle_op::hleop_c0.0;
    setup_tt(4, 16, 0x801fff00);
    DeliverEvent(0xf0000003, 0x10);
    *ram32.offset((0x6ee0 / 4) as isize) = 0xeff0;
    strcpy(
        ram32.offset((0xeff0 / 4) as isize) as *mut c_char,
        c"bu".as_ptr(),
    );
    write_chain(
        ram32.offset((0x91e0 / 4) as isize),
        0x91d0,
        0xbfc050a4,
        0xbfc04fbc,
    );
    write_chain(
        ram32.offset((0x91d0 / 4) as isize),
        0x6da8,
        0xbfc0506c,
        0xbfc04dec,
    );
    write_chain(ram32.offset((0x6da8 / 4) as isize), 0, 0, 0x1a00);
    write_chain(ram32.offset((0x6d88 / 4) as isize), 0x6d78, 0x19c8, 0x18bc);
    write_chain(ram32.offset((0x6d78 / 4) as isize), 0x6d68, 0x1990, 0x1858);
    write_chain(ram32.offset((0x6d68 / 4) as isize), 0x6d58, 0x1958, 0x17f4);
    write_chain(ram32.offset((0x6d58 / 4) as isize), 0, 0x1920, 0x1794);
    write_chain(ram32.offset((0x6d98 / 4) as isize), 0, 0, 0x2458);
    setup_mips_code();
    ptr = psxRegs.ptrs.psx_m.offset(A_A0_TABLE as isize) as *mut u32;
    i = 0;
    while i < 256 {
        *ptr.offset(i as isize) = (0x1010 + i * 4) as u32;
        *ram32.offset((A_A0_TRAPS / 4 + i) as isize) = (0x3b) << 26 | hle_op::hleop_a0t.0;
        i += 1;
    }
    ptr = psxRegs.ptrs.psx_m.offset(A_B0_TABLE as isize) as *mut u32;
    i = 0;
    while i < 256 {
        *ptr.offset(i as isize) = (0x2010 + i * 4) as u32;
        *ram32.offset((A_B0_TRAPS / 4 + i) as isize) = (0x3b) << 26 | hle_op::hleop_b0t.0;
        i += 1;
    }
    *ptr.offset(0x5b) = 0x43d0;
    *ram32.offset((A_B0_5B_TRAP / 4) as isize) = (0x3b) << 26 | hle_op::hleop_b0t.0;
    *ram32.offset((0x4b70 / 4) as isize) = 0x3e00008;
    *ram32.offset((0x4c54 / 4) as isize) = 0x240e0001;
    *ram32.offset((0x4c58 / 4) as isize) = 0x3e00008;
    *ram32.offset((0x4c5c / 4) as isize) = 0xac0e0000u32.wrapping_add(0x74b8);
    *ram32.offset((0x4c64 / 4) as isize) = 0x3e00008;
    *ram32.offset((0x4c68 / 4) as isize) = 0xac000000u32.wrapping_add(0x74b8);
    ptr = psxRegs.ptrs.psx_m.offset(A_C0_TABLE as isize) as *mut u32;
    i = 0;
    while i < 256 / 2 {
        *ptr.offset(i as isize) = (0x3010 + i * 4) as u32;
        *ram32.offset((A_C0_TRAPS / 4 + i) as isize) = (0x3b) << 26 | hle_op::hleop_c0t.0;
        i += 1;
    }
    *ptr.offset(6) = 0xc80;
    *ram32.offset((A_A0_TRAPS / 4 - 1) as isize) = (0x3b) << 26 | hle_op::hleop_dummy.0;
    *ram32.offset((A_B0_TRAPS / 4 - 1) as isize) = (0x3b) << 26 | hle_op::hleop_dummy.0;
    *ram32.offset((A_C0_TRAPS / 4 - 1) as isize) = (0x3b) << 26 | hle_op::hleop_dummy.0;
    *ram32.offset((0x7ffc / 4) as isize) = (0x3b) << 26 | hle_op::hleop_dummy.0;
    *ram32.offset((0x8000 / 4) as isize) = (0x3b) << 26 | hle_op::hleop_execret.0;
    *ram32.offset((A_EEXIT_PTR / 4) as isize) = 0x6cf4;
    *ram32.offset((A_EXC_SP / 4) as isize) = 0x85d8;
    *ram32.offset((A_RCNT_VBL_ACK / 4) as isize) = 1;
    *ram32.offset((A_RCNT_VBL_ACK / 4 + 1) as isize) = 1;
    *ram32.offset((A_RCNT_VBL_ACK / 4 + 2) as isize) = 1;
    *ram32.offset((A_RCNT_VBL_ACK / 4 + 3) as isize) = 1;
    *ram32.offset((A_RND_SEED / 4) as isize) = 0x24040001;
    #[cfg(target_os = "none")]
    log::info!("ps1: HLE BIOS initialized.");
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxBiosShutdown() {}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxBiosCnfLoaded(mut tcb_cnt: u32, mut evcb_cnt: u32, mut stack: u32) {
    if stack == 0 {
        stack = 0x801fff00;
    }
    if tcb_cnt != 4 || evcb_cnt != 16 {
        setup_tt(tcb_cnt, evcb_cnt, stack);
        DeliverEvent(0xf0000003, 0x10);
    }
    storeRam32(A_CONF_SP as u32, stack);
}
unsafe extern "C" fn handle_chain_x_x_1(mut enable: u32, mut irqbit: u32) {
    use_cycles(10);
    if enable != 0 {
        psxHwWrite16(&raw mut psxRegs, 0x1f801070, !((1) << irqbit));
        psxBios_ReturnFromException();
    } else {
        psxRegs.pc = psxRegs.gpr[31];
    };
}
unsafe extern "C" fn hleExc0_0_1() {
    let mut cdrom_dma_ack_enable: u32 = 1;
    handle_chain_x_x_1(cdrom_dma_ack_enable, 3);
}
unsafe extern "C" fn hleExc0_0_2() {
    let mut ret: u32 = 0;
    if *(psxRegs.ptrs.psx_h.offset((0x1074 & 0xffff) as isize) as *mut u32)
        & *(psxRegs.ptrs.psx_h.offset((0x1070 & 0xffff) as isize) as *mut u32)
        & 8
        != 0
    {
        psxHwWrite32(
            &raw mut psxRegs,
            0x1f8010f4,
            *(psxRegs.ptrs.psx_h.offset((0x10f4 & 0xffff) as isize) as *mut u32) & 0xffffff
                | 0x88000000,
        );
        use_cycles(22);
        ret = 1;
    }
    mips_return_c(ret, 20);
}
unsafe extern "C" fn hleExc0_1_1() {
    let mut cdrom_irq_ack_enable: u32 = 1;
    handle_chain_x_x_1(cdrom_irq_ack_enable, 2);
}
unsafe extern "C" fn hleExc0_1_2() {
    let mut ret: u32 = 0;
    if *(psxRegs.ptrs.psx_h.offset((0x1074 & 0xffff) as isize) as *mut u32)
        & *(psxRegs.ptrs.psx_h.offset((0x1070 & 0xffff) as isize) as *mut u32)
        & 4
        != 0
    {
        ret = 1;
    }
    mips_return_c(ret, 20);
}
unsafe extern "C" fn hleExc0_2_2_syscall() {
    let mut tcbPtr: u32 = loadRam32(A_TT_PCB as u32);
    let mut tcb: *mut TCB = loadRam32ptr(tcbPtr) as *mut TCB;
    let mut code: u32 = ((*tcb).cause & 0x3c) >> 2;
    if code != 8 {
        if code != 0 {
            DeliverEvent(0xf0000010, 0x1000);
        }
        mips_return_c(0, 17);
        return;
    }
    (*tcb).epc = (*tcb).epc.wrapping_add(4);
    match (*tcb).reg[4] {
        0 => {}
        1 => {
            let mut was_enabled: u32 = ((*tcb).sr & 0x404 == 0x404) as i32 as u32;
            (*tcb).reg[2] = was_enabled;
            (*tcb).sr &= !0x404_u32;
        }
        2 => {
            (*tcb).sr |= 0x404;
        }
        3 => {
            let mut tcbPtr_0: u32 = loadRam32(A_TT_PCB as u32);
            storeRam32(tcbPtr_0, (*tcb).reg[5]);
        }
        _ => {
            DeliverEvent(0xf0000010, 0x4000);
        }
    }
    use_cycles(30);
    psxBios_ReturnFromException();
}
unsafe extern "C" fn hleExc1_0_1() {
    let mut vbl_irq_ack_enable: u32 = loadRam32((A_RCNT_VBL_ACK + 0xc) as u32);
    handle_chain_x_x_1(vbl_irq_ack_enable, 0);
}
unsafe extern "C" fn handle_chain_1_x_2(mut ev_index: u32, mut irqbit: u32) {
    let mut ret: u32 = 0;
    if *(psxRegs.ptrs.psx_h.offset((0x1074 & 0xffff) as isize) as *mut u32)
        & *(psxRegs.ptrs.psx_h.offset((0x1070 & 0xffff) as isize) as *mut u32)
        & (1) << irqbit
        != 0
    {
        DeliverEvent(0xf2000000u32.wrapping_add(ev_index), 0x2);
        ret = 1;
    }
    mips_return_c(ret, 22);
}
unsafe extern "C" fn hleExc1_0_2() {
    handle_chain_1_x_2(3, 0);
}
unsafe extern "C" fn hleExc1_1_1() {
    let mut rcnt_irq_ack_enable: u32 = loadRam32((A_RCNT_VBL_ACK + 0x8) as u32);
    handle_chain_x_x_1(rcnt_irq_ack_enable, 6);
}
unsafe extern "C" fn hleExc1_1_2() {
    handle_chain_1_x_2(2, 6);
}
unsafe extern "C" fn hleExc1_2_1() {
    let mut rcnt_irq_ack_enable: u32 = loadRam32((A_RCNT_VBL_ACK + 0x4) as u32);
    handle_chain_x_x_1(rcnt_irq_ack_enable, 5);
}
unsafe extern "C" fn hleExc1_2_2() {
    handle_chain_1_x_2(1, 5);
}
unsafe extern "C" fn hleExc1_3_1() {
    let mut rcnt_irq_ack_enable: u32 = loadRam32(A_RCNT_VBL_ACK as u32);
    handle_chain_x_x_1(rcnt_irq_ack_enable, 4);
}
unsafe extern "C" fn hleExc1_3_2() {
    handle_chain_1_x_2(0, 4);
}
unsafe extern "C" fn hleExc3_0_2_defint() {
    static mut tab: [EventIrq; 11] = [
        EventIrq { ev: 3, irqbit: 2 },
        EventIrq { ev: 9, irqbit: 9 },
        EventIrq { ev: 2, irqbit: 1 },
        EventIrq { ev: 10, irqbit: 10 },
        EventIrq { ev: 11, irqbit: 8 },
        EventIrq { ev: 1, irqbit: 0 },
        EventIrq { ev: 5, irqbit: 4 },
        EventIrq { ev: 6, irqbit: 5 },
        EventIrq { ev: 6, irqbit: 6 },
        EventIrq { ev: 8, irqbit: 7 },
        EventIrq { ev: 4, irqbit: 3 },
    ];
    let mut i: usize = 0;
    i = 0;
    while i < core::mem::size_of::<[EventIrq; 11]>().wrapping_div(core::mem::size_of::<EventIrq>())
    {
        if *(psxRegs.ptrs.psx_h.offset((0x1074 & 0xffff) as isize) as *mut u32)
            & *(psxRegs.ptrs.psx_h.offset((0x1070 & 0xffff) as isize) as *mut u32)
            & (1) << tab[i].irqbit as i32
            != 0
        {
            DeliverEvent(0xf0000000u32.wrapping_add(tab[i].ev as u32), 0x1000);
            use_cycles(7);
        }
        i = i.wrapping_add(1);
    }
    mips_return_c(0, (11 + 7 * 11 + 7 * 11 + 12) as u32);
}
unsafe extern "C" fn hleExcPadCard1() {
    if loadRam32(A_PAD_IRQR_ENA as u32) != 0 {
        let mut pad_buf1: *mut u8 = loadRam8ptr(A_PAD_INBUF as u32) as *mut u8;
        let mut pad_buf2: *mut u8 = loadRam8ptr((A_PAD_INBUF + 4) as u32) as *mut u8;
        let mut i: i32 = 0;
        let mut more_data: i32 = 0;
        PAD1_startPoll();
        *pad_buf1.offset(1) = PAD1_poll(0x42, &raw mut more_data);
        *pad_buf1.offset(0) = (if more_data != 0 { 0 } else { 0xff }) as u8;
        PAD1_poll(0, &raw mut more_data);
        i = 2;
        while more_data != 0 {
            let previous20 = i;
            i += 1;
            *pad_buf1.offset(previous20 as isize) = PAD1_poll(0, &raw mut more_data);
        }
        let mut i_0: i32 = 0;
        let mut more_data_0: i32 = 0;
        PAD2_startPoll();
        *pad_buf2.offset(1) = PAD2_poll(0x42, &raw mut more_data_0);
        *pad_buf2.offset(0) = (if more_data_0 != 0 { 0 } else { 0xff }) as u8;
        PAD2_poll(0, &raw mut more_data_0);
        i_0 = 2;
        while more_data_0 != 0 {
            let previous21 = i_0;
            i_0 += 1;
            *pad_buf2.offset(previous21 as isize) = PAD2_poll(0, &raw mut more_data_0);
        }
        use_cycles(100);
        if loadRam32(A_PAD_DR_DST as u32) != 0 {
            psxBios_PAD_dr_();
        }
    }
    if loadRam32(A_PAD_ACK_VBL as u32) != 0 {
        psxHwWrite16(&raw mut psxRegs, 0x1f801070, !1_u32);
    }
    if loadRam32(A_CARD_IRQR_ENA as u32) != 0 {
        card_vint_handler();
    }
    mips_return_c(0, 18);
}
unsafe extern "C" fn hleExcPadCard2() {
    let mut ret: u32 = *(psxRegs.ptrs.psx_h.offset((0x1074 & 0xffff) as isize) as *mut u32)
        & *(psxRegs.ptrs.psx_h.offset((0x1070 & 0xffff) as isize) as *mut u32)
        & 1;
    mips_return_c(ret, 15);
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxBiosException() {
    let mut tcbPtr: u32 = loadRam32(A_TT_PCB as u32);
    let mut chains: *mut u32 = loadRam32ptr(A_TT_ExCB as u32) as *mut u32;
    let mut tcb: *mut TCB = loadRam32ptr(tcbPtr) as *mut TCB;
    // Fast path for EnterCriticalSection (a0=1) / ExitCriticalSection (a0=2)
    // when chain 0 holds only the built-in HLE handlers and no CD/DMA IRQ is active.
    let cause = psxRegs.cp0.r[13];
    let a0 = psxRegs.gpr[4];
    if ((cause & 0x3c) >> 2) == 8 && (a0 == 1 || a0 == 2) {
        let irq_cd_dma = *(psxRegs.ptrs.psx_h.offset((0x1074 & 0xffff) as isize) as *mut u32)
            & *(psxRegs.ptrs.psx_h.offset((0x1070 & 0xffff) as isize) as *mut u32)
            & 0x0c;
        if irq_cd_dma == 0 {
            let mut p = *chains;
            let mut nodes = 0u32;
            let mut hit_syscall = false;
            while p != 0 && nodes < 8 {
                let ch = castRam32ptr(p) as *mut u32;
                let h2 = *ch.offset(2);
                nodes += 1;
                if h2 != 0 {
                    let hp = psxm(h2);
                    if hp.is_null() {
                        break;
                    }
                    let w = *(hp as *const u32);
                    if (w >> 26) != 0x3b {
                        break;
                    }
                    let op = w & 0x03ff_ffff;
                    if op == hle_op::hleop_exc0_2_2.0 {
                        hit_syscall = true;
                        break;
                    }
                    if op != hle_op::hleop_exc0_0_2.0 && op != hle_op::hleop_exc0_1_2.0 {
                        break;
                    }
                }
                p = *ch;
            }
            if hit_syscall {
                let epc = (*tcb).epc.wrapping_add(4);
                (*tcb).epc = epc;
                let mut sr = psxRegs.cp0.r[12];
                psxRegs.gpr[1] = (*tcb).reg[1];
                psxRegs.gpr[3] = (*tcb).reg[3];
                psxRegs.gpr[31] = (*tcb).reg[31];
                if a0 == 1 {
                    psxRegs.gpr[2] = u32::from((sr & 0x404) == 0x404);
                    sr &= !0x404_u32;
                } else {
                    psxRegs.gpr[2] = (*tcb).reg[2];
                    sr |= 0x404;
                }
                psxRegs.gpr[26] = epc;
                psxRegs.pc = epc;
                sr = (sr & !0xf_u32) | ((sr & 0x3c) >> 2);
                MTC0(&raw mut psxRegs, 12, sr);
                use_cycles(46 + 14 * nodes + 20 * nodes.saturating_sub(1) + 30 + 53);
                psxBranchTest(&raw mut psxRegs);
                return;
            }
        }
    }
    core::ptr::copy_nonoverlapping(
        (&raw const psxRegs.gpr).cast::<u32>().add(4),
        (*tcb).reg.as_mut_ptr().add(4),
        22,
    );
    core::ptr::copy_nonoverlapping(
        (&raw const psxRegs.gpr).cast::<u32>().add(27),
        (*tcb).reg.as_mut_ptr().add(27),
        4,
    );
    (*tcb).lo = psxRegs.gpr[32];
    (*tcb).hi = psxRegs.gpr[33];
    (*tcb).sr = psxRegs.cp0.r[12];
    (*tcb).cause = psxRegs.cp0.r[13];
    psxRegs.gpr[30] = loadRam32(A_EXC_SP as u32);
    psxRegs.gpr[29] = psxRegs.gpr[30];
    psxRegs.gpr[28] = A_EXC_GP as u32;
    use_cycles(46);
    let mut ptr: u32;
    let mut chain: *mut u32;
    let mut lim: i32 = 0;
    let mut c: i32 = 0;
    while c < 4 {
        let head = *chains.offset((c * 2) as isize);
        if head != 0 {
            ptr = head;
            while ptr != 0 && lim < 100 {
                chain = castRam32ptr(ptr) as *mut u32;
                use_cycles(14);
                lim += 1;
                let h2 = *chain.offset(2);
                if h2 != 0 {
                    softCallInException(h2);
                    if returned_from_exception() != 0 {
                        return;
                    }
                    let h1 = *chain.offset(1);
                    if !(psxRegs.gpr[2] == 0 || h1 == 0) {
                        softCallInException(h1);
                        if returned_from_exception() != 0 {
                            return;
                        }
                    }
                }
                ptr = *chain.offset(0);
            }
        }
        c += 1;
    }
    use_cycles(23);
    ptr = loadRam32(A_EEXIT_PTR as u32);
    if ptr != A_EEXIT_DEF as u32 {
        psxBiosLongjmpLoad(castRam32ptr(ptr).cast());
        psxRegs.gpr[2] = 1;
        psxRegs.pc = psxRegs.gpr[31];
        return;
    }
    psxBios_ReturnFromException();
}
unsafe extern "C" fn hleDummy() {
    psxRegs.pc = psxRegs.gpr[31];
    psxRegs.cycle = psxRegs.cycle.wrapping_add(1000);
    psxBranchTest(&raw mut psxRegs);
}
unsafe extern "C" fn hleA0() {
    let call = psxRegs.gpr[9] & 0xff;
    let entry = loadRam32((A_A0_TABLE as u32).wrapping_add(call.wrapping_mul(4)));
    use_cycles((4 + 7) as u32);
    if call < 192 && entry != (A_A0_TRAPS as u32).wrapping_add(call.wrapping_mul(4)) {
        softCall(entry);
        psxRegs.pc = psxRegs.gpr[31];
    } else if biosA0[call as usize].is_some()
        && let Some(handler) = biosA0[call as usize]
    {
        handler();
    }
    psxBranchTest(&raw mut psxRegs);
}
unsafe extern "C" fn hleB0() {
    let call = psxRegs.gpr[9] & 0xff;
    let entry = loadRam32((A_B0_TABLE as u32).wrapping_add(call.wrapping_mul(4)));
    let is_custom;
    use_cycles((4 + 7) as u32);
    if call == 0x5b {
        is_custom = (entry != A_B0_5B_TRAP as u32) as i32;
    } else {
        is_custom = (entry != (A_B0_TRAPS as u32).wrapping_add(call.wrapping_mul(4))) as i32;
    }
    if is_custom != 0 {
        softCall(entry);
        psxRegs.pc = psxRegs.gpr[31];
    } else if (biosC0[128 + call as usize]).is_some()
        && let Some(handler) = biosC0[128 + call as usize]
    {
        handler();
    }
    psxBranchTest(&raw mut psxRegs);
}
unsafe extern "C" fn hleC0() {
    let call = psxRegs.gpr[9] & 0xff;
    let entry = loadRam32((A_C0_TABLE as u32).wrapping_add(call.wrapping_mul(4)));
    use_cycles((4 + 7) as u32);
    if call < 128 && entry != (A_C0_TRAPS as u32).wrapping_add(call.wrapping_mul(4)) {
        softCall(entry);
        psxRegs.pc = psxRegs.gpr[31];
    } else if biosC0[call as usize].is_some()
        && let Some(handler) = biosC0[call as usize]
    {
        handler();
    }
    psxBranchTest(&raw mut psxRegs);
}
unsafe extern "C" fn hleA0t() {
    let mut call: u32 = psxRegs
        .pc
        .wrapping_sub(A_A0_TRAPS as u32)
        .wrapping_div(4)
        .wrapping_sub(1);
    let handler = if call < 256 {
        biosA0[call as usize]
    } else {
        None
    };
    if let Some(handler) = handler {
        handler();
    } else {
        mips_return_void_c(1000);
    }
    psxBranchTest(&raw mut psxRegs);
}
unsafe extern "C" fn hleB0t() {
    let mut call: u32 = psxRegs
        .pc
        .wrapping_sub(A_B0_TRAPS as u32)
        .wrapping_div(4)
        .wrapping_sub(1);
    if psxRegs.pc.wrapping_sub(4) == A_B0_5B_TRAP as u32 {
        call = 0x5b;
    }
    let handler = if call < 256 {
        biosC0[128 + call as usize]
    } else {
        None
    };
    if let Some(handler) = handler {
        handler();
    } else {
        mips_return_void_c(1000);
    }
    psxBranchTest(&raw mut psxRegs);
}
unsafe extern "C" fn hleC0t() {
    let mut call: u32 = psxRegs
        .pc
        .wrapping_sub(A_C0_TRAPS as u32)
        .wrapping_div(4)
        .wrapping_sub(1);
    let handler = if call < 128 {
        biosC0[call as usize]
    } else {
        None
    };
    if let Some(handler) = handler {
        handler();
    } else {
        mips_return_void_c(1000);
    }
    psxBranchTest(&raw mut psxRegs);
}
unsafe extern "C" fn hleBootstrap() {
    CheckCdrom();
    LoadCdromMainExe(core::ptr::null::<c_char>());
}
unsafe extern "C" fn hleExecRet() {
    let mut header: *const EXEC = psxm(psxRegs.gpr[16]) as *mut EXEC;
    psxRegs.gpr[31] = (*header).ret;
    psxRegs.gpr[29] = (*header)._sp;
    psxRegs.gpr[30] = (*header)._fp;
    psxRegs.gpr[28] = (*header)._gp;
    psxRegs.gpr[16] = (*header).base;
    psxRegs.gpr[2] = 1;
    psxRegs.pc = psxRegs.gpr[31];
}
#[unsafe(no_mangle)]
pub static psxHLEt: [Option<unsafe extern "C" fn()>; 27] = [
    Some(hleDummy),
    Some(hleA0),
    Some(hleB0),
    Some(hleC0),
    Some(hleBootstrap),
    Some(hleExecRet),
    Some(psxBiosException),
    Some(hleDummy),
    Some(hleExc0_0_1),
    Some(hleExc0_0_2),
    Some(hleExc0_1_1),
    Some(hleExc0_1_2),
    Some(hleExc0_2_2_syscall),
    Some(hleExc1_0_1),
    Some(hleExc1_0_2),
    Some(hleExc1_1_1),
    Some(hleExc1_1_2),
    Some(hleExc1_2_1),
    Some(hleExc1_2_2),
    Some(hleExc1_3_1),
    Some(hleExc1_3_2),
    Some(hleExc3_0_2_defint),
    Some(hleExcPadCard1),
    Some(hleExcPadCard2),
    Some(hleA0t),
    Some(hleB0t),
    Some(hleC0t),
];
#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxBiosCheckExe(mut t_addr: u32, mut t_size: u32, mut loading_state: i32) {
    static mut pattern: [u8; 32] = [
        0x10, 0, 0xa2, 0x8f, 0, 0, 0, 0, 0xff, 0xff, 0x42, 0x24, 0x10, 0, 0xa2, 0xaf, 0x10, 0,
        0xa2, 0x8f, 0, 0, 0, 0, 0xc, 0, 0x43, 0x14, 0, 0, 0, 0,
    ];
    let mut start: u32 = t_addr & 0x1ffffc;
    let mut end: u32 = start.wrapping_add(t_size) & 0x1ffffc;
    let mut buf: [u32; 8] = [0; 8];
    let mut r32: *const u32 = psxRegs.ptrs.psx_m.offset(start as isize) as *mut u32;
    let mut i: u32 = 0;
    let mut j: u32 = 0;
    if end <= start {
        return;
    }
    if Config.HLE == 0 {
        return;
    }
    memcpy(
        &raw mut buf as *mut u32 as *mut c_void,
        &raw const pattern as *const u8 as *const c_void,
        core::mem::size_of::<[u32; 8]>(),
    );
    i = 0;
    while i < t_size.wrapping_div(4) {
        j = 0;
        while j
            < (core::mem::size_of::<[u32; 8]>() as u32)
                .wrapping_div(core::mem::size_of::<u32>() as u32)
        {
            if *r32.offset(i.wrapping_add(j) as isize) != buf[j as usize] {
                break;
            }
            j = j.wrapping_add(1);
        }
        if j == (core::mem::size_of::<[u32; 8]>() as u32)
            .wrapping_div(core::mem::size_of::<u32>() as u32)
            && *r32.offset(i.wrapping_add(j) as isize) >> 16 == 0x3c04
        {
            if loading_state == 0 {
                let _ = start.wrapping_add(i.wrapping_mul(4));
            }
            psxRegs.bios_branch_check = (t_addr & 0xa01ffffc).wrapping_add(i.wrapping_mul(4));
        }
        i = i.wrapping_add(j.wrapping_add(1));
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxBiosCheckBranch() {
    static mut cycles_prev: u32 = 0;
    static mut v0_prev: u32 = 0;
    let mut cycles_passed: u32 = 0;
    let mut waste_cycles: u32 = 0;
    let mut loops: u32 = 0;
    let mut v0_expect: u32 = v0_prev.wrapping_sub(1);
    if psxRegs.gpr[2] != 1 {
        return;
    }
    execI(&raw mut psxRegs);
    cycles_passed = psxRegs.cycle.wrapping_sub(cycles_prev);
    cycles_prev = psxRegs.cycle;
    v0_prev = psxRegs.gpr[2];
    if !(10..=50).contains(&cycles_passed) || psxRegs.gpr[2] != v0_expect {
        return;
    }
    waste_cycles = schedule_timeslice(&raw mut psxRegs).wrapping_sub(psxRegs.cycle);
    loops = waste_cycles.wrapping_div(cycles_passed);
    if loops > psxRegs.gpr[2] {
        loops = psxRegs.gpr[2];
    }
    psxRegs.gpr[2] = psxRegs.gpr[2].wrapping_sub(loops);
    psxRegs.cycle = psxRegs
        .cycle
        .wrapping_add(loops.wrapping_mul(cycles_passed));
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxBiosFreeze(mode: i32) {
    // Preserve the save-state layout and field order used by PCSX.
    let mut cursor = psxRegs.ptrs.psx_r.add(0x40000);
    unsafe fn transfer<T>(mode: i32, cursor: &mut *mut u8, field: *mut T) {
        let size = core::mem::size_of::<T>();
        match mode {
            0 => core::ptr::copy_nonoverlapping(*cursor, field.cast(), size),
            1 => core::ptr::copy_nonoverlapping(field.cast(), *cursor, size),
            _ => return,
        }
        *cursor = (*cursor).add(size);
    }
    transfer(mode, &mut cursor, &raw mut FDesc);
    transfer(mode, &mut cursor, &raw mut ffile);
    transfer(mode, &mut cursor, &raw mut nfile);
    transfer(mode, &mut cursor, &raw mut cdir);
    transfer(mode, &mut cursor, &raw mut card_io_delay);
}
