// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared `#[repr(C)]` types, constants, timing helpers, and VRAM line copy
//! routines matching `plugins/gpulib/gpu.h` and `frontend/plugin_lib.h`.

use core::ffi::{c_int, c_uint, c_void};

pub const CMD_BUFFER_LEN: usize = 1024;

pub const PSX_GPU_STATUS_DHEIGHT: u32 = 1 << 19;
pub const PSX_GPU_STATUS_PAL: u32 = 1 << 20;
pub const PSX_GPU_STATUS_RGB24: u32 = 1 << 21;
pub const PSX_GPU_STATUS_INTERLACE: u32 = 1 << 22;
pub const PSX_GPU_STATUS_BLANKING: u32 = 1 << 23;
pub const PSX_GPU_STATUS_IMG: u32 = 1 << 27;
pub const PSX_GPU_STATUS_DMA_MASK: u32 = (1 << 29) | (1 << 30);

pub const GPU_ILACE_AUTO: i32 = -1;
pub const GPU_ILACE_PROGRESSIVE: i32 = 0;
pub const GPU_ILACE_DISCARD: i32 = 1;
pub const GPU_ILACE_BOB: i32 = 2;
pub const GPU_ILACE_WEAVE: i32 = 3;

pub const C_AUTO: i32 = 0;
pub const C_INGAME: i32 = 1;
pub const C_BORDERLESS: i32 = 2;
pub const C_MANUAL: i32 = 3;

pub const GPU_HACK_NEEDS_INTERLACE: u8 = 1 << 0;

pub const PGS_VRAM_TRANSFER_START: c_int = 0;
pub const PGS_VRAM_TRANSFER_END: c_int = 1;
pub const PGS_PRIMITIVE_START: c_int = 2;

pub const VRAM_STRIDE: usize = if cfg!(target_os = "none") { 1056 } else { 1024 };
pub const VRAM_ALIGN: usize = 64;
pub const VRAM_SIZE: usize = (VRAM_STRIDE * 512 * 2 * 2) + 4096;

#[inline(always)]
pub const fn gput_fill(w: i32, h: i32) -> i32 {
    23 + (4 + ((w as u32).wrapping_add(15) / 16) as i32) * h
}
#[inline(always)]
pub const fn gput_copy(w: i32, h: i32) -> i32 {
    w * h
}
pub const GPUT_POLY_BASE: i32 = 23;
pub const GPUT_POLY_BASE_T: i32 = GPUT_POLY_BASE + 90;
pub const GPUT_POLY_BASE_G: i32 = GPUT_POLY_BASE + 144;
pub const GPUT_POLY_BASE_GT: i32 = GPUT_POLY_BASE + 225;
#[inline(always)]
pub const fn gput_line(k: i32) -> i32 {
    8 + k
}
#[inline(always)]
pub const fn gput_sprite(w: i32, h: i32) -> i32 {
    8 + ((w as u32) / 2) as i32 * h
}
#[inline(always)]
pub fn gput_sum(sum: &mut i32, cnt: &mut i32, new_cycles: i32) {
    *sum = sum.wrapping_add(*cnt);
    *cnt = new_cycles;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PsxGpuScreen {
    pub hres: i16,
    pub vres: i16,
    pub x: i16,
    pub y: i16,
    pub w: i16,
    pub h: i16,
    pub x1: i16,
    pub x2: i16,
    pub y1: i16,
    pub y2: i16,
    pub src_x: i16,
    pub src_y: i16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PsxGpuDma {
    pub x: c_int,
    pub y: c_int,
    pub w: c_int,
    pub h: c_int,
    pub offset: i16,
    pub is_read: i16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PsxGpuLastList {
    pub addr: u32,
    pub cycles: u32,
    pub frame: u32,
    pub hcnt: u32,
}

#[repr(C)]
pub struct PsxGpuState {
    pub flags: u32,
    pub frame_count: *mut u32,
    pub hcnt: *mut u32,
    pub last_list: PsxGpuLastList,
    pub last_vram_read_frame: u32,
    pub w_out_old: u16,
    pub h_out_old: u16,
    pub src_y_old: u16,
    pub status_vo_old: u32,
    pub screen_centering_type: i16,
    pub screen_centering_type_default: i16,
    pub screen_centering_x: i16,
    pub screen_centering_y: i16,
    pub screen_centering_h_adj: c_int,
    pub ilace_mode: i8,
    pub ilace_f: u8,
    pub ilace_d: u8,
    pub ilace_sent: c_int,
}

impl PsxGpuState {
    #[inline(always)]
    fn get_bit(&self, bit: u32) -> bool {
        (self.flags & (1 << bit)) != 0
    }
    #[inline(always)]
    fn set_bit(&mut self, bit: u32, v: bool) {
        if v {
            self.flags |= 1 << bit;
        } else {
            self.flags &= !(1 << bit);
        }
    }
    #[inline(always)]
    pub fn fb_dirty(&self) -> bool { self.get_bit(0) }
    #[inline(always)]
    pub fn set_fb_dirty(&mut self, v: bool) { self.set_bit(0, v); }
    #[inline(always)]
    pub fn fb_dirty_display_area(&self) -> bool { self.get_bit(1) }
    #[inline(always)]
    pub fn set_fb_dirty_display_area(&mut self, v: bool) { self.set_bit(1, v); }
    #[inline(always)]
    pub fn draw_display_intersect(&self) -> bool { self.get_bit(2) }
    #[inline(always)]
    pub fn set_draw_display_intersect(&mut self, v: bool) { self.set_bit(2, v); }
    #[inline(always)]
    pub fn old_interlace(&self) -> bool { self.get_bit(3) }
    #[inline(always)]
    pub fn set_old_interlace(&mut self, v: bool) { self.set_bit(3, v); }
    #[inline(always)]
    pub fn allow_interlace(&self) -> u32 { (self.flags >> 4) & 3 }
    #[inline(always)]
    pub fn set_allow_interlace(&mut self, v: u32) {
        self.flags = (self.flags & !(3 << 4)) | ((v & 3) << 4);
    }
    #[inline(always)]
    pub fn blanked(&self) -> bool { self.get_bit(6) }
    #[inline(always)]
    pub fn set_blanked(&mut self, v: bool) { self.set_bit(6, v); }
    #[inline(always)]
    pub fn use_alternative_flip(&self) -> bool { self.get_bit(7) }
    #[inline(always)]
    pub fn set_use_alternative_flip(&mut self, v: bool) { self.set_bit(7, v); }
    #[inline(always)]
    pub fn enhancement_enable(&self) -> bool { self.get_bit(8) }
    #[inline(always)]
    pub fn set_enhancement_enable(&mut self, v: bool) { self.set_bit(8, v); }
    #[inline(always)]
    pub fn enhancement_active(&self) -> bool { self.get_bit(9) }
    #[inline(always)]
    pub fn set_enhancement_active(&mut self, v: bool) { self.set_bit(9, v); }
    #[inline(always)]
    pub fn enhancement_was_active(&self) -> bool { self.get_bit(10) }
    #[inline(always)]
    pub fn set_enhancement_was_active(&mut self, v: bool) { self.set_bit(10, v); }
    #[inline(always)]
    pub fn downscale_enable(&self) -> bool { self.get_bit(11) }
    #[inline(always)]
    pub fn set_downscale_enable(&mut self, v: bool) { self.set_bit(11, v); }
    #[inline(always)]
    pub fn dims_changed(&self) -> bool { self.get_bit(12) }
    #[inline(always)]
    pub fn set_dims_changed(&mut self, v: bool) { self.set_bit(12, v); }
    #[inline(always)]
    pub fn show_overscan(&self) -> u32 { (self.flags >> 13) & 3 }
    #[inline(always)]
    pub fn set_show_overscan(&mut self, v: u32) {
        self.flags = (self.flags & !(3 << 13)) | ((v & 3) << 13);
    }
}

#[repr(C)]
pub struct PsxGpuFrameskip {
    pub flags: u32,
    pub advice: *const c_int,
    pub force: *const c_int,
    pub dirty: *mut c_int,
    pub last_flip_frame: u32,
    pub pending_fill: [u32; 3],
}

impl PsxGpuFrameskip {
    #[inline(always)]
    pub fn set(&self) -> i32 {
        // 3-bit signed integer in bits 0..=2.
        (((self.flags & 7) as i32) << 29) >> 29
    }
    #[inline(always)]
    pub fn set_set(&mut self, v: i32) {
        self.flags = (self.flags & !7) | ((v as u32) & 7);
    }
    #[inline(always)]
    pub fn cnt(&self) -> i32 {
        ((((self.flags >> 3) & 7) as i32) << 29) >> 29
    }
    #[inline(always)]
    pub fn set_cnt(&mut self, v: i32) {
        self.flags = (self.flags & !(7 << 3)) | (((v as u32) & 7) << 3);
    }
    #[inline(always)]
    pub fn active(&self) -> bool { (self.flags & (1 << 6)) != 0 }
    #[inline(always)]
    pub fn set_active(&mut self, v: bool) {
        if v { self.flags |= 1 << 6; } else { self.flags &= !(1 << 6); }
    }
    #[inline(always)]
    pub fn allow(&self) -> bool { (self.flags & (1 << 7)) != 0 }
    #[inline(always)]
    pub fn set_allow(&mut self, v: bool) {
        if v { self.flags |= 1 << 7; } else { self.flags &= !(1 << 7); }
    }
    #[inline(always)]
    pub fn frame_ready(&self) -> bool { (self.flags & (1 << 8)) != 0 }
    #[inline(always)]
    pub fn set_frame_ready(&mut self, v: bool) {
        if v { self.flags |= 1 << 8; } else { self.flags &= !(1 << 8); }
    }
    #[inline(always)]
    pub fn ecmds_dirty_renderer(&self) -> bool { (self.flags & (1 << 9)) != 0 }
    #[inline(always)]
    pub fn set_ecmds_dirty_renderer(&mut self, v: bool) {
        if v { self.flags |= 1 << 9; } else { self.flags &= !(1 << 9); }
    }
}

#[repr(C)]
pub struct PsxGpu {
    pub regs: [u32; 16],
    pub vram: *mut u16,
    pub status: u32,
    pub gp0: u32,
    pub ex_regs: [u32; 8],
    pub screen: PsxGpuScreen,
    pub dma: PsxGpuDma,
    pub dma_start: PsxGpuDma,
    pub cmd_len: c_int,
    pub zero: u32,
    pub state: PsxGpuState,
    pub frameskip: PsxGpuFrameskip,
    pub cmd_buffer: [u32; CMD_BUFFER_LEN],
    pub async_ctx: *mut super::async_gpu::PsxGpuAsync,
    pub get_enhancement_buffer: Option<
        unsafe extern "C" fn(*mut c_int, *mut c_int, *mut c_int, *mut c_int, *mut c_int) -> *mut c_void,
    >,
    pub get_downscale_buffer: Option<
        unsafe extern "C" fn(*mut c_int, *mut c_int, *mut c_int, *mut c_int, *mut c_int) -> *mut u16,
    >,
    pub mmap: Option<unsafe extern "C" fn(c_uint) -> *mut c_void>,
    pub munmap: Option<unsafe extern "C" fn(*mut c_void, c_uint)>,
    pub gpu_state_change: Option<unsafe extern "C" fn(c_int, c_int)>,
}

// SAFETY: accessed only by the emulation thread (and the GPU worker via atomic synchronization).
unsafe impl Sync for PsxGpu {}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PlVoutFrame {
    pub vram: *const c_void,
    pub vram_offset: c_int,
    pub bgr24: c_int,
    pub x: c_int,
    pub y: c_int,
    pub w: c_int,
    pub h: c_int,
    pub dims_changed: c_int,
    pub out_w: c_int,
    pub out_h: c_int,
    pub mode_w: c_int,
    pub downscale: c_int,
    pub frame: c_uint,
    pub ilace: c_int,
    pub ilace_mode: c_int,
    pub field: c_int,
}

#[repr(C)]
pub struct PlVoutAsync {
    pub flip: Option<unsafe extern "C" fn(*const PlVoutFrame) -> c_int>,
    pub done: Option<unsafe extern "C" fn() -> c_int>,
    pub finish: Option<unsafe extern "C" fn(c_int, c_uint, c_uint)>,
}

#[repr(C)]
pub struct RearmedCbsNeon {
    pub allow_interlace: c_int,
    pub enhancement_enable: c_int,
    pub enhancement_no_main: c_int,
    pub enhancement_tex_adj: c_int,
}

#[repr(C)]
pub struct RearmedCbsPeops {
    pub dw_act_fixes: c_int,
    pub f_frame_rate_hz: f32,
    pub dw_frame_rate_ticks: c_int,
}

#[repr(C)]
pub struct RearmedCbsUnai {
    pub old_renderer: c_int,
    pub ilace_force: c_int,
    pub lighting: c_int,
    pub fast_lighting: c_int,
    pub blending: c_int,
}

#[repr(C)]
pub struct RearmedCbsPeopsgl {
    pub dw_act_fixes: c_int,
    pub b_draw_dither: c_int,
    pub i_filter_type: c_int,
    pub i_frame_tex_type: c_int,
    pub i_use_mask: c_int,
    pub b_opaque_pass: c_int,
    pub b_advanced_blend: c_int,
    pub b_use_fast_mdec: c_int,
    pub i_vram_size: c_int,
    pub i_tex_garbage_collection: c_int,
}

#[repr(C)]
pub struct RearmedCbs {
    pub pl_get_layer_pos: Option<unsafe extern "C" fn(*mut c_int, *mut c_int, *mut c_int, *mut c_int)>,
    pub pl_vout_open: Option<unsafe extern "C" fn() -> c_int>,
    pub pl_vout_set_mode: Option<unsafe extern "C" fn(c_int, c_int, c_int, c_int, c_int)>,
    pub pl_vout_flip: Option<
        unsafe extern "C" fn(*const c_void, c_int, c_int, c_int, c_int, c_int, c_int, c_int),
    >,
    pub pl_vout_close: Option<unsafe extern "C" fn()>,
    pub cspace_blit: Option<unsafe extern "C" fn(*mut c_void, *const c_void, c_int)>,
    pub mmap: Option<unsafe extern "C" fn(c_uint) -> *mut c_void>,
    pub munmap: Option<unsafe extern "C" fn(*mut c_void, c_uint)>,
    pub pl_vout_set_raw_vram: Option<unsafe extern "C" fn(*mut c_void)>,
    pub pl_set_gpu_caps: Option<unsafe extern "C" fn(c_int)>,
    pub gpu_state_change: Option<unsafe extern "C" fn(c_int, c_int)>,
    pub flips_per_sec: c_int,
    pub cpu_usage: c_int,
    pub vsps_cur: f32,
    pub screen_w: c_uint,
    pub screen_h: c_uint,
    pub gles_display: *mut c_void,
    pub gles_surface: *mut c_void,
    pub frameskip: c_int,
    pub fskip_advice: c_int,
    pub fskip_force: c_int,
    pub fskip_dirty: c_int,
    pub gpu_frame_count: *mut c_uint,
    pub gpu_hcnt: *mut c_uint,
    pub flip_cnt: c_uint,
    pub only_16bpp: u8,
    pub dithering: u8,
    pub scale_hires: u8,
    pub alt_flip: u8,
    pub gpu_caps: u8,
    pub gpu_hacks: u8,
    pub pad: [u8; 2],
    pub thread_rendering: c_int,
    pub gpu_neon: RearmedCbsNeon,
    pub gpu_peops: RearmedCbsPeops,
    pub gpu_unai: RearmedCbsUnai,
    pub gpu_peopsgl: RearmedCbsPeopsgl,
    pub screen_centering_type: c_int,
    pub screen_centering_type_default: c_int,
    pub screen_centering_x: c_int,
    pub screen_centering_y: c_int,
    pub screen_centering_h_adj: c_int,
    pub show_overscan: c_int,
    pub pl_vout_async: *const PlVoutAsync,
    pub ilace_mode: c_int,
}

#[repr(C)]
pub struct GpuFreeze {
    pub ul_freeze_version: u32,
    pub ul_status: u32,
    pub ul_control: [u32; 256],
}

#[unsafe(no_mangle)]
pub static cmd_lengths: [u8; 256] = [
    0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    3, 3, 3, 3, 6, 6, 6, 6, 4, 4, 4, 4, 8, 8, 8, 8, // 20
    5, 5, 5, 5, 8, 8, 8, 8, 7, 7, 7, 7, 11, 11, 11, 11,
    2, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3, // 40
    3, 3, 3, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4, 4, 4, 4,
    2, 2, 2, 2, 3, 3, 3, 3, 1, 1, 1, 1, 0, 0, 0, 0, // 60
    1, 1, 1, 1, 2, 2, 2, 2, 1, 1, 1, 1, 2, 2, 2, 2,
    3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, // 80
    3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
    2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, // a0
    2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
    2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, // c0
    2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // e0
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cpy_mask(dst: *mut u16, src: *const u16, l: c_int, r6: u32) {
    let l = l.max(0) as usize;
    if r6 == 1 {
        for i in 0..l {
            // SAFETY: caller guarantees l halfwords in src and dst.
            unsafe {
                dst.add(i).write(src.add(i).read() | 0x8000);
            }
        }
    } else {
        let msb = (r6 << 15) as u16;
        for i in 0..l {
            unsafe {
                let d = dst.add(i).read();
                let mask = ((d as i16) >> 15) as u16;
                dst.add(i).write((d & mask) | ((src.add(i).read() | msb) & !mask));
            }
        }
    }
}

#[inline(always)]
pub unsafe fn vram_mem_xy(vram: *mut u16, x: i32, y: i32) -> *mut u16 {
    // SAFETY: caller guarantees (x, y) is within padded VRAM bounds.
    unsafe { vram.offset((y as isize) * (VRAM_STRIDE as isize) + (x as isize)) }
}

#[cfg(target_os = "none")]
unsafe extern "C" {
    fn vram_copy48_esp_pie(dst: *mut u16, src: *const u16);
}

#[inline(always)]
pub unsafe fn do_vram_line(
    vram_: *mut u16,
    x: i32,
    y: i32,
    mem: *mut u16,
    l: i32,
    is_read: bool,
    r6: u32,
) {
    #[cfg(target_os = "none")]
    if x + l > 1024 {
        if x >= 1024 {
            unsafe { do_vram_line(vram_, x - 1024, y + 1, mem, l, is_read, r6) };
        } else {
            let first = 1024 - x;
            unsafe {
                do_vram_line(vram_, x, y, mem, first, is_read, r6);
                do_vram_line(
                    vram_,
                    0,
                    y + 1,
                    mem.add(first as usize),
                    x + l - 1024,
                    is_read,
                    r6,
                );
            }
        }
        return;
    }

    // SAFETY: vram_ and mem are valid for `l` halfwords.
    unsafe {
        let vram = vram_mem_xy(vram_, x, y);
        if is_read {
            core::ptr::copy_nonoverlapping(vram, mem, l as usize);
        } else if r6 != 0 {
            cpy_mask(vram, mem, l, r6);
        } else {
            #[cfg(target_os = "none")]
            if l == 24 && (((vram as usize) | (mem as usize)) & 15) == 0 {
                vram_copy48_esp_pie(vram, mem);
                return;
            }
            core::ptr::copy_nonoverlapping(mem, vram, l as usize);
        }
    }
}
