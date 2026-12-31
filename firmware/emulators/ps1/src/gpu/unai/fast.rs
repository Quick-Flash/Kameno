// SPDX-License-Identifier: GPL-3.0-or-later

//! ESP32-P4 span and row accelerators. Layouts match unai/unai_poly.h.

use super::{Inner, Unai, VRAM_STRIDE, Vertex};
use core::ffi::c_void;

type Dither = *const [i16; 4];

#[repr(C)]
struct Flat {
    words: *const u32,
    quad: i32,
    vram: *mut u16,
    clut_y: i32,
    area: [i32; 4],
    offset: [i32; 2],
    skip: u32,
    texture: *const u8,
    masks: [u32; 2],
    rows: *const *mut i32,
    lit: *mut c_void,
    inner: *mut Inner,
    stride: u32,
    dither: Dither,
    kind: i32,
    phase: u32,
    drew: i32,
}

#[repr(C)]
struct Gouraud {
    words: *const u32,
    quad: i32,
    vram: *mut u16,
    area: [i32; 4],
    offset: [i32; 2],
    skip: u32,
    inner: *mut Inner,
    dither: [u32; 4],
    pie: *mut c_void,
    masks: [u32; 2],
    tex_end: u32,
    phase: u32,
    drew: i32,
    pie_k: *const c_void,
}

#[repr(C)]
struct Rows {
    base: *mut u16,
    y: i32,
    count: i32,
    x: i32,
    dx: i32,
    right: i32,
    dright: i32,
    u: i32,
    du: i32,
    v: i32,
    dv: i32,
    xmin: i32,
    xmax: i32,
    skip: u32,
    phase: u32,
}

unsafe extern "C" {
    static mut unai_poly_checked: i32;
    pub(super) fn unai_sprite_fast(
        vram: *mut u16,
        dst: *mut u16,
        count: u32,
        texture: *const u8,
        clut: *const u16,
        u: u32,
        v: u32,
        y0: i32,
        y1: i32,
        skip: u32,
        mask: u32,
        bpp: i32,
    ) -> i32;
    fn unai_poly_gt(cmd: *mut Gouraud, dither: *const u32);
    fn unai_poly_gt_il(cmd: *mut Gouraud, dither: *const u32);
    fn unai_poly_4bpp_ld_rows(rows: *const Rows, inner: *const Inner, dither: Dither) -> i32;
    fn unai_poly_4bpp_ld_rows_il(rows: *const Rows, inner: *const Inner, dither: Dither) -> i32;
    fn unai_poly_4bpp_lb_rows(
        rows: *const Rows,
        inner: *const Inner,
        dither: Dither,
        mode: i32,
    ) -> i32;
    fn unai_poly_4bpp_lb_rows_il(
        rows: *const Rows,
        inner: *const Inner,
        dither: Dither,
        mode: i32,
    ) -> i32;
    fn unai_poly_8bpp_fast_rows(
        rows: *const Rows,
        inner: *const Inner,
        il: i32,
        bgr: u32,
        blend_mode: i32,
    ) -> i32;
    pub(super) fn unai_poly_fill(dst: *mut u16, count: u32, color: u32);
    fn unai_poly_blend(dst: *mut u16, count: u32, color: u32, mode: i32, mask: u32) -> i32;
    fn unai_poly_gouraud_d(
        dst: *mut u16,
        count: u32,
        inner: *const Inner,
        dither: Dither,
        y: i32,
        mask: u32,
    ) -> i32;
    fn unai_poly_4bpp_gd(
        dst: *mut u16,
        count: u32,
        inner: *const Inner,
        dither: Dither,
        y: i32,
        mask: u32,
    ) -> i32;
    fn unai_poly_4bpp_gb(
        dst: *mut u16,
        count: u32,
        inner: *const Inner,
        dither: Dither,
        y: i32,
    ) -> i32;
    fn unai_poly_4bpp_ld(
        dst: *mut u16,
        count: u32,
        inner: *const Inner,
        dither: Dither,
        y: i32,
        mode: i32,
    ) -> i32;
}

static ZERO_DITHER32: [u32; 4] = [0; 4];

pub(super) fn begin(
    state: &mut Unai,
    cf: u32,
    quad: bool,
    shaded: bool,
    words: *const u32,
) -> bool {
    unsafe { unai_poly_checked = 0 };
    if (state.gp1 & 15) * 64 + u32::from(state.window[0] >> 2) > 960 || state.clut_x > 1008 {
        return false;
    }
    let inner = &raw mut state.inner;
    let il = state.field.track != 0;
    let phase = u32::from(state.inner.phase);
    let skip = u32::from(state.inner.skip);
    let area = state.area.map(i32::from);
    let offset = state.offset.map(i32::from);
    let quad = i32::from(quad);
    let done = unsafe {
        if cf == 0x2a1 || cf == 0x0a1 {
            if skip > 1 || state.inner.mask & 1 == 0 {
                return false;
            }
            let mut cmd = Gouraud {
                words,
                quad,
                vram: state.vram,
                area,
                offset,
                skip,
                inner,
                dither: [0; 4],
                pie: core::ptr::null_mut(),
                masks: [0; 2],
                tex_end: 0,
                phase,
                drew: 0,
                pie_k: core::ptr::null(),
            };
            let dither32 = if cf == 0x2a1 {
                state.dither32.as_ptr()
            } else {
                ZERO_DITHER32.as_ptr()
            };
            if il {
                unai_poly_gt_il(&mut cmd, dither32);
            } else {
                unai_poly_gt(&mut cmd, dither32);
            }
            1 + i32::from(cmd.drew != 0)
        } else {
            let kind = match cf {
                0x221 | 0x021 => 0,
                0x20 | 0x220 => 1,
                0x22 | 0x222 => 2,
                _ => return false,
            };
            let clut_overlaps_x =
                state.clut_x < area[2] && state.clut_x + 16 > area[0];
            let mut cmd = Flat {
                words,
                quad,
                vram: state.vram,
                clut_y: if clut_overlaps_x { state.clut_y } else { -1 },
                area,
                offset,
                skip,
                texture: core::ptr::null(),
                masks: [0; 2],
                rows: core::ptr::null(),
                lit: core::ptr::null_mut(),
                inner,
                stride: if shaded { 12 } else { 8 },
                dither: core::ptr::null(),
                kind,
                phase,
                drew: 0,
            };
            let dither = if cf & 512 != 0 {
                state.dither16.as_ptr()
            } else {
                ZERO_DITHER.as_ptr()
            };
            super::poly::poly_ft(
                &mut *(&raw mut cmd).cast::<super::poly::UnaiPolyFtCmd>(),
                inner,
                dither,
                il,
            )
        }
    };
    if il && done > 1 && state.field.lines != 0 {
        state.field.last = state.inner.phase;
    }
    done != 0
}

pub(super) fn rows(
    state: &mut Unai,
    cf: u32,
    start: i32,
    end: i32,
    edge: Vertex,
    delta: Vertex,
    right: i32,
    dright: i32,
) -> bool {
    let il = state.field.track != 0;
    let clut_w = if cf & 0x60 == 0x40 { 256 } else { 16 };
    if (start..end).contains(&state.clut_y)
        && state.clut_x < i32::from(state.area[2])
        && state.clut_x + clut_w > i32::from(state.area[0])
    {
        unsafe {
            unai_poly_checked = 0;
            super::unai_poly_lit8_invalidate();
        }
        return false;
    }
    let rows = Rows {
        base: state.vram.wrapping_add(start as usize * VRAM_STRIDE),
        y: start,
        count: end - start,
        x: edge[0],
        dx: delta[0],
        right,
        dright,
        u: edge[2],
        du: delta[2],
        v: edge[3],
        dv: delta[3],
        xmin: i32::from(state.area[0]),
        xmax: i32::from(state.area[2]),
        skip: u32::from(state.inner.skip),
        phase: u32::from(state.inner.phase),
    };
    let inner = &state.inner;
    let dither = if cf & 512 != 0 {
        state.dither16.as_ptr()
    } else {
        ZERO_DITHER.as_ptr()
    };
    let done = unsafe {
        match cf {
            0x221 | 0x021 if il => unai_poly_4bpp_ld_rows_il(&rows, inner, dither),
            0x221 | 0x021 => unai_poly_4bpp_ld_rows(&rows, inner, dither),
            0x223 | 0x22b | 0x233 | 0x23b | 0x023 | 0x02b | 0x033 | 0x03b => {
                let m = (cf >> 3 & 3) as i32;
                if il {
                    unai_poly_4bpp_lb_rows_il(&rows, inner, dither, m)
                } else {
                    unai_poly_4bpp_lb_rows(&rows, inner, dither, m)
                }
            }
            0x241 | 0x041 => {
                unai_poly_8bpp_fast_rows(&rows, inner, i32::from(il), inner.color & 0xffffff, -1)
            }
            0x240 | 0x040 => unai_poly_8bpp_fast_rows(&rows, inner, i32::from(il), 0x808080, -1),
            0x242 | 0x042 | 0x24a | 0x04a | 0x252 | 0x052 | 0x25a | 0x05a => {
                unai_poly_8bpp_fast_rows(
                    &rows,
                    inner,
                    i32::from(il),
                    0x808080,
                    (cf >> 3 & 3) as i32,
                )
            }
            0x243 | 0x043 | 0x24b | 0x04b | 0x253 | 0x053 | 0x25b | 0x05b => {
                unai_poly_8bpp_fast_rows(
                    &rows,
                    inner,
                    i32::from(il),
                    inner.color & 0xffffff,
                    (cf >> 3 & 3) as i32,
                )
            }
            _ => return false,
        }
    };
    if il && done > 1 && state.field.lines != 0 {
        state.field.last = state.inner.phase;
    }
    done != 0
}

static ZERO_DITHER: [[i16; 4]; 4] = [[0; 4]; 4];

pub(super) fn span(state: &Unai, cf: u32, dst: *mut u16, count: u32, y: i32) -> bool {
    let mask = (cf & 256) << 7;
    let inner = &state.inner;
    let dither = if cf & 512 != 0 {
        state.dither16.as_ptr()
    } else {
        ZERO_DITHER.as_ptr()
    };
    let color = u32::from(inner.pixel);
    let mode = (cf >> 3 & 3) as i32;
    unsafe {
        if cf & 255 == 0 {
            unai_poly_fill(dst, count, color | mask);
            return true;
        }
        if cf & 0xe7 == 2 {
            return unai_poly_blend(dst, count, color, mode, mask) != 0;
        }
        if cf & 0xff == 0x81 {
            return unai_poly_gouraud_d(dst, count, inner, dither, y, mask) != 0;
        }
        if cf & 0xff == 0xa1 {
            return unai_poly_4bpp_gd(dst, count, inner, dither, y, mask) != 0;
        }
        if cf == 0x2a3 || cf == 0x0a3 {
            return unai_poly_4bpp_gb(dst, count, inner, dither, y) != 0;
        }
        if cf & 0x3e5 == 0x221 && cf & 10 != 2 {
            return unai_poly_4bpp_ld(
                dst,
                count,
                inner,
                dither,
                y,
                if cf & 2 == 0 { -1 } else { mode },
            ) != 0;
        }
        false
    }
}
