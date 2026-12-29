// Copyright (C) 2026 Midworld Kim
// SPDX-License-Identifier: GPL-3.0-or-later

//! Loop fast-forward for generated RV32 code (`env.ff`).
//!
//! Skips whole passes of a loop described by [`Rv32RecFf`] up to the pass
//! before the next event check that would fire, or before a pass that leaves
//! the loop, producing the same state as running them.

use core::ptr;

use crate::mem::psxMemRead32;
use crate::regs::{CP0_CAUSE, CP0_SR, PsxRegisters};

use super::cache::publish;
use super::runtime::s3_rel;
use super::{
    PAGE_WORDS, REC, REC_CALLBACK, REC_TICK, RV32REC_FF_MAX, RV32REC_FF_REG, RV32REC_FF_WORD,
    Rv32RecFf, psxm, ram_word, rv32rec_ff_off, tick_on,
};

const FFM_NONE: u8 = 0;
const FFM_RAM: u8 = 1;
const FFM_COUNTER: u8 = 2;
const FFM_GPU: u8 = 3;

#[derive(Clone, Copy)]
struct FfMem {
    kind: u8,
    p: *const u8,
}

impl FfMem {
    const fn zero() -> Self {
        Self {
            kind: FFM_NONE,
            p: ptr::null(),
        }
    }
}

struct Ff {
    regs: *mut PsxRegisters,
    d: *const Rv32RecFf,
    s3: u32,
    cp: *const u8,
    m: [FfMem; RV32REC_FF_MAX],
    gat: [u8; RV32REC_FF_MAX],
    ga: [u32; RV32REC_FF_MAX],
    ng: usize,
}

impl Ff {
    const fn zero() -> Self {
        Self {
            regs: ptr::null_mut(),
            d: ptr::null(),
            s3: 0,
            cp: ptr::null(),
            m: [FfMem::zero(); RV32REC_FF_MAX],
            gat: [0; RV32REC_FF_MAX],
            ga: [0; RV32REC_FF_MAX],
            ng: 0,
        }
    }
}

#[unsafe(link_section = ".bss.psram")]
static mut FF_STATE: Ff = Ff::zero();
/// `subCycle` plus the ticks left after counting whole instructions.
static mut FF_SUBC: u32 = 0;

/// The cycle after `x` instructions from the cycle count in `regs`.
#[inline]
unsafe fn ff_cycle(regs: &PsxRegisters, x: u64) -> u32 {
    let subc = unsafe { FF_SUBC } as u64;
    regs.cycle
        .wrapping_add(((subc.wrapping_add(x.wrapping_mul(regs.sub_cycle_step as u64))) >> 16) as u32)
}

/// The fewest instructions after which the cycle reaches `c`.
#[inline]
unsafe fn ff_insns(regs: &PsxRegisters, c: u32) -> u64 {
    let subc = unsafe { FF_SUBC } as u64;
    let need = ((c.wrapping_sub(regs.cycle) as u64) << 16).wrapping_sub(subc);
    let step = regs.sub_cycle_step as u64;
    need.wrapping_add(step.wrapping_sub(1)) / step
}

/// GPUSTAT as a load from `addr` reads it at cycle `c`.
unsafe fn ff_gpu(regs: &mut PsxRegisters, addr: u32, c: u32) -> u32 {
    let save = regs.cycle;
    regs.cycle = c;
    let v = unsafe { psxMemRead32(regs, addr) };
    regs.cycle = save;
    v
}

#[inline]
unsafe fn ff_code(d: *const Rv32RecFf, i: usize) -> u32 {
    unsafe { *(*d).code.as_ptr().add(i) }
}

/// Finds the memory of the load at word `i` from its address.
unsafe fn ff_find(f: &mut Ff, i: usize, addr: u32) -> bool {
    let op = unsafe { ff_code(f.d, i) } >> 26;
    let size: u32 = if op == 0x20 || op == 0x24 {
        1
    } else if op == 0x21 || op == 0x25 {
        2
    } else {
        4
    };
    let regs = unsafe { &*f.regs };
    if (addr & (size - 1)) == 0
        && let Some(p) = unsafe { psxm(regs, addr, false) }
    {
        if !f.cp.is_null() {
            let pa = p as usize;
            let ca = f.cp as usize;
            if pa < ca.wrapping_add(4) && ca < pa.wrapping_add(size as usize) {
                return false;
            }
        }
        f.m[i].kind = FFM_RAM;
        f.m[i].p = p;
        return true;
    }
    if op != 0x23 || (addr != 0x1f80_1814 && addr != 0x9f80_1814 && addr != 0xbf80_1814) {
        return false;
    }
    f.m[i].kind = FFM_GPU;
    f.ga[f.ng] = addr;
    f.gat[f.ng] = i as u8;
    f.ng += 1;
    true
}

/// Runs pass `j` (from 1) on `r` with counter word `*cw`.
/// Returns 1 when the pass continues, 0 when it leaves, -1 when unqualified.
unsafe fn ff_pass(
    f: &mut Ff,
    j: u64,
    r: &mut [u32; 32],
    cw: &mut u32,
    gv: &mut [u32; RV32REC_FF_MAX],
    find: bool,
) -> i32 {
    let d = unsafe { &*f.d };
    let n = d.n as usize;
    let mut g = 0usize;

    for i in 0..n {
        let c = unsafe { ff_code(f.d, i) };
        let op = c >> 26;
        let rs = ((c >> 21) & 31) as usize;
        let rt = ((c >> 16) & 31) as usize;
        let rd = ((c >> 11) & 31) as usize;
        let sa = (c >> 6) & 31;
        let a = r[rs];
        let b = r[rt];
        let imm = (c as i16) as i32;

        match op {
            0x00 => {
                let v = match c & 63 {
                    0x00 => b.wrapping_shl(sa),
                    0x02 => b.wrapping_shr(sa),
                    0x03 => ((b as i32).wrapping_shr(sa)) as u32,
                    0x04 => b.wrapping_shl(a & 31),
                    0x06 => b.wrapping_shr(a & 31),
                    0x07 => ((b as i32).wrapping_shr(a & 31)) as u32,
                    0x21 => a.wrapping_add(b),
                    0x23 => a.wrapping_sub(b),
                    0x24 => a & b,
                    0x25 => a | b,
                    0x26 => a ^ b,
                    0x27 => !(a | b),
                    0x2a => u32::from((a as i32) < (b as i32)),
                    0x2b => u32::from(a < b),
                    _ => return -1,
                };
                if rd != 0 {
                    r[rd] = v;
                }
            }
            0x01 | 0x04..=0x07 => {
                let taken = match op {
                    0x01 => {
                        if rt != 0 {
                            (a as i32) >= 0
                        } else {
                            (a as i32) < 0
                        }
                    }
                    0x04 => a == b,
                    0x05 => a != b,
                    0x06 => (a as i32) <= 0,
                    _ => (a as i32) > 0,
                };
                if taken != (((d.taken >> i) & 1) != 0) {
                    return 0;
                }
            }
            0x02 => {}
            0x09..=0x0f => {
                let v = match op {
                    0x09 => a.wrapping_add(imm as u32),
                    0x0a => u32::from((a as i32) < imm),
                    0x0b => u32::from(a < (imm as u32)),
                    0x0c => a & (c & 0xffff),
                    0x0d => a | (c & 0xffff),
                    0x0e => a ^ (c & 0xffff),
                    _ => c << 16,
                };
                if rt != 0 {
                    r[rt] = v;
                }
            }
            0x2b => {
                *cw = b;
            }
            _ => {
                let addr = a.wrapping_add(imm as u32);
                if find && f.m[i].kind == FFM_NONE && !unsafe { ff_find(f, i, addr) } {
                    return -1;
                }
                let v = if f.m[i].kind == FFM_COUNTER {
                    *cw
                } else if f.m[i].kind == FFM_GPU {
                    if find {
                        let regs = unsafe { &mut *f.regs };
                        let cyc = unsafe {
                            ff_cycle(
                                regs,
                                (f.s3 as u64)
                                    .wrapping_add(j.wrapping_sub(1).wrapping_mul(n as u64))
                                    .wrapping_add(i as u64)
                                    .wrapping_add(1),
                            )
                        };
                        gv[g] = unsafe { ff_gpu(regs, addr, cyc) };
                    }
                    let val = gv[g];
                    g += 1;
                    val
                } else {
                    match op {
                        0x20 => unsafe { *f.m[i].p as i8 as i32 as u32 },
                        0x21 => unsafe { ptr::read_unaligned(f.m[i].p.cast::<u16>()) as i16 as i32 as u32 },
                        0x23 => unsafe { ptr::read_unaligned(f.m[i].p.cast::<u32>()) },
                        0x24 => unsafe { *f.m[i].p as u32 },
                        0x25 => unsafe { ptr::read_unaligned(f.m[i].p.cast::<u16>()) as u32 },
                        _ => return -1,
                    }
                };
                if rt != 0 {
                    r[rt] = v;
                }
            }
        }
    }
    1
}

/// The smallest `j >= 1` with `(j - 1) * delta == t (mod 2^32)`, or 0.
pub(crate) fn ff_solve(delta: u32, t: u32) -> u64 {
    if delta == 0 {
        return 0;
    }
    let z = delta.trailing_zeros();
    let d_odd = delta >> z;
    if z != 0 && (t & ((1u32 << z) - 1)) != 0 {
        return 0;
    }
    let mut x = d_odd;
    for _ in 0..5 {
        x = x.wrapping_mul(2u32.wrapping_sub(d_odd.wrapping_mul(x)));
    }
    x = (t >> z).wrapping_mul(x);
    if z != 0 {
        x &= u32::MAX >> z;
    }
    (x as u64) + 1
}

/// Reads the GPU loads of pass `j`.
unsafe fn ff_gpus(f: &mut Ff, j: u64, gv: &mut [u32; RV32REC_FF_MAX]) {
    let n = unsafe { (*f.d).n as u64 };
    let regs = unsafe { &mut *f.regs };
    for q in 0..f.ng {
        let cyc = unsafe {
            ff_cycle(
                regs,
                (f.s3 as u64)
                    .wrapping_add(j.wrapping_sub(1).wrapping_mul(n))
                    .wrapping_add(f.gat[q] as u64)
                    .wrapping_add(1),
            )
        };
        gv[q] = unsafe { ff_gpu(regs, f.ga[q], cyc) };
    }
}

/// The loop cannot be skipped at this site: no more calls from it.
unsafe fn ff_off(d: *mut Rv32RecFf, s3: u32) -> u32 {
    let rec = unsafe { &mut *(&raw mut REC) };
    if rec.failed == 0 {
        let patched = unsafe { rv32rec_ff_off(d) };
        if !unsafe { publish(patched, 4) } {
            rec.failed = 1;
        }
    }
    s3
}

pub(super) unsafe extern "C" fn ff_run(
    regs: *mut PsxRegisters,
    pass: u32,
    mut s3: u32,
    s4: u32,
) -> u32 {
    let rec = unsafe { &mut *(&raw mut REC) };
    let regs_ref = unsafe { &mut *regs };
    let d_ptr = unsafe { rec.code.add(pass.wrapping_sub(rec.code_addr) as usize) }.cast::<Rv32RecFf>();
    let d = unsafe { &*d_ptr };
    let st = unsafe { REC_TICK.st };
    let s3t = s3;
    let dn_st = (d.n as u32).wrapping_mul(st);

    if (s4.wrapping_sub(s3) as i32) <= (dn_st as i32)
        || unsafe { REC_CALLBACK } != 0
        || regs_ref.stop != 0
    {
        return s3;
    }
    let kdue = (s4.wrapping_sub(s3).wrapping_sub(1) / dn_st) as u64;
    unsafe { FF_SUBC = regs_ref.sub_cycle };
    if unsafe { tick_on() } {
        s3 = unsafe { s3_rel(regs_ref, s3) } as u32;
        unsafe {
            FF_SUBC = FF_SUBC.wrapping_add((s3 % st) << REC_TICK.q);
        }
        s3 /= st;
    }
    let pending = unsafe { (regs_ref.hw_u32(0x1070) & regs_ref.hw_u32(0x1074)) != 0 };
    if (pending && (regs_ref.cp0.r[CP0_SR] & 0x401) == 0x401)
        || pending != ((regs_ref.cp0.r[CP0_CAUSE] & 0x400) != 0)
        || regs_ref.bios_branch_check != rec.env.bios_check
    {
        return s3t;
    }

    let f = unsafe { &mut *(&raw mut FF_STATE) };
    for m in f.m[..d.n as usize].iter_mut() {
        *m = FfMem::zero();
    }
    f.ng = 0;
    f.regs = regs;
    f.d = d_ptr;
    f.s3 = s3;
    f.cp = ptr::null();

    let mut r = [0u32; 32];
    r.copy_from_slice(&regs_ref.gpr[..32]);
    let step = d.delta as u32;
    let mut cp: *mut u8 = ptr::null_mut();
    let mut c0: u32 = 0;

    if d.counter == RV32REC_FF_WORD {
        let a = r[d.reg as usize].wrapping_add(d.off as i32 as u32);
        let Some(w) = ram_word(a) else {
            return unsafe { ff_off(d_ptr, s3t) };
        };
        if (a & 3) != 0 || rec.page_code[(w / PAGE_WORDS) as usize] != 0 {
            return unsafe { ff_off(d_ptr, s3t) };
        }
        let Some(wp) = (unsafe { psxm(regs_ref, a, true) }) else {
            return unsafe { ff_off(d_ptr, s3t) };
        };
        let Some(rp) = (unsafe { psxm(regs_ref, a, false) }) else {
            return unsafe { ff_off(d_ptr, s3t) };
        };
        if rp != wp {
            return unsafe { ff_off(d_ptr, s3t) };
        }
        cp = wp;
        f.cp = cp;
        c0 = unsafe { ptr::read_unaligned(cp.cast::<u32>()) };
        for i in 0..(d.n as usize) {
            let c = unsafe { ff_code(d_ptr, i) };
            if (c >> 26) >= 0x20
                && ((c >> 21) & 31) == d.reg as u32
                && (c as i16) == d.off
            {
                f.m[i].kind = FFM_COUNTER;
            }
        }
    } else if d.counter == RV32REC_FF_REG {
        c0 = r[d.reg as usize];
    }

    let mut jexit: u64 = u64::MAX;
    for e in 0..(d.nexit as usize) {
        let ex = d.exit[e];
        let target = r[ex.reg as usize]
            .wrapping_sub(ex.add as u32)
            .wrapping_sub(c0);
        let x = ff_solve(step, target);
        if x != 0 && x < jexit {
            jexit = x;
        }
    }

    let mut gv = [0u32; RV32REC_FF_MAX];
    let mut t = [0u32; 32];
    let mut j: u64 = 1;
    while j <= kdue && j < jexit {
        let gi = regs_ref.gpu_idle_after;
        let mut next: u64 = u64::MAX;
        let mut cw = c0.wrapping_add(((j - 1) as u32).wrapping_mul(step));
        t.copy_from_slice(&r);
        if d.counter == RV32REC_FF_REG {
            t[d.reg as usize] = cw;
        }
        if j > 1 {
            unsafe { ff_gpus(f, j, &mut gv) };
        }
        let cont = unsafe { ff_pass(f, j, &mut t, &mut cw, &mut gv, j == 1) };
        if cont < 0 {
            return unsafe { ff_off(d_ptr, s3t) };
        }
        if cont == 0 {
            jexit = j;
            break;
        }
        for q in 0..f.ng {
            let x = (s3 as u64)
                .wrapping_add(j.wrapping_sub(1).wrapping_mul(d.n as u64))
                .wrapping_add(f.gat[q] as u64)
                .wrapping_add(1);
            let c = unsafe { ff_cycle(regs_ref, x) };
            let at = [
                if (gi.wrapping_sub(c) as i32) >= 0 {
                    gi.wrapping_add(1)
                } else {
                    gi.wrapping_add(0x8000_0001)
                },
                (c | 2047).wrapping_add(1),
            ];
            for &target_c in &at {
                let mut y = unsafe { ff_insns(regs_ref, target_c) };
                if y <= x {
                    continue;
                }
                y = (y
                    .wrapping_sub(f.gat[q] as u64)
                    .wrapping_sub(1)
                    .wrapping_sub(s3 as u64)
                    .wrapping_add(d.n as u64)
                    .wrapping_sub(1))
                    / (d.n as u64)
                    + 1;
                if y < next {
                    next = y;
                }
            }
        }
        if next == u64::MAX {
            break;
        }
        j = if next > j { next } else { j + 1 };
    }

    let k = (if jexit.wrapping_sub(1) < kdue {
        jexit.wrapping_sub(1)
    } else {
        kdue
    }) as u32;
    if k == 0 {
        return s3t;
    }

    let mut cw = c0.wrapping_add(k.wrapping_sub(1).wrapping_mul(step));
    if d.counter == RV32REC_FF_REG {
        r[d.reg as usize] = cw;
    }
    unsafe { ff_gpus(f, k as u64, &mut gv) };
    if unsafe { ff_pass(f, k as u64, &mut r, &mut cw, &mut gv, false) } != 1 {
        return s3t;
    }
    regs_ref.gpr[1..32].copy_from_slice(&r[1..32]);
    if d.counter == RV32REC_FF_WORD {
        unsafe { ptr::write_unaligned(cp.cast::<u32>(), cw) };
    }
    s3t.wrapping_add(k.wrapping_mul(dn_st))
}
