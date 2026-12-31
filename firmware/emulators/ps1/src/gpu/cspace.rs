// SPDX-License-Identifier: GPL-3.0-or-later

//! BGR555 to RGB565 conversion (replaces `cspace/cspace_rgb565.c`).

use core::ffi::{c_int, c_void};

#[inline(always)]
const fn to_rgb565(p: u32) -> u32 {
    ((p & 0x001f_001f) << 11) | ((p & 0x03e0_03e0) << 1) | ((p >> 10) & 0x001f_001f)
}

#[cfg(target_os = "none")]
mod pie {
    use super::to_rgb565;
    use core::ffi::{c_int, c_void};
    use core::sync::atomic::{AtomicI8, Ordering};

    const PIE_CFG_VXRM: u32 = 0xf0;
    const PIE_CFG_WRITABLE: u32 = 0x1f3;

    unsafe extern "C" {
        fn bgr555_to_rgb565_esp_pie(dst: *mut c_void, src: *const c_void, pixels: c_int);
        fn bgr555_to_rgb565_esp_pie_u(dst: *mut c_void, src: *const c_void, pixels: c_int);
        fn pie_cfg_read() -> u32;
        fn pie_cfg_write(v: u32);
        fn kameno_mdec_pie_used();
    }

    #[inline(always)]
    unsafe fn pie_cfg_check_begin(m: u32) -> u32 {
        let cfg = unsafe { pie_cfg_read() };
        unsafe { pie_cfg_write((cfg & !PIE_CFG_VXRM) | ((m & 7) << 4)) };
        cfg
    }

    #[inline(always)]
    unsafe fn pie_cfg_check_end(cfg: u32, m: u32) -> bool {
        let now = unsafe { pie_cfg_read() };
        unsafe { pie_cfg_write(cfg) };
        ((now ^ ((cfg & !PIE_CFG_VXRM) | ((m & 7) << 4))) & PIE_CFG_WRITABLE) == 0
    }

    // -1 before the check, 1 if passed, 0 if failed.
    static PIE_OK: AtomicI8 = AtomicI8::new(-1);

    #[repr(C, align(16))]
    struct Aligned<const N: usize>([u16; N]);

    #[inline(never)]
    fn pie_check() -> bool {
        let mut src = Aligned([0u16; 64]);
        let mut dst = Aligned([0u16; 72]);
        let mut seed: u32 = 1;

        for m in 0..8u32 {
            for s in &mut src.0 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                *s = (seed >> 16) as u16;
            }
            dst.0.fill(0xa5a5);
            // SAFETY: 16-byte aligned buffers, 64 pixels is a multiple of 8.
            let ok = unsafe {
                let cfg = pie_cfg_check_begin(m);
                bgr555_to_rgb565_esp_pie(dst.0.as_mut_ptr().cast(), src.0.as_ptr().cast(), 64);
                kameno_mdec_pie_used();
                pie_cfg_check_end(cfg, m)
            };
            if !ok {
                log::error!("ps1: PIE check failed: mode {m}: CFG changed");
                return false;
            }
            for i in 0..72 {
                let want = if i < 64 {
                    to_rgb565(u32::from(src.0[i])) as u16
                } else {
                    0xa5a5
                };
                if dst.0[i] != want {
                    log::error!(
                        "ps1: PIE check failed: mode {m} pixel {i}: {:04x}, expected {:04x}",
                        dst.0[i],
                        want
                    );
                    return false;
                }
            }
        }
        log::info!("ps1: PIE check passed: 8 rounding modes, CFG restored");
        true
    }

    #[inline(always)]
    pub(super) fn is_ok() -> bool {
        let v = PIE_OK.load(Ordering::Relaxed);
        if v < 0 {
            let ok = pie_check();
            PIE_OK.store(i8::from(ok), Ordering::Relaxed);
            ok
        } else {
            v != 0
        }
    }

    #[inline(always)]
    pub(super) unsafe fn convert(dst: *mut u32, src: *const u32, pixels: c_int) {
        // SAFETY: caller guarantees 16-byte alignment and `pixels` multiple of 8.
        unsafe {
            bgr555_to_rgb565_esp_pie(dst.cast(), src.cast(), pixels);
            kameno_mdec_pie_used();
        }
    }
    #[inline(always)]
    pub(super) unsafe fn convert_unaligned(dst: *mut u16, src: *const u16, pixels: c_int) {
        // SAFETY: caller guarantees dst is 16-byte aligned, src is 2-byte aligned,
        // and `pixels` is a positive multiple of 8.
        unsafe {
            bgr555_to_rgb565_esp_pie_u(dst.cast(), src.cast(), pixels);
            kameno_mdec_pie_used();
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn bgr555_to_rgb565(dst_: *mut c_void, src_: *const c_void, mut pixels: c_int) {
    let mut src = src_.cast::<u16>();
    let mut dst = dst_.cast::<u16>();

    #[cfg(target_os = "none")]
    if pixels >= 16 && pie::is_ok() {
        while pixels > 0 && (dst as usize & 15) != 0 {
            unsafe {
                dst.write(to_rgb565(u32::from(src.read())) as u16);
                dst = dst.add(1);
                src = src.add(1);
            }
            pixels -= 1;
        }
        let n = pixels & !7;
        if n > 0 {
            unsafe {
                if (src as usize & 15) == 0 {
                    pie::convert(dst.cast(), src.cast(), n);
                } else {
                    pie::convert_unaligned(dst, src, n);
                }
                dst = dst.add(n as usize);
                src = src.add(n as usize);
            }
            pixels -= n;
        }
        while pixels > 0 {
            unsafe {
                dst.write(to_rgb565(u32::from(src.read())) as u16);
                dst = dst.add(1);
                src = src.add(1);
            }
            pixels -= 1;
        }
        return;
    }

    if pixels > 0 && (dst as usize & 2) != 0 {
        // SAFETY: pixels > 0.
        unsafe {
            dst.write(to_rgb565(u32::from(src.read())) as u16);
            dst = dst.add(1);
            src = src.add(1);
        }
        pixels -= 1;
    }

    let mut d = dst.cast::<u32>();
    if (src as usize & 2) == 0 {
        let mut s = src.cast::<u32>();
        #[cfg(target_os = "none")]
        {
            if pie::is_ok() && (((d as usize) ^ (s as usize)) & 15) == 0 {
                while pixels >= 2 && (d as usize & 15) != 0 {
                    // SAFETY: 4-byte aligned, pixels >= 2.
                    unsafe {
                        d.write(to_rgb565(s.read()));
                        d = d.add(1);
                        s = s.add(1);
                    }
                    pixels -= 2;
                }
                let n = pixels & !7;
                if n > 0 {
                    // SAFETY: d and s are 16-byte aligned, n is a positive multiple of 8.
                    unsafe {
                        pie::convert(d, s, n);
                        d = d.add((n / 2) as usize);
                        s = s.add((n / 2) as usize);
                    }
                    pixels -= n;
                }
            } else {
                #[cfg(feature = "profile")]
                crate::threads::prof_inc(11);
            }
        }
        while pixels >= 4 {
            // SAFETY: 4-byte aligned, pixels >= 4.
            unsafe {
                let p0 = s.read();
                let p1 = s.add(1).read();
                d.write(to_rgb565(p0));
                d.add(1).write(to_rgb565(p1));
                s = s.add(2);
                d = d.add(2);
            }
            pixels -= 4;
        }
        if pixels >= 2 {
            // SAFETY: 4-byte aligned, pixels >= 2.
            unsafe {
                d.write(to_rgb565(s.read()));
                d = d.add(1);
                s = s.add(1);
            }
            pixels -= 2;
        }
        src = s.cast::<u16>();
    } else if pixels >= 3 {
        // SAFETY: src is 2-byte aligned, src + 1 is 4-byte aligned.
        let mut s = unsafe { src.add(1) }.cast::<u32>();
        let mut prev = unsafe { u32::from(src.read()) };
        while pixels >= 3 {
            // SAFETY: pixels >= 3 means at least 2 more u16s at s.
            unsafe {
                let next = s.read();
                s = s.add(1);
                d.write(to_rgb565(prev | (next << 16)));
                d = d.add(1);
                prev = next >> 16;
            }
            pixels -= 2;
        }
        src = unsafe { s.cast::<u16>().sub(1) };
    }

    dst = d.cast::<u16>();
    while pixels > 0 {
        // SAFETY: remaining 1..=2 pixels.
        unsafe {
            dst.write(to_rgb565(u32::from(src.read())) as u16);
            dst = dst.add(1);
            src = src.add(1);
        }
        pixels -= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bgr555_to_rgb565_all_alignments() {
        let mut src = [0u16; 32];
        for (i, s) in src.iter_mut().enumerate() {
            *s = (i as u16).wrapping_mul(0x1235) & 0x7fff;
        }
        for dst_off in 0..4usize {
            for src_off in 0..4usize {
                for len in 0..20usize {
                    let mut dst = [0xffffu16; 32];
                    unsafe {
                        bgr555_to_rgb565(
                            dst.as_mut_ptr().add(dst_off).cast(),
                            src.as_ptr().add(src_off).cast(),
                            len as c_int,
                        );
                    }
                    for i in 0..len {
                        let p = src[src_off + i];
                        let want = ((p & 0x1f) << 11) | ((p & 0x3e0) << 1) | ((p >> 10) & 0x1f);
                        assert_eq!(dst[dst_off + i], want, "dst_off={dst_off} src_off={src_off} len={len} i={i}");
                    }
                }
            }
        }
    }
}
