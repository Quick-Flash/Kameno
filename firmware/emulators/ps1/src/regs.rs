// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared `#[repr(C)]` mirror of `psxRegisters` (`r3000a.h`) and event/hardware
//! register accessors used across the Rust-ported PS1 core modules.

use core::ffi::c_void;

use crate::gte::PsxCp2Regs;

/// PS1 CPU clock frequency (33.8688 MHz).
pub const PSXCLK: u32 = 33_868_800;

/// Scheduled event indices (`psxevents.h`).
pub const PSXINT_SIO: usize = 0;
pub const PSXINT_CDR: usize = 1;
pub const PSXINT_CDREAD: usize = 2;
pub const PSXINT_GPUDMA: usize = 3;
pub const PSXINT_MDECOUTDMA: usize = 4;
pub const PSXINT_SPUDMA: usize = 5;
pub const PSXINT_SPU_IRQ: usize = 6;
pub const PSXINT_MDECINDMA: usize = 7;
pub const PSXINT_GPUOTCDMA: usize = 8;
pub const PSXINT_CDRDMA: usize = 9;
pub const PSXINT_NEWDRC_CHECK: usize = 10;
pub const PSXINT_RCNT: usize = 11;
pub const PSXINT_CDRLID: usize = 12;
pub const PSXINT_IRQ10: usize = 13;
pub const PSXINT_SPU_UPDATE: usize = 14;
pub const PSXINT_COUNT: usize = 15;

/// CP0 register indices.
pub const CP0_SR: usize = 12;
pub const CP0_CAUSE: usize = 13;
pub const CP0_EPC: usize = 14;
pub const CP0_PRID: usize = 15;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct IntCycle {
    pub s_cycle: u32,
    pub cycle: u32,
}

#[repr(C)]
pub struct PsxPtrs {
    pub psx_m: *mut u8,
    pub psx_p: *mut u8,
    pub psx_r: *mut u8,
    pub psx_h: *mut u8,
    pub mem_rlut: *mut usize,
    pub mem_wlut: *mut usize,
    pub int_fetch: Option<unsafe extern "C" fn(*mut PsxRegisters, *const usize, u32) -> u32>,
    pub unused3: [*mut c_void; 3],
}

#[repr(C)]
pub struct PsxCp0Regs {
    pub r: [u32; 32],
}

#[repr(C)]
pub struct PsxRegisters {
    pub gpr: [u32; 34],
    pub cp0: PsxCp0Regs,
    pub cp2: PsxCp2Regs,
    pub pc: u32,
    pub code: u32,
    pub cycle: u32,
    pub interrupt: u32,
    pub int_cycle: [IntCycle; 20],
    pub event_cycles: [u32; 20],
    pub psx_next_counter: u32,
    pub psx_next_s_counter: u32,
    pub next_interupt: u32,
    pub unused: u32,
    pub gte_busy_cycle: u32,
    pub muldiv_busy_cycle: u32,
    pub sub_cycle: u32,
    pub sub_cycle_step: u32,
    pub biu_reg: u32,
    pub stop: u8,
    pub branch_seen: u8,
    pub branching: u8,
    pub dload_sel: u8,
    pub dload_reg: [u8; 2],
    pub bios_funcs_hooked: u8,
    pub unused2: u8,
    pub dload_val: [u32; 2],
    pub bios_branch_check: u32,
    pub cpu_in_recursion: u32,
    pub gpu_idle_after: u32,
    pub ptrs: PsxPtrs,
}

#[repr(C)]
pub struct R3000Acpu {
    pub init: Option<unsafe extern "C" fn() -> i32>,
    pub reset: Option<unsafe extern "C" fn()>,
    pub execute: Option<unsafe extern "C" fn(*mut PsxRegisters)>,
    pub execute_block: Option<unsafe extern "C" fn(*mut PsxRegisters, i32)>,
    pub clear: Option<unsafe extern "C" fn(u32, u32)>,
    pub notify: Option<unsafe extern "C" fn(i32, *mut c_void)>,
    pub apply_config: Option<unsafe extern "C" fn()>,
    pub shutdown: Option<unsafe extern "C" fn()>,
    pub execute_blocks: Option<unsafe extern "C" fn(*mut PsxRegisters, u32) -> u32>,
}

#[cfg(target_os = "none")]
unsafe extern "C" {
    pub static mut psxRegs: PsxRegisters;
}

#[cfg(not(target_os = "none"))]
#[unsafe(no_mangle)]
pub static mut psxRegs: PsxRegisters = PsxRegisters {
    gpr: [0; 34],
    cp0: PsxCp0Regs { r: [0; 32] },
    cp2: PsxCp2Regs { d: [0; 32], c: [0; 32] },
    pc: 0,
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
    sub_cycle_step: 0,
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
        int_fetch: None,
        unused3: [core::ptr::null_mut(); 3],
    },
};

impl PsxRegisters {
    #[inline(always)]
    pub unsafe fn hw_u32(&self, offset: u32) -> u32 {
        unsafe { *self.ptrs.psx_h.add((offset & 0xffff) as usize).cast::<u32>() }
    }

    #[inline(always)]
    pub unsafe fn hw_u32_mut(&mut self, offset: u32) -> &mut u32 {
        unsafe { &mut *self.ptrs.psx_h.add((offset & 0xffff) as usize).cast::<u32>() }
    }

    #[inline(always)]
    pub unsafe fn hw_u16(&self, offset: u32) -> u16 {
        unsafe { *self.ptrs.psx_h.add((offset & 0xffff) as usize).cast::<u16>() }
    }

    #[inline(always)]
    pub unsafe fn hw_u16_mut(&mut self, offset: u32) -> &mut u16 {
        unsafe { &mut *self.ptrs.psx_h.add((offset & 0xffff) as usize).cast::<u16>() }
    }

    #[inline(always)]
    pub unsafe fn hw_u8(&self, offset: u32) -> u8 {
        unsafe { *self.ptrs.psx_h.add((offset & 0xffff) as usize) }
    }

    #[inline(always)]
    pub unsafe fn hw_u8_mut(&mut self, offset: u32) -> &mut u8 {
        unsafe { &mut *self.ptrs.psx_h.add((offset & 0xffff) as usize) }
    }

    #[inline(always)]
    pub fn set_event_raw_abs(&mut self, e: usize, abs: u32) {
        let di = self.next_interupt.wrapping_sub(abs) as i32;
        self.event_cycles[e] = abs;
        if di > 0 {
            self.next_interupt = abs;
        }
    }

    #[inline(always)]
    pub fn set_event(&mut self, e: usize, cycles: u32) {
        self.interrupt |= 1u32 << e;
        self.int_cycle[e].cycle = cycles;
        self.int_cycle[e].s_cycle = self.cycle;
        self.set_event_raw_abs(e, self.cycle.wrapping_add(cycles));
    }

    /// Exact match for `DMA_INTERRUPT(n)` in `psxdma.h`.
    #[inline(always)]
    pub unsafe fn dma_interrupt(&mut self, n: u32) {
        let dicr = unsafe { self.hw_u32(0x10f4) };
        if (dicr & (1u32 << (16 + n))) != 0 {
            let new_dicr = dicr | (1u32 << (24 + n));
            unsafe { *self.hw_u32_mut(0x10f4) = new_dicr };
            if (new_dicr & (1u32 << 23)) != 0 {
                unsafe {
                    *self.hw_u32_mut(0x10f4) |= 1u32 << 31;
                    *self.hw_u32_mut(0x1070) |= 0x8;
                }
            }
        }
    }

    /// Exact match for `getDmaRam` in `psxdma.h`: returns `(ptr, max_words)`
    /// or `(null, 0)` if out of main RAM.
    #[inline(always)]
    pub fn get_dma_ram(&self, madr: u32) -> (*mut u8, u32) {
        if (madr & 0x0080_0000) == 0 {
            let off = madr & 0x001f_fffc;
            let max_words = (0x0020_0000 - off) / 4;
            // SAFETY: `psx_m` is a 2 MiB buffer and `off < 0x20_0000`.
            (unsafe { self.ptrs.psx_m.add(off as usize) }, max_words)
        } else {
            (core::ptr::null_mut(), 0)
        }
    }

    /// Exact match for `psxGteBusyRefresh` in `r3000a.h`.
    #[inline(always)]
    pub fn gte_busy_refresh(&mut self, extra: u32) {
        let ahead = self.gte_busy_cycle.wrapping_sub(self.cycle);
        let age: i64 = if ahead <= 44 {
            -i64::from(ahead)
        } else {
            i64::from(0u32.wrapping_sub(ahead))
        };
        if age + i64::from(extra) > (1 << 30) {
            self.gte_busy_cycle = self.cycle.wrapping_add(extra);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{offset_of, size_of};

    unsafe extern "C" {
        fn kameno_regs_layout(out: *mut usize);
    }

    #[test]
    fn psx_registers_layout_matches_c() {
        let mut c = [0usize; 10];
        unsafe { kameno_regs_layout(c.as_mut_ptr()) };
        assert_eq!(size_of::<PsxRegisters>(), c[0], "sizeof(psxRegisters)");
        assert_eq!(offset_of!(PsxRegisters, cp0), c[1], "offsetof CP0");
        assert_eq!(offset_of!(PsxRegisters, cp2), c[2], "offsetof CP2");
        assert_eq!(offset_of!(PsxRegisters, pc), c[3], "offsetof pc");
        assert_eq!(offset_of!(PsxRegisters, cycle), c[4], "offsetof cycle");
        assert_eq!(offset_of!(PsxRegisters, interrupt), c[5], "offsetof interrupt");
        assert_eq!(offset_of!(PsxRegisters, event_cycles), c[6], "offsetof event_cycles");
        assert_eq!(offset_of!(PsxRegisters, next_interupt), c[7], "offsetof next_interupt");
        assert_eq!(offset_of!(PsxRegisters, gpu_idle_after), c[8], "offsetof gpuIdleAfter");
        assert_eq!(offset_of!(PsxRegisters, ptrs), c[9], "offsetof ptrs");
    }
}
