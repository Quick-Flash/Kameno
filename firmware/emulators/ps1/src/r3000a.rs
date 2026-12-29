// SPDX-License-Identifier: GPL-3.0-or-later

//! PlayStation R3000A CPU lifecycle, exception handling, branch test, and
//! IRQ10 scheduling (`r3000a.h`).
//!
//! Replaces `core/libpcsxcore/r3000a.c` with matching C ABI symbols.

use core::mem::offset_of;
use core::ptr;
use core::sync::atomic::{AtomicI32, Ordering};

use crate::counters::{psxRcntUpdate, rcnts};
use crate::events::irq_test;
use crate::gte::{PsxCp2Regs, gteDispatch};
use crate::hw::psxHwReset;
use crate::mem::{psxMemInit, psxMemReset, psxMemShutdown};
use crate::regs::{
    CP0_CAUSE, CP0_EPC, CP0_PRID, CP0_SR, PSXCLK, PSXINT_IRQ10, PsxCp0Regs, PsxRegisters,
    R3000Acpu, psxRegs,
};

const EXEC_CALLER_BOOT: i32 = 0;

#[unsafe(no_mangle)]
pub static mut psxCpu: *mut R3000Acpu = ptr::null_mut();

static IRQ10_COUNT: AtomicI32 = AtomicI32::new(0);

unsafe extern "C" {
    static mut psxInt: R3000Acpu;
    #[cfg(target_os = "none")]
    static mut psxRec: R3000Acpu;

    static biosA0: [Option<unsafe extern "C" fn()>; 256];
    static biosB0: [Option<unsafe extern "C" fn()>; 256];
    static biosC0: [Option<unsafe extern "C" fn()>; 256];

    fn padReset();
    fn psxBiosInit();
    fn psxBiosShutdown();
    fn psxBiosSetupBootState();
    fn psxBiosCheckBranch();
    fn BiosBootBypass() -> i32;
    fn MiscShutdown();
    fn intFakeFetch(pc: u32) -> u32;

    fn kameno_config_hle() -> i32;
    #[cfg(target_os = "none")]
    fn kameno_config_cpu() -> i32;
    #[cfg(not(target_os = "none"))]
    fn kameno_set_config_cpu(cpu: i32);
    fn kameno_config_slow_boot() -> i32;
    fn kameno_psx_type() -> i32;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxInit() -> i32 {
    #[cfg(target_os = "none")]
    {
        if unsafe { kameno_config_cpu() } == 1 {
            unsafe { psxCpu = &raw mut psxInt };
        } else {
            unsafe { psxCpu = &raw mut psxRec };
        }
    }
    #[cfg(not(target_os = "none"))]
    {
        unsafe {
            kameno_set_config_cpu(1);
            psxCpu = &raw mut psxInt;
        }
    }

    if unsafe { psxMemInit() } == -1 {
        return -1;
    }
    let cpu = unsafe { &*psxCpu };
    if let Some(f) = cpu.init {
        unsafe { f() }
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxReset() {
    let mut intro_bypassed = false;
    let old_hle = unsafe { kameno_config_hle() != 0 };

    unsafe { psxMemReset() };

    let regs = unsafe { &mut *(&raw mut psxRegs) };
    unsafe {
        (&raw mut psxRegs)
            .cast::<u8>()
            .write_bytes(0, offset_of!(PsxRegisters, ptrs));
    }

    regs.pc = 0xbfc0_0000;
    regs.cp0.r[CP0_SR] = 0x1060_0000;
    regs.cp0.r[CP0_PRID] = 0x0000_0002;
    let hle = unsafe { kameno_config_hle() != 0 };
    if hle {
        regs.cp0.r[CP0_SR] |= 1u32 << 30;
        regs.cp0.r[CP0_SR] &= !(1u32 << 22);
    }

    let cpu = unsafe { &*psxCpu };
    if hle != old_hle {
        if let Some(f) = cpu.shutdown {
            unsafe { f() };
        }
        if let Some(f) = cpu.init {
            unsafe { f() };
        }
    }
    if let Some(f) = cpu.apply_config {
        unsafe { f() };
    }
    if let Some(f) = cpu.reset {
        unsafe { f() };
    }

    unsafe {
        padReset();
        psxHwReset();
        psxBiosInit();
    }

    if !hle {
        unsafe { psxExecuteBios() };
        if regs.pc == 0x8003_0000 && unsafe { kameno_config_slow_boot() == 0 } {
            intro_bypassed = unsafe { BiosBootBypass() != 0 };
        }
    }
    if hle || intro_bypassed {
        unsafe { psxBiosSetupBootState() };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxShutdown() {
    unsafe { psxBiosShutdown() };
    let cpu = unsafe { psxCpu };
    if !cpu.is_null()
        && let Some(f) = unsafe { (*cpu).shutdown }
    {
        unsafe { f() };
    }
    unsafe {
        psxMemShutdown();
        MiscShutdown();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxException(cause: u32, bdt: i32, cp0: *mut PsxCp0Regs) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let opcode = unsafe { intFakeFetch(regs.pc) };

    if unsafe { kameno_config_hle() == 0 } && (opcode >> 25) == 0x25 {
        let cp2 = unsafe { cp0.add(1).cast::<PsxCp2Regs>() };
        unsafe { gteDispatch(cp2, opcode) };
    }

    let cp0 = unsafe { &mut *cp0 };
    cp0.r[CP0_CAUSE] = ((bdt as u32) << 30) | (cp0.r[CP0_CAUSE] & 0x700) | cause;
    cp0.r[CP0_EPC] = if bdt != 0 {
        regs.pc.wrapping_sub(4)
    } else {
        regs.pc
    };
    regs.pc = if (cp0.r[CP0_SR] & 0x0040_0000) != 0 {
        0xbfc0_0180
    } else {
        0x8000_0080
    };
    cp0.r[CP0_SR] = (cp0.r[CP0_SR] & !0x3f) | ((cp0.r[CP0_SR] & 0x0f) << 2);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxBranchTest(regs: *mut PsxRegisters) {
    let r = unsafe { &mut *regs };
    if r.cycle.wrapping_sub(r.psx_next_s_counter) >= r.psx_next_counter {
        unsafe { psxRcntUpdate() };
    }
    r.gte_busy_refresh(0);
    unsafe { irq_test(&raw mut r.cp0) };
    if r.pc == r.bios_branch_check {
        unsafe { psxBiosCheckBranch() };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxBiosJumpTest(regs: *mut PsxRegisters) {
    let r = unsafe { &*regs };
    let call = r.gpr[9] as usize; // t1
    if call > 0xff {
        return;
    }
    let table = match r.pc & 0x1f_ffff {
        0xa0 => unsafe { &biosA0 },
        0xb0 => unsafe { &biosB0 },
        0xc0 => unsafe { &biosC0 },
        _ => return,
    };
    if let Some(f) = table[call] {
        unsafe { f() };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxExecuteBiosEnded() -> i32 {
    let pc = unsafe { (*(&raw const psxRegs)).pc };
    i32::from((pc & 0xff80_0000) == 0x8000_0000)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxExecuteBios() {
    let cpu = unsafe { &*psxCpu };
    let Some(exec_block) = cpu.execute_block else {
        return;
    };
    for _ in 0..5_000_000 {
        unsafe { exec_block(&raw mut psxRegs, EXEC_CALLER_BOOT) };
        if unsafe { psxExecuteBiosEnded() } != 0 {
            break;
        }
    }
}

unsafe fn schedule_irq10_one(cycles_abs: u32) {
    let base = unsafe { (*(&raw const rcnts))[3].cycle_start };
    let c = cycles_abs.wrapping_sub(base);
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    regs.interrupt |= 1u32 << PSXINT_IRQ10;
    regs.int_cycle[PSXINT_IRQ10].cycle = c;
    regs.int_cycle[PSXINT_IRQ10].s_cycle = base;
    regs.set_event_raw_abs(PSXINT_IRQ10, cycles_abs);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn irq10Interrupt() {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let prevc = regs.int_cycle[PSXINT_IRQ10]
        .s_cycle
        .wrapping_add(regs.int_cycle[PSXINT_IRQ10].cycle);
    unsafe { *regs.hw_u32_mut(0x1070) |= 0x400 };
    let left = IRQ10_COUNT.fetch_sub(1, Ordering::Relaxed) - 1;
    if left > 0 {
        let cycles_per_line = if unsafe { kameno_psx_type() } != 0 {
            PSXCLK / 50 / 314
        } else {
            PSXCLK / 60 / 263
        };
        unsafe { schedule_irq10_one(prevc.wrapping_add(cycles_per_line)) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxScheduleIrq10(irq_count: i32, x_cycles: i32, y: i32) {
    let pal = unsafe { kameno_psx_type() } != 0;
    let cycles_per_frame = if pal { PSXCLK / 50 } else { PSXCLK / 60 };
    let base = unsafe { (*(&raw const rcnts))[3].cycle_start };
    let lines = if pal { 314 } else { 263 };
    let cycles = base
        .wrapping_add(cycles_per_frame)
        .wrapping_add(((y as i64 * i64::from(cycles_per_frame)) / lines) as u32)
        .wrapping_add(x_cycles as u32);
    unsafe { schedule_irq10_one(cycles) };
    IRQ10_COUNT.store(irq_count, Ordering::Relaxed);
}
