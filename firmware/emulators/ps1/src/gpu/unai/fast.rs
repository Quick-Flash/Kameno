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
    fn unai_poly_ft(cmd: *mut Flat, inner: *mut Inner, dither: Dither) -> i32;
    fn unai_poly_ft_il(cmd: *mut Flat, inner: *mut Inner, dither: Dither) -> i32;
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
    fn unai_poly_8bpp_ld_rows(rows: *const Rows, inner: *const Inner, dither: Dither) -> i32;
    fn unai_poly_fill(dst: *mut u16, count: u32, color: u32);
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

pub(super) fn begin(state: &mut Unai, cf: u32, quad: bool, shaded: bool) -> bool {
    unsafe { unai_poly_checked = 0 };
    if (state.gp1 & 15) * 64 + u32::from(state.window[0] >> 2) > 960 || state.clut_x > 1008 {
        return false;
    }
    let inner = &raw mut state.inner;
    let il = state.field.track != 0;
    let phase = u32::from(state.inner.phase);
    let skip = u32::from(state.inner.skip);
    let words = state.packet.as_ptr();
    let area = state.area.map(i32::from);
    let offset = state.offset.map(i32::from);
    let quad = i32::from(quad);
    let done = unsafe {
        if cf == 0x2a1 {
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
                phase,
                ..core::mem::zeroed()
            };
            if il {
                unai_poly_gt_il(&mut cmd, state.dither32.as_ptr());
            } else {
                unai_poly_gt(&mut cmd, state.dither32.as_ptr());
            }
            1 + i32::from(cmd.drew != 0)
        } else {
            let kind = match cf {
                0x221 => 0,
                0x20 | 0x220 => 1,
                0x22 | 0x222 => 2,
                _ => return false,
            };
            let mut cmd = Flat {
                words,
                quad,
                vram: state.vram,
                clut_y: state.clut_y,
                area,
                offset,
                skip,
                stride: if shaded { 12 } else { 8 },
                kind,
                phase,
                ..core::mem::zeroed()
            };
            let dither = state.dither16.as_ptr();
            if il {
                unai_poly_ft_il(&mut cmd, inner, dither)
            } else {
                unai_poly_ft(&mut cmd, inner, dither)
            }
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
    if il && cf != 0x221 {
        return false;
    }
    if cf != 0x241 && (start..end).contains(&state.clut_y) {
        if matches!(cf, 0x223 | 0x233) {
            unsafe { unai_poly_checked = 0 };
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
    let dither = state.dither16.as_ptr();
    let done = unsafe {
        match cf {
            0x221 if il => unai_poly_4bpp_ld_rows_il(&rows, inner, dither),
            0x221 => unai_poly_4bpp_ld_rows(&rows, inner, dither),
            0x223 | 0x22b | 0x233 | 0x23b => {
                unai_poly_4bpp_lb_rows(&rows, inner, dither, (cf >> 3 & 3) as i32)
            }
            0x241 => unai_poly_8bpp_ld_rows(&rows, inner, dither),
            _ => return false,
        }
    };
    if il && done > 1 && state.field.lines != 0 {
        state.field.last = state.inner.phase;
    }
    done != 0
}

pub(super) fn span(state: &Unai, cf: u32, dst: *mut u16, count: u32, y: i32) -> bool {
    let mask = (cf & 256) << 7;
    let inner = &state.inner;
    let dither = state.dither16.as_ptr();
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
        if cf & 0x2ff == 0x281 {
            return unai_poly_gouraud_d(dst, count, inner, dither, y, mask) != 0;
        }
        if cf & 0x2ff == 0x2a1 {
            return unai_poly_4bpp_gd(dst, count, inner, dither, y, mask) != 0;
        }
        if cf == 0x2a3 {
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
