// SPDX-License-Identifier: GPL-3.0-or-later

//! Core 1 async GPU command queue and worker (replaces `plugins/gpulib/gpu_async.c`).

use core::ffi::c_int;

#[cfg(not(target_os = "none"))]
use super::types::{PlVoutAsync, PlVoutFrame, PsxGpu};

pub const AGPU_DMA_MAX: c_int = 4096;

#[cfg(not(target_os = "none"))]
pub struct PsxGpuAsync {
    _unused: u8,
}

#[cfg(not(target_os = "none"))]
#[inline(always)]
pub fn is_enabled(_gpu: &PsxGpu) -> bool {
    false
}

#[cfg(not(target_os = "none"))]
pub unsafe fn gpu_async_do_cmd_list(
    _gpu: &mut PsxGpu,
    _list: *const u32,
    list_len: c_int,
    _cycles_sum_out: &mut c_int,
    _cycles_last: &mut c_int,
    _last_cmd: &mut c_int,
    _vram_dirty: &mut c_int,
) -> c_int {
    list_len
}

#[cfg(not(target_os = "none"))]
#[allow(clippy::too_many_arguments)]
pub unsafe fn gpu_async_dma_chain(
    _gpu: &mut PsxGpu,
    _rambase: *const u32,
    _addr: &mut u32,
    _count: &mut c_int,
    _ld_addr: &mut u32,
    _ld_count: &mut c_int,
    _cycles_sum: &mut c_int,
    _cycles_last: &mut c_int,
) -> c_int {
    0
}

#[cfg(not(target_os = "none"))]
pub unsafe fn gpu_async_try_dma(_gpu: &mut PsxGpu, _data: *const u32, _words: c_int) -> c_int {
    0
}

#[cfg(not(target_os = "none"))]
pub unsafe fn gpu_async_enable(_gpu: &mut PsxGpu, _enable: c_int) {}

#[cfg(not(target_os = "none"))]
pub unsafe fn gpu_async_stop(_gpu: &mut PsxGpu) {}

#[cfg(not(target_os = "none"))]
pub unsafe fn gpu_async_sync(_gpu: &mut PsxGpu) {}

#[cfg(not(target_os = "none"))]
pub unsafe fn gpu_async_sync_scanout(_gpu: &mut PsxGpu) -> c_int {
    0
}

#[cfg(not(target_os = "none"))]
pub unsafe fn gpu_async_sync_ecmds(_gpu: &mut PsxGpu) {}

#[cfg(not(target_os = "none"))]
pub unsafe fn gpu_async_try_delayed_flip(_gpu: &mut PsxGpu, _force: c_int) {}

#[cfg(not(target_os = "none"))]
pub unsafe fn gpu_async_notify_screen_change(_gpu: &mut PsxGpu) {}

#[cfg(not(target_os = "none"))]
pub unsafe fn gpu_async_set_interlace(_gpu: &mut PsxGpu, _enable: c_int, _is_odd: c_int) {}

#[cfg(not(target_os = "none"))]
pub unsafe fn gpu_async_set_field(
    _gpu: &mut PsxGpu,
    _mode: c_int,
    _i480: c_int,
    _d: c_int,
    _reset: c_int,
) {
}

#[cfg(not(target_os = "none"))]
pub unsafe fn gpu_async_flip(
    _gpu: &mut PsxGpu,
    _ops: *const PlVoutAsync,
    _frame: *const PlVoutFrame,
) -> bool {
    false
}

#[cfg(not(target_os = "none"))]
pub unsafe fn gpu_async_sync_flips(_gpu: &mut PsxGpu) {}

#[cfg(target_os = "none")]
mod imp {
    use alloc::alloc::{Layout, alloc_zeroed, dealloc};
    use core::ffi::{c_int, c_uint, c_void};
    use core::sync::atomic::{AtomicBool, AtomicU32, Ordering, fence};

    use super::super::types::*;
    use super::super::{
        do_vram_copy, do_vram_copy_pre, gpu_mut, renderer_do_cmd_list, renderer_flush_queues,
        renderer_get_field, renderer_ilace_rows, renderer_notify_screen_change,
        renderer_set_field, renderer_set_interlace, renderer_sync_ecmds, renderer_update_caches,
        vout,
    };

    const AGPU_BUF_LEN: usize = 128 * 1024 / 4;
    const AGPU_BUF_MASK: usize = AGPU_BUF_LEN - 1;
    const AGPU_AREAS_CNT: usize = 8;
    const AGPU_AREAS_MASK: usize = AGPU_AREAS_CNT - 1;
    const AGPU_FLIPS_MAX: u32 = 2;

    const FAKECMD_SCREEN_CHANGE: u32 = 0xdf;
    const FAKECMD_SET_INTERLACE: u32 = 0xde;
    const FAKECMD_DMA_WRITE: u32 = 0xdd;
    const FAKECMD_BREAK: u32 = 0xdc;
    const FAKECMD_FLIP: u32 = 0xdb;
    const FAKECMD_SET_FIELD: u32 = 0xda;

    const PL_VOUT_END_DONE: c_int = 0;
    const PL_VOUT_END_DRAW: c_int = 1;
    const PL_VOUT_END_QUEUE: c_int = 2;
    const PL_VOUT_END_EMPTY: c_int = 3;
    const PL_VOUT_END_EXIT: c_int = 4;

    const PCSXRT_GPU: u32 = 0;

    unsafe extern "C" {
        static pcsxr_sthread_core_count: c_int;
        fn pcsxr_sthread_create(worker: extern "C" fn(*mut c_void), kind: u32) -> *mut c_void;
        fn sthread_join(thread: *mut c_void);
        fn slock_new() -> *mut AtomicBool;
        fn slock_free(lock: *mut AtomicBool);
        fn slock_lock(lock: *mut AtomicBool);
        fn slock_unlock(lock: *mut AtomicBool);
        fn scond_new() -> *mut AtomicU32;
        fn scond_free(cond: *mut AtomicU32);
        fn scond_wait(cond: *mut AtomicU32, lock: *mut AtomicBool);
        fn scond_signal(cond: *mut AtomicU32);
    }

    #[repr(C)]
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum WaitMode {
        None = 0,
        Progress = 1,
        Target = 2,
        Full = 3,
        Flip = 4,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct PosDrawArea {
        pos: u32,
        x0: u16,
        y0: u16,
        x1: u16,
        y1: u16,
    }

    #[repr(C)]
    struct DelayedFlip {
        src_x: c_int,
        src_y: c_int,
    }

    #[repr(C)]
    pub struct PsxGpuAsync {
        pos_added: AtomicU32,
        pos_used: AtomicU32,
        pos_target: u32,
        wait_mode: WaitMode,
        idle: AtomicU32,
        exit: AtomicU32,
        thread: *mut c_void,
        lock: *mut AtomicBool,
        cond_use: *mut AtomicU32,
        cond_add: *mut AtomicU32,
        ex_regs: [u32; 8],
        cmd_buffer: [u32; AGPU_BUF_LEN],
        pos_area: u32,
        flips_added: AtomicU32,
        flips_done: AtomicU32,
        draw_areas: [PosDrawArea; AGPU_AREAS_CNT],
        delayed_flip: DelayedFlip,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CmdScreenChange {
        cmd: u32,
        x: i16,
        y: i16,
        src_x: i16,
        src_y: i16,
        hres: i16,
        vres: i16,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CmdSetInterlace {
        cmd: u32,
        enable: c_int,
        is_odd: c_int,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CmdSetField {
        cmd: u32,
        mode: c_int,
        i480: c_int,
        d: c_int,
        reset: c_int,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CmdDmaWrite {
        cmd: u32,
        x: i16,
        y: i16,
        w: i16,
        h: i16,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CmdBreak {
        u32s: [u32; 3],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CmdFlip {
        cmd: u32,
        ops: *const PlVoutAsync,
        frame: PlVoutFrame,
    }

    struct PendingFlip {
        ops: *const PlVoutAsync,
        parity: c_int,
        mode: c_int,
    }

    #[inline(always)]
    pub fn is_enabled(gpu: &PsxGpu) -> bool {
        !gpu.async_ctx.is_null()
    }

    #[inline(always)]
    fn run_thread_nolock(agpu: &PsxGpuAsync) {
        if agpu.idle.load(Ordering::Relaxed) != 0 {
            agpu.idle.store(0, Ordering::Release);
            crate::threads::kameno_gpu_wake();
        }
    }

    #[inline(always)]
    unsafe fn run_thread(agpu: &PsxGpuAsync) {
        fence(Ordering::SeqCst);
        if agpu.idle.load(Ordering::Acquire) == 0 {
            return;
        }
        unsafe {
            slock_lock(agpu.lock);
            run_thread_nolock(agpu);
            slock_unlock(agpu.lock);
        }
    }

    #[inline(always)]
    fn calc_space_for_add(agpu: &PsxGpuAsync, pos_added: u32) -> i32 {
        let used = pos_added.wrapping_sub(agpu.pos_used.load(Ordering::Acquire));
        (AGPU_BUF_LEN as u32).wrapping_sub(used) as i32
    }

    unsafe fn do_add_pos(
        agpu: &mut PsxGpuAsync,
        list: *const u32,
        list_words: i32,
        pos_added_: &mut u32,
    ) -> i32 {
        let mut pos_added = *pos_added_;
        let mut space = calc_space_for_add(agpu, pos_added);
        if space < list_words {
            return 0;
        }

        let mut pos = (pos_added as usize) & AGPU_BUF_MASK;
        let left = (AGPU_BUF_LEN - pos) as i32;
        if left < list_words {
            unsafe {
                core::ptr::write_bytes(agpu.cmd_buffer.as_mut_ptr().add(pos), 0, left as usize);
            }
            pos_added = pos_added.wrapping_add(left as u32);
            pos = 0;
            space = calc_space_for_add(agpu, pos_added);
        }
        let mut retval = 0;
        if space >= list_words {
            unsafe {
                core::ptr::copy_nonoverlapping(
                    list,
                    agpu.cmd_buffer.as_mut_ptr().add(pos),
                    list_words as usize,
                );
            }
            pos_added = pos_added.wrapping_add(list_words as u32);
            retval = list_words;
        }
        *pos_added_ = pos_added;
        retval
    }

    unsafe fn do_add(agpu: &mut PsxGpuAsync, list: *const u32, list_words: i32) -> i32 {
        let mut pos_added = agpu.pos_added.load(Ordering::Relaxed);
        let ret = unsafe { do_add_pos(agpu, list, list_words, &mut pos_added) };
        agpu.pos_added.store(pos_added, Ordering::Release);
        ret
    }

    unsafe fn do_add_with_wait(agpu: &mut PsxGpuAsync, list: *const u32, list_words: i32) {
        loop {
            if unsafe { do_add(agpu, list, list_words) } != 0 {
                break;
            }
            unsafe {
                slock_lock(agpu.lock);
                run_thread_nolock(agpu);
                while list_words
                    > (AGPU_BUF_LEN as i32)
                        - (agpu
                            .pos_added
                            .load(Ordering::Relaxed)
                            .wrapping_sub(agpu.pos_used.load(Ordering::Acquire))
                            as i32)
                {
                    agpu.wait_mode = WaitMode::Progress;
                    scond_wait(agpu.cond_add, agpu.lock);
                }
                slock_unlock(agpu.lock);
            }
        }
    }

    fn add_draw_area(
        agpu: &mut PsxGpuAsync,
        pos: u32,
        force: bool,
        x0: u16,
        y0: u16,
        x1: u16,
        y1: u16,
    ) {
        let mut pos_area = agpu.pos_area as usize;
        if pos.wrapping_sub(agpu.draw_areas[pos_area].pos) > 1 || force {
            pos_area = (pos_area + 1) & AGPU_AREAS_MASK;
            agpu.pos_area = pos_area as u32;
        }
        agpu.draw_areas[pos_area] = PosDrawArea { pos, x0, y0, x1, y1 };
    }

    fn add_draw_area_e(agpu: &mut PsxGpuAsync, pos: u32, force: bool, ex_regs: &[u32; 8]) {
        add_draw_area(
            agpu,
            pos,
            force,
            (ex_regs[3] & 0x3ff) as u16,
            ((ex_regs[3] >> 10) & 0x1ff) as u16,
            ((ex_regs[4] & 0x3ff) + 1) as u16,
            (((ex_regs[4] >> 10) & 0x1ff) + 1) as u16,
        );
    }

    pub unsafe fn gpu_async_do_cmd_list(
        gpu: &mut PsxGpu,
        list_data: *const u32,
        list_len: c_int,
        cpu_cycles_sum_out: &mut c_int,
        cpu_cycles_last: &mut c_int,
        last_cmd: &mut c_int,
        vram_dirty: &mut c_int,
    ) -> c_int {
        let mut cyc_sum = 0;
        let mut cyc = *cpu_cycles_last;
        let agpu = unsafe { &mut *gpu.async_ctx };
        let mut pos_handled: i32 = 0;
        let mut dst_can_add: i32 = 1;
        let mut cmd: i32 = -1;
        let mut pos: i32 = 0;
        let mut rendered_anything: i32 = 0;
        let mut insert_break = false;

        let mut pos_added = agpu.pos_added.load(Ordering::Relaxed);
        if agpu.idle.load(Ordering::Acquire) != 0
            && pos_added == agpu.pos_used.load(Ordering::Acquire)
        {
            while pos < list_len {
                let ecmd = unsafe { list_data.add(pos as usize).read() };
                cmd = (ecmd >> 24) as i32;
                if cmd < 2 {
                    pos += 1;
                    continue;
                }
                if (cmd & 0xf8) != 0xe0 {
                    break;
                }
                if gpu.ex_regs[(cmd & 7) as usize] == ecmd {
                    pos += 1;
                    continue;
                }
                gpu.ex_regs[(cmd & 7) as usize] = ecmd;
                if cmd == 0xe3 || cmd == 0xe4 {
                    add_draw_area_e(agpu, pos_added, false, &gpu.ex_regs);
                }
                pos += 1;
            }
            pos_handled = pos;
            if pos != 0 {
                unsafe {
                    renderer_do_cmd_list(
                        list_data.cast_mut(),
                        pos,
                        agpu.ex_regs.as_mut_ptr(),
                        &mut cyc_sum,
                        &mut cyc,
                        &mut cmd,
                    );
                }
            }
        }

        'outer: while pos < list_len {
            let list = unsafe { list_data.add(pos as usize) };
            let slist = list.cast::<i16>();
            let mut rendered: i32 = 1;
            let mut skip = false;

            cmd = (unsafe { list.read() } >> 24) as i32;
            let mut len = 1 + i32::from(cmd_lengths[cmd as usize]);
            if pos + len > list_len {
                cmd = -1;
                break;
            }

            match cmd {
                0x02 => {
                    let x = (i32::from(unsafe { slist.add(2).read() }) & 0x3ff) & !0xf;
                    let y = i32::from(unsafe { slist.add(3).read() }) & 0x1ff;
                    let w = ((i32::from(unsafe { slist.add(4).read() }) & 0x3ff) + 0xf) & !0xf;
                    let h = i32::from(unsafe { slist.add(5).read() }) & 0x1ff;
                    let darea = agpu.draw_areas[agpu.pos_area as usize];
                    if x < i32::from(darea.x0)
                        || x + w > i32::from(darea.x1)
                        || y < i32::from(darea.y0)
                        || y + h > i32::from(darea.y1)
                    {
                        add_draw_area(
                            agpu,
                            pos_added,
                            true,
                            x as u16,
                            y as u16,
                            (x + w) as u16,
                            (y + h) as u16,
                        );
                        add_draw_area_e(agpu, pos_added.wrapping_add(1), true, &gpu.ex_regs);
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
                }
                0x30..=0x33 | 0x38..=0x3b => gput_sum(&mut cyc_sum, &mut cyc, GPUT_POLY_BASE_G),
                0x34..=0x37 | 0x3c..=0x3f => {
                    gput_sum(&mut cyc_sum, &mut cyc, GPUT_POLY_BASE_GT);
                    gpu.ex_regs[1] &= !0x1ff;
                    let idx = 4 + ((cmd >> 4) & 1) as usize;
                    gpu.ex_regs[1] |= (unsafe { list.add(idx).read() } >> 16) & 0x1ff;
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
                    let mut cyc_tmp = 0;
                    rendered = unsafe { do_vram_copy_pre(gpu, list, &mut cyc_tmp) };
                    gput_sum(&mut cyc_sum, &mut cyc, cyc_tmp);
                    if rendered == 0 {
                        skip = true;
                    } else {
                        let x = i32::from(unsafe { slist.add(4).read() }) & 0x3ff;
                        let y = i32::from(unsafe { slist.add(5).read() }) & 0x1ff;
                        let w = ((i32::from(unsafe { slist.add(6).read() }) - 1) & 0x3ff) + 1;
                        let h = ((i32::from(unsafe { slist.add(7).read() }) - 1) & 0x1ff) + 1;
                        let darea = agpu.draw_areas[agpu.pos_area as usize];
                        if (w > 2 || h > 1)
                            && (x < i32::from(darea.x0)
                                || x + w > i32::from(darea.x1)
                                || y < i32::from(darea.y0)
                                || y + h > i32::from(darea.y1))
                        {
                            add_draw_area(
                                agpu,
                                pos_added,
                                true,
                                x as u16,
                                y as u16,
                                (x + w) as u16,
                                (y + h) as u16,
                            );
                            add_draw_area_e(agpu, pos_added.wrapping_add(1), true, &gpu.ex_regs);
                        }
                    }
                }
                0xa0..=0xdf => break 'outer,
                0xe0..=0xe2 | 0xe5..=0xe7 => {
                    gpu.ex_regs[(cmd & 7) as usize] = unsafe { list.read() };
                    rendered = 0;
                }
                0xe3 | 0xe4 => {
                    rendered = 0;
                    let w0 = unsafe { list.read() };
                    if gpu.ex_regs[(cmd & 7) as usize] == w0 {
                        skip = true;
                    } else {
                        gpu.ex_regs[(cmd & 7) as usize] = w0;
                        add_draw_area_e(agpu, pos_added, false, &gpu.ex_regs);
                        insert_break = true;
                    }
                }
                _ => {
                    rendered = 0;
                    skip = true;
                }
            }

            rendered_anything |= rendered;
            if dst_can_add != 0 {
                if !skip {
                    let added = unsafe { do_add_pos(agpu, list, len, &mut pos_added) };
                    dst_can_add = added;
                    pos_handled += added;
                } else {
                    pos_handled += len;
                }
            }
            pos += len;
        }

        *cpu_cycles_sum_out += cyc_sum;
        *cpu_cycles_last = cyc;
        *last_cmd = cmd;
        *vram_dirty |= rendered_anything;

        if rendered_anything != 0 && agpu.delayed_flip.src_x != -1 {
            unsafe { gpu_async_try_delayed_flip(gpu, 1) };
        }
        agpu.pos_added.store(pos_added, Ordering::Release);
        if pos_handled != 0 && (rendered_anything != 0 || pos_handled < pos) {
            unsafe { run_thread(agpu) };
        }
        if pos_handled < pos {
            let left = pos - pos_handled;
            unsafe { do_add_with_wait(agpu, list_data.add(pos_handled as usize), left) };
        }
        if insert_break {
            let cmdb = CmdBreak {
                u32s: [FAKECMD_BREAK << 24, 0, 0],
            };
            unsafe { do_add(agpu, cmdb.u32s.as_ptr(), 3) };
        }
        pos
    }

    const NODE_CYCLES: [u8; 256] = {
        let mut t = [0u8; 256];
        let mut i = 0;
        while i < 256 {
            t[i] = match i {
                0x20..=0x23 | 0x28..=0x2b => GPUT_POLY_BASE as u8,
                0x24..=0x27 | 0x2c..=0x2f => GPUT_POLY_BASE_T as u8,
                0x30..=0x33 | 0x38..=0x3b => GPUT_POLY_BASE_G as u8,
                0x34..=0x37 | 0x3c..=0x3f => GPUT_POLY_BASE_GT as u8,
                0x40..=0x47 | 0x50..=0x57 => gput_line(0) as u8,
                0x60..=0x67 => 2,
                0x68..=0x6b => gput_sprite(1, 1) as u8,
                0x70..=0x77 => gput_sprite(8, 8) as u8,
                0x78..=0x7f => gput_sprite(16, 16) as u8,
                0xe0..=0xe2 | 0xe5..=0xe7 => 1,
                _ => 0,
            };
            i += 1;
        }
        t
    };

    #[inline(never)]
    unsafe fn node_start(gpu: &PsxGpu, list: *const u32, len: i32) -> i32 {
        let mut start = 0;
        while start < len {
            let ecmd = unsafe { list.add(start as usize).read() };
            let cmd = (ecmd >> 24) as usize;
            if cmd < 0x20 && cmd != 0x02 && cmd != 0x1f {
                start += 1;
                continue;
            }
            if (cmd & 0xf8) == 0xe0 && gpu.ex_regs[cmd & 7] == ecmd {
                start += 1;
                continue;
            }
            break;
        }
        let mut pos = start;
        while pos < len {
            let cmd = (unsafe { list.add(pos as usize).read() } >> 24) as usize;
            let step = 1 + i32::from(cmd_lengths[cmd]);
            if NODE_CYCLES[cmd] == 0 || pos + step > len {
                return -1;
            }
            pos += step;
        }
        start
    }

    #[inline(never)]
    unsafe fn node_cmds(
        gpu: &mut PsxGpu,
        dst: *mut u32,
        list: *const u32,
        len: i32,
        cyc_sum_p: &mut i32,
        cyc_p: &mut i32,
    ) -> i32 {
        let mut cyc_sum = *cyc_sum_p;
        let mut cyc = *cyc_p;
        let mut rendered_anything = 0;
        let mut pos = 0;
        while pos < len {
            let c = unsafe { list.add(pos as usize) };
            let c0 = unsafe { c.read() };
            let cmd = (c0 >> 24) as usize;
            let n = 1 + i32::from(cmd_lengths[cmd]);
            unsafe { core::ptr::copy_nonoverlapping(c, dst.add(pos as usize), n as usize) };
            let mut k = i32::from(NODE_CYCLES[cmd]);
            if k == 1 {
                gpu.ex_regs[cmd & 7] = c0;
                pos += n;
                continue;
            }
            if k == 2 {
                let slist = c.cast::<i16>();
                let i = if (cmd & 4) != 0 { 6 } else { 4 };
                k = gput_sprite(
                    i32::from(unsafe { slist.add(i).read() }) & 0x3ff,
                    i32::from(unsafe { slist.add(i + 1).read() }) & 0x1ff,
                );
            }
            gput_sum(&mut cyc_sum, &mut cyc, k);
            if (cmd & 0xe4) == 0x24 {
                gpu.ex_regs[1] &= !0x1ff;
                gpu.ex_regs[1] |= (unsafe { c.add(4 + ((cmd >> 4) & 1)).read() } >> 16) & 0x1ff;
            }
            rendered_anything = 1;
            pos += n;
        }
        *cyc_sum_p = cyc_sum;
        *cyc_p = cyc;
        rendered_anything
    }

    #[allow(clippy::too_many_arguments)]
    pub unsafe fn gpu_async_dma_chain(
        gpu: &mut PsxGpu,
        rambase: *const u32,
        addr_p: &mut u32,
        count_p: &mut c_int,
        ld_addr_p: &mut u32,
        ld_count_p: &mut c_int,
        cycles_sum: &mut c_int,
        cycles_last: &mut c_int,
    ) -> c_int {
        let agpu = unsafe { &mut *gpu.async_ctx };
        if (gpu.dma.h != 0 && gpu.dma_start.is_read == 0)
            || (gpu.frameskip.active() && gpu.frameskip.allow())
            || agpu.delayed_flip.src_x != -1
        {
            return 0;
        }

        let mut addr = *addr_p;
        let mut ld_addr = *ld_addr_p;
        let mut pos_added = agpu.pos_added.load(Ordering::Relaxed);
        let mut count = *count_p;
        let mut ld_count = *ld_count_p;
        let mut ret = 0;
        let mut cyc_sum = 0;
        let mut cyc = *cycles_last;
        let mut dirty = false;

        let mut space = calc_space_for_add(agpu, pos_added);
        let mut unpub: u32 = 0;
        let mut unpub_rendered = false;
        while (addr & 0x800000) == 0 {
            let list = unsafe { rambase.add(((addr & 0x1fffff) / 4) as usize) };
            let hdr = unsafe { list.read() };
            let len = (hdr >> 24) as i32;
            if len == 0 {
                addr = hdr & 0xffffff;
                cyc_sum += 10;
                if addr == ld_addr {
                    ret = 1;
                    break;
                }
                if count == ld_count {
                    ld_addr = addr;
                    ld_count *= 2;
                }
                count += 1;
                continue;
            }
            let mut start = 0;
            let mut words = 0;
            let mut fast_done = false;

            {
                let c0 = unsafe { list.add(1).read() };
                let cmd = (c0 >> 24) as usize;
                let mut k = i32::from(NODE_CYCLES[cmd]);

                if k >= 2 && len == 1 + i32::from(cmd_lengths[cmd]) {
                    let ring_pos = (pos_added as usize) & AGPU_BUF_MASK;
                    if ring_pos + (len as usize) > AGPU_BUF_LEN {
                        break;
                    }
                    if space < len {
                        space = calc_space_for_add(agpu, pos_added);
                        if space < len {
                            break;
                        }
                    }
                    let dst = unsafe { agpu.cmd_buffer.as_mut_ptr().add(ring_pos) };
                    let c = unsafe { list.add(1) };
                    for i in 0..(len as usize) {
                        unsafe { dst.add(i).write(c.add(i).read()) };
                    }
                    if k == 2 {
                        let slist = c.cast::<i16>();
                        let i = if (c0 & (4 << 24)) != 0 { 6 } else { 4 };
                        k = gput_sprite(
                            i32::from(unsafe { slist.add(i).read() }) & 0x3ff,
                            i32::from(unsafe { slist.add(i + 1).read() }) & 0x1ff,
                        );
                    }
                    gput_sum(&mut cyc_sum, &mut cyc, k);
                    if (cmd & 0xe4) == 0x24 {
                        gpu.ex_regs[1] &= !0x1ff;
                        gpu.ex_regs[1] |=
                            (unsafe { c.add(4 + (((c0 >> 28) & 1) as usize)).read() } >> 16)
                                & 0x1ff;
                    }
                    pos_added = pos_added.wrapping_add(len as u32);
                    space -= len;
                    dirty = true;
                    unpub += 1;
                    unpub_rendered = true;
                    if unpub >= 48 || space < 64 {
                        agpu.pos_added.store(pos_added, Ordering::Release);
                        unsafe { run_thread(agpu) };
                        unpub = 0;
                        unpub_rendered = false;
                    }
                    addr = hdr & 0xffffff;
                    cyc_sum += 10 + 5 + len;
                    fast_done = true;
                } else {
                    start = unsafe { node_start(gpu, list.add(1), len) };
                    if start < 0 {
                        break;
                    }
                    words = len - start;
                    if words != 0
                        && ((unsafe { list.add((1 + start) as usize).read() } >> 24) & 0xf8) == 0xe0
                        && agpu.idle.load(Ordering::Acquire) != 0
                        && pos_added == agpu.pos_used.load(Ordering::Acquire)
                    {
                        break;
                    }
                    if ((pos_added as usize) & AGPU_BUF_MASK) + (words as usize) > AGPU_BUF_LEN {
                        break;
                    }
                    if space < words {
                        space = calc_space_for_add(agpu, pos_added);
                        if space < words {
                            break;
                        }
                    }
                }
            }

            if !fast_done {
                addr = hdr & 0xffffff;
                cyc_sum += 10;
                if len > 0 {
                    cyc_sum += 5 + len;
                }
                if words != 0 {
                    let dst = unsafe {
                        agpu.cmd_buffer
                            .as_mut_ptr()
                            .add((pos_added as usize) & AGPU_BUF_MASK)
                    };
                    let rendered = unsafe {
                        node_cmds(
                            gpu,
                            dst,
                            list.add((1 + start) as usize),
                            words,
                            &mut cyc_sum,
                            &mut cyc,
                        )
                    };
                    pos_added = pos_added.wrapping_add(words as u32);
                    space -= words;
                    dirty |= rendered != 0;
                    unpub += 1;
                    unpub_rendered |= rendered != 0;
                    if unpub >= 48 || space < 64 {
                        agpu.pos_added.store(pos_added, Ordering::Release);
                        if unpub_rendered {
                            unsafe { run_thread(agpu) };
                        }
                        unpub = 0;
                        unpub_rendered = false;
                    }
                }
            }

            if addr == ld_addr {
                ret = 1;
                break;
            }
            if count == ld_count {
                ld_addr = addr;
                ld_count *= 2;
            }
            count += 1;
        }

        if unpub != 0 {
            agpu.pos_added.store(pos_added, Ordering::Release);
            if unpub_rendered {
                unsafe { run_thread(agpu) };
            }
        }

        *addr_p = addr;
        *count_p = count;
        *ld_addr_p = ld_addr;
        *ld_count_p = ld_count;
        *cycles_sum += cyc_sum;
        *cycles_last = cyc;
        if dirty {
            if gpu.state.draw_display_intersect() {
                gpu.state.set_fb_dirty_display_area(true);
            }
            gpu.state.set_fb_dirty(true);
        }
        ret
    }

    pub unsafe fn gpu_async_try_dma(gpu: &mut PsxGpu, mut data: *const u32, _words: c_int) -> c_int {
        if gpu.async_ctx.is_null() {
            return 0;
        }
        let agpu = unsafe { &mut *gpu.async_ctx };
        let w = gpu.dma.w;
        let mut h = gpu.dma.h;
        let mut pos_added = agpu.pos_added.load(Ordering::Relaxed);
        let used = pos_added.wrapping_sub(agpu.pos_used.load(Ordering::Acquire)) as i32;
        if agpu.idle.load(Ordering::Acquire) != 0 && used == 0 {
            return 0;
        }
        let cmd_words = (core::mem::size_of::<CmdDmaWrite>() / 4) as i32;
        if (AGPU_BUF_LEN as i32) - used < cmd_words + ((w + 1) / 2) * (h + 1) {
            return 0;
        }

        let cmd = CmdDmaWrite {
            cmd: FAKECMD_DMA_WRITE << 24,
            x: gpu.dma.x as i16,
            y: gpu.dma.y as i16,
            w: gpu.dma.w as i16,
            h: gpu.dma.h as i16,
        };
        unsafe { do_add_pos(agpu, (&raw const cmd).cast(), cmd_words, &mut pos_added) };
        if (w & 1) != 0 {
            let mut sdata = data.cast::<u16>();
            while h > 0 {
                unsafe {
                    do_add_pos(agpu, sdata.cast(), w / 2 + 1, &mut pos_added);
                    sdata = sdata.add(w as usize);
                }
                h -= 1;
            }
        } else {
            while h > 0 {
                unsafe {
                    do_add_pos(agpu, data, w / 2, &mut pos_added);
                    data = data.add((w / 2) as usize);
                }
                h -= 1;
            }
        }

        unsafe {
            slock_lock(agpu.lock);
            agpu.pos_added.store(pos_added, Ordering::Release);
            run_thread_nolock(agpu);
            slock_unlock(agpu.lock);
        }
        1
    }

    unsafe fn publish(agpu: &mut PsxGpuAsync, done: u32, flipped: u32) {
        let new_used = agpu.pos_used.load(Ordering::Relaxed).wrapping_add(done);
        agpu.pos_used.store(new_used, Ordering::Release);
        let new_flips = agpu.flips_done.load(Ordering::Relaxed).wrapping_add(flipped);
        agpu.flips_done.store(new_flips, Ordering::Release);
        match agpu.wait_mode {
            WaitMode::Flip => {
                if flipped != 0 {
                    agpu.wait_mode = WaitMode::None;
                    unsafe { scond_signal(agpu.cond_add) };
                }
            }
            WaitMode::Target => {
                if (new_used.wrapping_sub(agpu.pos_target) as i32) >= 0 {
                    agpu.wait_mode = WaitMode::None;
                    unsafe { scond_signal(agpu.cond_add) };
                }
            }
            WaitMode::Progress => {
                agpu.wait_mode = WaitMode::None;
                unsafe { scond_signal(agpu.cond_add) };
            }
            WaitMode::None | WaitMode::Full => {}
        }
    }

    #[inline(never)]
    unsafe fn do_notify_screen_change(gpu: &PsxGpu, cmd: &CmdScreenChange) -> i32 {
        let mut screen = gpu.screen;
        screen.x = cmd.x;
        screen.y = cmd.y;
        screen.hres = cmd.hres;
        screen.vres = cmd.vres;
        screen.src_x = cmd.src_x;
        screen.src_y = cmd.src_y;
        unsafe { renderer_notify_screen_change(&screen) };
        (core::mem::size_of::<CmdScreenChange>() / 4) as i32
    }

    unsafe fn do_set_interlace(cmd: &CmdSetInterlace) -> i32 {
        unsafe {
            renderer_flush_queues();
            renderer_set_interlace(cmd.enable, cmd.is_odd);
        }
        (core::mem::size_of::<CmdSetInterlace>() / 4) as i32
    }

    unsafe fn do_set_field(cmd: &CmdSetField) -> i32 {
        unsafe {
            renderer_flush_queues();
            renderer_set_field(cmd.mode, cmd.i480, cmd.d, cmd.reset);
        }
        (core::mem::size_of::<CmdSetField>() / 4) as i32
    }

    unsafe fn do_dma_write(gpu: &PsxGpu, cmd: &CmdDmaWrite, mut pos: usize) -> i32 {
        let x = i32::from(cmd.x);
        let mut y = i32::from(cmd.y);
        let w = i32::from(cmd.w);
        let mut h = i32::from(cmd.h);
        let agpu = unsafe { &mut *gpu.async_ctx };
        let r6 = agpu.ex_regs[6] & 3;
        let vram = gpu.vram;
        let stride = ((w + 1) / 2) as usize;
        let hdr_words = core::mem::size_of::<CmdDmaWrite>() / 4;

        unsafe { renderer_flush_queues() };

        pos += hdr_words;
        let mut done = hdr_words;
        while h > 0 {
            if stride > AGPU_BUF_LEN - pos {
                done += AGPU_BUF_LEN - pos;
                pos = 0;
            }
            y &= 511;
            unsafe {
                do_vram_line(
                    vram,
                    x,
                    y,
                    agpu.cmd_buffer.as_mut_ptr().add(pos).cast(),
                    w,
                    false,
                    r6,
                );
            }
            pos += stride;
            done += stride;
            h -= 1;
            y += 1;
        }
        unsafe { renderer_update_caches(x, i32::from(cmd.y), w, i32::from(cmd.h), 0) };
        done as i32
    }

    unsafe fn do_flip(list: *const u32, pending: &mut PendingFlip) -> i32 {
        let mut cmd = unsafe { list.cast::<CmdFlip>().read_unaligned() };
        unsafe { renderer_flush_queues() };
        if cmd.frame.ilace != 0 {
            cmd.frame.field = unsafe { renderer_get_field() };
        }
        let ret = if let Some(flip) = unsafe { (*cmd.ops).flip } {
            unsafe { flip(&cmd.frame) }
        } else {
            0
        };
        if ret != 0 {
            pending.ops = cmd.ops;
            pending.parity = (ret - 1) & 1;
            pending.mode = cmd.frame.ilace_mode;
        }
        (core::mem::size_of::<CmdFlip>() / 4) as i32
    }

    unsafe fn pending_allows(cmd: u32, parity: c_int) -> bool {
        if (0x20..0x40).contains(&cmd) {
            let rows = unsafe { renderer_ilace_rows() };
            return rows >= 0 && rows != parity;
        }
        cmd <= 0x01 || (0xe1..=0xe6).contains(&cmd)
    }

    unsafe fn draw_pending(
        agpu: &mut PsxGpuAsync,
        mut pos: u32,
        f: &PendingFlip,
        renderer_dirty: &mut bool,
    ) -> u32 {
        let mut cmds: c_uint = 0;
        let mut words: c_uint = 0;
        let mut cycles_dummy = 0;
        let mut last_cmd = 0;
        let end: c_int;

        loop {
            if agpu.exit.load(Ordering::Acquire) != 0 {
                end = PL_VOUT_END_EXIT;
                break;
            }
            if let Some(done_fn) = unsafe { (*f.ops).done } {
                if unsafe { done_fn() } != 0 {
                    end = PL_VOUT_END_DONE;
                    break;
                }
            }
            let added = agpu.pos_added.load(Ordering::Acquire);
            if added == pos {
                end = PL_VOUT_END_EMPTY;
                break;
            }
            let list = unsafe { agpu.cmd_buffer.as_mut_ptr().add((pos as usize) & AGPU_BUF_MASK) };
            let cmd = unsafe { list.read() } >> 24;
            if cmd == FAKECMD_SET_FIELD {
                let field = unsafe { list.cast::<CmdSetField>().read_unaligned() };
                if field.mode != f.mode || field.i480 == 0 || field.reset != 0 {
                    end = PL_VOUT_END_QUEUE;
                    break;
                }
                pos = pos.wrapping_add(unsafe { do_set_field(&field) } as u32);
                *renderer_dirty = false;
                continue;
            }
            if !unsafe { pending_allows(cmd, f.parity) } {
                end = if cmd >= 0x80 {
                    PL_VOUT_END_QUEUE
                } else {
                    PL_VOUT_END_DRAW
                };
                break;
            }
            let len = 1 + i32::from(cmd_lengths[cmd as usize]);
            if unsafe {
                renderer_do_cmd_list(
                    list,
                    len,
                    agpu.ex_regs.as_mut_ptr(),
                    &mut cycles_dummy,
                    &mut cycles_dummy,
                    &mut last_cmd,
                )
            } != len
            {
                end = PL_VOUT_END_DRAW;
                break;
            }
            pos = pos.wrapping_add(len as u32);
            *renderer_dirty = true;
            if (0x20..0x40).contains(&cmd) {
                cmds += 1;
            }
            words += len as c_uint;
        }
        if let Some(finish_fn) = unsafe { (*f.ops).finish } {
            unsafe { finish_fn(end, cmds, words) };
        }
        pos
    }

    extern "C" fn gpu_async_thread(_unused: *mut c_void) {
        let gpup = unsafe { gpu_mut() };
        let agpu = unsafe { &mut *gpup.async_ctx };
        let mut renderer_dirty = false;

        unsafe { slock_lock(agpu.lock) };
        while agpu.exit.load(Ordering::Relaxed) == 0 {
            let pos_used = agpu.pos_used.load(Ordering::Relaxed);
            let mut len = agpu
                .pos_added
                .load(Ordering::Acquire)
                .wrapping_sub(pos_used) as i32;
            let pos = (pos_used as usize) & AGPU_BUF_MASK;
            let mut cycles_dummy = 0;
            let mut cmd = -1;
            let mut flipped: u32 = 0;
            let mut pending = PendingFlip {
                ops: core::ptr::null(),
                parity: 0,
                mode: 0,
            };

            if len == 0 && !renderer_dirty {
                match agpu.wait_mode {
                    WaitMode::Full | WaitMode::Target | WaitMode::Flip => {
                        agpu.wait_mode = WaitMode::None;
                        unsafe { scond_signal(agpu.cond_add) };
                    }
                    WaitMode::None | WaitMode::Progress => {}
                }
                agpu.idle.store(1, Ordering::Release);
                fence(Ordering::SeqCst);
                if agpu.pos_added.load(Ordering::Acquire) != pos_used {
                    agpu.idle.store(0, Ordering::Release);
                    continue;
                }
                break;
            }
            unsafe { slock_unlock(agpu.lock) };

            if len == 0 && renderer_dirty {
                unsafe { renderer_flush_queues() };
                renderer_dirty = false;
                unsafe { slock_lock(agpu.lock) };
                continue;
            }

            len = len.min((AGPU_BUF_LEN - pos) as i32);
            let mut done = unsafe {
                renderer_do_cmd_list(
                    agpu.cmd_buffer.as_mut_ptr().add(pos),
                    len,
                    agpu.ex_regs.as_mut_ptr(),
                    &mut cycles_dummy,
                    &mut cycles_dummy,
                    &mut cmd,
                )
            };
            renderer_dirty |= done != 0;

            if done != len {
                let list = unsafe { agpu.cmd_buffer.as_ptr().add(pos + done as usize) };
                match cmd as u32 {
                    0x80..=0x9f => {
                        done += unsafe {
                            do_vram_copy(gpup.vram, agpu.ex_regs.as_ptr(), list)
                        };
                    }
                    FAKECMD_SCREEN_CHANGE => {
                        let c = unsafe { list.cast::<CmdScreenChange>().read_unaligned() };
                        done += unsafe { do_notify_screen_change(gpup, &c) };
                    }
                    FAKECMD_SET_INTERLACE => {
                        let c = unsafe { list.cast::<CmdSetInterlace>().read_unaligned() };
                        done += unsafe { do_set_interlace(&c) };
                        renderer_dirty = false;
                    }
                    FAKECMD_SET_FIELD => {
                        let c = unsafe { list.cast::<CmdSetField>().read_unaligned() };
                        done += unsafe { do_set_field(&c) };
                        renderer_dirty = false;
                    }
                    FAKECMD_DMA_WRITE => {
                        let c = unsafe { list.cast::<CmdDmaWrite>().read_unaligned() };
                        done += unsafe { do_dma_write(gpup, &c, pos + done as usize) };
                        renderer_dirty = false;
                    }
                    FAKECMD_BREAK => {
                        done += (core::mem::size_of::<CmdBreak>() / 4) as i32;
                        unsafe { renderer_flush_queues() };
                        renderer_dirty = false;
                    }
                    FAKECMD_FLIP => {
                        let n = unsafe { do_flip(list, &mut pending) };
                        renderer_dirty = false;
                        if !pending.ops.is_null() {
                            if done != 0 {
                                unsafe {
                                    slock_lock(agpu.lock);
                                    publish(agpu, done as u32, 0);
                                    slock_unlock(agpu.lock);
                                }
                            }
                            let start_pos =
                                agpu.pos_used.load(Ordering::Relaxed).wrapping_add(n as u32);
                            let end = unsafe {
                                draw_pending(agpu, start_pos, &pending, &mut renderer_dirty)
                            };
                            unsafe {
                                slock_lock(agpu.lock);
                                let cur_used = agpu.pos_used.load(Ordering::Relaxed);
                                publish(agpu, end.wrapping_sub(cur_used), 1);
                            }
                            continue;
                        }
                        done += n;
                        flipped = 1;
                    }
                    _ => {
                        if done == 0 {
                            done = 1;
                        }
                    }
                }
            }

            unsafe {
                slock_lock(agpu.lock);
                publish(agpu, done as u32, flipped);
            }
            if flipped != 0
                && agpu.pos_added.load(Ordering::Acquire) != agpu.pos_used.load(Ordering::Relaxed)
            {
                crate::threads::kameno_gpu_wake();
                break;
            }
        }
        unsafe { slock_unlock(agpu.lock) };
    }

    pub unsafe fn gpu_async_notify_screen_change(gpu: &mut PsxGpu) {
        if gpu.async_ctx.is_null() {
            return;
        }
        let agpu = unsafe { &mut *gpu.async_ctx };
        if agpu.idle.load(Ordering::Acquire) != 0
            && agpu.pos_added.load(Ordering::Relaxed) == agpu.pos_used.load(Ordering::Acquire)
        {
            unsafe { renderer_notify_screen_change(&gpu.screen) };
            return;
        }
        let cmd = CmdScreenChange {
            cmd: FAKECMD_SCREEN_CHANGE << 24,
            x: gpu.screen.x,
            y: gpu.screen.y,
            src_x: gpu.screen.src_x,
            src_y: gpu.screen.src_y,
            hres: gpu.screen.hres,
            vres: gpu.screen.vres,
        };
        unsafe {
            do_add_with_wait(
                agpu,
                (&raw const cmd).cast(),
                (core::mem::size_of::<CmdScreenChange>() / 4) as i32,
            );
        }
    }

    pub unsafe fn gpu_async_set_interlace(gpu: &mut PsxGpu, enable: c_int, is_odd: c_int) {
        if gpu.async_ctx.is_null() {
            return;
        }
        let agpu = unsafe { &mut *gpu.async_ctx };
        if agpu.idle.load(Ordering::Acquire) != 0
            && agpu.pos_added.load(Ordering::Relaxed) == agpu.pos_used.load(Ordering::Acquire)
        {
            unsafe {
                renderer_flush_queues();
                renderer_set_interlace(enable, is_odd);
            }
            return;
        }
        let cmd = CmdSetInterlace {
            cmd: FAKECMD_SET_INTERLACE << 24,
            enable,
            is_odd,
        };
        unsafe {
            do_add_with_wait(
                agpu,
                (&raw const cmd).cast(),
                (core::mem::size_of::<CmdSetInterlace>() / 4) as i32,
            );
        }
    }

    pub unsafe fn gpu_async_set_field(
        gpu: &mut PsxGpu,
        mode: c_int,
        i480: c_int,
        d: c_int,
        reset: c_int,
    ) {
        if gpu.async_ctx.is_null() {
            return;
        }
        let agpu = unsafe { &mut *gpu.async_ctx };
        if agpu.idle.load(Ordering::Acquire) != 0
            && agpu.pos_added.load(Ordering::Relaxed) == agpu.pos_used.load(Ordering::Acquire)
        {
            unsafe {
                renderer_flush_queues();
                renderer_set_field(mode, i480, d, reset);
            }
            return;
        }
        let cmd = CmdSetField {
            cmd: FAKECMD_SET_FIELD << 24,
            mode,
            i480,
            d,
            reset,
        };
        unsafe {
            do_add_with_wait(
                agpu,
                (&raw const cmd).cast(),
                (core::mem::size_of::<CmdSetField>() / 4) as i32,
            );
        }
    }

    pub unsafe fn gpu_async_flip(
        gpu: &mut PsxGpu,
        ops: *const PlVoutAsync,
        frame: *const PlVoutFrame,
    ) -> bool {
        if gpu.async_ctx.is_null() {
            return false;
        }
        let agpu = unsafe { &mut *gpu.async_ctx };
        unsafe {
            slock_lock(agpu.lock);
            while agpu
                .flips_added
                .load(Ordering::Relaxed)
                .wrapping_sub(agpu.flips_done.load(Ordering::Relaxed))
                >= AGPU_FLIPS_MAX
            {
                // With auto frameskip, retry the latest picture at vblank
                // instead of blocking emulation behind two queued flips.
                // A blanking transition must reach the display immediately.
                if gpu.frameskip.set() < 0 && !(*frame).vram.is_null() {
                    slock_unlock(agpu.lock);
                    return false;
                }
                run_thread_nolock(agpu);
                agpu.wait_mode = WaitMode::Flip;
                scond_wait(agpu.cond_add, agpu.lock);
            }
            slock_unlock(agpu.lock);
        }
        let cmd = CmdFlip {
            cmd: FAKECMD_FLIP << 24,
            ops,
            frame: unsafe { *frame },
        };
        unsafe {
            do_add_with_wait(
                agpu,
                (&raw const cmd).cast(),
                (core::mem::size_of::<CmdFlip>() / 4) as i32,
            );
        }
        let next = agpu.flips_added.load(Ordering::Relaxed).wrapping_add(1);
        agpu.flips_added.store(next, Ordering::Release);
        unsafe { run_thread(agpu) };
        true
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn gpu_async_backlog() -> c_int {
        let gpu = unsafe { gpu_mut() };
        if gpu.async_ctx.is_null() {
            return 0;
        }
        let agpu = unsafe { &*gpu.async_ctx };
        if agpu
            .flips_added
            .load(Ordering::Relaxed)
            .wrapping_sub(agpu.flips_done.load(Ordering::Acquire))
            >= 2
        {
            return 1;
        }
        if agpu.idle.load(Ordering::Acquire) == 0
            && agpu
                .pos_added
                .load(Ordering::Relaxed)
                .wrapping_sub(agpu.pos_used.load(Ordering::Acquire))
                > (AGPU_BUF_LEN as u32 * 3 / 4)
        {
            return 1;
        }
        0
    }

    pub unsafe fn gpu_async_sync_flips(gpu: &mut PsxGpu) {
        if gpu.async_ctx.is_null() {
            return;
        }
        let agpu = unsafe { &*gpu.async_ctx };
        if agpu.flips_added.load(Ordering::Relaxed) != agpu.flips_done.load(Ordering::Acquire) {
            unsafe { gpu_async_sync_nocheck(gpu) };
        }
    }

    unsafe fn gpu_async_sync_nocheck(gpu: &mut PsxGpu) {
        if gpu.async_ctx.is_null() {
            return;
        }
        let agpu = unsafe { &mut *gpu.async_ctx };
        if agpu.idle.load(Ordering::Acquire) != 0
            && agpu.pos_added.load(Ordering::Relaxed) == agpu.pos_used.load(Ordering::Acquire)
        {
            return;
        }
        unsafe {
            slock_lock(agpu.lock);
            if agpu.idle.load(Ordering::Relaxed) != 0
                && agpu.pos_added.load(Ordering::Relaxed) != agpu.pos_used.load(Ordering::Acquire)
            {
                run_thread_nolock(agpu);
            }
            if agpu.idle.load(Ordering::Relaxed) == 0 {
                agpu.wait_mode = WaitMode::Full;
                scond_wait(agpu.cond_add, agpu.lock);
            }
            slock_unlock(agpu.lock);
        }
    }

    pub unsafe fn gpu_async_sync(gpu: &mut PsxGpu) {
        if gpu.async_ctx.is_null() {
            return;
        }
        let agpu = unsafe { &mut *gpu.async_ctx };
        if agpu.idle.load(Ordering::Acquire) == 0
            || agpu.pos_added.load(Ordering::Relaxed) != agpu.pos_used.load(Ordering::Acquire)
        {
            unsafe { gpu_async_sync_nocheck(gpu) };
        }
        let agpu = unsafe { &mut *gpu.async_ctx };
        if agpu.delayed_flip.src_x != -1 {
            let src_x = agpu.delayed_flip.src_x;
            let src_y = agpu.delayed_flip.src_y;
            agpu.delayed_flip.src_x = -1;
            unsafe { vout::vout_update(gpu, src_x, src_y) };
        }
    }

    fn calc_scanout_wait(gpu: &PsxGpu, so_x0: i32, so_y0: i32, pos_to: &mut u32) -> i32 {
        let agpu = unsafe { &*gpu.async_ctx };
        let so_x1 = so_x0 + i32::from(gpu.screen.hres);
        let so_y1 = so_y0 + i32::from(gpu.screen.vres);

        let mut pos = agpu.pos_used.load(Ordering::Acquire);
        if agpu.idle.load(Ordering::Acquire) != 0 && agpu.pos_added.load(Ordering::Relaxed) == pos {
            return 0;
        }
        if agpu.idle.load(Ordering::Relaxed) != 0 {
            return -1;
        }
        if so_x1 > 1024 || so_y1 > 512 {
            return -1;
        }
        let i_start = agpu.pos_area as usize;
        if agpu.draw_areas[(i_start + 1) & AGPU_AREAS_MASK].pos > pos {
            return -1;
        }

        let mut c = 0;
        let mut i = i_start;
        while c < AGPU_AREAS_CNT {
            let a = agpu.draw_areas[i];
            let area_x0 = i32::from(a.x0);
            let area_y0 = i32::from(a.y0);
            let area_x1 = i32::from(a.x1);
            let area_y1 = i32::from(a.y1);
            if !(so_x1 <= area_x0 || area_x1 <= so_x0 || so_y1 <= area_y0 || area_y1 <= so_y0) {
                break;
            }
            pos = agpu.pos_used.load(Ordering::Acquire);
            if pos >= a.pos {
                return 0;
            }
            c += 1;
            i = i.wrapping_sub(1) & AGPU_AREAS_MASK;
        }
        if c == 0 {
            return -1;
        }
        i = (i + 1) & AGPU_AREAS_MASK;
        *pos_to = agpu.draw_areas[i].pos.wrapping_add(1);
        1
    }

    unsafe fn do_scanout_wait(gpu: &mut PsxGpu, check_ret: i32, target: u32) {
        let agpu = unsafe { &mut *gpu.async_ctx };
        if check_ret == 1 {
            unsafe {
                slock_lock(agpu.lock);
                if agpu.idle.load(Ordering::Relaxed) == 0
                    && (agpu.pos_used.load(Ordering::Relaxed).wrapping_sub(target) as i32) < 0
                {
                    agpu.pos_target = target;
                    agpu.wait_mode = WaitMode::Target;
                    scond_wait(agpu.cond_add, agpu.lock);
                }
                slock_unlock(agpu.lock);
            }
        } else {
            unsafe { gpu_async_sync_nocheck(gpu) };
        }
    }

    pub unsafe fn gpu_async_sync_scanout(gpu: &mut PsxGpu) -> c_int {
        if gpu.async_ctx.is_null() {
            return 0;
        }
        let mut target = 0;
        let ret = calc_scanout_wait(
            gpu,
            i32::from(gpu.screen.src_x),
            i32::from(gpu.screen.src_y),
            &mut target,
        );
        if ret == 0 {
            return 0;
        }
        if gpu.frameskip.set() != 0 {
            let agpu = unsafe { &mut *gpu.async_ctx };
            agpu.delayed_flip.src_x = i32::from(gpu.screen.src_x);
            agpu.delayed_flip.src_y = i32::from(gpu.screen.src_y);
            return 1;
        }
        unsafe { do_scanout_wait(gpu, ret, target) };
        0
    }

    pub unsafe fn gpu_async_try_delayed_flip(gpu: &mut PsxGpu, force: c_int) {
        if gpu.async_ctx.is_null() {
            return;
        }
        let agpu = unsafe { &mut *gpu.async_ctx };
        if agpu.delayed_flip.src_x == -1 {
            return;
        }
        let mut target = 0;
        let mut check_ret = calc_scanout_wait(
            gpu,
            i32::from(gpu.screen.src_x),
            i32::from(gpu.screen.src_y),
            &mut target,
        );
        if force != 0 {
            unsafe { do_scanout_wait(gpu, check_ret, target) };
            check_ret = 0;
        }
        if check_ret == 0 {
            let agpu = unsafe { &mut *gpu.async_ctx };
            let src_x = agpu.delayed_flip.src_x;
            let src_y = agpu.delayed_flip.src_y;
            agpu.delayed_flip.src_x = -1;
            unsafe { vout::vout_update(gpu, src_x, src_y) };
        }
    }

    pub unsafe fn gpu_async_sync_ecmds(gpu: &mut PsxGpu) {
        if gpu.async_ctx.is_null() {
            return;
        }
        let agpu = unsafe { &mut *gpu.async_ctx };
        if agpu.idle.load(Ordering::Acquire) != 0
            && agpu.pos_added.load(Ordering::Relaxed) == agpu.pos_used.load(Ordering::Acquire)
        {
            agpu.ex_regs[1..7].copy_from_slice(&gpu.ex_regs[1..7]);
            let pos = agpu.pos_added.load(Ordering::Relaxed);
            add_draw_area_e(agpu, pos, false, &gpu.ex_regs);
            unsafe { renderer_sync_ecmds(agpu.ex_regs.as_mut_ptr()) };
            return;
        }
        unsafe { do_add_with_wait(agpu, gpu.ex_regs.as_ptr().add(1), 6) };
    }

    unsafe fn psx_gpu_async_free(agpu_ptr: *mut PsxGpuAsync) {
        let agpu = unsafe { &mut *agpu_ptr };
        agpu.exit.store(1, Ordering::Release);
        if !agpu.lock.is_null() {
            unsafe {
                slock_lock(agpu.lock);
                if !agpu.cond_use.is_null() {
                    scond_signal(agpu.cond_use);
                }
                slock_unlock(agpu.lock);
            }
        }
        if !agpu.thread.is_null() {
            unsafe { sthread_join(agpu.thread) };
            agpu.thread = core::ptr::null_mut();
        }
        if !agpu.cond_add.is_null() {
            unsafe { scond_free(agpu.cond_add) };
            agpu.cond_add = core::ptr::null_mut();
        }
        if !agpu.cond_use.is_null() {
            unsafe { scond_free(agpu.cond_use) };
            agpu.cond_use = core::ptr::null_mut();
        }
        if !agpu.lock.is_null() {
            unsafe { slock_free(agpu.lock) };
            agpu.lock = core::ptr::null_mut();
        }
        unsafe { dealloc(agpu_ptr.cast(), Layout::new::<PsxGpuAsync>()) };
    }

    pub unsafe fn gpu_async_stop(gpu: &mut PsxGpu) {
        if !gpu.async_ctx.is_null() {
            unsafe {
                gpu_async_sync(gpu);
                psx_gpu_async_free(gpu.async_ctx);
            }
            gpu.async_ctx = core::ptr::null_mut();
        }
    }

    pub unsafe fn gpu_async_enable(gpu: &mut PsxGpu, mut enable: c_int) {
        if enable < 0 {
            enable = c_int::from(unsafe { pcsxr_sthread_core_count } > 1);
        }
        if gpu.async_ctx.is_null() == (enable == 0) {
            return;
        }
        if enable == 0 {
            unsafe { gpu_async_stop(gpu) };
            return;
        }

        let agpu_ptr = unsafe { alloc_zeroed(Layout::new::<PsxGpuAsync>()) }.cast::<PsxGpuAsync>();
        if !agpu_ptr.is_null() {
            let agpu = unsafe { &mut *agpu_ptr };
            agpu.delayed_flip.src_x = -1;
            agpu.delayed_flip.src_y = -1;
            agpu.lock = unsafe { slock_new() };
            agpu.cond_add = unsafe { scond_new() };
            agpu.cond_use = unsafe { scond_new() };
            if !agpu.lock.is_null() && !agpu.cond_add.is_null() && !agpu.cond_use.is_null() {
                gpu.async_ctx = agpu_ptr;
                agpu.thread = unsafe { pcsxr_sthread_create(gpu_async_thread, PCSXRT_GPU) };
            }
            if !agpu.thread.is_null() {
                unsafe { gpu_async_sync_ecmds(gpu) };
                return;
            }
            gpu.async_ctx = core::ptr::null_mut();
            unsafe { psx_gpu_async_free(agpu_ptr) };
        }
        log::error!("ps1: gpu thread init failed");
    }
}

#[cfg(target_os = "none")]
pub use imp::*;
