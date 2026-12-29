// SPDX-License-Identifier: GPL-3.0-or-later

//! PlayStation internal root counters (timers 0, 1, 2, and VSync/HSync base 3)
//! (`psxcounters.h`).
//!
//! Replaces `core/libpcsxcore/psxcounters.c` with matching C ABI symbols.

use core::ffi::c_void;
use core::ptr;
use core::sync::atomic::{AtomicU32, Ordering};

use crate::regs::{PSXCLK, PSXINT_RCNT, psxRegs};

const RC_SYNC_MODE_ENABLE: u16 = 0x0001;
const RC01_UNBLANK_RESET: u16 = 1 << 1;
const RC01_UNBLANK_RESET2: u16 = 2 << 1;
const RC2_STOP: u16 = 0 << 1;
const RC2_STOP2: u16 = 3 << 1;
const RC_COUNT_TO_TARGET: u16 = 0x0008;
const RC_IRQ_ON_TARGET: u16 = 0x0010;
const RC_IRQ_ON_OVERFLOW: u16 = 0x0020;
const RC_IRQ_REGENERATE: u16 = 0x0040;
const RC0_PIXEL_CLOCK: u16 = 0x0100;
const RC1_HSYNC_CLOCK: u16 = 0x0100;
const RC2_ONE_EIGHTH_CLOCK: u16 = 0x0200;
const RC_UNKNOWN10: u16 = 0x0400;
const RC_COUNT_EQ_TARGET: u16 = 0x0800;
const RC_OVERFLOW: u16 = 0x1000;

const COUNTER_QUANTITY: usize = 4;
const COUNT_TO_OVERFLOW: u32 = 0;
const COUNT_TO_TARGET: u32 = 1;
const HSYNC_TOTAL: [u32; 2] = [263, 314];
const VBLANK_START: u32 = 240;

const PSXGPU_LCF: u32 = 1 << 31;
const PSXGPU_NBUSY: u32 = 1 << 26;
const PSXGPU_ILACE: u32 = 1 << 22;
const PSXGPU_DHEIGHT: u32 = 1 << 19;
const PSXGPU_FIELD: u32 = 1 << 13;
const PSXGPU_ILACE_BITS: u32 = PSXGPU_ILACE | PSXGPU_DHEIGHT;
const PSXGPU_TIMING_BITS: u32 = PSXGPU_LCF | PSXGPU_NBUSY | PSXGPU_FIELD;

const FPS_FRACTIONAL_PAL: f64 = 53203425.0 / 314.0 / 3406.0;
const FPS_FRACTIONAL_NTSC: f64 = 53693175.0 / 263.0 / 3413.0;
const FRAME_CYCLES_FRAC_PAL: u32 = (PSXCLK as f64 / FPS_FRACTIONAL_PAL) as u32;
const FRAME_CYCLES_FRAC_NTSC: u32 = (PSXCLK as f64 / FPS_FRACTIONAL_NTSC) as u32;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Rcnt {
    pub mode: u16,
    pub target: u16,
    pub rate: u32,
    pub irq: u32,
    pub counter_state: u32,
    pub irq_state: u32,
    pub cycle: u32,
    pub cycle_start: u32,
}

#[cfg(not(target_os = "none"))]
impl Rcnt {
    const fn zero() -> Self {
        Self {
            mode: 0,
            target: 0,
            rate: 0,
            irq: 0,
            counter_state: 0,
            irq_state: 0,
            cycle: 0,
            cycle_start: 0,
        }
    }
}

#[cfg(not(target_os = "none"))]
#[unsafe(no_mangle)]
pub static mut rcnts: [Rcnt; COUNTER_QUANTITY] = [Rcnt::zero(); COUNTER_QUANTITY];

#[cfg(target_os = "none")]
unsafe extern "C" {
    pub static mut rcnts: [Rcnt; COUNTER_QUANTITY];
}

#[unsafe(no_mangle)]
pub static mut hSyncCount: u32 = 0;
#[unsafe(no_mangle)]
pub static mut frame_counter: u32 = 0;

static HSYNC_STEPS: AtomicU32 = AtomicU32::new(0);

unsafe extern "C" {
    static GPU_vBlank: Option<unsafe extern "C" fn(i32, i32)>;
    static GPU_readStatus: Option<unsafe extern "C" fn() -> u32>;
    static SPU_async: Option<unsafe extern "C" fn(u32, u32)>;
    fn EmuUpdate();
    fn kameno_psx_type() -> i32;
    fn kameno_fractional_framerate() -> i32;
    fn kameno_gzfreeze(f: *mut c_void, mode: i32, ptr: *mut c_void, size: u32);
}

#[inline(always)]
fn psx_type() -> usize {
    if unsafe { kameno_psx_type() } != 0 { 1 } else { 0 }
}

#[inline(always)]
fn frame_cycles() -> u32 {
    let pal = psx_type() != 0;
    if unsafe { kameno_fractional_framerate() } != 0 {
        if pal { FRAME_CYCLES_FRAC_PAL } else { FRAME_CYCLES_FRAC_NTSC }
    } else if pal {
        PSXCLK / 50
    } else {
        PSXCLK / 60
    }
}

#[inline(always)]
fn line_cycles() -> u32 {
    if psx_type() != 0 {
        PSXCLK / 50 / HSYNC_TOTAL[1]
    } else {
        PSXCLK / 60 / HSYNC_TOTAL[0]
    }
}

#[inline(always)]
unsafe fn set_irq(irq: u32) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    unsafe { *regs.hw_u32_mut(0x1070) |= irq };
}

#[inline(always)]
unsafe fn rcnt_slice() -> &'static mut [Rcnt; COUNTER_QUANTITY] {
    unsafe { &mut *(&raw mut rcnts) }
}

#[inline(always)]
unsafe fn wcount_inner(index: usize, value: u32) {
    let value = value & 0xffff;
    let regs = unsafe { &*(&raw const psxRegs) };
    let r = &mut unsafe { rcnt_slice() }[index];
    r.cycle_start = regs.cycle.wrapping_sub(value.wrapping_mul(r.rate));
    if value < u32::from(r.target) {
        r.cycle = u32::from(r.target).wrapping_mul(r.rate);
        r.counter_state = COUNT_TO_TARGET;
    } else {
        r.cycle = 0x10000u32.wrapping_mul(r.rate);
        r.counter_state = COUNT_TO_OVERFLOW;
    }
}

#[inline(always)]
unsafe fn rcount_inner(index: usize) -> u32 {
    let regs = unsafe { &*(&raw const psxRegs) };
    let r = &unsafe { rcnt_slice() }[index];
    let mut count = regs.cycle.wrapping_sub(r.cycle_start);
    if r.rate > 1 {
        count /= r.rate;
    }
    count & 0xffff
}

unsafe fn wmode_inner(index: usize, value: u32) {
    let v = value as u16;
    let r = &mut unsafe { rcnt_slice() }[index];
    r.mode = v;
    match index {
        0 => r.rate = if (v & RC0_PIXEL_CLOCK) != 0 { 5 } else { 1 },
        1 => r.rate = if (v & RC1_HSYNC_CLOCK) != 0 { line_cycles() } else { 1 },
        2 => {
            r.rate = if (v & RC2_ONE_EIGHTH_CLOCK) != 0 { 8 } else { 1 };
            let sync = v & 7;
            if sync == (RC_SYNC_MODE_ENABLE | RC2_STOP) || sync == (RC_SYNC_MODE_ENABLE | RC2_STOP2) {
                r.rate = 0xffff_ffff;
            }
        }
        _ => {}
    }
}

unsafe fn rcnt_set() {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let rs = unsafe { rcnt_slice() };
    regs.psx_next_s_counter = regs.cycle;
    regs.psx_next_counter = 0x7fff_ffff;

    for r in rs.iter() {
        let count_to_update = r
            .cycle
            .wrapping_sub(regs.psx_next_s_counter.wrapping_sub(r.cycle_start))
            as i32;
        if count_to_update < 0 {
            regs.psx_next_counter = 0;
            break;
        }
        if count_to_update < regs.psx_next_counter as i32 {
            regs.psx_next_counter = count_to_update as u32;
        }
    }

    let next = regs.psx_next_counter;
    regs.set_event(PSXINT_RCNT, next);
}

unsafe fn rcnt_reset(index: usize) {
    let cycle = unsafe { (*(&raw const psxRegs)).cycle };
    let r = &mut unsafe { rcnt_slice() }[index];
    r.mode |= RC_UNKNOWN10;

    if r.counter_state == COUNT_TO_TARGET {
        let mut rcycles = cycle.wrapping_sub(r.cycle_start);
        if (r.mode & RC_COUNT_TO_TARGET) != 0 {
            rcycles = rcycles.wrapping_sub(u32::from(r.target).wrapping_mul(r.rate));
            r.cycle_start = cycle.wrapping_sub(rcycles);
        } else {
            r.cycle = 0x10000u32.wrapping_mul(r.rate);
            r.counter_state = COUNT_TO_OVERFLOW;
        }

        if (r.mode & RC_IRQ_ON_TARGET) != 0
            && ((r.mode & RC_IRQ_REGENERATE) != 0 || r.irq_state == 0)
        {
            let irq = r.irq;
            r.irq_state = 1;
            unsafe { set_irq(irq) };
        }

        r.mode |= RC_COUNT_EQ_TARGET;

        if rcycles < 0x10000u32.wrapping_mul(r.rate) {
            return;
        }
    }

    if r.counter_state == COUNT_TO_OVERFLOW {
        let rcycles = cycle
            .wrapping_sub(r.cycle_start)
            .wrapping_sub(0x10000u32.wrapping_mul(r.rate));
        r.cycle_start = cycle.wrapping_sub(rcycles);

        if rcycles < u32::from(r.target).wrapping_mul(r.rate) {
            r.cycle = u32::from(r.target).wrapping_mul(r.rate);
            r.counter_state = COUNT_TO_TARGET;
        }

        if (r.mode & RC_IRQ_ON_OVERFLOW) != 0
            && ((r.mode & RC_IRQ_REGENERATE) != 0 || r.irq_state == 0)
        {
            let irq = r.irq;
            r.irq_state = 1;
            unsafe { set_irq(irq) };
        }

        r.mode |= RC_OVERFLOW;
    }
}

unsafe fn schedule_rcnt_base() {
    let pt = psx_type();
    let hsync = unsafe { hSyncCount };
    let steps = if hsync < VBLANK_START {
        VBLANK_START - hsync
    } else {
        HSYNC_TOTAL[pt].wrapping_sub(hsync)
    };
    HSYNC_STEPS.store(steps, Ordering::Relaxed);

    let r3 = &mut unsafe { rcnt_slice() }[3];
    if hsync.wrapping_add(steps) == HSYNC_TOTAL[pt] {
        r3.cycle = frame_cycles();
    } else {
        let mult: u32 = if pt != 0 { 8836089 } else { 8791293 };
        r3.cycle = steps.wrapping_mul(mult) >> 12;
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn psxGetFps() -> f64 {
    let pal = psx_type() != 0;
    if unsafe { kameno_fractional_framerate() } != 0 {
        if pal { FPS_FRACTIONAL_PAL } else { FPS_FRACTIONAL_NTSC }
    } else if pal {
        50.0
    } else {
        60.0
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxRcntUpdate() {
    let cycle = unsafe { (*(&raw const psxRegs)).cycle };

    // rcnt 0
    loop {
        let (mode, cycle_start, rcycle) = {
            let r0 = &unsafe { rcnt_slice() }[0];
            (r0.mode, r0.cycle_start, r0.cycle)
        };
        let cycles_passed = cycle.wrapping_sub(cycle_start);
        if cycles_passed < rcycle {
            break;
        }
        let sync = mode & 7;
        if (sync == (RC_SYNC_MODE_ENABLE | RC01_UNBLANK_RESET)
            || sync == (RC_SYNC_MODE_ENABLE | RC01_UNBLANK_RESET2))
            && cycles_passed > line_cycles()
        {
            let lc = line_cycles();
            let q = cycles_passed / (lc + 1);
            let rs = unsafe { rcnt_slice() };
            rs[0].cycle_start = cycle_start.wrapping_add(q.wrapping_mul(lc));
            break;
        }
        unsafe { rcnt_reset(0) };
    }

    // rcnt 1
    while cycle.wrapping_sub(unsafe { rcnt_slice() }[1].cycle_start) >= unsafe { rcnt_slice() }[1].cycle {
        unsafe { rcnt_reset(1) };
    }

    // rcnt 2
    while cycle.wrapping_sub(unsafe { rcnt_slice() }[2].cycle_start) >= unsafe { rcnt_slice() }[2].cycle {
        unsafe { rcnt_reset(2) };
    }

    // rcnt base (3)
    if cycle.wrapping_sub(unsafe { rcnt_slice() }[3].cycle_start) >= unsafe { rcnt_slice() }[3].cycle {
        let steps = HSYNC_STEPS.load(Ordering::Relaxed);
        let hsync = unsafe {
            hSyncCount = hSyncCount.wrapping_add(steps);
            hSyncCount
        };

        if hsync == VBLANK_START {
            let regs = unsafe { &mut *(&raw mut psxRegs) };
            unsafe { *regs.hw_u32_mut(0x1814) &= !PSXGPU_LCF };
            if let Some(f) = unsafe { GPU_vBlank } {
                unsafe { f(1, 0) };
            }
            unsafe { set_irq(0x01) };
            unsafe { EmuUpdate() };
            if let Some(f) = unsafe { SPU_async } {
                unsafe { f(cycle, 1) };
            }
        }

        let pt = psx_type();
        if hsync >= HSYNC_TOTAL[pt] {
            let fc = frame_cycles();
            let base_start = {
                let r3 = &mut unsafe { rcnt_slice() }[3];
                r3.cycle_start = r3.cycle_start.wrapping_add(fc);
                r3.cycle_start
            };
            let fcnt = unsafe {
                hSyncCount = 0;
                frame_counter = frame_counter.wrapping_add(1);
                frame_counter
            };

            let regs = unsafe { &mut *(&raw mut psxRegs) };
            let mut status = unsafe { regs.hw_u32(0x1814) } & PSXGPU_TIMING_BITS;
            if let Some(f) = unsafe { GPU_readStatus } {
                status |= unsafe { f() } & !PSXGPU_TIMING_BITS;
            }
            status |= PSXGPU_FIELD;
            let mut field = 0i32;
            if (status & PSXGPU_ILACE_BITS) == PSXGPU_ILACE_BITS {
                field = (fcnt & 1) as i32;
                status |= (field as u32) << 31;
                status ^= (field as u32) << 13;
            }
            unsafe { *regs.hw_u32_mut(0x1814) = status };
            if let Some(f) = unsafe { GPU_vBlank } {
                unsafe { f(0, field) };
            }
            if (regs.gpu_idle_after.wrapping_sub(regs.cycle) as i32) < 0 {
                regs.gpu_idle_after = regs.cycle.wrapping_sub(1);
            }

            let rs = unsafe { rcnt_slice() };
            let s0 = rs[0].mode & 7;
            if s0 == (RC_SYNC_MODE_ENABLE | RC01_UNBLANK_RESET)
                || s0 == (RC_SYNC_MODE_ENABLE | RC01_UNBLANK_RESET2)
            {
                rs[0].cycle_start = base_start;
            }

            let s1 = rs[1].mode & 7;
            if s1 == (RC_SYNC_MODE_ENABLE | RC01_UNBLANK_RESET)
                || s1 == (RC_SYNC_MODE_ENABLE | RC01_UNBLANK_RESET2)
            {
                rs[1].cycle_start = base_start;
            } else if (rs[1].mode & RC1_HSYNC_CLOCK) != 0 {
                let c = regs.cycle.wrapping_sub(rs[1].cycle_start) / rs[1].rate;
                unsafe { wcount_inner(1, c) };
            }
        }

        unsafe { schedule_rcnt_base() };
    }

    unsafe { rcnt_set() };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxRcntWcount(index: u32, value: u32) {
    unsafe {
        wcount_inner(index as usize, value);
        rcnt_set();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxRcntWmode(index: u32, value: u32) {
    let idx = index as usize;
    unsafe {
        wmode_inner(idx, value);
        wcount_inner(idx, 0);
        rcnt_slice()[idx].irq_state = 0;
        rcnt_set();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxRcntWtarget(index: u32, value: u32) {
    let idx = index as usize;
    unsafe {
        rcnt_slice()[idx].target = value as u16;
        let cur = rcount_inner(idx);
        wcount_inner(idx, cur);
        rcnt_set();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxRcntRcount0() -> u32 {
    let rs = unsafe { rcnt_slice() };
    let sync = rs[0].mode & 7;
    if sync == (RC_SYNC_MODE_ENABLE | RC01_UNBLANK_RESET)
        || sync == (RC_SYNC_MODE_ENABLE | RC01_UNBLANK_RESET2)
    {
        let cycle = unsafe { (*(&raw const psxRegs)).cycle };
        let count = cycle.wrapping_sub(rs[0].cycle_start) % line_cycles();
        rs[0].cycle_start = cycle.wrapping_sub(count);
        count
    } else {
        unsafe { rcount_inner(0) }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxRcntRcount1() -> u32 {
    unsafe { rcount_inner(1) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxRcntRcount2() -> u32 {
    unsafe { rcount_inner(2) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxRcntRmode(index: u32) -> u32 {
    let r = &mut unsafe { rcnt_slice() }[index as usize];
    let mode = r.mode;
    r.mode &= 0xe7ff;
    u32::from(mode)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxRcntRtarget(index: u32) -> u32 {
    u32::from(unsafe { rcnt_slice() }[index as usize].target)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxRcntInit() {
    let rs = unsafe { rcnt_slice() };
    rs[0].rate = 1;
    rs[0].irq = 0x10;
    rs[1].rate = 1;
    rs[1].irq = 0x20;
    rs[2].rate = 1;
    rs[2].irq = 0x40;
    rs[3].rate = 1;

    for i in 0..COUNTER_QUANTITY {
        unsafe { wcount_inner(i, 0) };
    }
    unsafe { hSyncCount = 0 };
    HSYNC_STEPS.store(1, Ordering::Relaxed);
    unsafe {
        schedule_rcnt_base();
        rcnt_set();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxRcntFreeze(f: *mut c_void, mode: i32) -> i32 {
    let mut spu_sync_count = 0u32;
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    unsafe {
        kameno_gzfreeze(
            f,
            mode,
            (&raw mut rcnts).cast(),
            (core::mem::size_of::<Rcnt>() * COUNTER_QUANTITY) as u32,
        );
        kameno_gzfreeze(f, mode, (&raw mut hSyncCount).cast(), 4);
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut spu_sync_count).cast(), 4);
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut regs.psx_next_counter).cast(), 4);
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut regs.psx_next_s_counter).cast(), 4);
    }

    if mode == 0 {
        let rs = unsafe { rcnt_slice() };
        rs[3].rate = 1;
        for i in 0..(COUNTER_QUANTITY - 1) {
            let m = u32::from(rs[i].mode);
            unsafe { wmode_inner(i, m) };
            let count = regs.cycle.wrapping_sub(rs[i].cycle_start) / rs[i].rate;
            if count > 0x1000 {
                unsafe { wcount_inner(i, count & 0xffff) };
            }
        }
        unsafe {
            schedule_rcnt_base();
            rcnt_set();
        }
    }
    0
}
