// SPDX-License-Identifier: GPL-3.0-or-later

//! GP0 command stream for Unai, ported from gpu_unai/gpulib_if.cpp.

use super::types::*;
#[cfg(target_os = "none")]
mod fast;

unsafe extern "C" {
    #[cfg(target_os = "none")]
    static unai_fill: Option<unsafe extern "C" fn(*mut u16, i32, i32, i32, i32, u16, i32) -> bool>;
    #[cfg(target_os = "none")]
    fn kameno_flat(packet: *mut u32, step: i32, vertices: i32) -> bool;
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

            start.copy_to_nonoverlapping(packet, length as usize);
            if !(0x20..0x40).contains(&cmd) {
                reset_poly();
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
                0x02 | 0x20..=0x43 | 0x50..=0x53 | 0x60..=0x6b | 0x70..=0x7f => {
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

#[unsafe(no_mangle)]
pub(super) unsafe extern "C" fn renderer_update_caches(_: i32, _: i32, _: i32, _: i32, _: i32) {}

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

fn needs_light(color: u32) -> bool {
    color & 0xf8f8f8 != 0x808080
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
            0x20..=0x3f => {
                let quad = cmd & 8 != 0;
                let dither = flags & 128 != 0
                    && (shaded || cmd & 1 == 0)
                    && (GPU_UNAI.config[1] & 1 != 0 || GPU_UNAI.gp1 & 512 != 0);
                let packet = (&raw mut GPU_UNAI.packet).cast::<u32>();
                if textured {
                    let page = GPU_UNAI.packet[if shaded { 5 } else { 4 }] >> 16;
                    if page != GPU_UNAI.poly_page {
                        GPU_UNAI.poly_page = page;
                        set_texture(page as u16);
                    }
                    if quad && !dither {
                        let original = GPU_UNAI.packet;
                        let count = if shaded {
                            super::prim::prim_try_simplify_quad_gt(
                                packet.cast(),
                                original.as_ptr().cast(),
                            )
                        } else {
                            super::prim::prim_try_simplify_quad_t(
                                packet.cast(),
                                original.as_ptr().cast(),
                            )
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
                    let clut = GPU_UNAI.packet[2] >> 16;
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
                let mut gouraud = shaded && (!textured || light);
                let mut lighting = light && textured;
                if gouraud {
                    let step = if textured { 3 } else { 2 };
                    let vertices = if quad { 4 } else { 3 };
                    let color = *packet;
                    if (textured || !dither)
                        && (1..vertices).all(|i| (color ^ *packet.add(i * step)) & 0xf8f8f8 == 0)
                    {
                        gouraud = false;
                    }
                    #[cfg(target_os = "none")]
                    if gouraud && kameno_flat(packet, step as i32, vertices as i32) {
                        gouraud = false;
                    }
                    if !gouraud && !dither && !needs_light(*packet) {
                        lighting = false;
                    }
                } else if !shaded && lighting && flags & 32 != 0 {
                    let rgb = (*packet).to_le_bytes();
                    lighting = rgb[0] <= 95 || rgb[1] <= 95 || rgb[2] <= 95;
                }
                if gouraud {
                    index |= 129;
                } else if lighting {
                    index |= 1;
                }
                polygon(index, quad, textured, shaded);
                match (shaded, textured) {
                    (false, false) => GPUT_POLY_BASE,
                    (false, true) => GPUT_POLY_BASE_T,
                    (true, false) => GPUT_POLY_BASE_G,
                    (true, true) => GPUT_POLY_BASE_GT,
                }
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

unsafe fn polygon(index: u32, quad: bool, textured: bool, shaded: bool) {
    unsafe {
        let state = renderer_state();
        let mut vertices = [[0; 7]; 4];
        let count = if quad { 4 } else { 3 };
        let stride = 1 + usize::from(textured) + usize::from(shaded);
        #[cfg(target_os = "none")]
        let mut min_uv = [255; 2];
        #[cfg(target_os = "none")]
        let mut max_uv = [0; 2];
        for (i, vertex) in vertices[..count].iter_mut().enumerate() {
            let xy = state.packet[i * stride + 1];
            vertex[0] = (xy << 21) as i32 >> 21;
            vertex[1] = (xy << 5) as i32 >> 21;
            if textured {
                let uv = state.packet[i * stride + 2].to_le_bytes();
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
                let color = state.packet[i * stride].to_le_bytes();
                for k in 0..3 {
                    vertex[k + 4] = i32::from(color[k]);
                }
            }
        }
        if textured {
            state.inner.color = state.packet[0] & 0xffffff;
        } else {
            state.inner.pixel = rgb15(state.packet[0]);
        }
        #[cfg(target_os = "none")]
        let logical = textured && logical_reads(state, min_uv[0] - 1, max_uv[0] + 1);
        #[cfg(target_os = "none")]
        if fast::begin(state, index, quad, shaded) {
            return;
        }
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
    for (i, value) in gradient.iter_mut().enumerate().skip(2) {
        *value = (cross(i) << 10) / determinant;
    }
    state.inner.increments = [gradient[2], gradient[3]];
    state.inner.gouraud[1] = pack_rgb(&gradient, true);
    let slope = |a: Vertex, b: Vertex| -> Vertex {
        core::array::from_fn(|i| ((b[i] - a[i]) << 10) / (b[1] - a[1]))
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
        let edge: Vertex = core::array::from_fn(|i| (left[i] << 10) + dl[i] * (start - left[1]));
        let x_right = (right[0] << 10) + dr[0] * (start - right[1]);
        #[cfg(target_os = "none")]
        if textured
            && !shaded
            && !logical
            && fast::rows(state, index, start, end, edge, dl, x_right, dr[0])
        {
            continue;
        }
        for y in start..end {
            let row = y - start;
            let x_right = x_right + dr[0] * row;
            let edge_x = edge[0] + dl[0] * row;
            if (y ^ i32::from(state.inner.phase)) & i32::from(state.inner.skip) == 0 {
                let x = (edge_x + 1023) >> 10;
                let first = x.max(area[0]);
                let last = ((x_right + 1023) >> 10).min(area[2]);
                if first < last {
                    let mut values = [0; 7];
                    for i in 2..7 {
                        values[i] = edge[i]
                            + dl[i] * row
                            + ((gradient[i].wrapping_mul((x << 10) - edge_x)) >> 10)
                            + 512
                            + gradient[i].wrapping_mul(first - x);
                    }
                    if textured {
                        state.inner.uv = [values[2] as u32, values[3] as u32];
                    }
                    if shaded {
                        state.inner.gouraud[0] = pack_rgb(&values, false);
                    }
                    if state.field.lines != 0 {
                        state.field.last = state.inner.phase;
                    }
                    let dst = state
                        .vram
                        .wrapping_add(y as usize * VRAM_STRIDE + first as usize);
                    let count = (last - first) as u32;
                    #[cfg(target_os = "none")]
                    if !logical && fast::span(state, index, dst, count, y) {
                        continue;
                    }
                    unsafe {
                        match (textured, shaded) {
                            (false, false) => {
                                poly_span::<false, false>(state, index, dst, count, y)
                            }
                            (false, true) => poly_span::<false, true>(state, index, dst, count, y),
                            (true, false) => poly_span::<true, false>(state, index, dst, count, y),
                            (true, true) => poly_span::<true, true>(state, index, dst, count, y),
                        }
                    }
                }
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
    for row in 0..height {
        if (start + row) & usize::from(state.inner.skip) != 0 {
            continue;
        }
        unsafe {
            let src = texture.add((v + row) * VRAM_STRIDE).cast::<u8>().add(u / 2);
            let dst = dst.add(row * VRAM_STRIDE);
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
    true
}

unsafe fn sprite(state: &Unai, cf: u32, dst: *mut u16, width: i32, height: i32) {
    let [u, v] = state.inner.uv;
    let start = state.inner.increments[0];
    let skip = i32::from(state.inner.skip);
    #[cfg(target_os = "none")]
    if matches!(cf, 0x20 | 0x40)
        && !logical_reads(state, u as i32, u as i32 + width - 1)
        && unsafe {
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
        return;
    }
    if cf == 0x21 && unsafe { lit_sprite_4bpp(state, dst, width, height) } {
        return;
    }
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
