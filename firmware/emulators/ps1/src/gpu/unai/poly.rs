// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Midworld Kim

//! ESP32-P4 Unai polygon span and row dispatch (`unai/unai_poly.c`,
//! `unai/unai_fill.c`). Calls into the `.S` PIE vector assembly kernels.

use alloc::boxed::Box;
use core::ffi::c_void;
use core::mem::offset_of;
use core::ptr;

use super::Inner;
use crate::rv32_gte::rv32rec_gte_pie_used;

const UNAI_ROW_BYTES: usize = 2112;
const LIT_ON: u32 = 0x8000_0000;
const LIT_SKIP: u32 = 0x4000_0000;
const BLEND0: i32 = 4;
const MODE_LIT8: i32 = 5;
const LIT8_MIN_PIXELS: i64 = 64;
const LB_MIN_PIXELS: i64 = 0;
const UNAI_FT_LIT: i32 = 0;
const UNAI_FT_RAW: i32 = 1;

const PIE_CFG_VXRM: u32 = 0xf0;
const PIE_CFG_WRITABLE: u32 = 0x1f3;

const ROW_R: usize = 0;
const ROW_G: usize = 4;
const ROW_B: usize = 10;
const ROW_HIGH: usize = 16;
const ROW_MASK: usize = 17;
const ROWS: usize = 18;

#[inline(always)]
fn texel_row(b: u32) -> usize {
    (b.wrapping_add(b >> 5)) as usize
}

#[unsafe(no_mangle)]
pub static unai_fill: Option<unsafe extern "C" fn(*mut u16, i32, i32, i32, i32, u16, i32) -> bool> =
    None;

#[unsafe(no_mangle)]
pub static mut unai_poly_checked: i32 = 0;

#[unsafe(link_section = ".bss.psram")]
#[unsafe(no_mangle)]
pub static mut unai_poly_fill_pie: i32 = 0;

/// Half horizontal texture resolution threshold in 1/1024 texels per pixel
/// (`0xffff_ffff` = everywhere, `0` = off). Read by `unai_poly_rows.S` and
/// `unai_poly_esp_pie.S` when compiled with `PCSX_GPU_APPROX`.
#[unsafe(no_mangle)]
pub static mut pcsx_gpu_approx: u32 = 0xffff_ffff;

#[repr(C, align(16))]
pub struct LitTable {
    e: [i32; 8 * 16],
    filled: [u8; 32],
    nfilled: i32,
    rows: [[[*mut i32; 4]; 4]; 4],
    dither: *const [i16; 4],
    _pad_clut: [u32; 2],
    clut: [u16; 16],
    bgr: u32,
    valid: i32,
    cba: *const u16,
}

impl LitTable {
    const fn zeroed() -> Self {
        Self {
            e: [0; 8 * 16],
            filled: [0; 32],
            nfilled: 0,
            rows: [[[ptr::null_mut(); 4]; 4]; 4],
            dither: ptr::null(),
            _pad_clut: [0; 2],
            clut: [0; 16],
            bgr: 0,
            valid: 0,
            cba: ptr::null(),
        }
    }
}

#[repr(C)]
struct UnaiRowsRv {
    base: *mut u16,
    n: i32,
    x3: i32,
    x4: i32,
    u3: i32,
    v3: i32,
    dx3: i32,
    dx4: i32,
    du3: i32,
    dv3: i32,
    xmin: i32,
    xmax: i32,
    du: i32,
    dv: i32,
    tba: *const u8,
    umask: u32,
    vmask: u32,
    rows: *const *mut i32,
    y: i32,
    step: i32,
    step_bytes: i32,
    lit: *mut c_void,
}

#[repr(C)]
struct UnaiRowsRvIl {
    r: UnaiRowsRv,
    drew: i32,
}

#[repr(C)]
pub struct UnaiPolyRows {
    base: *mut u16,
    ya: i32,
    rows: i32,
    x3: i32,
    dx3: i32,
    x4: i32,
    dx4: i32,
    u3: i32,
    du3: i32,
    v3: i32,
    dv3: i32,
    xmin: i32,
    xmax: i32,
    skip: u32,
}

#[repr(C)]
pub struct UnaiPolyRowsIl {
    r: UnaiPolyRows,
    phase: u32,
}

#[repr(C)]
pub struct UnaiPolyFtCmd {
    w: *const u32,
    quad: i32,
    vram: *mut u16,
    crow: i32,
    xmin: i32,
    ymin: i32,
    xmax: i32,
    ymax: i32,
    off_x: i32,
    off_y: i32,
    skip: u32,
    tba: *const u8,
    umask: u32,
    vmask: u32,
    rows: *const *mut i32,
    lit: *mut c_void,
    inn: *mut Inner,
    stride: u32,
    dither: *const [i16; 4],
    kind: i32,
    phase: u32,
    drew: i32,
}

#[repr(C)]
pub struct UnaiPolyGtCmd {
    w: *const u32,
    quad: i32,
    vram: *mut u16,
    xmin: i32,
    ymin: i32,
    xmax: i32,
    ymax: i32,
    off_x: i32,
    off_y: i32,
    skip: u32,
    inn: *mut Inner,
    dw: [u32; 4],
    pie: *mut c_void,
    umask: u32,
    vmask: u32,
    tex_end: u32,
    phase: u32,
    drew: i32,
    pie_k: *const c_void,
}

#[repr(C, align(16))]
struct UnaiLit8K {
    s: [i16; 32],
    right: [i16; 8],
    pos: [[i16; 8]; 3],
    dv: [i16; 8],
    light: [i16; 4],
    pdv: [[i16; 2]; 4],
}

#[repr(C, align(16))]
struct Lit8State {
    d: [[u16; 96]; 8],
    bgr: u32,
    valid: u32,
}

#[repr(C, align(16))]
struct GdPie {
    row: [[i16; 8]; ROWS],
    konst: [[i16; 8]; 3],
    light: [[u16; 8]; 3],
    tba: *const u8,
    cba: *const u16,
    u: u32,
    v: u32,
    u_inc: i32,
    v_inc: i32,
    umask: u32,
    vmask: u32,
    a2_row: [[i16; 8]; ROWS],
    a2_spare: [[i16; 8]; 3],
    a2_light: [[u16; 8]; 3],
}

#[repr(C, align(16))]
struct GouraudPie {
    r: [i16; 8],
    g: [i16; 8],
    b: [i16; 8],
    d: [i16; 8],
    k: [i16; 8],
    row: [[i16; 8]; 6],
    step: [[i16; 8]; 3],
}

// Compile-time ABI offset checks matching the `.S` assembly kernels.
const _: () = {
    assert!(offset_of!(UnaiRowsRv, lit) == 84);
    assert!(offset_of!(UnaiRowsRvIl, drew) == 88);
    assert!(offset_of!(LitTable, filled) == 512);
    assert!(offset_of!(LitTable, nfilled) == 544);
    assert!(offset_of!(LitTable, clut) == 816);
    assert!(offset_of!(LitTable, bgr) == 848);
    assert!(offset_of!(UnaiPolyFtCmd, skip) == 40);
    assert!(offset_of!(UnaiPolyFtCmd, inn) == 64);
    assert!(offset_of!(UnaiPolyFtCmd, stride) == 68);
    assert!(offset_of!(UnaiPolyFtCmd, kind) == 76);
    assert!(offset_of!(UnaiPolyFtCmd, phase) == 80);
    assert!(offset_of!(UnaiPolyFtCmd, drew) == 84);
    assert!(offset_of!(Inner, clut) == 4);
    assert!(offset_of!(Inner, color) == 36);
    assert!(offset_of!(UnaiPolyGtCmd, inn) == 40);
    assert!(offset_of!(UnaiPolyGtCmd, dw) == 44);
    assert!(offset_of!(UnaiPolyGtCmd, pie) == 60);
    assert!(offset_of!(UnaiPolyGtCmd, tex_end) == 72);
    assert!(offset_of!(UnaiPolyGtCmd, phase) == 76);
    assert!(offset_of!(UnaiPolyGtCmd, drew) == 80);
    assert!(offset_of!(UnaiPolyGtCmd, pie_k) == 84);
    assert!(offset_of!(UnaiLit8K, right) == 64);
    assert!(offset_of!(UnaiLit8K, pos) == 80);
    assert!(offset_of!(UnaiLit8K, dv) == 128);
    assert!(offset_of!(UnaiLit8K, light) == 144);
    assert!(offset_of!(GdPie, konst) == 18 * 16);
    assert!(offset_of!(GdPie, light) == 21 * 16);
    assert!(offset_of!(GdPie, tba) == 24 * 16);
    assert!(offset_of!(GdPie, vmask) == 24 * 16 + 28);
    assert!(offset_of!(GdPie, a2_row) == 26 * 16);
};

unsafe extern "C" {
    fn unai_poly_lit_clear(e: *mut i32);
    fn unai_poly_4bpp_ld_rows_rv(st: *const UnaiRowsRv);
    fn unai_poly_4bpp_ld_rows_rv_il(st: *mut UnaiRowsRvIl);
    fn unai_poly_8bpp_rows_rv(st: *const Rows8Asm) -> i32;
    fn unai_poly_lit8_fill_pie(t: *mut [u16; 96], k: *const UnaiLit8K, need: u32);
    fn unai_poly_ft_rv(c: *const UnaiPolyFtCmd) -> i32;
    fn unai_poly_ft_rv_il(c: *mut UnaiPolyFtCmd) -> i32;
    fn unai_poly_gt_rv(c: *const UnaiPolyGtCmd);
    fn unai_poly_gt_rv_il(c: *mut UnaiPolyGtCmd);
    fn unai_poly_4bpp_gd_esp_pie(dst: *mut u16, groups: u32, st: *mut GdPie) -> u32;
    fn unai_poly_4bpp_gd_esp_pie_a2(dst: *mut u16, groups: u32, st: *mut GdPie) -> u32;
    fn unai_poly_4bpp_gd_esp_pie_k(dst: *mut u16, groups: u32, st: *mut GdPie, k: u32) -> u32;
    fn unai_poly_4bpp_gd_esp_pie_k_a2(dst: *mut u16, groups: u32, st: *mut GdPie, k: u32) -> u32;
    fn unai_poly_4bpp_gd_esp_pie_b0(dst: *mut u16, groups: u32, st: *mut GdPie) -> u32;
    fn unai_poly_fill_esp_pie(dst: *mut u16, count: u32, color: u32);
    fn unai_poly_gouraud_d_esp_pie(
        dst: *mut u16,
        groups: u32,
        st: *const GouraudPie,
        rest: u32,
    );
    fn unai_poly_gouraud_b1_esp_pie(dst: *mut u16, groups: u32, st: *const GouraudPie);
    fn unai_poly_fill_half_call(t: *mut LitTable, start: i32) -> i32;
    fn unai_poly_lit_fill_packed_pie(dst: *mut i32, cba: *const u16, bgr: u32) -> i32;
    fn pie_cfg_read() -> u32;
    fn pie_cfg_write(v: u32);
}

#[repr(C, align(16))]
struct PackedLit {
    e: [i32; 16],
    bgr: u32,
    valid: i32,
    cba: *const u16,
    _pad: u32,
}

impl PackedLit {
    const fn zeroed() -> Self {
        Self {
            e: [0; 16],
            bgr: 0,
            valid: 0,
            cba: ptr::null(),
            _pad: 0,
        }
    }
}

const _: () = {
    assert!(offset_of!(PackedLit, bgr) == 64);
    assert!(offset_of!(PackedLit, valid) == 68);
    assert!(offset_of!(PackedLit, cba) == 72);
    assert!(core::mem::size_of::<PackedLit>() == 80);
};

const LIT4_SLOTS: usize = 64;
const LIT4_RAW_SLOTS: usize = 8;

#[unsafe(link_section = ".bss.psram")]
static mut LIT: LitTable = LitTable::zeroed();
#[unsafe(link_section = ".bss.psram")]
static mut LIT4_CACHE: [PackedLit; LIT4_SLOTS] = [const { PackedLit::zeroed() }; LIT4_SLOTS];
#[unsafe(link_section = ".bss.psram")]
static mut LIT4_RAW_CACHE: [PackedLit; LIT4_RAW_SLOTS] =
    [const { PackedLit::zeroed() }; LIT4_RAW_SLOTS];
#[unsafe(link_section = ".bss.psram")]
static mut LIT_B: LitTable = LitTable::zeroed();
#[unsafe(link_section = ".bss.psram")]
#[unsafe(no_mangle)]
pub static mut unai_poly_lit_blend0: LitTable = LitTable::zeroed();

#[unsafe(link_section = ".bss.psram")]
static mut LIT8: Lit8State = Lit8State {
    d: [[0; 96]; 8],
    bgr: 0,
    valid: 0,
};
static mut LIT8_INIT: bool = false;
static mut LIT8_PIE: bool = false;
static mut GB_PIE: bool = false;
static mut PACKED_PIE: bool = false;

static mut LIT8_K: UnaiLit8K = UnaiLit8K {
    s: [
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    ],
    right: [-7; 8],
    pos: [[0; 8], [5; 8], [10; 8]],
    dv: [-64, -48, -32, -16, 0, 16, 32, 48],
    light: [0; 4],
    pdv: [[0; 2]; 4],
};

#[unsafe(link_section = ".bss.psram")]
static mut GD_ST: GdPie = GdPie {
    row: [[0; 8]; ROWS],
    konst: [[0; 8]; 3],
    light: [[0; 8]; 3],
    tba: ptr::null(),
    cba: ptr::null(),
    u: 0,
    v: 0,
    u_inc: 0,
    v_inc: 0,
    umask: 0,
    vmask: 0,
    a2_row: [[0; 8]; ROWS],
    a2_spare: [[0; 8]; 3],
    a2_light: [[0; 8]; 3],
};

#[unsafe(link_section = ".bss.psram")]
static mut GP_ST: GouraudPie = GouraudPie {
    r: [0; 8],
    g: [0; 8],
    b: [0; 8],
    d: [0; 8],
    k: [0; 8],
    row: [[0; 8]; 6],
    step: [[0; 8]; 3],
};

#[unsafe(link_section = ".bss.psram")]
static mut PIE_OK: bool = false;
#[unsafe(link_section = ".bss.psram")]
static mut PIE_CHECKED: bool = false;

#[inline(always)]
fn clamp31(x: u32) -> u32 {
    x.min(31)
}

#[inline(always)]
fn clamp5(x: i32) -> u32 {
    x.clamp(0, 31) as u32
}

#[inline(always)]
fn max0(x: i32) -> u32 {
    if x < 0 { 0 } else { x as u32 }
}

#[inline(always)]
fn lit_color(s: u32, r: i32, g: i32, b: i32, dv: i32) -> i32 {
    (LIT_ON
        | clamp5((r + dv) >> 7)
        | (clamp5((g + dv * 32) >> 12) << 5)
        | (clamp5((b + dv * 1024) >> 17) << 10)
        | (s & 0x8000)) as i32
}

#[inline(never)]
unsafe fn lit_fill(t: &mut LitTable, row: *const i32, c: usize) -> i32 {
    let s = u32::from(t.clut[c]);
    let start = (unsafe { row.offset_from(t.e.as_ptr()) } as usize) & 32;
    let nf = t.nfilled as usize;
    t.filled[nf] = (start + c) as u8;
    t.nfilled += 1;

    let base = start + c;
    if s == 0 {
        let skip = LIT_SKIP as i32;
        t.e[base] = skip;
        t.e[base + 16] = skip;
        t.e[base + 64] = skip;
        t.e[base + 80] = skip;
    } else {
        let r = ((s & 0x001f) * (t.bgr & 0xff)) as i32;
        let g = ((s & 0x03e0) * ((t.bgr >> 8) & 0xff)) as i32;
        let b = ((s & 0x7c00) * ((t.bgr >> 16) & 0xff)) as i32;
        let dv = start as i32 - 64;
        t.e[base] = lit_color(s, r, g, b, dv);
        t.e[base + 16] = lit_color(s, r, g, b, dv + 16);
        t.e[base + 64] = lit_color(s, r, g, b, dv + 64);
        t.e[base + 80] = lit_color(s, r, g, b, dv + 80);
    }
    unsafe { *row.add(c) }
}

const _: () = assert!(offset_of!(LitTable, valid) == 852);
const _: () = assert!(offset_of!(LitTable, cba) == 856);

unsafe fn lit_use_packed(t: &mut PackedLit, cba: *const u16, bgr: u32) {
    let bgr = bgr & 0xf0f0f0;
    if t.valid >= 2 && t.cba == cba && t.bgr == bgr {
        return;
    }
    let dst = &mut t.e;
    let mut has_trans = false;
    if bgr == 0x808080 {
        for i in 0..16 {
            let s = u32::from(unsafe { *cba.add(i) });
            if s == 0 {
                dst[i] = LIT_SKIP as i32;
                has_trans = true;
            } else {
                dst[i] = (s | (s << 16)) as i32;
            }
        }
    } else if unsafe { PACKED_PIE } && (cba as usize & 15) == 0 {
        has_trans = unsafe { unai_poly_lit_fill_packed_pie(dst.as_mut_ptr(), cba, bgr) } != 0;
        unsafe { rv32rec_gte_pie_used() };
    } else {
        let lr = bgr & 0xff;
        let lg = (bgr >> 8) & 0xff;
        let lb = (bgr >> 16) & 0xff;
        for i in 0..16 {
            let s = u32::from(unsafe { *cba.add(i) });
            if s == 0 {
                dst[i] = LIT_SKIP as i32;
                has_trans = true;
            } else {
                let r = (((s & 0x001f) * lr) >> 7).min(31);
                let g = ((((s >> 5) & 0x001f) * lg) >> 7).min(31);
                let b = ((((s >> 10) & 0x001f) * lb) >> 7).min(31);
                let c = r | (g << 5) | (b << 10) | (s & 0x8000);
                dst[i] = (c | (c << 16)) as i32;
            }
        }
    }
    t.bgr = bgr;
    t.cba = cba;
    t.valid = if has_trans { 2 } else { 3 };
}

unsafe fn lit_use_table(t: &mut LitTable, cba: *const u16, bgr: u32) {
    let bgr = bgr & 0xf8f8f8;
    if t.valid == 1 && t.cba == cba && t.bgr == bgr {
        return;
    }
    let c = cba.cast::<u32>();
    let k = t.clut.as_ptr().cast::<u32>();
    let mut d = t.bgr ^ bgr;
    for i in 0..8 {
        d |= unsafe { *c.add(i) ^ *k.add(i) };
    }
    if t.valid == 1 && d == 0 {
        t.cba = cba;
        return;
    }
    unsafe { ptr::copy_nonoverlapping(cba, t.clut.as_mut_ptr(), 16) };
    for i in 0..(t.nfilled as usize) {
        let f = t.filled[i];
        let off = (f & 63) as usize;
        if (f & 64) != 0 {
            unsafe {
                unai_poly_lit_clear(t.e.as_mut_ptr().add(off));
                rv32rec_gte_pie_used();
            }
        } else {
            t.e[off] = 0;
            t.e[off + 16] = 0;
            t.e[off + 64] = 0;
            t.e[off + 80] = 0;
        }
    }
    t.nfilled = 0;
    t.bgr = bgr;
    t.cba = cba;
    t.valid = 1;
}

unsafe fn lit_rows(t: &mut LitTable, dither: *const [i16; 4]) {
    for y in 0..4 {
        let drow = unsafe { *dither.add(y) };
        for x in 0..4 {
            for i in 0..4 {
                let idx = (((drow[(x + i) & 3] >> 4) + 4) as usize) * 16;
                t.rows[y][x][i] = unsafe { t.e.as_mut_ptr().add(idx) };
            }
        }
    }
    t.dither = dither;
}

unsafe fn lit_use(t: &mut LitTable, cba: *const u16, bgr: u32, dither: *const [i16; 4]) {
    unsafe { lit_use_table(t, cba, bgr) };
    if t.dither != dither {
        unsafe { lit_rows(t, dither) };
    }
}

#[inline(always)]
fn blend(mode: i32, src: u32, mut dst: u32) -> u32 {
    if mode == BLEND0 {
        return (((dst & 0x7bde) + (src & 0x7bde)) >> 1) | 0x8000;
    }
    dst &= 0x7fff;
    if mode == 2 {
        let diff = dst.wrapping_sub(src & 0x7fff).wrapping_add(0x8420);
        let borrows = diff.wrapping_sub((dst ^ (src & 0x7fff)) & 0x8420) & 0x8420;
        return (diff.wrapping_sub(borrows) & borrows.wrapping_sub(borrows >> 5)) | 0x8000;
    }
    let s = if mode == 3 {
        (src >> 2) & 0x1ce7
    } else {
        src & 0x7fff
    };
    let sum = s + dst;
    let carries = sum.wrapping_sub((s ^ dst) & 0x0421) & 0x8420;
    sum.wrapping_sub(carries) | carries.wrapping_sub(carries >> 5) | 0x8000
}

#[inline(always)]
unsafe fn span_uv(
    mode: i32,
    mut dst: *mut u16,
    mut count: u32,
    tba: *const u8,
    mut u: u32,
    mut v: u32,
    u_inc: i32,
    v_inc: i32,
    umask: u32,
    vmask: u32,
    y: i32,
) {
    let lt = unsafe {
        if mode != 0 {
            &mut *(&raw mut LIT_B)
        } else {
            &mut *(&raw mut LIT)
        }
    };
    let rows = lt.rows[(y & 3) as usize][((dst as usize) >> 1) & 3];
    let (r0, r1, r2, r3) = (rows[0], rows[1], rows[2], rows[3]);

    if mode == 0 && v_inc == 0 {
        let trow = unsafe { tba.add(texel_row(v & vmask)) };
        let mut step_row = |row: *const i32| unsafe {
            let t = ((usize::from(*trow.add(((u >> 11) & umask) as usize))) >> ((u >> 8) & 4)) & 15;
            let mut e = *row.add(t);
            if e >= 0 {
                e = if e != 0 { e } else { lit_fill(lt, row, t) };
            }
            if e < 0 {
                *dst = e as u16;
            }
            dst = dst.add(1);
            u = u.wrapping_add(u_inc as u32);
        };
        while count >= 4 {
            step_row(r0);
            step_row(r1);
            step_row(r2);
            step_row(r3);
            count -= 4;
        }
        if count > 0 {
            step_row(r0);
            if count > 1 {
                step_row(r1);
                if count > 2 {
                    step_row(r2);
                }
            }
        }
        return;
    }

    if mode != 0 {
        unsafe fn span4_blend<const BM: i32>(
            mut dst: *mut u16,
            mut count: u32,
            tba: *const u8,
            mut u: u32,
            mut v: u32,
            u_inc: i32,
            v_inc: i32,
            umask: u32,
            vmask: u32,
            row: *const i32,
            lt: &mut LitTable,
        ) {
            let u_inc2 = (u_inc << 1) as u32;
            let v_inc2 = (v_inc << 1) as u32;
            while count >= 2 {
                unsafe {
                    let idx = (((u >> 11) & umask) as usize) + texel_row(v & vmask);
                    let t = (usize::from(*tba.add(idx)) >> ((u >> 8) & 4)) & 15;
                    let mut e = *row.add(t);
                    if e >= 0 && e == 0 {
                        e = lit_fill(lt, row, t);
                    }
                    if e < 0 {
                        let out = e as u32;
                        if (out & 0x8000) != 0 {
                            *dst = blend(BM, out, u32::from(*dst)) as u16;
                            *dst.add(1) = blend(BM, out, u32::from(*dst.add(1))) as u16;
                        } else {
                            *dst = out as u16;
                            *dst.add(1) = out as u16;
                        }
                    }
                    dst = dst.add(2);
                    u = u.wrapping_add(u_inc2);
                    v = v.wrapping_add(v_inc2);
                }
                count -= 2;
            }
            if count != 0 {
                unsafe {
                    let idx = (((u >> 11) & umask) as usize) + texel_row(v & vmask);
                    let t = (usize::from(*tba.add(idx)) >> ((u >> 8) & 4)) & 15;
                    let mut e = *row.add(t);
                    if e >= 0 && e == 0 {
                        e = lit_fill(lt, row, t);
                    }
                    if e < 0 {
                        let mut out = e as u32;
                        if (out & 0x8000) != 0 {
                            out = blend(BM, out, u32::from(*dst));
                        }
                        *dst = out as u16;
                    }
                }
            }
        }
        unsafe {
            match mode {
                BLEND0 => span4_blend::<BLEND0>(dst, count, tba, u, v, u_inc, v_inc, umask, vmask, r0, lt),
                1 => span4_blend::<1>(dst, count, tba, u, v, u_inc, v_inc, umask, vmask, r0, lt),
                2 => span4_blend::<2>(dst, count, tba, u, v, u_inc, v_inc, umask, vmask, r0, lt),
                _ => span4_blend::<3>(dst, count, tba, u, v, u_inc, v_inc, umask, vmask, r0, lt),
            }
        }
        return;
    }

    let mut step_pix = |row: *const i32| unsafe {
        let idx = (((u >> 11) & umask) as usize) + texel_row(v & vmask);
        let t = (usize::from(*tba.add(idx)) >> ((u >> 8) & 4)) & 15;
        let mut e = *row.add(t);
        if e >= 0 {
            e = if e != 0 { e } else { lit_fill(lt, row, t) };
        }
        if e < 0 {
            *dst = e as u16;
        }
        dst = dst.add(1);
        u = u.wrapping_add(u_inc as u32);
        v = v.wrapping_add(v_inc as u32);
    };
    while count >= 4 {
        step_pix(r0);
        step_pix(r1);
        step_pix(r2);
        step_pix(r3);
        count -= 4;
    }
    if count > 0 {
        step_pix(r0);
        if count > 1 {
            step_pix(r1);
            if count > 2 {
                step_pix(r2);
            }
        }
    }
}

#[inline(always)]
unsafe fn span(mode: i32, dst: *mut u16, count: u32, inn: &Inner, y: i32) {
    unsafe {
        span_uv(
            mode,
            dst,
            count,
            inn.texture.cast(),
            inn.uv[0],
            inn.uv[1] << 1,
            inn.increments[0],
            inn.increments[1].wrapping_mul(2),
            (inn.mask & 0xff) >> 1,
            inn.mask >> 13,
            y,
        );
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_4bpp_ld(
    dst: *mut u16,
    count: u32,
    inn: *const Inner,
    dither: *const [i16; 4],
    y: i32,
    mode: i32,
) -> i32 {
    let inn = unsafe { &*inn };
    let cba = inn.clut;
    if !(-1..=3).contains(&mode) || (dst < unsafe { cba.add(16) } && cba < unsafe { dst.add(count as usize) }) {
        unsafe { unai_poly_checked = 0 };
        return 0;
    }
    let want = if mode < 0 { 1 } else { 2 };
    if unsafe { unai_poly_checked } != want {
        if (inn.mask & 1) == 0 {
            return 0;
        }
        let table = unsafe {
            if mode < 0 {
                &mut *(&raw mut LIT)
            } else {
                &mut *(&raw mut LIT_B)
            }
        };
        unsafe { lit_use(table, cba, inn.color, dither) };
        unsafe { unai_poly_checked = want };
    }
    if mode < 0 {
        unsafe { span(0, dst, count, inn, y) };
    } else {
        unsafe { span(if mode != 0 { mode } else { BLEND0 }, dst, count, inn, y) };
    }
    1
}

// 8 bpp flat-lit tables
fn lit8_fill_c(t: &mut [[u16; 96]; 8], bgr: u32, mut need: u32) {
    let l = [
        (bgr & 0xff) as i32,
        ((bgr >> 8) & 0xff) as i32,
        ((bgr >> 16) & 0xff) as i32,
    ];
    let mut d = 0usize;
    while need != 0 {
        if (need & 1) != 0 {
            for c in 0..3 {
                let mut acc = (d as i32 - 4) * 16;
                for s in 0..32 {
                    t[d][c * 32 + s] = (clamp5(acc >> 7) << (c * 5)) as u16;
                    acc += l[c];
                }
            }
        }
        d += 1;
        need >>= 1;
    }
}

unsafe fn lit8_fill_v(t: &mut [[u16; 96]; 8], bgr: u32, need: u32) {
    let k = unsafe { &mut *(&raw mut LIT8_K) };
    k.light[0] = (bgr & 0xff) as i16;
    k.light[1] = ((bgr >> 8) & 0xff) as i16;
    k.light[2] = ((bgr >> 16) & 0xff) as i16;
    unsafe {
        unai_poly_lit8_fill_pie(t.as_mut_ptr(), k, need);
        rv32rec_gte_pie_used();
    }
}

unsafe fn lit8_fill(need: u32) {
    let l8 = unsafe { &mut *(&raw mut LIT8) };
    l8.valid |= need;
    if unsafe { LIT8_PIE } {
        unsafe { lit8_fill_v(&mut l8.d, l8.bgr, need) };
    } else {
        lit8_fill_c(&mut l8.d, l8.bgr, need);
    }
}

#[inline(always)]
unsafe fn span8(
    mut dst: *mut u16,
    mut count: u32,
    tba: *const u8,
    cba: *const u16,
    mut u: u32,
    mut v: u32,
    u_inc: i32,
    v_inc: i32,
    umask: u32,
    vmask: u32,
    t: [*const u16; 4],
) {
    let k = ((dst as usize) >> 1) & 3;
    let (p0, p1, p2, p3) = (t[k], t[(k + 1) & 3], t[(k + 2) & 3], t[(k + 3) & 3]);
    let mut pix8 = |p: *const u16| unsafe {
        let idx = (((u >> 10) & umask) as usize) + texel_row(v & vmask);
        let s = usize::from(*cba.add(usize::from(*tba.add(idx))));
        if s != 0 {
            let out = u32::from(*p.add(s & 31))
                | u32::from(*p.add(32 + ((s >> 5) & 31)))
                | u32::from(*p.add(64 + ((s >> 10) & 31)))
                | ((s as u32) & 0x8000);
            *dst = out as u16;
        }
        dst = dst.add(1);
        u = u.wrapping_add(u_inc as u32);
        v = v.wrapping_add(v_inc as u32);
    };
    while count >= 4 {
        pix8(p0);
        pix8(p1);
        pix8(p2);
        pix8(p3);
        count -= 4;
    }
    if count > 0 {
        pix8(p0);
        if count > 1 {
            pix8(p1);
            if count > 2 {
                pix8(p2);
            }
        }
    }
}

#[inline(always)]
fn half_small(r: &UnaiPolyRows, min_pixels: i64) -> bool {
    let w = i64::from(r.x4 - r.x3) * 2 + i64::from(r.dx4 - r.dx3) * i64::from(r.rows);
    w * i64::from(r.rows) < (min_pixels << 11)
}

#[inline(always)]
unsafe fn ld_rows(
    r: &UnaiPolyRows,
    phase: u32,
    inn: &Inner,
    dither: *const [i16; 4],
    il: bool,
    mode: i32,
) -> i32 {
    if r.skip > 1 {
        return 0;
    }
    if mode == MODE_LIT8 {
        let bgr = inn.color & 0x00ff_ffff;
        let l8 = unsafe { &mut *(&raw mut LIT8) };
        if !unsafe { LIT8_INIT } || l8.bgr != bgr {
            unsafe { LIT8_INIT = true };
            l8.bgr = bgr;
            l8.valid = 0;
        }
    } else if (mode == BLEND0 || mode == 2) && half_small(r, LB_MIN_PIXELS) {
        return 0;
    } else {
        let want = if mode != 0 { 2 } else { 1 };
        if unsafe { unai_poly_checked } != want {
            if (inn.mask & 1) == 0 {
                return 0;
            }
            let table = unsafe {
                if mode != 0 {
                    &mut *(&raw mut LIT_B)
                } else {
                    &mut *(&raw mut LIT)
                }
            };
            unsafe { lit_use(table, inn.clut, inn.color, dither) };
            unsafe { unai_poly_checked = want };
        }
    }

    let tba = inn.texture.cast();
    let du = inn.increments[0];
    let dv = inn.increments[1];
    let umask = (inn.mask & 0xff) >> usize::from(mode != MODE_LIT8);
    let vmask = inn.mask >> 13;
    let mut x3 = r.x3;
    let mut x4 = r.x4;
    let mut u3 = r.u3;
    let mut v3 = r.v3;
    let mut dx3 = r.dx3;
    let mut dx4 = r.dx4;
    let mut du3 = r.du3;
    let mut dv3 = r.dv3;
    let xmin = r.xmin;
    let xmax = r.xmax;
    let mut y = r.ya;
    let mut n = r.rows;
    let step = (r.skip + 1) as i32;
    let mut base = r.base;

    while (((y as u32) ^ phase) & r.skip) != 0 {
        n -= 1;
        if n == 0 {
            return 1;
        }
        y += 1;
        base = unsafe { base.add(UNAI_ROW_BYTES / 2) };
        x3 = x3.wrapping_add(dx3);
        x4 = x4.wrapping_add(dx4);
        u3 = u3.wrapping_add(du3);
        v3 = v3.wrapping_add(dv3);
    }
    n = (n + r.skip as i32) >> r.skip;
    dx3 = dx3.wrapping_mul(step);
    dx4 = dx4.wrapping_mul(step);
    du3 = du3.wrapping_mul(step);
    dv3 = dv3.wrapping_mul(step);

    if mode == MODE_LIT8 {
        let mut need = 0u32;
        for i in 0..n.min(4) {
            let dl = unsafe { *dither.add(((y + i * step) & 3) as usize) };
            need |= (1u32 << ((dl[0] >> 4) + 4))
                | (1u32 << ((dl[1] >> 4) + 4))
                | (1u32 << ((dl[2] >> 4) + 4))
                | (1u32 << ((dl[3] >> 4) + 4));
        }
        need &= !unsafe { (*(&raw const LIT8)).valid };
        if need != 0 {
            if half_small(r, LIT8_MIN_PIXELS) {
                return 0;
            }
            unsafe { lit8_fill(need) };
        }
    }

    if mode == 0 {
        let lit_ptr = &raw mut LIT;
        let rows_ptr = unsafe { (*lit_ptr).rows[0][0].as_ptr() };
        let rv = UnaiRowsRv {
            base,
            n,
            x3,
            x4,
            u3,
            v3,
            dx3,
            dx4,
            du3,
            dv3,
            xmin,
            xmax,
            du,
            dv,
            tba,
            umask,
            vmask,
            rows: rows_ptr,
            y,
            step,
            step_bytes: step * UNAI_ROW_BYTES as i32,
            lit: lit_ptr.cast(),
        };
        if il {
            let mut st = UnaiRowsRvIl { r: rv, drew: 0 };
            unsafe { unai_poly_4bpp_ld_rows_rv_il(&mut st) };
            return if st.drew != 0 { 2 } else { 1 };
        } else {
            unsafe { unai_poly_4bpp_ld_rows_rv(&rv) };
            return 1;
        }
    }

    let mut drew = false;
    while n > 0 {
        let mut xa = (x3 + 1023) >> 10;
        let mut xb = (x4 + 1023) >> 10;
        let f = (xa << 10).wrapping_sub(x3);
        let mut u = u3 as u32;
        let mut v = v3 as u32;
        if f != 0 {
            u = u.wrapping_add(((du.wrapping_mul(f)) >> 10) as u32);
            v = v.wrapping_add(((dv.wrapping_mul(f)) >> 10) as u32);
        }
        u = u.wrapping_add(512);
        v = v.wrapping_add(512);
        if xmin > xa {
            u = u.wrapping_add((du as u32).wrapping_mul((xmin - xa) as u32));
            v = v.wrapping_add((dv as u32).wrapping_mul((xmin - xa) as u32));
            xa = xmin;
        }
        if xb > xmax {
            xb = xmax;
        }
        if xb > xa {
            let count = (xb - xa) as u32;
            let dst = unsafe { base.offset(xa as isize) };
            if mode == MODE_LIT8 {
                let dl = unsafe { *dither.add((y & 3) as usize) };
                let l8 = unsafe { &*(&raw const LIT8) };
                let t = [
                    l8.d[((dl[0] >> 4) + 4) as usize].as_ptr(),
                    l8.d[((dl[1] >> 4) + 4) as usize].as_ptr(),
                    l8.d[((dl[2] >> 4) + 4) as usize].as_ptr(),
                    l8.d[((dl[3] >> 4) + 4) as usize].as_ptr(),
                ];
                unsafe { span8(dst, count, tba, inn.clut, u, v << 1, du, dv.wrapping_mul(2), umask, vmask, t) };
            } else {
                unsafe { span_uv(mode, dst, count, tba, u, v << 1, du, dv.wrapping_mul(2), umask, vmask, y) };
                drew = il;
            }
        }
        n -= 1;
        y += step;
        base = unsafe { base.add(step as usize * (UNAI_ROW_BYTES / 2)) };
        x3 = x3.wrapping_add(dx3);
        x4 = x4.wrapping_add(dx4);
        u3 = u3.wrapping_add(du3);
        v3 = v3.wrapping_add(dv3);
    }
    if drew { 2 } else { 1 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_4bpp_ld_rows(
    r: *const UnaiPolyRows,
    inn: *const Inner,
    dither: *const [i16; 4],
) -> i32 {
    unsafe { ld_rows(&*r, 0, &*inn, dither, false, 0) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_4bpp_ld_rows_il(
    r: *const UnaiPolyRowsIl,
    inn: *const Inner,
    dither: *const [i16; 4],
) -> i32 {
    let r = unsafe { &*r };
    unsafe { ld_rows(&r.r, r.phase, &*inn, dither, true, 0) }
}

#[repr(C)]
struct Rows8Asm {
    base: *mut u16,
    n: i32,
    x3: i32,
    x4: i32,
    u3: i32,
    v3: i32,
    dx3: i32,
    dx4: i32,
    du3: i32,
    dv3: i32,
    xmin: i32,
    xmax: i32,
    du: i32,
    dv: i32,
    tba: *const u8,
    table: *const i32,
    umask: u32,
    vmask: u32,
    step_bytes: i32,
    lt: *mut Lit8Clut,
    cba: *const u16,
}

const LIT8_SLOTS: usize = 16;
const LIT_BLACK: u32 = 0x2000_0000;

#[repr(C, align(16))]
struct Lit8Clut {
    e: [i32; 256],
    filled: [u8; 256],
    nfilled: usize,
    cba: *const u16,
    bgr: u32,
    valid: bool,
}

impl Lit8Clut {
    const fn zeroed() -> Self {
        Self {
            e: [0; 256],
            filled: [0; 256],
            nfilled: 0,
            cba: ptr::null(),
            bgr: 0,
            valid: false,
        }
    }
}

#[unsafe(link_section = ".bss.psram")]
static mut LIT8_CLUT: [Lit8Clut; LIT8_SLOTS] = [const { Lit8Clut::zeroed() }; LIT8_SLOTS];

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_lit8_invalidate() {
    unsafe {
        for slot in &mut *(&raw mut LIT8_CLUT) {
            slot.valid = false;
        }
        (*(&raw mut LIT)).valid = 0;
        for slot in &mut *(&raw mut LIT4_CACHE) {
            slot.valid = 0;
        }
        for slot in &mut *(&raw mut LIT4_RAW_CACHE) {
            slot.valid = 0;
        }
        (*(&raw mut LIT_B)).valid = 0;
        (*(&raw mut unai_poly_lit_blend0)).valid = 0;
    }
}

#[unsafe(no_mangle)]
#[cold]
#[inline(never)]
unsafe extern "C" fn lit8_clut_fill_c(lt: *mut Lit8Clut, cba: *const u16, idx: usize) -> i32 {
    unsafe { lit8_clut_fill(&mut *lt, cba, idx) }
}

#[cold]
#[inline(never)]
unsafe fn lit8_clut_fill(lt: &mut Lit8Clut, cba: *const u16, idx: usize) -> i32 {
    let existing = lt.e[idx];
    if existing != 0 {
        return existing;
    }
    let s = u32::from(unsafe { *cba.add(idx) });
    let nf = lt.nfilled;
    if nf < 256 {
        lt.filled[nf] = idx as u8;
        lt.nfilled = nf + 1;
    }
    let v = if s == 0 {
        LIT_SKIP as i32
    } else {
        let col = if lt.bgr == 0x808080 {
            s
        } else {
            let r = (((s & 0x001f) * (lt.bgr & 0xff)) >> 7).min(31);
            let g = ((((s >> 5) & 0x001f) * ((lt.bgr >> 8) & 0xff)) >> 7).min(31);
            let b = ((((s >> 10) & 0x001f) * ((lt.bgr >> 16) & 0xff)) >> 7).min(31);
            r | (g << 5) | (b << 10) | (s & 0x8000)
        };
        if col == 0 {
            LIT_BLACK as i32
        } else {
            (col | (col << 16)) as i32
        }
    };
    lt.e[idx] = v;
    v
}

#[inline(always)]
unsafe fn lit8_clut_use(cba: *const u16, bgr: u32) -> &'static mut Lit8Clut {
    let bgr = bgr & 0xf0f0f0;
    let slot = (((cba as usize) >> 5)
        ^ ((bgr as usize) >> 4)
        ^ ((bgr as usize) >> 12)
        ^ ((bgr as usize) >> 20))
        & (LIT8_SLOTS - 1);
    let lt = unsafe { &mut (*(&raw mut LIT8_CLUT))[slot] };
    if lt.valid && lt.cba == cba && lt.bgr == bgr {
        return lt;
    }
    for i in 0..lt.nfilled {
        lt.e[usize::from(lt.filled[i])] = 0;
    }
    lt.nfilled = 0;
    lt.cba = cba;
    lt.bgr = bgr;
    lt.valid = true;
    lt
}

#[inline(always)]
unsafe fn span8_fast(
    dst: *mut u16,
    count: u32,
    tba: *const u8,
    cba: *const u16,
    u: u32,
    v: u32,
    u_inc: i32,
    v_inc: i32,
    umask: u32,
    vmask: u32,
    lt: &mut Lit8Clut,
    blend_mode: i32,
) {
    unsafe fn span8_blend<const BM: i32>(
        mut dst: *mut u16,
        mut count: u32,
        tba: *const u8,
        cba: *const u16,
        mut u: u32,
        mut v: u32,
        u_inc: i32,
        v_inc: i32,
        umask: u32,
        vmask: u32,
        lt: &mut Lit8Clut,
    ) {
        let table = lt.e.as_ptr();
        let u_inc2 = (u_inc << 1) as u32;
        let v_inc2 = (v_inc << 1) as u32;
        while count >= 2 {
            unsafe {
                let idx = (((u >> 10) & umask) as usize) + texel_row(v & vmask);
                let t = usize::from(*tba.add(idx));
                let mut e = *table.add(t);
                if e == 0 {
                    e = lit8_clut_fill(lt, cba, t);
                }
                if e != LIT_SKIP as i32 {
                    let out = if e == LIT_BLACK as i32 {
                        0
                    } else {
                        (e as u32) & 0xffff
                    };
                    if (out & 0x8000) != 0 {
                        *dst = blend(BM, out, u32::from(*dst)) as u16;
                        *dst.add(1) = blend(BM, out, u32::from(*dst.add(1))) as u16;
                    } else {
                        *dst = out as u16;
                        *dst.add(1) = out as u16;
                    }
                }
                dst = dst.add(2);
                u = u.wrapping_add(u_inc2);
                v = v.wrapping_add(v_inc2);
            }
            count -= 2;
        }
        if count != 0 {
            unsafe {
                let idx = (((u >> 10) & umask) as usize) + texel_row(v & vmask);
                let t = usize::from(*tba.add(idx));
                let mut e = *table.add(t);
                if e == 0 {
                    e = lit8_clut_fill(lt, cba, t);
                }
                if e != LIT_SKIP as i32 {
                    let mut out = if e == LIT_BLACK as i32 {
                        0
                    } else {
                        (e as u32) & 0xffff
                    };
                    if (out & 0x8000) != 0 {
                        out = blend(BM, out, u32::from(*dst));
                    }
                    *dst = out as u16;
                }
            }
        }
    }
    unsafe {
        match blend_mode {
            BLEND0 => span8_blend::<BLEND0>(dst, count, tba, cba, u, v, u_inc, v_inc, umask, vmask, lt),
            1 => span8_blend::<1>(dst, count, tba, cba, u, v, u_inc, v_inc, umask, vmask, lt),
            2 => span8_blend::<2>(dst, count, tba, cba, u, v, u_inc, v_inc, umask, vmask, lt),
            _ => span8_blend::<3>(dst, count, tba, cba, u, v, u_inc, v_inc, umask, vmask, lt),
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_8bpp_fast_rows(
    r: *const UnaiPolyRowsIl,
    inn: *const Inner,
    il: i32,
    bgr: u32,
    blend_mode: i32,
) -> i32 {
    let ri = unsafe { &*r };
    let r = &ri.r;
    if r.skip > 1 {
        return 0;
    }
    let inn = unsafe { &*inn };
    let lt = unsafe { lit8_clut_use(inn.clut, bgr) };
    let tba = inn.texture.cast::<u8>();
    let du = inn.increments[0];
    let dv = inn.increments[1];
    let umask = inn.mask & 0xff;
    let vmask = inn.mask >> 13;
    let mut x3 = r.x3;
    let mut x4 = r.x4;
    let mut u3 = r.u3;
    let mut v3 = r.v3;
    let mut dx3 = r.dx3;
    let mut dx4 = r.dx4;
    let mut du3 = r.du3;
    let mut dv3 = r.dv3;
    let xmin = r.xmin;
    let xmax = r.xmax;
    let mut y = r.ya;
    let mut n = r.rows;
    let step = (r.skip + 1) as i32;
    let mut base = r.base;
    let phase = if il != 0 { ri.phase } else { 0 };

    while (((y as u32) ^ phase) & r.skip) != 0 {
        n -= 1;
        if n == 0 {
            return 1;
        }
        y += 1;
        base = unsafe { base.add(UNAI_ROW_BYTES / 2) };
        x3 = x3.wrapping_add(dx3);
        x4 = x4.wrapping_add(dx4);
        u3 = u3.wrapping_add(du3);
        v3 = v3.wrapping_add(dv3);
    }
    n = (n + r.skip as i32) >> r.skip;
    dx3 = dx3.wrapping_mul(step);
    dx4 = dx4.wrapping_mul(step);
    du3 = du3.wrapping_mul(step);
    dv3 = dv3.wrapping_mul(step);

    let bm = match blend_mode {
        0 => BLEND0,
        1 => 1,
        2 => 2,
        3 => 3,
        _ => 0,
    };
    if bm == 0 {
        let st = Rows8Asm {
            base,
            n,
            x3,
            x4,
            u3,
            v3,
            dx3,
            dx4,
            du3,
            dv3,
            xmin,
            xmax,
            du,
            dv,
            tba,
            table: lt.e.as_ptr(),
            umask,
            vmask,
            step_bytes: step * (UNAI_ROW_BYTES as i32),
            lt: lt as *mut Lit8Clut,
            cba: inn.clut,
        };
        let drew = unsafe { unai_poly_8bpp_rows_rv(&st) } != 0;
        return if il != 0 && drew { 2 } else { 1 };
    }
    let mut drew = false;
    while n > 0 {
        let mut xa = (x3 + 1023) >> 10;
        let mut xb = (x4 + 1023) >> 10;
        let f = (xa << 10).wrapping_sub(x3);
        let mut u = u3 as u32;
        let mut v = v3 as u32;
        if f != 0 {
            u = u.wrapping_add(((du.wrapping_mul(f)) >> 10) as u32);
            v = v.wrapping_add(((dv.wrapping_mul(f)) >> 10) as u32);
        }
        u = u.wrapping_add(512);
        v = v.wrapping_add(512);
        if xmin > xa {
            u = u.wrapping_add((du as u32).wrapping_mul((xmin - xa) as u32));
            v = v.wrapping_add((dv as u32).wrapping_mul((xmin - xa) as u32));
            xa = xmin;
        }
        if xb > xmax {
            xb = xmax;
        }
        if xb > xa {
            let count = (xb - xa) as u32;
            let dst = unsafe { base.offset(xa as isize) };
            unsafe {
                span8_fast(
                    dst,
                    count,
                    tba,
                    inn.clut,
                    u,
                    v << 1,
                    du,
                    dv.wrapping_mul(2),
                    umask,
                    vmask,
                    lt,
                    bm,
                );
            }
            drew = il != 0;
        }
        n -= 1;
        base = unsafe { base.add(step as usize * (UNAI_ROW_BYTES / 2)) };
        x3 = x3.wrapping_add(dx3);
        x4 = x4.wrapping_add(dx4);
        u3 = u3.wrapping_add(du3);
        v3 = v3.wrapping_add(dv3);
    }
    if drew { 2 } else { 1 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_4bpp_lb_rows_il(
    r: *const UnaiPolyRowsIl,
    inn: *const Inner,
    dither: *const [i16; 4],
    mode: i32,
) -> i32 {
    let m = match mode {
        0 => BLEND0,
        1 => 1,
        2 => 2,
        _ => 3,
    };
    let ri = unsafe { &*r };
    unsafe { ld_rows(&ri.r, ri.phase, &*inn, dither, true, m) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_8bpp_ld_rows(
    r: *const UnaiPolyRows,
    inn: *const Inner,
    dither: *const [i16; 4],
) -> i32 {
    unsafe { ld_rows(&*r, 0, &*inn, dither, false, MODE_LIT8) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_4bpp_lb_rows(
    r: *const UnaiPolyRows,
    inn: *const Inner,
    dither: *const [i16; 4],
    mode: i32,
) -> i32 {
    let m = match mode {
        0 => BLEND0,
        1 => 1,
        2 => 2,
        _ => 3,
    };
    unsafe { ld_rows(&*r, 0, &*inn, dither, false, m) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_ft_lit(c: *const UnaiPolyFtCmd) {
    let c = unsafe { &*c };
    let inn = unsafe { &*c.inn };
    if c.rows.is_null() {
        let pt = unsafe { &mut *c.lit.cast::<PackedLit>() };
        let bgr = if c.kind == UNAI_FT_RAW {
            0x808080
        } else {
            inn.color
        };
        unsafe { lit_use_packed(pt, inn.clut, bgr) };
        return;
    }
    let lt = unsafe { &mut *c.lit.cast::<LitTable>() };
    if c.kind != UNAI_FT_LIT {
        unsafe { lit_use_table(lt, inn.clut, 0x808080) };
        return;
    }
    unsafe { lit_use(lt, inn.clut, inn.color, c.dither) };
}

#[inline(always)]
pub(super) unsafe fn poly_ft(
    c: &mut UnaiPolyFtCmd,
    inn: *mut Inner,
    dither: *const [i16; 4],
    il: bool,
) -> i32 {
    let inn_ref = unsafe { &*inn };
    if c.skip > 1 || (inn_ref.mask & 1) == 0 {
        return 0;
    }
    c.dither = dither;
    c.tba = inn_ref.texture.cast();
    c.umask = (inn_ref.mask & 0xff) >> 1;
    c.vmask = inn_ref.mask >> 13;
    let use_packed = unsafe { pcsx_gpu_approx } == 0xffff_ffff
        && (c.kind == UNAI_FT_RAW || c.kind == UNAI_FT_LIT);
    if use_packed {
        c.rows = ptr::null();
        if c.kind == UNAI_FT_LIT {
            let bgr = (inn_ref.color & 0xf0f0f0) as usize;
            let slot = (((inn_ref.clut as usize) >> 5)
                ^ (bgr >> 4)
                ^ (bgr >> 12)
                ^ (bgr >> 20))
                & (LIT4_SLOTS - 1);
            c.lit = unsafe { (&raw mut (*(&raw mut LIT4_CACHE))[slot]).cast() };
        } else {
            let slot = ((inn_ref.clut as usize) >> 5) & (LIT4_RAW_SLOTS - 1);
            c.lit = unsafe { (&raw mut (*(&raw mut LIT4_RAW_CACHE))[slot]).cast() };
        }
    } else if c.kind == UNAI_FT_LIT {
        let lt = unsafe { &mut *(&raw mut LIT) };
        c.rows = lt.rows[0][0].as_ptr();
        c.lit = (&raw mut LIT).cast();
    } else {
        let lt_ptr = &raw mut unai_poly_lit_blend0;
        let lt = unsafe { &mut *lt_ptr };
        if lt.rows[0][0][0].is_null() {
            let row4 = unsafe { lt.e.as_mut_ptr().add(4 * 16) };
            for y in 0..4 {
                for x in 0..4 {
                    for i in 0..4 {
                        lt.rows[y][x][i] = row4;
                    }
                }
            }
        }
        c.rows = lt.rows[0][0].as_ptr();
        c.lit = lt_ptr.cast();
    }
    c.inn = inn;
    if !il {
        return unsafe { unai_poly_ft_rv(c) };
    }
    c.drew = 0;
    let r = unsafe { unai_poly_ft_rv_il(c) };
    if r != 0 && c.drew != 0 { 2 } else { r }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_ft(
    c: *mut UnaiPolyFtCmd,
    inn: *mut Inner,
    dither: *const [i16; 4],
) -> i32 {
    unsafe { poly_ft(&mut *c, inn, dither, false) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_ft_il(
    c: *mut UnaiPolyFtCmd,
    inn: *mut Inner,
    dither: *const [i16; 4],
) -> i32 {
    unsafe { poly_ft(&mut *c, inn, dither, true) }
}

// Flat untextured fill & blend
#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_fill(mut dst: *mut u16, mut count: u32, color: u32) {
    if count >= 16 {
        unsafe { unai_poly_fill_esp_pie(dst, count, color) };
        return;
    }
    let pair = color | (color << 16);
    if ((dst as usize) & 2) != 0 {
        unsafe { *dst = color as u16 };
        dst = unsafe { dst.add(1) };
        count -= 1;
    }
    while count >= 8 {
        let p = dst.cast::<u32>();
        unsafe {
            p.write(pair);
            p.add(1).write(pair);
            p.add(2).write(pair);
            p.add(3).write(pair);
        }
        count -= 8;
        dst = unsafe { dst.add(8) };
    }
    while count >= 2 {
        unsafe { dst.cast::<u32>().write(pair) };
        count -= 2;
        dst = unsafe { dst.add(2) };
    }
    if count != 0 {
        unsafe { *dst = color as u16 };
    }
}

#[inline(always)]
fn blend2(mode: i32, k: u32, c: u32, mut d: u32) -> u32 {
    if mode == 0 {
        return ((d & 0x7bde_7bde) + k) >> 1;
    }
    d &= 0x7fff_7fff;
    if mode == 2 {
        let x = d.wrapping_add(k);
        let b = x.wrapping_sub((d ^ c) & 0x8420_8420) & 0x8420_8420;
        return x.wrapping_sub(b) & b.wrapping_sub(b >> 5);
    }
    let x = d.wrapping_add(k);
    let b = x.wrapping_sub((d ^ k) & 0x0421_0421) & 0x8420_8420;
    x.wrapping_sub(b) | b.wrapping_sub(b >> 5)
}

#[inline(always)]
unsafe fn blend_span(mode: i32, mut dst: *mut u16, mut count: u32, color: u32, mask: u32) {
    let c = color.wrapping_mul(0x1_0001);
    let m = mask.wrapping_mul(0x1_0001);
    let k = match mode {
        0 => (color & 0x7bde).wrapping_mul(0x1_0001),
        2 => 0x8420u32.wrapping_sub(color).wrapping_mul(0x1_0001),
        3 => ((color >> 2) & 0x1ce7).wrapping_mul(0x1_0001),
        _ => c,
    };
    if ((dst as usize) & 2) != 0 {
        unsafe { *dst = (blend2(mode, k, c, u32::from(*dst)) | m) as u16 };
        dst = unsafe { dst.add(1) };
        count -= 1;
    }
    while count >= 4 {
        let p = dst.cast::<u32>();
        let d0 = unsafe { p.read() };
        let d1 = unsafe { p.add(1).read() };
        unsafe {
            p.write(blend2(mode, k, c, d0) | m);
            p.add(1).write(blend2(mode, k, c, d1) | m);
        }
        count -= 4;
        dst = unsafe { dst.add(4) };
    }
    while count >= 2 {
        let p = dst.cast::<u32>();
        unsafe { p.write(blend2(mode, k, c, p.read()) | m) };
        count -= 2;
        dst = unsafe { dst.add(2) };
    }
    if count != 0 {
        unsafe { *dst = (blend2(mode, k, c, u32::from(*dst)) | m) as u16 };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_blend(
    dst: *mut u16,
    count: u32,
    color: u32,
    mode: i32,
    mask: u32,
) -> i32 {
    if (color & 0x8000) != 0 {
        return 0;
    }
    match mode {
        0 => unsafe { blend_span(0, dst, count, color, mask) },
        1 => unsafe { blend_span(1, dst, count, color, mask) },
        2 => unsafe { blend_span(2, dst, count, color, mask) },
        _ => unsafe { blend_span(3, dst, count, color, mask) },
    }
    1
}

// Gouraud spans + PIE vector passes
#[inline(always)]
fn in_range(v0: i32, s: i32, n: u32, lo: i32, hi: i32) -> bool {
    let v1 = v0.wrapping_add(s.wrapping_mul(n.wrapping_sub(1) as i32));
    v0 >= lo && v0 <= hi && v1 >= lo && v1 <= hi
}

#[inline(always)]
fn gcol_in_range(inn: &Inner, count: u32, lo: i32, hi: i32) -> Option<u32> {
    let c0 = inn.gouraud[0] as u32;
    let c1 = (inn.gouraud[0] >> 32) as u32;
    let i0 = inn.gouraud[1] as u32;
    let i1 = (inn.gouraud[1] >> 32) as u32;
    let sr = i32::from(i0 as i16);
    let t = (i0 >> 16).wrapping_add(u32::from(sr < 0));
    let sg = i32::from(t as i16);
    let sb = i32::from(i1 as i16);
    if in_range((c0 & 0xffff) as i32, sr, count, lo, hi)
        && in_range((c0 >> 16) as i32, sg, count, lo, hi)
        && in_range((c1 & 0xffff) as i32, sb, count, lo, hi)
    {
        Some(i1)
    } else {
        None
    }
}

#[inline(always)]
fn lanes(lo: u32, hi: u32) -> u32 {
    (lo & 0xffff) | (hi << 16)
}

#[inline(always)]
fn row_words(row: &mut [i16; 8], w01: u32, w23: u32) {
    let w = row.as_mut_ptr().cast::<u32>();
    unsafe {
        w.write(w01);
        w.add(1).write(w23);
        w.add(2).write(w01);
        w.add(3).write(w23);
    }
}

#[inline(always)]
fn pie_light(light: &mut [u16; 8], up: &mut [i16; 8], down: &mut [i16; 8], c: u32, s: i32) {
    let w = light.as_mut_ptr().cast::<u32>();
    let mut p = lanes(c, c.wrapping_add(s as u32));
    let step = lanes(
        (2u32).wrapping_mul(s as u32),
        (2u32).wrapping_mul(s as u32).wrapping_sub(u32::from(s < 0)),
    );
    let s8 = u32::from(s.wrapping_mul(8) as u16).wrapping_mul(0x1_0001);
    let n8 = u32::from(s.wrapping_mul(-8) as u16).wrapping_mul(0x1_0001);
    unsafe {
        w.write(p);
        p = p.wrapping_add(step);
        w.add(1).write(p);
        p = p.wrapping_add(step);
        w.add(2).write(p);
        p = p.wrapping_add(step);
        w.add(3).write(p);
    }
    if s < 0 {
        row_words(up, 0, 0);
        row_words(down, n8, n8);
    } else {
        row_words(up, s8, s8);
        row_words(down, 0, 0);
    }
}

fn pie_overlap(
    dst: *const u16,
    count: u32,
    tba: *const u8,
    cba: *const u16,
    umask: u32,
    vmask: u32,
) -> bool {
    let d0 = dst as usize;
    let d1 = d0 + 2 * count as usize;
    let t = tba as usize;
    let c = cba as usize;
    if d0 < c + 32 && c < d1 {
        return true;
    }
    if d1 <= t || d0 > t + texel_row(vmask) + umask as usize {
        return false;
    }
    if d0 <= t {
        return true;
    }
    let off = d0 - t;
    let col = off % UNAI_ROW_BYTES;
    col <= umask as usize
        || (col + 2 * count as usize > UNAI_ROW_BYTES
            && (off / UNAI_ROW_BYTES) * UNAI_ROW_BYTES + UNAI_ROW_BYTES <= texel_row(vmask))
}

fn pie_rows() {
    let gd = unsafe { &mut *(&raw mut GD_ST) };
    gd.row[ROW_R + 3].fill(-7);
    gd.row[ROW_G].fill(-5);
    gd.row[ROW_G + 4].fill(-7);
    gd.row[ROW_G + 5].fill(5);
    gd.row[ROW_B].fill(-10);
    gd.row[ROW_B + 4].fill(-7);
    gd.row[ROW_B + 5].fill(10);
    gd.row[ROW_HIGH].fill(0x8000u16 as i16);
    gd.konst[0].fill(0x1f);
    gd.konst[1].fill(0xff);
    gd.konst[2].fill(-8);
    gd.a2_row = gd.row;

    let gp = unsafe { &mut *(&raw mut GP_ST) };
    gp.row[0].fill(-11);
    gp.row[1].fill(0x1f);
    gp.row[2].fill(-6);
    gp.row[3].fill(0x3e0);
    gp.row[4].fill(-1);
    gp.row[5].fill(0x7c00);
}

#[inline(never)]
unsafe fn gouraud_pie(
    mut dst: *mut u16,
    mut count: u32,
    mut c0: u32,
    mut c1: u32,
    i0: u32,
    i1: u32,
    dl: [i16; 4],
    mask: u32,
) -> bool {
    if !unsafe { PIE_CHECKED } {
        unsafe { unai_poly_check() };
    }
    if !unsafe { PIE_OK } {
        return false;
    }
    let mut x = ((dst as usize) >> 1) & 3;
    if ((dst as usize) & 2) != 0 {
        let b = (i32::from(dl[x]) * 16) as u32;
        let rg = c0.wrapping_add(b.wrapping_mul(0x1_0001));
        unsafe {
            *dst = (((rg >> 11) & 0x1f)
                | ((rg >> 22) & 0x3e0)
                | ((c1.wrapping_add(b) >> 1) & 0x7c00)
                | mask) as u16;
        }
        dst = unsafe { dst.add(1) };
        c0 = c0.wrapping_add(i0);
        c1 = c1.wrapping_add(i1);
        count -= 1;
        x = (x + 1) & 3;
    }
    let gp = unsafe { &mut *(&raw mut GP_ST) };
    let st = (gp as *mut GouraudPie).cast::<u32>();
    let d01 = u32::from((dl[x] * 16) as u16) | ((i32::from(dl[(x + 1) & 3]) as u32) << 20);
    let d23 = u32::from((dl[(x + 2) & 3] * 16) as u16) | ((i32::from(dl[(x + 3) & 3]) as u32) << 20);
    for j in 0..4usize {
        let a = c0 ^ 0x8000_8000;
        let b = c0.wrapping_add(i0) ^ 0x8000_8000;
        let e = c1 ^ 0x8000;
        let f = c1.wrapping_add(i1) ^ 0x8000;
        unsafe {
            st.add(j).write((a & 0xffff) | (b << 16));
            st.add(4 + j).write((a >> 16) | (b & 0xffff_0000));
            st.add(8 + j).write((e & 0xffff) | (f << 16));
            st.add(12 + j).write(if (j & 1) != 0 { d23 } else { d01 });
            st.add(16 + j).write((0x4210 | mask).wrapping_mul(0x1_0001));
        }
        c0 = c0.wrapping_add(i0.wrapping_mul(2));
        c1 = c1.wrapping_add(i1.wrapping_mul(2));
    }
    let sr = u32::from((c0.wrapping_sub(u32::from(gp.r[0] as u16)).wrapping_sub(0x8000)) as u16);
    let sg = u32::from(
        ((c0 >> 16)
            .wrapping_sub(u32::from(gp.g[0] as u16))
            .wrapping_sub(0x8000)) as u16,
    );
    let sb = u32::from((c1.wrapping_sub(u32::from(gp.b[0] as u16)).wrapping_sub(0x8000)) as u16);
    for j in 0..4usize {
        unsafe {
            st.add(44 + j).write(sr.wrapping_mul(0x1_0001));
            st.add(48 + j).write(sg.wrapping_mul(0x1_0001));
            st.add(52 + j).write(sb.wrapping_mul(0x1_0001));
        }
    }
    unsafe {
        unai_poly_gouraud_d_esp_pie(dst, count >> 3, gp, count & 7);
        rv32rec_gte_pie_used();
    }
    true
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_gouraud_b1(
    dst: *mut u16,
    groups: u32,
    mut c0: u32,
    mut c1: u32,
    i0: u32,
    i1: u32,
) -> i32 {
    if !unsafe { PIE_OK } {
        return 0;
    }
    let sr1 = i32::from(i0 as i16);
    let sg1 = i32::from((i0 >> 16).wrapping_add(u32::from(sr1 < 0)) as i16);
    let sb1 = i32::from(i1 as i16);
    let n1 = ((groups << 3) - 1) as i32;
    let r0 = (c0 & 0xffff) as i32;
    let g0 = (c0 >> 16) as i32;
    let b0 = (c1 & 0xffff) as i32;
    let r1 = r0 + sr1 * n1;
    let g1 = g0 + sg1 * n1;
    let b1 = b0 + sb1 * n1;
    if (r0 | r1 | g0 | g1 | b0 | b1) < 0 || r1 > 65535 || g1 > 65535 || b1 > 65535 {
        return 0;
    }
    let gp = unsafe { &mut *(&raw mut GP_ST) };
    let st = (gp as *mut GouraudPie).cast::<u32>();
    for j in 0..4usize {
        let a = c0 ^ 0x8000_8000;
        let b = c0.wrapping_add(i0) ^ 0x8000_8000;
        let e = c1 ^ 0x8000;
        let f = c1.wrapping_add(i1) ^ 0x8000;
        unsafe {
            st.add(j).write((a & 0xffff) | (b << 16));
            st.add(4 + j).write((a >> 16) | (b & 0xffff_0000));
            st.add(8 + j).write((e & 0xffff) | (f << 16));
        }
        c0 = c0.wrapping_add(i0.wrapping_mul(2));
        c1 = c1.wrapping_add(i1.wrapping_mul(2));
    }
    let sr = u32::from((c0.wrapping_sub(u32::from(gp.r[0] as u16)).wrapping_sub(0x8000)) as u16);
    let sg = u32::from(
        ((c0 >> 16)
            .wrapping_sub(u32::from(gp.g[0] as u16))
            .wrapping_sub(0x8000)) as u16,
    );
    let sb = u32::from((c1.wrapping_sub(u32::from(gp.b[0] as u16)).wrapping_sub(0x8000)) as u16);
    for j in 0..4usize {
        unsafe {
            st.add(44 + j).write(sr.wrapping_mul(0x1_0001));
            st.add(48 + j).write(sg.wrapping_mul(0x1_0001));
            st.add(52 + j).write(sb.wrapping_mul(0x1_0001));
        }
    }
    unsafe {
        unai_poly_gouraud_b1_esp_pie(dst, groups, gp);
        rv32rec_gte_pie_used();
    }
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_gouraud_d(
    mut dst: *mut u16,
    mut count: u32,
    inn: *const Inner,
    dither: *const [i16; 4],
    y: i32,
    mask: u32,
) -> i32 {
    let inn = unsafe { &*inn };
    let Some(i1) = gcol_in_range(inn, count, 1024, 64767) else {
        return 0;
    };
    let mut c0 = inn.gouraud[0] as u32;
    let mut c1 = (inn.gouraud[0] >> 32) as u32;
    let i0 = inn.gouraud[1] as u32;
    let dl = unsafe { *dither.add((y & 3) as usize) };
    if count >= 16 && unsafe { gouraud_pie(dst, count, c0, c1, i0, i1, dl, mask) } {
        return 1;
    }
    if count < 16 && unsafe { pcsx_gpu_approx } != 0 {
        let mut x = ((dst as usize) >> 1) & 3;
        if ((dst as usize) & 2) != 0 {
            let b = (i32::from(dl[x]) * 16) as u32;
            let rg = c0.wrapping_add(b.wrapping_mul(0x1_0001));
            unsafe {
                *dst = (((rg >> 11) & 0x1f)
                    | ((rg >> 22) & 0x3e0)
                    | ((c1.wrapping_add(b) >> 1) & 0x7c00)
                    | mask) as u16;
            }
            dst = unsafe { dst.add(1) };
            c0 = c0.wrapping_add(i0);
            c1 = c1.wrapping_add(i1);
            count -= 1;
            x = (x + 1) & 3;
        }
        let b0 = (i32::from(dl[x]) * 16) as u32;
        let b2 = (i32::from(dl[(x + 2) & 3]) * 16) as u32;
        let d0 = b0.wrapping_mul(0x1_0001);
        let d2 = b2.wrapping_mul(0x1_0001);
        let mut step2 = |out: *mut u16, d: u32, b: u32| unsafe {
            let rg = c0.wrapping_add(d);
            let bv = c1.wrapping_add(b);
            let p = ((rg >> 11) & 0x1f) | ((rg >> 22) & 0x3e0) | ((bv >> 1) & 0x7c00) | mask;
            out.cast::<u32>().write(p | (p << 16));
            c0 = c0.wrapping_add(i0).wrapping_add(i0);
            c1 = c1.wrapping_add(i1).wrapping_add(i1);
        };
        while count >= 4 {
            step2(dst, d0, b0);
            step2(unsafe { dst.add(2) }, d2, b2);
            dst = unsafe { dst.add(4) };
            count -= 4;
        }
        if count >= 2 {
            step2(dst, d0, b0);
            dst = unsafe { dst.add(2) };
            count -= 2;
        }
        if count != 0 {
            let rg = c0.wrapping_add(d0);
            let bv = c1.wrapping_add(b0);
            unsafe {
                *dst = (((rg >> 11) & 0x1f)
                    | ((rg >> 22) & 0x3e0)
                    | ((bv >> 1) & 0x7c00)
                    | mask) as u16;
            }
        }
        return 1;
    }
    let x = ((dst as usize) >> 1) & 3;
    let mut b0 = (i32::from(dl[x]) * 16) as u32;
    let mut b1 = (i32::from(dl[(x + 1) & 3]) * 16) as u32;
    let b2 = (i32::from(dl[(x + 2) & 3]) * 16) as u32;
    let b3 = (i32::from(dl[(x + 3) & 3]) * 16) as u32;
    let mut d0 = b0.wrapping_mul(0x1_0001);
    let mut d1 = b1.wrapping_mul(0x1_0001);
    let d2 = b2.wrapping_mul(0x1_0001);
    let d3 = b3.wrapping_mul(0x1_0001);

    let mut gpix = |out: *mut u16, d: u32, b: u32| unsafe {
        let rg = c0.wrapping_add(d);
        let bv = c1.wrapping_add(b);
        *out = (((rg >> 11) & 0x1f) | ((rg >> 22) & 0x3e0) | ((bv >> 1) & 0x7c00) | mask) as u16;
        c0 = c0.wrapping_add(i0);
        c1 = c1.wrapping_add(i1);
    };
    while count >= 4 {
        unsafe {
            gpix(dst, d0, b0);
            gpix(dst.add(1), d1, b1);
            gpix(dst.add(2), d2, b2);
            gpix(dst.add(3), d3, b3);
            dst = dst.add(4);
        }
        count -= 4;
    }
    while count > 0 {
        gpix(dst, d0, b0);
        d0 = d1;
        b0 = b1;
        d1 = d2;
        b1 = b2;
        count -= 1;
        dst = unsafe { dst.add(1) };
    }
    1
}

#[inline(always)]
unsafe fn gd_pie_run(
    dst: *mut u16,
    count: u32,
    tba: *const u8,
    cba: *const u16,
    u: u32,
    v: u32,
    u_inc: i32,
    v_inc: i32,
    umask: u32,
    vmask: u32,
    c0: u32,
    c1: u32,
    i0: u32,
    i1: u32,
    dw: u32,
    mask: u32,
    bm: i32,
) -> u32 {
    let st = unsafe { &mut *(&raw mut GD_ST) };
    let sr = i32::from(i0 as i16);
    let sg = i32::from((i0 >> 16).wrapping_add(u32::from(sr < 0)) as i16);
    let sb = i32::from(i1 as i16);

    let d01 = lanes(i32::from(dw as i8) as u32, i32::from((dw >> 8) as i8) as u32);
    let d23 = lanes(
        i32::from((dw >> 16) as i8) as u32,
        i32::from((dw >> 24) as i8) as u32,
    );
    let m = (mask & 0xffff).wrapping_mul(0x1_0001);

    row_words(&mut st.row[ROW_R + 2], d01, d23);
    row_words(&mut st.row[ROW_G + 3], d01, d23);
    row_words(&mut st.row[ROW_B + 3], d01, d23);
    if unsafe { st.row[ROW_MASK].as_ptr().cast::<u32>().read() } != m {
        row_words(&mut st.row[ROW_MASK], m, m);
    }
    {
        let (left, right) = st.row.split_at_mut(ROW_R + 1);
        pie_light(&mut st.light[0], &mut left[ROW_R], &mut right[0], c0 & 0xffff, sr);
    }
    {
        let (left, right) = st.row.split_at_mut(ROW_G + 2);
        pie_light(&mut st.light[1], &mut left[ROW_G + 1], &mut right[0], c0 >> 16, sg);
    }
    {
        let (left, right) = st.row.split_at_mut(ROW_B + 2);
        pie_light(&mut st.light[2], &mut left[ROW_B + 1], &mut right[0], c1 & 0xffff, sb);
    }
    st.tba = tba;
    st.cba = cba;
    st.u = u;
    st.v = v;
    st.u_inc = u_inc;
    st.v_inc = v_inc;
    st.umask = umask;
    st.vmask = vmask;
    let done = if bm >= 0 {
        unsafe { unai_poly_4bpp_gd_esp_pie_b0(dst, count >> 3, st) }
    } else if unsafe { pcsx_gpu_approx } != 0 {
        unsafe { unai_poly_4bpp_gd_esp_pie_a2(dst, count >> 3, st) }
    } else {
        unsafe { unai_poly_4bpp_gd_esp_pie(dst, count >> 3, st) }
    };
    unsafe { rv32rec_gte_pie_used() };
    8 * done
}

#[inline(always)]
unsafe fn gd_span(
    mut dst: *mut u16,
    mut count: u32,
    inn: &Inner,
    dither: *const [i16; 4],
    y: i32,
    mask: u32,
    bm: i32,
    pie: bool,
) -> i32 {
    if (inn.mask & 1) == 0 {
        return 0;
    }
    let hi = if bm >= 0 { 0xffff } else { 0x82ff };
    let Some(i1) = gcol_in_range(inn, count, 0, hi) else {
        return 0;
    };
    let tba: *const u8 = inn.texture.cast();
    let cba: *const u16 = inn.clut;
    let mut u = inn.uv[0];
    let mut v = inn.uv[1] << 1;
    let u_inc = inn.increments[0];
    let v_inc = inn.increments[1].wrapping_mul(2);
    let umask = (inn.mask & 0xff) >> 1;
    let vmask = inn.mask >> 13;
    let mut c0 = inn.gouraud[0] as u32;
    let mut c1 = (inn.gouraud[0] >> 32) as u32;
    let i0 = inn.gouraud[1] as u32;
    let dl = unsafe { *dither.add((y & 3) as usize) };
    let x = ((dst as usize) >> 1) & 3;
    let mut dw = ((dl[x] & 0xff) as u32)
        | (((dl[(x + 1) & 3] & 0xff) as u32) << 8)
        | (((dl[(x + 2) & 3] & 0xff) as u32) << 16)
        | ((dl[(x + 3) & 3] as u32) << 24);

    if !unsafe { PIE_CHECKED } {
        unsafe { unai_poly_check() };
    }

    macro_rules! gd_pixel {
        () => {
            let idx = (((u >> 11) & umask) as usize) + texel_row(v & vmask);
            let s = u32::from(unsafe { *cba.add((usize::from(*tba.add(idx)) >> ((u >> 8) & 4)) & 15) });
            let d = i32::from(dw as i8);
            if s != 0 {
                let r = ((s & 0x1f) * ((c0 >> 8) & 0xff)) as i32 + d;
                let g = (((s >> 5) & 0x1f) * (c0 >> 24)) as i32 + d;
                let b = (((s >> 10) & 0x1f) * ((c1 >> 8) & 0xff)) as i32 + d;
                let mut o = if bm >= 0 {
                    clamp31(max0(r) >> 7)
                        | (clamp31(max0(g) >> 7) << 5)
                        | (clamp31(max0(b) >> 7) << 10)
                        | (s & 0x8000)
                } else {
                    (max0(r) >> 7)
                        | ((max0(g) >> 7) << 5)
                        | ((max0(b) >> 7) << 10)
                        | (s & 0x8000)
                        | mask
                };
                if bm >= 0 && (s & 0x8000) != 0 {
                    o = blend(BLEND0, o, u32::from(unsafe { *dst }));
                }
                unsafe { *dst = o as u16 };
            }
            dst = unsafe { dst.add(1) };
            dw = dw.rotate_right(8);
            u = u.wrapping_add(u_inc as u32);
            v = v.wrapping_add(v_inc as u32);
            c0 = c0.wrapping_add(i0);
            c1 = c1.wrapping_add(i1);
        };
    }

    if pie
        && count >= 16 + ((((dst as usize) >> 1) & 1) as u32)
        && !pie_overlap(dst, count, tba, cba, umask, vmask)
    {
        if ((dst as usize) & 2) != 0 {
            gd_pixel!();
            count -= 1;
        }
        let n = unsafe {
            gd_pie_run(
                dst, count, tba, cba, u, v, u_inc, v_inc, umask, vmask, c0, c1, i0, i1, dw, mask,
                bm,
            )
        };
        dst = unsafe { dst.add(n as usize) };
        u = u.wrapping_add((u_inc as u32).wrapping_mul(n));
        v = v.wrapping_add((v_inc as u32).wrapping_mul(n));
        c0 = c0.wrapping_add(i0.wrapping_mul(n));
        c1 = c1.wrapping_add(i1.wrapping_mul(n));
        count -= n;
        if count == 0 {
            return 1;
        }
    }

    while count > 0 {
        gd_pixel!();
        count -= 1;
    }
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_4bpp_gd(
    dst: *mut u16,
    count: u32,
    inn: *const Inner,
    dither: *const [i16; 4],
    y: i32,
    mask: u32,
) -> i32 {
    if !unsafe { PIE_CHECKED } {
        unsafe { unai_poly_check() };
    }
    unsafe { gd_span(dst, count, &*inn, dither, y, mask, -1, PIE_OK) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_4bpp_gb(
    dst: *mut u16,
    count: u32,
    inn: *const Inner,
    dither: *const [i16; 4],
    y: i32,
) -> i32 {
    if !unsafe { PIE_CHECKED } {
        unsafe { unai_poly_check() };
    }
    unsafe { gd_span(dst, count, &*inn, dither, y, 0, 0, GB_PIE) }
}

unsafe fn poly_gt(c: &mut UnaiPolyGtCmd, dither_words: *const u32, il: bool) {
    let inn = unsafe { &*c.inn };
    for y in 0..4 {
        c.dw[y] = unsafe { *dither_words.add(y) };
    }
    c.umask = (inn.mask & 0xff) >> 1;
    c.vmask = inn.mask >> 13;
    c.tex_end = (texel_row(c.vmask) + c.umask as usize) as u32;
    c.pie = ptr::null_mut();
    if il {
        c.drew = 0;
    }
    if !unsafe { PIE_CHECKED } {
        unsafe { unai_poly_check() };
    }
    if unsafe { PIE_OK } {
        let st = unsafe { &mut *(&raw mut GD_ST) };
        if unsafe { st.row[ROW_MASK].as_ptr().cast::<u32>().read() } != 0 {
            row_words(&mut st.row[ROW_MASK], 0, 0);
        }
        st.tba = inn.texture.cast();
        st.cba = inn.clut;
        st.umask = c.umask;
        st.vmask = c.vmask;
        c.pie = (&raw mut GD_ST).cast();
        c.pie_k = if unsafe { pcsx_gpu_approx } != 0 {
            unai_poly_4bpp_gd_esp_pie_k_a2 as *const c_void
        } else {
            unai_poly_4bpp_gd_esp_pie_k as *const c_void
        };
    }
    if il {
        unsafe { unai_poly_gt_rv_il(c) };
    } else {
        unsafe { unai_poly_gt_rv(c) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_gt(c: *mut UnaiPolyGtCmd, dither_words: *const u32) {
    unsafe {
        poly_gt(&mut *c, dither_words, false);
        rv32rec_gte_pie_used();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_gt_il(c: *mut UnaiPolyGtCmd, dither_words: *const u32) {
    unsafe {
        poly_gt(&mut *c, dither_words, true);
        rv32rec_gte_pie_used();
    }
}

// Boot-time PIE kernel self-checks
const CHECK_ROW: usize = 2048;
const CHECK_TEX: usize = 4 * CHECK_ROW;
const CHECK_PIXELS: usize = 104;

unsafe fn pie_cfg_check_begin(m: u32) -> u32 {
    let cfg = unsafe { pie_cfg_read() };
    unsafe { pie_cfg_write((cfg & !PIE_CFG_VXRM) | ((m & 7) << 4)) };
    cfg
}

unsafe fn pie_cfg_check_end(cfg: u32, m: u32) -> bool {
    let now = unsafe { pie_cfg_read() };
    unsafe { pie_cfg_write(cfg) };
    ((now ^ ((cfg & !PIE_CFG_VXRM) | ((m & 7) << 4))) & PIE_CFG_WRITABLE) == 0
}

fn next_rng(seed: &mut u32) -> u32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    *seed
}

fn gen_light(seed: &mut u32, n: u32, count: u32, hi: u32) -> (u32, i32) {
    let a = if n < 4 {
        if (n & 1) != 0 { hi } else { 0 }
    } else {
        next_rng(seed) % (hi + 1)
    };
    let b = if n < 4 {
        if (n & 2) != 0 { hi } else { 0 }
    } else {
        next_rng(seed) % (hi + 1)
    };
    let s = if count > 1 {
        (b as i32 - a as i32) / (count - 1) as i32
    } else {
        (next_rng(seed) % 512) as i32 - 256
    };
    (a, s)
}

unsafe fn check_spans_match(spans: u32, bm: i32, mut seed: u32) -> bool {
    let mut tex = Box::<[u8; CHECK_TEX]>::new_uninit();
    let tex_slice = unsafe {
        let p = tex.as_mut_ptr().cast::<u8>();
        for i in 0..CHECK_TEX {
            p.add(i).write(next_rng(&mut seed) as u8);
        }
        tex.assume_init()
    };
    const LEVELS: [i16; 8] = [-64, -48, -32, -16, 0, 16, 32, 48];
    let mut clut = [0u16; 16];
    let mut dither = [[0i16; 4]; 4];
    let mut c_out = [0u16; CHECK_PIXELS + 8];
    let mut pie_out = [0u16; CHECK_PIXELS + 8];
    let mut drawn = 0u32;

    for n in 0..spans {
        let count = if n < 8 {
            64 + n
        } else if n < 16 {
            16 + (n & 1)
        } else {
            1 + next_rng(&mut seed) % (CHECK_PIXELS as u32 - 8)
        };
        let off = (next_rng(&mut seed) & 3) as usize;
        let mask = if bm >= 0 {
            let _ = next_rng(&mut seed);
            0
        } else {
            next_rng(&mut seed) & 0x8000
        };
        for i in 0..16 {
            clut[i] = if n < 8 {
                if (n & 4) != 0 { 0xffff } else { 0x7fff }
            } else {
                (next_rng(&mut seed) | 1) as u16
            };
        }
        if n >= 16 && (n & 7) == 0 {
            clut[(next_rng(&mut seed) & 15) as usize] = 0;
        }
        for y in 0..4 {
            for x in 0..4 {
                dither[y][x] = if n < 8 {
                    LEVELS[if (n & 1) != 0 { 7 } else { 0 }]
                } else {
                    LEVELS[(next_rng(&mut seed) & 7) as usize]
                };
            }
        }
        let hi = if bm >= 0 { 0xffff } else { 0x82ff };
        let (cr, sr) = gen_light(&mut seed, n, count, hi);
        let (cg, sg) = gen_light(&mut seed, n, count, hi);
        let (cb, sb) = gen_light(&mut seed, n, count, hi);
        let mut inn: Inner = unsafe { core::mem::zeroed() };
        inn.texture = tex_slice.as_ptr().cast_mut().cast();
        inn.clut = clut.as_mut_ptr();
        inn.uv[0] = next_rng(&mut seed);
        inn.uv[1] = next_rng(&mut seed) & 0xfffff;
        inn.increments[0] = (next_rng(&mut seed) % 8192) as i32 - 4096;
        inn.increments[1] = (next_rng(&mut seed) % 2048) as i32 - 1024;
        inn.mask = (0x1800u32 << 13) | (0x3f << 1) | 1;
        inn.gouraud[0] = u64::from(cr | (cg << 16)) | (u64::from(cb) << 32);
        let i0 = u32::from(sr as u16) | ((sg.wrapping_sub(i32::from(sr < 0)) as u32) << 16);
        inn.gouraud[1] = u64::from(i0) | (u64::from(sb as u16) << 32);

        for i in 0..c_out.len() {
            let v = 0xa5a5u16.wrapping_add(i as u16);
            c_out[i] = v;
            pie_out[i] = v;
        }
        let c_done = unsafe {
            gd_span(
                c_out.as_mut_ptr().add(4 + off),
                count,
                &inn,
                dither.as_ptr(),
                (n & 3) as i32,
                mask,
                bm,
                false,
            )
        };
        let cfg = unsafe { pie_cfg_check_begin(n % 8) };
        let pie_done = unsafe {
            gd_span(
                pie_out.as_mut_ptr().add(4 + off),
                count,
                &inn,
                dither.as_ptr(),
                (n & 3) as i32,
                mask,
                bm,
                true,
            )
        };
        let kept = unsafe { pie_cfg_check_end(cfg, n % 8) };
        drawn += c_done as u32;
        if !kept || c_done != pie_done || c_out != pie_out {
            log::error!("unai_poly: PIE span check failed (bm={bm}, span={n})");
            return false;
        }
    }
    drawn >= spans / 2
}

unsafe fn check_gspans_match(spans: u32, mut seed: u32) -> bool {
    const LEVELS: [i16; 8] = [-64, -48, -32, -16, 0, 16, 32, 48];
    let mut dither = [[0i16; 4]; 4];
    let mut c_out = [0u16; CHECK_PIXELS + 8];
    let mut pie_out = [0u16; CHECK_PIXELS + 8];

    for n in 0..spans {
        let count = 24 + next_rng(&mut seed) % (CHECK_PIXELS as u32 - 24);
        let off = (next_rng(&mut seed) & 3) as usize;
        let mask = next_rng(&mut seed) & 0x8000;
        for y in 0..4 {
            for x in 0..4 {
                dither[y][x] = LEVELS[(next_rng(&mut seed) & 7) as usize];
            }
        }
        let mut c = [0u32; 3];
        let mut s = [0i32; 3];
        for k in 0..3 {
            let a = if n < 4 {
                if (n & 1) != 0 { 64767 } else { 1024 }
            } else {
                1024 + next_rng(&mut seed) % 63744
            };
            let b = if n < 4 {
                if (n & 2) != 0 { 64767 } else { 1024 }
            } else {
                1024 + next_rng(&mut seed) % 63744
            };
            c[k] = a;
            s[k] = (b as i32 - a as i32) / (count - 1) as i32;
        }
        let mut inn: Inner = unsafe { core::mem::zeroed() };
        inn.gouraud[0] = u64::from(c[0] | (c[1] << 16)) | (u64::from(c[2]) << 32);
        let i0 = u32::from(s[0] as u16) | ((s[1].wrapping_sub(i32::from(s[0] < 0)) as u32) << 16);
        inn.gouraud[1] = u64::from(i0) | (u64::from(s[2] as u16) << 32);

        for i in 0..c_out.len() {
            let v = 0xa5a5u16.wrapping_add(i as u16);
            c_out[i] = v;
            pie_out[i] = v;
        }
        unsafe { PIE_OK = false };
        let c_done = unsafe {
            unai_poly_gouraud_d(
                c_out.as_mut_ptr().add(4 + off),
                count,
                &inn,
                dither.as_ptr(),
                (n & 3) as i32,
                mask,
            )
        };
        unsafe { PIE_OK = true };
        let cfg = unsafe { pie_cfg_check_begin(n % 8) };
        let pie_done = unsafe {
            unai_poly_gouraud_d(
                pie_out.as_mut_ptr().add(4 + off),
                count,
                &inn,
                dither.as_ptr(),
                (n & 3) as i32,
                mask,
            )
        };
        let kept = unsafe { pie_cfg_check_end(cfg, n % 8) };
        unsafe { PIE_OK = false };
        if !kept || c_done == 0 || pie_done == 0 || c_out != pie_out {
            log::error!("unai_poly: PIE gouraud span check failed (span={n})");
            return false;
        }
    }
    true
}

unsafe fn lit8_check() -> bool {
    let mut a = [[0u16; 96]; 8];
    let mut b = [[0u16; 96]; 8];
    const BGRS: [u32; 7] = [0, 0x808080, 0xffffff, 0x01ff7f, 0x7f2a05, 0xfe0180, 0x404040];
    const NEEDS: [u32; 5] = [0xff, 0x33, 0xcc, 0x01, 0x80];
    for &bgr in &BGRS {
        for &need in &NEEDS {
            for r in 0..8 {
                a[r].fill(0x5555);
                b[r].fill(0x5555);
            }
            lit8_fill_c(&mut a, bgr, need);
            unsafe { lit8_fill_v(&mut b, bgr, need) };
            if a != b {
                log::error!("unai_poly: PIE lit8 check failed");
                return false;
            }
        }
    }
    true
}

unsafe fn fill_check() -> bool {
    let mut t = Box::new(LitTable::zeroed());
    const BGRS: [u32; 6] = [0, 0x808080, 0xffffff, 0x01ff7f, 0x7f2a05, 0xfe0180];
    const ROW_OFFS: [usize; 4] = [0, 16, 64, 80];
    let mut seed = 1u32;
    for &bgr in &BGRS {
        for start in [0usize, 32] {
            *t = LitTable::zeroed();
            for c in 0..16 {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                t.clut[c] = match c {
                    0 => 0,
                    1 => 0xffff,
                    2 => 0x8000,
                    3 => 0x7fff,
                    _ => (seed >> 16) as u16,
                };
            }
            t.bgr = bgr;
            unsafe { unai_poly_fill_half_call(&mut *t, start as i32) };
            if t.nfilled != 1 || t.filled[0] != (64 + start) as u8 {
                log::error!("unai_poly: PIE fill check failed (filled list)");
                return false;
            }
            for c in 0..16 {
                let s = u32::from(t.clut[c]);
                let r = ((s & 0x001f) * (t.bgr & 0xff)) as i32;
                let g = ((s & 0x03e0) * ((t.bgr >> 8) & 0xff)) as i32;
                let b = ((s & 0x7c00) * ((t.bgr >> 16) & 0xff)) as i32;
                for &ro in &ROW_OFFS {
                    let want = if s != 0 {
                        lit_color(s, r, g, b, start as i32 - 64 + ro as i32)
                    } else {
                        LIT_SKIP as i32
                    };
                    let got = t.e[start + ro + c];
                    let other = t.e[(32 - start) + ro + c];
                    if got != want || other != 0 {
                        log::error!("unai_poly: PIE fill check failed (mismatch)");
                        return false;
                    }
                }
            }
        }
    }
    true
}

unsafe fn packed_fill_check() -> bool {
    #[repr(C, align(16))]
    struct AlignedClut([u16; 16]);
    #[repr(C, align(16))]
    struct AlignedDst([i32; 16]);
    const BGRS: [u32; 6] = [0, 0x808080, 0xf8f8f8, 0x08f878, 0x782808, 0xf80880];
    let mut clut = AlignedClut([0; 16]);
    let mut dst = AlignedDst([0; 16]);
    let mut seed = 7u32;
    for (pass, &bgr) in BGRS.iter().enumerate() {
        for c in 0..16 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            clut.0[c] = if pass & 1 == 0 && c == 0 {
                0
            } else {
                let v = (seed >> 16) as u16;
                if v == 0 { 1 } else { v }
            };
        }
        let got_trans =
            unsafe { unai_poly_lit_fill_packed_pie(dst.0.as_mut_ptr(), clut.0.as_ptr(), bgr) }
                != 0;
        let lr = bgr & 0xff;
        let lg = (bgr >> 8) & 0xff;
        let lb = (bgr >> 16) & 0xff;
        let mut want_trans = false;
        for c in 0..16 {
            let s = u32::from(clut.0[c]);
            let want = if s == 0 {
                want_trans = true;
                LIT_SKIP as i32
            } else {
                let r = (((s & 0x001f) * lr) >> 7).min(31);
                let g = ((((s >> 5) & 0x001f) * lg) >> 7).min(31);
                let b = ((((s >> 10) & 0x001f) * lb) >> 7).min(31);
                let col = r | (g << 5) | (b << 10) | (s & 0x8000);
                (col | (col << 16)) as i32
            };
            if dst.0[c] != want {
                log::error!("unai_poly: PIE packed fill check failed");
                return false;
            }
        }
        if got_trans != want_trans {
            log::error!("unai_poly: PIE packed fill trans check failed");
            return false;
        }
    }
    true
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_poly_check() -> i32 {
    unsafe { PIE_CHECKED = true };
    let saved_approx = unsafe { pcsx_gpu_approx };
    unsafe { pcsx_gpu_approx = 0 };
    pie_rows();
    let ok = unsafe { check_spans_match(64, -1, 1) && check_gspans_match(64, 1) };
    unsafe {
        let lit8 = ok && lit8_check();
        let gb = ok && check_spans_match(64, 0, 7);
        let fill = i32::from(ok && fill_check());
        let packed = ok && packed_fill_check();
        LIT8_PIE = lit8;
        GB_PIE = gb;
        PACKED_PIE = packed;
        PIE_OK = ok;
        unai_poly_fill_pie = fill;
        pcsx_gpu_approx = saved_approx;
        log::info!(
            "unai_poly: PIE checks ok={} lit8={} gb={} fill={} packed={}",
            ok,
            lit8,
            gb,
            fill,
            packed
        );
    }
    i32::from(ok)
}
