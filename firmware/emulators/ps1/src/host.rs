// SPDX-License-Identifier: GPL-3.0-or-later

//! What `glue.c` asks of its host: memory, the log and the picture.

use alloc::alloc::{Layout, alloc_zeroed, dealloc};
use alloc::vec::Vec;
use core::cell::UnsafeCell;
use core::ffi::{CStr, c_char, c_int, c_void};
use core::sync::atomic::{AtomicBool, Ordering};

/// Alignment of the core's large blocks, and the space before one for its size.
const ALIGN: usize = 128;
/// Video memory: 512 rows of 1024 halfwords, wrapping. The frame pads each
/// row by a cache line (`PCSX_VRAM_STRIDE` in `build.rs`).
const ROW_BYTES: usize = if cfg!(target_os = "none") { 2112 } else { 2048 };
const VRAM_BYTES: usize = ROW_BYTES * 512;

#[cfg(target_os = "none")]
unsafe extern "C" {
    /// BGR555 to RGB565 (`cspace/`).
    fn bgr555_to_rgb565(to: *mut u16, from: *const u16, pixels: c_int);
    fn bgr555_to_rgb565_rect_esp_pie(
        to: *mut u16,
        from: *const u16,
        width: c_int,
        height: c_int,
        dst_stride_bytes: c_int,
        src_stride_bytes: c_int,
    );
    fn kameno_field_rgb565(to: *mut u16, from: *const u16, pixels: c_int);
    fn kameno_field_rgb565_u(to: *mut u16, from: *const u16, pixels: c_int);
    fn kameno_field_rgb565_rect(
        to: *mut u16,
        from: *const u16,
        width: c_int,
        height: c_int,
        dst_stride_bytes: c_int,
        src_stride_bytes: c_int,
    );
}

#[unsafe(no_mangle)]
extern "C" fn ps1_host_map(size: u32) -> *mut c_void {
    let total = size as usize + ALIGN;
    let Ok(layout) = Layout::from_size_align(total, ALIGN) else {
        return core::ptr::null_mut();
    };
    // SAFETY: the size is not zero.
    let block = unsafe { alloc_zeroed(layout) };
    if block.is_null() {
        return core::ptr::null_mut();
    }
    // SAFETY: the block holds the size and then `size` bytes.
    unsafe {
        block.cast::<usize>().write(total);
        block.add(ALIGN).cast()
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ps1_host_unmap(ptr: *mut c_void) {
    if ptr.is_null() {
        return;
    }
    // SAFETY: from `ps1_host_map`, which wrote the size in front.
    unsafe {
        let block = ptr.cast::<u8>().sub(ALIGN);
        dealloc(
            block,
            Layout::from_size_align_unchecked(block.cast::<usize>().read(), ALIGN),
        );
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ps1_host_log(line: *const c_char) {
    // SAFETY: a C string from `glue.c`.
    let line = unsafe { CStr::from_ptr(line) };
    log::info!("ps1: {}", line.to_str().unwrap_or("?").trim_end());
}

/// Where the last picture is in video memory.
#[derive(Clone, Copy)]
struct Shown {
    width: u16,
    height: u16,
    vram: *const u8,
    offset: usize,
    rgb24: bool,
    field: Option<usize>,
    /// The part that video memory fills; the rest is black.
    x: u16,
    y: u16,
    w: u16,
    h: u16,
}

struct Global(UnsafeCell<Shown>);
// SAFETY: only the thread that runs the machine uses it.
unsafe impl Sync for Global {}

#[unsafe(link_section = ".data.ps1_host")]
static SHOWN: Global = Global(UnsafeCell::new(Shown {
    width: 320,
    height: 240,
    vram: core::ptr::null(),
    offset: 0,
    rgb24: false,
    field: None,
    x: 0,
    y: 0,
    w: 0,
    h: 0,
}));

#[unsafe(no_mangle)]
extern "C" fn ps1_host_mode(width: c_int, height: c_int) {
    // SAFETY: one thread.
    let shown = unsafe { &mut *SHOWN.0.get() };
    shown.width = width.clamp(1, 1024) as u16;
    shown.height = height.clamp(1, 512) as u16;
}

#[unsafe(no_mangle)]
extern "C" fn ps1_host_flip(
    vram: *const u8,
    offset: c_int,
    rgb24: c_int,
    x: c_int,
    y: c_int,
    w: c_int,
    h: c_int,
) {
    // SAFETY: one thread.
    let shown = unsafe { &mut *SHOWN.0.get() };
    shown.vram = vram;
    shown.offset = offset.max(0) as usize;
    shown.rgb24 = rgb24 != 0;
    shown.x = x.clamp(0, 1024) as u16;
    shown.y = y.clamp(0, 512) as u16;
    shown.w = w.clamp(0, 1024) as u16;
    shown.h = h.clamp(0, 512) as u16;
}

struct Sound(UnsafeCell<Vec<i16>>);
// SAFETY: only the thread that runs the machine uses it.
unsafe impl Sync for Sound {}

#[unsafe(link_section = ".data.ps1_host")]
static SOUND: Sound = Sound(UnsafeCell::new(Vec::new()));
/// Sound kept at most: a fifth of a second. A host that does not take it
/// loses the rest.
const SOUND_ROOM: usize = 2 * 44_100 / 5;
#[unsafe(link_section = ".data.ps1_host")]
static CARD_WRITTEN: AtomicBool = AtomicBool::new(false);

#[unsafe(no_mangle)]
unsafe extern "C" fn ps1_host_sound(samples: *const i16, bytes: c_int) {
    // SAFETY: the SPU's buffer of that size.
    let samples = unsafe { core::slice::from_raw_parts(samples, bytes.max(0) as usize / 2) };
    // SAFETY: one thread.
    let sound = unsafe { &mut *SOUND.0.get() };
    let room = SOUND_ROOM.saturating_sub(sound.len());
    sound.extend_from_slice(&samples[..samples.len().min(room)]);
}

pub fn take_sound(out: &mut Vec<i16>) {
    // SAFETY: one thread.
    let sound = unsafe { &mut *SOUND.0.get() };
    if out.is_empty() {
        core::mem::swap(out, sound);
    } else {
        out.extend_from_slice(sound);
    }
    sound.clear();
}

#[unsafe(no_mangle)]
extern "C" fn kameno_mcd_written(_data: *const u8, _at: u32, _size: c_int) {
    CARD_WRITTEN.store(true, Ordering::Relaxed);
}

pub fn take_card_written() -> bool {
    CARD_WRITTEN.swap(false, Ordering::Relaxed)
}

/// Forget the last machine's picture, sound and card.
pub fn reset() {
    // SAFETY: one thread, and no machine runs.
    unsafe {
        (*SHOWN.0.get()).vram = core::ptr::null();
        (*SOUND.0.get()).clear();
    }
    CARD_WRITTEN.store(false, Ordering::Relaxed);
}

/// Width and height of the picture that [`draw`] writes.
pub fn picture_size() -> (u16, u16) {
    // SAFETY: one thread.
    let shown = unsafe { &*SHOWN.0.get() };
    (shown.width, shown.height)
}

/// Write the last picture as RGB565, `pitch` pixels from row to row. Call
/// between frames, from the thread that runs the machine.
pub fn draw(to: &mut [u16], pitch: usize) {
    // SAFETY: one thread.
    let shown = unsafe { *SHOWN.0.get() };
    shown.draw(to, pitch);
}

#[cfg(target_os = "none")]
#[repr(C)]
struct Flip {
    vram: *const u8,
    offset: c_int,
    rgb24: c_int,
    x: c_int,
    y: c_int,
    w: c_int,
    h: c_int,
    changed: c_int,
    width: c_int,
    height: c_int,
    mode_width: c_int,
    downscale: c_int,
    frame: u32,
    interlaced: c_int,
    mode: c_int,
    field: c_int,
}

#[cfg(target_os = "none")]
#[unsafe(link_section = ".data.ps1_host")]
static PUBLISH: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

#[cfg(target_os = "none")]
pub fn set_picture_publish(publish: fn(&Picture)) {
    PUBLISH.store(publish as usize, Ordering::Release);
}

#[cfg(any(test, target_os = "none"))]
pub struct Picture(Shown, u32);

#[cfg(any(test, target_os = "none"))]
impl Picture {
    /// The console's vertical blank this picture was flipped at.
    pub fn frame(&self) -> u32 {
        self.1
    }

    pub fn size(&self) -> (u16, u16) {
        if self.0.field.is_some() {
            (self.0.width.div_ceil(2), self.0.height.div_ceil(2))
        } else {
            (self.0.width, self.0.height)
        }
    }

    pub fn draw(&self, to: &mut [u16], pitch: usize) {
        if let Some(field) = self.0.field {
            let mut shown = self.0;
            let (width, height) = self.size();
            let first = ((shown.offset / ROW_BYTES) ^ field) & 1;
            shown.offset += first * ROW_BYTES;
            shown.width = width;
            shown.height = height;
            shown.x = shown.x.div_ceil(2);
            shown.y = shown.y.div_ceil(2);
            shown.w /= 2;
            shown.h = (shown.h as usize).saturating_sub(first).div_ceil(2) as u16;
            shown.draw(to, pitch);
        } else {
            self.0.draw(to, pitch);
        }
    }
}

#[cfg(target_os = "none")]
#[unsafe(no_mangle)]
extern "C" fn kameno_flip(frame: &Flip) -> c_int {
    let publish = PUBLISH.load(Ordering::Acquire);
    if publish != 0 {
        // SAFETY: set_picture_publish stores only fn(&Picture). The GPU queue
        // keeps VRAM readable until this callback returns.
        let publish = unsafe { core::mem::transmute::<usize, fn(&Picture)>(publish) };
        let field = (frame.interlaced != 0 && frame.mode == 2).then_some(frame.field as usize & 1);
        publish(&Picture(Shown {
            width: frame.width.clamp(1, 1024) as u16,
            height: frame.height.clamp(1, 512) as u16,
            vram: frame.vram,
            offset: frame.offset.max(0) as usize,
            rgb24: frame.rgb24 != 0,
            field,
            x: frame.x.clamp(0, 1024) as u16,
            y: frame.y.clamp(0, 512) as u16,
            w: frame.w.clamp(0, 1024) as u16,
            h: frame.h.clamp(0, 512) as u16,
        }, frame.frame));
    }
    0
}

fn field_rgb565(to: &mut [u16], from: &[u16]) -> usize {
    #[cfg(target_os = "none")]
    {
        let total = to.len().min(from.len() / 2);
        let mut done = 0;
        let mis = (to.as_ptr().addr() & 15) >> 1;
        if mis != 0 {
            let lead = (8 - mis).min(total);
            for i in 0..lead {
                let bgr = from[i * 2];
                to[i] = (bgr & 31) << 11 | (bgr >> 5 & 31) << 6 | (bgr >> 10 & 31);
            }
            done = lead;
        }
        let rem = (total - done) & !7;
        if rem > 0 {
            let dst = unsafe { to.as_mut_ptr().add(done) };
            let src = unsafe { from.as_ptr().add(done * 2) };
            if (src.addr() & 15) == 0 {
                // SAFETY: 16-byte aligned, eight output pixels per vector.
                unsafe { kameno_field_rgb565(dst, src, rem as c_int) };
            } else {
                // SAFETY: dst is 16-byte aligned, src is 2-byte aligned.
                unsafe { kameno_field_rgb565_u(dst, src, rem as c_int) };
            }
            done += rem;
        }
        done
    }
    #[cfg(not(target_os = "none"))]
    {
        let _ = (to, from);
        0
    }
}

impl Shown {
    fn draw(self, to: &mut [u16], pitch: usize) {
        let shown = self;
        let (width, height) = (usize::from(shown.width), usize::from(shown.height));
        #[cfg(target_os = "none")]
        if !shown.vram.is_null()
            && !shown.rgb24
            && shown.x == 0
            && shown.y == 0
            && usize::from(shown.w) == width
            && usize::from(shown.h) == height
            && width > 0
            && height > 0
            && (width & 7) == 0
            && pitch >= width
            && (pitch & 7) == 0
            && to.len() >= (height - 1) * pitch + width
        {
            let step = if shown.field.is_some() { 2 } else { 1 };
            let src_stride = ROW_BYTES * step;
            let row_bytes = width * 2 * step;
            let last_end = shown.offset + (height - 1) * src_stride + row_bytes;
            let dst_ptr = to.as_mut_ptr();
            let src_ptr = unsafe { shown.vram.add(shown.offset) };
            if last_end <= VRAM_BYTES
                && (dst_ptr.addr() & 15) == 0
                && (src_ptr.addr() & 15) == 0
            {
                let dst_stride = (pitch * 2) as c_int;
                unsafe {
                    if step == 1 {
                        bgr555_to_rgb565_rect_esp_pie(
                            dst_ptr,
                            src_ptr.cast(),
                            width as c_int,
                            height as c_int,
                            dst_stride,
                            src_stride as c_int,
                        );
                    } else {
                        for y in 0..height {
                            if y + 2 < height {
                                kameno_pie::expect(core::slice::from_raw_parts(
                                    src_ptr.add((y + 2) * src_stride),
                                    row_bytes,
                                ));
                            }
                            kameno_field_rgb565_rect(
                                dst_ptr.add(y * pitch),
                                src_ptr.add(y * src_stride).cast(),
                                width as c_int,
                                1,
                                dst_stride,
                                src_stride as c_int,
                            );
                        }
                    }
                }
                return;
            }
        }
        for (y, row) in to.chunks_mut(pitch.max(1)).take(height).enumerate() {
            let Some(row) = row.get_mut(..width) else {
                break;
            };
            let from_top = y.wrapping_sub(usize::from(shown.y));
            if shown.vram.is_null() || from_top >= usize::from(shown.h) {
                row.fill(0);
                continue;
            }
            let step = if shown.field.is_some() { 2 } else { 1 };
            let start = shown.offset + from_top * ROW_BYTES * step;
            let left = usize::from(shown.x).min(width);
            let count = usize::from(shown.w).min(width - left);
            let (margin, rest) = row.split_at_mut(left);
            let (pixels, right) = rest.split_at_mut(count);
            margin.fill(0);
            right.fill(0);
            #[cfg(target_os = "none")]
            if step == 1 && !shown.rgb24 && start + count * 2 <= VRAM_BYTES {
                // SAFETY: `count` halfwords inside video memory and in the row.
                unsafe {
                    bgr555_to_rgb565(
                        pixels.as_mut_ptr(),
                        shown.vram.add(start).cast(),
                        count as c_int,
                    )
                };
                continue;
            }
            if shown.rgb24 && start + count * step * 3 <= VRAM_BYTES {
                // SAFETY: this row is contiguous and inside VRAM.
                let bytes =
                    unsafe { core::slice::from_raw_parts(shown.vram.add(start), count * step * 3) };
                if step == 1 {
                    let mut i = 0;
                    let mut b = 0;
                    while i + 2 <= pixels.len() {
                        let p0 = ((u32::from(bytes[b]) >> 3) << 11)
                            | ((u32::from(bytes[b + 1]) >> 2) << 5)
                            | (u32::from(bytes[b + 2]) >> 3);
                        let p1 = ((u32::from(bytes[b + 3]) >> 3) << 11)
                            | ((u32::from(bytes[b + 4]) >> 2) << 5)
                            | (u32::from(bytes[b + 5]) >> 3);
                        let dst_p = pixels.as_mut_ptr().wrapping_add(i);
                        if (dst_p as usize & 2) == 0 {
                            unsafe { dst_p.cast::<u32>().write(p0 | (p1 << 16)) };
                        } else {
                            pixels[i] = p0 as u16;
                            pixels[i + 1] = p1 as u16;
                        }
                        i += 2;
                        b += 6;
                    }
                    if i < pixels.len() {
                        pixels[i] = (u16::from(bytes[b]) >> 3) << 11
                            | (u16::from(bytes[b + 1]) >> 2) << 5
                            | (u16::from(bytes[b + 2]) >> 3);
                    }
                } else {
                    for (out, rgb) in pixels.iter_mut().zip(bytes.chunks_exact(step * 3)) {
                        *out = (u16::from(rgb[0]) >> 3) << 11
                            | (u16::from(rgb[1]) >> 2) << 5
                            | (u16::from(rgb[2]) >> 3);
                    }
                }
                continue;
            }
            if !shown.rgb24 && step == 2 && start + count * 4 <= VRAM_BYTES {
                // SAFETY: VRAM offsets are halfword aligned and the row fits.
                let words = unsafe {
                    core::slice::from_raw_parts(shown.vram.add(start).cast::<u16>(), count * 2)
                };
                let converted = field_rgb565(pixels, words);
                for (out, pair) in pixels[converted..]
                    .iter_mut()
                    .zip(words[converted * 2..].as_chunks::<2>().0)
                {
                    let bgr = pair[0];
                    *out = (bgr & 31) << 11 | (bgr >> 5 & 31) << 6 | (bgr >> 10 & 31);
                }
                continue;
            }
            for (x, out) in pixels.iter_mut().enumerate() {
                // SAFETY: the offset wraps inside video memory.
                let byte = |at: usize| u16::from(unsafe { shown.vram.add(at % VRAM_BYTES).read() });
                *out = if shown.rgb24 {
                    let at = start + x * step * 3;
                    (byte(at) >> 3) << 11 | (byte(at + 1) >> 2) << 5 | byte(at + 2) >> 3
                } else {
                    let at = start + x * step * 2;
                    let bgr = byte(at) | byte(at + 1) << 8;
                    (bgr & 31) << 11 | (bgr >> 5 & 31) << 6 | (bgr >> 10 & 31)
                };
            }
        }
    }
}

/// The HLE BIOS unpacks its Japanese font with miniz; without it that text stays blank.
#[unsafe(no_mangle)]
extern "C" fn mz_uncompress(
    _to: *mut u8,
    _to_len: *mut core::ffi::c_ulong,
    _from: *const u8,
    _from_len: core::ffi::c_ulong,
) -> c_int {
    -3
}

/// Upstream Flat mode. Average near-identical vertex colors, preserving opcode.
#[unsafe(no_mangle)]
unsafe extern "C" fn kameno_flat(packet: *mut u32, step: c_int, vertices: c_int) -> bool {
    let mut low = [255; 3];
    let mut high = [0; 3];
    let mut sum = [0; 3];
    // SAFETY: Unai supplies a writable packet with 3 or 4 vertices, spaced
    // by 2 or 3 words. The target is little endian.
    let first = unsafe { packet.read() };
    for vertex in 0..vertices {
        let color = unsafe { packet.add((vertex * step) as usize).read() };
        for channel in 0..3 {
            let value = (color >> (channel * 8)) & 255;
            low[channel] = low[channel].min(value);
            high[channel] = high[channel].max(value);
            if high[channel] - low[channel] > 16 {
                return false;
            }
            sum[channel] += value;
        }
    }
    let mut flat = first & 0xff00_0000;
    for (channel, total) in sum.into_iter().enumerate() {
        flat |= (total / vertices as u32) << (channel * 8);
    }
    unsafe { packet.write(flat) };
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bob_uses_only_selected_field_and_keeps_aspect_ratio() {
        let mut vram = [0u16; ROW_BYTES * 2];
        for row in 0..4 {
            vram[row * ROW_BYTES / 2] = row as u16 + 1;
        }
        for field in 0..2 {
            let picture = Picture(Shown {
                width: 4,
                height: 4,
                vram: vram.as_ptr().cast(),
                offset: 0,
                rgb24: false,
                field: Some(field),
                x: 0,
                y: 0,
                w: 4,
                h: 4,
            }, 0);
            assert_eq!(picture.size(), (2, 2));
            let mut pixels = [0; 4];
            picture.draw(&mut pixels, 2);
            assert_eq!(
                pixels,
                [((field + 1) as u16) << 11, 0, ((field + 3) as u16) << 11, 0]
            );
        }
    }

    #[test]
    fn flat_preserves_opcode_and_rejects_large_color_changes() {
        let mut packet = [0x30_102030, 0, 0x20_203040, 0, 0x10_182838];
        // SAFETY: all three vertices fit in the packet.
        assert!(unsafe { kameno_flat(packet.as_mut_ptr(), 2, 3) });
        assert_eq!(packet[0], 0x30_182838);
        packet[4] = 0x10_182849;
        assert!(!unsafe { kameno_flat(packet.as_mut_ptr(), 2, 3) });
        assert_eq!(packet[0], 0x30_182838);
    }
}
