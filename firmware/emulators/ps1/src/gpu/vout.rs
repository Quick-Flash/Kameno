// SPDX-License-Identifier: GPL-3.0-or-later

//! Video output handling using `rearmed_cbs` (replaces `plugins/gpulib/vout_pl.c`).

use core::ffi::{c_char, c_int, c_long, c_ulong};
use core::sync::atomic::{AtomicPtr, Ordering};

use super::async_gpu;
use super::types::*;

static CBS: AtomicPtr<RearmedCbs> = AtomicPtr::new(core::ptr::null_mut());

#[inline(always)]
fn cbs() -> *const RearmedCbs {
    CBS.load(Ordering::Relaxed).cast_const()
}

#[unsafe(no_mangle)]
pub extern "C" fn vout_init() -> c_int {
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn vout_finish() -> c_int {
    0
}

unsafe fn check_mode_change(gpu: &mut PsxGpu, force: bool) {
    let w = i32::from(gpu.screen.hres);
    let mut h = i32::from(gpu.screen.vres);
    let mut bpp = 16;

    if i32::from(gpu.state.screen_centering_type) == C_BORDERLESS {
        h = i32::from(gpu.screen.h);
    }
    let mut w_out = w;
    let mut h_out = h;

    if gpu.get_enhancement_buffer.is_some() && gpu.state.enhancement_enable() {
        let active = w <= 512
            && h <= 256
            && (gpu.status & PSX_GPU_STATUS_RGB24) == 0
            && gpu.screen.src_y < (512 - 256 / 2)
            && gpu.state.src_y_old < (512 - 256 / 2);
        gpu.state.set_enhancement_active(active);
        gpu.state.src_y_old = gpu.screen.src_y as u16;
        if active {
            w_out *= 2;
            h_out *= 2;
        }
    }
    if (gpu.status & PSX_GPU_STATUS_RGB24) != 0 {
        w_out = (w_out + 7) & !7;
        bpp = 24;
    }

    if force
        || ((gpu.status ^ gpu.state.status_vo_old) & ((7 << 16) | (1 << 21))) != 0
        || w_out != i32::from(gpu.state.w_out_old)
        || h_out != i32::from(gpu.state.h_out_old)
    {
        gpu.state.status_vo_old = gpu.status;
        gpu.state.w_out_old = w_out as u16;
        gpu.state.h_out_old = h_out as u16;

        if w_out != 0 && h_out != 0 {
            // SAFETY: cbs is initialized by GPUrearmedCallbacks before vout_update/GPUopen.
            if let Some(f) = unsafe { (*cbs()).pl_vout_set_mode } {
                unsafe { f(w_out, h_out, w, h, bpp) };
            }
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn vout_flip_is_async(gpu: *mut PsxGpu) -> c_int {
    let gpu = unsafe { &*gpu };
    let c = cbs();
    let has_async = !c.is_null() && !unsafe { (*c).pl_vout_async }.is_null();
    c_int::from(async_gpu::is_enabled(gpu) && has_async && !gpu.state.enhancement_active())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn vout_update(gpu_ptr: *mut PsxGpu, mut src_x: c_int, mut src_y: c_int) -> c_int {
    let gpu = unsafe { &mut *gpu_ptr };
    let bpp = if (gpu.status & PSX_GPU_STATUS_RGB24) != 0 { 24 } else { 16 };
    let mut vram = gpu.vram.cast::<u8>();
    let mut x = i32::from(gpu.screen.x);
    let mut y = i32::from(gpu.screen.y);
    let mut w = i32::from(gpu.screen.w);
    let mut h = i32::from(gpu.screen.h);
    let mut vram_h: c_int = 512;
    let mut src_x2 = 0;

    if x < 0 {
        w += x;
        src_x2 = -x;
        x = 0;
    }
    if y < 0 {
        h += y;
        src_y -= y;
        y = 0;
    }

    if w <= 0 || h <= 0 {
        return 0;
    }

    unsafe { check_mode_change(gpu, false) };
    if gpu.state.enhancement_active() {
        if !gpu.state.enhancement_was_active() {
            return 0;
        }
        if let Some(get_buf) = gpu.get_enhancement_buffer {
            vram = unsafe { get_buf(&mut src_x, &mut src_y, &mut w, &mut h, &mut vram_h) }.cast();
        } else {
            return 0;
        }
        if vram.is_null() {
            return 0;
        }
        x *= 2;
        y *= 2;
        src_x2 *= 2;
    }

    let flip_async = unsafe { vout_flip_is_async(gpu) != 0 };
    if h > 256
        && gpu.state.downscale_enable()
        && (src_y & 1) != 0
        && !(flip_async && super::gpu_ilace_i480_ref(gpu) != 0)
    {
        src_y += 1;
    }

    let mut offset = (src_y * (VRAM_STRIDE as i32) + src_x) * 2;
    offset += src_x2 * bpp / 8;

    let c = cbs();
    if flip_async {
        let frame = PlVoutFrame {
            vram: vram.cast(),
            vram_offset: offset,
            bgr24: c_int::from((gpu.status & PSX_GPU_STATUS_RGB24) != 0),
            x,
            y,
            w,
            h,
            dims_changed: c_int::from(gpu.state.dims_changed()),
            out_w: c_int::from(gpu.state.w_out_old),
            out_h: c_int::from(gpu.state.h_out_old),
            mode_w: c_int::from(gpu.screen.hres),
            downscale: c_int::from(gpu.state.downscale_enable()),
            frame: unsafe { *gpu.state.frame_count },
            ilace: super::gpu_ilace_i480_ref(gpu),
            ilace_mode: super::gpu_ilace_mode_ref(gpu),
            field: 0,
        };
        if !unsafe { async_gpu::gpu_async_flip(gpu, (*c).pl_vout_async, &frame) } {
            gpu.frameskip.set_frame_ready(true);
            return 0;
        }
    } else {
        unsafe {
            async_gpu::gpu_async_sync_flips(gpu);
            if let Some(f) = (*c).pl_vout_flip {
                f(
                    vram.cast(),
                    offset,
                    c_int::from((gpu.status & PSX_GPU_STATUS_RGB24) != 0),
                    x,
                    y,
                    w,
                    h,
                    c_int::from(gpu.state.dims_changed()),
                );
            }
        }
    }
    gpu.state.set_dims_changed(false);
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn vout_blank(gpu_ptr: *mut PsxGpu) {
    let gpu = unsafe { &mut *gpu_ptr };
    let mut w = i32::from(gpu.screen.hres);
    let mut h = i32::from(gpu.screen.vres);

    unsafe { check_mode_change(gpu, false) };
    if gpu.state.enhancement_active() {
        w *= 2;
        h *= 2;
    }
    let c = cbs();
    if unsafe { vout_flip_is_async(gpu) != 0 } {
        let frame = PlVoutFrame {
            vram: core::ptr::null(),
            vram_offset: 0,
            bgr24: c_int::from((gpu.status & PSX_GPU_STATUS_RGB24) != 0),
            x: 0,
            y: 0,
            w,
            h,
            dims_changed: 0,
            out_w: c_int::from(gpu.state.w_out_old),
            out_h: c_int::from(gpu.state.h_out_old),
            mode_w: c_int::from(gpu.screen.hres),
            downscale: c_int::from(gpu.state.downscale_enable()),
            frame: unsafe { *gpu.state.frame_count },
            ilace: 0,
            ilace_mode: super::gpu_ilace_mode_ref(gpu),
            field: 0,
        };
        unsafe { async_gpu::gpu_async_flip(gpu, (*c).pl_vout_async, &frame) };
    } else {
        unsafe {
            async_gpu::gpu_async_sync_flips(gpu);
            if let Some(f) = (*c).pl_vout_flip {
                f(
                    core::ptr::null(),
                    0,
                    c_int::from((gpu.status & PSX_GPU_STATUS_RGB24) != 0),
                    0,
                    0,
                    w,
                    h,
                    0,
                );
            }
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn GPUopen(_disp: *mut c_ulong, _cap: *mut c_char, _cfg: *mut c_char) -> c_long {
    let gpu = unsafe { super::gpu_mut() };
    gpu.frameskip.set_active(false);
    gpu.frameskip.set_frame_ready(true);

    if let Some(f) = unsafe { (*cbs()).pl_vout_open } {
        unsafe { f() };
    }
    unsafe {
        check_mode_change(gpu, true);
        vout_update(gpu, i32::from(gpu.screen.src_x), i32::from(gpu.screen.src_y));
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn GPUclose() -> c_long {
    if let Some(f) = unsafe { (*cbs()).pl_vout_close } {
        unsafe { f() };
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn vout_set_config(cbs_: *const RearmedCbs) {
    CBS.store(cbs_.cast_mut(), Ordering::Relaxed);
}
