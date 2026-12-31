// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Midworld Kim

//! Fast 4 bpp and 8 bpp Unai sprite spans without lighting, blending, or mask
//! bits (`unai/unai_sprite.c`).

use core::ptr;

const UNAI_ROW_BYTES: usize = 2112;
const ROW: isize = (UNAI_ROW_BYTES / 2) as isize;

const PAL_SLOTS: usize = 4;

#[repr(C)]
struct PaletteCache {
    pair: [u32; 256],
    mask: [u8; 256],
    clut: [u16; 16],
    cba: *const u16,
    valid: i32,
}

impl PaletteCache {
    const fn zeroed() -> Self {
        Self {
            pair: [0; 256],
            mask: [0; 256],
            clut: [0; 16],
            cba: ptr::null(),
            valid: 0,
        }
    }
}

#[unsafe(link_section = ".bss.psram")]
static mut PALETTES: [PaletteCache; PAL_SLOTS] = [const { PaletteCache::zeroed() }; PAL_SLOTS];

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_sprite_invalidate() {
    for p in unsafe { &mut *(&raw mut PALETTES) } {
        p.valid = 0;
    }
}

#[inline(never)]
unsafe fn fill_palette(pal: &mut PaletteCache, clut: *const u16, cba: *const u16) {
    let mut lo = [0u32; 16];
    let mut lo_mask = [0u32; 4];

    unsafe { ptr::copy_nonoverlapping(clut, pal.clut.as_mut_ptr(), 16) };
    for i in 0..16 {
        lo[i] = u32::from(pal.clut[i]);
    }
    for i in 0..4 {
        lo_mask[i] = u32::from(pal.clut[4 * i] != 0)
            | (u32::from(pal.clut[4 * i + 1] != 0) << 8)
            | (u32::from(pal.clut[4 * i + 2] != 0) << 16)
            | (u32::from(pal.clut[4 * i + 3] != 0) << 24);
    }
    for hi in 0..16 {
        let upper = u32::from(pal.clut[hi]) << 16;
        let mask = if pal.clut[hi] != 0 { 0x0202_0202 } else { 0 };
        let base = hi * 16;
        for i in 0..16 {
            pal.pair[base + i] = lo[i] | upper;
        }
        let m_ptr = pal.mask.as_mut_ptr().wrapping_add(base).cast::<u32>();
        for i in 0..4 {
            unsafe { m_ptr.add(i).write_unaligned(lo_mask[i] | mask) };
        }
    }
    pal.cba = cba;
    pal.valid = 1;
}

unsafe fn pair_palette(clut: *const u16, cba: *const u16) -> &'static PaletteCache {
    let slot = ((cba as usize) >> 5) & (PAL_SLOTS - 1);
    let pal = unsafe { &mut (*(&raw mut PALETTES))[slot] };
    if pal.valid != 0 && pal.cba == cba {
        return pal;
    }
    let same = pal.valid != 0
        && (0..16).all(|i| pal.clut[i] == unsafe { *clut.add(i) });
    if !same {
        unsafe { fill_palette(pal, clut, cba) };
    } else {
        pal.cba = cba;
    }
    pal
}

#[inline(always)]
unsafe fn put_pair(d: *mut u16, pair: u32, mask: u8) {
    if mask == 3 {
        unsafe { d.cast::<u32>().write(pair) };
    } else {
        if (mask & 1) != 0 {
            unsafe { *d = pair as u16 };
        }
        if (mask & 2) != 0 {
            unsafe { *d.add(1) = (pair >> 16) as u16 };
        }
    }
}

#[inline(always)]
fn unmasked(lo: u32, hi: u32, mask: u32) -> bool {
    let diff = lo ^ hi;
    let spread = if diff != 0 {
        (2u32 << (31 - diff.leading_zeros())).wrapping_sub(1)
    } else {
        0
    };
    ((hi | spread) & !mask) == 0
}

#[inline(always)]
fn meet(
    r0: i32,
    r1: i32,
    b0: i32,
    b1: i32,
    s0: i32,
    s1: i32,
    c0: i32,
    c1: i32,
) -> bool {
    r0 < s1 && s0 < r1 && b0 < c1 && c0 < b1
}

#[inline(always)]
unsafe fn put2(d: *mut u16, c0: u16, c1: u16) {
    if c0 != 0 && c1 != 0 {
        unsafe { d.cast::<u32>().write(u32::from(c0) | (u32::from(c1) << 16)) };
    } else {
        if c0 != 0 {
            unsafe { *d = c0 };
        }
        if c1 != 0 {
            unsafe { *d.add(1) = c1 };
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unai_sprite_fast(
    vram: *mut u16,
    mut dst: *mut u16,
    count: u32,
    tba: *const u8,
    cba: *const u16,
    u: u32,
    mut v: u32,
    mut y0: i32,
    y1: i32,
    ilace: u32,
    mask_v00u: u32,
    bpp: i32,
) -> i32 {
    let rows = y1 - y0;
    let u1 = u.wrapping_add(count).wrapping_sub(1);
    let v1 = v.wrapping_add(rows as u32).wrapping_sub(1);
    if !unmasked(u, u1, mask_v00u & 0xff) || !unmasked(v, v1, mask_v00u >> 24) {
        return 0;
    }

    let doff = unsafe { dst.offset_from(vram) } as u32;
    let dr = (doff / ROW as u32) as i32;
    let db = ((doff % ROW as u32) * 2) as i32;
    let toff = unsafe { tba.cast::<u16>().offset_from(vram) } as u32;
    let tr = (toff / ROW as u32) as i32 + v as i32;
    let coff = unsafe { cba.offset_from(vram) } as u32;
    let cr = (coff / ROW as u32) as i32;
    let cb = ((coff % ROW as u32) * 2) as i32;

    let tb0 = ((toff % ROW as u32) * 2) as i32 + if bpp == 4 { (u / 2) as i32 } else { u as i32 };
    let tb1 =
        ((toff % ROW as u32) * 2) as i32 + if bpp == 4 { (u1 / 2) as i32 } else { u1 as i32 } + 1;
    let clut_bytes = if bpp == 4 { 32 } else { 512 };

    if tb1 > 2048
        || cb + clut_bytes > 2048
        || meet(dr, dr + rows, db, db + 2 * count as i32, tr, tr + rows, tb0, tb1)
        || meet(dr, dr + rows, db, db + 2 * count as i32, cr, cr + 1, cb, cb + clut_bytes)
    {
        return 0;
    }

    let mut clut = [0u16; 16];
    let pal = if bpp == 4 {
        unsafe { ptr::copy_nonoverlapping(cba, clut.as_mut_ptr(), 16) };
        if count >= 4 + (u & 1) && ((dst as usize + 2 * (u & 1) as usize) & 2) == 0 {
            Some(unsafe { pair_palette(clut.as_ptr(), cba) })
        } else {
            None
        }
    } else {
        None
    };

    let y_step = if ilace == 1 {
        if (y0 & 1) != 0 {
            y0 += 1;
            dst = unsafe { dst.offset(ROW) };
            v = v.wrapping_add(1);
        }
        2
    } else {
        1
    };
    let dst_step = ROW * y_step as isize;
    while y0 < y1 {
        if ilace <= 1 || ((y0 as u32) & ilace) == 0 {
            let mut t = unsafe { tba.add(v as usize * UNAI_ROW_BYTES) };
            let mut d = dst;
            let mut n = count;

            if bpp == 8 {
                t = unsafe { t.add(u as usize) };
                if ((d as usize) & 2) != 0 {
                    let c = unsafe { *cba.add(*t as usize) };
                    t = unsafe { t.add(1) };
                    if c != 0 {
                        unsafe { *d = c };
                    }
                    d = unsafe { d.add(1) };
                    n -= 1;
                }
                while n >= 4 {
                    let w = unsafe { t.cast::<u32>().read_unaligned() };
                    let c0 = unsafe { *cba.add((w & 0xff) as usize) };
                    let c1 = unsafe { *cba.add(((w >> 8) & 0xff) as usize) };
                    let c2 = unsafe { *cba.add(((w >> 16) & 0xff) as usize) };
                    let c3 = unsafe { *cba.add((w >> 24) as usize) };
                    unsafe {
                        put2(d, c0, c1);
                        put2(d.add(2), c2, c3);
                    }
                    n -= 4;
                    d = unsafe { d.add(4) };
                    t = unsafe { t.add(4) };
                }
                while n >= 2 {
                    let c0 = unsafe { *cba.add(*t as usize) };
                    let c1 = unsafe { *cba.add(*t.add(1) as usize) };
                    unsafe { put2(d, c0, c1) };
                    n -= 2;
                    d = unsafe { d.add(2) };
                    t = unsafe { t.add(2) };
                }
                if n != 0 {
                    let c = unsafe { *cba.add(*t as usize) };
                    if c != 0 {
                        unsafe { *d = c };
                    }
                }
            } else {
                t = unsafe { t.add((u / 2) as usize) };
                if (u & 1) != 0 {
                    let c = clut[(unsafe { *t } >> 4) as usize];
                    t = unsafe { t.add(1) };
                    if c != 0 {
                        unsafe { *d = c };
                    }
                    d = unsafe { d.add(1) };
                    n -= 1;
                }
                if let Some(pal) = pal {
                    while n >= 4 {
                        let b0 = unsafe { *t } as usize;
                        let b1 = unsafe { *t.add(1) } as usize;
                        let p0 = pal.pair[b0];
                        let p1 = pal.pair[b1];
                        let m0 = pal.mask[b0];
                        let m1 = pal.mask[b1];
                        if (m0 & m1) == 3 {
                            unsafe {
                                d.cast::<u32>().write(p0);
                                d.cast::<u32>().add(1).write(p1);
                            }
                        } else {
                            unsafe {
                                put_pair(d, p0, m0);
                                put_pair(d.add(2), p1, m1);
                            }
                        }
                        n -= 4;
                        d = unsafe { d.add(4) };
                        t = unsafe { t.add(2) };
                    }
                    if n >= 2 {
                        let b = unsafe { *t };
                        unsafe { put2(d, clut[(b & 15) as usize], clut[(b >> 4) as usize]) };
                        n -= 2;
                        d = unsafe { d.add(2) };
                        t = unsafe { t.add(1) };
                    }
                } else {
                    while n >= 2 {
                        let b = unsafe { *t };
                        let c0 = clut[(b & 15) as usize];
                        let c1 = clut[(b >> 4) as usize];
                        if c0 != 0 {
                            unsafe { *d = c0 };
                        }
                        if c1 != 0 {
                            unsafe { *d.add(1) = c1 };
                        }
                        n -= 2;
                        d = unsafe { d.add(2) };
                        t = unsafe { t.add(1) };
                    }
                }
                if n != 0 {
                    let c = clut[(unsafe { *t } & 15) as usize];
                    if c != 0 {
                        unsafe { *d = c };
                    }
                }
            }
        }
        y0 += y_step;
        dst = unsafe { dst.offset(dst_step) };
        v = v.wrapping_add(y_step as u32);
    }
    1
}
