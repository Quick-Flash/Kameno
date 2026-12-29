// SPDX-License-Identifier: GPL-3.0-or-later

//! Quad-to-sprite primitive simplification (replaces `plugins/gpulib/prim.c`).

use core::ffi::{c_int, c_void};

#[repr(C)]
#[derive(Clone, Copy)]
struct VertT {
    x: i16,
    y: i16,
    u: u8,
    v: u8,
    clut: i16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VertGt {
    rgb: u32,
    t: VertT,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct QuadT {
    rgb_c: u32,
    v: [VertT; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Sprite {
    rgb_c: u32,
    x: i16,
    y: i16,
    u: u8,
    v: u8,
    clut: i16,
    w: i16,
    h: i16,
}

#[inline(never)]
unsafe fn simplify_quad_t(
    simplified: *mut c_void,
    v: &VertT,
    xd: i32,
    ud: i32,
    yd: i32,
    vd: i32,
    mut rgb_c: u32,
    clut: i16,
) -> c_int {
    let s = simplified.cast::<Sprite>();
    let mut ret: usize = 1;
    rgb_c &= 0x03ff_ffff;
    rgb_c |= 0x6400_0000;
    let xd = xd.abs();
    let ud = ud.abs();

    // SAFETY: caller provides room for up to 4 Sprite structs.
    unsafe {
        (*s).rgb_c = rgb_c;
        (*s).x = v.x;
        (*s).y = v.y;
        (*s).u = v.u;
        (*s).v = v.v;
        (*s).clut = clut;
        (*s).w = xd as i16;
        (*s).h = yd as i16;

        if xd != ud {
            let mid = xd / 2;
            (*s).w = mid as i16;
            let s1 = s.add(1);
            (*s1).rgb_c = rgb_c;
            (*s1).x = (*s).x.wrapping_add(mid as i16);
            (*s1).y = (*s).y;
            (*s1).u = (*s).u.wrapping_add((mid + ud - xd) as u8);
            (*s1).v = (*s).v;
            (*s1).clut = clut;
            (*s1).w = (xd - mid) as i16;
            (*s1).h = (*s).h;
            ret = 2;
        }
        if yd != vd {
            let mid = yd / 2;
            let y = (*s).y;
            core::ptr::copy_nonoverlapping(s, s.add(ret), ret);
            for i in 0..ret {
                (*s.add(i)).h = mid as i16;
                (*s.add(ret + i)).y = y.wrapping_add(mid as i16);
                (*s.add(ret + i)).h = (yd - mid) as i16;
                (*s.add(ret + i)).v = (*s).v.wrapping_add((mid + vd - yd) as u8);
            }
            ret *= 2;
        }
    }
    ret as c_int
}

#[inline(never)]
unsafe fn prim_try_simplify_quad_t2(
    simplified: *mut c_void,
    v: &[VertT; 4],
    rgb_c: u32,
) -> c_int {
    let yd = i32::from(v[2].y) - i32::from(v[0].y);
    if yd < 0 {
        return 0;
    }
    let xd = i32::from(v[1].x) - i32::from(v[0].x);
    let ud = i32::from(v[1].u) - i32::from(v[0].u);
    let vd = i32::from(v[2].v) - i32::from(v[0].v);
    if (xd - ud).abs() > 1 || (yd - vd).abs() > 1 {
        return 0;
    }
    let anchor = if xd < 0 { &v[1] } else { &v[0] };
    // SAFETY: forwarded from FFI caller.
    unsafe { simplify_quad_t(simplified, anchor, xd, ud, yd, vd, rgb_c, v[0].clut) }
}

#[inline(never)]
unsafe fn prim_try_simplify_quad_gt2(simplified: *mut c_void, v: &[VertGt; 4]) -> c_int {
    let yd = i32::from(v[2].t.y) - i32::from(v[0].t.y);
    if yd < 0 {
        return 0;
    }
    let xd = i32::from(v[1].t.x) - i32::from(v[0].t.x);
    let ud = i32::from(v[1].t.u) - i32::from(v[0].t.u);
    let vd = i32::from(v[2].t.v) - i32::from(v[0].t.v);
    if (xd - ud).abs() > 1 || (yd - vd).abs() > 1 {
        return 0;
    }
    if (v[0].rgb & (1 << 24)) == 0 {
        let rgb0 = v[0].rgb;
        let xor = (rgb0 ^ v[1].rgb) | (rgb0 ^ v[2].rgb) | (rgb0 ^ v[3].rgb);
        if (xor & 0x00f8_f8f8) != 0 {
            return 0;
        }
    }
    let anchor = if xd < 0 { &v[1].t } else { &v[0].t };
    // SAFETY: forwarded from FFI caller.
    unsafe { simplify_quad_t(simplified, anchor, xd, ud, yd, vd, v[0].rgb, v[0].t.clut) }
}

/// 2c-2f: textured quad -> 1, 2, or 4 sprites.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prim_try_simplify_quad_t(
    simplified: *mut c_void,
    prim_: *const c_void,
) -> c_int {
    // SAFETY: caller passes a valid QuadT packet.
    let prim = unsafe { &*prim_.cast::<QuadT>() };
    let v = &prim.v;
    if v[0].y != v[1].y || v[0].x != v[2].x || v[2].y != v[3].y || v[1].x != v[3].x {
        return 0;
    }
    if v[0].v != v[1].v || v[0].u != v[2].u || v[2].v != v[3].v || v[1].u != v[3].u {
        return 0;
    }
    unsafe { prim_try_simplify_quad_t2(simplified, v, prim.rgb_c) }
}

/// 3c-3f: gouraud textured quad -> 1, 2, or 4 sprites.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prim_try_simplify_quad_gt(
    simplified: *mut c_void,
    prim: *const c_void,
) -> c_int {
    // SAFETY: caller passes a valid [VertGt; 4] packet.
    let v = unsafe { &*prim.cast::<[VertGt; 4]>() };
    if v[0].t.y != v[1].t.y
        || v[0].t.x != v[2].t.x
        || v[2].t.y != v[3].t.y
        || v[1].t.x != v[3].t.x
    {
        return 0;
    }
    if v[0].t.v != v[1].t.v
        || v[0].t.u != v[2].t.u
        || v[2].t.v != v[3].t.v
        || v[1].t.u != v[3].t.u
    {
        return 0;
    }
    unsafe { prim_try_simplify_quad_gt2(simplified, v) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simplify_axis_aligned_quad_t() {
        let q = QuadT {
            rgb_c: 0x2c_808080,
            v: [
                VertT { x: 10, y: 20, u: 0, v: 0, clut: 42 },
                VertT { x: 26, y: 20, u: 16, v: 0, clut: 0 },
                VertT { x: 10, y: 36, u: 0, v: 16, clut: 0 },
                VertT { x: 26, y: 36, u: 16, v: 16, clut: 0 },
            ],
        };
        let mut out = [Sprite {
            rgb_c: 0,
            x: 0,
            y: 0,
            u: 0,
            v: 0,
            clut: 0,
            w: 0,
            h: 0,
        }; 4];
        let n = unsafe {
            prim_try_simplify_quad_t(out.as_mut_ptr().cast(), (&raw const q).cast())
        };
        assert_eq!(n, 1);
        assert_eq!(out[0].rgb_c, 0x64_808080);
        assert_eq!((out[0].x, out[0].y, out[0].w, out[0].h), (10, 20, 16, 16));
        assert_eq!((out[0].u, out[0].v, out[0].clut), (0, 0, 42));
    }
}
