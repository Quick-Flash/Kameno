// SPDX-License-Identifier: GPL-3.0-or-later

//! GP0 command stream for Unai, ported from gpu_unai/gpulib_if.cpp.

use super::types::*;
#[cfg(target_os = "none")]
mod fast;
#[cfg(target_os = "none")]
mod poly;
#[cfg(target_os = "none")]
mod sprite;

unsafe extern "C" {
    #[cfg(target_os = "none")]
    static unai_fill: Option<unsafe extern "C" fn(*mut u16, i32, i32, i32, i32, u16, i32) -> bool>;
    #[cfg(target_os = "none")]
    fn unai_poly_lit8_invalidate();
    #[cfg(all(feature = "profile", target_os = "none"))]
    fn kameno_gpu_cmd(cmd: u32, start: u32);
}

#[unsafe(no_mangle)]
pub(super) unsafe extern "C" fn renderer_do_cmd_list(
    list: *mut u32,
    count: i32,
    ex_regs: *mut u32,
    cycles_sum: *mut i32,
    cycles_last: *mut i32,
    last_cmd: *mut i32,
) -> i32 {
    // SAFETY: gpulib serializes renderer access. PacketBuffer holds 16 words,
    // longest fixed command holds 12. Callers supply eight extended registers.
    unsafe {
        let packet = (&raw mut GPU_UNAI.packet).cast::<u32>();
        let mut consumed = 0;
        let mut sum = 0;
        let mut last = *cycles_last;
        let mut cmd = 0;
        while consumed < count {
            let start = list.add(consumed as usize);
            cmd = (*start >> 24) as i32;
            let mut length = 1 + i32::from(cmd_lengths[cmd as usize]);
            if length > count - consumed {
                cmd = -1;
                break;
            }
            #[cfg(all(feature = "profile", target_os = "none"))]
            let timestamp = super::kameno_cycles();

            if !(0x20..0x40).contains(&cmd) {
                reset_poly();
                start.copy_to_nonoverlapping(packet, length as usize);
            }
            match cmd {
                0x1f | 0x80..=0xdf => break,
                0xe1..=0xe6 => {
                    *ex_regs.add((cmd & 7) as usize) = *packet;
                    setting(*packet);
                }
                0x48..=0x4f | 0x58..=0x5f => {
                    // Each segment reuses previous endpoint and optionally its color.
                    let stride = if cmd & 0x10 != 0 { 2 } else { 1 };
                    let line = (cmd & !8) as u32;
                    let mut position = 2;
                    loop {
                        draw(line, &mut sum, &mut last);
                        position += stride;
                        if position >= count - consumed {
                            cmd = -1;
                            break;
                        }
                        let next = start.add(position as usize);
                        if *next & 0xf000_f000 == 0x5000_5000 {
                            length = position + 1;
                            break;
                        }
                        packet
                            .add(2)
                            .copy_to(packet.add(2 - stride as usize), stride as usize);
                        if stride > count - consumed - position {
                            cmd = -1;
                            break;
                        }
                        next.copy_to_nonoverlapping(packet.add(2), stride as usize);
                    }
                    if cmd == -1 {
                        break;
                    }
                }
                0x20..=0x3f => {
                    draw_poly(cmd as u32, start, &mut sum, &mut last);
                }
                0x02 | 0x40..=0x43 | 0x50..=0x53 | 0x60..=0x6b | 0x70..=0x7f => {
                    draw(cmd as u32, &mut sum, &mut last);
                }
                _ => {}
            }
            #[cfg(all(feature = "profile", target_os = "none"))]
            kameno_gpu_cmd(cmd as u32, timestamp);
            consumed += length;
        }
        let page = ex_regs.add(1);
        *page = (*page & !0x1ff) | (GPU_UNAI.gp1 & 0x1ff);
        *cycles_sum = (*cycles_sum).wrapping_add(sum);
        *cycles_last = last;
        *last_cmd = cmd;
        consumed
    }
}

#[unsafe(no_mangle)]
pub(super) unsafe extern "C" fn renderer_sync_ecmds(regs: *mut u32) {
    let (mut sum, mut last, mut cmd) = (0, 0, 0);
    unsafe {
        renderer_do_cmd_list(regs.add(1), 6, regs, &mut sum, &mut last, &mut cmd);
    }
}

// Prefix shared with unai_poly_inn and ESP32-P4 span assembly.
#[repr(C)]
struct Inner {
    texture: *mut u16,
    clut: *mut u16,
    uv: [u32; 2],
    mask: u32,
    unused: u32,
    increments: [i32; 2],
    light: [u8; 4],
    color: u32,
    gouraud: [u64; 2],
    pixel: u16,
    phase: u8,
    skip: u8,
}

#[repr(C)]
struct Field {
    mode: i8,
    i480: u8,
    displayed: u8,
    src_y: u8,
    lines: u8,
    track: u8,
    last: u8,
}

#[repr(C, align(32))]
struct Unai {
    gp1: u32,
    packet: [u32; 16],
    vram: *mut u16,
    window_word: u32,
    window: [u8; 4],
    area: [u16; 4],
    offset: [i16; 2],
    inner: Inner,
    dither32: [u32; 4],
    dither16: [[i16; 4]; 4],
    clut_x: i32,
    clut_y: i32,
    field: Field,
    blend: u8,
    texture_mode: u8,
    masking: u8,
    msb: u16,
    config: [u8; 2],
    light_lut: [u8; 1024],
    poly_clut: u32,
    poly_page: u32,
}

// Only the renderer thread accesses this state. gpulib serializes commands.
static mut GPU_UNAI: Unai = unsafe { core::mem::zeroed() };

// Caller holds exclusive renderer access for the duration of the borrow.
unsafe fn renderer_state<'a>() -> &'a mut Unai {
    unsafe { &mut *core::ptr::addr_of_mut!(GPU_UNAI) }
}

#[unsafe(no_mangle)]
pub(super) unsafe extern "C" fn renderer_init() -> i32 {
    unsafe {
        (&raw mut GPU_UNAI).write_bytes(0, 1);
        reset_poly();
        GPU_UNAI.vram = (*super::GPU.0.get()).vram;
        GPU_UNAI.window = [0, 0, 255, 255];
        GPU_UNAI.inner.mask = 0xff00_00ff;
        set_texture(0);
        GPU_UNAI.field.mode = GPU_ILACE_AUTO as i8;
        let matrix = [
            [-4, 0, -3, 1],
            [2, -2, 3, -1],
            [-3, 1, -4, 0],
            [3, -1, 2, -2],
        ];
        for (y, row) in matrix.iter().enumerate() {
            GPU_UNAI.dither16[y] = row.map(|v| v * 16);
            GPU_UNAI.dither32[y] = u32::from_le_bytes(row.map(|v| (v * 16) as u8));
        }
        for (i, value) in renderer_state().light_lut.iter_mut().enumerate() {
            *value = ((i / 32) * (i % 32) / 16).min(31) as u8;
        }
    }
    0
}

#[unsafe(no_mangle)]
pub(super) unsafe extern "C" fn renderer_finish() {}

#[unsafe(no_mangle)]
pub(super) unsafe extern "C" fn renderer_flush_queues() {}

#[cfg(target_os = "none")]
#[repr(C)]
struct Lit8SprCache {
    table: [u32; 256],
    clut: *const u16,
    color: u32,
    valid: bool,
}

#[cfg(target_os = "none")]
#[unsafe(link_section = ".bss.psram")]
static mut LIT8_SPR: Lit8SprCache = Lit8SprCache {
    table: [0; 256],
    clut: core::ptr::null(),
    color: 0,
    valid: false,
};

#[unsafe(no_mangle)]
pub(super) unsafe extern "C" fn renderer_update_caches(_: i32, _: i32, _: i32, _: i32, _: i32) {
    #[cfg(target_os = "none")]
    unsafe {
        unai_poly_lit8_invalidate();
        sprite::unai_sprite_invalidate();
        LIT8_SPR.valid = false;
    }
}

#[unsafe(no_mangle)]
pub(super) unsafe extern "C" fn renderer_set_config(config: *const RearmedCbs) {
    unsafe {
        let config = &*config;
        let opts = &config.gpu_unai;
        GPU_UNAI.vram = (*super::GPU.0.get()).vram;
        reset_poly();
        GPU_UNAI.config = [
            ((opts.ilace_force as u8 & 7) << 1)
                | ((opts.lighting as u8 & 1) << 4)
                | ((opts.fast_lighting as u8 & 1) << 5)
                | ((opts.blending as u8 & 1) << 6)
                | (u8::from(config.dithering != 0) << 7),
            ((config.dithering >> 1) & 1) | ((opts.old_renderer as u8 & 1) << 1),
        ];
        renderer_set_interlace(0, 0);
    }
}

#[unsafe(no_mangle)]
pub(super) unsafe extern "C" fn renderer_set_interlace(_: i32, _: i32) {
    unsafe { renderer_notify_screen_change(&raw const (*super::GPU.0.get()).screen) }
}

#[unsafe(no_mangle)]
pub(super) unsafe extern "C" fn renderer_notify_screen_change(screen: *const PsxGpuScreen) {
    unsafe {
        GPU_UNAI.field.src_y = (*screen).src_y as u8 & 1;
        update_field();
    }
}

#[unsafe(no_mangle)]
pub(super) unsafe extern "C" fn renderer_set_field(mode: i32, i480: i32, d: i32, reset: i32) {
    unsafe {
        GPU_UNAI.field.mode = mode as i8;
        GPU_UNAI.field.i480 = i480 as u8;
        GPU_UNAI.field.displayed = d as u8;
        if reset != 0 {
            GPU_UNAI.field.last = 0;
        }
        update_field();
    }
}

#[unsafe(no_mangle)]
pub(super) unsafe extern "C" fn renderer_get_field() -> i32 {
    unsafe { i32::from(GPU_UNAI.field.last) }
}

#[unsafe(no_mangle)]
pub(super) unsafe extern "C" fn renderer_ilace_rows() -> i32 {
    unsafe {
        if GPU_UNAI.field.lines != 0 && GPU_UNAI.inner.skip == 1 {
            i32::from(GPU_UNAI.inner.phase)
        } else {
            -1
        }
    }
}

#[cold]
unsafe fn update_field() {
    unsafe {
        let state = renderer_state();
        let field = &mut state.field;
        let mode = i32::from(field.mode);
        let track = field.i480 != 0 && matches!(mode, GPU_ILACE_BOB | GPU_ILACE_WEAVE);
        let filter = track && (mode == GPU_ILACE_BOB || state.gp1 & 0x400 == 0);
        field.track = u8::from(track);
        field.lines = u8::from(filter);
        let inner = &mut state.inner;
        inner.phase = 0;
        inner.skip = (state.config[0] >> 1) & 7;
        if filter {
            inner.skip = 1;
            inner.phase = (field.src_y ^ field.displayed ^ 1) & 1;
        } else if mode == GPU_ILACE_DISCARD
            || (mode == GPU_ILACE_AUTO && (*super::GPU.0.get()).state.downscale_enable())
        {
            inner.skip |= field.i480;
        }
    }
}

unsafe fn set_texture(page: u16) {
    unsafe {
        let state = renderer_state();
        state.gp1 = (state.gp1 & !0x1ff) | u32::from(page & 0x1ff);
        let mode = ((page >> 7) & 3).min(2);
        let x = ((page & 15) << 6) + (u16::from(state.window[0]) >> (2 - mode));
        let y = ((page & 16) << 4) + u16::from(state.window[1]);
        state.blend = ((page >> 2) & 24) as u8;
        state.texture_mode = ((mode + 1) << 5) as u8;
        state.inner.texture = state
            .vram
            .wrapping_add(y as usize * VRAM_STRIDE + x as usize);
    }
}

unsafe fn set_clut(clut: u16) {
    unsafe {
        let state = renderer_state();
        state.clut_x = i32::from((clut & 63) << 4);
        state.clut_y = i32::from((clut >> 6) & 511);
        state.inner.clut = state
            .vram
            .wrapping_add(state.clut_y as usize * VRAM_STRIDE + state.clut_x as usize);
    }
}

unsafe fn setting(word: u32) {
    unsafe {
        match word >> 24 {
            0xe1 => {
                let changed = (GPU_UNAI.gp1 ^ word) & 0x7ff;
                if changed != 0 {
                    GPU_UNAI.gp1 = (GPU_UNAI.gp1 & !0x7ff) | (word & 0x7ff);
                    set_texture(word as u16);
                    if changed & 0x400 != 0 {
                        update_field();
                    }
                }
            }
            0xe2 if word != GPU_UNAI.window_word => {
                GPU_UNAI.window_word = word;
                let mask = |bits: u32| ((8u32 << (bits & 31).trailing_zeros().min(5)) - 1) as u8;
                let x = mask(word);
                let y = mask(word >> 5);
                GPU_UNAI.window = [(word >> 7) as u8 & !x, (word >> 12) as u8 & !y, x, y];
                GPU_UNAI.inner.mask = (u32::from(y) << 24) | u32::from(x);
                set_texture(GPU_UNAI.gp1 as u16);
            }
            0xe3 | 0xe4 => {
                let end = usize::from(word >> 24 == 0xe4);
                GPU_UNAI.area[end * 2] = (word & 1023) as u16 + end as u16;
                GPU_UNAI.area[end * 2 + 1] = ((word >> 10) & 1023) as u16 + end as u16;
            }
            0xe5 => {
                GPU_UNAI.offset = [(word << 5) as i16 >> 5, (word >> 6) as i16 >> 5];
            }
            0xe6 => {
                GPU_UNAI.masking = (word as u8 & 2) << 1;
                GPU_UNAI.msb = (word as u16 & 1) << 8;
            }
            _ => {}
        }
    }
}

unsafe fn reset_poly() {
    unsafe {
        GPU_UNAI.poly_clut = u32::MAX;
        GPU_UNAI.poly_page = u32::MAX;
    }
}

#[cfg(any(target_os = "none", test))]
#[inline(always)]
unsafe fn approx_flat(packet: *const u32, step: usize, vertices: usize, limit: u32) -> Option<u32> {
    let first = unsafe { packet.read() };
    // Uniform lighting needs no channel ranges or averaging.
    let mut start = 1;
    while start < vertices && (first ^ unsafe { packet.add(start * step).read() }) & 0xffffff == 0 {
        start += 1;
    }
    if start == vertices {
        return Some(first & 0xfff8f8f8);
    }
    let mut lo_r = first & 255;
    let mut hi_r = lo_r;
    let mut sum_r = lo_r * start as u32;
    let mut lo_g = (first >> 8) & 255;
    let mut hi_g = lo_g;
    let mut sum_g = lo_g * start as u32;
    let mut lo_b = (first >> 16) & 255;
    let mut hi_b = lo_b;
    let mut sum_b = lo_b * start as u32;
    for v in start..vertices {
        let c = unsafe { packet.add(v * step).read() };
        let r = c & 255;
        let g = (c >> 8) & 255;
        let b = (c >> 16) & 255;
        lo_r = lo_r.min(r);
        hi_r = hi_r.max(r);
        lo_g = lo_g.min(g);
        hi_g = hi_g.max(g);
        lo_b = lo_b.min(b);
        hi_b = hi_b.max(b);
        if (hi_r - lo_r) | (hi_g - lo_g) | (hi_b - lo_b) > limit {
            return None;
        }
        sum_r += r;
        sum_g += g;
        sum_b += b;
    }
    let (r, g, b) = if vertices == 4 {
        (sum_r >> 2, sum_g >> 2, sum_b >> 2)
    } else {
        ((sum_r * 0x5556) >> 16, (sum_g * 0x5556) >> 16, (sum_b * 0x5556) >> 16)
    };
    Some((first & 0xff00_0000) | ((r & 0xf8) | ((g & 0xf8) << 8) | ((b & 0xf8) << 16)))
}

fn needs_light(color: u32) -> bool {
    color & 0xf8f8f8 != 0x808080
}

unsafe fn draw_poly(cmd: u32, words: *const u32, sum: &mut i32, last: &mut i32) {
    unsafe {
        let flags = GPU_UNAI.config[0];
        let blend = if flags & 64 != 0 && cmd & 2 != 0 {
            u32::from(GPU_UNAI.blend) | 2
        } else {
            0
        };
        let msb = u32::from(GPU_UNAI.msb);
        let shaded = cmd & 16 != 0;
        let textured = cmd & 4 != 0;
        let light = flags & 16 != 0 && cmd & 1 == 0;
        let quad = cmd & 8 != 0;
        let dither = flags & 128 != 0
            && (shaded || cmd & 1 == 0)
            && (GPU_UNAI.config[1] & 1 != 0 || GPU_UNAI.gp1 & 512 != 0);
        if textured {
            let page = *words.add(if shaded { 5 } else { 4 }) >> 16;
            if page != GPU_UNAI.poly_page {
                GPU_UNAI.poly_page = page;
                set_texture(page as u16);
            }
            if quad && !dither {
                let stride = if shaded { 3 } else { 2 };
                if (*words.add(1) ^ *words.add(1 + stride)) & 0xffff_0000 == 0 {
                    let packet = (&raw mut GPU_UNAI.packet).cast::<u32>();
                    let count = if shaded {
                        super::prim::prim_try_simplify_quad_gt(packet.cast(), words.cast())
                    } else {
                        super::prim::prim_try_simplify_quad_t(packet.cast(), words.cast())
                    };
                    if count > 0 {
                        GPU_UNAI.poly_clut = u32::MAX;
                        for i in 0..count {
                            if i != 0 {
                                packet.add(i as usize * 4).copy_to_nonoverlapping(packet, 4);
                            }
                            draw(GPU_UNAI.packet[0] >> 24, sum, last);
                        }
                        return;
                    }
                }
            }
            let clut = *words.add(2) >> 16;
            if clut != GPU_UNAI.poly_clut {
                GPU_UNAI.poly_clut = clut;
                set_clut(clut as u16);
            }
        }
        let mut index = msb | u32::from(GPU_UNAI.masking) | (u32::from(dither) << 9);
        if blend != 0 {
            index |= u32::from(GPU_UNAI.blend) | 2;
        }
        if textured {
            index |= u32::from(GPU_UNAI.texture_mode);
        }
        #[cfg_attr(not(target_os = "none"), allow(unused_mut))]
        let mut color = *words;
        let mut gouraud = shaded && (!textured || light);
        let mut lighting = light && textured;
        if gouraud {
            let step = if textured { 3 } else { 2 };
            let vertices = if quad { 4 } else { 3 };
            #[cfg(target_os = "none")]
            {
                let limit = if textured && GPU_UNAI.texture_mode == 0x40 {
                    128
                } else {
                    64
                };
                if let Some(flat_col) = approx_flat(words, step, vertices, limit) {
                    color = flat_col;
                    gouraud = false;
                }
            }
            #[cfg(not(target_os = "none"))]
            {
                if (textured || !dither)
                    && (1..vertices).all(|i| (color ^ *words.add(i * step)) & 0xf8f8f8 == 0)
                {
                    gouraud = false;
                }
            }
            if !gouraud && !dither && !needs_light(color) {
                lighting = false;
            }
        } else if !shaded && lighting && flags & 32 != 0 {
            let rgb = color.to_le_bytes();
            lighting = rgb[0] <= 95 || rgb[1] <= 95 || rgb[2] <= 95;
        }
        if gouraud {
            index |= 129;
        } else if lighting {
            index |= 1;
        }
        polygon(index, quad, textured, shaded, words, color);
        let cycles = match (shaded, textured) {
            (false, false) => GPUT_POLY_BASE,
            (false, true) => GPUT_POLY_BASE_T,
            (true, false) => GPUT_POLY_BASE_G,
            (true, true) => GPUT_POLY_BASE_GT,
        };
        gput_sum(sum, last, cycles);
    }
}

unsafe fn draw(cmd: u32, sum: &mut i32, last: &mut i32) {
    unsafe {
        let flags = GPU_UNAI.config[0];
        let blend = if flags & 64 != 0 && cmd & 2 != 0 {
            u32::from(GPU_UNAI.blend) | 2
        } else {
            0
        };
        let base = blend | u32::from(GPU_UNAI.masking);
        let msb = u32::from(GPU_UNAI.msb);
        let shaded = cmd & 16 != 0;
        let textured = cmd & 4 != 0;
        let light = flags & 16 != 0 && cmd & 1 == 0;
        let cycles = match cmd {
            2 => {
                fill();
                let size = GPU_UNAI.packet[2];
                gput_fill((size & 1023) as i32, ((size >> 16) & 511) as i32)
            }
            0x40..=0x5f => {
                line(base | msb, shaded);
                gput_line(0)
            }
            _ => {
                let size = match cmd & 24 {
                    8 => 0x10001,
                    16 => 0x80008,
                    24 => 0x100010,
                    _ => 0,
                };
                if size != 0 {
                    GPU_UNAI.packet[2 + usize::from(textured)] = size;
                }
                let index = if textured {
                    set_clut((GPU_UNAI.packet[2] >> 16) as u16);
                    base | msb
                        | u32::from(GPU_UNAI.texture_mode)
                        | u32::from(light && needs_light(GPU_UNAI.packet[0]))
                } else {
                    base | msb
                };
                rectangle(index, textured)
            }
        };
        gput_sum(sum, last, cycles);
    }
}

fn rgb15(color: u32) -> u16 {
    (((color & 0xf80000) >> 9) | ((color & 0xf800) >> 6) | ((color & 0xf8) >> 3)) as u16
}

unsafe fn fill() {
    unsafe {
        let state = renderer_state();
        let xy = state.packet[1];
        let size = state.packet[2];
        let x = i32::from(xy as i16) & !15;
        let y = i32::from((xy >> 16) as i16);
        let right = (x + (((size as i32 & 1023) + 15) & !15)).min(1024);
        let bottom = (y + ((size >> 16) & 511) as i32).min(512);
        let x = x.max(0);
        let y = y.max(0);
        if right <= x || bottom <= y {
            return;
        }
        let color = rgb15(state.packet[0]);
        let step = 1 + i32::from(state.field.lines);
        let first = y + ((y ^ i32::from(state.inner.phase)) & (step - 1));
        if first >= bottom {
            return;
        }
        if step == 2 {
            state.field.last = state.inner.phase;
        }
        #[cfg(target_os = "none")]
        if state.inner.phase == 0
            && let Some(fast) = unai_fill
            && fast(state.vram, x, y, right - x, bottom - y, color, step)
        {
            return;
        }
        for row in (first..bottom).step_by(step as usize) {
            let dst = state.vram.add(row as usize * VRAM_STRIDE + x as usize);
            #[cfg(target_os = "none")]
            fast::unai_poly_fill(dst, (right - x) as u32, u32::from(color));
            #[cfg(not(target_os = "none"))]
            core::slice::from_raw_parts_mut(dst, (right - x) as usize).fill(color);
        }
    }
}

unsafe fn rectangle(index: u32, textured: bool) -> i32 {
    unsafe {
        let state = renderer_state();
        let xy = state.packet[1];
        let size = state.packet[2 + usize::from(textured)];
        let coord =
            |value: u32, offset: i16| ((value as i16).wrapping_add(offset) << 5 >> 5) as i32;
        let x = coord(xy, state.offset[0]);
        let y = coord(xy >> 16, state.offset[1]);
        let right = (x + (size & 1023) as i32).min(i32::from(state.area[2]));
        let bottom = (y + ((size >> 16) & 511) as i32).min(i32::from(state.area[3]));
        let left = x.max(i32::from(state.area[0]));
        let top = y.max(i32::from(state.area[1]));
        let width = right - left;
        let height = bottom - top;
        if width <= 0 || height <= 0 {
            return gput_sprite(0, 0);
        }
        let dst = state.vram.add(top as usize * VRAM_STRIDE + left as usize);
        let phase = i32::from(state.inner.phase);
        if state.field.lines != 0 && (height >= 2 || (top ^ phase) & 1 == 0) {
            state.field.last = state.inner.phase;
        }
        state.inner.increments = [top + phase, bottom + phase];
        let color = state.packet[0];
        if textured {
            let uv = state.packet[2];
            state.inner.uv = [
                (uv & 255) + (left - x) as u32,
                ((uv >> 8) & 255) + (top - y) as u32,
            ];
            state.inner.color = color & 0xffffff;
            state.inner.light = color.to_le_bytes().map(|c| c >> 3);
            sprite(state, index, dst, width, height);
        } else {
            tile(state, index, dst, width, height);
        }
        gput_sprite(width, height)
    }
}

unsafe fn line(cf: u32, shaded: bool) {
    unsafe {
        let state = renderer_state();
        let vertex = |xy: u32, rgb: u32| {
            let coord = |v: u32| i32::from((v as i16) << 5 >> 5);
            [
                coord(xy) + i32::from(state.offset[0]),
                coord(xy >> 16) + i32::from(state.offset[1]),
                (rgb & 255) as i32,
                ((rgb >> 8) & 255) as i32,
                ((rgb >> 16) & 255) as i32,
            ]
        };
        let mut a = vertex(state.packet[1], state.packet[0]);
        let mut b = vertex(state.packet[2 + usize::from(shaded)], state.packet[2]);
        if a[1] > b[1] {
            core::mem::swap(&mut a, &mut b);
        }
        if (b[0] - a[0]).abs() >= 1024 || b[1] - a[1] >= 512 {
            return;
        }
        // Clip Y before X, preserving original 16.16 shaded endpoint rounding.
        for axis in [1, 0] {
            let low = i32::from(state.area[axis]);
            let high = i32::from(state.area[axis + 2]) - 1;
            if high < low || a[axis].max(b[axis]) < low || a[axis].min(b[axis]) > high {
                return;
            }
            let delta: [i32; 5] = core::array::from_fn(|i| b[i] - a[i]);
            for point in [&mut a, &mut b] {
                let clipped = point[axis].clamp(low, high);
                let distance = clipped - point[axis];
                if distance == 0 {
                    continue;
                }
                for i in 0..5 {
                    if i != axis {
                        point[i] += if shaded {
                            (delta[i] * ((distance << 16) / delta[axis])) >> 16
                        } else {
                            delta[i] * distance / delta[axis]
                        };
                    }
                }
                point[axis] = clipped;
            }
        }
        let dx = (b[0] - a[0]).abs();
        let dy = b[1] - a[1];
        let sx = (b[0] - a[0]).signum();
        let major = dx.max(dy);
        let mut minor = dx.min(dy);
        let mut color: [i32; 3] = core::array::from_fn(|i| a[i + 2] << 16);
        let increment: [i32; 3] =
            core::array::from_fn(|i| (b[i + 2] - a[i + 2]) * (65536 / major.max(1)));
        let flat = rgb15(state.packet[0]);
        let stride = VRAM_STRIDE as i32;
        let (mut step, mut across) = if dx > dy { (sx, stride) } else { (stride, sx) };
        let mut pos = a[1] * stride + a[0];
        let mut span = |pos: &mut i32, count: i32, step: i32| {
            for _ in 0..count {
                if state.field.lines == 0 || (*pos / stride) & 1 == i32::from(state.inner.phase) {
                    if state.field.lines != 0 {
                        state.field.last = state.inner.phase;
                    }
                    let pixel = if shaded {
                        (color[0] >> 19 | (color[1] >> 19) << 5 | (color[2] >> 19) << 10) as u16
                    } else {
                        flat
                    };
                    write_pixel(state.vram.wrapping_offset(*pos as isize), cf, pixel);
                }
                if shaded {
                    for i in 0..3 {
                        color[i] += increment[i];
                    }
                }
                *pos += step;
            }
        };
        if minor == 0 || dx == dy {
            span(
                &mut pos,
                major + 1,
                if dx == dy { stride + sx } else { step },
            );
            return;
        }
        if major < 2 * minor {
            minor = major - minor;
            step += across;
            across = -across;
        }
        let length = major / minor;
        let remainder = major % minor;
        let mut error = remainder - 2 * minor + (length & 1) * minor;
        let end = length / 2 + 1;
        let first = end - i32::from(length & 1 == 0 && remainder == 0);
        span(&mut pos, first, step);
        for _ in 1..minor {
            pos += across;
            error += 2 * remainder;
            let extra = error > 0;
            if extra {
                error -= 2 * minor;
            }
            span(&mut pos, length + i32::from(extra), step);
        }
        pos += across;
        span(&mut pos, end, step);
    }
}

// Vertex components in packet order after unpacking X, Y, U, V, R, G, B.
type Vertex = [i32; 7];

unsafe fn polygon(
    index: u32,
    quad: bool,
    textured: bool,
    shaded: bool,
    words: *const u32,
    flat_color: u32,
) {
    unsafe {
        let state = renderer_state();
        if textured {
            state.inner.color = flat_color & 0xffffff;
        } else {
            state.inner.pixel = rgb15(flat_color);
        }
        #[cfg(target_os = "none")]
        {
            #[cfg(feature = "profile")]
            let t0 = super::kameno_cycles();
            if fast::begin(state, index, quad, shaded, words) {
                #[cfg(feature = "profile")]
                crate::threads::prof_add(usize::from(index != 0x2a1 && index != 0x0a1), t0);
                return;
            }
        }
        let mut vertices = [[0; 7]; 4];
        let count = if quad { 4 } else { 3 };
        let stride = 1 + usize::from(textured) + usize::from(shaded);
        #[cfg(target_os = "none")]
        let mut min_uv = [255; 2];
        #[cfg(target_os = "none")]
        let mut max_uv = [0; 2];
        for (i, vertex) in vertices[..count].iter_mut().enumerate() {
            let xy = *words.add(i * stride + 1);
            vertex[0] = (xy << 21) as i32 >> 21;
            vertex[1] = (xy << 5) as i32 >> 21;
            if textured {
                let uv = (*words.add(i * stride + 2)).to_le_bytes();
                for k in 0..2 {
                    vertex[k + 2] = i32::from(uv[k]);
                    #[cfg(target_os = "none")]
                    {
                        min_uv[k] = min_uv[k].min(vertex[k + 2]);
                        max_uv[k] = max_uv[k].max(vertex[k + 2]);
                    }
                }
            }
            if index & 128 != 0 {
                let color = (*words.add(i * stride)).to_le_bytes();
                for k in 0..3 {
                    vertex[k + 4] = i32::from(color[k]);
                }
            }
        }
        #[cfg(target_os = "none")]
        let logical = textured && logical_reads(state, min_uv[0] - 1, max_uv[0] + 1);
        for pass in 0..count - 2 {
            triangle(
                state,
                index,
                #[cfg(target_os = "none")]
                logical,
                [vertices[pass], vertices[pass + 1], vertices[pass + 2]],
                textured,
                index & 128 != 0,
            );
        }
    }
}

fn pack_rgb(values: &Vertex, increment: bool) -> u64 {
    let mut packed = 0;
    for i in 0..3 {
        let value = values[i + 4];
        let channel = (value >> 2) + i32::from(increment && value < 0);
        packed |= u64::from(channel as u16) << (16 * i);
    }
    packed
}

#[unsafe(no_mangle)]
pub static UNAI_INV_DY: [i32; 512] = {
    let mut t = [0i32; 512];
    let mut i = 1usize;
    while i < 512 {
        t[i] = (1i32 << 20) / (i as i32);
        i += 1;
    }
    t
};

#[unsafe(no_mangle)]
pub static UNAI_INV31: [i32; 2048] = {
    let mut t = [0i32; 2048];
    t[1] = i32::MAX;
    let mut i = 2usize;
    while i < 2048 {
        t[i] = ((1u32 << 31) / (i as u32)) as i32;
        i += 1;
    }
    t
};

unsafe fn triangle(
    state: &mut Unai,
    index: u32,
    #[cfg(target_os = "none")] logical: bool,
    mut vertices: [Vertex; 3],
    textured: bool,
    shaded: bool,
) {
    let area = state.area.map(i32::from);
    for axis in 0..2 {
        let low = vertices[0][axis]
            .min(vertices[1][axis])
            .min(vertices[2][axis]);
        let high = vertices[0][axis]
            .max(vertices[1][axis])
            .max(vertices[2][axis]);
        let offset = ((low + i32::from(state.offset[axis])) << 21 >> 21) - low;
        if high - low >= [1024, 512][axis]
            || low + offset >= area[axis + 2]
            || high + offset <= area[axis]
        {
            return;
        }
        for vertex in &mut vertices {
            vertex[axis] += offset;
        }
    }
    // Stable Y order preserves Unai's tie breaking for horizontal edges.
    for (a, b) in [(0, 1), (1, 2), (0, 1)] {
        if vertices[a][1] > vertices[b][1] {
            vertices.swap(a, b);
        }
    }
    let [top, mid, bottom] = vertices;
    let height = bottom[1] - top[1];
    let split = bottom[1] - mid[1];
    let cross = |i: usize| (bottom[i] - mid[i]) * height - (bottom[i] - top[i]) * split;
    let determinant = cross(0);
    if determinant == 0 {
        return;
    }
    let mut gradient = [0; 7];
    if textured || shaded {
        let abs_det = determinant.unsigned_abs() as usize;
        let div_det = |v: i32| -> i32 {
            if abs_det < UNAI_INV31.len() {
                let sign = determinant >> 31;
                let s = (v ^ sign).wrapping_sub(sign);
                ((i64::from(s) * i64::from(UNAI_INV31[abs_det])) >> 21) as i32
            } else {
                (v.wrapping_shl(10)) / determinant
            }
        };
        if textured {
            gradient[2] = div_det(cross(2));
            gradient[3] = div_det(cross(3));
            state.inner.increments = [gradient[2], gradient[3]];
        }
        if shaded {
            gradient[4] = div_det(cross(4));
            gradient[5] = div_det(cross(5));
            gradient[6] = div_det(cross(6));
            state.inner.gouraud[1] = pack_rgb(&gradient, true);
        }
    }
    let slope = |a: Vertex, b: Vertex| -> Vertex {
        let dy = (b[1] - a[1]) as usize;
        let inv = UNAI_INV_DY[dy & 511];
        let mut s = [0; 7];
        s[0] = ((b[0] - a[0]).wrapping_mul(inv)) >> 10;
        if textured {
            s[2] = ((b[2] - a[2]).wrapping_mul(inv)) >> 10;
            s[3] = ((b[3] - a[3]).wrapping_mul(inv)) >> 10;
        }
        if shaded {
            s[4] = ((b[4] - a[4]).wrapping_mul(inv)) >> 10;
            s[5] = ((b[5] - a[5]).wrapping_mul(inv)) >> 10;
            s[6] = ((b[6] - a[6]).wrapping_mul(inv)) >> 10;
        }
        s
    };
    let long = slope(top, bottom);
    for (a, b) in [(top, mid), (mid, bottom)] {
        let start = a[1].max(area[1]);
        let end = b[1].min(area[3]);
        if start >= end {
            continue;
        }
        let short = slope(a, b);
        let (left, right, dl, dr) = if determinant < 0 {
            (top, a, long, short)
        } else {
            (a, top, short, long)
        };
        let dy_l = start - left[1];
        let mut edge = [0; 7];
        edge[0] = (left[0] << 10) + dl[0] * dy_l;
        if textured {
            edge[2] = (left[2] << 10) + dl[2] * dy_l;
            edge[3] = (left[3] << 10) + dl[3] * dy_l;
        }
        if shaded {
            edge[4] = (left[4] << 10) + dl[4] * dy_l;
            edge[5] = (left[5] << 10) + dl[5] * dy_l;
            edge[6] = (left[6] << 10) + dl[6] * dy_l;
        }
        let x_right = (right[0] << 10) + dr[0] * (start - right[1]);
        #[cfg(target_os = "none")]
        if textured && !shaded && !logical {
            #[cfg(feature = "profile")]
            let t0 = unsafe { super::kameno_cycles() };
            if fast::rows(state, index, start, end, edge, dl, x_right, dr[0]) {
                #[cfg(feature = "profile")]
                crate::threads::prof_add(2, t0);
                continue;
            }
        }
        let skip = i32::from(state.inner.skip);
        let phase = i32::from(state.inner.phase);
        let mut y = start;
        if skip != 0 && ((y ^ phase) & skip) != 0 {
            y += 1;
            if y >= end {
                continue;
            }
        }
        let skip_y = y - start;
        let step_y = 1 + skip;
        let mut edge_x = edge[0] + dl[0] * skip_y;
        let mut x_right = x_right + dr[0] * skip_y;
        let mut edge_u = edge[2] + dl[2] * skip_y;
        let mut edge_v = edge[3] + dl[3] * skip_y;
        let mut edge_r = edge[4] + dl[4] * skip_y;
        let mut edge_g = edge[5] + dl[5] * skip_y;
        let mut edge_b = edge[6] + dl[6] * skip_y;
        let dx_l = dl[0] << skip;
        let dx_r = dr[0] << skip;
        let du_l = dl[2] << skip;
        let dv_l = dl[3] << skip;
        let dr_l = dl[4] << skip;
        let dg_l = dl[5] << skip;
        let db_l = dl[6] << skip;
        let mut row_ptr = state.vram.wrapping_add(y as usize * VRAM_STRIDE);
        let row_step = step_y as usize * VRAM_STRIDE;
        while y < end {
            let x = (edge_x + 1023) >> 10;
            let first = x.max(area[0]);
            let last = ((x_right + 1023) >> 10).min(area[2]);
            if first < last {
                let sub_x = (x << 10) - edge_x;
                let clip_x = first - x;
                if textured {
                    let mut u = edge_u + ((gradient[2].wrapping_mul(sub_x)) >> 10) + 512;
                    let mut v = edge_v + ((gradient[3].wrapping_mul(sub_x)) >> 10) + 512;
                    if clip_x != 0 {
                        u += gradient[2].wrapping_mul(clip_x);
                        v += gradient[3].wrapping_mul(clip_x);
                    }
                    state.inner.uv = [u as u32, v as u32];
                }
                if shaded {
                    let mut r = edge_r + ((gradient[4].wrapping_mul(sub_x)) >> 10) + 512;
                    let mut g = edge_g + ((gradient[5].wrapping_mul(sub_x)) >> 10) + 512;
                    let mut b = edge_b + ((gradient[6].wrapping_mul(sub_x)) >> 10) + 512;
                    if clip_x != 0 {
                        r += gradient[4].wrapping_mul(clip_x);
                        g += gradient[5].wrapping_mul(clip_x);
                        b += gradient[6].wrapping_mul(clip_x);
                    }
                    state.inner.gouraud[0] = u64::from((r >> 2) as u16)
                        | (u64::from((g >> 2) as u16) << 16)
                        | (u64::from((b >> 2) as u16) << 32);
                }
                if state.field.lines != 0 {
                    state.field.last = state.inner.phase;
                }
                let dst = row_ptr.wrapping_add(first as usize);
                let count = (last - first) as u32;
                #[cfg(target_os = "none")]
                if !logical {
                    #[cfg(feature = "profile")]
                    let t0 = unsafe { super::kameno_cycles() };
                    if !fast::span(state, index, dst, count, y) {
                        #[cfg(feature = "profile")]
                        let t1 = unsafe { super::kameno_cycles() };
                        unsafe {
                            poly_span_direct(state, index, dst, count, y, textured, shaded);
                        }
                        #[cfg(feature = "profile")]
                        {
                            crate::threads::prof_add(4, t1);
                            crate::threads::prof_direct_cf(index);
                        }
                    } else {
                        #[cfg(feature = "profile")]
                        crate::threads::prof_add(3, t0);
                    }
                    y += step_y;
                    row_ptr = row_ptr.wrapping_add(row_step);
                    edge_x += dx_l;
                    x_right += dx_r;
                    if textured {
                        edge_u += du_l;
                        edge_v += dv_l;
                    }
                    if shaded {
                        edge_r += dr_l;
                        edge_g += dg_l;
                        edge_b += db_l;
                    }
                    continue;
                }
                #[cfg(all(feature = "profile", target_os = "none"))]
                let t_log = unsafe { super::kameno_cycles() };
                unsafe {
                    match (textured, shaded) {
                        (false, false) => poly_span::<false, false>(state, index, dst, count, y),
                        (false, true) => poly_span::<false, true>(state, index, dst, count, y),
                        (true, false) => poly_span::<true, false>(state, index, dst, count, y),
                        (true, true) => poly_span::<true, true>(state, index, dst, count, y),
                    }
                }
                #[cfg(all(feature = "profile", target_os = "none"))]
                crate::threads::prof_add(5, t_log);
            }
            y += step_y;
            row_ptr = row_ptr.wrapping_add(row_step);
            edge_x += dx_l;
            x_right += dx_r;
            if textured {
                edge_u += du_l;
                edge_v += dv_l;
            }
            if shaded {
                edge_r += dr_l;
                edge_g += dg_l;
                edge_b += db_l;
            }
        }
    }
}

fn blend(src: u16, dst: u16, mode: u32) -> u16 {
    let src = u32::from(src & 0x7fff);
    let dst = u32::from(dst & 0x7fff);
    if mode == 0 {
        return (((src & 0x7bde) + (dst & 0x7bde)) >> 1) as u16;
    }
    if mode == 2 {
        let diff = dst + 0x8420 - src;
        let borrows = (diff - ((dst ^ src) & 0x8420)) & 0x8420;
        return ((diff - borrows) & (borrows - (borrows >> 5))) as u16;
    }
    let src = if mode == 3 { (src >> 2) & 0x1ce7 } else { src };
    let sum = src + dst;
    let carries = (sum - ((src ^ dst) & 0x421)) & 0x8420;
    ((sum - carries) | (carries - (carries >> 5))) as u16
}

#[inline(always)]
unsafe fn write_pixel(dst: *mut u16, cf: u32, mut src: u16) {
    unsafe {
        if cf & 4 != 0 && *dst & 0x8000 != 0 {
            return;
        }
        if cf & 2 != 0 && (cf & 0x60 == 0 || src & 0x8000 != 0) {
            src = blend(src, *dst, (cf >> 3) & 3) | (src & 0x8000);
        }
        *dst = src | ((cf & 0x100) << 7) as u16;
    }
}

unsafe fn tile(state: &Unai, cf: u32, dst: *mut u16, width: i32, height: i32) {
    let color = rgb15(state.packet[0]);
    let start = state.inner.increments[0];
    let skip = i32::from(state.inner.skip);
    #[cfg(target_os = "none")]
    if cf & 6 == 0
        && skip <= 1
        && let Some(fast) = unsafe { unai_fill }
    {
        let mut x = unsafe { dst.offset_from(state.vram) } as i32 - start * VRAM_STRIDE as i32;
        let mut y = start;
        if x < 0 {
            x += 2 * VRAM_STRIDE as i32;
            y -= 2;
        }
        if unsafe {
            fast(
                state.vram,
                x,
                y,
                width,
                height,
                color | ((cf & 256) << 7) as u16,
                skip + 1,
            )
        } {
            return;
        }
    }
    for row in 0..height {
        if (start + row) & skip != 0 {
            continue;
        }
        let dst = dst.wrapping_add(row as usize * VRAM_STRIDE);
        if cf & 6 == 0 {
            #[cfg(target_os = "none")]
            unsafe {
                fast::unai_poly_fill(dst, width as u32, u32::from(color) | ((cf & 256) << 7))
            };
            #[cfg(not(target_os = "none"))]
            unsafe { core::slice::from_raw_parts_mut(dst, width as usize) }
                .fill(color | ((cf & 256) << 7) as u16);
        } else {
            for x in 0..width {
                unsafe { write_pixel(dst.add(x as usize), cf, color) };
            }
        }
    }
}

// Padded VRAM has 32 extra halfwords per row. Texture and CLUT reads
// crossing column 1023 continue at column zero of the next logical row.
#[inline(always)]
unsafe fn read_texel(state: &Unai, u: u32, v: u32) -> u16 {
    unsafe {
        let mode = (state.texture_mode >> 5).max(1);
        let u = (u & u32::from(state.window[2])) as usize;
        let v = (v & u32::from(state.window[3])) as usize;
        let x = ((state.gp1 & 15) as usize * 64) + ((state.window[0] as usize + u) >> (3 - mode));
        let y = (state.gp1 & 16) as usize * 16 + state.window[1] as usize + v;
        let texel = *state.vram.add((y + x / 1024) * VRAM_STRIDE + x % 1024);
        let clut = match mode {
            1 => (texel >> (4 * (u & 3))) & 15,
            2 => (texel >> (8 * (u & 1))) & 255,
            _ => return texel,
        };
        let x = state.clut_x as usize + usize::from(clut);
        *state
            .vram
            .add((state.clut_y as usize + x / 1024) * VRAM_STRIDE + x % 1024)
    }
}

fn light(state: &Unai, texel: u16, color: [i32; 3], dither: Option<i32>) -> u16 {
    let mut result = texel & 0x8000;
    for (i, value) in color.into_iter().enumerate() {
        let component = (texel >> (5 * i)) & 31;
        let lit = if let Some(dv) = dither {
            ((i32::from(component) * value + dv) >> 7).clamp(0, 31) as u16
        } else {
            u16::from(state.light_lut[usize::from(component) * 32 + (value as usize >> 3)])
        };
        result |= lit << (5 * i);
    }
    result
}

// Light each CLUT entry once. Paired reads require a contiguous texture
// rectangle and a destination disjoint from both source and palette.
unsafe fn lit_sprite_4bpp(state: &Unai, dst: *mut u16, width: i32, height: i32) -> bool {
    let [u, v] = state.inner.uv;
    let width = width as usize;
    let height = height as usize;
    let u = u as usize;
    let v = v as usize;
    if u & 1 != 0
        || width & 1 != 0
        || u + width > usize::from(state.window[2]) + 1
        || v + height > usize::from(state.window[3]) + 1
    {
        return false;
    }
    let dst_offset = unsafe { dst.offset_from(state.vram) } as usize;
    let dst_y = dst_offset / VRAM_STRIDE;
    let dst_x = dst_offset % VRAM_STRIDE;
    let overlaps = |x: usize, y: usize, w: usize, h: usize| {
        dst_y < y + h && y < dst_y + height && dst_x < x + w && x < dst_x + width
    };
    let texture = state.inner.texture;
    let tex_offset = unsafe { texture.offset_from(state.vram) } as usize;
    let tex_x = tex_offset % VRAM_STRIDE + u / 4;
    let tex_y = tex_offset / VRAM_STRIDE + v;
    let tex_width = (u % 4 + width).div_ceil(4);
    if tex_x + tex_width > 1024
        || overlaps(tex_x, tex_y, tex_width, height)
        || overlaps(state.clut_x as usize, state.clut_y as usize, 16, 1)
    {
        return false;
    }
    let rgb = state.inner.color.to_le_bytes();
    let color = [i32::from(rgb[0]), i32::from(rgb[1]), i32::from(rgb[2])];
    // A nonzero texel can light to black. Keep its opacity in bit 16.
    let palette: [u32; 16] = core::array::from_fn(|i| {
        let texel = unsafe { *state.inner.clut.add(i) };
        if texel == 0 {
            0
        } else {
            0x10000 | u32::from(light(state, texel, color, None))
        }
    });
    let start = state.inner.increments[0] as usize;
    let aligned = (dst as usize & 2) == 0;
    for row in 0..height {
        if (start + row) & usize::from(state.inner.skip) != 0 {
            continue;
        }
        unsafe {
            let src = texture.add((v + row) * VRAM_STRIDE).cast::<u8>().add(u / 2);
            let dst = dst.add(row * VRAM_STRIDE);
            if aligned {
                for pair in 0..width / 2 {
                    let byte = *src.add(pair);
                    let left = palette[usize::from(byte & 15)];
                    let right = palette[usize::from(byte >> 4)];
                    if (left & right) >= 0x10000 {
                        dst.add(2 * pair)
                            .cast::<u32>()
                            .write((left & 0xffff) | (right << 16));
                    } else {
                        if left != 0 {
                            *dst.add(2 * pair) = left as u16;
                        }
                        if right != 0 {
                            *dst.add(2 * pair + 1) = right as u16;
                        }
                    }
                }
            } else {
                for pair in 0..width / 2 {
                    let byte = *src.add(pair);
                    let left = palette[usize::from(byte & 15)];
                    let right = palette[usize::from(byte >> 4)];
                    if left != 0 {
                        *dst.add(2 * pair) = left as u16;
                    }
                    if right != 0 {
                        *dst.add(2 * pair + 1) = right as u16;
                    }
                }
            }
        }
    }
    true
}

/// Fast non-logical sprite path for blended, lit, masked, or 15bpp sprites
/// that `unai_sprite_fast` / `lit_sprite_4bpp` do not cover.
#[cfg(target_os = "none")]
unsafe fn sprite_direct(state: &Unai, cf: u32, dst: *mut u16, width: i32, height: i32) -> bool {
    let [u0, v0] = state.inner.uv;
    let width = width as usize;
    let height = height as usize;
    let u_mask = usize::from(state.window[2]);
    let v_mask = usize::from(state.window[3]);
    let mode = (state.texture_mode >> 5).max(1);
    let start = state.inner.increments[0];
    let skip = i32::from(state.inner.skip);
    let texture = state.inner.texture;
    let clut = state.inner.clut;
    let do_light = cf & 1 != 0;
    let do_blend = cf & 2 != 0;
    let mask_check = cf & 4 != 0;
    let blend_mode = (cf >> 3) & 3;
    let msb = ((cf & 0x100) << 7) as u16;
    let rgb = state.inner.color.to_le_bytes();
    let color = [i32::from(rgb[0]), i32::from(rgb[1]), i32::from(rgb[2])];

    // Ensure destination does not overlap CLUT when pre-lighting 4bpp palette.
    let dst_off = unsafe { dst.offset_from(state.vram) } as usize;
    let dst_y = dst_off / VRAM_STRIDE;
    let dst_x = dst_off % VRAM_STRIDE;
    let clut_overlaps = dst_y <= state.clut_y as usize
        && (state.clut_y as usize) < dst_y + height
        && dst_x < state.clut_x as usize + 16
        && (state.clut_x as usize) < dst_x + width;

    if mode == 1 && !clut_overlaps {
        // 4bpp: pre-light all 16 CLUT entries once; bit 16 marks non-transparent.
        let palette: [u32; 16] = core::array::from_fn(|i| {
            let texel = unsafe { *clut.add(i) };
            if texel == 0 {
                0
            } else if do_light {
                0x10000 | u32::from(light(state, texel, color, None))
            } else {
                0x10000 | u32::from(texel)
            }
        });
        for row in 0..height {
            if (start + row as i32) & skip != 0 {
                continue;
            }
            let v = (v0 as usize + row) & v_mask;
            let src_row = unsafe { texture.add(v * VRAM_STRIDE) };
            let dst_row = dst.wrapping_add(row * VRAM_STRIDE);
            for x in 0..width {
                let u = (u0 as usize + x) & u_mask;
                let texel = unsafe { *src_row.add(u >> 2) };
                let entry = palette[usize::from((texel >> (4 * (u & 3))) & 15)];
                if entry == 0 {
                    continue;
                }
                let p = unsafe { dst_row.add(x) };
                let mut src = entry as u16;
                if mask_check && unsafe { *p } & 0x8000 != 0 {
                    continue;
                }
                if do_blend && src & 0x8000 != 0 {
                    src = blend(src, unsafe { *p }, blend_mode) | 0x8000;
                }
                unsafe { *p = src | msb };
            }
        }
        return true;
    }

    if mode == 3 {
        // 15bpp direct color
        for row in 0..height {
            if (start + row as i32) & skip != 0 {
                continue;
            }
            let v = (v0 as usize + row) & v_mask;
            let src_row = unsafe { texture.add(v * VRAM_STRIDE) };
            let dst_row = dst.wrapping_add(row * VRAM_STRIDE);
            if !do_light && !do_blend && !mask_check {
                for x in 0..width {
                    let u = (u0 as usize + x) & u_mask;
                    let src = unsafe { *src_row.add(u) };
                    if src != 0 {
                        unsafe { *dst_row.add(x) = src | msb };
                    }
                }
            } else {
                for x in 0..width {
                    let u = (u0 as usize + x) & u_mask;
                    let mut src = unsafe { *src_row.add(u) };
                    if src == 0 {
                        continue;
                    }
                    let p = unsafe { dst_row.add(x) };
                    if mask_check && unsafe { *p } & 0x8000 != 0 {
                        continue;
                    }
                    if do_light {
                        src = light(state, src, color, None);
                    }
                    if do_blend && src & 0x8000 != 0 {
                        src = blend(src, unsafe { *p }, blend_mode) | 0x8000;
                    }
                    unsafe { *p = src | msb };
                }
            }
        }
        return true;
    }

    if mode == 2 {
        // 8bpp indexed: fast pre-lit CLUT path when destination does not overlap CLUT
        let clut_overlaps_8 = dst_y <= state.clut_y as usize
            && (state.clut_y as usize) < dst_y + height
            && dst_x < state.clut_x as usize + 256
            && (state.clut_x as usize) < dst_x + width;
        if !clut_overlaps_8 && do_light && !mask_check {
            let cache = unsafe { &mut *(&raw mut LIT8_SPR) };
            let ckey = state.inner.color | (u32::from(msb) << 16);
            if !cache.valid || cache.clut != clut || cache.color != ckey {
                for i in 0..256 {
                    let texel = unsafe { *clut.add(i) };
                    cache.table[i] = if texel == 0 {
                        0
                    } else {
                        0x10000 | u32::from(light(state, texel, color, None) | msb)
                    };
                }
                cache.clut = clut;
                cache.color = ckey;
                cache.valid = true;
            }
            let tbl = &cache.table;
            let no_wrap_u = (u0 as usize) + width <= u_mask + 1;
            if !do_blend {
                for row in 0..height {
                    if (start + row as i32) & skip != 0 {
                        continue;
                    }
                    let v = (v0 as usize + row) & v_mask;
                    let src_row = unsafe { texture.add(v * VRAM_STRIDE).cast::<u8>() };
                    let dst_row = dst.wrapping_add(row * VRAM_STRIDE);
                    if no_wrap_u {
                        let mut s = unsafe { src_row.add(u0 as usize) };
                        let mut d = dst_row;
                        let mut n = width;
                        if n > 0 && (d as usize & 2) != 0 {
                            let e = tbl[usize::from(unsafe { *s })];
                            if e != 0 {
                                unsafe { *d = e as u16 };
                            }
                            s = unsafe { s.add(1) };
                            d = unsafe { d.add(1) };
                            n -= 1;
                        }
                        while n >= 2 {
                            let e0 = tbl[usize::from(unsafe { *s })];
                            let e1 = tbl[usize::from(unsafe { *s.add(1) })];
                            if (e0 & e1) >= 0x10000 {
                                unsafe {
                                    d.cast::<u32>().write((e0 & 0xffff) | (e1 << 16));
                                }
                            } else {
                                if e0 != 0 {
                                    unsafe { *d = e0 as u16 };
                                }
                                if e1 != 0 {
                                    unsafe { *d.add(1) = e1 as u16 };
                                }
                            }
                            s = unsafe { s.add(2) };
                            d = unsafe { d.add(2) };
                            n -= 2;
                        }
                        if n != 0 {
                            let e = tbl[usize::from(unsafe { *s })];
                            if e != 0 {
                                unsafe { *d = e as u16 };
                            }
                        }
                    } else {
                        for x in 0..width {
                            let u = (u0 as usize + x) & u_mask;
                            let e = tbl[usize::from(unsafe { *src_row.add(u) })];
                            if e != 0 {
                                unsafe { *dst_row.add(x) = e as u16 };
                            }
                        }
                    }
                }
            } else {
                for row in 0..height {
                    if (start + row as i32) & skip != 0 {
                        continue;
                    }
                    let v = (v0 as usize + row) & v_mask;
                    let src_row = unsafe { texture.add(v * VRAM_STRIDE).cast::<u8>() };
                    let dst_row = dst.wrapping_add(row * VRAM_STRIDE);
                    for x in 0..width {
                        let u = if no_wrap_u {
                            u0 as usize + x
                        } else {
                            (u0 as usize + x) & u_mask
                        };
                        let e = tbl[usize::from(unsafe { *src_row.add(u) })];
                        if e == 0 {
                            continue;
                        }
                        let mut src = e as u16;
                        let p = unsafe { dst_row.add(x) };
                        if src & 0x8000 != 0 {
                            src = blend(src, unsafe { *p }, blend_mode) | 0x8000;
                        }
                        unsafe { *p = src | msb };
                    }
                }
            }
            return true;
        }
        // General 8bpp indexed
        for row in 0..height {
            if (start + row as i32) & skip != 0 {
                continue;
            }
            let v = (v0 as usize + row) & v_mask;
            let src_row = unsafe { texture.add(v * VRAM_STRIDE).cast::<u8>() };
            let dst_row = dst.wrapping_add(row * VRAM_STRIDE);
            for x in 0..width {
                let u = (u0 as usize + x) & u_mask;
                let idx = usize::from(unsafe { *src_row.add(u) });
                let mut src = unsafe { *clut.add(idx) };
                if src == 0 {
                    continue;
                }
                let p = unsafe { dst_row.add(x) };
                if mask_check && unsafe { *p } & 0x8000 != 0 {
                    continue;
                }
                if do_light {
                    src = light(state, src, color, None);
                }
                if do_blend && src & 0x8000 != 0 {
                    src = blend(src, unsafe { *p }, blend_mode) | 0x8000;
                }
                unsafe { *p = src | msb };
            }
        }
        return true;
    }

    false
}

unsafe fn sprite(state: &Unai, cf: u32, dst: *mut u16, width: i32, height: i32) {
    let [u, v] = state.inner.uv;
    let start = state.inner.increments[0];
    let skip = i32::from(state.inner.skip);
    #[cfg(target_os = "none")]
    if matches!(cf, 0x20 | 0x40) && !logical_reads(state, u as i32, u as i32 + width - 1) {
        #[cfg(feature = "profile")]
        let t0 = unsafe { super::kameno_cycles() };
        if unsafe {
            fast::unai_sprite_fast(
                state.vram,
                dst,
                width as u32,
                state.inner.texture.cast(),
                state.inner.clut,
                u,
                v,
                start,
                start + height,
                skip as u32,
                state.inner.mask,
                if cf == 0x20 { 4 } else { 8 },
            )
        } != 0
        {
            #[cfg(feature = "profile")]
            crate::threads::prof_add(6, t0);
            return;
        }
    }
    if cf == 0x21 {
        #[cfg(all(feature = "profile", target_os = "none"))]
        let t0 = unsafe { super::kameno_cycles() };
        if unsafe { lit_sprite_4bpp(state, dst, width, height) } {
            #[cfg(all(feature = "profile", target_os = "none"))]
            crate::threads::prof_add(7, t0);
            return;
        }
    }
    #[cfg(target_os = "none")]
    if !logical_reads(state, u as i32, u as i32 + width - 1) {
        #[cfg(feature = "profile")]
        let t0 = unsafe { super::kameno_cycles() };
        if unsafe { sprite_direct(state, cf, dst, width, height) } {
            #[cfg(feature = "profile")]
            {
                crate::threads::prof_add(8, t0);
                crate::threads::prof_spr_cf(cf);
            }
            return;
        }
    }
    #[cfg(all(feature = "profile", target_os = "none"))]
    let t_sc = unsafe { super::kameno_cycles() };
    let rgb = state.inner.color.to_le_bytes();
    for row in 0..height {
        if (start + row) & skip != 0 {
            continue;
        }
        let dst = dst.wrapping_add(row as usize * VRAM_STRIDE);
        for x in 0..width {
            let mut src = unsafe { read_texel(state, u + x as u32, v + row as u32) };
            if src == 0 {
                continue;
            }
            if cf & 1 != 0 {
                src = light(
                    state,
                    src,
                    [rgb[0] as i32, rgb[1] as i32, rgb[2] as i32],
                    None,
                );
            }
            unsafe { write_pixel(dst.add(x as usize), cf, src) };
        }
    }
    #[cfg(all(feature = "profile", target_os = "none"))]
    crate::threads::prof_add(9, t_sc);
}

#[cfg(target_os = "none")]
#[inline(always)]
fn light_fast(
    lut: &[u8; 1024],
    texel: u16,
    r: i32,
    g: i32,
    b: i32,
    dv: i32,
    do_dither: bool,
) -> u16 {
    let tr = (texel & 31) as usize;
    let tg = ((texel >> 5) & 31) as usize;
    let tb = ((texel >> 10) & 31) as usize;
    let (lr, lg, lb) = if do_dither {
        (
            (((tr as i32) * r + dv) >> 7).clamp(0, 31) as u16,
            (((tg as i32) * g + dv) >> 7).clamp(0, 31) as u16,
            (((tb as i32) * b + dv) >> 7).clamp(0, 31) as u16,
        )
    } else {
        (
            u16::from(lut[((tr << 5) | ((r as usize) >> 3)) & 1023]),
            u16::from(lut[((tg << 5) | ((g as usize) >> 3)) & 1023]),
            u16::from(lut[((tb << 5) | ((b as usize) >> 3)) & 1023]),
        )
    };
    (texel & 0x8000) | lr | (lg << 5) | (lb << 10)
}

#[cfg(target_os = "none")]
#[inline(never)]
unsafe fn poly_span_tex<const MODE: u8, const SHADED: bool, const BLEND: bool>(
    state: &Unai,
    cf: u32,
    dst: *mut u16,
    count: u32,
    y: i32,
) {
    let mut u = state.inner.uv[0];
    let mut v = state.inner.uv[1];
    let u_inc = state.inner.increments[0];
    let v_inc = state.inner.increments[1];
    let mut g_lo = state.inner.gouraud[0] as u32;
    let mut g_hi = (state.inner.gouraud[0] >> 32) as u32;
    let gi_lo = state.inner.gouraud[1] as u32;
    let gi_hi = (state.inner.gouraud[1] >> 32) as u32;
    let u_mask = u32::from(state.window[2]);
    let v_mask = u32::from(state.window[3]);
    let tba = state.inner.texture.cast::<u8>();
    let cba = state.inner.clut;
    let do_light = cf & 1 != 0;
    let do_dither = cf & 512 != 0;
    let mask_check = cf & 4 != 0;
    let blend_mode = (cf >> 3) & 3;
    let msb = ((cf & 0x100) << 7) as u16;
    let rgb = state.inner.color.to_le_bytes();
    let (r_flat, g_flat, b_flat) = (i32::from(rgb[0]), i32::from(rgb[1]), i32::from(rgb[2]));
    let drow = &state.dither16[y as usize & 3];
    let mut dx = (dst as usize >> 1) & 3;
    let lut = &state.light_lut;

    if !mask_check && !do_light && !BLEND && MODE == 3 {
        if v_inc == 0 {
            let vv = (v >> 10) & v_mask;
            let row = unsafe { tba.add(((vv << 11) + (vv << 6)) as usize).cast::<u16>() };
            for i in 0..count as usize {
                let src = unsafe { *row.add(((u >> 10) & u_mask) as usize) };
                if src != 0 {
                    unsafe { *dst.wrapping_add(i) = src | msb };
                }
                u = u.wrapping_add_signed(u_inc);
            }
        } else {
            for i in 0..count as usize {
                let uu = (u >> 10) & u_mask;
                let vv = (v >> 10) & v_mask;
                let row_bytes = ((vv << 11) + (vv << 6)) as usize;
                let src = unsafe { *tba.add(row_bytes).cast::<u16>().add(uu as usize) };
                if src != 0 {
                    unsafe { *dst.wrapping_add(i) = src | msb };
                }
                u = u.wrapping_add_signed(u_inc);
                v = v.wrapping_add_signed(v_inc);
            }
        }
        return;
    }

    if !mask_check && do_light && SHADED && !BLEND {
        let u_inc2 = u_inc.wrapping_mul(2);
        let v_inc2 = v_inc.wrapping_mul(2);
        let gi_lo2 = gi_lo.wrapping_mul(2);
        let gi_hi2 = gi_hi.wrapping_mul(2);
        let mut p = dst;
        let mut rem = count;
        while rem >= 2 {
            let uu = (u >> 10) & u_mask;
            let vv = (v >> 10) & v_mask;
            let row_bytes = ((vv << 11) + (vv << 6)) as usize;
            let src = if MODE == 1 {
                let byte = unsafe { *tba.add(row_bytes + (uu >> 1) as usize) };
                unsafe { *cba.add(usize::from((byte >> ((uu & 1) << 2)) & 15)) }
            } else if MODE == 2 {
                unsafe { *cba.add(usize::from(*tba.add(row_bytes + uu as usize))) }
            } else {
                unsafe { *tba.add(row_bytes).cast::<u16>().add(uu as usize) }
            };
            if src != 0 {
                let r = ((g_lo >> 11) & 31) as usize;
                let g = ((g_lo >> 27) & 31) as usize;
                let b = ((g_hi >> 11) & 31) as usize;
                let lr = u16::from(lut[(((src & 31) as usize) << 5) | r]);
                let lg = u16::from(lut[((((src >> 5) & 31) as usize) << 5) | g]);
                let lb = u16::from(lut[((((src >> 10) & 31) as usize) << 5) | b]);
                let out = (src & 0x8000) | lr | (lg << 5) | (lb << 10) | msb;
                unsafe {
                    *p = out;
                    *p.add(1) = out;
                }
            }
            p = p.wrapping_add(2);
            rem -= 2;
            u = u.wrapping_add_signed(u_inc2);
            v = v.wrapping_add_signed(v_inc2);
            g_lo = g_lo.wrapping_add(gi_lo2);
            g_hi = g_hi.wrapping_add(gi_hi2);
        }
        if rem != 0 {
            let uu = (u >> 10) & u_mask;
            let vv = (v >> 10) & v_mask;
            let row_bytes = ((vv << 11) + (vv << 6)) as usize;
            let src = if MODE == 1 {
                let byte = unsafe { *tba.add(row_bytes + (uu >> 1) as usize) };
                unsafe { *cba.add(usize::from((byte >> ((uu & 1) << 2)) & 15)) }
            } else if MODE == 2 {
                unsafe { *cba.add(usize::from(*tba.add(row_bytes + uu as usize))) }
            } else {
                unsafe { *tba.add(row_bytes).cast::<u16>().add(uu as usize) }
            };
            if src != 0 {
                let r = ((g_lo >> 11) & 31) as usize;
                let g = ((g_lo >> 27) & 31) as usize;
                let b = ((g_hi >> 11) & 31) as usize;
                let lr = u16::from(lut[(((src & 31) as usize) << 5) | r]);
                let lg = u16::from(lut[((((src >> 5) & 31) as usize) << 5) | g]);
                let lb = u16::from(lut[((((src >> 10) & 31) as usize) << 5) | b]);
                unsafe { *p = (src & 0x8000) | lr | (lg << 5) | (lb << 10) | msb };
            }
        }
        return;
    }

    if !mask_check && do_light && SHADED {
        let u_inc2 = u_inc.wrapping_mul(2);
        let v_inc2 = v_inc.wrapping_mul(2);
        let gi_lo2 = gi_lo.wrapping_mul(2);
        let gi_hi2 = gi_hi.wrapping_mul(2);
        let mut p = dst;
        let mut rem = count;
        while rem >= 2 {
            let uu = (u >> 10) & u_mask;
            let vv = (v >> 10) & v_mask;
            let row_bytes = ((vv << 11) + (vv << 6)) as usize;
            let src = if MODE == 1 {
                let byte = unsafe { *tba.add(row_bytes + (uu >> 1) as usize) };
                unsafe { *cba.add(usize::from((byte >> ((uu & 1) << 2)) & 15)) }
            } else if MODE == 2 {
                unsafe { *cba.add(usize::from(*tba.add(row_bytes + uu as usize))) }
            } else {
                unsafe { *tba.add(row_bytes).cast::<u16>().add(uu as usize) }
            };
            if src != 0 {
                let r = ((g_lo >> 11) & 31) as usize;
                let g = ((g_lo >> 27) & 31) as usize;
                let b = ((g_hi >> 11) & 31) as usize;
                let lr = u16::from(lut[(((src & 31) as usize) << 5) | r]);
                let lg = u16::from(lut[((((src >> 5) & 31) as usize) << 5) | g]);
                let lb = u16::from(lut[((((src >> 10) & 31) as usize) << 5) | b]);
                let lit = (src & 0x8000) | lr | (lg << 5) | (lb << 10);
                if BLEND && (lit & 0x8000) != 0 {
                    unsafe {
                        *p = (blend(lit, *p, blend_mode) | 0x8000) | msb;
                        *p.add(1) = (blend(lit, *p.add(1), blend_mode) | 0x8000) | msb;
                    }
                } else {
                    let out = lit | msb;
                    unsafe {
                        *p = out;
                        *p.add(1) = out;
                    }
                }
            }
            p = p.wrapping_add(2);
            rem -= 2;
            u = u.wrapping_add_signed(u_inc2);
            v = v.wrapping_add_signed(v_inc2);
            g_lo = g_lo.wrapping_add(gi_lo2);
            g_hi = g_hi.wrapping_add(gi_hi2);
        }
        if rem != 0 {
            let uu = (u >> 10) & u_mask;
            let vv = (v >> 10) & v_mask;
            let row_bytes = ((vv << 11) + (vv << 6)) as usize;
            let src = if MODE == 1 {
                let byte = unsafe { *tba.add(row_bytes + (uu >> 1) as usize) };
                unsafe { *cba.add(usize::from((byte >> ((uu & 1) << 2)) & 15)) }
            } else if MODE == 2 {
                unsafe { *cba.add(usize::from(*tba.add(row_bytes + uu as usize))) }
            } else {
                unsafe { *tba.add(row_bytes).cast::<u16>().add(uu as usize) }
            };
            if src != 0 {
                let r = ((g_lo >> 11) & 31) as usize;
                let g = ((g_lo >> 27) & 31) as usize;
                let b = ((g_hi >> 11) & 31) as usize;
                let lr = u16::from(lut[(((src & 31) as usize) << 5) | r]);
                let lg = u16::from(lut[((((src >> 5) & 31) as usize) << 5) | g]);
                let lb = u16::from(lut[((((src >> 10) & 31) as usize) << 5) | b]);
                let mut lit = (src & 0x8000) | lr | (lg << 5) | (lb << 10);
                if BLEND && (lit & 0x8000) != 0 {
                    lit = blend(lit, unsafe { *p }, blend_mode) | 0x8000;
                }
                unsafe { *p = lit | msb };
            }
        }
        return;
    }

    for i in 0..count as usize {
        let p = dst.wrapping_add(i);
        if !mask_check || (unsafe { *p } & 0x8000) == 0 {
            let uu = (u >> 10) & u_mask;
            let vv = (v >> 10) & v_mask;
            // VRAM_STRIDE = 1056 halfwords = 2112 bytes = (vv << 11) + (vv << 6)
            let row_bytes = ((vv << 11) + (vv << 6)) as usize;
            let mut src = if MODE == 1 {
                let byte = unsafe { *tba.add(row_bytes + (uu >> 1) as usize) };
                let idx = (byte >> ((uu & 1) << 2)) & 15;
                unsafe { *cba.add(usize::from(idx)) }
            } else if MODE == 2 {
                let idx = unsafe { *tba.add(row_bytes + uu as usize) };
                unsafe { *cba.add(usize::from(idx)) }
            } else {
                unsafe { *tba.add(row_bytes).cast::<u16>().add(uu as usize) }
            };
            if src != 0 {
                if do_light {
                    let dv = if do_dither { i32::from(drow[dx]) } else { 0 };
                    let (r, g, b) = if SHADED {
                        (
                            ((g_lo >> 8) & 255) as i32,
                            ((g_lo >> 24) & 255) as i32,
                            ((g_hi >> 8) & 255) as i32,
                        )
                    } else {
                        (r_flat, g_flat, b_flat)
                    };
                    src = light_fast(lut, src, r, g, b, dv, do_dither);
                }
                if BLEND && (src & 0x8000) != 0 {
                    src = blend(src, unsafe { *p }, blend_mode) | 0x8000;
                }
                unsafe { *p = src | msb };
            }
        }
        dx = (dx + 1) & 3;
        u = u.wrapping_add_signed(u_inc);
        v = v.wrapping_add_signed(v_inc);
        if SHADED {
            g_lo = g_lo.wrapping_add(gi_lo);
            g_hi = g_hi.wrapping_add(gi_hi);
        }
    }
}

#[cfg(target_os = "none")]
unsafe fn poly_span_direct(
    state: &Unai,
    cf: u32,
    dst: *mut u16,
    count: u32,
    y: i32,
    textured: bool,
    shaded: bool,
) {
    if textured {
        let mode = (state.texture_mode >> 5).max(1);
        let do_blend = cf & 2 != 0;
        unsafe {
            match (mode, shaded, do_blend) {
                (1, false, false) => poly_span_tex::<1, false, false>(state, cf, dst, count, y),
                (1, false, true) => poly_span_tex::<1, false, true>(state, cf, dst, count, y),
                (1, true, false) => poly_span_tex::<1, true, false>(state, cf, dst, count, y),
                (1, true, true) => poly_span_tex::<1, true, true>(state, cf, dst, count, y),
                (2, false, false) => poly_span_tex::<2, false, false>(state, cf, dst, count, y),
                (2, false, true) => poly_span_tex::<2, false, true>(state, cf, dst, count, y),
                (2, true, false) => poly_span_tex::<2, true, false>(state, cf, dst, count, y),
                (2, true, true) => poly_span_tex::<2, true, true>(state, cf, dst, count, y),
                (_, false, false) => poly_span_tex::<3, false, false>(state, cf, dst, count, y),
                (_, false, true) => poly_span_tex::<3, false, true>(state, cf, dst, count, y),
                (_, true, false) => poly_span_tex::<3, true, false>(state, cf, dst, count, y),
                (_, true, true) => poly_span_tex::<3, true, true>(state, cf, dst, count, y),
            }
        }
        return;
    }
    // Untextured shaded (e.g. blended or masked Gouraud)
    let mut g_lo = state.inner.gouraud[0] as u32;
    let mut g_hi = (state.inner.gouraud[0] >> 32) as u32;
    let gi_lo = state.inner.gouraud[1] as u32;
    let gi_hi = (state.inner.gouraud[1] >> 32) as u32;
    let do_dither = cf & 512 != 0;
    let do_blend = cf & 2 != 0;
    let mask_check = cf & 4 != 0;
    let blend_mode = (cf >> 3) & 3;
    let msb = ((cf & 0x100) << 7) as u16;
    if shaded && do_blend && !mask_check {
        #[inline(never)]
        unsafe fn gouraud_blend_fast<const MODE: u32>(
            mut dst: *mut u16,
            mut count: u32,
            mut g_lo: u32,
            mut g_hi: u32,
            gi_lo: u32,
            gi_hi: u32,
            msb: u16,
        ) {
            let gi_lo2 = gi_lo.wrapping_mul(2);
            let gi_hi2 = gi_hi.wrapping_mul(2);
            #[cfg(target_os = "none")]
            if MODE == 1 && msb == 0 && count >= 24 {
                // Align to 16 bytes, then run PIE 8 pixels at a time.
                while count > 0 && (dst as usize & 15) != 0 {
                    let src = (((g_lo >> 11) & 31)
                        | (((g_lo >> 27) & 31) << 5)
                        | (((g_hi >> 11) & 31) << 10)) as u16;
                    unsafe { *dst = blend(src, *dst, MODE) };
                    dst = unsafe { dst.add(1) };
                    g_lo = g_lo.wrapping_add(gi_lo);
                    g_hi = g_hi.wrapping_add(gi_hi);
                    count -= 1;
                }
                let groups = count >> 3;
                if groups > 0 {
                    let n = groups << 3;
                    if unsafe {
                        poly::unai_poly_gouraud_b1(dst, groups, g_lo, g_hi, gi_lo, gi_hi)
                    } != 0
                    {
                        dst = unsafe { dst.add(n as usize) };
                        g_lo = g_lo.wrapping_add(gi_lo.wrapping_mul(n));
                        g_hi = g_hi.wrapping_add(gi_hi.wrapping_mul(n));
                        count -= n;
                    }
                }
            }
            if count > 0 && (dst as usize & 2) != 0 {
                let src = (((g_lo >> 11) & 31)
                    | (((g_lo >> 27) & 31) << 5)
                    | (((g_hi >> 11) & 31) << 10)) as u16;
                unsafe { *dst = blend(src, *dst, MODE) | msb };
                dst = unsafe { dst.add(1) };
                g_lo = g_lo.wrapping_add(gi_lo);
                g_hi = g_hi.wrapping_add(gi_hi);
                count -= 1;
            }
            let msb32 = u32::from(msb) * 0x0001_0001;
            while count >= 2 {
                let src = ((g_lo >> 11) & 31)
                    | (((g_lo >> 27) & 31) << 5)
                    | (((g_hi >> 11) & 31) << 10);
                let src2 = src | (src << 16);
                let d2 = unsafe { dst.cast::<u32>().read() } & 0x7fff_7fff;
                let out = if MODE == 0 {
                    ((src2 & 0x7bde_7bde) + (d2 & 0x7bde_7bde)) >> 1
                } else if MODE == 2 {
                    let diff = d2 + 0x8420_8420 - src2;
                    let borrows = (diff - ((d2 ^ src2) & 0x8420_8420)) & 0x8420_8420;
                    (diff - borrows) & (borrows - (borrows >> 5))
                } else {
                    let s2 = if MODE == 3 {
                        (src2 >> 2) & 0x1ce7_1ce7
                    } else {
                        src2
                    };
                    let sum = s2 + d2;
                    let carries = (sum - ((s2 ^ d2) & 0x0421_0421)) & 0x8420_8420;
                    (sum - carries) | (carries - (carries >> 5))
                };
                unsafe { dst.cast::<u32>().write(out | msb32) };
                dst = unsafe { dst.add(2) };
                g_lo = g_lo.wrapping_add(gi_lo2);
                g_hi = g_hi.wrapping_add(gi_hi2);
                count -= 2;
            }
            if count != 0 {
                let src = (((g_lo >> 11) & 31)
                    | (((g_lo >> 27) & 31) << 5)
                    | (((g_hi >> 11) & 31) << 10)) as u16;
                unsafe { *dst = blend(src, *dst, MODE) | msb };
            }
        }
        unsafe {
            match blend_mode {
                0 => gouraud_blend_fast::<0>(dst, count, g_lo, g_hi, gi_lo, gi_hi, msb),
                1 => gouraud_blend_fast::<1>(dst, count, g_lo, g_hi, gi_lo, gi_hi, msb),
                2 => gouraud_blend_fast::<2>(dst, count, g_lo, g_hi, gi_lo, gi_hi, msb),
                _ => gouraud_blend_fast::<3>(dst, count, g_lo, g_hi, gi_lo, gi_hi, msb),
            }
        }
        return;
    }
    let drow = &state.dither16[y as usize & 3];
    let mut dx = (dst as usize >> 1) & 3;
    for i in 0..count as usize {
        let p = dst.wrapping_add(i);
        let masked = mask_check && (unsafe { *p } & 0x8000) != 0;
        if !masked {
            let mut src = if shaded {
                let dv = if do_dither { i32::from(drow[dx]) * 16 } else { 0 };
                let r = ((((g_lo & 0xffff) as i32) + dv) >> 11).clamp(0, 31) as u16;
                let g = ((((g_lo >> 16) as i32) + dv) >> 11).clamp(0, 31) as u16;
                let b = ((((g_hi & 0xffff) as i32) + dv) >> 11).clamp(0, 31) as u16;
                r | (g << 5) | (b << 10)
            } else {
                state.inner.pixel
            };
            if do_blend {
                src = blend(src, unsafe { *p }, blend_mode) | (src & 0x8000);
            }
            unsafe { *p = src | msb };
            dx = (dx + 1) & 3;
        }
        if shaded {
            g_lo = g_lo.wrapping_add(gi_lo);
            g_hi = g_hi.wrapping_add(gi_hi);
        }
    }
}

unsafe fn poly_span<const TEXTURED: bool, const SHADED: bool>(
    state: &Unai,
    cf: u32,
    dst: *mut u16,
    count: u32,
    y: i32,
) {
    let mut uv = state.inner.uv;
    let [mut packed, increment] = state.inner.gouraud;
    let rgb = state.inner.color.to_le_bytes();
    let mut dither_x = (dst as usize >> 1) & 3;
    for i in 0..count {
        let pixel = dst.wrapping_add(i as usize);
        let masked = cf & 4 != 0 && unsafe { *pixel } & 0x8000 != 0;
        let dv = if cf & 512 != 0 {
            Some(i32::from(state.dither16[y as usize & 3][dither_x]))
        } else {
            None
        };
        if !masked {
            let mut src = state.inner.pixel;
            let mut transparent = false;
            if TEXTURED {
                src = unsafe { read_texel(state, uv[0] >> 10, uv[1] >> 10) };
                transparent = src == 0;
                if !transparent && cf & 1 != 0 {
                    let color = core::array::from_fn(|k| {
                        if SHADED {
                            ((packed >> (16 * k + 8)) & 255) as i32
                        } else {
                            i32::from(rgb[k])
                        }
                    });
                    src = light(state, src, color, dv);
                }
            } else if SHADED {
                src = 0;
                for k in 0..3 {
                    let channel = ((packed >> (16 * k)) & 65535) as i32;
                    let value = ((channel + dv.unwrap_or(0) * 16) >> 11).clamp(0, 31);
                    src |= (value as u16) << (5 * k);
                }
            }
            if !transparent {
                unsafe { write_pixel(pixel, cf, src) };
            }
        }
        if TEXTURED || !masked {
            dither_x = (dither_x + 1) & 3;
        }
        for k in 0..2 {
            uv[k] = uv[k].wrapping_add_signed(state.inner.increments[k]);
        }
        #[cfg(target_pointer_width = "64")]
        {
            packed = packed.wrapping_add(increment);
        }
        #[cfg(target_pointer_width = "32")]
        {
            let lo = (packed as u32).wrapping_add(increment as u32);
            let hi = ((packed >> 32) as u32).wrapping_add((increment >> 32) as u32);
            packed = u64::from(lo) | (u64::from(hi) << 32);
        }
    }
}

#[cfg(target_os = "none")]
fn logical_reads(state: &Unai, low: i32, high: i32) -> bool {
    let mask = i32::from(state.window[2]);
    let high = if low < 0 || (low & !mask) != (high & !mask) {
        mask
    } else {
        high & mask
    };
    let mode = (state.texture_mode >> 5).max(1);
    let shift = 3 - mode;
    let x = (state.gp1 & 15) as i32 * 64 + (i32::from(state.window[0]) >> shift);
    x + (high >> shift) > 1023
        || match mode {
            1 => state.clut_x > 1008,
            2 => state.clut_x > 768,
            _ => false,
        }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::offset_of;

    #[test]
    fn flat_lighting_counts_repeated_vertices() {
        let mut packet = [0x3c878787, 0, 0, 0x878787, 0, 0, 0x878787, 0, 0, 0x878787];
        assert_eq!(unsafe { approx_flat(packet.as_ptr(), 3, 4, 64) }, Some(0x3c808080));
        packet[9] = 0x8b8b8b;
        assert_eq!(unsafe { approx_flat(packet.as_ptr(), 3, 4, 64) }, Some(0x3c888888));
        packet[6] = 0xffffff;
        assert_eq!(unsafe { approx_flat(packet.as_ptr(), 3, 3, 64) }, None);
    }

    #[test]
    fn span_layout_matches_unai_poly_inn() {
        let ptr = core::mem::size_of::<*mut u16>();
        assert_eq!(offset_of!(Inner, uv), ptr * 2);
        assert_eq!(offset_of!(Inner, increments), ptr * 2 + 16);
        assert_eq!(offset_of!(Inner, color), ptr * 2 + 28);
        assert_eq!(offset_of!(Inner, gouraud), ptr * 2 + 32);
        assert_eq!(offset_of!(Inner, pixel), ptr * 2 + 48);
    }

    #[test]
    fn lit_sprite_distinguishes_transparency_from_lit_black() {
        let mut vram = alloc::vec![0x1234u16; VRAM_STRIDE * 3];
        let mut state: Unai = unsafe { core::mem::zeroed() };
        state.vram = vram.as_mut_ptr();
        state.window = [0, 0, 255, 255];
        state.clut_y = 2;
        state.inner.texture = state.vram.wrapping_add(VRAM_STRIDE);
        state.inner.clut = state.vram.wrapping_add(2 * VRAM_STRIDE);
        vram[VRAM_STRIDE] = 0x2110;
        vram[VRAM_STRIDE * 2..][..3].copy_from_slice(&[0, 31, 0x8001]);
        assert!(unsafe { lit_sprite_4bpp(&state, state.vram, 4, 1) });
        assert_eq!(&vram[..4], &[0x1234, 0, 0, 0x8000]);
        assert!(!unsafe { lit_sprite_4bpp(&state, state.inner.clut, 4, 1) });
        assert!(!unsafe { lit_sprite_4bpp(&state, state.inner.texture, 4, 1) });
    }

    #[test]
    fn gp0_stream_preserves_timing_and_field_parity() {
        let mut vram = alloc::vec![0u16; VRAM_STRIDE * 4];
        let mut regs = [0; 8];
        let mut sum = 0;
        let mut last = 0;
        let mut cmd = 0;
        let mut words = [
            0xe3000000, 0xe4000c0f, 0x020000ff, 0, 0x00040010, 0x4800ff00, 0, 0x00030003,
            0x00030007, 0x50005000, 0x200000ff, 0,
        ];
        let count = unsafe {
            renderer_init();
            GPU_UNAI.vram = vram.as_mut_ptr();
            renderer_set_field(GPU_ILACE_BOB, 1, 0, 1);
            let count = renderer_do_cmd_list(
                words.as_mut_ptr(),
                words.len() as i32,
                regs.as_mut_ptr(),
                &mut sum,
                &mut last,
                &mut cmd,
            );
            GPU_UNAI.vram = core::ptr::null_mut();
            assert_eq!(renderer_get_field(), 1);
            count
        };
        assert_eq!((count, cmd, sum, last), (10, -1, 51, 8));
        assert_eq!(vram[0], 0);
        assert_eq!(vram[VRAM_STRIDE], 31);
        assert_eq!(vram[VRAM_STRIDE + 1], 0x03e0);
        assert_eq!(vram[VRAM_STRIDE * 3 + 7], 0x03e0);
    }
}
