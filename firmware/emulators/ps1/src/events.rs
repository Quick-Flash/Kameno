// SPDX-License-Identifier: GPL-3.0-or-later

//! PS1 event scheduler (`psxevents.h`), GPU idle state (`gpu.h`), and SPU
//! IRQ/schedule glue (`spu.h`).
//!
//! Replaces `core/libpcsxcore/psxevents.c`, `gpu.c`, and `spu.c` with matching
//! C ABI symbols.

use core::mem::offset_of;

use crate::regs::{
    CP0_CAUSE, CP0_SR, PSXCLK, PSXINT_CDR, PSXINT_CDRDMA, PSXINT_CDREAD, PSXINT_CDRLID,
    PSXINT_COUNT, PSXINT_GPUDMA, PSXINT_GPUOTCDMA, PSXINT_IRQ10, PSXINT_MDECINDMA,
    PSXINT_MDECOUTDMA, PSXINT_NEWDRC_CHECK, PSXINT_RCNT, PSXINT_SIO, PSXINT_SPUDMA,
    PSXINT_SPU_IRQ, PSXINT_SPU_UPDATE, PsxCp0Regs, PsxRegisters, psxRegs,
};

unsafe extern "C" {
    static SPU_async: Option<unsafe extern "C" fn(u32, u32)>;

    fn sioInterrupt();
    fn cdrInterrupt();
    fn cdrPlayReadInterrupt();
    fn gpuInterrupt();
    fn mdec1Interrupt();
    fn spuInterrupt();
    fn mdec0Interrupt();
    fn gpuotcInterrupt();
    fn cdrDmaInterrupt();
    fn cdrLidSeekInterrupt();
    fn irq10Interrupt();
    fn psxRcntUpdate();
    fn psxException(code: u32, bdt: i32, cp0: *mut PsxCp0Regs);
}

// --- gpu.c ---

const PGS_VRAM_TRANSFER_START: i32 = 0;
const PGS_VRAM_TRANSFER_END: i32 = 1;
const PGS_PRIMITIVE_START: i32 = 2;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gpu_state_change(what: i32, cycles: i32) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    match what {
        PGS_VRAM_TRANSFER_START => {
            regs.gpu_idle_after = regs.cycle.wrapping_add(PSXCLK / 50);
        }
        PGS_VRAM_TRANSFER_END => {
            regs.gpu_idle_after = regs.cycle.wrapping_sub(1);
        }
        PGS_PRIMITIVE_START => {
            let c = cycles.min(512) as u32;
            regs.gpu_idle_after = regs.cycle.wrapping_add(c).wrapping_sub(1);
        }
        _ => {}
    }
}

// --- spu.c ---

#[unsafe(no_mangle)]
pub unsafe extern "C" fn SPUirq(cycles_after: i32) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    if cycles_after > 0 {
        regs.set_event(PSXINT_SPU_IRQ, cycles_after as u32);
        return;
    }
    unsafe { *regs.hw_u32_mut(0x1070) |= 0x200 };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn spuDelayedIrq() {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    unsafe { *regs.hw_u32_mut(0x1070) |= 0x200 };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn SPUschedule(cycles_after: u32) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    regs.set_event(PSXINT_SPU_UPDATE, cycles_after);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn spuUpdate() {
    let cycle = unsafe { (*(&raw const psxRegs)).cycle };
    if let Some(f) = unsafe { SPU_async } {
        unsafe { f(cycle, 0) };
    }
}

// --- psxevents.c ---

#[inline(always)]
unsafe fn cp0_to_psx_regs(cp0: *mut PsxCp0Regs) -> *mut PsxRegisters {
    unsafe { cp0.cast::<u8>().sub(offset_of!(PsxRegisters, cp0)).cast::<PsxRegisters>() }
}

unsafe extern "C" fn irq_noop() {}

const IRQ_FUNCS: [unsafe extern "C" fn(); PSXINT_COUNT] = {
    let mut t: [unsafe extern "C" fn(); PSXINT_COUNT] = [irq_noop; PSXINT_COUNT];
    t[PSXINT_SIO] = sioInterrupt;
    t[PSXINT_CDR] = cdrInterrupt;
    t[PSXINT_CDREAD] = cdrPlayReadInterrupt;
    t[PSXINT_GPUDMA] = gpuInterrupt;
    t[PSXINT_MDECOUTDMA] = mdec1Interrupt;
    t[PSXINT_SPUDMA] = spuInterrupt;
    t[PSXINT_SPU_IRQ] = spuDelayedIrq;
    t[PSXINT_MDECINDMA] = mdec0Interrupt;
    t[PSXINT_GPUOTCDMA] = gpuotcInterrupt;
    t[PSXINT_CDRDMA] = cdrDmaInterrupt;
    t[PSXINT_NEWDRC_CHECK] = irq_noop;
    t[PSXINT_RCNT] = psxRcntUpdate;
    t[PSXINT_CDRLID] = cdrLidSeekInterrupt;
    t[PSXINT_IRQ10] = irq10Interrupt;
    t[PSXINT_SPU_UPDATE] = spuUpdate;
    t
};

#[unsafe(no_mangle)]
pub unsafe extern "C" fn schedule_timeslice(regs: *mut PsxRegisters) -> u32 {
    let regs = unsafe { &mut *regs };
    let c = regs.cycle;
    let mut irqs = regs.interrupt;
    let mut min = PSXCLK as i32;
    let mut i = 0usize;
    while irqs != 0 {
        if (irqs & 1) != 0 {
            let dif = regs.event_cycles[i].wrapping_sub(c) as i32;
            if dif > 0 && dif < min {
                min = dif;
            }
        }
        i += 1;
        irqs >>= 1;
    }
    regs.next_interupt = c.wrapping_add(min as u32);
    regs.next_interupt
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn irq_test(cp0: *mut PsxCp0Regs) {
    let regs = unsafe { &mut *cp0_to_psx_regs(cp0) };
    let cycle = regs.cycle;

    let mut irq_bits = regs.interrupt;
    while irq_bits != 0 {
        let irq = irq_bits.trailing_zeros() as usize;
        irq_bits &= irq_bits - 1;
        if (cycle.wrapping_sub(regs.event_cycles[irq]) as i32) >= 0 {
            regs.interrupt &= !(1u32 << irq);
            if let Some(&f) = IRQ_FUNCS.get(irq) {
                unsafe { f() };
            }
        }
    }

    let cp0_ref = unsafe { &mut *cp0 };
    cp0_ref.r[CP0_CAUSE] &= !0x400;
    if (unsafe { regs.hw_u32(0x1070) } & unsafe { regs.hw_u32(0x1074) }) != 0 {
        cp0_ref.r[CP0_CAUSE] |= 0x400;
    }
    if ((cp0_ref.r[CP0_CAUSE] | 1) & cp0_ref.r[CP0_SR] & 0x401) == 0x401 {
        unsafe { psxException(0, 0, cp0) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gen_interupt(cp0: *mut PsxCp0Regs) {
    let regs = unsafe { cp0_to_psx_regs(cp0) };
    unsafe {
        irq_test(cp0);
        schedule_timeslice(regs);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn events_restore() {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    for i in 0..PSXINT_COUNT {
        regs.event_cycles[i] = regs.int_cycle[i].s_cycle.wrapping_add(regs.int_cycle[i].cycle);
    }
    regs.event_cycles[PSXINT_RCNT] = regs.psx_next_s_counter.wrapping_add(regs.psx_next_counter);
    regs.interrupt |= 1u32 << PSXINT_RCNT;
    regs.interrupt &= (1u32 << PSXINT_COUNT) - 1;
}
