// SPDX-License-Identifier: GPL-3.0-or-later

//! PlayStation hardware I/O register dispatch (`psxhw.h`).
//!
//! Replaces `core/libpcsxcore/psxhw.c` with matching C ABI symbols.

use core::ffi::{c_ulong, c_void};

use crate::counters::{
    frame_counter, hSyncCount, psxRcntInit, psxRcntRcount0, psxRcntRcount1, psxRcntRcount2,
    psxRcntRmode, psxRcntRtarget, psxRcntWcount, psxRcntWmode, psxRcntWtarget,
};
use crate::dma::{psxAbortDma2, psxDma2, psxDma4, psxDma6};
use crate::mdec::{mdecInit, mdecRead0, mdecRead1, mdecWrite0, mdecWrite1, psxDma0, psxDma1};
use crate::regs::{CP0_CAUSE, PSXINT_NEWDRC_CHECK, PsxRegisters, psxRegs};

const PSXGPU_LCF: u32 = 1 << 31;
const PSXGPU_NBUSY: u32 = 1 << 26;
const PSXGPU_ILACE: u32 = 1 << 22;
const PSXGPU_DHEIGHT: u32 = 1 << 19;
const PSXGPU_FIELD: u32 = 1 << 13;
const PSXGPU_ILACE_BITS: u32 = PSXGPU_ILACE | PSXGPU_DHEIGHT;
const PSXGPU_TIMING_BITS: u32 = PSXGPU_LCF | PSXGPU_NBUSY | PSXGPU_FIELD;

const HW_DMA_ICR_BUS_ERROR: u32 = 1 << 15;
const HW_DMA_ICR_GLOBAL_ENABLE: u32 = 1 << 23;
const HW_DMA_ICR_IRQ_SENT: u32 = 1 << 31;

unsafe extern "C" {
    static GPU_writeStatus: Option<unsafe extern "C" fn(u32)>;
    static GPU_writeData: Option<unsafe extern "C" fn(u32)>;
    static GPU_readStatus: Option<unsafe extern "C" fn() -> u32>;
    static GPU_readData: Option<unsafe extern "C" fn() -> u32>;
    static SPU_readRegister: Option<unsafe extern "C" fn(c_ulong, u32) -> u16>;
    static SPU_writeRegister: Option<unsafe extern "C" fn(c_ulong, u16, u32)>;

    fn cdrReset();
    fn cdrRead0() -> u8;
    fn cdrRead1() -> u8;
    fn cdrRead2() -> u8;
    fn cdrRead3() -> u8;
    fn cdrWrite0(rt: u8);
    fn cdrWrite1(rt: u8);
    fn cdrWrite2(rt: u8);
    fn cdrWrite3(rt: u8);
    fn psxDma3(madr: u32, bcr: u32, chcr: u32);

    fn sioReset();
    fn sioRead8() -> u8;
    fn sioWrite8(value: u8);
    fn sioWriteMode16(value: u16);
    fn sioWriteCtrl16(value: u16);
}

#[inline(always)]
unsafe fn gpu_sync_plugin_sr(regs: &mut PsxRegisters) {
    let mut sr = unsafe { regs.hw_u32(0x1814) } & PSXGPU_TIMING_BITS;
    if let Some(f) = unsafe { GPU_readStatus } {
        sr |= unsafe { f() } & !PSXGPU_TIMING_BITS;
    }
    unsafe { *regs.hw_u32_mut(0x1814) = sr };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxHwReset() {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    unsafe {
        regs.ptrs.psx_h.write_bytes(0, 0x2000);
        regs.ptrs.psx_h.add(0x2000).write_bytes(0xff, 0xe000);
        mdecInit();
        cdrReset();
        sioReset();
        psxRcntInit();
        *regs.hw_u32_mut(0x1814) = 0x1080_2000;
        *regs.hw_u16_mut(0x1054) = 0x01a5;
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxHwWriteIstat(value: u32) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let stat = u32::from(unsafe { regs.hw_u16(0x1070) }) & value;
    unsafe { *regs.hw_u16_mut(0x1070) = stat as u16 };
    regs.cp0.r[CP0_CAUSE] &= !0x400;
    if (stat & u32::from(unsafe { regs.hw_u16(0x1074) })) != 0 {
        regs.cp0.r[CP0_CAUSE] |= 0x400;
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxHwWriteImask(value: u32) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let stat = u32::from(unsafe { regs.hw_u16(0x1070) });
    unsafe { *regs.hw_u16_mut(0x1074) = value as u16 };
    if (stat & value) != 0 {
        regs.set_event(PSXINT_NEWDRC_CHECK, 1);
    }
    regs.cp0.r[CP0_CAUSE] &= !0x400;
    if (stat & value) != 0 {
        regs.cp0.r[CP0_CAUSE] |= 0x400;
    }
}

#[inline(always)]
unsafe fn write_chcr(n: u32, madr_off: u32, bcr_off: u32, chcr_off: u32, mut value: u32) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let old = unsafe { regs.hw_u32(chcr_off) };
    if n == 6 {
        value = (value & 0x5100_0002) | 2;
    } else {
        value &= 0x7177_0703;
    }
    if value == old {
        return;
    }
    unsafe { *regs.hw_u32_mut(chcr_off) = value };
    if ((value ^ old) & 0x0100_0000) != 0 {
        if (value & 0x0100_0000) == 0 {
            if n == 2 {
                unsafe { psxAbortDma2() };
            }
        } else if (unsafe { regs.hw_u32(0x10f0) } & (8u32 << (n * 4))) != 0 {
            let madr = unsafe { regs.hw_u32(madr_off) };
            let bcr = unsafe { regs.hw_u32(bcr_off) };
            match n {
                0 => unsafe { psxDma0(madr, bcr, value) },
                1 => unsafe { psxDma1(madr, bcr, value) },
                2 => unsafe { psxDma2(madr, bcr, value) },
                3 => unsafe { psxDma3(madr, bcr, value) },
                4 => unsafe { psxDma4(madr, bcr, value) },
                6 => unsafe { psxDma6(madr, bcr, value) },
                _ => {}
            }
        }
    }
}

#[unsafe(no_mangle)] pub unsafe extern "C" fn psxHwWriteChcr0(v: u32) { unsafe { write_chcr(0, 0x1080, 0x1084, 0x1088, v) }; }
#[unsafe(no_mangle)] pub unsafe extern "C" fn psxHwWriteChcr1(v: u32) { unsafe { write_chcr(1, 0x1090, 0x1094, 0x1098, v) }; }
#[unsafe(no_mangle)] pub unsafe extern "C" fn psxHwWriteChcr2(v: u32) { unsafe { write_chcr(2, 0x10a0, 0x10a4, 0x10a8, v) }; }
#[unsafe(no_mangle)] pub unsafe extern "C" fn psxHwWriteChcr3(v: u32) { unsafe { write_chcr(3, 0x10b0, 0x10b4, 0x10b8, v) }; }
#[unsafe(no_mangle)] pub unsafe extern "C" fn psxHwWriteChcr4(v: u32) { unsafe { write_chcr(4, 0x10c0, 0x10c4, 0x10c8, v) }; }
#[unsafe(no_mangle)] pub unsafe extern "C" fn psxHwWriteChcr6(v: u32) { unsafe { write_chcr(6, 0x10e0, 0x10e4, 0x10e8, v) }; }

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxHwWriteDmaPcr32(value: u32) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let on = (unsafe { regs.hw_u32(0x10f0) } ^ value) & value & 0x0888_8888;
    unsafe { *regs.hw_u32_mut(0x10f0) = value };
    if on == 0 {
        return;
    }
    macro_rules! check_dma {
        ($n:expr, $madr:expr, $bcr:expr, $chcr:expr, $f:ident) => {
            let chcr = unsafe { regs.hw_u32($chcr) };
            if (on & (8u32 << (4 * $n))) != 0 && (chcr & 0x0100_0000) != 0 {
                unsafe { $f(regs.hw_u32($madr), regs.hw_u32($bcr), chcr) };
            }
        };
    }
    check_dma!(0, 0x1080, 0x1084, 0x1088, psxDma0);
    check_dma!(1, 0x1090, 0x1094, 0x1098, psxDma1);
    // DMA2 intentionally not triggered from PCR write (matches psxhw.c).
    check_dma!(3, 0x10b0, 0x10b4, 0x10b8, psxDma3);
    check_dma!(4, 0x10c0, 0x10c4, 0x10c8, psxDma4);
    check_dma!(6, 0x10e0, 0x10e4, 0x10e8, psxDma6);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxHwWriteDmaIcr32(value: u32) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let old_icr = unsafe { regs.hw_u32(0x10f4) };
    let mut tmp = value & 0x00ff_803f;
    tmp |= (old_icr & !value) & 0x7f00_0000;
    if ((tmp & HW_DMA_ICR_GLOBAL_ENABLE) != 0 && (tmp & 0x7f00_0000) != 0)
        || (tmp & HW_DMA_ICR_BUS_ERROR) != 0
    {
        if (old_icr & HW_DMA_ICR_IRQ_SENT) == 0 {
            unsafe { *regs.hw_u32_mut(0x1070) |= 8 };
        }
        tmp |= HW_DMA_ICR_IRQ_SENT;
    }
    unsafe { *regs.hw_u32_mut(0x10f4) = tmp };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxHwWriteGpuSR(value: u32) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let old_sr = unsafe { regs.hw_u32(0x1814) };
    if let Some(f) = unsafe { GPU_writeStatus } {
        unsafe { f(value) };
    }
    unsafe { gpu_sync_plugin_sr(regs) };
    let new_sr = unsafe { regs.hw_u32(0x1814) };
    if ((old_sr ^ new_sr) & new_sr & PSXGPU_ILACE) != 0 {
        unsafe { frame_counter |= 1 };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxHwReadGpuSR() -> u32 {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let c = regs.cycle;
    unsafe { gpu_sync_plugin_sr(regs) };
    let mut v = unsafe { regs.hw_u32(0x1814) };
    v |= ((regs.gpu_idle_after.wrapping_sub(c) as i32) >> 31) as u32 & PSXGPU_NBUSY;
    if unsafe { hSyncCount } < 240 && (v & PSXGPU_ILACE_BITS) != PSXGPU_ILACE_BITS {
        v |= PSXGPU_LCF & (c << 20);
    }
    v
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxHwRead8(regs: *mut PsxRegisters, add: u32) -> u8 {
    let regs = unsafe { &*regs };
    let ofs = add & 0xffff;
    match ofs {
        0x1040 => unsafe { sioRead8() },
        0x1800 => unsafe { cdrRead0() },
        0x1801 => unsafe { cdrRead1() },
        0x1802 => unsafe { cdrRead2() },
        0x1803 => unsafe { cdrRead3() },
        0x1100 => unsafe { psxRcntRcount0() as u8 },
        0x1101 => unsafe { (psxRcntRcount0() >> 8) as u8 },
        0x1104 => unsafe { psxRcntRmode(0) as u8 },
        0x1105 => unsafe { (psxRcntRmode(0) >> 8) as u8 },
        0x1108 => unsafe { psxRcntRtarget(0) as u8 },
        0x1109 => unsafe { (psxRcntRtarget(0) >> 8) as u8 },
        0x1110 => unsafe { psxRcntRcount1() as u8 },
        0x1111 => unsafe { (psxRcntRcount1() >> 8) as u8 },
        0x1114 => unsafe { psxRcntRmode(1) as u8 },
        0x1115 => unsafe { (psxRcntRmode(1) >> 8) as u8 },
        0x1118 => unsafe { psxRcntRtarget(1) as u8 },
        0x1119 => unsafe { (psxRcntRtarget(1) >> 8) as u8 },
        0x1120 => unsafe { psxRcntRcount2() as u8 },
        0x1121 => unsafe { (psxRcntRcount2() >> 8) as u8 },
        0x1124 => unsafe { psxRcntRmode(2) as u8 },
        0x1125 => unsafe { (psxRcntRmode(2) >> 8) as u8 },
        0x1128 => unsafe { psxRcntRtarget(2) as u8 },
        0x1129 => unsafe { (psxRcntRtarget(2) >> 8) as u8 },
        0x1c00..0x2000 => {
            let val = if let Some(f) = unsafe { SPU_readRegister } {
                unsafe { f((add & !1) as c_ulong, regs.cycle) }
            } else {
                0
            };
            if (add & 1) != 0 { (val >> 8) as u8 } else { val as u8 }
        }
        _ => unsafe { regs.hw_u8(ofs) },
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxHwRead16(regs: *mut PsxRegisters, add: u32) -> u16 {
    let regs = unsafe { &*regs };
    let ofs = add & 0xffff;
    match ofs {
        0x1040 => u16::from(unsafe { sioRead8() }),
        0x1100 => unsafe { psxRcntRcount0() as u16 },
        0x1104 => unsafe { psxRcntRmode(0) as u16 },
        0x1108 => unsafe { psxRcntRtarget(0) as u16 },
        0x1110 => unsafe { psxRcntRcount1() as u16 },
        0x1114 => unsafe { psxRcntRmode(1) as u16 },
        0x1118 => unsafe { psxRcntRtarget(1) as u16 },
        0x1120 => unsafe { psxRcntRcount2() as u16 },
        0x1124 => unsafe { psxRcntRmode(2) as u16 },
        0x1128 => unsafe { psxRcntRtarget(2) as u16 },
        0x1c00..0x2000 => {
            if let Some(f) = unsafe { SPU_readRegister } {
                unsafe { f(add as c_ulong, regs.cycle) }
            } else {
                0
            }
        }
        _ => unsafe { regs.hw_u16(ofs) },
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxHwRead32(regs: *mut PsxRegisters, add: u32) -> u32 {
    let regs = unsafe { &*regs };
    let ofs = add & 0xffff;
    match ofs {
        0x1040 => u32::from(unsafe { sioRead8() }),
        0x1100 => unsafe { psxRcntRcount0() },
        0x1104 => unsafe { psxRcntRmode(0) },
        0x1108 => unsafe { psxRcntRtarget(0) },
        0x1110 => unsafe { psxRcntRcount1() },
        0x1114 => unsafe { psxRcntRmode(1) },
        0x1118 => unsafe { psxRcntRtarget(1) },
        0x1120 => unsafe { psxRcntRcount2() },
        0x1124 => unsafe { psxRcntRmode(2) },
        0x1128 => unsafe { psxRcntRtarget(2) },
        0x1810 => {
            if let Some(f) = unsafe { GPU_readData } {
                unsafe { f() }
            } else {
                0
            }
        }
        0x1814 => unsafe { psxHwReadGpuSR() },
        0x1820 => unsafe { mdecRead0() },
        0x1824 => unsafe { mdecRead1() },
        0x1c00..0x2000 => {
            if let Some(f) = unsafe { SPU_readRegister } {
                let lo = u32::from(unsafe { f(add as c_ulong, regs.cycle) });
                let hi = u32::from(unsafe { f(add.wrapping_add(2) as c_ulong, regs.cycle) });
                lo | (hi << 16)
            } else {
                0
            }
        }
        _ => unsafe { regs.hw_u32(ofs) },
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxHwWrite8(regs: *mut PsxRegisters, add: u32, value: u32) {
    let regs = unsafe { &mut *regs };
    let ofs = add & 0xffff;
    match ofs {
        0x1040 => { unsafe { sioWrite8(value as u8) }; return; }
        0x1800 => { unsafe { cdrWrite0(value as u8) }; return; }
        0x1801 => { unsafe { cdrWrite1(value as u8) }; return; }
        0x1802 => { unsafe { cdrWrite2(value as u8) }; return; }
        0x1803 => { unsafe { cdrWrite3(value as u8) }; return; }
        0x1044..=0x1047 | 0x1054..=0x1057 | 0x2041 => return,
        0x1c00..0x2000 => {
            if (add & 1) == 0
                && let Some(f) = unsafe { SPU_writeRegister }
            {
                unsafe { f(add as c_ulong, value as u16, regs.cycle) };
            }
            return;
        }
        _ => {}
    }
    if ofs < 0x2000 {
        unsafe { *regs.hw_u8_mut(ofs) = value as u8 };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxHwWrite16(regs: *mut PsxRegisters, add: u32, value: u32) {
    let regs = unsafe { &mut *regs };
    let ofs = add & 0xffff;
    match ofs {
        0x1040 => { unsafe { sioWrite8(value as u8) }; return; }
        0x1048 => { unsafe { sioWriteMode16(value as u16) }; return; }
        0x104a => { unsafe { sioWriteCtrl16(value as u16) }; return; }
        0x1070 => { unsafe { psxHwWriteIstat(value) }; return; }
        0x1074 => { unsafe { psxHwWriteImask(value) }; return; }
        0x1100 => { unsafe { psxRcntWcount(0, value) }; return; }
        0x1104 => { unsafe { psxRcntWmode(0, value) }; return; }
        0x1108 => { unsafe { psxRcntWtarget(0, value) }; return; }
        0x1110 => { unsafe { psxRcntWcount(1, value) }; return; }
        0x1114 => { unsafe { psxRcntWmode(1, value) }; return; }
        0x1118 => { unsafe { psxRcntWtarget(1, value) }; return; }
        0x1120 => { unsafe { psxRcntWcount(2, value) }; return; }
        0x1124 => { unsafe { psxRcntWmode(2, value) }; return; }
        0x1128 => { unsafe { psxRcntWtarget(2, value) }; return; }
        0x1088 | 0x108c => { unsafe { psxHwWriteChcr0(value) }; return; }
        0x1098 | 0x109c => { unsafe { psxHwWriteChcr1(value) }; return; }
        0x10a8 | 0x10ac => { unsafe { psxHwWriteChcr2(value) }; return; }
        0x10b8 | 0x10bc => { unsafe { psxHwWriteChcr3(value) }; return; }
        0x10c8 | 0x10cc => { unsafe { psxHwWriteChcr4(value) }; return; }
        0x10e8 | 0x10ec => { unsafe { psxHwWriteChcr6(value) }; return; }
        0x10f0 => { unsafe { psxHwWriteDmaPcr32(value) }; return; }
        0x10f4 => { unsafe { psxHwWriteDmaIcr32(value) }; return; }
        0x1014 | 0x1060 | 0x1080 | 0x1090 | 0x10a0 | 0x10b0 | 0x10c0 | 0x10d0 | 0x10e0 => {
            unsafe { *regs.hw_u32_mut(ofs) = value };
            return;
        }
        0x1044 | 0x1046 | 0x1054 | 0x1056 => return,
        0x1c00..0x2000 => {
            if let Some(f) = unsafe { SPU_writeRegister } {
                unsafe { f(add as c_ulong, value as u16, regs.cycle) };
            }
            return;
        }
        _ => {}
    }
    if ofs < 0x2000 {
        unsafe { *regs.hw_u16_mut(ofs) = value as u16 };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxHwWrite32(regs: *mut PsxRegisters, add: u32, value: u32) {
    let regs = unsafe { &mut *regs };
    let ofs = add & 0xffff;
    match ofs {
        0x1040 => { unsafe { sioWrite8(value as u8) }; return; }
        0x1048 => { unsafe { sioWriteMode16(value as u16) }; return; }
        0x1070 => { unsafe { psxHwWriteIstat(value) }; return; }
        0x1074 => { unsafe { psxHwWriteImask(value) }; return; }
        0x1088 | 0x108c => { unsafe { psxHwWriteChcr0(value) }; return; }
        0x1098 | 0x109c => { unsafe { psxHwWriteChcr1(value) }; return; }
        0x10a8 | 0x10ac => { unsafe { psxHwWriteChcr2(value) }; return; }
        0x10b8 | 0x10bc => { unsafe { psxHwWriteChcr3(value) }; return; }
        0x10c8 | 0x10cc => { unsafe { psxHwWriteChcr4(value) }; return; }
        0x10e8 | 0x10ec => { unsafe { psxHwWriteChcr6(value) }; return; }
        0x10f0 => { unsafe { psxHwWriteDmaPcr32(value) }; return; }
        0x10f4 => { unsafe { psxHwWriteDmaIcr32(value) }; return; }
        0x1810 => {
            if let Some(f) = unsafe { GPU_writeData } {
                unsafe { f(value) };
            }
            return;
        }
        0x1814 => { unsafe { psxHwWriteGpuSR(value) }; return; }
        0x1820 => { unsafe { mdecWrite0(value) }; }
        0x1824 => { unsafe { mdecWrite1(value) }; }
        0x1100 => { unsafe { psxRcntWcount(0, value & 0xffff) }; return; }
        0x1104 => { unsafe { psxRcntWmode(0, value) }; return; }
        0x1108 => { unsafe { psxRcntWtarget(0, value & 0xffff) }; return; }
        0x1110 => { unsafe { psxRcntWcount(1, value & 0xffff) }; return; }
        0x1114 => { unsafe { psxRcntWmode(1, value) }; return; }
        0x1118 => { unsafe { psxRcntWtarget(1, value & 0xffff) }; return; }
        0x1120 => { unsafe { psxRcntWcount(2, value & 0xffff) }; return; }
        0x1124 => { unsafe { psxRcntWmode(2, value) }; return; }
        0x1128 => { unsafe { psxRcntWtarget(2, value & 0xffff) }; return; }
        0x1044 | 0x1054 => return,
        0x1c00..0x2000 => {
            if let Some(f) = unsafe { SPU_writeRegister } {
                unsafe {
                    f(add as c_ulong, (value & 0xffff) as u16, regs.cycle);
                    f(add.wrapping_add(2) as c_ulong, (value >> 16) as u16, regs.cycle);
                }
            }
            return;
        }
        _ => {}
    }
    if ofs < 0x2000 {
        unsafe { *regs.hw_u32_mut(ofs) = value };
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn psxHwFreeze(_f: *mut c_void, _mode: i32) -> i32 {
    0
}
