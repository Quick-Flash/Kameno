// SPDX-License-Identifier: GPL-3.0-or-later

//! PlayStation memory map, read/write LUTs, and slow-path bus access
//! (`psxmem.h`, `psxmem_map.h`).
//!
//! Replaces `core/libpcsxcore/psxmem.c` with matching C ABI symbols.

use core::ffi::{c_ulong, c_void};
use core::ptr;

use crate::hw::{psxHwRead8, psxHwRead16, psxHwRead32, psxHwWrite8, psxHwWrite16, psxHwWrite32};
use crate::regs::{PsxRegisters, psxRegs};

const PSXM_SHIFT: u32 = 19;
const TABLE_SIZE: usize = 1usize << (32 - PSXM_SHIFT);
const INVALID_PTR_VAL: usize = !0usize;
const MAP_FAILED: *mut c_void = !0usize as *mut c_void;

const MAP_TAG_OTHER: i32 = 0;
const MAP_TAG_RAM: i32 = 1;

const R3000ACPU_NOTIFY_CACHE_ISOLATED: i32 = 0;
const R3000ACPU_NOTIFY_CACHE_UNISOLATED: i32 = 1;

type MapHook = unsafe extern "C" fn(c_ulong, usize, i32, *mut i32) -> *mut c_void;
type UnmapHook = unsafe extern "C" fn(*mut c_void, usize, i32);

unsafe extern "C" {
    fn calloc(nmemb: usize, size: usize) -> *mut c_void;
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
    fn kameno_load_bios(psx_r: *mut u8);
    fn kameno_cpu_notify(note: i32);
    #[cfg(target_os = "none")]
    fn kameno_cpu_clear(addr: u32, size: u32);
}

unsafe extern "C" fn psx_map_default(
    _addr: c_ulong,
    size: usize,
    _tag: i32,
    can_retry_addr: *mut i32,
) -> *mut c_void {
    if !can_retry_addr.is_null() {
        unsafe { *can_retry_addr = 0 };
    }
    let ptr = unsafe { calloc(1, size) };
    if ptr.is_null() { MAP_FAILED } else { ptr }
}

unsafe extern "C" fn psx_unmap_default(ptr: *mut c_void, _size: usize, _tag: i32) {
    unsafe { free(ptr) };
}

#[unsafe(no_mangle)]
pub static mut psxMapHook: MapHook = psx_map_default;

#[unsafe(no_mangle)]
pub static mut psxUnmapHook: UnmapHook = psx_unmap_default;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxMap(
    mut addr: c_ulong,
    size: usize,
    is_fixed: i32,
    tag: i32,
) -> *mut c_void {
    let mut can_retry_addr: i32 = 0;
    let mut ret = MAP_FAILED;
    let hook = unsafe { psxMapHook };

    for try_ in 0..3 {
        if ret != MAP_FAILED {
            unsafe { psxUnmap(ret, size, tag) };
        }
        ret = unsafe { hook(addr, size, tag, &raw mut can_retry_addr) };
        if ret == MAP_FAILED {
            return MAP_FAILED;
        }
        if addr != 0 && ret.addr() != addr as usize {
            if is_fixed != 0 {
                unsafe { psxUnmap(ret, size, tag) };
                return MAP_FAILED;
            }
            if can_retry_addr != 0 && (((addr as usize) ^ ret.addr()) & !0xff00_0000usize) != 0 {
                let mask: usize = if try_ != 0 { 0xffff } else { 0xff_ffff };
                addr = ((ret.addr().wrapping_add(mask)) & !mask) as c_ulong;
                continue;
            }
        }
        break;
    }
    ret
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxUnmap(ptr: *mut c_void, size: usize, tag: i32) {
    let hook = unsafe { psxUnmapHook };
    unsafe { hook(ptr, size, tag) };
}

unsafe fn lut_map(lut: *mut usize, mem: *mut u8, size: u32, start: u32, end: u32) {
    let step = 1u32 << PSXM_SHIFT;
    let mut i = start;
    while i < end {
        let idx = (i >> PSXM_SHIFT) as usize;
        let base = mem.addr().wrapping_sub((i & !(size - 1)) as usize);
        unsafe { *lut.add(idx) = base };
        i = i.wrapping_add(step);
    }
}

unsafe fn map_ram(is_mapped: bool) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let wlut = regs.ptrs.mem_wlut;
    if is_mapped {
        let ram = regs.ptrs.psx_m;
        let mut i = 0u32;
        while i < 0x80_0000 {
            unsafe {
                lut_map(wlut, ram, 0x20_0000, i, 0x20_0000 + i);
                lut_map(wlut, ram, 0x20_0000, 0x8000_0000 + i, 0x8020_0000 + i);
                lut_map(wlut, ram, 0x20_0000, 0xa000_0000 + i, 0xa020_0000 + i);
            }
            i += 0x20_0000;
        }
    } else {
        let count = (0x20_0000usize) >> PSXM_SHIFT;
        let bytes = count * core::mem::size_of::<usize>();
        unsafe {
            wlut.cast::<u8>().write_bytes(0xff, bytes);
            wlut.add((0x8000_0000u32 >> PSXM_SHIFT) as usize)
                .cast::<u8>()
                .write_bytes(0xff, bytes);
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxMemInit() -> i32 {
    let regs = unsafe { &mut *(&raw mut psxRegs) };

    let mut ptr = unsafe { psxMap(0x8000_0000, 0x0021_0000, 1, MAP_TAG_RAM) };
    if ptr == MAP_FAILED {
        ptr = unsafe { psxMap(0x7700_0000, 0x0021_0000, 0, MAP_TAG_RAM) };
    }
    if ptr == MAP_FAILED {
        unsafe { psxMemShutdown() };
        return -1;
    }
    regs.ptrs.psx_m = ptr.cast::<u8>();
    regs.ptrs.psx_p = unsafe { regs.ptrs.psx_m.add(0x20_0000) };

    let ptr = unsafe { psxMap(0x1f80_0000, 0x10000, 0, MAP_TAG_OTHER) };
    if ptr == MAP_FAILED {
        unsafe { psxMemShutdown() };
        return -1;
    }
    regs.ptrs.psx_h = ptr.cast::<u8>();

    let ptr = unsafe { psxMap(0x1fc0_0000, 0x80000, 0, MAP_TAG_OTHER) };
    if ptr == MAP_FAILED {
        unsafe { psxMemShutdown() };
        return -1;
    }
    regs.ptrs.psx_r = ptr.cast::<u8>();

    let total_bytes = TABLE_SIZE * core::mem::size_of::<usize>() * 2;
    let rlut = unsafe { malloc(total_bytes) }.cast::<usize>();
    if rlut.is_null() {
        unsafe { psxMemShutdown() };
        return -1;
    }
    unsafe { rlut.cast::<u8>().write_bytes(0xff, total_bytes) };
    let wlut = unsafe { rlut.add(TABLE_SIZE) };
    regs.ptrs.mem_rlut = rlut;
    regs.ptrs.mem_wlut = wlut;

    let ram = regs.ptrs.psx_m;
    let mut i = 0u32;
    while i < 0x80_0000 {
        unsafe {
            lut_map(rlut, ram, 0x20_0000, i, 0x20_0000 + i);
            lut_map(rlut, ram, 0x20_0000, 0x8000_0000 + i, 0x8020_0000 + i);
            lut_map(rlut, ram, 0x20_0000, 0xa000_0000 + i, 0xa020_0000 + i);
        }
        i += 0x20_0000;
    }
    unsafe { map_ram(true) };

    let bios = regs.ptrs.psx_r;
    let mut i = 0u32;
    while i < 0x40_0000 {
        unsafe {
            lut_map(rlut, bios, 0x8_0000, 0x1fc0_0000 + i, 0x1fc8_0000 + i);
            lut_map(rlut, bios, 0x8_0000, 0x9fc0_0000 + i, 0x9fc8_0000 + i);
            lut_map(rlut, bios, 0x8_0000, 0xbfc0_0000 + i, 0xbfc8_0000 + i);
        }
        i += 0x8_0000;
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxMemReset() {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    unsafe {
        regs.ptrs.psx_p.write_bytes(0xff, 0x10000);
        map_ram(true);
        kameno_load_bios(regs.ptrs.psx_r);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxMemShutdown() {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    if !regs.ptrs.psx_m.is_null() {
        unsafe { psxUnmap(regs.ptrs.psx_m.cast(), 0x0021_0000, MAP_TAG_RAM) };
    }
    if !regs.ptrs.psx_h.is_null() {
        unsafe { psxUnmap(regs.ptrs.psx_h.cast(), 0x10000, MAP_TAG_OTHER) };
    }
    if !regs.ptrs.psx_r.is_null() {
        unsafe { psxUnmap(regs.ptrs.psx_r.cast(), 0x80000, MAP_TAG_OTHER) };
    }
    regs.ptrs.psx_m = ptr::null_mut();
    regs.ptrs.psx_p = ptr::null_mut();
    regs.ptrs.psx_h = ptr::null_mut();
    regs.ptrs.psx_r = ptr::null_mut();

    unsafe { free(regs.ptrs.mem_rlut.cast()) };
    regs.ptrs.mem_rlut = ptr::null_mut();
    regs.ptrs.mem_wlut = ptr::null_mut();
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxMemOnIsolate(enable: i32) {
    unsafe {
        map_ram(enable == 0);
        kameno_cpu_notify(if enable != 0 {
            R3000ACPU_NOTIFY_CACHE_ISOLATED
        } else {
            R3000ACPU_NOTIFY_CACHE_UNISOLATED
        });
    }
}

#[inline(always)]
unsafe fn lut_lookup(lut: *const usize, mem: u32) -> Option<*mut u8> {
    let base = unsafe { *lut.add((mem >> PSXM_SHIFT) as usize) };
    if base != INVALID_PTR_VAL {
        Some(base.wrapping_add(mem as usize) as *mut u8)
    } else {
        None
    }
}

/// BIOS direct memory lookup (PSXM). Hardware registers have no host pointer.
pub(crate) unsafe fn bios_ptr(regs: &PsxRegisters, addr: u32) -> Option<*mut u8> {
    if addr & 0x7fff_fc00 == 0x1f80_0000 {
        return Some(unsafe { regs.ptrs.psx_h.add((addr & 0x3ff) as usize) });
    }
    unsafe { lut_lookup(regs.ptrs.mem_rlut, addr) }
}

#[inline(always)]
fn is_scratch_or_hw(mem: u32) -> bool {
    matches!(mem >> 16, 0x1f80 | 0x9f80 | 0xbf80)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxMemRead8(regs: *mut PsxRegisters, mem: u32) -> u8 {
    let r = unsafe { &*regs };
    if let Some(p) = unsafe { lut_lookup(r.ptrs.mem_rlut, mem) } {
        return unsafe { *p };
    }
    if is_scratch_or_hw(mem) {
        if (mem & 0xffff) < 0x400 {
            return unsafe { *r.ptrs.psx_h.add((mem & 0x3ff) as usize) };
        }
        return unsafe { psxHwRead8(regs, mem) };
    }
    0xff
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxMemRead16(regs: *mut PsxRegisters, mem: u32) -> u16 {
    let r = unsafe { &*regs };
    if let Some(p) = unsafe { lut_lookup(r.ptrs.mem_rlut, mem) } {
        return unsafe { *p.cast::<u16>() };
    }
    if is_scratch_or_hw(mem) {
        if (mem & 0xffff) < 0x400 {
            return unsafe { *r.ptrs.psx_h.add((mem & 0x3fe) as usize).cast::<u16>() };
        }
        return unsafe { psxHwRead16(regs, mem) };
    }
    0xffff
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxMemRead32(regs: *mut PsxRegisters, mem: u32) -> u32 {
    let r = unsafe { &*regs };
    if let Some(p) = unsafe { lut_lookup(r.ptrs.mem_rlut, mem) } {
        return unsafe { *p.cast::<u32>() };
    }
    if is_scratch_or_hw(mem) {
        if (mem & 0xffff) < 0x400 {
            return unsafe { *r.ptrs.psx_h.add((mem & 0x3fc) as usize).cast::<u32>() };
        }
        return unsafe { psxHwRead32(regs, mem) };
    }
    if mem == 0xfffe_0130 {
        return r.biu_reg;
    }
    0xffff_ffff
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxMemWrite8(regs: *mut PsxRegisters, mem: u32, value: u32) {
    let r = unsafe { &*regs };
    if let Some(p) = unsafe { lut_lookup(r.ptrs.mem_wlut, mem) } {
        unsafe { *p = value as u8 };
        #[cfg(target_os = "none")]
        unsafe { kameno_cpu_clear(mem & !3, 1) };
        return;
    }
    if is_scratch_or_hw(mem) {
        if (mem & 0xffff) < 0x400 {
            unsafe { *r.ptrs.psx_h.add((mem & 0x3ff) as usize) = value as u8 };
        } else {
            unsafe { psxHwWrite8(regs, mem, value) };
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxMemWrite16(regs: *mut PsxRegisters, mem: u32, value: u32) {
    let r = unsafe { &*regs };
    if let Some(p) = unsafe { lut_lookup(r.ptrs.mem_wlut, mem) } {
        unsafe { *p.cast::<u16>() = value as u16 };
        #[cfg(target_os = "none")]
        unsafe { kameno_cpu_clear(mem & !3, 1) };
        return;
    }
    if is_scratch_or_hw(mem) {
        if (mem & 0xffff) < 0x400 {
            unsafe { *r.ptrs.psx_h.add((mem & 0x3fe) as usize).cast::<u16>() = value as u16 };
        } else {
            unsafe { psxHwWrite16(regs, mem, value) };
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxMemWrite32(regs: *mut PsxRegisters, mem: u32, value: u32) {
    let r = unsafe { &mut *regs };
    if let Some(p) = unsafe { lut_lookup(r.ptrs.mem_wlut, mem) } {
        unsafe { *p.cast::<u32>() = value };
        #[cfg(target_os = "none")]
        unsafe { kameno_cpu_clear(mem & !3, 1) };
        return;
    }
    if is_scratch_or_hw(mem) {
        if (mem & 0xffff) < 0x400 {
            unsafe { *r.ptrs.psx_h.add((mem & 0x3fc) as usize).cast::<u32>() = value };
        } else {
            unsafe { psxHwWrite32(regs, mem, value) };
        }
        return;
    }
    if mem == 0xfffe_0130 {
        r.biu_reg = value;
    }
}
