// SPDX-License-Identifier: GPL-3.0-or-later

//! PlayStation MDEC (Motion Decoder) hardware emulation (`mdec.h`), plus
//! ESP32-P4 PIE vector color conversion and Core 1 macroblock split decoding.
//!
//! Replaces `core/libpcsxcore/mdec.c` with matching C ABI symbols (`mdecInit`,
//! `mdecWrite0`, `mdecWrite1`, `mdecRead0`, `mdecRead1`, `psxDma0`, `psxDma1`,
//! `mdec0Interrupt`, `mdec1Interrupt`, `mdecFreeze`).

use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::ptr;

#[cfg(target_os = "none")]
use alloc::boxed::Box;
#[cfg(target_os = "none")]
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU8, AtomicUsize, Ordering};

unsafe extern "C" {
    fn kameno_psx_ram() -> *mut u8;
    fn kameno_dma_ram(addr: u32, words_max: *mut u32) -> *mut u8;
    fn kameno_mdec_dma_clear(channel: u32);
    fn kameno_mdec_dma_done(channel: u32);
    fn kameno_mdec_schedule(out_dma: u32, cycles: u32);
    fn kameno_mdec_stall(cycles: u32);
    fn kameno_mdec_bw() -> i32;
    fn kameno_gzfreeze(f: *mut c_void, mode: i32, ptr: *mut c_void, size: u32);
    #[cfg(target_os = "none")]
    fn kameno_cycles() -> u32;
    #[cfg(target_os = "none")]
    fn kameno_mdec_end(start: u32);
    #[cfg(target_os = "none")]
    fn mdec_rgb24_esp_pie(image: *mut u8, y: *const i32, terms: *const i32) -> i32;
    #[cfg(target_os = "none")]
    fn kameno_mdec_pie_used();
}

const MDEC_BIAS: u32 = 14;
const MDEC_DELAY: u32 = 1024;

const DSIZE: usize = 8;
const DSIZE2: usize = DSIZE * DSIZE;
const SIZE_OF_24B_BLOCK: usize = 16 * 16 * 3;
const SIZE_OF_16B_BLOCK: usize = 16 * 16 * 2;

const AAN_CONST_BITS: u32 = 12;
const AAN_CONST_SCALE: u32 = 24 - AAN_CONST_BITS;
const AAN_PRESCALE_SCALE: u32 = 20 - 16;
const AAN_EXTRA: u32 = 12;

const fn scaler(x: i32, n: u32) -> i32 {
    x.wrapping_add(1 << (n - 1)) >> n
}

const FIX_1_082392200: i32 = scaler(18159528, AAN_CONST_SCALE);
const FIX_1_414213562: i32 = scaler(23726566, AAN_CONST_SCALE);
const FIX_1_847759065: i32 = scaler(31000253, AAN_CONST_SCALE);
const FIX_2_613125930: i32 = scaler(43840978, AAN_CONST_SCALE);

const MDEC_END_OF_DATA: u16 = 0xfe00;

// mdec0: command register
const MDEC0_STP: u32 = 0x0200_0000;
const MDEC0_RGB24: u32 = 0x0800_0000;

// mdec1: status register
const MDEC1_BUSY: u32 = 0x2000_0000;
const MDEC1_STP: u32 = 0x0080_0000;
const MDEC1_RESET: u32 = 0x8000_0000;

const ZSCAN: [usize; DSIZE2] = [
    0, 1, 8, 16, 9, 2, 3, 10,
    17, 24, 32, 25, 18, 11, 4, 5,
    12, 19, 26, 33, 40, 48, 41, 34,
    27, 20, 13, 6, 7, 14, 21, 28,
    35, 42, 49, 56, 57, 50, 43, 36,
    29, 22, 15, 23, 30, 37, 44, 51,
    58, 59, 52, 45, 38, 31, 39, 46,
    53, 60, 61, 54, 47, 55, 62, 63,
];

const AANSCALES: [i32; DSIZE2] = [
    1048576, 1454417, 1370031, 1232995, 1048576, 823861, 567485, 289301,
    1454417, 2017334, 1900287, 1710213, 1454417, 1142728, 787125, 401273,
    1370031, 1900287, 1790031, 1610986, 1370031, 1076426, 741455, 377991,
    1232995, 1710213, 1610986, 1449849, 1232995, 968758, 667292, 340183,
    1048576, 1454417, 1370031, 1232995, 1048576, 823861, 567485, 289301,
    823861, 1142728, 1076426, 968758, 823861, 647303, 445870, 227303,
    567485, 787125, 741455, 667292, 567485, 445870, 307121, 156569,
    289301, 401273, 377991, 340183, 289301, 227303, 156569, 79818,
];

#[repr(C)]
#[derive(Clone, Copy)]
struct PendingDma1 {
    adr: u32,
    bcr: u32,
    chcr: u32,
}

struct MdecState {
    reg0: u32,
    reg1: u32,
    rl: *const u16,
    rl_end: *const u16,
    block_buffer_pos: usize,
    block_buffer: [u8; SIZE_OF_24B_BLOCK],
    pending_dma1: PendingDma1,
    iq_y: [i32; DSIZE2],
    iq_uv: [i32; DSIZE2],
}

impl MdecState {
    const fn new() -> Self {
        Self {
            reg0: 0,
            reg1: 0,
            rl: ptr::null(),
            rl_end: ptr::null(),
            block_buffer_pos: 0,
            block_buffer: [0; SIZE_OF_24B_BLOCK],
            pending_dma1: PendingDma1 { adr: 0, bcr: 0, chcr: 0 },
            iq_y: [0; DSIZE2],
            iq_uv: [0; DSIZE2],
        }
    }
}

struct SyncState(UnsafeCell<MdecState>);
// SAFETY: MDEC state is mutated only on the PS1 core thread; Core 1 split
// decoding only reads `reg0`, `iq_y`, and `iq_uv` while Core 0 waits for it.
unsafe impl Sync for SyncState {}

static STATE: SyncState = SyncState(UnsafeCell::new(MdecState::new()));

#[repr(align(16))]
struct Macroblock([i32; DSIZE2 * 6]);

#[inline(always)]
fn muls(var: i32, c: i32) -> i32 {
    var.wrapping_mul(c) >> AAN_CONST_BITS
}

#[inline(always)]
fn rle_run(a: u16) -> usize {
    usize::from(a >> 10)
}

#[inline(always)]
fn rle_val(a: u16) -> i32 {
    (i32::from(a) << 22) >> 22
}

#[inline(always)]
fn clamp5(v: i32) -> u16 {
    (v + 16).clamp(0, 31) as u16
}

#[inline(always)]
fn clamp8(v: i32) -> u8 {
    (v + 128).clamp(0, 255) as u8
}

#[inline(always)]
fn clamp_scale8(a: i32) -> u8 {
    clamp8(scaler(a, 20))
}

#[inline(always)]
fn clamp_scale5(a: i32) -> u16 {
    clamp5(scaler(a, 23))
}

#[inline(always)]
fn make_rgb15(r: u16, g: u16, b: u16, a: u16) -> u16 {
    a | (b << 10) | (g << 5) | r
}

fn idct(block: &mut [i32; DSIZE2], mut used_col: i32) {
    if used_col == -1 {
        let v = block[0];
        block.fill(v);
        return;
    }

    for i in 0..DSIZE {
        if (used_col & (1 << i)) == 0 {
            let dc = block[i];
            if dc != 0 {
                for r in 0..DSIZE {
                    block[r * DSIZE + i] = dc;
                }
                used_col |= 1 << i;
            }
            continue;
        }

        let c0 = block[i];
        let c1 = block[DSIZE + i];
        let c2 = block[2 * DSIZE + i];
        let c3 = block[3 * DSIZE + i];
        let c4 = block[4 * DSIZE + i];
        let c5 = block[5 * DSIZE + i];
        let c6 = block[6 * DSIZE + i];
        let c7 = block[7 * DSIZE + i];

        let z10 = c0.wrapping_add(c4);
        let z11 = c0.wrapping_sub(c4);
        let z13 = c2.wrapping_add(c6);
        let z12 = muls(c2.wrapping_sub(c6), FIX_1_414213562).wrapping_sub(z13);

        let tmp0 = z10.wrapping_add(z13);
        let tmp3 = z10.wrapping_sub(z13);
        let tmp1 = z11.wrapping_add(z12);
        let tmp2 = z11.wrapping_sub(z12);

        let z13 = c3.wrapping_add(c5);
        let z10 = c3.wrapping_sub(c5);
        let z11 = c1.wrapping_add(c7);
        let z12 = c1.wrapping_sub(c7);

        let tmp7 = z11.wrapping_add(z13);
        let z5 = z12.wrapping_sub(z10).wrapping_mul(FIX_1_847759065);
        let tmp6 = (z10.wrapping_mul(FIX_2_613125930).wrapping_add(z5) >> AAN_CONST_BITS)
            .wrapping_sub(tmp7);
        let tmp5 = muls(z11.wrapping_sub(z13), FIX_1_414213562).wrapping_sub(tmp6);
        let tmp4 = (z12.wrapping_mul(FIX_1_082392200).wrapping_sub(z5) >> AAN_CONST_BITS)
            .wrapping_add(tmp5);

        block[i] = tmp0.wrapping_add(tmp7);
        block[7 * DSIZE + i] = tmp0.wrapping_sub(tmp7);
        block[DSIZE + i] = tmp1.wrapping_add(tmp6);
        block[6 * DSIZE + i] = tmp1.wrapping_sub(tmp6);
        block[2 * DSIZE + i] = tmp2.wrapping_add(tmp5);
        block[5 * DSIZE + i] = tmp2.wrapping_sub(tmp5);
        block[4 * DSIZE + i] = tmp3.wrapping_add(tmp4);
        block[3 * DSIZE + i] = tmp3.wrapping_sub(tmp4);
    }

    if used_col == 1 {
        for r in 0..DSIZE {
            let row = &mut block[r * DSIZE..(r + 1) * DSIZE];
            let v = row[0];
            row.fill(v);
        }
    } else {
        for r in 0..DSIZE {
            let row = &mut block[r * DSIZE..(r + 1) * DSIZE];
            let z10 = row[0].wrapping_add(row[4]);
            let z11 = row[0].wrapping_sub(row[4]);
            let z13 = row[2].wrapping_add(row[6]);
            let z12 = muls(row[2].wrapping_sub(row[6]), FIX_1_414213562).wrapping_sub(z13);

            let tmp0 = z10.wrapping_add(z13);
            let tmp3 = z10.wrapping_sub(z13);
            let tmp1 = z11.wrapping_add(z12);
            let tmp2 = z11.wrapping_sub(z12);

            let z13 = row[3].wrapping_add(row[5]);
            let z10 = row[3].wrapping_sub(row[5]);
            let z11 = row[1].wrapping_add(row[7]);
            let z12 = row[1].wrapping_sub(row[7]);

            let tmp7 = z11.wrapping_add(z13);
            let z5 = z12.wrapping_sub(z10).wrapping_mul(FIX_1_847759065);
            let tmp6 = (z10.wrapping_mul(FIX_2_613125930).wrapping_add(z5) >> AAN_CONST_BITS)
                .wrapping_sub(tmp7);
            let tmp5 = muls(z11.wrapping_sub(z13), FIX_1_414213562).wrapping_sub(tmp6);
            let tmp4 = (z12.wrapping_mul(FIX_1_082392200).wrapping_sub(z5) >> AAN_CONST_BITS)
                .wrapping_add(tmp5);

            row[0] = tmp0.wrapping_add(tmp7);
            row[7] = tmp0.wrapping_sub(tmp7);
            row[1] = tmp1.wrapping_add(tmp6);
            row[6] = tmp1.wrapping_sub(tmp6);
            row[2] = tmp2.wrapping_add(tmp5);
            row[5] = tmp2.wrapping_sub(tmp5);
            row[4] = tmp3.wrapping_add(tmp4);
            row[3] = tmp3.wrapping_sub(tmp4);
        }
    }
}

fn iqtab_init(iqtab: &mut [i32; DSIZE2], raw: &[u8; DSIZE2]) {
    for i in 0..DSIZE2 {
        iqtab[i] = i32::from(raw[i]).wrapping_mul(scaler(AANSCALES[ZSCAN[i]], AAN_PRESCALE_SCALE));
    }
}

unsafe fn rl2blk(
    blk: &mut [i32; DSIZE2 * 6],
    mut mdec_rl: *const u16,
    iq_y: &[i32; DSIZE2],
    iq_uv: &[i32; DSIZE2],
) -> *const u16 {
    blk.fill(0);
    for i in 0..6 {
        let iqtab = if i < 2 { iq_uv } else { iq_y };
        let sub: &mut [i32; DSIZE2] = (&mut blk[i * DSIZE2..(i + 1) * DSIZE2]).try_into().unwrap();

        // SAFETY: caller provides a valid MDEC RLE stream in PS1 RAM.
        let rl = unsafe { *mdec_rl };
        mdec_rl = unsafe { mdec_rl.add(1) };
        let q_scale = rle_run(rl) as i32;
        sub[0] = scaler(iqtab[0].wrapping_mul(rle_val(rl)), AAN_EXTRA - 3);

        let mut k = 0usize;
        let mut used_col = 0i32;
        loop {
            let rl = unsafe { *mdec_rl };
            mdec_rl = unsafe { mdec_rl.add(1) };
            if rl == MDEC_END_OF_DATA {
                break;
            }
            k += rle_run(rl) + 1;
            if k > 63 {
                break;
            }
            let z = ZSCAN[k];
            sub[z] = scaler(rle_val(rl).wrapping_mul(iqtab[k]).wrapping_mul(q_scale), AAN_EXTRA);
            if z > 7 {
                used_col |= 1 << (z & 7);
            }
        }
        if k == 0 {
            used_col = -1;
        }
        idct(sub, used_col);
    }
    mdec_rl
}

#[inline(always)]
fn put_line_bw15(image: &mut [u16], y_blk: &[i32], a: u16) {
    for i in 0..8 {
        image[i] = (clamp5(y_blk[i] >> 3) * 0x421) | a;
    }
}

#[inline(always)]
fn put_quad_rgb15(image: &mut [u16], y_blk: &[i32], cr: i32, cb: i32, a: u16) {
    let r = 1434 * cr;
    let g = -351 * cb - 728 * cr;
    let b = 1807 * cb;

    let y = y_blk[0] << 10;
    image[0] = make_rgb15(clamp_scale5(y + r), clamp_scale5(y + g), clamp_scale5(y + b), a);
    let y = y_blk[1] << 10;
    image[1] = make_rgb15(clamp_scale5(y + r), clamp_scale5(y + g), clamp_scale5(y + b), a);
    let y = y_blk[8] << 10;
    image[16] = make_rgb15(clamp_scale5(y + r), clamp_scale5(y + g), clamp_scale5(y + b), a);
    let y = y_blk[9] << 10;
    image[17] = make_rgb15(clamp_scale5(y + r), clamp_scale5(y + g), clamp_scale5(y + b), a);
}

fn yuv2rgb15(blk: &[i32; DSIZE2 * 6], image: &mut [u16; 256], reg0: u32, bw: bool) {
    let a = if (reg0 & MDEC0_STP) != 0 { 0x8000 } else { 0 };
    if !bw {
        let mut cr_idx = 0usize;
        let mut cb_idx = DSIZE2;
        let mut y_idx = DSIZE2 * 2;
        let mut img_idx = 0usize;
        for y in (0..16).step_by(2) {
            if y == 8 {
                y_idx += DSIZE2;
            }
            for _ in 0..4 {
                put_quad_rgb15(&mut image[img_idx..], &blk[y_idx..], blk[cr_idx], blk[cb_idx], a);
                put_quad_rgb15(
                    &mut image[img_idx + 8..],
                    &blk[y_idx + DSIZE2..],
                    blk[cr_idx + 4],
                    blk[cb_idx + 4],
                    a,
                );
                img_idx += 2;
                cr_idx += 1;
                cb_idx += 1;
                y_idx += 2;
            }
            cr_idx += 4;
            cb_idx += 4;
            y_idx += 8;
            img_idx += 24;
        }
    } else {
        let mut y_idx = DSIZE2 * 2;
        let mut img_idx = 0usize;
        for y in 0..16 {
            if y == 8 {
                y_idx += DSIZE2;
            }
            put_line_bw15(&mut image[img_idx..], &blk[y_idx..], a);
            put_line_bw15(&mut image[img_idx + 8..], &blk[y_idx + DSIZE2..], a);
            y_idx += 8;
            img_idx += 16;
        }
    }
}

#[inline(always)]
fn put_line_bw24(image: &mut [u8], y_blk: &[i32]) {
    for i in 0..8 {
        let y = clamp8(y_blk[i]);
        image[i * 3] = y;
        image[i * 3 + 1] = y;
        image[i * 3 + 2] = y;
    }
}

#[inline(always)]
fn put_quad_rgb24(image: &mut [u8], y_blk: &[i32], cr: i32, cb: i32) {
    let r = 1434 * cr;
    let g = -351 * cb - 728 * cr;
    let b = 1807 * cb;

    let y = y_blk[0] << 10;
    image[0] = clamp_scale8(y + r);
    image[1] = clamp_scale8(y + g);
    image[2] = clamp_scale8(y + b);
    let y = y_blk[1] << 10;
    image[3] = clamp_scale8(y + r);
    image[4] = clamp_scale8(y + g);
    image[5] = clamp_scale8(y + b);
    let y = y_blk[8] << 10;
    image[16 * 3] = clamp_scale8(y + r);
    image[16 * 3 + 1] = clamp_scale8(y + g);
    image[16 * 3 + 2] = clamp_scale8(y + b);
    let y = y_blk[9] << 10;
    image[17 * 3] = clamp_scale8(y + r);
    image[17 * 3 + 1] = clamp_scale8(y + g);
    image[17 * 3 + 2] = clamp_scale8(y + b);
}

fn yuv2rgb24_scalar(blk: &[i32; DSIZE2 * 6], image: &mut [u8; SIZE_OF_24B_BLOCK], bw: bool) {
    if !bw {
        let mut cr_idx = 0usize;
        let mut cb_idx = DSIZE2;
        let mut y_idx = DSIZE2 * 2;
        let mut img_idx = 0usize;
        for y in (0..16).step_by(2) {
            if y == 8 {
                y_idx += DSIZE2;
            }
            for _ in 0..4 {
                put_quad_rgb24(&mut image[img_idx..], &blk[y_idx..], blk[cr_idx], blk[cb_idx]);
                put_quad_rgb24(
                    &mut image[img_idx + 8 * 3..],
                    &blk[y_idx + DSIZE2..],
                    blk[cr_idx + 4],
                    blk[cb_idx + 4],
                );
                img_idx += 6;
                cr_idx += 1;
                cb_idx += 1;
                y_idx += 2;
            }
            cr_idx += 4;
            cb_idx += 4;
            y_idx += 8;
            img_idx += 8 * 3 * 3;
        }
    } else {
        let mut y_idx = DSIZE2 * 2;
        let mut img_idx = 0usize;
        for y in 0..16 {
            if y == 8 {
                y_idx += DSIZE2;
            }
            put_line_bw24(&mut image[img_idx..], &blk[y_idx..]);
            put_line_bw24(&mut image[img_idx + 8 * 3..], &blk[y_idx + DSIZE2..]);
            y_idx += 8;
            img_idx += 16 * 3;
        }
    }
}

fn yuv2rgb24(blk: &[i32; DSIZE2 * 6], image: &mut [u8; SIZE_OF_24B_BLOCK], bw: bool) {
    #[cfg(target_os = "none")]
    if !bw && mdec_rgb24_pie(blk, image) {
        return;
    }
    yuv2rgb24_scalar(blk, image, bw);
}

#[cfg(target_os = "none")]
#[repr(align(16))]
struct Terms([i32; 192]);

#[cfg(target_os = "none")]
// Check the first converted block against the scalar decoder on each launch.
static CHECK: AtomicU8 = AtomicU8::new(0);

#[cfg(target_os = "none")]
fn mdec_rgb24_pie(blk: &[i32; DSIZE2 * 6], image: &mut [u8; SIZE_OF_24B_BLOCK]) -> bool {
    let check = CHECK.load(Ordering::Relaxed);
    if check == 2 || blk.as_ptr().addr() % 16 != 0 || image.as_ptr().addr() % 4 != 0 {
        return false;
    }
    let mut terms = Terms([0; 192]);
    const BIAS: i32 = (1 << 19) + (128 << 20);
    for i in 0..64 {
        let cr = blk[i];
        let cb = blk[i + 64];
        if cr.unsigned_abs() > 1 << 19 || cb.unsigned_abs() > 1 << 19 {
            return false;
        }
        terms.0[i] = 1434 * cr + BIAS;
        terms.0[i + 64] = -351 * cb - 728 * cr + BIAS;
        terms.0[i + 128] = 1807 * cb + BIAS;
    }
    // SAFETY: input and output alignment checked above. PIE checks luminance
    // range before writing. Invalidate cached GTE rows after using registers.
    let converted = unsafe {
        let result = mdec_rgb24_esp_pie(image.as_mut_ptr(), blk.as_ptr().add(128), terms.0.as_ptr());
        kameno_mdec_pie_used();
        result != 0
    };
    if converted && check == 0 {
        let mut reference = [0u8; SIZE_OF_24B_BLOCK];
        yuv2rgb24_scalar(blk, &mut reference, false);
        if image != &reference {
            log::warn!("ps1: MDEC PIE mismatch, using scalar conversion");
            CHECK.store(2, Ordering::Relaxed);
            return false;
        }
        log::info!("ps1: MDEC PIE matched scalar conversion");
        CHECK.store(1, Ordering::Relaxed);
    }
    converted
}

#[cfg(target_os = "none")]
// A DMA can fill at most 2 MiB with 512-byte macroblocks.
const MAX_BLOCKS: usize = 4096;
#[cfg(target_os = "none")]
static STARTS: AtomicPtr<*const u16> = AtomicPtr::new(ptr::null_mut());

#[cfg(target_os = "none")]
#[inline(never)]
pub fn allocate() -> Box<[*const u16; MAX_BLOCKS + 1]> {
    // SAFETY: zero is a null pointer, overwritten by the scan before use.
    let mut starts = unsafe { Box::<[*const u16; MAX_BLOCKS + 1]>::new_zeroed().assume_init() };
    STARTS.store(starts.as_mut_ptr(), Ordering::Relaxed);
    starts
}

#[cfg(target_os = "none")]
struct Job {
    starts: *const *const u16,
    output: *mut u8,
    count: usize,
    stride: usize,
    next: AtomicUsize,
    done: AtomicBool,
}

#[cfg(target_os = "none")]
static PENDING: AtomicPtr<Job> = AtomicPtr::new(ptr::null_mut());

#[cfg(target_os = "none")]
unsafe fn split_scan(mut rl: *const u16, count: usize, start: *mut *const u16) -> bool {
    let low = unsafe { kameno_psx_ram() }.addr();
    let high = low + 0x20_0000;
    if rl.addr() < low {
        return false;
    }
    for i in 0..count {
        unsafe { *start.add(i) = rl };
        for _ in 0..6 {
            if rl.addr() + 2 > high {
                return false;
            }
            rl = unsafe { rl.add(1) };
            let mut k = 0usize;
            loop {
                if rl.addr() + 2 > high {
                    return false;
                }
                let v = unsafe { *rl };
                rl = unsafe { rl.add(1) };
                if v == MDEC_END_OF_DATA {
                    break;
                }
                k += rle_run(v) + 1;
                if k > 63 {
                    break;
                }
            }
        }
    }
    unsafe { *start.add(count) = rl };
    true
}

#[cfg(target_os = "none")]
unsafe fn split_block(rl: *const u16, image: *mut u8) {
    // SAFETY: `reg0`, `iq_y`, `iq_uv` are immutable while `mdec_split` runs.
    let state = unsafe { &*STATE.0.get() };
    let bw = unsafe { kameno_mdec_bw() != 0 };
    let mut blk = Macroblock([0; DSIZE2 * 6]);
    unsafe { rl2blk(&mut blk.0, rl, &state.iq_y, &state.iq_uv) };
    if (state.reg0 & MDEC0_RGB24) != 0 {
        let out = unsafe { &mut *(image.cast::<[u16; 256]>()) };
        yuv2rgb15(&blk.0, out, state.reg0, bw);
    } else {
        let out = unsafe { &mut *(image.cast::<[u8; SIZE_OF_24B_BLOCK]>()) };
        yuv2rgb24(&blk.0, out, bw);
    }
}

#[cfg(target_os = "none")]
impl Job {
    fn decode(&self) {
        loop {
            let index = self.next.fetch_add(1, Ordering::Relaxed);
            if index >= self.count {
                break;
            }
            // SAFETY: scanning validated each input. Each index is claimed
            // once and its output is disjoint from all inputs and other outputs.
            unsafe {
                let input = *self.starts.add(index);
                split_block(input, self.output.add(index * self.stride));
            }
        }
    }
}

#[cfg(target_os = "none")]
pub(super) fn run_pending() {
    let job = PENDING.swap(ptr::null_mut(), Ordering::AcqRel);
    if !job.is_null() {
        // SAFETY: the caller waits for done if we took the job.
        let job = unsafe { &*job };
        job.decode();
        job.done.store(true, Ordering::Release);
    }
}

#[cfg(target_os = "none")]
unsafe fn mdec_split(
    input: &mut *const u16,
    output: *mut u8,
    count: usize,
    stride: usize,
) -> usize {
    if count < 4 || count > MAX_BLOCKS || output.addr() % 4 != 0 {
        return 0;
    }
    let start = *input;
    let starts = STARTS.load(Ordering::Relaxed);
    if starts.is_null() || !unsafe { split_scan(start, count, starts) } {
        return 0;
    }
    let end = unsafe { *starts.add(count) };
    if output.addr() < end.addr() && start.addr() < output.addr() + count * stride {
        return 0;
    }

    let job = Job {
        starts,
        output,
        count,
        stride,
        next: AtomicUsize::new(0),
        done: AtomicBool::new(false),
    };
    PENDING.store(ptr::from_ref(&job).cast_mut(), Ordering::Release);
    crate::threads::kameno_gpu_wake();
    job.decode();
    // If the worker was busy, withdraw the job. Otherwise join it before
    // returning to the core, which may immediately overwrite the input.
    if PENDING.swap(ptr::null_mut(), Ordering::AcqRel).is_null() {
        while !job.done.load(Ordering::Acquire) {
            core::hint::spin_loop();
        }
    }
    *input = end;
    count
}

unsafe fn dma1_decode(state: &mut MdecState, mut image: *mut u8, mut size: usize) {
    let mut blk = Macroblock([0; DSIZE2 * 6]);
    let bw = unsafe { kameno_mdec_bw() != 0 };
    let is_15bpp = (state.reg0 & MDEC0_RGB24) != 0;
    let block_bytes = if is_15bpp { SIZE_OF_16B_BLOCK } else { SIZE_OF_24B_BLOCK };

    if state.block_buffer_pos != 0 {
        let rem = block_bytes.saturating_sub(state.block_buffer_pos);
        let n = rem.min(size);
        unsafe {
            ptr::copy_nonoverlapping(
                state.block_buffer.as_ptr().add(state.block_buffer_pos),
                image,
                n,
            );
            image = image.add(n);
        }
        size -= n;
        state.block_buffer_pos = if n < rem { state.block_buffer_pos + n } else { 0 };
    }

    #[cfg(target_os = "none")]
    {
        let n = unsafe { mdec_split(&mut state.rl, image, size / block_bytes, block_bytes) };
        image = unsafe { image.add(n * block_bytes) };
        size -= n * block_bytes;
    }

    while size >= block_bytes {
        state.rl = unsafe { rl2blk(&mut blk.0, state.rl, &state.iq_y, &state.iq_uv) };
        if is_15bpp {
            let out = unsafe { &mut *(image.cast::<[u16; 256]>()) };
            yuv2rgb15(&blk.0, out, state.reg0, bw);
        } else {
            let out = unsafe { &mut *(image.cast::<[u8; SIZE_OF_24B_BLOCK]>()) };
            yuv2rgb24(&blk.0, out, bw);
        }
        image = unsafe { image.add(block_bytes) };
        size -= block_bytes;
    }

    if size != 0 {
        state.rl = unsafe { rl2blk(&mut blk.0, state.rl, &state.iq_y, &state.iq_uv) };
        if is_15bpp {
            let mut tmp = [0u16; 256];
            yuv2rgb15(&blk.0, &mut tmp, state.reg0, bw);
            unsafe {
                ptr::copy_nonoverlapping(
                    tmp.as_ptr().cast::<u8>(),
                    state.block_buffer.as_mut_ptr(),
                    SIZE_OF_16B_BLOCK,
                );
            }
        } else {
            yuv2rgb24(&blk.0, &mut state.block_buffer, bw);
        }
        unsafe {
            ptr::copy_nonoverlapping(state.block_buffer.as_ptr(), image, size);
        }
        state.block_buffer_pos = size;
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdecInit() {
    let state = unsafe { &mut *STATE.0.get() };
    *state = MdecState::new();
    let ram = unsafe { kameno_psx_ram() };
    state.rl = unsafe { ram.add(0x10_0000).cast::<u16>() };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdecWrite0(data: u32) {
    let state = unsafe { &mut *STATE.0.get() };
    state.reg0 = data;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdecRead0() -> u32 {
    let state = unsafe { &*STATE.0.get() };
    state.reg0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdecWrite1(data: u32) {
    if (data & MDEC1_RESET) != 0 {
        let state = unsafe { &mut *STATE.0.get() };
        state.reg0 = 0;
        state.reg1 = 0;
        state.pending_dma1.adr = 0;
        state.block_buffer_pos = 0;
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdecRead1() -> u32 {
    let state = unsafe { &*STATE.0.get() };
    state.reg1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxDma0(adr: u32, bcr: u32, chcr: u32) {
    if chcr != 0x0100_0201 {
        return;
    }
    let state = unsafe { &mut *STATE.0.get() };
    let cmd = state.reg0;
    state.reg1 |= MDEC1_STP;

    let size = (bcr >> 16).wrapping_mul(bcr & 0xffff);
    let mut words_max = 0u32;
    let mem = unsafe { kameno_dma_ram(adr & !3, &mut words_max) };
    if mem.is_null() || size > words_max {
        unsafe { kameno_mdec_dma_clear(0) };
        return;
    }

    match cmd >> 28 {
        0x3 => {
            state.rl = mem.cast::<u16>();
            state.reg1 |= MDEC1_BUSY;
            state.rl_end = unsafe { state.rl.add((size as usize) * 2) };
            if state.rl_end <= state.rl {
                unsafe { kameno_mdec_schedule(0, size) };
                return;
            }
            if state.pending_dma1.adr != 0 {
                let pending = state.pending_dma1;
                state.pending_dma1.adr = 0;
                unsafe { psxDma1(pending.adr, pending.bcr, pending.chcr) };
            }
            return;
        }
        0x4 => {
            // SAFETY: `mem` points to valid DMA RAM containing two 64-byte quant tables.
            let y_raw = unsafe { &*(mem.cast::<[u8; DSIZE2]>()) };
            let uv_raw = unsafe { &*(mem.add(DSIZE2).cast::<[u8; DSIZE2]>()) };
            iqtab_init(&mut state.iq_y, y_raw);
            iqtab_init(&mut state.iq_uv, uv_raw);
        }
        0x6 => {}
        _ => {}
    }

    unsafe { kameno_mdec_schedule(0, size) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdec0Interrupt() {
    unsafe { kameno_mdec_dma_done(0) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn psxDma1(adr: u32, bcr: u32, chcr: u32) {
    if chcr != 0x0100_0200 {
        return;
    }
    let state = unsafe { &mut *STATE.0.get() };
    let words = (bcr >> 16).wrapping_mul(bcr & 0xffff);
    let size = (words as usize) * 4;

    if (state.reg1 & MDEC1_BUSY) == 0 {
        state.pending_dma1 = PendingDma1 { adr, bcr, chcr };
        return;
    }

    let mut words_max = 0u32;
    let image = unsafe { kameno_dma_ram(adr & !3, &mut words_max) };
    if image.is_null() || words > words_max {
        unsafe { kameno_mdec_dma_clear(1) };
        return;
    }

    #[cfg(target_os = "none")]
    let start = unsafe { kameno_cycles() };
    unsafe { dma1_decode(state, image, size) };
    #[cfg(target_os = "none")]
    unsafe {
        kameno_mdec_end(start);
    }

    unsafe {
        kameno_mdec_schedule(1, words.wrapping_mul(MDEC_BIAS).wrapping_add(MDEC_DELAY));
        kameno_mdec_stall(words.wrapping_mul(MDEC_BIAS) / 4);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdec1Interrupt() {
    let state = unsafe { &mut *STATE.0.get() };
    let at_end = state.rl >= state.rl_end || unsafe { *state.rl } == MDEC_END_OF_DATA;
    if at_end {
        state.reg1 &= !(MDEC1_STP | MDEC1_BUSY);
        unsafe { kameno_mdec_dma_done(0) };
    }
    unsafe { kameno_mdec_dma_done(1) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdecFreeze(f: *mut c_void, mode: i32) -> i32 {
    let state = unsafe { &mut *STATE.0.get() };
    let base = unsafe { kameno_psx_ram() };
    unsafe {
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut state.reg0).cast(), 4);
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut state.reg1).cast(), 4);

        let mut v = state.rl.cast::<u8>().offset_from(base) as u32;
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut v).cast(), 4);
        state.rl = base.add((v & 0x1f_fffe) as usize).cast::<u16>();

        let mut v = state.rl_end.cast::<u8>().offset_from(base) as u32;
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut v).cast(), 4);
        state.rl_end = base.add((v & 0x1f_fffe) as usize).cast::<u16>();

        let mut v = state.block_buffer_pos as u32;
        kameno_gzfreeze(f, mode, ptr::from_mut(&mut v).cast(), 4);
        state.block_buffer_pos = if v != 0 && (v as usize) < SIZE_OF_24B_BLOCK {
            v as usize
        } else {
            0
        };

        kameno_gzfreeze(f, mode, state.block_buffer.as_mut_ptr().cast(), SIZE_OF_24B_BLOCK as u32);
        kameno_gzfreeze(
            f,
            mode,
            ptr::from_mut(&mut state.pending_dma1).cast(),
            core::mem::size_of::<PendingDma1>() as u32,
        );
        kameno_gzfreeze(f, mode, state.iq_y.as_mut_ptr().cast(), (DSIZE2 * 4) as u32);
        kameno_gzfreeze(f, mode, state.iq_uv.as_mut_ptr().cast(), (DSIZE2 * 4) as u32);
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dc_only_macroblock_decodes_uniform_gray_rgb24_and_rgb15() {
        let mut iq_y = [0i32; DSIZE2];
        let mut iq_uv = [0i32; DSIZE2];
        let quant = [16u8; DSIZE2];
        iqtab_init(&mut iq_y, &quant);
        iqtab_init(&mut iq_uv, &quant);

        // 6 blocks (Cr=0, Cb=0, Y1=Y2=Y3=Y4=DC 0) -> neutral mid-gray (128, 128, 128)
        let stream: [u16; 12] = [
            0, MDEC_END_OF_DATA,
            0, MDEC_END_OF_DATA,
            0, MDEC_END_OF_DATA,
            0, MDEC_END_OF_DATA,
            0, MDEC_END_OF_DATA,
            0, MDEC_END_OF_DATA,
        ];
        let mut blk = Macroblock([0; DSIZE2 * 6]);
        let end = unsafe { rl2blk(&mut blk.0, stream.as_ptr(), &iq_y, &iq_uv) };
        assert_eq!(end, unsafe { stream.as_ptr().add(12) });

        let mut rgb24 = [0u8; SIZE_OF_24B_BLOCK];
        yuv2rgb24_scalar(&blk.0, &mut rgb24, false);
        assert!(rgb24.iter().all(|&b| b == 128));

        let mut rgb15 = [0u16; 256];
        yuv2rgb15(&blk.0, &mut rgb15, MDEC0_STP, false);
        // mid-gray 5-bit (16, 16, 16) with STP bit set
        let expected = 0x8000 | (16 << 10) | (16 << 5) | 16;
        assert!(rgb15.iter().all(|&p| p == expected));
    }

    #[test]
    fn rle_sign_extension_and_run_length() {
        // Run = 3 (0x0c00), Val = -1 (0x03ff)
        let word: u16 = (3 << 10) | 0x03ff;
        assert_eq!(rle_run(word), 3);
        assert_eq!(rle_val(word), -1);
        // Run = 0, Val = -512 (0x0200)
        assert_eq!(rle_val(0x0200), -512);
        // Run = 0, Val = +511 (0x01ff)
        assert_eq!(rle_val(0x01ff), 511);
    }
}
