// SPDX-License-Identifier: GPL-3.0-or-later

//! PlayStation Geometry Transformation Engine (GTE / COP2) emulation (`gte.h`).
//!
//! Replaces `core/libpcsxcore/gte.c` and `core/libpcsxcore/gte_nf.c` with a
//! single `const FLAGLESS: bool` generic implementation exporting all matching
//! C ABI symbols.

use crate::gte_divider::DIVIDE;

/// COP2 register file (`psxCP2Regs` in `r3000a.h`): 32 data + 32 control words.
#[repr(C)]
pub struct PsxCp2Regs {
    pub d: [u32; 32],
    pub c: [u32; 32],
}

pub type GteHandler = unsafe extern "C" fn(*mut PsxCp2Regs, u32);

unsafe extern "C" {
    fn kameno_gte_check_stall(op_cycles: u32);
    #[cfg(target_os = "none")]
    fn rv32rec_gte_ctc2(reg: i32);
}

const GTEOP_RTPS: usize = 0x01;
const GTEOP_NCLIP: usize = 0x06;
const GTEOP_OP: usize = 0x0c;
const GTEOP_DPCS: usize = 0x10;
const GTEOP_INTPL: usize = 0x11;
const GTEOP_MVMVA: usize = 0x12;
const GTEOP_NCDS: usize = 0x13;
const GTEOP_CDP: usize = 0x14;
const GTEOP_NCDT: usize = 0x16;
const GTEOP_NCCS: usize = 0x1b;
const GTEOP_CC: usize = 0x1c;
const GTEOP_NCS: usize = 0x1e;
const GTEOP_NCT: usize = 0x20;
const GTEOP_SQR: usize = 0x28;
const GTEOP_DCPL: usize = 0x29;
const GTEOP_DPCT: usize = 0x2a;
const GTEOP_AVSZ3: usize = 0x2d;
const GTEOP_AVSZ4: usize = 0x2e;
const GTEOP_RTPT: usize = 0x30;
const GTEOP_GPF: usize = 0x3d;
const GTEOP_GPL: usize = 0x3e;
const GTEOP_NCCT: usize = 0x3f;

#[unsafe(no_mangle)]
pub static gte_cycletab: [u8; 64] = [
    0, 15, 0, 0, 0, 0, 8, 0, 0, 0, 0, 0, 6, 0, 0, 0,
    8, 8, 8, 19, 13, 0, 44, 0, 0, 0, 0, 17, 11, 0, 14, 0,
    30, 0, 0, 0, 0, 0, 0, 0, 5, 8, 17, 0, 0, 5, 6, 0,
    23, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 5, 39,
];

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gteCheckStall(op: u32) {
    let cycles = u32::from(gte_cycletab[(op & 0x3f) as usize]);
    unsafe { kameno_gte_check_stall(cycles) };
}

// Register field helpers on `PsxCp2Regs`.
impl PsxCp2Regs {
    #[inline(always)] fn d_s16_lo(&self, i: usize) -> i32 { i32::from(self.d[i] as i16) }
    #[inline(always)] fn d_s16_hi(&self, i: usize) -> i32 { i32::from((self.d[i] >> 16) as i16) }
    #[inline(always)] fn d_u16_lo(&self, i: usize) -> u16 { self.d[i] as u16 }
    #[inline(always)] fn set_d_s16_lo(&mut self, i: usize, v: i32) {
        self.d[i] = (self.d[i] & 0xffff_0000) | (v as u16 as u32);
    }
    #[inline(always)] fn set_d_s16_hi(&mut self, i: usize, v: i32) {
        self.d[i] = (self.d[i] & 0x0000_ffff) | ((v as u16 as u32) << 16);
    }
    #[inline(always)] fn set_d_u16_lo(&mut self, i: usize, v: u16) {
        self.d[i] = (self.d[i] & 0xffff_0000) | u32::from(v);
    }

    #[inline(always)] fn c_s16_lo(&self, i: usize) -> i32 { i32::from(self.c[i] as i16) }
    #[inline(always)] fn c_s16_hi(&self, i: usize) -> i32 { i32::from((self.c[i] >> 16) as i16) }
    #[inline(always)] fn c_u16_lo(&self, i: usize) -> u16 { self.c[i] as u16 }
    #[inline(always)] fn c_s32(&self, i: usize) -> i32 { self.c[i] as i32 }

    #[inline(always)] fn vx(&self, n: usize) -> i32 { if n < 3 { self.d_s16_lo(n << 1) } else { self.d_s16_lo(9) } }
    #[inline(always)] fn vy(&self, n: usize) -> i32 { if n < 3 { self.d_s16_hi(n << 1) } else { self.d_s16_lo(10) } }
    #[inline(always)] fn vz(&self, n: usize) -> i32 { if n < 3 { self.d_s16_lo((n << 1) + 1) } else { self.d_s16_lo(11) } }

    #[inline(always)] fn r_byte(&self) -> u8 { self.d[6] as u8 }
    #[inline(always)] fn g_byte(&self) -> u8 { (self.d[6] >> 8) as u8 }
    #[inline(always)] fn b_byte(&self) -> u8 { (self.d[6] >> 16) as u8 }
    #[inline(always)] fn code_byte(&self) -> u8 { (self.d[6] >> 24) as u8 }

    #[inline(always)] fn ir0(&self) -> i32 { self.d_s16_lo(8) }
    #[inline(always)] fn ir1(&self) -> i32 { self.d_s16_lo(9) }
    #[inline(always)] fn ir2(&self) -> i32 { self.d_s16_lo(10) }
    #[inline(always)] fn ir3(&self) -> i32 { self.d_s16_lo(11) }
    #[inline(always)] fn set_ir0(&mut self, v: i32) { self.set_d_s16_lo(8, v); }
    #[inline(always)] fn set_ir1(&mut self, v: i32) { self.set_d_s16_lo(9, v); }
    #[inline(always)] fn set_ir2(&mut self, v: i32) { self.set_d_s16_lo(10, v); }
    #[inline(always)] fn set_ir3(&mut self, v: i32) { self.set_d_s16_lo(11, v); }

    #[inline(always)] fn mac1(&self) -> i32 { self.d[25] as i32 }
    #[inline(always)] fn mac2(&self) -> i32 { self.d[26] as i32 }
    #[inline(always)] fn mac3(&self) -> i32 { self.d[27] as i32 }
    #[inline(always)] fn set_mac0(&mut self, v: i32) { self.d[24] = v as u32; }
    #[inline(always)] fn set_mac1(&mut self, v: i32) { self.d[25] = v as u32; }
    #[inline(always)] fn set_mac2(&mut self, v: i32) { self.d[26] = v as u32; }
    #[inline(always)] fn set_mac3(&mut self, v: i32) { self.d[27] = v as u32; }

    #[inline(always)] fn set_rgb_slot(&mut self, slot: usize, r: u8, g: u8, b: u8, code: u8) {
        self.d[20 + slot] = u32::from(r)
            | (u32::from(g) << 8)
            | (u32::from(b) << 16)
            | (u32::from(code) << 24);
    }

    #[inline(always)] fn set_rgb_slot_keep_code(&mut self, slot: usize, r: u8, g: u8, b: u8) {
        let code = self.d[20 + slot] & 0xff00_0000;
        self.d[20 + slot] = u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16) | code;
    }

    #[inline(always)] fn shift_rgb(&mut self) {
        self.d[20] = self.d[21];
        self.d[21] = self.d[22];
        self.d[22] = (self.d[22] & 0x00ff_ffff) | (u32::from(self.code_byte()) << 24);
    }

    #[inline(always)] fn matrix(&self, base_word: usize) -> [i32; 9] {
        [
            self.c_s16_lo(base_word),
            self.c_s16_hi(base_word),
            self.c_s16_lo(base_word + 1),
            self.c_s16_hi(base_word + 1),
            self.c_s16_lo(base_word + 2),
            self.c_s16_hi(base_word + 2),
            self.c_s16_lo(base_word + 3),
            self.c_s16_hi(base_word + 3),
            self.c_s16_lo(base_word + 4),
        ]
    }

    #[inline(always)] fn ctrl_vec(&self, base_word: usize) -> [i32; 3] {
        [self.c_s32(base_word), self.c_s32(base_word + 1), self.c_s32(base_word + 2)]
    }
}

#[inline(always)]
fn ir2rgb(ir: i32) -> u32 {
    (ir >> 7).clamp(0, 0x1f) as u32
}

#[inline(always)]
fn lzc(val: u32) -> u32 {
    let v = val ^ (((val as i32) >> 31) as u32);
    v.leading_zeros()
}

#[inline(always)]
fn get_final_flag<const FLAGLESS: bool>(flags: u32) -> u32 {
    if FLAGLESS {
        0
    } else if (flags & 0x7f87_e000) != 0 {
        flags | (1u32 << 31)
    } else {
        flags
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn MFC2(regs: *mut PsxCp2Regs, reg: i32) -> u32 {
    let regs = unsafe { &mut *regs };
    let r = (reg & 31) as usize;
    match r {
        1 | 3 | 5 | 8 | 9 | 10 | 11 => regs.d[r] = regs.d_s16_lo(r) as u32,
        7 | 16 | 17 | 18 | 19 => regs.d[r] = u32::from(regs.d_u16_lo(r)),
        15 => regs.d[r] = regs.d[14],
        28 | 29 => {
            regs.d[r] = ir2rgb(regs.ir1()) | (ir2rgb(regs.ir2()) << 5) | (ir2rgb(regs.ir3()) << 10);
        }
        _ => {}
    }
    regs.d[r]
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn MTC2(regs: *mut PsxCp2Regs, value: u32, reg: i32) {
    let regs = unsafe { &mut *regs };
    let r = (reg & 31) as usize;
    match r {
        15 => {
            regs.d[12] = regs.d[13];
            regs.d[13] = regs.d[14];
            regs.d[14] = value;
            regs.d[15] = value;
        }
        28 => {
            regs.d[28] = value;
            regs.d[9] = (value & 0x1f) << 7;
            regs.d[10] = (value & 0x3e0) << 2;
            regs.d[11] = (value & 0x7c00) >> 3;
        }
        30 => {
            regs.d[30] = value;
            regs.d[31] = lzc(value);
        }
        31 => {}
        _ => regs.d[r] = value,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn CTC2(regs: *mut PsxCp2Regs, mut value: u32, reg: i32) {
    let regs = unsafe { &mut *regs };
    let r = (reg & 31) as usize;
    match r {
        4 | 12 | 20 | 26 | 27 | 29 | 30 => value = i32::from(value as i16) as u32,
        31 => value = get_final_flag::<false>(value & 0x7fff_f000),
        _ => {}
    }
    regs.c[r] = value;
    #[cfg(target_os = "none")]
    unsafe {
        rv32rec_gte_ctc2(reg);
    }
}

const MAC123_SHIFT: u32 = 20;

#[inline(always)]
fn mac123_add<const FLAGLESS: bool>(id: u32, flags: &mut u32, inp: i64, addend: i32) -> i64 {
    if FLAGLESS {
        inp.wrapping_add(i64::from(addend))
    } else {
        let (a, o) = inp.overflowing_add(i64::from(addend) << MAC123_SHIFT);
        if o {
            if a < 0 {
                *flags |= 1u32 << (31 - id);
            } else {
                *flags |= 1u32 << (28 - id);
            }
        }
        a
    }
}

#[inline(always)]
fn mac123_add4<const FLAGLESS: bool>(
    id: u32,
    flags: &mut u32,
    a1: i32,
    a2: i32,
    a3: i32,
    a4: i32,
    shift: u32,
) -> i64 {
    if FLAGLESS {
        ((i64::from(a1) << 12) + i64::from(a2) + i64::from(a3) + i64::from(a4)) >> shift
    } else {
        let mut a = i64::from(a1) << (12 + MAC123_SHIFT);
        a = mac123_add::<false>(id, flags, a, a2);
        a = mac123_add::<false>(id, flags, a, a3);
        a = mac123_add::<false>(id, flags, a, a4);
        a >> (shift + MAC123_SHIFT)
    }
}

#[inline(always)]
fn mac123_add_s12<const FLAGLESS: bool>(
    id: u32,
    flags: &mut u32,
    in12: i32,
    addend: i32,
    shift: u32,
) -> i32 {
    if FLAGLESS {
        (((i64::from(in12) << 12) + i64::from(addend)) >> shift) as i32
    } else {
        let a = mac123_add::<false>(id, flags, i64::from(in12) << (12 + MAC123_SHIFT), addend);
        (a >> (shift + MAC123_SHIFT)) as i32
    }
}

#[inline(always)]
fn mac123_sub_s12<const FLAGLESS: bool>(
    id: u32,
    flags: &mut u32,
    in12: i32,
    subtrahend: i32,
    shift: u32,
) -> i32 {
    if FLAGLESS {
        (((i64::from(in12) << 12) - i64::from(subtrahend)) >> shift) as i32
    } else {
        let (a, o) = (i64::from(in12) << (12 + MAC123_SHIFT))
            .overflowing_sub(i64::from(subtrahend) << MAC123_SHIFT);
        if o {
            if subtrahend < 0 {
                *flags |= 1u32 << (31 - id);
            } else {
                *flags |= 1u32 << (28 - id);
            }
        }
        (a >> (shift + MAC123_SHIFT)) as i32
    }
}

#[inline(always)]
fn mac0_flags<const FLAGLESS: bool>(flags: &mut u32, a: i64) -> i64 {
    if !FLAGLESS {
        if a > i64::from(i32::MAX) {
            *flags |= 1u32 << 16;
        } else if a < i64::from(i32::MIN) {
            *flags |= 1u32 << 15;
        }
    }
    a
}

#[inline(always)]
fn lim<const FLAGLESS: bool>(flags: &mut u32, value: i32, max: i32, min: i32, flag: u32) -> i32 {
    let ret = value.clamp(min, max);
    if !FLAGLESS && ret != value {
        *flags |= flag;
    }
    ret
}

#[inline(always)]
fn lim_f<const FLAGLESS: bool>(flags: &mut u32, value: i32, max: i32, min: i32, flag: u32) {
    if !FLAGLESS && (value > max || value < min) {
        *flags |= flag;
    }
}

#[inline(always)] fn lim_b1<const F: bool>(flags: &mut u32, a: i32, lm: bool) -> i32 { lim::<F>(flags, a, 0x7fff, if lm { 0 } else { -0x8000 }, 1u32 << 24) }
#[inline(always)] fn lim_b2<const F: bool>(flags: &mut u32, a: i32, lm: bool) -> i32 { lim::<F>(flags, a, 0x7fff, if lm { 0 } else { -0x8000 }, 1u32 << 23) }
#[inline(always)] fn lim_b3<const F: bool>(flags: &mut u32, a: i32, lm: bool) -> i32 { lim::<F>(flags, a, 0x7fff, if lm { 0 } else { -0x8000 }, 1u32 << 22) }
#[inline(always)] fn lim_bf1<const F: bool>(flags: &mut u32, a: i32, lm: bool) { lim_f::<F>(flags, a, 0x7fff, if lm { 0 } else { -0x8000 }, 1u32 << 24); }
#[inline(always)] fn lim_bf2<const F: bool>(flags: &mut u32, a: i32, lm: bool) { lim_f::<F>(flags, a, 0x7fff, if lm { 0 } else { -0x8000 }, 1u32 << 23); }
#[inline(always)] fn lim_bf3<const F: bool>(flags: &mut u32, a: i32, lm: bool) { lim_f::<F>(flags, a, 0x7fff, if lm { 0 } else { -0x8000 }, 1u32 << 22); }
#[inline(always)] fn lim_c1<const F: bool>(flags: &mut u32, a: i32) -> u8 { lim::<F>(flags, a, 0xff, 0, 1u32 << 21) as u8 }
#[inline(always)] fn lim_c2<const F: bool>(flags: &mut u32, a: i32) -> u8 { lim::<F>(flags, a, 0xff, 0, 1u32 << 20) as u8 }
#[inline(always)] fn lim_c3<const F: bool>(flags: &mut u32, a: i32) -> u8 { lim::<F>(flags, a, 0xff, 0, 1u32 << 19) as u8 }
#[inline(always)] fn lim_d<const F: bool>(flags: &mut u32, a: i32) -> u16 { lim::<F>(flags, a, 0xffff, 0, 1u32 << 18) as u16 }
#[inline(always)] fn lim_g1<const F: bool>(flags: &mut u32, a: i32) -> i32 { lim::<F>(flags, a, 0x3ff, -0x400, 1u32 << 14) }
#[inline(always)] fn lim_g2<const F: bool>(flags: &mut u32, a: i32) -> i32 { lim::<F>(flags, a, 0x3ff, -0x400, 1u32 << 13) }
#[inline(always)] fn lim_h<const F: bool>(flags: &mut u32, a: i32) -> i32 { lim::<F>(flags, a, 0x1000, 0, 1u32 << 12) }

#[inline(always)]
fn divide<const FLAGLESS: bool>(flags: &mut u32, h: u16, sz3: u16) -> i32 {
    if u32::from(h) < u32::from(sz3) * 2 {
        let r = DIVIDE(h, sz3) as i32;
        return r.min(0x1_ffff);
    }
    if !FLAGLESS {
        *flags |= 1u32 << 17;
    }
    0x1_ffff
}

#[inline(always)]
fn gte_mac123f<const FLAGLESS: bool>(
    regs: &mut PsxCp2Regs,
    vx: i32,
    vy: i32,
    vz: i32,
    mx: &[i32; 9],
    cv: &[i32; 3],
    shift: u32,
) -> u32 {
    let mut flags = 0u32;
    regs.set_mac1(mac123_add4::<FLAGLESS>(1, &mut flags, cv[0], mx[0] * vx, mx[1] * vy, mx[2] * vz, shift) as i32);
    regs.set_mac2(mac123_add4::<FLAGLESS>(2, &mut flags, cv[1], mx[3] * vx, mx[4] * vy, mx[5] * vz, shift) as i32);
    regs.set_mac3(mac123_add4::<FLAGLESS>(3, &mut flags, cv[2], mx[6] * vx, mx[7] * vy, mx[8] * vz, shift) as i32);
    flags
}

#[inline(always)]
fn gte_rtps<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool) {
    let (vx, vy, vz) = (regs.vx(0), regs.vy(0), regs.vz(0));
    let mut flags = 0u32;
    let r = regs.matrix(0);
    let tr = regs.ctrl_vec(5);

    let mac1 = mac123_add4::<F>(1, &mut flags, tr[0], r[0] * vx, r[1] * vy, r[2] * vz, shift) as i32;
    let mac2 = mac123_add4::<F>(2, &mut flags, tr[1], r[3] * vx, r[4] * vy, r[5] * vz, shift) as i32;
    let mac3 = mac123_add4::<F>(3, &mut flags, tr[2], r[6] * vx, r[7] * vy, r[8] * vz, shift);
    regs.set_mac1(mac1);
    regs.set_mac2(mac2);
    regs.set_mac3(mac3 as i32);

    let ir1 = lim_b1::<F>(&mut flags, mac1, lm);
    let ir2 = lim_b2::<F>(&mut flags, mac2, lm);
    let ir3 = lim::<F>(&mut flags, mac3 as i32, 0x7fff, if lm { 0 } else { -0x8000 }, 0);
    regs.set_ir1(ir1);
    regs.set_ir2(ir2);
    regs.set_ir3(ir3);

    let sz3_raw = (mac3 >> (12 - shift)) as i32;
    lim_bf3::<F>(&mut flags, sz3_raw, false);
    let sz3 = lim_d::<F>(&mut flags, sz3_raw);
    let quotient = divide::<F>(&mut flags, regs.c_u16_lo(26), sz3);

    regs.set_d_u16_lo(16, regs.d_u16_lo(17));
    regs.set_d_u16_lo(17, regs.d_u16_lo(18));
    regs.set_d_u16_lo(18, regs.d_u16_lo(19));
    regs.set_d_u16_lo(19, sz3);
    regs.d[12] = regs.d[13];
    regs.d[13] = regs.d[14];

    let sx2_raw = (mac0_flags::<F>(&mut flags, i64::from(regs.c_s32(24)) + i64::from(ir1) * i64::from(quotient)) >> 16) as i32;
    let sy2_raw = (mac0_flags::<F>(&mut flags, i64::from(regs.c_s32(25)) + i64::from(ir2) * i64::from(quotient)) >> 16) as i32;
    let sx2 = lim_g1::<F>(&mut flags, sx2_raw);
    let sy2 = lim_g2::<F>(&mut flags, sy2_raw);
    regs.set_d_s16_lo(14, sx2);
    regs.set_d_s16_hi(14, sy2);

    let mac0 = mac0_flags::<F>(&mut flags, i64::from(regs.c_s32(28)) + i64::from(regs.c_s16_lo(27)) * i64::from(quotient));
    regs.set_mac0(mac0 as i32);
    regs.set_ir0(lim_h::<F>(&mut flags, (mac0 >> 12) as i32));
    regs.c[31] = get_final_flag::<F>(flags);
}

#[inline(always)]
fn gte_rtpt<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool) {
    let h = regs.c_u16_lo(26);
    let r = regs.matrix(0);
    let tr = regs.ctrl_vec(5);
    let ofx = i64::from(regs.c_s32(24));
    let ofy = i64::from(regs.c_s32(25));
    let mut flags = 0u32;

    let mut mac1 = 0i32;
    let mut mac2 = 0i32;
    let mut mac3 = 0i64;
    let mut ir1 = 0i32;
    let mut ir2 = 0i32;
    let mut quotient = 0i32;

    regs.set_d_u16_lo(16, regs.d_u16_lo(19));
    for v in 0..3 {
        let (vx, vy, vz) = (regs.vx(v), regs.vy(v), regs.vz(v));
        mac1 = mac123_add4::<F>(1, &mut flags, tr[0], r[0] * vx, r[1] * vy, r[2] * vz, shift) as i32;
        mac2 = mac123_add4::<F>(2, &mut flags, tr[1], r[3] * vx, r[4] * vy, r[5] * vz, shift) as i32;
        mac3 = mac123_add4::<F>(3, &mut flags, tr[2], r[6] * vx, r[7] * vy, r[8] * vz, shift);
        ir1 = lim_b1::<F>(&mut flags, mac1, lm);
        ir2 = lim_b2::<F>(&mut flags, mac2, lm);
        let sz3_raw = (mac3 >> (12 - shift)) as i32;
        lim_bf3::<F>(&mut flags, sz3_raw, false);
        let sz3 = lim_d::<F>(&mut flags, sz3_raw);
        quotient = divide::<F>(&mut flags, h, sz3);
        regs.set_d_u16_lo(17 + v, sz3);
        let sx_raw = (mac0_flags::<F>(&mut flags, ofx + i64::from(ir1) * i64::from(quotient)) >> 16) as i32;
        let sy_raw = (mac0_flags::<F>(&mut flags, ofy + i64::from(ir2) * i64::from(quotient)) >> 16) as i32;
        let sx = lim_g1::<F>(&mut flags, sx_raw);
        let sy = lim_g2::<F>(&mut flags, sy_raw);
        regs.set_d_s16_lo(12 + v, sx);
        regs.set_d_s16_hi(12 + v, sy);
    }

    regs.set_mac1(mac1);
    regs.set_mac2(mac2);
    regs.set_mac3(mac3 as i32);
    regs.set_ir1(ir1);
    regs.set_ir2(ir2);
    regs.set_ir3(lim::<F>(&mut flags, mac3 as i32, 0x7fff, if lm { 0 } else { -0x8000 }, 0));

    let mac0 = mac0_flags::<F>(&mut flags, i64::from(regs.c_s32(28)) + i64::from(regs.c_s16_lo(27)) * i64::from(quotient));
    regs.set_mac0(mac0 as i32);
    regs.set_ir0(lim_h::<F>(&mut flags, (mac0 >> 12) as i32));
    regs.c[31] = get_final_flag::<F>(flags);
}

#[inline(always)]
fn gte_mvmva<const F: bool>(regs: &mut PsxCp2Regs, mx: usize, v: usize, cv: usize, shift: u32, lm: bool) {
    let vec = [regs.vx(v), regs.vy(v), regs.vz(v)];
    let mat = if mx < 3 {
        regs.matrix(mx << 3)
    } else {
        let r = i32::from(regs.r_byte());
        let r13 = regs.c_s16_lo(1);
        let r22 = regs.c_s16_lo(2);
        [-(r << 4), r << 4, regs.ir0(), r13, r13, r13, r22, r22, r22]
    };
    let cvec = if cv < 3 { regs.ctrl_vec((cv << 3) + 5) } else { [0, 0, 0] };

    if cv == 2 {
        let mut flags = 0u32;
        let m1 = mac123_add_s12::<F>(1, &mut flags, cvec[0], mat[0] * vec[0], shift);
        let m2 = mac123_add_s12::<F>(2, &mut flags, cvec[1], mat[3] * vec[0], shift);
        let m3 = mac123_add_s12::<F>(3, &mut flags, cvec[2], mat[6] * vec[0], shift);
        lim_bf1::<F>(&mut flags, m1, false);
        lim_bf2::<F>(&mut flags, m2, false);
        lim_bf3::<F>(&mut flags, m3, false);
        let mac1 = ((i64::from(mat[1] * vec[1]) + i64::from(mat[2] * vec[2])) >> shift) as i32;
        let mac2 = ((i64::from(mat[4] * vec[1]) + i64::from(mat[5] * vec[2])) >> shift) as i32;
        let mac3 = ((i64::from(mat[7] * vec[1]) + i64::from(mat[8] * vec[2])) >> shift) as i32;
        regs.set_mac1(mac1);
        regs.set_mac2(mac2);
        regs.set_mac3(mac3);
        regs.set_ir1(lim_b1::<F>(&mut flags, mac1, lm));
        regs.set_ir2(lim_b2::<F>(&mut flags, mac2, lm));
        regs.set_ir3(lim_b3::<F>(&mut flags, mac3, lm));
        regs.c[31] = get_final_flag::<F>(flags);
    } else {
        let mut flags = gte_mac123f::<F>(regs, vec[0], vec[1], vec[2], &mat, &cvec, shift);
        let (m1, m2, m3) = (regs.mac1(), regs.mac2(), regs.mac3());
        regs.set_ir1(lim_b1::<F>(&mut flags, m1, lm));
        regs.set_ir2(lim_b2::<F>(&mut flags, m2, lm));
        regs.set_ir3(lim_b3::<F>(&mut flags, m3, lm));
        regs.c[31] = get_final_flag::<F>(flags);
    }
}

#[inline(always)]
fn gte_nclip<const F: bool>(regs: &mut PsxCp2Regs) {
    let mut flags = 0u32;
    let sx0 = i64::from(regs.d_s16_lo(12));
    let sy0 = i64::from(regs.d_s16_hi(12));
    let sx1 = i64::from(regs.d_s16_lo(13));
    let sy1 = i64::from(regs.d_s16_hi(13));
    let sx2 = i64::from(regs.d_s16_lo(14));
    let sy2 = i64::from(regs.d_s16_hi(14));
    let r = sx0 * (sy1 - sy2) + sx1 * (sy2 - sy0) + sx2 * (sy0 - sy1);
    regs.set_mac0(mac0_flags::<F>(&mut flags, r) as i32);
    regs.c[31] = get_final_flag::<F>(flags);
}

#[inline(always)]
fn gte_avsz3<const F: bool>(regs: &mut PsxCp2Regs) {
    let mut flags = 0u32;
    let sum = i64::from(regs.d_u16_lo(17)) + i64::from(regs.d_u16_lo(18)) + i64::from(regs.d_u16_lo(19));
    let r = i64::from(regs.c_s16_lo(29)) * sum;
    regs.set_mac0(mac0_flags::<F>(&mut flags, r) as i32);
    regs.set_d_u16_lo(7, lim_d::<F>(&mut flags, (r >> 12) as i32));
    regs.c[31] = get_final_flag::<F>(flags);
}

#[inline(always)]
fn gte_avsz4<const F: bool>(regs: &mut PsxCp2Regs) {
    let mut flags = 0u32;
    let sum = i64::from(regs.d_u16_lo(16)) + i64::from(regs.d_u16_lo(17)) + i64::from(regs.d_u16_lo(18)) + i64::from(regs.d_u16_lo(19));
    let r = i64::from(regs.c_s16_lo(30)) * sum;
    regs.set_mac0(mac0_flags::<F>(&mut flags, r) as i32);
    regs.set_d_u16_lo(7, lim_d::<F>(&mut flags, (r >> 12) as i32));
    regs.c[31] = get_final_flag::<F>(flags);
}

#[inline(always)]
fn gte_sqr<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool) {
    let mut flags = 0u32;
    let m1 = (regs.ir1() * regs.ir1()) >> shift;
    let m2 = (regs.ir2() * regs.ir2()) >> shift;
    let m3 = (regs.ir3() * regs.ir3()) >> shift;
    regs.set_mac1(m1);
    regs.set_mac2(m2);
    regs.set_mac3(m3);
    regs.set_ir1(lim_b1::<F>(&mut flags, m1, lm));
    regs.set_ir2(lim_b2::<F>(&mut flags, m2, lm));
    regs.set_ir3(lim_b3::<F>(&mut flags, m3, lm));
    regs.c[31] = get_final_flag::<F>(flags);
}

#[inline(always)]
fn run_color1<const F: bool>(
    regs: &mut PsxCp2Regs,
    flags: &mut u32,
    shift: u32,
    lm: bool,
    is_ncc: bool,
    is_ncd: bool,
    v: usize,
    o: usize,
    writeback: bool,
) {
    let (vx, vy, vz) = (regs.vx(v), regs.vy(v), regs.vz(v));
    let l = regs.matrix(8);
    let mut mac1 = ((i64::from(l[0] * vx) + i64::from(l[1] * vy) + i64::from(l[2] * vz)) >> shift) as i32;
    let mut mac2 = ((i64::from(l[3] * vx) + i64::from(l[4] * vy) + i64::from(l[5] * vz)) >> shift) as i32;
    let mut mac3 = ((i64::from(l[6] * vx) + i64::from(l[7] * vy) + i64::from(l[8] * vz)) >> shift) as i32;

    let mut ir1 = lim_b1::<F>(flags, mac1, lm);
    let mut ir2 = lim_b2::<F>(flags, mac2, lm);
    let mut ir3 = lim_b3::<F>(flags, mac3, lm);

    let lc = regs.matrix(16);
    let bk = regs.ctrl_vec(13);
    *flags |= gte_mac123f::<F>(regs, ir1, ir2, ir3, &lc, &bk, shift);
    mac1 = regs.mac1();
    mac2 = regs.mac2();
    mac3 = regs.mac3();

    if is_ncc || is_ncd {
        ir1 = lim_b1::<F>(flags, mac1, lm);
        ir2 = lim_b2::<F>(flags, mac2, lm);
        ir3 = lim_b3::<F>(flags, mac3, lm);
        mac1 = (i32::from(regs.r_byte()) * ir1) << 4;
        mac2 = (i32::from(regs.g_byte()) * ir2) << 4;
        mac3 = (i32::from(regs.b_byte()) * ir3) << 4;
        if is_ncd {
            let ir0 = i64::from(regs.ir0());
            let s1 = mac123_sub_s12::<F>(1, flags, regs.c_s32(21), mac1, shift);
            let s2 = mac123_sub_s12::<F>(2, flags, regs.c_s32(22), mac2, shift);
            let s3 = mac123_sub_s12::<F>(3, flags, regs.c_s32(23), mac3, shift);
            ir1 = lim_b1::<F>(flags, s1, false);
            ir2 = lim_b2::<F>(flags, s2, false);
            ir3 = lim_b3::<F>(flags, s3, false);
            mac1 = ((ir0 * i64::from(ir1) + i64::from(mac1)) >> shift) as i32;
            mac2 = ((ir0 * i64::from(ir2) + i64::from(mac2)) >> shift) as i32;
            mac3 = ((ir0 * i64::from(ir3) + i64::from(mac3)) >> shift) as i32;
        } else {
            mac1 >>= shift;
            mac2 >>= shift;
            mac3 >>= shift;
        }
    }

    let r = lim_c1::<F>(flags, mac1 >> 4);
    let g = lim_c2::<F>(flags, mac2 >> 4);
    let b = lim_c3::<F>(flags, mac3 >> 4);
    regs.set_rgb_slot(o, r, g, b, regs.code_byte());

    if writeback {
        regs.set_mac1(mac1);
        regs.set_mac2(mac2);
        regs.set_mac3(mac3);
        regs.set_ir1(lim_b1::<F>(flags, mac1, lm));
        regs.set_ir2(lim_b2::<F>(flags, mac2, lm));
        regs.set_ir3(lim_b3::<F>(flags, mac3, lm));
        regs.c[31] = get_final_flag::<F>(*flags);
    } else {
        lim_bf1::<F>(flags, mac1, lm);
        lim_bf2::<F>(flags, mac2, lm);
        lim_bf3::<F>(flags, mac3, lm);
    }
}

#[inline(always)] fn gte_nccs<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool) { let mut flags = 0; regs.shift_rgb(); run_color1::<F>(regs, &mut flags, shift, lm, true, false, 0, 2, true); }
#[inline(always)] fn gte_ncct<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool) { let mut flags = 0; run_color1::<F>(regs, &mut flags, shift, lm, true, false, 0, 0, false); run_color1::<F>(regs, &mut flags, shift, lm, true, false, 1, 1, false); run_color1::<F>(regs, &mut flags, shift, lm, true, false, 2, 2, true); }
#[inline(always)] fn gte_ncds<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool) { let mut flags = 0; regs.shift_rgb(); run_color1::<F>(regs, &mut flags, shift, lm, false, true, 0, 2, true); }
#[inline(always)] fn gte_ncdt<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool) { let mut flags = 0; run_color1::<F>(regs, &mut flags, shift, lm, false, true, 0, 0, false); run_color1::<F>(regs, &mut flags, shift, lm, false, true, 1, 1, false); run_color1::<F>(regs, &mut flags, shift, lm, false, true, 2, 2, true); }
#[inline(always)] fn gte_ncs<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool) { let mut flags = 0; regs.shift_rgb(); run_color1::<F>(regs, &mut flags, shift, lm, false, false, 0, 2, true); }
#[inline(always)] fn gte_nct<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool) { let mut flags = 0; run_color1::<F>(regs, &mut flags, shift, lm, false, false, 0, 0, false); run_color1::<F>(regs, &mut flags, shift, lm, false, false, 1, 1, false); run_color1::<F>(regs, &mut flags, shift, lm, false, false, 2, 2, true); }

#[inline(always)]
fn gte_op<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool) {
    let mut flags = 0u32;
    let (r11, r22, r33) = (regs.c_s16_lo(0), regs.c_s16_lo(2), regs.c_s16_lo(4));
    let (ir1, ir2, ir3) = (regs.ir1(), regs.ir2(), regs.ir3());
    let m1 = (r22 * ir3 - r33 * ir2) >> shift;
    let m2 = (r33 * ir1 - r11 * ir3) >> shift;
    let m3 = (r11 * ir2 - r22 * ir1) >> shift;
    regs.set_mac1(m1);
    regs.set_mac2(m2);
    regs.set_mac3(m3);
    regs.set_ir1(lim_b1::<F>(&mut flags, m1, lm));
    regs.set_ir2(lim_b2::<F>(&mut flags, m2, lm));
    regs.set_ir3(lim_b3::<F>(&mut flags, m3, lm));
    regs.c[31] = get_final_flag::<F>(flags);
}

#[inline(always)]
fn gte_gpf<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool) {
    let mut flags = 0u32;
    regs.shift_rgb();
    let ir0 = regs.ir0();
    let m1 = (ir0 * regs.ir1()) >> shift;
    let m2 = (ir0 * regs.ir2()) >> shift;
    let m3 = (ir0 * regs.ir3()) >> shift;
    regs.set_mac1(m1);
    regs.set_mac2(m2);
    regs.set_mac3(m3);
    regs.set_ir1(lim_b1::<F>(&mut flags, m1, lm));
    regs.set_ir2(lim_b2::<F>(&mut flags, m2, lm));
    regs.set_ir3(lim_b3::<F>(&mut flags, m3, lm));
    let r = lim_c1::<F>(&mut flags, m1 >> 4);
    let g = lim_c2::<F>(&mut flags, m2 >> 4);
    let b = lim_c3::<F>(&mut flags, m3 >> 4);
    regs.set_rgb_slot_keep_code(2, r, g, b);
    regs.c[31] = get_final_flag::<F>(flags);
}

#[inline(always)]
fn gte_gpl<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool) {
    let mut flags = 0u32;
    regs.shift_rgb();
    let ir0 = regs.ir0();
    let (m1, m2, m3) = if shift != 0 {
        (
            mac123_add_s12::<F>(1, &mut flags, regs.mac1(), ir0 * regs.ir1(), 12),
            mac123_add_s12::<F>(2, &mut flags, regs.mac2(), ir0 * regs.ir2(), 12),
            mac123_add_s12::<F>(3, &mut flags, regs.mac3(), ir0 * regs.ir3(), 12),
        )
    } else {
        (
            regs.mac1().wrapping_add(ir0 * regs.ir1()),
            regs.mac2().wrapping_add(ir0 * regs.ir2()),
            regs.mac3().wrapping_add(ir0 * regs.ir3()),
        )
    };
    regs.set_mac1(m1);
    regs.set_mac2(m2);
    regs.set_mac3(m3);
    regs.set_ir1(lim_b1::<F>(&mut flags, m1, lm));
    regs.set_ir2(lim_b2::<F>(&mut flags, m2, lm));
    regs.set_ir3(lim_b3::<F>(&mut flags, m3, lm));
    let r = lim_c1::<F>(&mut flags, m1 >> 4);
    let g = lim_c2::<F>(&mut flags, m2 >> 4);
    let b = lim_c3::<F>(&mut flags, m3 >> 4);
    regs.set_rgb_slot_keep_code(2, r, g, b);
    regs.c[31] = get_final_flag::<F>(flags);
}

#[inline(always)]
fn run_color2<const F: bool>(
    regs: &mut PsxCp2Regs,
    flags: &mut u32,
    shift: u32,
    lm: bool,
    mut mac1: i32,
    mut mac2: i32,
    mut mac3: i32,
    o: usize,
    writeback: bool,
) {
    let ir0 = i64::from(regs.ir0());
    let s1 = mac123_sub_s12::<F>(1, flags, regs.c_s32(21), mac1, shift);
    let s2 = mac123_sub_s12::<F>(2, flags, regs.c_s32(22), mac2, shift);
    let s3 = mac123_sub_s12::<F>(3, flags, regs.c_s32(23), mac3, shift);
    let ir1 = lim_b1::<F>(flags, s1, false);
    let ir2 = lim_b2::<F>(flags, s2, false);
    let ir3 = lim_b3::<F>(flags, s3, false);
    mac1 = ((ir0 * i64::from(ir1) + i64::from(mac1)) >> shift) as i32;
    mac2 = ((ir0 * i64::from(ir2) + i64::from(mac2)) >> shift) as i32;
    mac3 = ((ir0 * i64::from(ir3) + i64::from(mac3)) >> shift) as i32;
    regs.set_mac1(mac1);
    regs.set_mac2(mac2);
    regs.set_mac3(mac3);
    let ir1 = lim_b1::<F>(flags, mac1, lm);
    let ir2 = lim_b2::<F>(flags, mac2, lm);
    let ir3 = lim_b3::<F>(flags, mac3, lm);
    let r = lim_c1::<F>(flags, mac1 >> 4);
    let g = lim_c2::<F>(flags, mac2 >> 4);
    let b = lim_c3::<F>(flags, mac3 >> 4);
    regs.set_rgb_slot_keep_code(o, r, g, b);
    if writeback {
        regs.set_ir1(ir1);
        regs.set_ir2(ir2);
        regs.set_ir3(ir3);
        regs.c[31] = get_final_flag::<F>(*flags);
    }
}

#[inline(always)]
fn gte_dcpl<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool) {
    let mut flags = 0u32;
    let m1 = (i32::from(regs.r_byte()) * regs.ir1()) << 4;
    let m2 = (i32::from(regs.g_byte()) * regs.ir2()) << 4;
    let m3 = (i32::from(regs.b_byte()) * regs.ir3()) << 4;
    regs.shift_rgb();
    run_color2::<F>(regs, &mut flags, shift, lm, m1, m2, m3, 2, true);
}

#[inline(always)]
fn gte_dpcs<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool) {
    let mut flags = 0u32;
    regs.shift_rgb();
    let (r, g, b) = (i32::from(regs.r_byte()) << 16, i32::from(regs.g_byte()) << 16, i32::from(regs.b_byte()) << 16);
    run_color2::<F>(regs, &mut flags, shift, lm, r, g, b, 2, true);
}

#[inline(always)]
fn gte_dpct<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool) {
    let code0 = regs.code_byte();
    let mut flags = 0u32;
    for v in 0..3 {
        let w = regs.d[20 + v];
        let m1 = i32::from(w as u8) << 16;
        let m2 = i32::from((w >> 8) as u8) << 16;
        let m3 = i32::from((w >> 16) as u8) << 16;
        run_color2::<F>(regs, &mut flags, shift, lm, m1, m2, m3, v, v == 2);
        regs.d[20 + v] = (regs.d[20 + v] & 0x00ff_ffff) | (u32::from(code0) << 24);
    }
}

#[inline(always)]
fn gte_intpl<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool) {
    let mut flags = 0u32;
    regs.shift_rgb();
    let (m1, m2, m3) = (regs.ir1() << 12, regs.ir2() << 12, regs.ir3() << 12);
    run_color2::<F>(regs, &mut flags, shift, lm, m1, m2, m3, 2, true);
}

#[inline(always)]
fn run_color3<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool, is_cdp: bool) {
    let lc = regs.matrix(16);
    let bk = regs.ctrl_vec(13);
    let (ir1, ir2, ir3) = (regs.ir1(), regs.ir2(), regs.ir3());
    let mut flags = gte_mac123f::<F>(regs, ir1, ir2, ir3, &lc, &bk, shift);
    let ir1 = lim_b1::<F>(&mut flags, regs.mac1(), lm);
    let ir2 = lim_b2::<F>(&mut flags, regs.mac2(), lm);
    let ir3 = lim_b3::<F>(&mut flags, regs.mac3(), lm);
    let mut m1 = (i32::from(regs.r_byte()) * ir1) << 4;
    let mut m2 = (i32::from(regs.g_byte()) * ir2) << 4;
    let mut m3 = (i32::from(regs.b_byte()) * ir3) << 4;
    if is_cdp {
        let ir0 = i64::from(regs.ir0());
        let s1 = mac123_sub_s12::<F>(1, &mut flags, regs.c_s32(21), m1, shift);
        let s2 = mac123_sub_s12::<F>(2, &mut flags, regs.c_s32(22), m2, shift);
        let s3 = mac123_sub_s12::<F>(3, &mut flags, regs.c_s32(23), m3, shift);
        let ir1 = lim_b1::<F>(&mut flags, s1, false);
        let ir2 = lim_b2::<F>(&mut flags, s2, false);
        let ir3 = lim_b3::<F>(&mut flags, s3, false);
        m1 = ((ir0 * i64::from(ir1) + i64::from(m1)) >> shift) as i32;
        m2 = ((ir0 * i64::from(ir2) + i64::from(m2)) >> shift) as i32;
        m3 = ((ir0 * i64::from(ir3) + i64::from(m3)) >> shift) as i32;
    } else {
        m1 >>= shift;
        m2 >>= shift;
        m3 >>= shift;
    }
    regs.set_mac1(m1);
    regs.set_mac2(m2);
    regs.set_mac3(m3);
    regs.set_ir1(lim_b1::<F>(&mut flags, m1, lm));
    regs.set_ir2(lim_b2::<F>(&mut flags, m2, lm));
    regs.set_ir3(lim_b3::<F>(&mut flags, m3, lm));
    regs.shift_rgb();
    let r = lim_c1::<F>(&mut flags, m1 >> 4);
    let g = lim_c2::<F>(&mut flags, m2 >> 4);
    let b = lim_c3::<F>(&mut flags, m3 >> 4);
    regs.set_rgb_slot_keep_code(2, r, g, b);
    regs.c[31] = get_final_flag::<F>(flags);
}

#[inline(always)] fn gte_cc<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool) { run_color3::<F>(regs, shift, lm, false); }
#[inline(always)] fn gte_cdp<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, lm: bool) { run_color3::<F>(regs, shift, lm, true); }

// Generic handler wrappers for the dispatch tables.
unsafe extern "C" fn h_op4<const F: bool, const SHIFT: u32, const LM: bool, const OP: usize>(
    regs: *mut PsxCp2Regs,
    _code: u32,
) {
    let regs = unsafe { &mut *regs };
    match OP {
        GTEOP_RTPS => gte_rtps::<F>(regs, SHIFT, LM),
        GTEOP_OP => gte_op::<F>(regs, SHIFT, LM),
        GTEOP_DPCS => gte_dpcs::<F>(regs, SHIFT, LM),
        GTEOP_INTPL => gte_intpl::<F>(regs, SHIFT, LM),
        GTEOP_NCDS => gte_ncds::<F>(regs, SHIFT, LM),
        GTEOP_CDP => gte_cdp::<F>(regs, SHIFT, LM),
        GTEOP_NCDT => gte_ncdt::<F>(regs, SHIFT, LM),
        GTEOP_NCCS => gte_nccs::<F>(regs, SHIFT, LM),
        GTEOP_CC => gte_cc::<F>(regs, SHIFT, LM),
        GTEOP_NCS => gte_ncs::<F>(regs, SHIFT, LM),
        GTEOP_NCT => gte_nct::<F>(regs, SHIFT, LM),
        GTEOP_SQR => gte_sqr::<F>(regs, SHIFT, LM),
        GTEOP_DCPL => gte_dcpl::<F>(regs, SHIFT, LM),
        GTEOP_DPCT => gte_dpct::<F>(regs, SHIFT, LM),
        GTEOP_RTPT => gte_rtpt::<F>(regs, SHIFT, LM),
        GTEOP_GPF => gte_gpf::<F>(regs, SHIFT, LM),
        GTEOP_GPL => gte_gpl::<F>(regs, SHIFT, LM),
        GTEOP_NCCT => gte_ncct::<F>(regs, SHIFT, LM),
        _ => {}
    }
}

unsafe extern "C" fn h_op1<const F: bool, const OP: usize>(regs: *mut PsxCp2Regs, _code: u32) {
    let regs = unsafe { &mut *regs };
    match OP {
        GTEOP_NCLIP => gte_nclip::<F>(regs),
        GTEOP_AVSZ3 => gte_avsz3::<F>(regs),
        GTEOP_AVSZ4 => gte_avsz4::<F>(regs),
        _ => {}
    }
}

unsafe extern "C" fn h_mvmva<const F: bool, const SF: u32, const MX: usize, const V: usize, const CV: usize, const LM: bool>(
    regs: *mut PsxCp2Regs,
    _code: u32,
) {
    gte_mvmva::<F>(unsafe { &mut *regs }, MX, V, CV, SF * 12, LM);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gteMVMVA_generic(regs: *mut PsxCp2Regs, code: u32) {
    gte_mvmva::<false>(
        unsafe { &mut *regs },
        ((code >> 17) & 3) as usize,
        ((code >> 15) & 3) as usize,
        ((code >> 13) & 3) as usize,
        12 * ((code >> 19) & 1),
        ((code >> 10) & 1) != 0,
    );
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gteMVMVA_generic_nf(regs: *mut PsxCp2Regs, code: u32) {
    gte_mvmva::<true>(
        unsafe { &mut *regs },
        ((code >> 17) & 3) as usize,
        ((code >> 15) & 3) as usize,
        ((code >> 13) & 3) as usize,
        12 * ((code >> 19) & 1),
        ((code >> 10) & 1) != 0,
    );
}

// Exported RTPS/RTPT variants (non-static in `gte.c` / `gte.h`).
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteRTPS_sf0lm0(r: *mut PsxCp2Regs, _: u32) { gte_rtps::<false>(unsafe { &mut *r }, 0, false); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteRTPS_sf0lm1(r: *mut PsxCp2Regs, _: u32) { gte_rtps::<false>(unsafe { &mut *r }, 0, true); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteRTPS_sf1lm0(r: *mut PsxCp2Regs, _: u32) { gte_rtps::<false>(unsafe { &mut *r }, 12, false); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteRTPS_sf1lm1(r: *mut PsxCp2Regs, _: u32) { gte_rtps::<false>(unsafe { &mut *r }, 12, true); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteRTPS_sf0lm0_nf(r: *mut PsxCp2Regs, _: u32) { gte_rtps::<true>(unsafe { &mut *r }, 0, false); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteRTPS_sf0lm1_nf(r: *mut PsxCp2Regs, _: u32) { gte_rtps::<true>(unsafe { &mut *r }, 0, true); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteRTPS_sf1lm0_nf(r: *mut PsxCp2Regs, _: u32) { gte_rtps::<true>(unsafe { &mut *r }, 12, false); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteRTPS_sf1lm1_nf(r: *mut PsxCp2Regs, _: u32) { gte_rtps::<true>(unsafe { &mut *r }, 12, true); }

#[unsafe(no_mangle)] pub unsafe extern "C" fn gteRTPT_sf0lm0(r: *mut PsxCp2Regs, _: u32) { gte_rtpt::<false>(unsafe { &mut *r }, 0, false); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteRTPT_sf0lm1(r: *mut PsxCp2Regs, _: u32) { gte_rtpt::<false>(unsafe { &mut *r }, 0, true); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteRTPT_sf1lm0(r: *mut PsxCp2Regs, _: u32) { gte_rtpt::<false>(unsafe { &mut *r }, 12, false); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteRTPT_sf1lm1(r: *mut PsxCp2Regs, _: u32) { gte_rtpt::<false>(unsafe { &mut *r }, 12, true); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteRTPT_sf0lm0_nf(r: *mut PsxCp2Regs, _: u32) { gte_rtpt::<true>(unsafe { &mut *r }, 0, false); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteRTPT_sf0lm1_nf(r: *mut PsxCp2Regs, _: u32) { gte_rtpt::<true>(unsafe { &mut *r }, 0, true); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteRTPT_sf1lm0_nf(r: *mut PsxCp2Regs, _: u32) { gte_rtpt::<true>(unsafe { &mut *r }, 12, false); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteRTPT_sf1lm1_nf(r: *mut PsxCp2Regs, _: u32) { gte_rtpt::<true>(unsafe { &mut *r }, 12, true); }

const fn build_table<const F: bool>() -> [Option<GteHandler>; 0x40 * 4] {
    let mut t: [Option<GteHandler>; 0x40 * 4] = [None; 0x40 * 4];
    macro_rules! op4 {
        ($op:ident) => {
            t[$op * 4] = Some(h_op4::<F, 0, false, $op>);
            t[$op * 4 + 1] = Some(h_op4::<F, 0, true, $op>);
            t[$op * 4 + 2] = Some(h_op4::<F, 12, false, $op>);
            t[$op * 4 + 3] = Some(h_op4::<F, 12, true, $op>);
        };
    }
    macro_rules! op1 {
        ($op:ident) => {
            t[$op * 4] = Some(h_op1::<F, $op>);
            t[$op * 4 + 1] = Some(h_op1::<F, $op>);
            t[$op * 4 + 2] = Some(h_op1::<F, $op>);
            t[$op * 4 + 3] = Some(h_op1::<F, $op>);
        };
    }
    op4!(GTEOP_RTPS);
    op1!(GTEOP_NCLIP);
    op4!(GTEOP_OP);
    op4!(GTEOP_DPCS);
    op4!(GTEOP_INTPL);
    op4!(GTEOP_NCDS);
    op4!(GTEOP_CDP);
    op4!(GTEOP_NCDT);
    op4!(GTEOP_NCCS);
    op4!(GTEOP_CC);
    op4!(GTEOP_NCS);
    op4!(GTEOP_NCT);
    op4!(GTEOP_SQR);
    op4!(GTEOP_DCPL);
    op4!(GTEOP_DPCT);
    op1!(GTEOP_AVSZ3);
    op1!(GTEOP_AVSZ4);
    op4!(GTEOP_RTPT);
    op4!(GTEOP_GPF);
    op4!(GTEOP_GPL);
    op4!(GTEOP_NCCT);
    t
}

const fn build_mvmva_table<const F: bool>() -> [GteHandler; 64] {
    let mut t: [GteHandler; 64] = [h_mvmva::<F, 0, 0, 0, 0, false>; 64];
    macro_rules! m2 {
        ($sf:expr, $mx:expr, $v:expr, $cv:expr) => {
            t[$sf * 32 + $mx * 16 + $v * 4 + $cv * 2] = h_mvmva::<F, $sf, $mx, $v, $cv, false>;
            t[$sf * 32 + $mx * 16 + $v * 4 + $cv * 2 + 1] = h_mvmva::<F, $sf, $mx, $v, $cv, true>;
        };
    }
    macro_rules! m4 { ($sf:expr, $mx:expr, $v:expr) => { m2!($sf, $mx, $v, 0); m2!($sf, $mx, $v, 1); }; }
    macro_rules! m16 { ($sf:expr, $mx:expr) => { m4!($sf, $mx, 0); m4!($sf, $mx, 1); m4!($sf, $mx, 2); m4!($sf, $mx, 3); }; }
    macro_rules! m32 { ($sf:expr) => { m16!($sf, 0); m16!($sf, 1); }; }
    m32!(0);
    m32!(1);
    t
}

static OPS_FLAGGED: [Option<GteHandler>; 0x40 * 4] = build_table::<false>();
static OPS_FLAGLESS: [Option<GteHandler>; 0x40 * 4] = build_table::<true>();
static MVMVA_FLAGGED: [GteHandler; 64] = build_mvmva_table::<false>();
static MVMVA_FLAGLESS: [GteHandler; 64] = build_mvmva_table::<true>();

#[inline(always)]
fn get_handler<const F: bool>(code: u32) -> Option<GteHandler> {
    let op = (code & 0x3f) as usize;
    let sflm = (((code >> 18) & 2) | ((code >> 10) & 1)) as usize;
    let table = if F { &OPS_FLAGLESS } else { &OPS_FLAGGED };
    if let Some(h) = table[(op << 2) | sflm] {
        return Some(h);
    }
    if op == GTEOP_MVMVA {
        if (code & ((1u32 << 18) | (1u32 << 14))) != 0 {
            return Some(if F { gteMVMVA_generic_nf } else { gteMVMVA_generic });
        }
        let l = (((code >> 14) & 0x20)
            | ((code >> 13) & 0x10)
            | ((code >> 13) & 0x0c)
            | ((code >> 12) & 0x02)
            | ((code >> 10) & 0x01)) as usize;
        let mtable = if F { &MVMVA_FLAGLESS } else { &MVMVA_FLAGGED };
        return Some(mtable[l]);
    }
    None
}

#[unsafe(no_mangle)]
pub extern "C" fn gteGetHandler(code: u32) -> Option<GteHandler> {
    get_handler::<false>(code)
}

#[unsafe(no_mangle)]
pub extern "C" fn gteGetHandler_nf(code: u32) -> Option<GteHandler> {
    get_handler::<true>(code)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gteDispatch(regs: *mut PsxCp2Regs, code: u32) {
    if let Some(h) = get_handler::<false>(code) {
        unsafe { h(regs, code) };
    }
}

// Decomposed / parameterized helpers for the recompiler.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gteSQR_part_noshift(regs: *mut PsxCp2Regs) {
    let regs = unsafe { &mut *regs };
    regs.set_mac1(regs.ir1() * regs.ir1());
    regs.set_mac2(regs.ir2() * regs.ir2());
    regs.set_mac3(regs.ir3() * regs.ir3());
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gteSQR_part_shift(regs: *mut PsxCp2Regs) {
    let regs = unsafe { &mut *regs };
    regs.set_mac1((regs.ir1() * regs.ir1()) >> 12);
    regs.set_mac2((regs.ir2() * regs.ir2()) >> 12);
    regs.set_mac3((regs.ir3() * regs.ir3()) >> 12);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gteOP_part_noshift(regs: *mut PsxCp2Regs) {
    let regs = unsafe { &mut *regs };
    let (r11, r22, r33) = (regs.c_s16_lo(0), regs.c_s16_lo(2), regs.c_s16_lo(4));
    let (ir1, ir2, ir3) = (regs.ir1(), regs.ir2(), regs.ir3());
    regs.set_mac1(r22 * ir3 - r33 * ir2);
    regs.set_mac2(r33 * ir1 - r11 * ir3);
    regs.set_mac3(r11 * ir2 - r22 * ir1);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gteOP_part_shift(regs: *mut PsxCp2Regs) {
    let regs = unsafe { &mut *regs };
    let (r11, r22, r33) = (regs.c_s16_lo(0), regs.c_s16_lo(2), regs.c_s16_lo(4));
    let (ir1, ir2, ir3) = (regs.ir1(), regs.ir2(), regs.ir3());
    regs.set_mac1((r22 * ir3 - r33 * ir2) >> 12);
    regs.set_mac2((r33 * ir1 - r11 * ir3) >> 12);
    regs.set_mac3((r11 * ir2 - r22 * ir1) >> 12);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gteGPF_part_noshift(regs: *mut PsxCp2Regs) {
    let regs = unsafe { &mut *regs };
    regs.c[31] = 0;
    let ir0 = regs.ir0();
    regs.set_mac1(ir0 * regs.ir1());
    regs.set_mac2(ir0 * regs.ir2());
    regs.set_mac3(ir0 * regs.ir3());
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gteGPF_part_shift(regs: *mut PsxCp2Regs) {
    let regs = unsafe { &mut *regs };
    regs.c[31] = 0;
    let ir0 = regs.ir0();
    regs.set_mac1((ir0 * regs.ir1()) >> 12);
    regs.set_mac2((ir0 * regs.ir2()) >> 12);
    regs.set_mac3((ir0 * regs.ir3()) >> 12);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gteGPL_part_noshift(regs: *mut PsxCp2Regs) {
    let regs = unsafe { &mut *regs };
    regs.c[31] = 0;
    let ir0 = regs.ir0();
    regs.set_mac1(regs.mac1().wrapping_add(ir0 * regs.ir1()));
    regs.set_mac2(regs.mac2().wrapping_add(ir0 * regs.ir2()));
    regs.set_mac3(regs.mac3().wrapping_add(ir0 * regs.ir3()));
}

#[inline(always)]
fn gpl_part_shift<const F: bool>(regs: &mut PsxCp2Regs) {
    let ir0 = regs.ir0();
    let mut flags = 0u32;
    let m1 = mac123_add_s12::<F>(1, &mut flags, regs.mac1(), ir0 * regs.ir1(), 12);
    let m2 = mac123_add_s12::<F>(2, &mut flags, regs.mac2(), ir0 * regs.ir2(), 12);
    let m3 = mac123_add_s12::<F>(3, &mut flags, regs.mac3(), ir0 * regs.ir3(), 12);
    regs.set_mac1(m1);
    regs.set_mac2(m2);
    regs.set_mac3(m3);
    regs.c[31] = get_final_flag::<F>(flags);
}

#[unsafe(no_mangle)] pub unsafe extern "C" fn gteGPL_part_shift(r: *mut PsxCp2Regs) { gpl_part_shift::<false>(unsafe { &mut *r }); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteGPL_part_shift_nf(r: *mut PsxCp2Regs) { gpl_part_shift::<true>(unsafe { &mut *r }); }

#[inline(always)]
fn run_color2_part<const F: bool>(regs: &mut PsxCp2Regs, shift: u32, m1: i32, m2: i32, m3: i32) {
    let ir0 = i64::from(regs.ir0());
    let mut flags = 0u32;
    let s1 = mac123_sub_s12::<F>(1, &mut flags, regs.c_s32(21), m1, shift);
    let s2 = mac123_sub_s12::<F>(2, &mut flags, regs.c_s32(22), m2, shift);
    let s3 = mac123_sub_s12::<F>(3, &mut flags, regs.c_s32(23), m3, shift);
    let ir1 = lim_b1::<F>(&mut flags, s1, false);
    let ir2 = lim_b2::<F>(&mut flags, s2, false);
    let ir3 = lim_b3::<F>(&mut flags, s3, false);
    regs.set_mac1(((ir0 * i64::from(ir1) + i64::from(m1)) >> shift) as i32);
    regs.set_mac2(((ir0 * i64::from(ir2) + i64::from(m2)) >> shift) as i32);
    regs.set_mac3(((ir0 * i64::from(ir3) + i64::from(m3)) >> shift) as i32);
    regs.c[31] = flags;
}

#[unsafe(no_mangle)] pub unsafe extern "C" fn gteDPCS_part_noshift(r: *mut PsxCp2Regs) { let r = unsafe { &mut *r }; run_color2_part::<false>(r, 0, i32::from(r.r_byte()) << 16, i32::from(r.g_byte()) << 16, i32::from(r.b_byte()) << 16); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteDPCS_part_noshift_nf(r: *mut PsxCp2Regs) { let r = unsafe { &mut *r }; run_color2_part::<true>(r, 0, i32::from(r.r_byte()) << 16, i32::from(r.g_byte()) << 16, i32::from(r.b_byte()) << 16); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteDPCS_part_shift(r: *mut PsxCp2Regs) { let r = unsafe { &mut *r }; run_color2_part::<false>(r, 12, i32::from(r.r_byte()) << 16, i32::from(r.g_byte()) << 16, i32::from(r.b_byte()) << 16); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteDPCS_part_shift_nf(r: *mut PsxCp2Regs) { let r = unsafe { &mut *r }; run_color2_part::<true>(r, 12, i32::from(r.r_byte()) << 16, i32::from(r.g_byte()) << 16, i32::from(r.b_byte()) << 16); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteINTPL_part_noshift(r: *mut PsxCp2Regs) { let r = unsafe { &mut *r }; run_color2_part::<false>(r, 0, r.ir1() << 12, r.ir2() << 12, r.ir3() << 12); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteINTPL_part_noshift_nf(r: *mut PsxCp2Regs) { let r = unsafe { &mut *r }; run_color2_part::<true>(r, 0, r.ir1() << 12, r.ir2() << 12, r.ir3() << 12); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteINTPL_part_shift(r: *mut PsxCp2Regs) { let r = unsafe { &mut *r }; run_color2_part::<false>(r, 12, r.ir1() << 12, r.ir2() << 12, r.ir3() << 12); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteINTPL_part_shift_nf(r: *mut PsxCp2Regs) { let r = unsafe { &mut *r }; run_color2_part::<true>(r, 12, r.ir1() << 12, r.ir2() << 12, r.ir3() << 12); }

#[inline(always)]
fn mac_to_rgb<const F: bool>(regs: &mut PsxCp2Regs) {
    let mut flags = regs.c[31];
    regs.shift_rgb();
    let r = lim_c1::<F>(&mut flags, regs.mac1() >> 4);
    let g = lim_c2::<F>(&mut flags, regs.mac2() >> 4);
    let b = lim_c3::<F>(&mut flags, regs.mac3() >> 4);
    regs.set_rgb_slot_keep_code(2, r, g, b);
    regs.c[31] = get_final_flag::<F>(flags);
}

#[unsafe(no_mangle)] pub unsafe extern "C" fn gteMACtoRGB(r: *mut PsxCp2Regs) { mac_to_rgb::<false>(unsafe { &mut *r }); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn gteMACtoRGB_nf(r: *mut PsxCp2Regs) { mac_to_rgb::<true>(unsafe { &mut *r }); }

#[cfg(test)]
mod tests {
    use super::*;

    fn zero_regs() -> PsxCp2Regs {
        PsxCp2Regs { d: [0; 32], c: [0; 32] }
    }

    #[test]
    fn mtc2_mfc2_ctc2_basics() {
        let mut r = zero_regs();
        unsafe {
            // LZCS / LZCR
            MTC2(&mut r, 0, 30);
            assert_eq!(MFC2(&mut r, 31), 32);
            MTC2(&mut r, 0xffff_ffff, 30);
            assert_eq!(MFC2(&mut r, 31), 32);
            MTC2(&mut r, 0x0000_0001, 30);
            assert_eq!(MFC2(&mut r, 31), 31);
            MTC2(&mut r, 0x8000_0000, 30);
            assert_eq!(MFC2(&mut r, 31), 1);

            // IRGB -> IR1/2/3 -> ORGB round-trip
            MTC2(&mut r, 0x7fff, 28);
            assert_eq!(MFC2(&mut r, 29), 0x7fff);

            // SXYP FIFO push
            MTC2(&mut r, 0x0001_0002, 15);
            MTC2(&mut r, 0x0003_0004, 15);
            MTC2(&mut r, 0x0005_0006, 15);
            assert_eq!(r.d[12], 0x0001_0002);
            assert_eq!(r.d[13], 0x0003_0004);
            assert_eq!(r.d[14], 0x0005_0006);

            // CTC2 sign-extends H (reg 26) and sets summary bit on FLAG (reg 31)
            CTC2(&mut r, 0x8000, 26);
            assert_eq!(r.c[26], 0xffff_8000);
            CTC2(&mut r, 1 << 24, 31);
            assert_eq!(r.c[31], (1 << 31) | (1 << 24));
        }
    }

    #[test]
    fn nclip_and_rtps_identity_projection() {
        let mut r = zero_regs();
        // Set identity rotation matrix (0x1000 = 1.0 in 4.12 fixed point)
        r.c[0] = 0x1000; // R11=0x1000, R12=0
        r.c[2] = 0x1000; // R22=0x1000, R23=0
        r.c[4] = 0x1000; // R33=0x1000
        r.c[26] = 256; // H = 256
        r.c[24] = 160 << 16; // OFX = 160.0
        r.c[25] = 120 << 16; // OFY = 120.0
        // V0 = (100, -50, 256) -> H/SZ3 = 1.0 -> SX2 = 260, SY2 = 70
        r.d[0] = (100u16 as u32) | (((-50i16) as u16 as u32) << 16);
        r.d[1] = 256;
        unsafe { gteRTPS_sf1lm0(&mut r, 0) };
        assert_eq!(r.d_s16_lo(14), 260);
        assert_eq!(r.d_s16_hi(14), 70);
        assert_eq!(r.d_u16_lo(19), 256);

        // NCLIP on triangle (0,0), (10,0), (0,10) -> 0*(0-10) + 10*(10-0) + 0*(0-0) = 100
        r.d[12] = 0;
        r.d[13] = 10;
        r.d[14] = 10 << 16;
        unsafe { gteDispatch(&mut r, GTEOP_NCLIP as u32) };
        assert_eq!(r.d[24] as i32, 100);
    }
}
