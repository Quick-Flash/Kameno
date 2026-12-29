// SPDX-License-Identifier: GPL-3.0-or-later

//! PlayStation SIO0 serial interface (controllers and memory cards) (`sio.h`).
//!
//! Replaces `core/libpcsxcore/sio.c` with matching C ABI symbols.

use core::cell::UnsafeCell;
use core::ffi::{c_char, c_void};
use core::ptr;

use crate::pad_sio::{PAD1_poll, PAD1_startPoll, PAD2_poll, PAD2_startPoll};
use crate::regs::{PSXINT_SIO, psxRegs};

// Status flags
const TX_RDY: u16 = 0x0001;
const RX_RDY: u16 = 0x0002;
const TX_EMPTY: u16 = 0x0004;
const IRQ: u16 = 0x0200;

// Control flags
const CTRL_SEL: u16 = 0x0002;
const CTRL_ACK: u16 = 0x0010;
const CTRL_RESET: u16 = 0x0040;
const CTRL_RX_IRQ: u16 = 0x0800;
const CTRL_ACK_IRQ: u16 = 0x1000;

const SIO_CYCLES: u32 = 535;
const CARD_HDR: [u8; 4] = [0xff, 0x08, 0x5a, 0x5d];

#[unsafe(no_mangle)]
pub static mut Mcd1Data: *mut u8 = ptr::null_mut();
#[unsafe(no_mangle)]
pub static mut Mcd2Data: *mut u8 = ptr::null_mut();
#[unsafe(no_mangle)]
pub static mut McdDisable: [u8; 2] = [0; 2];
#[unsafe(no_mangle)]
pub static mut McdFlag: [u8; 2] = [0; 2];

unsafe extern "C" {
    fn kameno_mcd_written(data: *const c_char, adr: u32, size: i32);
    fn kameno_gzfreeze(f: *mut c_void, mode: i32, ptr: *mut c_void, size: u32);
}

struct SioState {
    buf: [u8; 256],
    bufcount: u32,
    parp: u32,
    mcdst: u32,
    rdwr: u32,
    adr_h: u8,
    adr_l: u8,
    padst: u32,
}

impl SioState {
    const fn new() -> Self {
        Self {
            buf: [0; 256],
            bufcount: 0,
            parp: 0,
            mcdst: 0,
            rdwr: 0,
            adr_h: 0,
            adr_l: 0,
            padst: 0,
        }
    }
}

struct SyncSio(UnsafeCell<SioState>);
// SAFETY: SIO is only accessed on the PS1 core thread.
unsafe impl Sync for SyncSio {}

static STATE: SyncSio = SyncSio(UnsafeCell::new(SioState::new()));

#[inline(always)]
unsafe fn stat_reg_mut() -> &'static mut u16 {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    unsafe { regs.hw_u16_mut(0x1044) }
}

#[inline(always)]
unsafe fn mode_reg_mut() -> &'static mut u16 {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    unsafe { regs.hw_u16_mut(0x1048) }
}

#[inline(always)]
unsafe fn ctrl_reg_mut() -> &'static mut u16 {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    unsafe { regs.hw_u16_mut(0x104a) }
}

#[inline(always)]
unsafe fn baud_reg_mut() -> &'static mut u16 {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    unsafe { regs.hw_u16_mut(0x104e) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioWrite8(value: u8) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let s = unsafe { &mut *STATE.0.get() };
    let ctrl = unsafe { *ctrl_reg_mut() };
    let port = usize::from((ctrl >> 13) & 1);
    let mut more_data: i32 = 0;

    match s.padst {
        1 => {
            if (value & 0x40) == 0x40 {
                s.padst = 2;
                s.parp = 1;
                match ctrl & 0x2002 {
                    0x0002 => s.buf[1] = unsafe { PAD1_poll(value, &raw mut more_data) },
                    0x2002 => s.buf[1] = unsafe { PAD2_poll(value, &raw mut more_data) },
                    _ => {}
                }
                if more_data != 0 {
                    s.bufcount = s.parp + 1;
                    regs.set_event(PSXINT_SIO, SIO_CYCLES);
                }
            } else {
                s.padst = 0;
            }
            return;
        }
        2 => {
            if s.parp < 255 {
                s.parp += 1;
            }
            let p = s.parp as usize;
            match ctrl & 0x2002 {
                0x0002 => s.buf[p] = unsafe { PAD1_poll(value, &raw mut more_data) },
                0x2002 => s.buf[p] = unsafe { PAD2_poll(value, &raw mut more_data) },
                _ => {}
            }
            if more_data != 0 {
                s.bufcount = s.parp + 1;
            }
            if ((ctrl & CTRL_ACK_IRQ) != 0 && more_data != 0) || (ctrl & CTRL_RX_IRQ) != 0 {
                regs.set_event(PSXINT_SIO, SIO_CYCLES);
            }
            return;
        }
        _ => {}
    }

    match s.mcdst {
        1 => {
            regs.set_event(PSXINT_SIO, SIO_CYCLES);
            if s.rdwr != 0 {
                s.parp += 1;
                return;
            }
            s.parp = 1;
            match value {
                0x52 => s.rdwr = 1,
                0x57 => s.rdwr = 2,
                _ => s.mcdst = 0,
            }
            return;
        }
        2 => {
            regs.set_event(PSXINT_SIO, SIO_CYCLES);
            s.adr_h = value;
            s.buf[0] = 0;
            s.parp = 0;
            s.bufcount = 1;
            s.mcdst = 3;
            return;
        }
        3 => {
            regs.set_event(PSXINT_SIO, SIO_CYCLES);
            s.adr_l = value;
            s.buf[0] = s.adr_h;
            s.parp = 0;
            s.bufcount = 1;
            s.mcdst = 4;
            return;
        }
        4 => {
            regs.set_event(PSXINT_SIO, SIO_CYCLES);
            s.parp = 0;
            match s.rdwr {
                1 => {
                    s.buf[0] = 0x5c;
                    s.buf[1] = 0x5d;
                    s.buf[2] = s.adr_h;
                    s.buf[3] = s.adr_l;
                    let off = (usize::from(s.adr_l) | (usize::from(s.adr_h) << 8)) * 128;
                    let src = match ctrl & 0x2002 {
                        0x0002 => unsafe { Mcd1Data },
                        0x2002 => unsafe { Mcd2Data },
                        _ => ptr::null_mut(),
                    };
                    if !src.is_null() {
                        unsafe { ptr::copy_nonoverlapping(src.add(off), s.buf.as_mut_ptr().add(4), 128) };
                    }
                    let mut xor = 0u8;
                    for &b in &s.buf[2..132] {
                        xor ^= b;
                    }
                    s.buf[132] = xor;
                    s.buf[133] = 0x47;
                    s.bufcount = 133;
                }
                2 => {
                    s.buf[0] = s.adr_l;
                    s.buf[1] = value;
                    s.buf[129] = 0x5c;
                    s.buf[130] = 0x5d;
                    s.buf[131] = 0x47;
                    s.bufcount = 131;
                }
                _ => {}
            }
            s.mcdst = 5;
            return;
        }
        5 => {
            s.parp += 1;
            if s.rdwr == 2 && s.parp == 129 {
                unsafe { McdFlag[port] &= !8 };
            }
            if s.rdwr == 2 && s.parp < 128 {
                s.buf[(s.parp + 1) as usize] = value;
            }
            regs.set_event(PSXINT_SIO, SIO_CYCLES);
            return;
        }
        _ => {}
    }

    match value {
        0x01 => {
            unsafe { *stat_reg_mut() |= RX_RDY };
            match ctrl & 0x2002 {
                0x0002 => s.buf[0] = unsafe { PAD1_startPoll() },
                0x2002 => s.buf[0] = unsafe { PAD2_startPoll() },
                _ => {}
            }
            s.bufcount = 1;
            s.parp = 0;
            s.padst = 1;
            regs.set_event(PSXINT_SIO, SIO_CYCLES);
        }
        0x81 if unsafe { McdDisable[port] == 0 } => {
            s.buf[..4].copy_from_slice(&CARD_HDR);
            s.buf[1] = unsafe { McdFlag[port] };
            unsafe { *stat_reg_mut() |= RX_RDY };
            s.parp = 0;
            s.bufcount = 3;
            s.mcdst = 1;
            s.rdwr = 0;
            regs.set_event(PSXINT_SIO, SIO_CYCLES);
        }
        _ => {
            unsafe { *stat_reg_mut() |= RX_RDY };
            s.buf[0] = 0xff;
            s.parp = 0;
            s.bufcount = 0;
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioWriteMode16(value: u16) {
    unsafe { *mode_reg_mut() = value & 0x013f };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioWriteCtrl16(value: u16) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let s = unsafe { &mut *STATE.0.get() };
    if (value & CTRL_ACK) != 0 {
        unsafe { *stat_reg_mut() &= !IRQ };
    }
    if (value & CTRL_RESET) != 0 || (value & CTRL_SEL) == 0 {
        s.padst = 0;
        s.mcdst = 0;
        s.parp = 0;
        unsafe { *stat_reg_mut() = TX_RDY | TX_EMPTY };
        regs.interrupt &= !(1u32 << PSXINT_SIO);
    }
    unsafe { *ctrl_reg_mut() = value & 0x3f2f };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioRead8() -> u8 {
    let s = unsafe { &mut *STATE.0.get() };
    let ctrl = unsafe { *ctrl_reg_mut() };
    let mut ret = 0u8;

    if (unsafe { *stat_reg_mut() } & RX_RDY) != 0 {
        ret = s.buf[(s.parp & 255) as usize];
        if s.parp == s.bufcount {
            unsafe { *stat_reg_mut() &= !RX_RDY };
            if s.mcdst == 5 {
                s.mcdst = 0;
                if s.rdwr == 2 {
                    let off = (u32::from(s.adr_l) | (u32::from(s.adr_h) << 8)) * 128;
                    let dst = match ctrl & 0x2002 {
                        0x0002 => unsafe { Mcd1Data },
                        0x2002 => unsafe { Mcd2Data },
                        _ => ptr::null_mut(),
                    };
                    if !dst.is_null() {
                        unsafe {
                            ptr::copy_nonoverlapping(s.buf.as_ptr().add(1), dst.add(off as usize), 128);
                            SaveMcd(ptr::null_mut(), dst.cast(), off, 128);
                        }
                    }
                }
            }
            if s.padst == 2 {
                s.padst = 0;
            }
            if s.mcdst == 1 {
                s.mcdst = 2;
                unsafe { *stat_reg_mut() |= RX_RDY };
            }
        }
    }
    ret
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioInterrupt() {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let stat = unsafe { stat_reg_mut() };
    if (*stat & IRQ) == 0 {
        *stat |= IRQ;
        unsafe { *regs.hw_u32_mut(0x1070) |= 0x80 };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioReset() {
    unsafe {
        *stat_reg_mut() = TX_RDY | TX_EMPTY;
        McdFlag[0] = 8;
        McdFlag[1] = 8;
    }
}

fn is_none_str(s: *const c_char) -> bool {
    if s.is_null() {
        return true;
    }
    let bytes = unsafe { core::slice::from_raw_parts(s.cast::<u8>(), 5) };
    bytes[0] == b'n' && bytes[1] == b'o' && bytes[2] == b'n' && bytes[3] == b'e' && bytes[4] == 0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn LoadMcd(mcd: i32, str_ptr: *mut c_char) {
    if mcd != 1 && mcd != 2 {
        return;
    }
    let idx = (mcd - 1) as usize;
    unsafe {
        McdFlag[idx] |= 8;
        McdDisable[idx] = u8::from(is_none_str(str_ptr));
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn LoadMcds(mcd1: *mut c_char, mcd2: *mut c_char) {
    unsafe {
        LoadMcd(1, mcd1);
        LoadMcd(2, mcd2);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn SaveMcd(_mcd: *mut c_char, data: *mut c_char, adr: u32, size: i32) {
    unsafe { kameno_mcd_written(data, adr, size) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn CreateMcd(_mcd: *mut c_char) {}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ConvertMcd(_mcd: *mut c_char, _data: *mut c_char) {}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioFreeze(f: *mut c_void, mode: i32) -> i32 {
    let s = unsafe { &mut *STATE.0.get() };
    let mut stat = unsafe { *stat_reg_mut() };
    let mut mode_r = unsafe { *mode_reg_mut() };
    let mut ctrl = unsafe { *ctrl_reg_mut() };
    let mut baud = unsafe { *baud_reg_mut() };
    unsafe {
        kameno_gzfreeze(f, mode, s.buf.as_mut_ptr().cast(), 256);
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut stat).cast(), 2);
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut mode_r).cast(), 2);
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut ctrl).cast(), 2);
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut baud).cast(), 2);
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut s.bufcount).cast(), 4);
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut s.parp).cast(), 4);
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut s.mcdst).cast(), 4);
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut s.rdwr).cast(), 4);
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut s.adr_h).cast(), 1);
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut s.adr_l).cast(), 1);
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut s.padst).cast(), 4);
    }
    if mode == 0 {
        unsafe {
            *stat_reg_mut() = stat;
            *mode_reg_mut() = mode_r;
            *ctrl_reg_mut() = ctrl;
            *baud_reg_mut() = baud;
            McdFlag[0] |= 8;
            McdFlag[1] |= 8;
        }
    }
    0
}
