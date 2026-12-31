// SPDX-License-Identifier: GPL-3.0-or-later

//! PlayStation CD-ROM controller, DMA channel 3, and async-reader pass-through.
//!
//! Replaces `core/libpcsxcore/cdrom.c` and `core/libpcsxcore/cdrom-async.c`
//! with matching C ABI symbols.

use core::ffi::{c_char, c_int, c_long, c_void};
use core::mem::size_of;
use core::ptr;

use crate::counters::rcnts;
use crate::decode_xa::{XaDecode, xa_decode_sector};
use crate::r3000a::psxCpu;
use crate::regs::{
    PSXCLK, PSXINT_CDR, PSXINT_CDRDMA, PSXINT_CDREAD, PSXINT_CDRLID, PSXINT_MDECOUTDMA, psxRegs,
};

const CD_FRAMESIZE_RAW: usize = 2352;
const DATA_SIZE: usize = CD_FRAMESIZE_RAW - 12;
const CD_FRAMESIZE_RAW_ALIGNED: usize = 2368;
const CD_READ_TIME: u32 = PSXCLK / 75;

const LOCL_INVALID: u8 = 0xff;
const SUBQ_FORWARD_SECTORS: u8 = 2;

// Commands
const CDL_NOP: u16 = 1;
const CDL_SETLOC: u16 = 2;
const CDL_PLAY: u16 = 3;
const CDL_FORWARD: u16 = 4;
const CDL_BACKWARD: u16 = 5;
const CDL_READN: u16 = 6;
const CDL_STANDBY: u16 = 7;
const CDL_STOP: u16 = 8;
const CDL_PAUSE: u16 = 9;
const CDL_RESET: u16 = 10;
const CDL_MUTE: u16 = 11;
const CDL_DEMUTE: u16 = 12;
const CDL_SETFILTER: u16 = 13;
const CDL_SETMODE: u16 = 14;
const CDL_GETPARAM: u16 = 15;
const CDL_GETLOCL: u16 = 16;
const CDL_GETLOCP: u16 = 17;
const CDL_READT: u16 = 18;
const CDL_GETTN: u16 = 19;
const CDL_GETTD: u16 = 20;
const CDL_SEEKL: u16 = 21;
const CDL_SEEKP: u16 = 22;
const CDL_TEST: u16 = 25;
const CDL_ID: u16 = 26;
const CDL_READS: u16 = 27;
const CDL_INIT: u16 = 28;
const CDL_GETQ: u16 = 29;
const CDL_READTOC: u16 = 30;

const CMD_PART2: u16 = 0x100;
const CMD_WHILE_NOT_READY: u16 = 0x200;

// Interrupts
const NO_INTR: u8 = 0;
const DATA_READY: u8 = 1;
const COMPLETE: u8 = 2;
const ACKNOWLEDGE: u8 = 3;
const DATA_END: u8 = 4;
const DISK_ERROR: u8 = 5;

// Mode flags
const MODE_SPEED: u8 = 1 << 7;
const MODE_STRSND: u8 = 1 << 6;
const MODE_SIZE_2340: u8 = 1 << 5;
const MODE_SIZE_2328: u8 = 1 << 4;
const MODE_SF: u8 = 1 << 3;
const MODE_REPORT: u8 = 1 << 2;
const MODE_AUTOPAUSE: u8 = 1 << 1;
const MODE_CDDA: u8 = 1 << 0;

// Status flags
const STATUS_PLAY: u8 = 1 << 7;
const STATUS_SEEK: u8 = 1 << 6;
const STATUS_READ: u8 = 1 << 5;
const STATUS_SHELLOPEN: u8 = 1 << 4;
const STATUS_SEEKERROR: u8 = 1 << 2;
const STATUS_ROTATING: u8 = 1 << 1;
const STATUS_ERROR: u8 = 1 << 0;

// Errors
const ERROR_NOTREADY: u8 = 1 << 7;
const ERROR_INVALIDCMD: u8 = 1 << 6;
const ERROR_BAD_ARGNUM: u8 = 1 << 5;
const ERROR_BAD_ARGVAL: u8 = 1 << 4;
const ERROR_SHELLOPEN: u8 = 1 << 3;

// Drive states
const DRIVESTATE_STANDBY: u8 = 0;
const DRIVESTATE_LID_OPEN: u8 = 1;
const DRIVESTATE_RESCAN_CD: u8 = 2;
const DRIVESTATE_PREPARE_CD: u8 = 3;
const DRIVESTATE_STOPPED: u8 = 4;
const DRIVESTATE_PAUSED: u8 = 5;
const DRIVESTATE_PLAY_READ: u8 = 6;
const DRIVESTATE_SEEK: u8 = 7;

// cdrType
const CDRT_UNKNOWN: u32 = 0;
const CDRT_DATA: u32 = 1;
const CDRT_CDDA: u32 = 2;

const PSX_TYPE_PAL: i32 = 1;

static TEST20: [u8; 4] = [0x98, 0x06, 0x10, 0xC3];
static TEST22: [u8; 8] = [0x66, 0x6F, 0x72, 0x20, 0x45, 0x75, 0x72, 0x6F];
static TEST23: [u8; 8] = [0x43, 0x58, 0x44, 0x32, 0x39, 0x34, 0x30, 0x51];

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CdrStat {
    pub kind: u32,
    pub status: u32,
    pub nodisk: u8,
    pub mode1: u8,
}

impl CdrStat {
    const fn zero() -> Self {
        Self {
            kind: 0,
            status: 0,
            nodisk: 0,
            mode1: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SubqState {
    track: u8,
    index: u8,
    relative: [u8; 3],
    absolute: [u8; 3],
}

#[repr(C)]
struct CdrState {
    unused0: u8,
    unused1: u8,
    irq_mask: u8,
    unused2: u8,
    ctrl: u8,
    irq_stat: u8,

    stat_p: u8,

    transfer: [u8; DATA_SIZE],
    subq: SubqState,
    track_changed: u8,
    report_delay: u8,
    phys_cd_propagations: u8,
    sectors_read: u16,
    freeze_ver: u32,

    prev: [u8; 4],
    param: [u8; 8],
    result: [u8; 16],

    param_c: u8,
    param_p: u8,
    result_c: u8,
    result_p: u8,
    result_ready: u8,
    cmd: u8,
    subq_forward_sectors: u8,
    setloc_pending: u8,
    reading: u32,

    result_tn: [u8; 6],
    result_td: [u8; 4],
    set_sector_play: [u8; 4],
    set_sector_end: [u8; 4],
    set_sector: [u8; 4],
    track: u8,
    play: u8,
    muted: u8,
    cur_track: i32,
    mode: u8,
    file_channel_selected: u8,
    cur_file: u8,
    cur_channel: u8,
    filter_file: i32,
    filter_channel: i32,
    loc_l: [u8; 8],
    last_pause_cycles: u32,

    xa: XaDecode,

    fifo_offset: u16,
    fifo_size: u16,

    cmd_in_progress: u16,
    irq1_pending: u8,
    adpcm_active: u8,
    last_read_seek_cycles: u32,

    retry_detected: u8,

    drive_state: u8,
    fast_forward: u8,
    fast_backward: u8,
    error_retry_hack: u8,

    attenuator_l_to_l: u8,
    attenuator_l_to_r: u8,
    attenuator_r_to_r: u8,
    attenuator_r_to_l: u8,
    attenuator_l_to_l_t: u8,
    attenuator_l_to_r_t: u8,
    attenuator_r_to_r_t: u8,
    attenuator_r_to_l_t: u8,
}

#[repr(C)]
struct SubQ {
    res0: [u8; 12],
    control_and_adr: u8,
    track_number: u8,
    index_number: u8,
    track_relative_address: [u8; 3],
    filler: u8,
    absolute_address: [u8; 3],
    crc: [u8; 2],
    res1: [u8; 72],
}

#[repr(C, align(64))]
struct AlignedReadBuf([i16; CD_FRAMESIZE_RAW_ALIGNED / 2]);

#[cfg_attr(target_os = "none", unsafe(link_section = ".bss.psram"))]
static mut READ_BUF: AlignedReadBuf = AlignedReadBuf([0; CD_FRAMESIZE_RAW_ALIGNED / 2]);

static mut CDR_PTR: *mut CdrState = ptr::null_mut();
static mut CDR_STAT: CdrStat = CdrStat::zero();

#[repr(C)]
struct PcsxSaveFuncs {
    open: Option<unsafe extern "C" fn(*const c_char, *const c_char) -> *mut c_void>,
    read: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32) -> c_int>,
    write: Option<unsafe extern "C" fn(*mut c_void, *const c_void, u32) -> c_int>,
    seek: Option<unsafe extern "C" fn(*mut c_void, c_long, c_int) -> c_long>,
    close: Option<unsafe extern "C" fn(*mut c_void)>,
}

type SpuPlayAdpcm = unsafe extern "C" fn(*mut XaDecode, u32, c_int);
type SpuPlayCdda = unsafe extern "C" fn(*mut i16, c_int, u32, c_int) -> c_int;
type SpuSetCdVol = unsafe extern "C" fn(u8, u8, u8, u8, u32);

unsafe extern "C" {
    fn ps1_host_map(size: u32) -> *mut c_void;
    fn ps1_host_unmap(ptr: *mut c_void);

    fn ISOinit() -> c_int;
    fn ISOshutdown();
    fn ISOopen(name: *const c_char) -> c_int;
    fn ISOclose();
    fn ISOgetTN(buffer: *mut u8) -> c_int;
    fn ISOgetTD(track: c_int, buffer: *mut u8) -> c_int;
    fn ISOreadTrack(time: *const u8, buffer: *mut u8) -> c_int;
    fn ISOreadCDDA(time: *const u8, buffer: *mut u8) -> c_int;
    fn ISOreadSub(time: *const u8, buffer: *mut c_void) -> c_int;
    fn ISOgetStatus(stat: *mut CdrStat) -> c_int;
    static ISOgetBuffer: unsafe extern "C" fn() -> *mut c_void;
    fn GetIsoFile() -> *const c_char;

    static SPU_playADPCMchannel: Option<SpuPlayAdpcm>;
    static SPU_playCDDAchannel: Option<SpuPlayCdda>;
    static SPU_setCDvol: Option<SpuSetCdVol>;

    static SaveFuncs: PcsxSaveFuncs;
    static CdromId: [u8; 10];
    static sbi_sectors: *const u8;
    static sbi_len: c_int;

    fn CheckCdrom() -> c_int;
    fn calcCrc(d: *const u8, len: c_int) -> u16;
    fn CheckPPFCache(buf: *mut u8, m: u8, s: u8, f: u8);

    fn kameno_config_hle() -> c_int;
    fn kameno_config_slow_boot() -> c_int;
    fn kameno_psx_type() -> c_int;
    fn kameno_config_turbo_cd() -> c_int;
    fn kameno_config_cdda() -> c_int;
    fn kameno_config_xa() -> c_int;
    fn kameno_config_cdr_read_timing() -> c_int;
}

// ---------------------------------------------------------------------------
// cdra_* pass-through (replaces cdrom-async.c when USE_ASYNC_CDROM is off)
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdra_init() -> c_int {
    unsafe { ISOinit() }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdra_shutdown() {
    unsafe { ISOshutdown() };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdra_open() -> c_int {
    unsafe { ISOopen(GetIsoFile()) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdra_close() {
    unsafe { ISOclose() };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdra_getTN(tn: *mut u8) -> c_int {
    unsafe { ISOgetTN(tn) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdra_getTD(track: c_int, rt: *mut u8) -> c_int {
    unsafe { ISOgetTD(track, rt) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdra_prefetch(_m: u8, _s: u8, _f: u8, _is_cdda: c_int) -> c_int {
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdra_readTrack(time: *const u8) -> c_int {
    unsafe { ISOreadTrack(time, ptr::null_mut()) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdra_readCDDA(time: *const u8, buffer: *mut c_void) -> c_int {
    unsafe { ISOreadCDDA(time, buffer.cast()) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdra_readSub(time: *const u8, buffer: *mut c_void) -> c_int {
    unsafe { ISOreadSub(time, buffer) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdra_getBuffer() -> *mut c_void {
    unsafe { ISOgetBuffer() }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdra_getStatus(stat: *mut CdrStat) -> c_int {
    unsafe { ISOgetStatus(stat) }
}

#[unsafe(no_mangle)]
pub extern "C" fn cdra_is_physical() -> c_int {
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn cdra_check_eject(_inserted: *mut c_int) -> c_int {
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn cdra_stop_thread() {}

#[unsafe(no_mangle)]
pub extern "C" fn cdra_set_buf_count(_newcount: c_int) {}

#[unsafe(no_mangle)]
pub extern "C" fn cdra_get_buf_count() -> c_int {
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn cdra_get_buf_cached_approx() -> c_int {
    0
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

#[inline]
const fn btoi(b: u8) -> u8 {
    (b / 16) * 10 + (b % 16)
}

#[inline]
const fn itob(i: u8) -> u8 {
    (i / 10) * 16 + (i % 10)
}

#[inline]
const fn msf2sec(msf: &[u8]) -> u32 {
    ((msf[0] as u32) * 60 + (msf[1] as u32)) * 75 + (msf[2] as u32)
}

#[inline]
const fn msf2sect(m: u8, s: u8, f: u8) -> i32 {
    (((m as i32) * 60 + (s as i32) - 2) * 75) + (f as i32)
}

#[inline]
fn lba2msf(mut lba: u32) -> [u8; 3] {
    let m = lba / 75 / 60;
    lba -= m * 75 * 60;
    let s = lba / 75;
    lba -= s * 75;
    [m as u8, s as u8, lba as u8]
}

fn msfi_add(msfi: &mut [u8], count: u8) {
    debug_assert!(count < 75);
    msfi[2] = msfi[2].wrapping_add(count);
    if msfi[2] >= 75 {
        msfi[2] -= 75;
        msfi[1] = msfi[1].wrapping_add(1);
        if msfi[1] == 60 {
            msfi[1] = 0;
            msfi[0] = msfi[0].wrapping_add(1);
        }
    }
}

fn msfi_sub(msfi: &mut [u8], count: u8) {
    debug_assert!(count < 75);
    msfi[2] = msfi[2].wrapping_sub(count);
    if (msfi[2] as i8) < 0 {
        msfi[2] = msfi[2].wrapping_add(75);
        msfi[1] = msfi[1].wrapping_sub(1);
        if (msfi[1] as i8) < 0 {
            msfi[1] = 60;
            msfi[0] = msfi[0].wrapping_sub(1);
        }
    }
}

#[inline]
unsafe fn cdr_mut() -> &'static mut CdrState {
    unsafe { &mut *CDR_PTR }
}

#[inline]
unsafe fn check_sbi(s: i32) -> bool {
    let ptr = unsafe { sbi_sectors };
    if ptr.is_null() {
        return false;
    }
    let idx = (s >> 3) as u32;
    let len = unsafe { sbi_len } as u32;
    if idx >= len {
        return false;
    }
    let byte = unsafe { *ptr.add(idx as usize) };
    ((byte >> (s & 7)) & 1) != 0
}

#[inline]
unsafe fn cdr_play_read_int(e_cycle: u32, is_first: bool) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    regs.interrupt |= 1u32 << PSXINT_CDREAD;
    if is_first {
        regs.int_cycle[PSXINT_CDREAD].s_cycle = regs.cycle;
    } else {
        regs.int_cycle[PSXINT_CDREAD].s_cycle = regs.int_cycle[PSXINT_CDREAD]
            .s_cycle
            .wrapping_add(regs.int_cycle[PSXINT_CDREAD].cycle);
    }
    regs.int_cycle[PSXINT_CDREAD].cycle = e_cycle;
    let abs = regs.int_cycle[PSXINT_CDREAD].s_cycle.wrapping_add(e_cycle);
    regs.set_event_raw_abs(PSXINT_CDREAD, abs);
}

#[inline]
unsafe fn stop_reading(cdr: &mut CdrState) {
    cdr.reading = 0;
    unsafe { (*(&raw mut psxRegs)).interrupt &= !(1u32 << PSXINT_CDREAD) };
}

#[inline]
fn stop_cdda(cdr: &mut CdrState) {
    cdr.play = 0;
    cdr.fast_forward = 0;
    cdr.fast_backward = 0;
}

#[inline]
fn set_play_seek_read(stat_p: &mut u8, flags: u8) {
    *stat_p &= !(STATUS_PLAY | STATUS_SEEK | STATUS_READ);
    *stat_p |= flags;
}

#[inline]
fn set_result_size(cdr: &mut CdrState, size: u8) {
    cdr.result_p = 0;
    cdr.result_c = size;
    cdr.result_ready = 1;
}

unsafe fn set_irq(cdr: &mut CdrState, irq: u8) {
    let old = u8::from((cdr.irq_stat & cdr.irq_mask) != 0);
    let new_ = u8::from((irq & cdr.irq_mask) != 0);
    cdr.irq_stat = irq;
    if ((old ^ new_) & new_) != 0 {
        unsafe { *(*(&raw mut psxRegs)).hw_u32_mut(0x1070) |= 0x4 };
    }
}

unsafe fn spu_set_cd_vol(ll: u8, lr: u8, rl: u8, rr: u8) {
    if let Some(f) = unsafe { SPU_setCDvol } {
        let cycle = unsafe { (*(&raw const psxRegs)).cycle };
        unsafe { f(ll, lr, rl, rr, cycle) };
    }
}

unsafe fn spu_play_adpcm(xa: *mut XaDecode, is_start: c_int) {
    if let Some(f) = unsafe { SPU_playADPCMchannel } {
        let cycle = unsafe { (*(&raw const psxRegs)).cycle };
        unsafe { f(xa, cycle, is_start) };
    }
}

unsafe fn spu_play_cdda(buf: *mut i16, nbytes: c_int) {
    if let Some(f) = unsafe { SPU_playCDDAchannel } {
        let cycle = unsafe { (*(&raw const psxRegs)).cycle };
        unsafe { f(buf, nbytes, cycle, 0) };
    }
}

// ---------------------------------------------------------------------------
// Allocation
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps1_cdr_alloc() -> c_int {
    if unsafe { CDR_PTR }.is_null() {
        unsafe { CDR_PTR = ps1_host_map(size_of::<CdrState>() as u32).cast() };
    }
    if unsafe { CDR_PTR }.is_null() { -1 } else { 0 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps1_cdr_free() {
    let p = unsafe { CDR_PTR };
    if !p.is_null() {
        unsafe {
            ps1_host_unmap(p.cast());
            CDR_PTR = ptr::null_mut();
        }
    }
}

// ---------------------------------------------------------------------------
// Core CD-ROM logic
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdrLidSeekInterrupt() {
    let cdr = unsafe { cdr_mut() };
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let stat = unsafe { &mut *(&raw mut CDR_STAT) };

    match cdr.drive_state {
        DRIVESTATE_LID_OPEN => {
            if unsafe { cdra_getStatus(stat) } != 0 {
                stat.status &= !(STATUS_SHELLOPEN as u32);
            }
            if (cdr.stat_p & STATUS_SHELLOPEN) == 0 {
                let was_reading = cdr.reading != 0;
                unsafe { stop_reading(cdr) };
                set_play_seek_read(&mut cdr.stat_p, 0);
                cdr.stat_p |= STATUS_SHELLOPEN;
                cdr.prev.fill(0xff);

                set_result_size(cdr, 2);
                cdr.result[0] = cdr.stat_p | STATUS_SEEKERROR;
                cdr.result[1] = ERROR_SHELLOPEN;
                if cdr.cmd_in_progress != 0 || was_reading {
                    regs.interrupt &= !(1u32 << PSXINT_CDR);
                    cdr.cmd_in_progress = 0;
                    cdr.result[0] = cdr.stat_p | STATUS_ERROR;
                    cdr.result[1] = ERROR_NOTREADY;
                }
                unsafe { set_irq(cdr, DISK_ERROR) };
                regs.set_event(PSXINT_CDRLID, CD_READ_TIME * 30);
                return;
            } else if (cdr.stat_p & STATUS_ROTATING) != 0 {
                cdr.stat_p &= !STATUS_ROTATING;
            } else if (stat.status & (STATUS_SHELLOPEN as u32)) == 0 {
                unsafe { CheckCdrom() };
                cdr.drive_state = DRIVESTATE_RESCAN_CD;
                regs.set_event(PSXINT_CDRLID, CD_READ_TIME * 105);
                return;
            }
            regs.set_event(PSXINT_CDRLID, CD_READ_TIME * 3);
        }
        DRIVESTATE_RESCAN_CD => {
            cdr.stat_p |= STATUS_ROTATING;
            cdr.drive_state = DRIVESTATE_PREPARE_CD;
            regs.set_event(PSXINT_CDRLID, CD_READ_TIME * 150);
        }
        DRIVESTATE_PREPARE_CD => {
            if (cdr.stat_p & STATUS_SEEK) != 0 {
                set_play_seek_read(&mut cdr.stat_p, 0);
                cdr.drive_state = DRIVESTATE_STANDBY;
            } else {
                set_play_seek_read(&mut cdr.stat_p, STATUS_SEEK);
                regs.set_event(PSXINT_CDRLID, CD_READ_TIME * 26);
            }
        }
        _ => {
            // DRIVESTATE_STANDBY and default
            stop_cdda(cdr);
            set_play_seek_read(&mut cdr.stat_p, 0);
            if unsafe { cdra_getStatus(stat) } == -1 {
                return;
            }
            if (stat.status & (STATUS_SHELLOPEN as u32)) != 0 {
                cdr.prev.fill(0xff);
                cdr.drive_state = DRIVESTATE_LID_OPEN;
                regs.set_event(PSXINT_CDRLID, 0x800);
            }
        }
    }
}

unsafe fn find_cur_track(cdr: &mut CdrState, time: &[u8]) {
    let current = msf2sec(time) as i32;
    let last_track = cdr.result_tn[1] as i32;
    cdr.cur_track = 1;
    while cdr.cur_track < last_track {
        unsafe { cdra_getTD(cdr.cur_track + 1, cdr.result_td.as_mut_ptr()) };
        let sect = msf2sec(&cdr.result_td) as i32;
        if sect - current >= 150 {
            break;
        }
        cdr.cur_track += 1;
    }
}

unsafe fn generate_subq(cdr: &mut CdrState, time: &[u8]) {
    let mut start = [0u8; 3];
    let mut next = [0u8; 3];
    let last_track = cdr.result_tn[1] as i32;

    if cdr.cur_track <= last_track {
        unsafe { cdra_getTD(cdr.cur_track, start.as_mut_ptr()) };
    } else {
        start.copy_from_slice(&cdr.set_sector_end[..3]);
    }
    let pregap = if cdr.cur_track < last_track {
        unsafe { cdra_getTD(cdr.cur_track + 1, next.as_mut_ptr()) };
        150i32
    } else {
        next.copy_from_slice(&cdr.set_sector_end[..3]);
        0i32
    };

    let this_s = msf2sec(time) as i32;
    let mut start_s = msf2sec(&start) as i32;
    let next_s = msf2sec(&next) as i32;

    cdr.track_changed = 0;
    if next_s - this_s < pregap && cdr.cur_track <= last_track {
        cdr.track_changed = 1;
        cdr.cur_track += 1;
        start_s = next_s;
    }

    cdr.subq.index = 1;
    let mut relative_s = this_s - start_s;
    if relative_s < 0 {
        cdr.subq.index = 0;
        relative_s = -relative_s;
    }
    let rel = lba2msf(relative_s as u32);

    cdr.subq.track = if cdr.cur_track > last_track {
        0xaa
    } else {
        itob(cdr.cur_track as u8)
    };
    cdr.subq.relative = [itob(rel[0]), itob(rel[1]), itob(rel[2])];
    cdr.subq.absolute = [itob(time[0]), itob(time[1]), itob(time[2])];
}

unsafe fn read_track(cdr: &mut CdrState, time: &[u8]) -> bool {
    if cdr.prev[..3] == time[..3] {
        return true;
    }
    let ret = unsafe { cdra_readTrack(time.as_ptr()) };
    if ret == 0 {
        cdr.prev[..3].copy_from_slice(&time[..3]);
    }
    ret == 0
}

unsafe fn update_subq(cdr: &mut CdrState, time: &[u8]) {
    let s = msf2sect(time[0], time[1], time[2]);
    if unsafe { check_sbi(s) } {
        return;
    }
    let mut subq = SubQ {
        res0: [0; 12],
        control_and_adr: 0,
        track_number: 0,
        index_number: 0,
        track_relative_address: [0; 3],
        filler: 0,
        absolute_address: [0; 3],
        crc: [0; 2],
        res1: [0; 72],
    };
    let ret = if cdr.cur_track == 1 {
        unsafe { cdra_readSub(time.as_ptr(), (&raw mut subq).cast()) }
    } else {
        -1
    };
    if ret == 0 {
        let crc = unsafe { calcCrc((&raw const subq).cast::<u8>().add(12), 10) };
        if crc == (((subq.crc[0] as u16) << 8) | (subq.crc[1] as u16)) {
            cdr.subq.track = subq.track_number;
            cdr.subq.index = subq.index_number;
            cdr.subq.relative = subq.track_relative_address;
            cdr.subq.absolute = subq.absolute_address;
        }
    } else {
        unsafe { generate_subq(cdr, time) };
    }
}

unsafe fn cdr_play_interrupt_autopause(cdr: &mut CdrState) {
    if (cdr.mode & MODE_AUTOPAUSE) != 0 && cdr.track_changed != 0 {
        set_result_size(cdr, 1);
        cdr.result[0] = cdr.stat_p;
        unsafe { set_irq(cdr, DATA_END) };

        stop_cdda(cdr);
        set_play_seek_read(&mut cdr.stat_p, 0);
        cdr.drive_state = DRIVESTATE_PAUSED;
    } else if (cdr.mode & MODE_REPORT) != 0
        && cdr.report_delay == 0
        && ((cdr.subq.absolute[2] & 0x0f) == 0
            || cdr.fast_forward != 0
            || cdr.fast_backward != 0)
    {
        set_result_size(cdr, 8);
        cdr.result[0] = cdr.stat_p;
        cdr.result[1] = cdr.subq.track;
        cdr.result[2] = cdr.subq.index;

        let chselect = (cdr.subq.absolute[1] & 0x01) as usize;
        let buf = unsafe { &(*(&raw const READ_BUF)).0 };
        let mut abs_lev_max: u32 = 0;
        for i in 0..8 {
            let sample = (buf[i * 2 + chselect] as i32).unsigned_abs();
            if sample > abs_lev_max {
                abs_lev_max = sample;
            }
        }
        abs_lev_max = abs_lev_max.min(32767) | ((chselect as u32) << 15);

        if (cdr.subq.absolute[2] & 0x10) != 0 {
            cdr.result[3] = cdr.subq.relative[0];
            cdr.result[4] = cdr.subq.relative[1] | 0x80;
            cdr.result[5] = cdr.subq.relative[2];
        } else {
            cdr.result[3] = cdr.subq.absolute[0];
            cdr.result[4] = cdr.subq.absolute[1];
            cdr.result[5] = cdr.subq.absolute[2];
        }
        cdr.result[6] = (abs_lev_max & 0xff) as u8;
        cdr.result[7] = (abs_lev_max >> 8) as u8;

        unsafe { set_irq(cdr, DATA_READY) };
    }

    if cdr.report_delay != 0 {
        cdr.report_delay -= 1;
    }
}

unsafe fn can_do_turbo(cdr: &CdrState) -> bool {
    let regs = unsafe { &*(&raw const psxRegs) };
    let c = regs.cycle;
    (unsafe { kameno_config_turbo_cd() } != 0)
        && cdr.retry_detected == 0
        && cdr.adpcm_active == 0
        && c.wrapping_sub(regs.int_cycle[PSXINT_MDECOUTDMA].s_cycle) > CD_READ_TIME * 16
}

unsafe fn cdr_seek_time(cdr: &CdrState, target: &[u8]) -> u32 {
    let diff = (msf2sec(&cdr.set_sector_play) as i32 - msf2sec(target) as i32).abs();
    let mut seek_time = (diff * (CD_READ_TIME as i32 / 2000)).max(20000);
    let regs = unsafe { &*(&raw const psxRegs) };
    let cycles_since_rs = regs.cycle.wrapping_sub(cdr.last_read_seek_cycles) as i32;

    if diff >= 7200 {
        seek_time = (PSXCLK as i32 / 7) + diff * 64;
    }
    if cycles_since_rs >= CD_READ_TIME as i32 {
        seek_time += (8 - ((cycles_since_rs >> 18) & 7)) * (CD_READ_TIME as i32 / 2);
    }
    if cdr.drive_state == DRIVESTATE_PAUSED || cycles_since_rs < (CD_READ_TIME as i32) * 3 / 2 {
        seek_time += CD_READ_TIME as i32;
    }
    seek_time as u32
}

unsafe fn cdr_align_timing_hack(cycles: u32) -> u32 {
    let regs = unsafe { &*(&raw const psxRegs) };
    let rcnt3_start = unsafe { (*(&raw const rcnts))[3].cycle_start };
    let mut vint_rel = rcnt3_start.wrapping_add(63000).wrapping_sub(regs.cycle);
    while (vint_rel.wrapping_sub(cycles) as i32) < 0 {
        vint_rel = vint_rel.wrapping_add(PSXCLK / 60);
    }
    vint_rel
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdrPlayReadInterrupt() {
    let cdr = unsafe { cdr_mut() };
    cdr.last_read_seek_cycles = unsafe { (*(&raw const psxRegs)).cycle };

    if cdr.reading != 0 {
        unsafe { cdr_read_interrupt(cdr) };
        return;
    }
    if cdr.play == 0 {
        return;
    }

    cdr.drive_state = DRIVESTATE_PLAY_READ;
    set_play_seek_read(&mut cdr.stat_p, STATUS_PLAY);
    if cdr.set_sector_play[..3] == cdr.set_sector_end[..3] {
        stop_cdda(cdr);
        set_play_seek_read(&mut cdr.stat_p, 0);
        cdr.track_changed = 1;
        cdr.drive_state = DRIVESTATE_PAUSED;
    } else {
        unsafe {
            cdra_readCDDA(
                cdr.set_sector_play.as_ptr(),
                (&raw mut READ_BUF).cast(),
            );
        }
    }

    if cdr.irq_stat == 0 && (cdr.mode & (MODE_AUTOPAUSE | MODE_REPORT)) != 0 {
        unsafe { cdr_play_interrupt_autopause(cdr) };
    }

    if cdr.play != 0 && unsafe { kameno_config_cdda() } == 0 {
        unsafe { spu_play_cdda((&raw mut READ_BUF).cast(), CD_FRAMESIZE_RAW as c_int) };
    }

    msfi_add(&mut cdr.set_sector_play, 1);
    unsafe {
        cdra_prefetch(
            cdr.set_sector_play[0],
            cdr.set_sector_play[1],
            cdr.set_sector_play[2],
            1,
        );
        let pos = cdr.set_sector_play;
        generate_subq(cdr, &pos);
        cdr_play_read_int(CD_READ_TIME, false);
    }
    cdr.phys_cd_propagations = 0xff;
}

unsafe fn soft_reset(cdr: &mut CdrState) {
    let stat = unsafe { &mut *(&raw mut CDR_STAT) };
    unsafe { cdra_getStatus(stat) };
    if (stat.status & (STATUS_SHELLOPEN as u32)) != 0 {
        cdr.drive_state = DRIVESTATE_LID_OPEN;
        cdr.stat_p = STATUS_SHELLOPEN;
    } else if stat.nodisk != 0 {
        cdr.drive_state = DRIVESTATE_STOPPED;
        cdr.stat_p = 0;
    } else {
        cdr.drive_state = DRIVESTATE_STANDBY;
        cdr.stat_p = STATUS_ROTATING;
    }

    cdr.fifo_offset = DATA_SIZE as u16;
    cdr.loc_l[0] = LOCL_INVALID;
    cdr.mode = MODE_SIZE_2340;
    cdr.muted = 0;
    unsafe {
        spu_set_cd_vol(
            cdr.attenuator_l_to_l,
            cdr.attenuator_l_to_r,
            cdr.attenuator_r_to_l,
            cdr.attenuator_r_to_r,
        );
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdrInterrupt() {
    let cdr = unsafe { cdr_mut() };
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let stat = unsafe { &mut *(&raw mut CDR_STAT) };

    if cdr.irq_stat != 0 {
        return;
    }
    if cdr.irq1_pending != 0 {
        unsafe { cdr_update_transfer_buf(cdr, cdra_getBuffer().cast()) };
        set_result_size(cdr, 1);
        cdr.result[0] = cdr.irq1_pending;
        cdr.irq1_pending = 0;
        // Exact match to cdrom.c (note: irq1_pending was just cleared, so always DataReady)
        unsafe { set_irq(cdr, DATA_READY) };
        return;
    }

    set_result_size(cdr, 1);
    cdr.result[0] = cdr.stat_p;

    let cmd = cdr.cmd_in_progress;
    cdr.cmd_in_progress = 0;
    let param_c = cdr.param_c;

    if cmd < 0x100 {
        cdr.ctrl &= !0x80;
        cdr.param_c = 0;
        cdr.cmd = 0;
    }

    let mut not_ready: u16 = 0;
    match cdr.drive_state {
        DRIVESTATE_PREPARE_CD => {
            if cmd > 2 {
                cdr.drive_state = DRIVESTATE_STANDBY;
                cdr.stat_p &= !STATUS_SEEK;
                regs.interrupt &= !(1u32 << PSXINT_CDRLID);
            } else {
                not_ready = CMD_WHILE_NOT_READY;
            }
        }
        DRIVESTATE_LID_OPEN | DRIVESTATE_RESCAN_CD => {
            not_ready = CMD_WHILE_NOT_READY;
        }
        DRIVESTATE_PAUSED if regs.cycle.wrapping_sub(cdr.last_pause_cycles) > 100_000 => {
            set_play_seek_read(&mut cdr.stat_p, 0);
            cdr.result[0] = cdr.stat_p;
        }
        _ => {}
    }

    let mut start_rotating = false;
    let mut seek_time: u32 = 0;
    let mut second_resp_time: u32 = 0;
    let mut irq_stat = ACKNOWLEDGE;
    let mut error: u8 = 0;

    match cmd | not_ready {
        c if c == CDL_NOP || c == CDL_NOP + CMD_WHILE_NOT_READY => {
            if cdr.drive_state != DRIVESTATE_LID_OPEN {
                cdr.stat_p &= !STATUS_SHELLOPEN;
            }
        }

        c if c == CDL_SETLOC => {
            if (cdr.param[0] & 0x0f) > 0x09
                || cdr.param[0] > 0x99
                || (cdr.param[1] & 0x0f) > 0x09
                || cdr.param[1] >= 0x60
                || (cdr.param[2] & 0x0f) > 0x09
                || cdr.param[2] >= 0x75
            {
                cdr.error_retry_hack = cdr.error_retry_hack.wrapping_add(1);
                if cdr.error_retry_hack <= 100 {
                    error = ERROR_BAD_ARGNUM;
                }
            } else {
                let set_loc = [btoi(cdr.param[0]), btoi(cdr.param[1]), btoi(cdr.param[2])];
                if cdr.set_sector[..3] == set_loc && cdr.setloc_pending == 0 {
                    cdr.retry_detected = cdr.retry_detected.wrapping_add(1);
                } else {
                    cdr.retry_detected = 0;
                }
                cdr.set_sector[..3].copy_from_slice(&set_loc);
                cdr.set_sector[3] = 0;
                cdr.setloc_pending = 1;
                cdr.error_retry_hack = 0;
            }
        }

        c if c == CDL_PLAY => {
            stop_cdda(cdr);
            unsafe { stop_reading(cdr) };
            cdr.fast_backward = 0;
            cdr.fast_forward = 0;

            if param_c != 0 && cdr.param[0] != 0 {
                let track = btoi(cdr.param[0]) as i32;
                if track <= cdr.result_tn[1] as i32 {
                    cdr.cur_track = track;
                }
                if unsafe { cdra_getTD(cdr.cur_track, cdr.result_td.as_mut_ptr()) } != -1 {
                    let td = cdr.result_td;
                    seek_time = unsafe { cdr_seek_time(cdr, &td) };
                    cdr.set_sector_play[..3].copy_from_slice(&td[..3]);
                }
            } else if cdr.setloc_pending != 0 {
                let s = cdr.set_sector;
                seek_time = unsafe { cdr_seek_time(cdr, &s) };
                cdr.set_sector_play = s;
            }
            cdr.setloc_pending = 0;

            let pos = cdr.set_sector_play;
            unsafe {
                find_cur_track(cdr, &pos);
                generate_subq(cdr, &pos);
            }
            cdr.loc_l[0] = LOCL_INVALID;
            cdr.subq_forward_sectors = 1;
            cdr.track_changed = 0;
            cdr.file_channel_selected = 0;
            cdr.adpcm_active = 0;
            cdr.report_delay = 60;
            cdr.sectors_read = 0;

            set_play_seek_read(&mut cdr.stat_p, STATUS_SEEK | STATUS_ROTATING);
            cdr.play = 1;
            cdr.drive_state = DRIVESTATE_PLAY_READ;
            cdr.phys_cd_propagations = 0;

            unsafe { cdr_play_read_int(CD_READ_TIME + seek_time, true) };
            start_rotating = true;
        }

        c if c == CDL_FORWARD => {
            irq_stat = COMPLETE;
            cdr.fast_forward = 1;
            cdr.fast_backward = 0;
        }

        c if c == CDL_BACKWARD => {
            irq_stat = COMPLETE;
            cdr.fast_backward = 1;
            cdr.fast_forward = 0;
        }

        c if c == CDL_STANDBY => {
            if cdr.drive_state != DRIVESTATE_STOPPED {
                error = ERROR_BAD_ARGNUM;
            } else {
                second_resp_time = CD_READ_TIME * 125 / 2;
                start_rotating = true;
            }
        }

        c if c == CDL_STANDBY + CMD_PART2 => {
            irq_stat = COMPLETE;
        }

        c if c == CDL_STOP => {
            if cdr.play != 0 {
                unsafe { cdra_getTD(cdr.cur_track, cdr.result_td.as_mut_ptr()) };
                let td = cdr.result_td;
                cdr.set_sector_play[..3].copy_from_slice(&td[..3]);
            }
            stop_cdda(cdr);
            unsafe { stop_reading(cdr) };
            set_play_seek_read(&mut cdr.stat_p, 0);
            cdr.stat_p &= !STATUS_ROTATING;
            cdr.loc_l[0] = LOCL_INVALID;

            second_resp_time = if cdr.drive_state != DRIVESTATE_STOPPED {
                CD_READ_TIME * 30 / 2
            } else {
                0x800
            };
            cdr.drive_state = DRIVESTATE_STOPPED;
        }

        c if c == CDL_STOP + CMD_PART2 => {
            irq_stat = COMPLETE;
        }

        c if c == CDL_PAUSE => {
            if cdr.drive_state == DRIVESTATE_SEEK {
                error = ERROR_NOTREADY;
            } else {
                if cdr.adpcm_active != 0 {
                    cdr.adpcm_active = 0;
                    cdr.xa.nsamples = 0;
                    unsafe { spu_play_adpcm(&raw mut cdr.xa, 1) };
                }
                stop_cdda(cdr);
                unsafe { stop_reading(cdr) };

                let back = cdr.sectors_read.min(4) as u8;
                msfi_sub(&mut cdr.set_sector_play, back);
                cdr.sectors_read = 0;

                if (cdr.stat_p & (STATUS_PLAY | STATUS_READ)) == 0 {
                    second_resp_time = 7000;
                } else {
                    second_resp_time = 2_100_011 + ((cdr.retry_detected & 15) as u32) * 100_001;
                }
                let old_state = cdr.drive_state;
                cdr.drive_state = DRIVESTATE_PAUSED;
                if old_state != DRIVESTATE_PAUSED {
                    cdr.last_pause_cycles = regs.cycle;
                }
            }
        }

        c if c == CDL_PAUSE + CMD_PART2 => {
            irq_stat = COMPLETE;
        }

        c if c == CDL_RESET || c == CDL_RESET + CMD_WHILE_NOT_READY => {
            stop_cdda(cdr);
            unsafe {
                stop_reading(cdr);
                soft_reset(cdr);
            }
            second_resp_time = if not_ready != 0 { 70_000 } else { 4_100_000 };
            start_rotating = true;
        }

        c if c == CDL_RESET + CMD_PART2 || c == CDL_RESET + CMD_PART2 + CMD_WHILE_NOT_READY => {
            irq_stat = COMPLETE;
        }

        c if c == CDL_MUTE => {
            cdr.muted = 1;
            unsafe { spu_set_cd_vol(0, 0, 0, 0) };
        }

        c if c == CDL_DEMUTE => {
            cdr.muted = 0;
            unsafe {
                spu_set_cd_vol(
                    cdr.attenuator_l_to_l,
                    cdr.attenuator_l_to_r,
                    cdr.attenuator_r_to_l,
                    cdr.attenuator_r_to_r,
                );
            }
        }

        c if c == CDL_SETFILTER => {
            cdr.filter_file = cdr.param[0] as i32;
            cdr.filter_channel = cdr.param[1] as i32;
            cdr.file_channel_selected = 0;
        }

        c if c == CDL_SETMODE || c == CDL_SETMODE + CMD_WHILE_NOT_READY => {
            cdr.mode = cdr.param[0];
        }

        c if c == CDL_GETPARAM || c == CDL_GETPARAM + CMD_WHILE_NOT_READY => {
            set_result_size(cdr, 5);
            cdr.result[1] = cdr.mode;
            cdr.result[2] = 0;
            cdr.result[3] = cdr.filter_file as u8;
            cdr.result[4] = cdr.filter_channel as u8;
        }

        c if c == CDL_GETLOCL => {
            if cdr.loc_l[0] == LOCL_INVALID {
                error = 0x80;
            } else {
                set_result_size(cdr, 8);
                cdr.result[..8].copy_from_slice(&cdr.loc_l);
            }
        }

        c if c == CDL_GETLOCP => {
            set_result_size(cdr, 8);
            cdr.result[0] = cdr.subq.track;
            cdr.result[1] = cdr.subq.index;
            cdr.result[2..5].copy_from_slice(&cdr.subq.relative);
            cdr.result[5..8].copy_from_slice(&cdr.subq.absolute);
        }

        c if c == CDL_READT => {
            second_resp_time = CD_READ_TIME * 290 / 4;
            start_rotating = true;
        }

        c if c == CDL_READT + CMD_PART2 => {
            irq_stat = COMPLETE;
        }

        c if c == CDL_GETTN => {
            let ret = unsafe { cdra_getTN(cdr.result_tn.as_mut_ptr()) };
            debug_assert!(ret == 0);
            set_result_size(cdr, 3);
            cdr.result[1] = itob(cdr.result_tn[0]);
            cdr.result[2] = itob(cdr.result_tn[1]);
        }

        c if c == CDL_GETTD => {
            cdr.track = btoi(cdr.param[0]);
            if unsafe { cdra_getTD(cdr.track as c_int, cdr.result_td.as_mut_ptr()) } != 0 {
                error = ERROR_BAD_ARGVAL;
            } else {
                set_result_size(cdr, 3);
                cdr.result[1] = itob(cdr.result_td[0]);
                cdr.result[2] = itob(cdr.result_td[1]);
            }
        }

        c if c == CDL_SEEKL || c == CDL_SEEKP => {
            stop_cdda(cdr);
            unsafe { stop_reading(cdr) };
            set_play_seek_read(&mut cdr.stat_p, STATUS_SEEK | STATUS_ROTATING);

            let s = cdr.set_sector;
            if !unsafe { can_do_turbo(cdr) } {
                seek_time = unsafe { cdr_seek_time(cdr, &s) };
            }
            cdr.set_sector_play = s;
            cdr.drive_state = DRIVESTATE_SEEK;
            unsafe {
                cdra_prefetch(
                    cdr.set_sector_play[0],
                    cdr.set_sector_play[1],
                    cdr.set_sector_play[2],
                    0,
                );
            }
            second_resp_time = CD_READ_TIME + seek_time;
            start_rotating = true;
        }

        c if c == CDL_SEEKL + CMD_PART2 || c == CDL_SEEKP + CMD_PART2 => {
            set_play_seek_read(&mut cdr.stat_p, 0);
            cdr.result[0] = cdr.stat_p;
            irq_stat = COMPLETE;

            let pos = cdr.set_sector_play;
            unsafe { find_cur_track(cdr, &pos) };
            if unsafe { read_track(cdr, &pos) } {
                let buf = unsafe { cdra_getBuffer() }.cast::<u8>();
                if !buf.is_null() {
                    unsafe { ptr::copy_nonoverlapping(buf, cdr.loc_l.as_mut_ptr(), 8) };
                }
            }
            unsafe { update_subq(cdr, &pos) };
            cdr.drive_state = DRIVESTATE_STANDBY;
            cdr.track_changed = 0;
            cdr.last_read_seek_cycles = regs.cycle;
        }

        c if c == CDL_TEST || c == CDL_TEST + CMD_WHILE_NOT_READY => match cdr.param[0] {
            0x20 => {
                set_result_size(cdr, 4);
                cdr.result[..4].copy_from_slice(&TEST20);
            }
            0x22 => {
                set_result_size(cdr, 8);
                cdr.result[..4].copy_from_slice(&TEST22[..4]);
            }
            0x23 | 0x24 => {
                set_result_size(cdr, 8);
                cdr.result[..4].copy_from_slice(&TEST23[..4]);
            }
            0x60 => {
                let addr = ((cdr.param[2] as u16) << 8) | (cdr.param[1] as u16);
                set_result_size(cdr, 1);
                cdr.result[0] = 0;
                if addr == 0x050 {
                    cdr.result[0] = 1 | if stat.kind == CDRT_DATA { 0x40 } else { 0 };
                }
            }
            _ => {}
        },

        c if c == CDL_ID => {
            second_resp_time = 20480;
        }

        c if c == CDL_ID + CMD_PART2 => {
            set_result_size(cdr, 8);
            cdr.result[0] = cdr.stat_p;
            cdr.result[1] = 0;
            cdr.result[2] = 0;
            cdr.result[3] = 0;

            *stat = CdrStat::zero();
            let id = unsafe { &CdromId };
            if unsafe { cdra_getStatus(stat) } != 0
                || stat.kind == CDRT_UNKNOWN
                || stat.kind == 0xff
            {
                cdr.result[0] = 0x08;
                cdr.result[1] = if stat.nodisk != 0 { 0x40 } else { 0x80 };
            } else {
                if stat.kind == CDRT_CDDA {
                    cdr.result[1] |= 0x10;
                }
                if id[0] == 0 {
                    cdr.result[1] |= 0x80;
                } else if stat.mode1 == 0 {
                    cdr.result[2] = 0x20;
                }
            }
            cdr.result[0] |= (cdr.result[1] >> 4) & 0x08;

            if unsafe { kameno_config_slow_boot() } == 1 {
                cdr.result[4..8].copy_from_slice(b"PCSX");
            } else {
                cdr.result[4] = b'S';
                cdr.result[5] = b'C';
                cdr.result[6] = b'E';
                cdr.result[7] = if unsafe { kameno_psx_type() } == PSX_TYPE_PAL {
                    b'E'
                } else if id[2] == b'P' || id[2] == b'p' {
                    b'I'
                } else {
                    b'A'
                };
            }
            irq_stat = if (cdr.result[0] & 8) != 0 {
                DISK_ERROR
            } else {
                COMPLETE
            };
        }

        c if c == CDL_INIT || c == CDL_INIT + CMD_WHILE_NOT_READY => {
            stop_cdda(cdr);
            unsafe { stop_reading(cdr) };
            set_play_seek_read(&mut cdr.stat_p, 0);
            cdr.stat_p |= STATUS_SHELLOPEN;
            cdr.drive_state = DRIVESTATE_RESCAN_CD;
            regs.set_event(PSXINT_CDRLID, 20480);
            start_rotating = true;
        }

        c if c == CDL_GETQ || c == CDL_GETQ + CMD_WHILE_NOT_READY => {}

        c if c == CDL_READTOC || c == CDL_READTOC + CMD_WHILE_NOT_READY => {
            cdr.loc_l[0] = LOCL_INVALID;
            second_resp_time = CD_READ_TIME * 180 / 4;
            if unsafe { kameno_config_hle() } == 0 && unsafe { kameno_config_slow_boot() } != 0 {
                second_resp_time += CD_READ_TIME * 75 * 2;
                if (regs.pc >> 28) == 0x0b {
                    second_resp_time += CD_READ_TIME * 75 * 3;
                }
            }
            start_rotating = true;
        }

        c if c == CDL_READTOC + CMD_PART2
            || c == CDL_READTOC + CMD_PART2 + CMD_WHILE_NOT_READY =>
        {
            irq_stat = COMPLETE;
        }

        c if c == CDL_READN || c == CDL_READS => {
            if !(cdr.reading != 0 && cdr.setloc_pending == 0) {
                let target = if cdr.setloc_pending != 0 {
                    cdr.set_sector
                } else {
                    cdr.set_sector_play
                };
                unsafe { find_cur_track(cdr, &target) };

                if stat.kind != CDRT_DATA && (cdr.mode & MODE_CDDA) == 0 {
                    error = ERROR_INVALIDCMD;
                } else {
                    stop_cdda(cdr);
                    if cdr.setloc_pending != 0 {
                        let s = cdr.set_sector;
                        seek_time = unsafe { cdr_seek_time(cdr, &s) };
                        cdr.set_sector_play = s;
                        cdr.setloc_pending = 0;
                    }
                    cdr.reading = 1;
                    cdr.file_channel_selected = 0;
                    cdr.adpcm_active = 0;

                    let pos = cdr.set_sector_play;
                    unsafe { update_subq(cdr, &pos) };
                    cdr.loc_l[0] = LOCL_INVALID;
                    cdr.subq_forward_sectors = 1;
                    cdr.sectors_read = 0;
                    cdr.drive_state = DRIVESTATE_SEEK;
                    cdr.phys_cd_propagations = 0;
                    unsafe { cdra_prefetch(pos[0], pos[1], pos[2], 0) };

                    let mut cycles = if (cdr.mode & MODE_SPEED) != 0 {
                        CD_READ_TIME
                    } else {
                        CD_READ_TIME * 2
                    };
                    cycles += seek_time;
                    if unsafe { kameno_config_cdr_read_timing() } != 0 {
                        cycles = unsafe { cdr_align_timing_hack(cycles) };
                    } else if unsafe { can_do_turbo(cdr) } {
                        cycles = CD_READ_TIME / 2;
                    }
                    unsafe { cdr_play_read_int(cycles, true) };

                    set_play_seek_read(&mut cdr.stat_p, STATUS_SEEK);
                    start_rotating = true;
                }
            }
        }

        _ => {
            error = ERROR_INVALIDCMD;
        }
    }

    if error != 0 {
        set_result_size(cdr, 2);
        cdr.result[0] = cdr.stat_p | STATUS_ERROR;
        cdr.result[1] = if not_ready != 0 { ERROR_NOTREADY } else { error };
        irq_stat = DISK_ERROR;
    }

    if cdr.drive_state == DRIVESTATE_STOPPED && start_rotating {
        cdr.drive_state = DRIVESTATE_STANDBY;
        cdr.stat_p |= STATUS_ROTATING;
    }

    if second_resp_time != 0 {
        cdr.cmd_in_progress = cmd | 0x100;
        regs.set_event(PSXINT_CDR, second_resp_time);
    } else if cdr.cmd != 0 && cdr.cmd != (cmd & 0xff) as u8 {
        cdr.cmd_in_progress = cdr.cmd as u16;
    }

    unsafe { set_irq(cdr, irq_stat) };
}

unsafe fn cdr_read_interrupt_set_result(cdr: &mut CdrState, result: u8) {
    if cdr.irq_stat != 0 {
        cdr.irq1_pending = result;
        if cdr.adpcm_active == 0 {
            let regs = unsafe { &mut *(&raw mut psxRegs) };
            regs.int_cycle[PSXINT_CDREAD].s_cycle = regs.int_cycle[PSXINT_CDREAD]
                .s_cycle
                .wrapping_add(CD_READ_TIME / 10);
        }
        return;
    }
    set_result_size(cdr, 1);
    cdr.result[0] = result;
    unsafe {
        set_irq(
            cdr,
            if (result & STATUS_ERROR) != 0 {
                DISK_ERROR
            } else {
                DATA_READY
            },
        );
    }
}

unsafe fn cdr_update_transfer_buf(cdr: &mut CdrState, buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        ptr::copy_nonoverlapping(buf, cdr.transfer.as_mut_ptr(), DATA_SIZE);
        CheckPPFCache(
            cdr.transfer.as_mut_ptr(),
            cdr.prev[0],
            cdr.prev[1],
            cdr.prev[2],
        );
    }
}

unsafe fn cdr_read_interrupt(cdr: &mut CdrState) {
    let mut subq_pos = [
        cdr.set_sector_play[0],
        cdr.set_sector_play[1],
        cdr.set_sector_play[2],
    ];
    msfi_add(&mut subq_pos, cdr.subq_forward_sectors);
    unsafe { update_subq(cdr, &subq_pos) };
    if cdr.subq_forward_sectors < SUBQ_FORWARD_SECTORS {
        cdr.subq_forward_sectors += 1;
        let delay = if (cdr.mode & MODE_SPEED) != 0 {
            CD_READ_TIME / 2
        } else {
            CD_READ_TIME
        };
        unsafe { cdr_play_read_int(delay, false) };
        return;
    }

    set_play_seek_read(&mut cdr.stat_p, STATUS_READ | STATUS_ROTATING);
    cdr.drive_state = DRIVESTATE_PLAY_READ;
    cdr.sectors_read = cdr.sectors_read.wrapping_add(1);

    let pos = cdr.set_sector_play;
    let mut buf: *const u8 = ptr::null();
    let mut read_ok = unsafe { read_track(cdr, &pos) };
    if read_ok {
        buf = unsafe { cdra_getBuffer() }.cast::<u8>();
        if buf.is_null() {
            read_ok = false;
        }
    }
    if !read_ok {
        let res = cdr.stat_p | STATUS_ERROR;
        unsafe { cdr_read_interrupt_set_result(cdr, res) };
        cdr.drive_state = DRIVESTATE_PAUSED;
        return;
    }

    unsafe { ptr::copy_nonoverlapping(buf, cdr.loc_l.as_mut_ptr(), 8) };
    if cdr.irq_stat == 0 && cdr.irq1_pending == 0 {
        unsafe { cdr_update_transfer_buf(cdr, buf) };
    }

    let buf3 = unsafe { *buf.add(3) };
    let sub_file = unsafe { *buf.add(4) };
    let sub_chan = unsafe { *buf.add(5) };
    let sub_mode = unsafe { *buf.add(6) };
    let mut deliver_data = true;

    // Try to process as XA-ADPCM
    if (cdr.mode & MODE_STRSND) != 0
        && buf3 == 2
        && (sub_mode & 0x44) == 0x44
        && ((cdr.mode & MODE_SF) == 0
            || (sub_file as i32 == cdr.filter_file && sub_chan as i32 == cdr.filter_channel))
        && (sub_chan & 0x80) == 0
    {
        let accepted = if cdr.file_channel_selected == 0 {
            cdr.cur_file = sub_file;
            cdr.cur_channel = sub_chan;
            cdr.file_channel_selected = 1;
            true
        } else {
            sub_file == cdr.cur_file && sub_chan == cdr.cur_channel
        };

        if accepted {
            deliver_data = false;
            if unsafe { kameno_config_xa() } == 0 {
                let is_start = c_int::from(cdr.adpcm_active == 0);
                let rc = unsafe { xa_decode_sector(&raw mut cdr.xa, buf.add(4), is_start) };
                cdr.adpcm_active = u8::from(rc == 0);
                if cdr.adpcm_active != 0 {
                    unsafe { spu_play_adpcm(&raw mut cdr.xa, is_start) };
                }
            }
        }
    }

    if (cdr.mode & MODE_SF) != 0 && (sub_mode & 0x44) == 0x44 {
        deliver_data = false;
    }
    if (cdr.mode & MODE_SIZE_2340) == 0 && buf3 != 1 && buf3 != 2 {
        deliver_data = false;
    }

    if deliver_data {
        let stat_p = cdr.stat_p;
        unsafe { cdr_read_interrupt_set_result(cdr, stat_p) };
    }

    msfi_add(&mut cdr.set_sector_play, 1);
    unsafe {
        cdra_prefetch(
            cdr.set_sector_play[0],
            cdr.set_sector_play[1],
            cdr.set_sector_play[2],
            0,
        );
        let delay = if (cdr.mode & MODE_SPEED) != 0 {
            CD_READ_TIME / 2
        } else {
            CD_READ_TIME
        };
        cdr_play_read_int(delay, false);
    }
}

// ---------------------------------------------------------------------------
// I/O registers (0x1f801800 .. 0x1f801803)
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdrRead0() -> u8 {
    let cdr = unsafe { cdr_mut() };
    cdr.ctrl &= !0x64;
    cdr.ctrl |= cdr.adpcm_active << 2;
    cdr.ctrl |= cdr.result_ready << 5;
    let diff = (cdr.fifo_offset as i32).wrapping_sub(cdr.fifo_size as i32);
    cdr.ctrl |= ((diff >> 31) as u8) & 0x40;
    cdr.ctrl |= 0x18;

    let regs = unsafe { &mut *(&raw mut psxRegs) };
    if !regs.ptrs.psx_h.is_null() {
        unsafe { *regs.hw_u8_mut(0x1800) = cdr.ctrl };
    }
    cdr.ctrl
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdrWrite0(rt: u8) {
    let cdr = unsafe { cdr_mut() };
    cdr.ctrl = (rt & 3) | (cdr.ctrl & !3);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdrRead1() -> u8 {
    let cdr = unsafe { cdr_mut() };
    let val = if (cdr.result_p & 0x0f) < cdr.result_c {
        cdr.result[(cdr.result_p & 0x0f) as usize]
    } else {
        0
    };
    cdr.result_p = cdr.result_p.wrapping_add(1);
    if cdr.result_p == cdr.result_c {
        cdr.result_ready = 0;
    }
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    if !regs.ptrs.psx_h.is_null() {
        unsafe { *regs.hw_u8_mut(0x1801) = val };
    }
    val
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdrWrite1(rt: u8) {
    let cdr = unsafe { cdr_mut() };
    match cdr.ctrl & 3 {
        0 => {}
        3 => {
            cdr.attenuator_r_to_r_t = rt;
            return;
        }
        _ => return,
    }

    cdr.result_ready = 0;
    cdr.ctrl |= 0x80;

    let regs = unsafe { &mut *(&raw mut psxRegs) };
    if cdr.cmd_in_progress == 0 {
        cdr.cmd_in_progress = rt as u16;
        regs.set_event(PSXINT_CDR, 5000);
    } else if cdr.cmd_in_progress < 0x100 {
        cdr.cmd_in_progress = rt as u16;
    } else if rt != (cdr.cmd_in_progress & 0xff) as u8
        && regs.event_cycles[PSXINT_CDR].wrapping_sub(regs.cycle) > 20_000
    {
        cdr.cmd_in_progress = rt as u16;
        regs.set_event(PSXINT_CDR, 20_000);
    }
    cdr.cmd = rt;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdrRead2() -> u8 {
    let cdr = unsafe { cdr_mut() };
    if cdr.fifo_offset < cdr.fifo_size {
        let off = cdr.fifo_offset as usize;
        cdr.fifo_offset += 1;
        cdr.transfer[off]
    } else {
        cdr.transfer[0x920]
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdrWrite2(rt: u8) {
    let cdr = unsafe { cdr_mut() };
    match cdr.ctrl & 3 {
        0 => {
            if cdr.param_c < 8 {
                cdr.param[cdr.param_c as usize] = rt;
                cdr.param_c += 1;
            }
        }
        1 => {
            cdr.irq_mask = rt;
            let stat = cdr.irq_stat;
            unsafe { set_irq(cdr, stat) };
        }
        2 => cdr.attenuator_l_to_l_t = rt,
        3 => cdr.attenuator_r_to_l_t = rt,
        _ => {}
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdrRead3() -> u8 {
    let cdr = unsafe { cdr_mut() };
    let val = if (cdr.ctrl & 1) != 0 {
        cdr.irq_stat | 0xe0
    } else {
        cdr.irq_mask | 0xe0
    };
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    if !regs.ptrs.psx_h.is_null() {
        unsafe { *regs.hw_u8_mut(0x1803) = val };
    }
    val
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdrWrite3(rt: u8) {
    let cdr = unsafe { cdr_mut() };
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    match cdr.ctrl & 3 {
        0 => {}
        1 => {
            if (cdr.irq_stat & rt) != 0 {
                let next_cycle = regs.int_cycle[PSXINT_CDR]
                    .s_cycle
                    .wrapping_add(regs.int_cycle[PSXINT_CDR].cycle);
                let pending = (regs.interrupt & (1u32 << PSXINT_CDR)) != 0;
                if !pending && (cdr.cmd_in_progress != 0 || cdr.irq1_pending != 0) {
                    let c = if cdr.cmd_in_progress != 0 {
                        let elapsed = regs.cycle.wrapping_sub(next_cycle) as i32;
                        (2048 - elapsed).max(512) as u32
                    } else {
                        2048
                    };
                    regs.set_event(PSXINT_CDR, c);
                }
            }
            cdr.irq_stat &= !rt;
            if (rt & 0x40) != 0 {
                cdr.param_c = 0;
            }
            return;
        }
        2 => {
            cdr.attenuator_l_to_r_t = rt;
            return;
        }
        3 => {
            if (rt & 0x20) != 0 {
                let ll = cdr.attenuator_l_to_l_t;
                let lr = cdr.attenuator_l_to_r_t;
                let rl = cdr.attenuator_r_to_l_t;
                let rr = cdr.attenuator_r_to_r_t;
                if ll == cdr.attenuator_l_to_l
                    && lr == cdr.attenuator_l_to_r
                    && rl == cdr.attenuator_r_to_l
                    && rr == cdr.attenuator_r_to_r
                {
                    return;
                }
                cdr.attenuator_l_to_l = ll;
                cdr.attenuator_l_to_r = lr;
                cdr.attenuator_r_to_l = rl;
                cdr.attenuator_r_to_r = rr;
                unsafe { spu_set_cd_vol(ll, lr, rl, rr) };
            }
            return;
        }
        _ => return,
    }

    if (rt & 0x80) != 0 && cdr.fifo_offset < cdr.fifo_size {
        // already active
    } else if (rt & 0x80) != 0 {
        match cdr.mode & (MODE_SIZE_2328 | MODE_SIZE_2340) {
            MODE_SIZE_2328 | 0x00 => {
                cdr.fifo_offset = 12;
                cdr.fifo_size = 2048 + 12;
            }
            _ => {
                cdr.fifo_offset = 0;
                cdr.fifo_size = 2340;
            }
        }
    } else if (rt & 0xc0) == 0 {
        cdr.fifo_offset = DATA_SIZE as u16;
    }
}

// ---------------------------------------------------------------------------
// DMA channel 3, reset, freeze, lid
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxDma3(mut madr: u32, bcr: u32, chcr: u32) {
    let cdr = unsafe { cdr_mut() };
    let regs = unsafe { &mut *(&raw mut psxRegs) };

    if (chcr & 0x7100_0000) == 0x1100_0000 {
        madr &= !3;
        let (ptr, max_words) = regs.get_dma_ram(madr);
        if !ptr.is_null() {
            let cdsize = (bcr.wrapping_sub(1) & 0xffff).wrapping_add(1) * 4;
            let mut size = (DATA_SIZE as i32) - (cdr.fifo_offset as i32);
            if size > cdsize as i32 {
                size = cdsize as i32;
            }
            if size > (max_words * 4) as i32 {
                size = (max_words * 4) as i32;
            }
            if size > 0 {
                unsafe {
                    ptr::copy_nonoverlapping(
                        cdr.transfer.as_ptr().add(cdr.fifo_offset as usize),
                        ptr,
                        size as usize,
                    );
                }
                cdr.fifo_offset += size as u16;
            }
            if size < cdsize as i32 {
                let done = size.max(0) as usize;
                unsafe {
                    ptr.add(done)
                        .write_bytes(cdr.transfer[0x920], (cdsize as usize) - done);
                }
            }
            let cpu = unsafe { psxCpu };
            if !cpu.is_null()
                && let Some(clear) = unsafe { (*cpu).clear }
            {
                unsafe { clear(madr, cdsize / 4) };
            }

            let cycles = (cdsize / 4) * 24;
            regs.set_event(PSXINT_CDRDMA, cycles);

            unsafe { *regs.hw_u32_mut(0x10b8) &= !0x1000_0000 };
            if (chcr & 0x100) != 0 {
                unsafe {
                    *regs.hw_u32_mut(0x10b0) = madr.wrapping_add(cdsize);
                    *regs.hw_u32_mut(0x10b4) &= 0xffff_0000;
                }
            } else {
                regs.gte_busy_refresh(cycles.wrapping_sub(20));
                regs.cycle = regs.cycle.wrapping_add(cycles.wrapping_sub(20));
            }
            if unsafe { can_do_turbo(cdr) } && cdr.reading != 0 && cdr.fifo_offset >= 2048 {
                unsafe { cdr_play_read_int(cycles + 4096, true) };
            }
            return;
        }
    }

    unsafe {
        *regs.hw_u32_mut(0x10b8) &= !0x0100_0000;
        regs.dma_interrupt(3);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdrDmaInterrupt() {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    if (unsafe { regs.hw_u32(0x10b8) } & 0x0100_0000) != 0 {
        unsafe {
            *regs.hw_u32_mut(0x10b8) &= !0x0100_0000;
            regs.dma_interrupt(3);
        }
    }
}

unsafe fn get_cd_info(cdr: &mut CdrState) {
    unsafe {
        cdra_getTN(cdr.result_tn.as_mut_ptr());
        cdra_getTD(0, cdr.set_sector_end.as_mut_ptr());
        cdra_getStatus(&raw mut CDR_STAT);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdrReset() {
    let cdr = unsafe { cdr_mut() };
    unsafe { ptr::write_bytes(cdr as *mut CdrState, 0, 1) };
    cdr.cur_track = 1;
    cdr.filter_file = 0;
    cdr.filter_channel = 0;
    cdr.irq_mask = 0x1f;
    cdr.irq_stat = NO_INTR;

    cdr.attenuator_l_to_l = 0x80;
    cdr.attenuator_l_to_r = 0x00;
    cdr.attenuator_r_to_l = 0x00;
    cdr.attenuator_r_to_r = 0x80;

    unsafe {
        soft_reset(cdr);
        get_cd_info(cdr);
    }
    cdr.stat_p |= STATUS_SHELLOPEN;
}

unsafe fn gzfreeze(f: *mut c_void, mode: c_int, ptr: *mut u8, size: usize) {
    if mode == 1 {
        if let Some(write) = unsafe { SaveFuncs.write } {
            unsafe { write(f, ptr.cast(), size as u32) };
        }
    } else if mode == 0
        && let Some(read) = unsafe { SaveFuncs.read }
    {
        unsafe { read(f, ptr.cast(), size as u32) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cdrFreeze(f: *mut c_void, mode: c_int) -> c_int {
    let cdr = unsafe { cdr_mut() };
    let mut tmp: u32 = 0;

    cdr.freeze_ver = 0x6364_7203;
    unsafe { gzfreeze(f, mode, (cdr as *mut CdrState).cast(), size_of::<CdrState>()) };

    if mode == 1 {
        cdr.param_p = cdr.param_c;
        tmp = cdr.fifo_offset as u32;
    }
    unsafe { gzfreeze(f, mode, (&raw mut tmp).cast(), size_of::<u32>()) };

    if mode == 0 {
        unsafe { get_cd_info(cdr) };
        cdr.fifo_offset = if (tmp as usize) < DATA_SIZE {
            tmp as u16
        } else {
            DATA_SIZE as u16
        };
        cdr.fifo_size = if (cdr.mode & MODE_SIZE_2340) != 0 {
            2340
        } else {
            2048 + 12
        };
        if cdr.subq_forward_sectors > SUBQ_FORWARD_SECTORS {
            cdr.subq_forward_sectors = SUBQ_FORWARD_SECTORS;
        }

        let mut tmpp = [cdr.prev[0], cdr.prev[1], cdr.prev[2]];
        if cdr.freeze_ver < 0x6364_7203 {
            tmpp[0] = btoi(tmpp[0]);
            tmpp[1] = btoi(tmpp[1]);
            tmpp[2] = btoi(tmpp[2]);
        }
        cdr.prev[0] = 0xff;
        if tmpp[0] != 0xff {
            unsafe { read_track(cdr, &tmpp) };
        }
        if cdr.play != 0 {
            if cdr.freeze_ver < 0x6364_7202 {
                cdr.set_sector_play[..3].copy_from_slice(&cdr.set_sector[..3]);
            }
            let pos = cdr.set_sector_play;
            unsafe { find_cur_track(cdr, &pos) };
        }
        let (ll, lr, rl, rr) = if cdr.muted == 0 {
            (
                cdr.attenuator_l_to_l,
                cdr.attenuator_l_to_r,
                cdr.attenuator_r_to_l,
                cdr.attenuator_r_to_r,
            )
        } else {
            (0, 0, 0, 0)
        };
        unsafe { spu_set_cd_vol(ll, lr, rl, rr) };
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn LidInterrupt() {
    let cdr = unsafe { cdr_mut() };
    unsafe {
        get_cd_info(cdr);
        cdrLidSeekInterrupt();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bcd_and_msf_math() {
        assert_eq!(btoi(0x00), 0);
        assert_eq!(btoi(0x59), 59);
        assert_eq!(btoi(0x74), 74);
        assert_eq!(itob(0), 0x00);
        assert_eq!(itob(59), 0x59);
        assert_eq!(itob(74), 0x74);

        assert_eq!(msf2sec(&[0, 2, 0]), 150);
        assert_eq!(msf2sect(0, 2, 0), 0);
        assert_eq!(lba2msf(150), [0, 2, 0]);
        assert_eq!(lba2msf(75 * 60 + 75 * 2 + 16), [1, 2, 16]);

        let mut msf = [0, 59, 74];
        msfi_add(&mut msf, 1);
        assert_eq!(msf, [1, 0, 0]);
        msfi_sub(&mut msf, 1);
        assert_eq!(msf, [0, 60, 74]); // matches C msfiSub behavior
    }

    #[test]
    fn register_index_and_param_fifo() {
        unsafe {
            assert_eq!(ps1_cdr_alloc(), 0);
            cdrReset();
            cdrWrite0(0);
            cdrWrite2(0x12);
            cdrWrite2(0x34);
            assert_eq!(cdr_mut().param_c, 2);
            assert_eq!(cdr_mut().param[0], 0x12);
            assert_eq!(cdr_mut().param[1], 0x34);

            // Mask register (index 1, reg 2) and read back (index 0, reg 3)
            cdrWrite0(1);
            cdrWrite2(0x07);
            cdrWrite0(0);
            assert_eq!(cdrRead3(), 0xe7);

            // Clear parameter FIFO via index 1, reg 3 bit 6
            cdrWrite0(1);
            cdrWrite3(0x40);
            assert_eq!(cdr_mut().param_c, 0);

            ps1_cdr_free();
        }
    }
}
