// Copyright (C) 2026 Midworld Kim
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fast GTE handlers called by compiled PS1 blocks.

use crate::gte::{GteHandler, PsxCp2Regs, gteGetHandler, gteGetHandler_nf};
use crate::gte_divider::DIVIDE;

#[cfg(target_os = "none")]
unsafe extern "C" {
    // Stored immediately after psxRegs by jit_stack.S.
    pub static mut rv32rec_gte_known: u32;
    pub static mut rv32rec_gte_unr: u32;
}

#[cfg(not(target_os = "none"))]
#[allow(non_upper_case_globals)]
pub static mut rv32rec_gte_known: u32 = 0;

#[unsafe(no_mangle)]
pub static mut rv32rec_gte_self: *mut core::ffi::c_void = core::ptr::null_mut();
#[unsafe(no_mangle)]
pub static mut rv32rec_gte_task: *mut core::ffi::c_void = core::ptr::null_mut();

/// Called when a PIE kernel ran: clears the cached q4-q6 rotation-matrix bit
/// if running on core 0 in the recompiler task.
#[cfg(target_os = "none")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rv32rec_gte_pie_used() {
    let core: u32;
    unsafe { core::arch::asm!("csrr {}, mhartid", out(reg) core, options(nomem, nostack)) };
    if core == 0 && unsafe { rv32rec_gte_self == rv32rec_gte_task } {
        unsafe { rv32rec_gte_known &= !0x10 };
    }
}

#[cfg(target_os = "none")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_mdec_pie_used() {
    unsafe { rv32rec_gte_pie_used() };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rv32rec_gte_ctc2(reg: i32) {
    let group = if reg < 8 || matches!(reg, 24 | 25 | 27 | 28) {
        0xff
    } else if reg < 24 {
        0xff00
    } else {
        0
    };
    unsafe { rv32rec_gte_known &= !group };
}

const fn matrix_bit(index: usize) -> u32 {
    if index == 0 { 1 } else { 1 << (6 + index * 2) }
}

// These bounds keep each dot product in i32 and the translated sum in 44 bits.
fn matrix_small(words: &[u32; 8]) -> bool {
    let mut bits = 0;
    for &word in &words[..4] {
        bits |= word ^ word << 1;
    }
    let last = words[4] << 16;
    (bits & 0x8000_8000) | ((last ^ last << 1) & 0x8000_0000) == 0
}

#[inline(always)]
unsafe fn in_range(regs: &PsxCp2Regs, need: u32) -> bool {
    let miss = need & !unsafe { rv32rec_gte_known };
    if miss == 0 {
        return true;
    }
    for (i, words) in regs.c.as_chunks::<8>().0.iter().take(3).enumerate() {
        let bit = matrix_bit(i);
        if miss & bit != 0 && !matrix_small(words) {
            return false;
        }
        if miss & (bit << 1) != 0
            && words[5..]
                .iter()
                .any(|v| v.wrapping_add(0x4000_0000) >> 31 != 0)
        {
            return false;
        }
    }
    unsafe { rv32rec_gte_known |= miss };
    true
}

fn lo(word: u32) -> i32 {
    word as i16 as i32
}
fn hi(word: u32) -> i32 {
    (word as i32) >> 16
}
fn set_low(word: &mut u32, value: i32) {
    *word = (*word & 0xffff_0000) | (value as u16 as u32);
}

fn vertex(regs: &PsxCp2Regs, index: usize) -> [i32; 3] {
    if index == 3 {
        return [lo(regs.d[9]), lo(regs.d[10]), lo(regs.d[11])];
    }
    let xy = regs.d[index * 2];
    [lo(xy), hi(xy), lo(regs.d[index * 2 + 1])]
}

fn dot(regs: &PsxCp2Regs, matrix: usize, [x, y, z]: [i32; 3]) -> [i32; 3] {
    let w = &regs.c[matrix * 8..];
    [
        lo(w[0]) * x + hi(w[0]) * y + lo(w[1]) * z,
        hi(w[1]) * x + lo(w[2]) * y + hi(w[2]) * z,
        lo(w[3]) * x + hi(w[3]) * y + lo(w[4]) * z,
    ]
}

fn translate(regs: &PsxCp2Regs, vector: usize, mut sums: [i32; 3], shift: bool) -> [i32; 3] {
    for (i, value) in sums.iter_mut().enumerate() {
        let t = if vector == 3 {
            0
        } else {
            regs.c[vector * 8 + 5 + i] as i32
        };
        *value = if shift {
            t + (*value >> 12)
        } else {
            (t << 12).wrapping_add(*value)
        };
    }
    sums
}

fn limit(flags: &mut u32, v: i32, min: i32, max: i32, bit: u32) -> i32 {
    let result = v.clamp(min, max);
    *flags |= u32::from(v != result) << bit;
    result
}

fn finish(flags: u32) -> u32 {
    flags | (u32::from(flags & 0x7f87_e000 != 0) << 31)
}

fn store(regs: &mut PsxCp2Regs, mac: [i32; 3], ir: [i32; 3]) {
    for i in 0..3 {
        regs.d[25 + i] = mac[i] as u32;
        set_low(&mut regs.d[9 + i], ir[i]);
    }
}

fn clamp_ir(flags: &mut u32, mut values: [i32; 3], min: i32) -> [i32; 3] {
    for (i, v) in values.iter_mut().enumerate() {
        *v = limit(flags, *v, min, 0x7fff, 24 - i as u32);
    }
    values
}

fn mac0(flags: &mut u32, offset: i32, value: i32, q: i32) -> i64 {
    if q <= 0xffff
        && let Some(sum) = offset.checked_add(value * q)
    {
        return i64::from(sum);
    }
    let sum = i64::from(offset) + i64::from(value) * i64::from(q);
    if sum != i64::from(sum as i32) {
        *flags |= if sum < 0 { 1 << 15 } else { 1 << 16 };
    }
    sum
}

unsafe fn fallback(regs: *mut PsxCp2Regs, code: u32, nf: bool) {
    let handler = if nf {
        gteGetHandler_nf(code)
    } else {
        gteGetHandler(code)
    };
    if let Some(handler) = handler {
        unsafe { handler(regs, code) };
    }
}

unsafe extern "C" fn project<const TRIPLE: bool, const LM: bool>(ptr: *mut PsxCp2Regs, code: u32) {
    let regs = unsafe { &mut *ptr };
    if !unsafe { in_range(regs, 3) } {
        unsafe { fallback(ptr, code, false) };
        return;
    }
    let min = if LM { 0 } else { -0x8000 };
    let mut flags = 0;
    let count = if TRIPLE { 3 } else { 1 };
    for i in 0..4 - count {
        let depth = lo(regs.d[16 + i + count]);
        set_low(&mut regs.d[16 + i], depth);
    }
    if !TRIPLE {
        regs.d[12] = regs.d[13];
        regs.d[13] = regs.d[14];
    }
    for i in 0..count {
        let mac = translate(regs, 0, dot(regs, 0, vertex(regs, i)), true);
        let x = limit(&mut flags, mac[0], min, 0x7fff, 24);
        let y = limit(&mut flags, mac[1], min, 0x7fff, 23);
        // IR3 overflow always uses the signed range, even with LM set.
        if mac[2] != mac[2] as i16 as i32 {
            flags |= 1 << 22;
        }
        let sz = limit(&mut flags, mac[2], 0, 0xffff, 18);
        set_low(&mut regs.d[20 - count + i], sz);
        let h = regs.c[26] as u16;
        let q = if i32::from(h) < sz * 2 {
            DIVIDE(h, sz as u16).min(0x1ffff) as i32
        } else {
            flags |= 1 << 17;
            0x1ffff
        };
        let ax = mac0(&mut flags, regs.c[24] as i32, x, q);
        let ay = mac0(&mut flags, regs.c[25] as i32, y, q);
        let sx = limit(&mut flags, (ax >> 16) as i32, -1024, 1023, 14);
        let sy = limit(&mut flags, (ay >> 16) as i32, -1024, 1023, 13);
        regs.d[15 - count + i] = sx as u16 as u32 | (sy as u32) << 16;
        if i + 1 == count {
            let depth = mac0(&mut flags, regs.c[28] as i32, lo(regs.c[27]), q);
            store(regs, mac, [x, y, mac[2].clamp(min, 0x7fff)]);
            regs.d[24] = depth as u32;
            set_low(
                &mut regs.d[8],
                limit(&mut flags, (depth >> 12) as i32, 0, 4096, 12),
            );
        }
    }
    regs.c[31] = finish(flags);
}

unsafe extern "C" fn mvmva<const SF: bool, const LM: bool, const NF: bool>(
    ptr: *mut PsxCp2Regs,
    code: u32,
) {
    let regs = unsafe { &mut *ptr };
    let matrix = (code >> 17 & 3) as usize;
    let vector = (code >> 13 & 3) as usize;
    let need = matrix_bit(matrix)
        | if vector == 3 {
            0
        } else {
            matrix_bit(vector) << 1
        };
    if !unsafe { in_range(regs, need) } {
        unsafe { fallback(ptr, code, NF) };
        return;
    }
    let v = vertex(regs, (code >> 15 & 3) as usize);
    let mac = translate(regs, vector, dot(regs, matrix, v), SF);
    let mut flags = 0;
    let ir = clamp_ir(&mut flags, mac, if LM { 0 } else { -0x8000 });
    store(regs, mac, ir);
    if !NF {
        regs.c[31] = finish(flags);
    }
}

unsafe extern "C" fn color<const TRIPLE: bool, const LM: bool>(ptr: *mut PsxCp2Regs, code: u32) {
    let regs = unsafe { &mut *ptr };
    if !unsafe { in_range(regs, matrix_bit(1) | matrix_bit(2) | matrix_bit(1) << 1) } {
        unsafe { fallback(ptr, code, false) };
        return;
    }
    let min = if LM { 0 } else { -0x8000 };
    let mut flags = 0;
    let count = if TRIPLE { 3 } else { 1 };
    if !TRIPLE {
        regs.d[20] = regs.d[21];
        regs.d[21] = regs.d[22];
    }
    let rgb = regs.d[6].to_le_bytes();
    for i in 0..count {
        let light = dot(regs, 1, vertex(regs, i)).map(|v| v >> 12);
        let ir = clamp_ir(&mut flags, light, min);
        let lit = translate(regs, 1, dot(regs, 2, ir), true);
        let mut mac = clamp_ir(&mut flags, lit, min);
        let mut out = rgb;
        for j in 0..3 {
            mac[j] = (i32::from(rgb[j]) * mac[j]) >> 8;
            out[j] = limit(&mut flags, mac[j] >> 4, 0, 255, 21 - j as u32) as u8;
        }
        regs.d[23 - count + i] = u32::from_le_bytes(out);
        if i + 1 == count {
            store(regs, mac, mac);
        }
    }
    regs.c[31] = finish(flags);
}

fn matrix_handler<const NF: bool>(code: u32) -> Option<GteHandler> {
    if code >> 17 & 3 == 3 || code >> 13 & 3 == 2 {
        return None;
    }
    Some(match (code >> 19 & 1, code >> 10 & 1) {
        (0, 0) => mvmva::<false, false, NF>,
        (0, _) => mvmva::<false, true, NF>,
        (_, 0) => mvmva::<true, false, NF>,
        _ => mvmva::<true, true, NF>,
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn rv32rec_gte_handler(code: u32) -> Option<GteHandler> {
    let lm = code & 0x400 != 0;
    let sf = code & 0x80000 != 0;
    match code & 63 {
        0x12 => matrix_handler::<false>(code),
        1 if sf => Some(if lm {
            project::<false, true>
        } else {
            project::<false, false>
        }),
        0x30 if sf => Some(if lm {
            project::<true, true>
        } else {
            project::<true, false>
        }),
        0x1b if sf => Some(if lm {
            color::<false, true>
        } else {
            color::<false, false>
        }),
        0x3f if sf => Some(if lm {
            color::<true, true>
        } else {
            color::<true, false>
        }),
        _ => None,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rv32rec_gte_handler_nf(code: u32) -> Option<GteHandler> {
    if code & 63 == 0x12 {
        matrix_handler::<true>(code)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_cache_and_fallback() {
        let mut regs = PsxCp2Regs {
            d: [0; 32],
            c: [0; 32],
        };
        regs.c[0] = 4096;
        regs.c[2] = 4096;
        regs.c[4] = 4096;
        regs.d[0] = 0x0002_0001;
        regs.d[1] = 3;
        let code = 0x80012;
        let handler = rv32rec_gte_handler(code).unwrap();
        unsafe {
            handler(&mut regs, code);
            assert_eq!(&regs.d[25..28], &[1, 2, 3]);
            assert_eq!(rv32rec_gte_known & 3, 3);
            regs.c[0] = 0x4000;
            rv32rec_gte_ctc2(0);
            handler(&mut regs, code);
            assert_eq!(&regs.d[25..28], &[4, 2, 3]);
            assert_eq!(rv32rec_gte_known & 3, 0);
        }
        assert!(rv32rec_gte_handler(code | 3 << 17).is_none());
        assert!(rv32rec_gte_handler_nf(code | 2 << 13).is_none());
    }
}
