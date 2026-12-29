// SPDX-License-Identifier: GPL-3.0-or-later

//! PlayStation DMA channels 2 (GPU), 4 (SPU), and 6 (OTC) (`psxdma.h`).
//!
//! Replaces `core/libpcsxcore/psxdma.c` with matching C ABI symbols (`psxDma2`,
//! `psxDma4`, `psxDma6`, `psxAbortDma2`, `gpuInterrupt`, `spuInterrupt`,
//! `gpuotcInterrupt`).

use core::ffi::c_long;
use core::ptr;

use crate::regs::{PSXINT_GPUDMA, PSXINT_GPUOTCDMA, PSXINT_SPUDMA, psxRegs};

const PSXGPU_DHEIGHT: u32 = 1 << 19;
const PSXGPU_RGB24: u32 = 1 << 21;

unsafe extern "C" {
    static SPU_writeDMAMem: Option<unsafe extern "C" fn(*mut u16, i32, u32)>;
    static SPU_readDMAMem: Option<unsafe extern "C" fn(*mut u16, i32, u32)>;
    static GPU_readDataMem: Option<unsafe extern "C" fn(*mut u32, i32)>;
    static GPU_writeDataMem: Option<unsafe extern "C" fn(*mut u32, i32)>;
    static GPU_dmaChain: Option<unsafe extern "C" fn(*mut u32, u32, *mut u32, *mut i32) -> c_long>;

    fn kameno_cpu_clear(addr: u32, size: u32);
    fn kameno_gpu_list_walking() -> i32;
    fn kameno_gpu_timing_override() -> i32;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn spuInterrupt() {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    if (unsafe { regs.hw_u32(0x10c8) } & 0x0100_0000) != 0 {
        unsafe {
            *regs.hw_u32_mut(0x10c8) &= !0x0100_0000;
            regs.dma_interrupt(4);
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxDma4(mut madr: u32, bcr: u32, chcr: u32) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    madr &= !3;
    let (ptr, words_max) = regs.get_dma_ram(madr);
    let words = (bcr >> 16).wrapping_mul(bcr & 0xffff);
    let words_copy = words.min(words_max);

    match chcr {
        0x0100_0201 => {
            if !ptr.is_null() {
                if let Some(f) = unsafe { SPU_writeDMAMem } {
                    unsafe { f(ptr.cast::<u16>(), (words_copy * 2) as i32, regs.cycle) };
                }
                unsafe { *regs.hw_u32_mut(0x10c0) = madr.wrapping_add(words_copy * 2) };
                regs.set_event(PSXINT_SPUDMA, words.wrapping_mul(16));
                return;
            }
        }
        0x0100_0200 => {
            if !ptr.is_null() {
                if let Some(f) = unsafe { SPU_readDMAMem } {
                    unsafe { f(ptr.cast::<u16>(), (words_copy * 2) as i32, regs.cycle) };
                }
                unsafe {
                    kameno_cpu_clear(madr, words_copy);
                    *regs.hw_u32_mut(0x10c0) = madr.wrapping_add(words_copy * 4);
                }
                regs.set_event(PSXINT_SPUDMA, words.wrapping_mul(16));
                return;
            }
        }
        _ => {}
    }

    unsafe {
        *regs.hw_u32_mut(0x10c8) &= !0x0100_0000;
        regs.dma_interrupt(4);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxDma2(mut madr: u32, bcr: u32, chcr: u32) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    madr &= !3;

    match chcr {
        0x0100_0200 => {
            let (ptr, words_max) = regs.get_dma_ram(madr);
            if !ptr.is_null() {
                let words = (bcr >> 16).wrapping_mul(bcr & 0xffff);
                let words_copy = words.min(words_max);
                if let Some(f) = unsafe { GPU_readDataMem } {
                    unsafe { f(ptr.cast::<u32>(), words_copy as i32) };
                }
                unsafe {
                    kameno_cpu_clear(madr, words_copy);
                    *regs.hw_u32_mut(0x10a0) = madr.wrapping_add(words_copy * 4);
                }
                regs.gpu_idle_after = regs.cycle.wrapping_add(words / 4).wrapping_add(16);
                regs.set_event(PSXINT_GPUDMA, words / 4);
                return;
            }
        }
        0x0100_0201 => {
            let words = (bcr >> 16).wrapping_mul(bcr & 0xffff);
            let mut words_left = words;
            while words_left > 0 {
                let (ptr, words_max) = regs.get_dma_ram(madr);
                if ptr.is_null() {
                    break;
                }
                let words_copy = words_left.min(words_max);
                if let Some(f) = unsafe { GPU_writeDataMem } {
                    unsafe { f(ptr.cast::<u32>(), words_copy as i32) };
                }
                words_left -= words_copy;
                madr = madr.wrapping_add(words_copy * 4);
            }
            unsafe { *regs.hw_u32_mut(0x10a0) = madr };
            regs.gpu_idle_after = regs.cycle.wrapping_add(words / 4).wrapping_add(16);
            regs.set_event(PSXINT_GPUDMA, words / 4);
            return;
        }
        0x0100_0401 => {
            let mut madr_next: u32 = 0x00ff_ffff;
            let do_walking = unsafe { kameno_gpu_list_walking() != 0 };
            let madr_next_p = if do_walking { &raw mut madr_next } else { ptr::null_mut() };
            let mut cycles_last_cmd: i32 = 0;

            let mut cycles_sum = if let Some(f) = unsafe { GPU_dmaChain } {
                unsafe { f(regs.ptrs.psx_m.cast::<u32>(), madr & 0x1f_ffff, madr_next_p, &raw mut cycles_last_cmd) }
            } else {
                0
            };

            unsafe { *regs.hw_u32_mut(0x10a0) = madr_next };

            let override_cycles = unsafe { kameno_gpu_timing_override() };
            if override_cycles != 0
                && (do_walking || cycles_sum > 64)
                && (unsafe { regs.hw_u32(0x1814) } & (PSXGPU_DHEIGHT | PSXGPU_RGB24)) == 0
            {
                cycles_sum = override_cycles as c_long;
            }

            let total = (cycles_sum as u32).wrapping_add(cycles_last_cmd as u32);
            regs.gpu_idle_after = regs.cycle.wrapping_add(total);
            regs.set_event(PSXINT_GPUDMA, cycles_sum as u32);
            return;
        }
        _ => {}
    }

    unsafe {
        *regs.hw_u32_mut(0x10a8) &= !0x0100_0000;
        regs.dma_interrupt(2);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gpuInterrupt() {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let chcr = unsafe { regs.hw_u32(0x10a8) };
    let madr = unsafe { regs.hw_u32(0x10a0) };
    if chcr == 0x0100_0401 && (madr & 0x0080_0000) == 0 {
        let mut madr_next = madr;
        let mut cycles_sum = regs.gpu_idle_after.wrapping_sub(regs.cycle) as i32;
        let mut cycles_last_cmd: i32 = 0;

        loop {
            cycles_sum = cycles_sum.wrapping_add(cycles_last_cmd);
            if let Some(f) = unsafe { GPU_dmaChain } {
                let c = unsafe {
                    f(
                        regs.ptrs.psx_m.cast::<u32>(),
                        madr_next & 0x1f_ffff,
                        &raw mut madr_next,
                        &raw mut cycles_last_cmd,
                    )
                };
                cycles_sum = cycles_sum.wrapping_add(c as i32);
            }
            if !(cycles_sum <= 0 && (madr_next & 0x0080_0000) == 0) {
                break;
            }
        }
        unsafe { *regs.hw_u32_mut(0x10a0) = madr_next };
        regs.gpu_idle_after = regs
            .cycle
            .wrapping_add(cycles_sum as u32)
            .wrapping_add(cycles_last_cmd as u32);
        regs.set_event(PSXINT_GPUDMA, cycles_sum as u32);
        return;
    }

    if (chcr & 0x0100_0000) != 0 {
        unsafe {
            *regs.hw_u32_mut(0x10a8) &= !0x0100_0000;
            regs.dma_interrupt(2);
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxAbortDma2() {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    regs.gpu_idle_after = regs.cycle.wrapping_add(32);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxDma6(mut madr: u32, bcr: u32, chcr: u32) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    if chcr == 0x1100_0002 {
        madr &= !3;
        let (ptr, _) = regs.get_dma_ram(madr);
        if ptr.is_null() {
            unsafe {
                *regs.hw_u32_mut(0x10e8) &= !0x1100_0000;
                regs.dma_interrupt(6);
            }
            return;
        }

        let words = bcr;
        let base = regs.ptrs.psx_m.cast::<u32>();
        let mem = ptr.cast::<u32>();
        let avail = if mem > base {
            // SAFETY: both pointers are within the 2 MiB `psxM` allocation.
            unsafe { mem.offset_from(base) as u32 }
        } else {
            0
        };
        let n = avail.min(bcr);
        let start = unsafe { mem.sub(n as usize) };
        if n >= 2 {
            let mut p = unsafe { start.add(2) };
            let end = unsafe { start.add(n as usize + 1) };
            let mut v = madr.wrapping_sub(4 * (n - 1)) & 0x00ff_ffff;
            while p < end {
                unsafe { *p = v };
                p = unsafe { p.add(1) };
                v = v.wrapping_add(4);
            }
        }
        unsafe { *start.add(1) = 0x00ff_ffff };

        regs.gte_busy_refresh(words);
        regs.cycle = regs.cycle.wrapping_add(words);
        regs.set_event(PSXINT_GPUOTCDMA, 16);
        return;
    }

    unsafe {
        *regs.hw_u32_mut(0x10e8) &= !0x1100_0000;
        regs.dma_interrupt(6);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gpuotcInterrupt() {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    if (unsafe { regs.hw_u32(0x10e8) } & 0x0100_0000) != 0 {
        unsafe {
            *regs.hw_u32_mut(0x10e8) &= !0x1100_0000;
            regs.dma_interrupt(6);
        }
    }
}
