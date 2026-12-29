// SPDX-License-Identifier: GPL-3.0-or-later

//! PS1 GPU command processor, DMA chain walker, VRAM transfers, frameskip, and
//! vblank/interlace control (replaces `plugins/gpulib/gpu.c`).

pub mod async_gpu;
pub mod cspace;
pub mod prim;
pub mod types;
pub mod vout;

use alloc::alloc::{Layout, alloc_zeroed, dealloc};
use core::cell::UnsafeCell;
use core::ffi::{c_int, c_long, c_void};

use types::*;

const FRAMESKIP_MAX_FLIP_DELAY: u32 = 5;

unsafe extern "C" {
    pub(crate) fn renderer_do_cmd_list(
        list: *mut u32,
        count: c_int,
        ex_regs: *mut u32,
        cycles_sum: *mut c_int,
        cycles_last: *mut c_int,
        last_cmd: *mut c_int,
    ) -> c_int;
    pub(crate) fn renderer_init() -> c_int;
    pub(crate) fn renderer_finish();
    pub(crate) fn renderer_sync_ecmds(ecmds: *mut u32);
    pub(crate) fn renderer_update_caches(
        x: c_int,
        y: c_int,
        w: c_int,
        h: c_int,
        state_changed: c_int,
    );
    pub(crate) fn renderer_flush_queues();
    pub(crate) fn renderer_set_interlace(enable: c_int, is_odd: c_int);
    pub(crate) fn renderer_set_field(mode: c_int, i480: c_int, d: c_int, reset: c_int);
    #[cfg(target_os = "none")]
    pub(crate) fn renderer_get_field() -> c_int;
    #[cfg(target_os = "none")]
    pub(crate) fn renderer_ilace_rows() -> c_int;
    pub(crate) fn renderer_set_config(config: *const RearmedCbs);
    pub(crate) fn renderer_notify_screen_change(screen: *const PsxGpuScreen);

    #[cfg(target_os = "none")]
    fn kameno_cycles() -> u32;
    #[cfg(target_os = "none")]
    fn kameno_dma_end(start: u32);
}

#[repr(transparent)]
struct GpuCell(UnsafeCell<PsxGpu>);
// SAFETY: accessed by emulation thread (and GPU worker via atomic synchronization).
unsafe impl Sync for GpuCell {}

const ZERO_GPU: PsxGpu = PsxGpu {
    regs: [0; 16],
    vram: core::ptr::null_mut(),
    status: 0,
    gp0: 0,
    ex_regs: [0; 8],
    screen: PsxGpuScreen {
        hres: 0,
        vres: 0,
        x: 0,
        y: 0,
        w: 0,
        h: 0,
        x1: 0,
        x2: 0,
        y1: 0,
        y2: 0,
        src_x: 0,
        src_y: 0,
    },
    dma: PsxGpuDma {
        x: 0,
        y: 0,
        w: 0,
        h: 0,
        offset: 0,
        is_read: 0,
    },
    dma_start: PsxGpuDma {
        x: 0,
        y: 0,
        w: 0,
        h: 0,
        offset: 0,
        is_read: 0,
    },
    cmd_len: 0,
    zero: 0,
    state: PsxGpuState {
        flags: 0,
        frame_count: core::ptr::null_mut(),
        hcnt: core::ptr::null_mut(),
        last_list: PsxGpuLastList {
            addr: 0,
            cycles: 0,
            frame: 0,
            hcnt: 0,
        },
        last_vram_read_frame: 0,
        w_out_old: 0,
        h_out_old: 0,
        src_y_old: 0,
        status_vo_old: 0,
        screen_centering_type: 0,
        screen_centering_type_default: 0,
        screen_centering_x: 0,
        screen_centering_y: 0,
        screen_centering_h_adj: 0,
        ilace_mode: 0,
        ilace_f: 0,
        ilace_d: 0,
        ilace_sent: 0,
    },
    frameskip: PsxGpuFrameskip {
        flags: 0,
        advice: core::ptr::null(),
        force: core::ptr::null(),
        dirty: core::ptr::null_mut(),
        last_flip_frame: 0,
        pending_fill: [0; 3],
    },
    cmd_buffer: [0; CMD_BUFFER_LEN],
    async_ctx: core::ptr::null_mut(),
    get_enhancement_buffer: None,
    get_downscale_buffer: None,
    mmap: None,
    munmap: None,
    gpu_state_change: None,
};

#[unsafe(export_name = "gpu")]
static GPU: GpuCell = GpuCell(UnsafeCell::new(ZERO_GPU));

struct VramPtr(UnsafeCell<*mut u16>);
// SAFETY: only modified on init/shutdown on the emulation thread.
unsafe impl Sync for VramPtr {}

static VRAM_PTR_ORIG: VramPtr = VramPtr(UnsafeCell::new(core::ptr::null_mut()));

#[inline(always)]
pub(crate) unsafe fn gpu_mut() -> &'static mut PsxGpu {
    unsafe { &mut *GPU.0.get() }
}

unsafe fn sync_renderer(gpu: &mut PsxGpu) {
    if async_gpu::is_enabled(gpu) {
        unsafe { async_gpu::gpu_async_sync(gpu) };
    } else {
        unsafe { renderer_flush_queues() };
    }
}

unsafe fn sync_renderer_ecmds(gpu: &mut PsxGpu) {
    if async_gpu::is_enabled(gpu) {
        unsafe { async_gpu::gpu_async_sync_ecmds(gpu) };
    } else {
        unsafe { renderer_sync_ecmds(gpu.ex_regs.as_mut_ptr()) };
    }
}

#[inline(always)]
fn sync_ecmds_status_bits(gpu: &mut PsxGpu) {
    gpu.status &= !0x1fff;
    gpu.status |= gpu.ex_regs[1] & 0x7ff;
    gpu.status |= (gpu.ex_regs[6] & 3) << 11;
}

#[inline(never)]
unsafe fn do_cmd_reset(gpu: &mut PsxGpu) {
    let (mut d1, mut d2) = (0, 0);
    if gpu.cmd_len > 0 {
        let ptr = gpu.cmd_buffer.as_mut_ptr();
        let len = gpu.cmd_len;
        unsafe { do_cmd_buffer(gpu, ptr, len, &mut d1, &mut d2) };
        sync_ecmds_status_bits(gpu);
    }
    gpu.cmd_len = 0;

    if gpu.dma.h > 0 {
        let is_read = gpu.dma_start.is_read != 0;
        unsafe { finish_vram_transfer(gpu, is_read, false) };
    }
    gpu.dma.h = 0;
}

#[inline(never)]
unsafe fn do_reset(gpu: &mut PsxGpu) {
    unsafe {
        do_cmd_reset(gpu);
        sync_renderer(gpu);
    }

    gpu.regs.fill(0);
    for (i, r) in gpu.ex_regs.iter_mut().enumerate() {
        *r = (0xe0 + i as u32) << 24;
    }
    gpu.status = 0x1480_2000;
    gpu.gp0 = 0;
    gpu.regs[3] = 1;
    gpu.screen.src_x = 0;
    gpu.screen.src_y = 0;
    gpu.screen.hres = 256;
    gpu.screen.w = 256;
    gpu.screen.vres = 240;
    gpu.screen.h = 240;
    gpu.screen.x = 0;
    gpu.screen.y = 0;
    gpu.screen.x1 = 0x200;
    gpu.screen.x2 = 0x200 + 256 * 10;
    gpu.screen.y1 = 0x010;
    gpu.screen.y2 = 0x010 + 240;
    unsafe {
        renderer_sync_ecmds(gpu.ex_regs.as_mut_ptr());
        renderer_notify_screen_change(&gpu.screen);
    }
    gpu.state.ilace_f = 0;
    gpu.state.ilace_d = 0;
    unsafe {
        ilace_send(gpu, true);
        async_gpu::gpu_async_sync_ecmds(gpu);
    }
}

#[inline(never)]
fn update_width(gpu: &mut PsxGpu) {
    const HRES_ALL: [i16; 8] = [256, 368, 320, 368, 512, 368, 640, 368];
    const HDIVS: [i32; 8] = [10, 7, 8, 7, 5, 7, 4, 7];

    let idx = ((gpu.status >> 16) & 7) as usize;
    let hdiv = HDIVS[idx];
    let mut hres = i32::from(HRES_ALL[idx]);
    let pal = (gpu.status & PSX_GPU_STATUS_PAL) != 0;
    let mut sw = i32::from(gpu.screen.x2) - i32::from(gpu.screen.x1);
    let mut ty = i32::from(gpu.state.screen_centering_type);
    let mut x = 0;
    if ty == C_AUTO {
        ty = i32::from(gpu.state.screen_centering_type_default);
    }
    if sw > 0 {
        let s = if pal { 656 } else { 608 };
        x = (i32::from(gpu.screen.x1) - s) / hdiv;
        x = (x + 1) & !1;
        sw /= hdiv;
        sw = (sw + 2) & !3;

        if gpu.state.show_overscan() == 2 {
            sw = (sw + 63) & !63;
        }
        if gpu.state.show_overscan() != 0 && sw >= hres {
            x = 0;
            hres = sw;
        }
        match ty {
            C_INGAME => {}
            C_MANUAL => x = i32::from(gpu.state.screen_centering_x),
            _ => {
                let x_auto = ((hres - sw) / 2) & !3;
                if (x_auto as u32) <= 8 && x.abs() < 24 {
                    x = x_auto;
                }
            }
        }
        if x + sw > hres {
            sw = hres - x;
        }
    }
    if gpu.state.screen_centering_type == 0 && x <= 4 && hres - (x + sw) >= 4 {
        hres -= 4;
    }
    gpu.screen.x = x as i16;
    gpu.screen.w = sw as i16;
    gpu.screen.hres = hres as i16;
    gpu.state.set_dims_changed(true);
}

#[inline(never)]
fn update_height(gpu: &mut PsxGpu) {
    let pal = (gpu.status & PSX_GPU_STATUS_PAL) != 0;
    let dheight = (gpu.status & PSX_GPU_STATUS_DHEIGHT) != 0;
    let mut y = i32::from(gpu.screen.y1) - if pal { 39 } else { 16 };
    let mut sh = i32::from(gpu.screen.y2) - i32::from(gpu.screen.y1);
    let mut center_tol = 16;
    let mut vres = 240;

    if pal && (sh > 240 || gpu.screen.vres == 256) {
        vres = 256;
    }
    if dheight {
        y *= 2;
        sh *= 2;
        vres *= 2;
        center_tol *= 2;
    }
    if sh > 0 {
        match i32::from(gpu.state.screen_centering_type) {
            C_INGAME => {}
            C_BORDERLESS => y = 0,
            C_MANUAL => {
                y = i32::from(gpu.state.screen_centering_y);
                vres += gpu.state.screen_centering_h_adj;
            }
            _ => {
                if ((vres - sh) as u32) <= 1 && y.abs() <= center_tol {
                    y = 0;
                }
            }
        }
        if y + sh > vres {
            sh = vres - y;
        }
    }
    gpu.screen.y = y as i16;
    gpu.screen.h = sh as i16;
    gpu.screen.vres = vres as i16;
    gpu.state.set_dims_changed(true);
}

#[inline(never)]
unsafe fn frameskip_prepare_noskip(gpu: &mut PsxGpu) {
    if gpu.frameskip.ecmds_dirty_renderer() {
        gpu.frameskip.set_ecmds_dirty_renderer(false);
        unsafe { sync_renderer_ecmds(gpu) };
    }
    if gpu.frameskip.pending_fill[0] != 0 {
        let fill = gpu.frameskip.pending_fill;
        if async_gpu::is_enabled(gpu) {
            let mut d1 = 0;
            let mut d2 = 0;
            let mut d3 = 0;
            let mut d4 = 0;
            unsafe {
                async_gpu::gpu_async_do_cmd_list(
                    gpu,
                    fill.as_ptr(),
                    3,
                    &mut d1,
                    &mut d2,
                    &mut d3,
                    &mut d4,
                );
            }
        } else {
            let mut fill_mut = fill;
            let (mut d1, mut d2, mut d3) = (0, 0, 0);
            unsafe {
                renderer_do_cmd_list(
                    fill_mut.as_mut_ptr(),
                    3,
                    gpu.ex_regs.as_mut_ptr(),
                    &mut d1,
                    &mut d2,
                    &mut d3,
                );
            }
        }
        gpu.frameskip.pending_fill[0] = 0;
    }
}

#[inline(never)]
unsafe fn decide_frameskip(gpu: &mut PsxGpu, flip_delay: u32) {
    if flip_delay > FRAMESKIP_MAX_FLIP_DELAY {
        gpu.frameskip.set_active(false);
        gpu.frameskip.set_cnt(0);
        gpu.frameskip.set_frame_ready(true);
        return;
    }

    unsafe { *gpu.frameskip.dirty = 1 };

    if gpu.frameskip.active() {
        let c = gpu.frameskip.cnt();
        gpu.frameskip.set_cnt(c + 1);
    } else {
        gpu.frameskip.set_cnt(0);
        gpu.frameskip.set_frame_ready(true);
    }

    if unsafe { *gpu.frameskip.force } != 0 {
        gpu.frameskip.set_active(true);
    } else if !gpu.frameskip.active() && unsafe { *gpu.frameskip.advice } != 0 {
        gpu.frameskip.set_active(true);
    } else if gpu.frameskip.set() > 0 && gpu.frameskip.cnt() < gpu.frameskip.set() {
        gpu.frameskip.set_active(true);
    } else {
        gpu.frameskip.set_active(false);
    }
}

#[inline(always)]
fn check_screen_intersect(gpu: &PsxGpu, x: i32, y: i32, w: i32, h: i32) -> bool {
    let screen_r = i32::from(gpu.screen.src_x) + i32::from(gpu.screen.w);
    let screen_b = i32::from(gpu.screen.src_y) + i32::from(gpu.screen.h);
    let dst_r = x + w;
    let dst_b = y + h;
    let mut no_intersect = screen_r - x - 1;
    no_intersect |= screen_b - y - 1;
    no_intersect |= dst_r - i32::from(gpu.screen.src_x) - 1;
    no_intersect |= dst_b - i32::from(gpu.screen.src_y) - 1;
    (no_intersect >> 31) == 0
}

#[inline(never)]
fn check_draw_to_display(gpu: &mut PsxGpu) {
    let cmd_e3 = gpu.ex_regs[3];
    let x1 = (cmd_e3 & 0x3ff) as i32;
    let y1 = ((cmd_e3 >> 10) & 0x3ff) as i32;
    let intersect = check_screen_intersect(
        gpu,
        x1,
        y1,
        i32::from(gpu.screen.w),
        i32::from(gpu.screen.h),
    );
    gpu.state.set_draw_display_intersect(intersect);
    gpu.frameskip
        .set_allow(!intersect || (gpu.status & PSX_GPU_STATUS_INTERLACE) != 0);
}

#[inline(never)]
unsafe fn get_gpu_info(gpu: &mut PsxGpu, data: u32) {
    if gpu.cmd_len > 0 {
        unsafe { flush_cmd_buffer(gpu) };
    }
    match data & 0x0f {
        0x02..=0x04 => gpu.gp0 = gpu.ex_regs[(data & 7) as usize] & 0xfffff,
        0x05 => gpu.gp0 = gpu.ex_regs[5] & 0x3fffff,
        0x07 => gpu.gp0 = 2,
        _ => {}
    }
}

unsafe fn map_vram(gpu: &mut PsxGpu) -> c_int {
    let raw: *mut c_void = if cfg!(target_os = "none") {
        if let Some(mmap) = gpu.mmap {
            unsafe { mmap(VRAM_SIZE as u32) }
        } else {
            core::ptr::null_mut()
        }
    } else if let Some(mmap) = gpu.mmap {
        unsafe { mmap(VRAM_SIZE as u32) }
    } else {
        unsafe { alloc_zeroed(Layout::from_size_align_unchecked(VRAM_SIZE, 16)) }.cast()
    };
    let orig = raw.cast::<u16>();
    unsafe { *VRAM_PTR_ORIG.0.get() = orig };
    if !orig.is_null() && orig as isize != -1 {
        let guarded = unsafe { orig.add(4096 / 2) };
        let aligned = ((guarded as usize) + (VRAM_ALIGN - 1)) & !(VRAM_ALIGN - 1);
        gpu.vram = aligned as *mut u16;
        0
    } else {
        log::error!("ps1: could not map vram, expect crashes");
        gpu.vram = core::ptr::null_mut();
        -1
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn GPUinit() -> c_long {
    let mut ret = vout::vout_init();
    ret |= unsafe { renderer_init() };

    let gpu = unsafe { gpu_mut() };
    unsafe {
        core::ptr::write_bytes(&raw mut gpu.state, 0, 1);
        core::ptr::write_bytes(&raw mut gpu.frameskip, 0, 1);
    }
    gpu.zero = 0;
    gpu.state.frame_count = &raw mut gpu.zero;
    gpu.state.hcnt = &raw mut gpu.zero;
    gpu.state.ilace_mode = GPU_ILACE_AUTO as i8;
    gpu.cmd_len = 0;
    unsafe { do_reset(gpu) };

    c_long::from(ret)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn GPUshutdown() -> c_long {
    let gpu = unsafe { gpu_mut() };
    unsafe {
        async_gpu::gpu_async_stop(gpu);
        renderer_finish();
    }
    let ret = vout::vout_finish();

    let orig = unsafe { *VRAM_PTR_ORIG.0.get() };
    if !orig.is_null() {
        if let Some(munmap) = gpu.munmap {
            unsafe { munmap(orig.cast(), VRAM_SIZE as u32) };
        } else {
            unsafe {
                dealloc(
                    orig.cast(),
                    Layout::from_size_align_unchecked(VRAM_SIZE, 16),
                );
            }
        }
    }
    unsafe { *VRAM_PTR_ORIG.0.get() = core::ptr::null_mut() };
    gpu.vram = core::ptr::null_mut();

    c_long::from(ret)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn GPUwriteStatus(data: u32) {
    let gpu = unsafe { gpu_mut() };
    let cmd = (data >> 24) as usize;
    let mut fb_dirty = true;

    if cmd < gpu.regs.len() {
        if cmd > 1 && cmd != 5 && gpu.regs[cmd] == data {
            return;
        }
        gpu.regs[cmd] = data;
    }

    if (cmd == 0x05 || cmd == 0x08)
        && gpu.cmd_len > 0
        && gpu_ilace_mode_ref(gpu) >= GPU_ILACE_BOB
        && gpu_ilace_i480_ref(gpu) != 0
    {
        unsafe { flush_cmd_buffer(gpu) };
        sync_ecmds_status_bits(gpu);
    }

    match cmd {
        0x00 => unsafe { do_reset(gpu) },
        0x01 => {
            unsafe { do_cmd_reset(gpu) };
            fb_dirty = false;
        }
        0x03 => {
            if (data & 1) != 0 {
                gpu.status |= PSX_GPU_STATUS_BLANKING;
                gpu.state.set_dims_changed(true);
            } else {
                gpu.status &= !PSX_GPU_STATUS_BLANKING;
            }
        }
        0x04 => {
            gpu.status &= !PSX_GPU_STATUS_DMA_MASK;
            gpu.status |= (data & 3) << 29;
            fb_dirty = false;
        }
        0x05 => {
            let src_x = (data & 0x3ff) as i16;
            let src_y = ((data >> 10) & 0x1ff) as i16;
            let changed = src_x != gpu.screen.src_x || src_y != gpu.screen.src_y;
            let frame = unsafe { *gpu.state.frame_count };
            if changed || gpu.frameskip.last_flip_frame != frame {
                if gpu.state.fb_dirty() {
                    gpu.state.set_fb_dirty_display_area(true);
                }
                gpu.state.set_fb_dirty(false);
                gpu.screen.src_x = src_x;
                gpu.screen.src_y = src_y;
                check_draw_to_display(gpu);
                if gpu.frameskip.set() != 0 {
                    let flip_delay = frame.wrapping_sub(gpu.frameskip.last_flip_frame);
                    if flip_delay != 0 {
                        unsafe { decide_frameskip(gpu, flip_delay) };
                    }
                    if !gpu.frameskip.active() || !gpu.frameskip.allow() {
                        unsafe { frameskip_prepare_noskip(gpu) };
                    }
                }
                gpu.frameskip.last_flip_frame = unsafe { *gpu.state.frame_count };
            }
            if changed {
                if async_gpu::is_enabled(gpu) {
                    unsafe { async_gpu::gpu_async_notify_screen_change(gpu) };
                } else {
                    unsafe { renderer_notify_screen_change(&gpu.screen) };
                }
            }
            fb_dirty = false;
        }
        0x06 => {
            gpu.screen.x1 = (data & 0xfff) as i16;
            gpu.screen.x2 = ((data >> 12) & 0xfff) as i16;
            update_width(gpu);
        }
        0x07 => {
            gpu.screen.y1 = (data & 0x3ff) as i16;
            gpu.screen.y2 = ((data >> 10) & 0x3ff) as i16;
            update_height(gpu);
        }
        0x08 => {
            gpu.status =
                (gpu.status & !0x7f_0000) | ((data & 0x3f) << 17) | ((data & 0x40) << 10);
            update_width(gpu);
            update_height(gpu);
            if async_gpu::is_enabled(gpu) {
                unsafe { async_gpu::gpu_async_notify_screen_change(gpu) };
            } else {
                unsafe { renderer_notify_screen_change(&gpu.screen) };
            }
            unsafe { ilace_send(gpu, false) };
        }
        _ => {
            if (cmd & 0xf0) == 0x10 {
                unsafe { get_gpu_info(gpu, data) };
            }
            fb_dirty = false;
        }
    }

    if fb_dirty {
        gpu.state.set_fb_dirty_display_area(true);
    }
}

unsafe fn do_vram_io(gpu: &mut PsxGpu, data: *mut u32, mut count: i32, is_read: bool) -> i32 {
    let count_initial = count;
    let r6 = gpu.ex_regs[6] & 3;
    let mut sdata = data.cast::<u16>();
    let vram = gpu.vram;
    let x = gpu.dma.x;
    let mut y = gpu.dma.y;
    let w = gpu.dma.w;
    let mut h = gpu.dma.h;
    let mut o = i32::from(gpu.dma.offset);

    let mut async_queued = 0;
    if async_gpu::is_enabled(gpu)
        && !is_read
        && o == 0
        && count <= async_gpu::AGPU_DMA_MAX
        && w * h == count * 2
    {
        async_queued = unsafe { async_gpu::gpu_async_try_dma(gpu, data, count) };
    }
    if async_queued != 0 {
        gpu.dma.h = 0;
        unsafe { finish_vram_transfer(gpu, false, true) };
        return count;
    }
    if o == 0 {
        unsafe { sync_renderer(gpu) };
    } else if !is_read {
        unsafe { async_gpu::gpu_async_sync_flips(gpu) };
    }

    count *= 2;
    if o != 0 {
        let mut l = w - o;
        if count < l {
            l = count;
        }
        unsafe { do_vram_line(vram, x + o, y, sdata, l, is_read, r6) };
        if o + l < w {
            o += l;
        } else {
            o = 0;
            y += 1;
            h -= 1;
        }
        sdata = unsafe { sdata.add(l as usize) };
        count -= l;
    }

    while h > 0 && count >= w {
        y &= 511;
        unsafe { do_vram_line(vram, x, y, sdata, w, is_read, r6) };
        sdata = unsafe { sdata.add(w as usize) };
        count -= w;
        y += 1;
        h -= 1;
    }

    if h > 0 {
        if count > 0 {
            y &= 511;
            unsafe { do_vram_line(vram, x, y, sdata, count, is_read, r6) };
            o = count;
            count = 0;
        }
    } else {
        unsafe { finish_vram_transfer(gpu, is_read, false) };
    }
    gpu.dma.y = y;
    gpu.dma.h = h;
    gpu.dma.offset = o as i16;

    count_initial - count / 2
}

#[inline(never)]
unsafe fn start_vram_transfer(gpu: &mut PsxGpu, pos_word: u32, size_word: u32, is_read: bool) {
    gpu.dma.x = (pos_word & 0x3ff) as i32;
    gpu.dma.y = ((pos_word >> 16) & 0x1ff) as i32;
    gpu.dma.w = ((size_word.wrapping_sub(1) & 0x3ff) + 1) as i32;
    gpu.dma.h = (((size_word >> 16).wrapping_sub(1) & 0x1ff) + 1) as i32;
    gpu.dma.offset = 0;
    gpu.dma.is_read = i16::from(is_read);
    gpu.dma_start = gpu.dma;

    if is_read {
        let mem = unsafe { vram_mem_xy(gpu.vram, gpu.dma.x, gpu.dma.y) };
        unsafe { sync_renderer(gpu) };
        gpu.status |= PSX_GPU_STATUS_IMG;
        let lo = u32::from(unsafe { mem.read() });
        let hi = if cfg!(target_os = "none") && gpu.dma.x == 1023 {
            u32::from(unsafe { mem.add(VRAM_STRIDE - 1023).read() })
        } else {
            u32::from(unsafe { mem.add(1).read() })
        };
        gpu.gp0 = lo | (hi << 16);
        gpu.state.last_vram_read_frame = unsafe { *gpu.state.frame_count };
    }

    if let Some(cb) = gpu.gpu_state_change {
        unsafe { cb(PGS_VRAM_TRANSFER_START, 0) };
    }
}

unsafe fn finish_vram_transfer(gpu: &mut PsxGpu, is_read: bool, is_async: bool) {
    if is_read {
        gpu.status &= !PSX_GPU_STATUS_IMG;
    } else {
        let intersect = check_screen_intersect(
            gpu,
            gpu.dma_start.x,
            gpu.dma_start.y,
            gpu.dma_start.w,
            gpu.dma_start.h,
        );
        if intersect {
            gpu.state.set_fb_dirty_display_area(true);
        }
        gpu.state.set_fb_dirty(true);
        if !is_async {
            unsafe {
                renderer_update_caches(
                    gpu.dma_start.x,
                    gpu.dma_start.y,
                    gpu.dma_start.w,
                    gpu.dma_start.h,
                    0,
                );
            }
        }
    }
    if let Some(cb) = gpu.gpu_state_change {
        unsafe { cb(PGS_VRAM_TRANSFER_END, 0) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn do_vram_copy_pre(
    gpu_ptr: *mut PsxGpu,
    params: *const u32,
    cpu_cycles: *mut c_int,
) -> c_int {
    let gpu = unsafe { &mut *gpu_ptr };
    let p1 = unsafe { params.add(1).read() };
    let p2 = unsafe { params.add(2).read() };
    let p3 = unsafe { params.add(3).read() };
    let sx = p1 & 0x3ff;
    let sy = (p1 >> 16) & 0x1ff;
    let dx = p2 & 0x3ff;
    let dy = (p2 >> 16) & 0x1ff;
    let w = (p3.wrapping_sub(1) & 0x3ff) + 1;
    let h = ((p3 >> 16).wrapping_sub(1) & 0x1ff) + 1;

    unsafe { *cpu_cycles = gput_copy(w as i32, h as i32) };
    if sx == dx && sy == dy && (gpu.ex_regs[6] & 0x8000) == 0 {
        return 0;
    }

    let intersect = check_screen_intersect(gpu, dx as i32, dy as i32, w as i32, h as i32);
    if intersect {
        gpu.state.set_fb_dirty_display_area(true);
    }
    gpu.state.set_fb_dirty(true);
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn do_vram_copy(
    vram: *mut u16,
    ex_regs: *const u32,
    params: *const u32,
) -> c_int {
    let p1 = unsafe { params.add(1).read() };
    let p2 = unsafe { params.add(2).read() };
    let p3 = unsafe { params.add(3).read() };
    let sx = p1 & 0x3ff;
    let sy = (p1 >> 16) & 0x1ff;
    let dx = p2 & 0x3ff;
    let dy = (p2 >> 16) & 0x1ff;
    let w = (p3.wrapping_sub(1) & 0x3ff) + 1;
    let h = ((p3 >> 16).wrapping_sub(1) & 0x1ff) + 1;
    let msb = (unsafe { ex_regs.add(6).read() } << 15) as u16;
    let mut lbuf = [0u16; 128];

    unsafe { renderer_flush_queues() };

    if (sx < dx && dx < sx + w) || sx + w > 1024 || dx + w > 1024 || msb != 0 {
        for y in 0..h {
            let src = unsafe { vram_mem_xy(vram, 0, ((sy + y) & 0x1ff) as i32) };
            let dst = unsafe { vram_mem_xy(vram, 0, ((dy + y) & 0x1ff) as i32) };
            let mut x = 0;
            while x < w {
                let w1 = (w - x).min(lbuf.len() as u32) as usize;
                for x1 in 0..w1 {
                    lbuf[x1] = unsafe { src.add(((sx + x + x1 as u32) & 0x3ff) as usize).read() };
                }
                for x1 in 0..w1 {
                    unsafe {
                        dst.add(((dx + x + x1 as u32) & 0x3ff) as usize)
                            .write(lbuf[x1] | msb);
                    }
                }
                x += lbuf.len() as u32;
            }
        }
    } else {
        for y in 0..h {
            let sy1 = ((sy + y) & 0x1ff) as i32;
            let dy1 = ((dy + y) & 0x1ff) as i32;
            unsafe {
                core::ptr::copy(
                    vram_mem_xy(vram, sx as i32, sy1),
                    vram_mem_xy(vram, dx as i32, dy1),
                    w as usize,
                );
            }
        }
    }

    unsafe { renderer_update_caches(dx as i32, dy as i32, w as i32, h as i32, 0) };
    4
}

#[inline(never)]
unsafe fn do_cmd_list_skip(
    gpu: &mut PsxGpu,
    data: *mut u32,
    list_len: i32,
    cpu_cycles_sum_out: &mut i32,
    cpu_cycles_last: &mut i32,
    last_cmd: &mut i32,
) -> i32 {
    let mut cyc_sum = 0;
    let mut cyc = *cpu_cycles_last;
    let mut cmd: i32 = 0;
    let mut pos: i32 = 0;

    gpu.frameskip.pending_fill[0] = 0;

    'outer: while pos < list_len {
        let list = unsafe { data.add(pos as usize) };
        let slist = list.cast::<i16>();

        cmd = (unsafe { list.read() } >> 24) as i32;
        let mut len = 1 + i32::from(cmd_lengths[cmd as usize]);
        if pos + len > list_len {
            cmd = -1;
            break;
        }

        match cmd {
            0x02 => {
                let w = ((i32::from(unsafe { slist.add(4).read() }) & 0x3ff) + 0xf) & !0xf;
                let h = i32::from(unsafe { slist.add(5).read() }) & 0x1ff;
                if w > i32::from(gpu.screen.w) || h > i32::from(gpu.screen.h) {
                    if async_gpu::is_enabled(gpu) {
                        let (mut d1, mut d2, mut d3, mut d4) = (0, 0, 0, 0);
                        unsafe {
                            async_gpu::gpu_async_do_cmd_list(
                                gpu, list, 3, &mut d1, &mut d2, &mut d3, &mut d4,
                            );
                        }
                    } else {
                        let (mut d1, mut d2, mut d3) = (0, 0, 0);
                        unsafe {
                            renderer_do_cmd_list(
                                list,
                                3,
                                gpu.ex_regs.as_mut_ptr(),
                                &mut d1,
                                &mut d2,
                                &mut d3,
                            );
                        }
                    }
                } else {
                    unsafe {
                        gpu.frameskip.pending_fill[0] = list.read();
                        gpu.frameskip.pending_fill[1] = list.add(1).read();
                        gpu.frameskip.pending_fill[2] = list.add(2).read();
                    }
                }
                gput_sum(&mut cyc_sum, &mut cyc, gput_fill(w, h));
            }
            0x1f => break 'outer,
            0x20..=0x23 | 0x28..=0x2b => gput_sum(&mut cyc_sum, &mut cyc, GPUT_POLY_BASE),
            0x24..=0x27 | 0x2c..=0x2f => {
                gput_sum(&mut cyc_sum, &mut cyc, GPUT_POLY_BASE_T);
                gpu.ex_regs[1] &= !0x1ff;
                let idx = 4 + ((cmd >> 4) & 1) as usize;
                gpu.ex_regs[1] |= (unsafe { list.add(idx).read() } >> 16) & 0x1ff;
                gpu.frameskip.set_ecmds_dirty_renderer(true);
            }
            0x30..=0x33 | 0x38..=0x3b => gput_sum(&mut cyc_sum, &mut cyc, GPUT_POLY_BASE_G),
            0x34..=0x37 | 0x3c..=0x3f => {
                gput_sum(&mut cyc_sum, &mut cyc, GPUT_POLY_BASE_GT);
                gpu.ex_regs[1] &= !0x1ff;
                let idx = 4 + ((cmd >> 4) & 1) as usize;
                gpu.ex_regs[1] |= (unsafe { list.add(idx).read() } >> 16) & 0x1ff;
                gpu.frameskip.set_ecmds_dirty_renderer(true);
            }
            0x40..=0x47 | 0x50..=0x57 => gput_sum(&mut cyc_sum, &mut cyc, gput_line(0)),
            0x48..=0x4f => {
                let mut num_vertexes = 2;
                loop {
                    gput_sum(&mut cyc_sum, &mut cyc, gput_line(0));
                    if pos + num_vertexes + 1 >= list_len {
                        cmd = -1;
                        break 'outer;
                    }
                    if (unsafe { list.add((num_vertexes + 1) as usize).read() } & 0xf000_f000)
                        == 0x5000_5000
                    {
                        break;
                    }
                    num_vertexes += 1;
                }
                len += num_vertexes - 2;
            }
            0x58..=0x5f => {
                let mut num_vertexes = 2;
                loop {
                    gput_sum(&mut cyc_sum, &mut cyc, gput_line(0));
                    if pos + num_vertexes * 2 >= list_len {
                        cmd = -1;
                        break 'outer;
                    }
                    if (unsafe { list.add((num_vertexes * 2) as usize).read() } & 0xf000_f000)
                        == 0x5000_5000
                    {
                        break;
                    }
                    num_vertexes += 1;
                }
                len += (num_vertexes - 2) * 2;
            }
            0x60..=0x63 => {
                let w = i32::from(unsafe { slist.add(4).read() }) & 0x3ff;
                let h = i32::from(unsafe { slist.add(5).read() }) & 0x1ff;
                gput_sum(&mut cyc_sum, &mut cyc, gput_sprite(w, h));
            }
            0x64..=0x67 => {
                let w = i32::from(unsafe { slist.add(6).read() }) & 0x3ff;
                let h = i32::from(unsafe { slist.add(7).read() }) & 0x1ff;
                gput_sum(&mut cyc_sum, &mut cyc, gput_sprite(w, h));
            }
            0x68..=0x6b => gput_sum(&mut cyc_sum, &mut cyc, gput_sprite(1, 1)),
            0x70..=0x77 => gput_sum(&mut cyc_sum, &mut cyc, gput_sprite(8, 8)),
            0x78..=0x7f => gput_sum(&mut cyc_sum, &mut cyc, gput_sprite(16, 16)),
            0x80..=0x9f => {
                let w = ((i32::from(unsafe { slist.add(6).read() }) - 1) & 0x3ff) + 1;
                let h = ((i32::from(unsafe { slist.add(7).read() }) - 1) & 0x1ff) + 1;
                gput_sum(&mut cyc_sum, &mut cyc, gput_copy(w, h));
            }
            0xa0..=0xdf => break 'outer,
            0xe3 => {
                gpu.ex_regs[(cmd & 7) as usize] = unsafe { list.read() };
                gpu.frameskip.set_ecmds_dirty_renderer(true);
                check_draw_to_display(gpu);
                if !gpu.frameskip.allow() {
                    unsafe { frameskip_prepare_noskip(gpu) };
                    pos += len;
                    break 'outer;
                }
            }
            0xe0..=0xe2 | 0xe4..=0xe7 => {
                gpu.ex_regs[(cmd & 7) as usize] = unsafe { list.read() };
                gpu.frameskip.set_ecmds_dirty_renderer(true);
            }
            _ => {}
        }

        pos += len;
    }

    *cpu_cycles_sum_out += cyc_sum;
    *cpu_cycles_last = cyc;
    *last_cmd = cmd;
    pos
}

#[inline(never)]
unsafe fn do_cmd_buffer(
    gpu: &mut PsxGpu,
    data: *mut u32,
    count: i32,
    cycles_sum: &mut i32,
    cycles_last: &mut i32,
) -> i32 {
    let old_e3 = gpu.ex_regs[3];
    let mut vram_dirty: i32 = 0;
    let mut pos: i32 = 0;

    while pos < count {
        if gpu.dma.h != 0 && gpu.dma_start.is_read == 0 {
            pos += unsafe { do_vram_io(gpu, data.add(pos as usize), count - pos, false) };
            if pos == count {
                break;
            }
        }

        let mut cmd = (unsafe { data.add(pos as usize).read() } >> 24) as i32;
        match cmd & 0xe0 {
            0xe0 => {
                if cmd < 0xe8 && gpu.ex_regs[(cmd & 7) as usize] == unsafe { data.add(pos as usize).read() } {
                    pos += 1;
                    continue;
                }
            }
            0xc0 | 0xa0 => {
                if pos + 2 >= count {
                    break;
                }
                let p1 = unsafe { data.add((pos + 1) as usize).read() };
                let p2 = unsafe { data.add((pos + 2) as usize).read() };
                unsafe { start_vram_transfer(gpu, p1, p2, (cmd & 0xe0) == 0xc0) };
                pos += 3;
                continue;
            }
            0x80 => {
                if pos + 3 >= count {
                    break;
                }
                if !async_gpu::is_enabled(gpu) {
                    *cycles_sum += *cycles_last;
                    *cycles_last = 0;
                    let p = unsafe { data.add(pos as usize) };
                    if unsafe { do_vram_copy_pre(gpu, p, cycles_last) } != 0 {
                        unsafe { do_vram_copy(gpu.vram, gpu.ex_regs.as_ptr(), p) };
                    }
                    pos += 4;
                    continue;
                }
            }
            0x00 => {
                if cmd != 2 {
                    pos += 1;
                    continue;
                }
            }
            _ => {}
        }

        if gpu.frameskip.active() && gpu.frameskip.allow() {
            pos += unsafe {
                do_cmd_list_skip(
                    gpu,
                    data.add(pos as usize),
                    count - pos,
                    cycles_sum,
                    cycles_last,
                    &mut cmd,
                )
            };
        } else if async_gpu::is_enabled(gpu) {
            pos += unsafe {
                async_gpu::gpu_async_do_cmd_list(
                    gpu,
                    data.add(pos as usize),
                    count - pos,
                    cycles_sum,
                    cycles_last,
                    &mut cmd,
                    &mut vram_dirty,
                )
            };
        } else {
            pos += unsafe {
                renderer_do_cmd_list(
                    data.add(pos as usize),
                    count - pos,
                    gpu.ex_regs.as_mut_ptr(),
                    cycles_sum,
                    cycles_last,
                    &mut cmd,
                )
            };
            vram_dirty = 1;
        }

        if cmd == -1 {
            break;
        }
    }

    if old_e3 != gpu.ex_regs[3] {
        check_draw_to_display(gpu);
    }

    if vram_dirty != 0 {
        if gpu.state.draw_display_intersect() {
            gpu.state.set_fb_dirty_display_area(true);
        }
        gpu.state.set_fb_dirty(true);
    }

    count - pos
}

#[inline(never)]
unsafe fn flush_cmd_buffer(gpu: &mut PsxGpu) {
    let mut cycles_last = 0;
    let mut dummy = 0;
    let ptr = gpu.cmd_buffer.as_mut_ptr();
    let len = gpu.cmd_len;
    let left = unsafe { do_cmd_buffer(gpu, ptr, len, &mut dummy, &mut cycles_last) };
    if left > 0 {
        unsafe {
            core::ptr::copy(
                gpu.cmd_buffer.as_ptr().add((len - left) as usize),
                gpu.cmd_buffer.as_mut_ptr(),
                left as usize,
            );
        }
    }
    if left != len {
        gpu.cmd_len = left;
        if gpu.dma.h == 0 {
            if let Some(cb) = gpu.gpu_state_change {
                unsafe { cb(PGS_PRIMITIVE_START, cycles_last) };
            }
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn GPUwriteDataMem(mem: *mut u32, count: c_int) {
    let gpu = unsafe { gpu_mut() };
    let (mut d1, mut d2) = (0, 0);

    if gpu.cmd_len > 0 {
        unsafe { flush_cmd_buffer(gpu) };
    }

    #[cfg(target_os = "none")]
    let start = unsafe { kameno_cycles() };
    let _left = unsafe { do_cmd_buffer(gpu, mem, count, &mut d1, &mut d2) };
    #[cfg(target_os = "none")]
    unsafe {
        kameno_dma_end(start)
    };

    sync_ecmds_status_bits(gpu);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn GPUwriteData(data: u32) {
    let gpu = unsafe { gpu_mut() };
    let idx = gpu.cmd_len as usize;
    gpu.cmd_buffer[idx] = data;
    gpu.cmd_len += 1;
    if gpu.cmd_len >= CMD_BUFFER_LEN as i32 {
        unsafe { flush_cmd_buffer(gpu) };
        sync_ecmds_status_bits(gpu);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn GPUdmaChain(
    rambase: *mut u32,
    start_addr: u32,
    progress_addr: *mut u32,
    cycles_last_cmd: *mut i32,
) -> c_long {
    let gpu = unsafe { gpu_mut() };
    let mut cpu_cycles_sum: i32 = 0;
    let mut cpu_cycles_last: i32 = 0;

    #[cfg(target_os = "none")]
    let start = unsafe { kameno_cycles() };

    if gpu.cmd_len > 0 {
        unsafe { flush_cmd_buffer(gpu) };
    }

    let mut addr = start_addr & 0xffffff;
    let mut ld_addr = addr;
    let mut ld_count: i32 = 32;
    let mut count: i32 = 0;

    while (addr & 0x800000) == 0 {
        if async_gpu::is_enabled(gpu) && progress_addr.is_null() && gpu.cmd_len == 0 {
            if unsafe {
                async_gpu::gpu_async_dma_chain(
                    gpu,
                    rambase,
                    &mut addr,
                    &mut count,
                    &mut ld_addr,
                    &mut ld_count,
                    &mut cpu_cycles_sum,
                    &mut cpu_cycles_last,
                )
            } != 0
            {
                break;
            }
            if (addr & 0x800000) != 0 {
                break;
            }
        }

        let list = unsafe { rambase.add(((addr & 0x1fffff) / 4) as usize) };
        let hdr = unsafe { list.read() };
        let len = (hdr >> 24) as i32;
        addr = hdr & 0xffffff;

        cpu_cycles_sum += 10;
        if len > 0 {
            cpu_cycles_sum += 5 + len;
        }

        if gpu.cmd_len > 0 {
            if (gpu.cmd_len + len) as usize > CMD_BUFFER_LEN {
                gpu.cmd_len = 0;
            }
            unsafe {
                core::ptr::copy_nonoverlapping(
                    list.add(1),
                    gpu.cmd_buffer.as_mut_ptr().add(gpu.cmd_len as usize),
                    len as usize,
                );
            }
            gpu.cmd_len += len;
            unsafe { flush_cmd_buffer(gpu) };
            count += 1;
            continue;
        }

        if len != 0 {
            let left = unsafe {
                do_cmd_buffer(
                    gpu,
                    list.add(1),
                    len,
                    &mut cpu_cycles_sum,
                    &mut cpu_cycles_last,
                )
            };
            if left != 0 {
                unsafe {
                    core::ptr::copy_nonoverlapping(
                        list.add((1 + len - left) as usize),
                        gpu.cmd_buffer.as_mut_ptr(),
                        left as usize,
                    );
                }
                gpu.cmd_len = left;
            }
        }

        if !progress_addr.is_null() {
            if (gpu.status & PSX_GPU_STATUS_DHEIGHT) != 0 {
                cpu_cycles_sum += 5;
            }
            if cpu_cycles_sum > 512 {
                break;
            }
        }
        if addr == ld_addr {
            break;
        }
        if count == ld_count {
            ld_addr = addr;
            ld_count *= 2;
        }
        count += 1;
    }

    sync_ecmds_status_bits(gpu);

    gpu.state.last_list.frame = unsafe { *gpu.state.frame_count };
    gpu.state.last_list.hcnt = unsafe { *gpu.state.hcnt };
    gpu.state.last_list.cycles = (cpu_cycles_sum + cpu_cycles_last) as u32;
    gpu.state.last_list.addr = start_addr;

    if !progress_addr.is_null() {
        unsafe { *progress_addr = addr };
    }
    unsafe { *cycles_last_cmd = cpu_cycles_last };
    #[cfg(target_os = "none")]
    unsafe {
        kameno_dma_end(start)
    };
    c_long::from(cpu_cycles_sum)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn GPUreadDataMem(mem: *mut u32, count: c_int) {
    let gpu = unsafe { gpu_mut() };
    if gpu.cmd_len > 0 {
        unsafe { flush_cmd_buffer(gpu) };
        sync_ecmds_status_bits(gpu);
    }
    if gpu.dma.h != 0 {
        unsafe { do_vram_io(gpu, mem, count, true) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn GPUreadData() -> u32 {
    let gpu = unsafe { gpu_mut() };
    if gpu.cmd_len > 0 {
        unsafe { flush_cmd_buffer(gpu) };
        sync_ecmds_status_bits(gpu);
    }
    let mut ret = gpu.gp0;
    if gpu.dma.h != 0 {
        unsafe { do_vram_io(gpu, &mut ret, 1, true) };
    }
    ret
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn GPUreadStatus() -> u32 {
    let gpu = unsafe { gpu_mut() };
    if gpu.cmd_len > 0 {
        unsafe { flush_cmd_buffer(gpu) };
        sync_ecmds_status_bits(gpu);
    }
    gpu.status
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn GPUfreeze(
    ty: u32,
    freeze: *mut GpuFreeze,
    vram_ptr: *mut *mut u16,
) -> c_long {
    let gpu = unsafe { gpu_mut() };
    let freeze = unsafe { &mut *freeze };

    match ty {
        1 => {
            if gpu.cmd_len > 0 {
                unsafe { flush_cmd_buffer(gpu) };
                sync_ecmds_status_bits(gpu);
            }
            unsafe { sync_renderer(gpu) };
            freeze.ul_control[..16].copy_from_slice(&gpu.regs);
            freeze.ul_control[0xe0..0xe8].copy_from_slice(&gpu.ex_regs);
            freeze.ul_status = gpu.status;
        }
        0 => {
            unsafe { sync_renderer(gpu) };
            gpu.ex_regs.copy_from_slice(&freeze.ul_control[0xe0..0xe8]);
            gpu.status = freeze.ul_status;
            gpu.cmd_len = 0;
            for i in (2..=8).rev() {
                unsafe { GPUwriteStatus(((i as u32) << 24) | freeze.ul_control[i]) };
            }
            unsafe {
                renderer_sync_ecmds(gpu.ex_regs.as_mut_ptr());
                renderer_update_caches(0, 0, 1024, 512, 0);
                async_gpu::gpu_async_sync_ecmds(gpu);
            }
            gpu.state.ilace_f = 0;
            gpu.state.ilace_d = 0;
            unsafe { ilace_send(gpu, true) };
        }
        _ => {}
    }

    unsafe { *vram_ptr = gpu.vram };
    1
}

unsafe fn gpu_update_lace(gpu: &mut PsxGpu) {
    let mut delay_vout_update = 0;
    let mut updated = 1;

    if gpu.frameskip.set() != 0 {
        let flip_delay = unsafe { *gpu.state.frame_count }.wrapping_sub(gpu.frameskip.last_flip_frame);
        if async_gpu::is_enabled(gpu) {
            unsafe { async_gpu::gpu_async_try_delayed_flip(gpu, 0) };
        }
        if flip_delay > FRAMESKIP_MAX_FLIP_DELAY {
            gpu.frameskip.set_frame_ready(true);
            if gpu.frameskip.active() {
                gpu.frameskip.set_active(false);
                unsafe { frameskip_prepare_noskip(gpu) };
            }
        }
    }

    if gpu.cmd_len > 0 {
        unsafe { flush_cmd_buffer(gpu) };
        sync_ecmds_status_bits(gpu);
    }

    if (gpu.status & PSX_GPU_STATUS_BLANKING) != 0 {
        if !gpu.state.blanked() {
            unsafe { vout::vout_blank(gpu) };
            gpu.state.set_blanked(true);
            gpu.state.set_fb_dirty_display_area(true);
            gpu.state.set_use_alternative_flip(false);
        }
        return;
    }

    if !gpu.state.fb_dirty_display_area() {
        return;
    }

    if gpu.frameskip.set() != 0 {
        if !gpu.frameskip.frame_ready() {
            return;
        }
        gpu.frameskip.set_frame_ready(false);
    }

    if !async_gpu::is_enabled(gpu) {
        unsafe { renderer_flush_queues() };
    } else if unsafe { vout::vout_flip_is_async(gpu) } == 0 {
        delay_vout_update = unsafe { async_gpu::gpu_async_sync_scanout(gpu) };
    }

    if delay_vout_update == 0 {
        updated = unsafe {
            vout::vout_update(gpu, i32::from(gpu.screen.src_x), i32::from(gpu.screen.src_y))
        };
    }
    if gpu.state.enhancement_active() && !gpu.state.enhancement_was_active() {
        unsafe {
            async_gpu::gpu_async_sync(gpu);
            renderer_update_caches(0, 0, 1024, 512, 1);
        }
    }
    let active = gpu.state.enhancement_active();
    gpu.state.set_enhancement_was_active(active);
    if updated != 0 {
        gpu.state.set_fb_dirty_display_area(false);
        gpu.state.set_blanked(false);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn GPUvBlank(is_vblank: c_int, lcf: c_int) {
    let gpu = unsafe { gpu_mut() };
    let mut interlace = gpu.state.allow_interlace() != 0
        && (gpu.status & PSX_GPU_STATUS_INTERLACE) != 0
        && (gpu.status & PSX_GPU_STATUS_DHEIGHT) != 0;
    if gpu.state.allow_interlace() == 2
        && unsafe { *gpu.state.frame_count }.wrapping_sub(gpu.state.last_vram_read_frame) > 1
    {
        interlace = false;
    }
    if interlace || interlace != gpu.state.old_interlace() {
        gpu.state.set_old_interlace(interlace);
        if gpu.cmd_len > 0 {
            unsafe { flush_cmd_buffer(gpu) };
            sync_ecmds_status_bits(gpu);
        }
        if async_gpu::is_enabled(gpu) {
            unsafe { async_gpu::gpu_async_set_interlace(gpu, c_int::from(interlace), c_int::from(lcf == 0)) };
        } else {
            unsafe {
                renderer_flush_queues();
                renderer_set_interlace(c_int::from(interlace), c_int::from(lcf == 0));
            }
        }
    }
    if (is_vblank == 0) == gpu.state.use_alternative_flip() {
        unsafe { gpu_update_lace(gpu) };
    }

    if is_vblank == 0 {
        gpu.state.ilace_f = lcf as u8;
    }
    gpu.state.ilace_d = if gpu_ilace_i480_ref(gpu) != 0 {
        gpu.state.ilace_f ^ u8::from(is_vblank != 0)
    } else {
        0
    };
    unsafe { ilace_send(gpu, false) };
}

#[inline(always)]
pub(crate) fn gpu_ilace_i480_ref(gpu: &PsxGpu) -> c_int {
    const BITS: u32 = PSX_GPU_STATUS_DHEIGHT | PSX_GPU_STATUS_INTERLACE;
    c_int::from((gpu.status & BITS) == BITS)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gpu_ilace_i480(gpu_ptr: *const PsxGpu) -> c_int {
    gpu_ilace_i480_ref(unsafe { &*gpu_ptr })
}

#[inline(always)]
pub(crate) fn gpu_ilace_mode_ref(gpu: &PsxGpu) -> c_int {
    if i32::from(gpu.state.ilace_mode) != GPU_ILACE_AUTO {
        return i32::from(gpu.state.ilace_mode);
    }
    if gpu.state.downscale_enable() {
        GPU_ILACE_DISCARD
    } else {
        GPU_ILACE_PROGRESSIVE
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn gpu_ilace_mode(gpu_ptr: *const PsxGpu) -> c_int {
    gpu_ilace_mode_ref(unsafe { &*gpu_ptr })
}

unsafe fn ilace_send(gpu: &mut PsxGpu, reset: bool) {
    let i480 = gpu_ilace_i480_ref(gpu);
    let mode = gpu_ilace_mode_ref(gpu);
    let d = if mode == GPU_ILACE_BOB || mode == GPU_ILACE_WEAVE {
        c_int::from(gpu.state.ilace_d)
    } else {
        0
    };
    let sent = ((c_int::from(gpu.state.ilace_mode) + 1) << 2) | (i480 << 1) | d;

    if !reset && sent == gpu.state.ilace_sent {
        return;
    }
    gpu.state.ilace_sent = sent;
    if gpu.cmd_len > 0 {
        unsafe { flush_cmd_buffer(gpu) };
        sync_ecmds_status_bits(gpu);
    }
    if async_gpu::is_enabled(gpu) {
        unsafe {
            async_gpu::gpu_async_set_field(
                gpu,
                c_int::from(gpu.state.ilace_mode),
                i480,
                d,
                c_int::from(reset),
            );
        }
    } else {
        unsafe {
            renderer_set_field(c_int::from(gpu.state.ilace_mode), i480, d, c_int::from(reset));
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn GPUgetScreenInfo(y: *mut c_int, base_hres: *mut c_int) {
    let gpu = unsafe { gpu_mut() };
    unsafe {
        *y = c_int::from(gpu.screen.y);
        *base_hres = c_int::from(gpu.screen.vres);
        if (gpu.status & PSX_GPU_STATUS_DHEIGHT) != 0 {
            *base_hres >>= 1;
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn GPUrearmedCallbacks(cbs_ptr: *const RearmedCbs) {
    let gpu = unsafe { gpu_mut() };
    let cbs = unsafe { &*cbs_ptr };

    gpu.frameskip.set_set(cbs.frameskip);
    gpu.frameskip.advice = &raw const cbs.fskip_advice;
    gpu.frameskip.force = &raw const cbs.fskip_force;
    gpu.frameskip.dirty = (&raw const cbs.fskip_dirty).cast_mut();
    gpu.frameskip.set_active(false);
    gpu.frameskip.set_frame_ready(true);
    gpu.frameskip.last_flip_frame =
        unsafe { *cbs.gpu_frame_count }.wrapping_sub(FRAMESKIP_MAX_FLIP_DELAY + 1);
    gpu.state.hcnt = cbs.gpu_hcnt;
    gpu.state.frame_count = cbs.gpu_frame_count;
    let mut allow_ilace = cbs.gpu_neon.allow_interlace as u32;
    if allow_ilace > 1 {
        allow_ilace = if (cbs.gpu_hacks & GPU_HACK_NEEDS_INTERLACE) != 0 {
            3
        } else {
            2
        };
    }
    gpu.state.set_allow_interlace(allow_ilace);
    gpu.state
        .set_enhancement_enable(cbs.gpu_neon.enhancement_enable != 0);
    gpu.state.set_enhancement_active(false);
    gpu.state.set_downscale_enable(cbs.scale_hires != 0);
    gpu.state.ilace_mode = cbs.ilace_mode as i8;
    unsafe { ilace_send(gpu, false) };
    gpu.state.set_use_alternative_flip(cbs.alt_flip != 0);
    gpu.state.screen_centering_type_default = cbs.screen_centering_type_default as i16;

    if i32::from(gpu.state.screen_centering_type) != cbs.screen_centering_type
        || i32::from(gpu.state.screen_centering_x) != cbs.screen_centering_x
        || i32::from(gpu.state.screen_centering_y) != cbs.screen_centering_y
        || gpu.state.screen_centering_h_adj != cbs.screen_centering_h_adj
        || gpu.state.show_overscan() != cbs.show_overscan as u32
    {
        gpu.state.screen_centering_type = cbs.screen_centering_type as i16;
        gpu.state.screen_centering_x = cbs.screen_centering_x as i16;
        gpu.state.screen_centering_y = cbs.screen_centering_y as i16;
        gpu.state.screen_centering_h_adj = cbs.screen_centering_h_adj;
        gpu.state.set_show_overscan(cbs.show_overscan as u32);
        update_width(gpu);
        update_height(gpu);
    }

    gpu.mmap = cbs.mmap;
    gpu.munmap = cbs.munmap;
    gpu.gpu_state_change = cbs.gpu_state_change;

    if gpu.vram.is_null() {
        unsafe { map_vram(gpu) };
    }

    if let Some(f) = cbs.pl_vout_set_raw_vram {
        unsafe { f(gpu.vram.cast()) };
    }
    unsafe {
        sync_renderer(gpu);
        sync_renderer_ecmds(gpu);
        renderer_set_config(cbs_ptr);
        vout::vout_set_config(cbs_ptr);
        async_gpu::gpu_async_enable(gpu, cbs.thread_rendering);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{offset_of, size_of};

    unsafe extern "C" {
        fn kameno_gpu_layout(out: *mut usize);
        fn kameno_cbs_layout(out: *mut usize);
    }

    #[test]
    fn psx_gpu_and_cbs_layout_matches_c() {
        let mut c = [0usize; 6];
        let mut cb = [0usize; 2];
        unsafe {
            kameno_gpu_layout(c.as_mut_ptr());
            kameno_cbs_layout(cb.as_mut_ptr());
        }
        assert_eq!(size_of::<PsxGpu>(), c[0], "sizeof(psx_gpu)");
        assert_eq!(offset_of!(PsxGpu, vram), c[1], "offsetof(psx_gpu, vram)");
        assert_eq!(offset_of!(PsxGpu, screen), c[2], "offsetof(psx_gpu, screen)");
        assert_eq!(offset_of!(PsxGpu, state), c[3], "offsetof(psx_gpu, state)");
        assert_eq!(offset_of!(PsxGpu, frameskip), c[4], "offsetof(psx_gpu, frameskip)");
        assert_eq!(offset_of!(PsxGpu, async_ctx), c[5], "offsetof(psx_gpu, async)");
        assert_eq!(size_of::<RearmedCbs>(), cb[0], "sizeof(rearmed_cbs)");
        assert_eq!(offset_of!(RearmedCbs, ilace_mode), cb[1], "offsetof(rearmed_cbs, ilace_mode)");
    }
}
