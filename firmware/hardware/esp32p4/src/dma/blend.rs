/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// The PPA blend engine's DMA2D channels: background in, foreground in,
/// result out. Nothing else uses them.
const BLEND_BG_CH: usize = 1;
const BLEND_FG_CH: usize = 2;
const BLEND_RX_CH: usize = 1;
const BLEND_RX_TRIGGER: u8 = 2;
const BLEND_BG_TRIGGER: u8 = 2;
const BLEND_FG_TRIGGER: u8 = 3;
const BLEND_RGB565: u8 = 2;

/// Most blends queued behind one scale: the GBA controls take 7.
pub(crate) const BLENDS: usize = 8;

/// The blend queue is free, or a task is filling it or done with it.
const IDLE: usize = usize::MAX;
/// Blends wait for the scale. Below it, the index of the running one.
pub(super) const QUEUED: usize = BLENDS;
const DONE: usize = BLENDS + 1;
const FAILED: usize = BLENDS + 2;
static BLEND_STATE: AtomicUsize = AtomicUsize::new(IDLE);
static BLEND_BUSY: AtomicBool = AtomicBool::new(false);
static BLEND_WAKER: AtomicWaker = AtomicWaker::new();

/// The queued blends' descriptors (background, foreground, output), alone in
/// their cache lines, and their number.
#[repr(C, align(128))]
struct BlendQueue([[[u32; 6]; 3]; BLENDS], usize, bool);
static mut BLEND_QUEUE: BlendQueue = BlendQueue([[[0; 6]; 3]; BLENDS], 0, false);

#[esp_hal::ram]
fn blend_channels_reset() {
    let dma = DMA2D::regs();
    for ch in [BLEND_BG_CH, BLEND_FG_CH] {
        dma.out_link_conf_ch(ch).modify(|_, w| w.outlink_stop_ch().set_bit());
        dma.out_conf0_ch(ch).modify(|_, w| w.out_cmd_disable_ch().set_bit());
    }
    dma.in_link_conf_ch(BLEND_RX_CH).modify(|_, w| w.inlink_stop_ch().set_bit());
    dma.in_conf0_ch(BLEND_RX_CH).modify(|_, w| w.in_cmd_disable_ch().set_bit());
    // Outstanding AXI transactions must drain before the channels reset.
    while ![BLEND_BG_CH, BLEND_FG_CH].iter().all(|&ch| dma.out_state_ch(ch).read().out_reset_avail_ch().bit())
        || !dma.in_state_ch(BLEND_RX_CH).read().in_reset_avail_ch().bit()
    {
        core::hint::spin_loop();
    }
    for ch in [BLEND_BG_CH, BLEND_FG_CH] {
        dma.out_conf0_ch(ch).modify(|_, w| w.out_rst_ch().set_bit());
        dma.out_conf0_ch(ch).modify(|_, w| w.out_rst_ch().clear_bit());
        dma.out_conf0_ch(ch).reset();
        dma.out_peri_sel_ch(ch).reset();
        // SAFETY: all bits of the clear register are valid.
        unsafe { dma.out_int_clr_ch(ch).write(|w| w.bits(u32::MAX)) };
    }
    dma.in_conf0_ch(BLEND_RX_CH).modify(|_, w| w.in_rst_ch().set_bit());
    dma.in_conf0_ch(BLEND_RX_CH).modify(|_, w| w.in_rst_ch().clear_bit());
    dma.in_conf0_ch(BLEND_RX_CH).reset();
    dma.in_peri_sel_ch(BLEND_RX_CH).reset();
    // SAFETY: all bits of the clear register are valid.
    unsafe { dma.in_int_clr_ch(BLEND_RX_CH).write(|w| w.bits(u32::MAX)) };
}

/// If the queue is still at `from`, start its next blend, or wake the task
/// after the last. Called by the interrupts that end a scale or a blend: no
/// task has to run in between, as each could wait for a core a few
/// milliseconds.
#[esp_hal::ram]
pub(super) fn blend_next(from: usize) {
    critical_section::with(|_| {
        if BLEND_STATE.load(Ordering::Acquire) != from {
            return;
        }
        let next = if from == QUEUED { 0 } else { from + 1 };
        // SAFETY: from `QUEUED` on, nothing changes the queue until its job
        // is dropped, which takes this critical section.
        let queue = unsafe { &*(&raw const BLEND_QUEUE) };
        let Some(descs) = queue.0[..queue.1].get(next) else {
            BLEND_STATE.store(DONE, Ordering::Release);
            BLEND_WAKER.wake();
            return;
        };
        BLEND_STATE.store(next, Ordering::Release);
        blend_start(descs, queue.2);
    });
}

/// The running blend finished or failed.
#[esp_hal::ram]
pub(super) extern "C" fn blend_done() {
    let dma = DMA2D::regs();
    // SAFETY: zero is a valid value (every interrupt masked).
    dma.in_int_ena_ch(BLEND_RX_CH).write(|w| unsafe { w.bits(0) });
    let ok = dma.in_int_raw_ch(BLEND_RX_CH).read().in_suc_eof_ch_int_raw().bit();
    let running = BLEND_STATE.load(Ordering::Acquire);
    if running >= BLENDS {
        return;
    }
    if ok {
        blend_next(running);
    } else {
        BLEND_STATE.store(FAILED, Ordering::Release);
        BLEND_WAKER.wake();
    }
}

/// Start the PPA on one blend's descriptors.
fn blend_start(descs: &[[u32; 6]; 3], opaque: bool) {
    blend_channels_reset();
    let dma = DMA2D::regs();
    let ppa = PPA::regs();
    let (w, h) = (descs[0][0] >> 14 & 0x3fff, descs[0][0] & 0x3fff);
    ppa.blend_trans_mode().modify(|_, w| w.blend_rst().set_bit());
    ppa.blend_trans_mode().modify(|_, w| w.blend_rst().clear_bit());
    // SAFETY: every field written takes the values given (as ESP-IDF's
    // `ppa_do_blend`).
    unsafe {
        for (ch, trigger) in [(BLEND_BG_CH, BLEND_BG_TRIGGER), (BLEND_FG_CH, BLEND_FG_TRIGGER)] {
            dma.out_peri_sel_ch(ch).write(|w| w.out_peri_sel_ch().bits(trigger));
            dma.out_conf0_ch(ch).modify(|_, w| {
                w.out_eof_mode_ch().set_bit();
                w.out_page_bound_en_ch().set_bit();
                w.out_mem_burst_length_ch().bits(BURST_128_BYTES);
                w.out_macro_block_size_ch().bits(MACRO_BLOCK_NONE);
                w.outdscr_burst_en_ch().set_bit()
            });
        }
        dma.in_peri_sel_ch(BLEND_RX_CH).write(|w| w.in_peri_sel_ch().bits(BLEND_RX_TRIGGER));
        dma.in_conf0_ch(BLEND_RX_CH).modify(|_, w| {
            w.in_page_bound_en_ch().set_bit();
            w.in_mem_burst_length_ch().bits(BURST_128_BYTES);
            w.in_macro_block_size_ch().bits(MACRO_BLOCK_NONE);
            w.indscr_burst_en_ch().set_bit()
        });
        ppa.blend_color_mode().write(|w| {
            w.blend0_rx_cm().bits(BLEND_RGB565);
            w.blend1_rx_cm().bits(BLEND_RGB565);
            w.blend_tx_cm().bits(BLEND_RGB565)
        });
        ppa.blend_byte_order().reset();
        // Background opaque, foreground at requested opacity: replace both alphas.
        ppa.blend_fix_alpha().write(|w| {
            w.blend0_rx_fix_alpha().bits(0xff);
            w.blend0_rx_alpha_mod().bits(1);
            w.blend1_rx_fix_alpha().bits(if opaque { 0xff } else { 0x80 });
            w.blend1_rx_alpha_mod().bits(1)
        });
        ppa.blend_tx_size().write(|r| r.blend_hb().bits(w as u16).blend_vb().bits(h as u16));
        // Black foreground is keyed out (shows the background); the
        // background is never keyed (its range is empty).
        ppa.ck_fg_low().write(|w| w.bits(0));
        ppa.ck_fg_high().write(|w| w.bits(0));
        ppa.ck_bg_low().write(|w| w.bits(0x00ff_ffff));
        ppa.ck_bg_high().write(|w| w.bits(0));
        ppa.ck_default().write(|w| w.bits(0));
    }
    // SAFETY: the descriptors address buffers that stay valid until the
    // job is dropped (`blend_queue`).
    unsafe {
        dma.out_link_addr_ch(BLEND_BG_CH).write(|w| w.outlink_addr_ch().bits(&raw const descs[0] as u32));
        dma.out_link_addr_ch(BLEND_FG_CH).write(|w| w.outlink_addr_ch().bits(&raw const descs[1] as u32));
        dma.in_link_addr_ch(BLEND_RX_CH).write(|w| w.inlink_addr_ch().bits(&raw const descs[2] as u32));
    }
    dma.in_int_ena_ch(BLEND_RX_CH).write(|w| {
        w.in_suc_eof_ch_int_ena().set_bit();
        w.in_err_eof_ch_int_ena().set_bit();
        w.in_dscr_err_ch_int_ena().set_bit();
        w.in_dscr_empty_ch_int_ena().set_bit()
    });
    dma.out_link_conf_ch(BLEND_BG_CH).modify(|_, w| w.outlink_start_ch().set_bit());
    dma.out_link_conf_ch(BLEND_FG_CH).modify(|_, w| w.outlink_start_ch().set_bit());
    dma.in_link_conf_ch(BLEND_RX_CH).modify(|_, w| w.inlink_start_ch().set_bit());
    // The mode bits first; `update` then latches them (as ESP-IDF; in one
    // write the engine stays in bypass).
    ppa.blend_trans_mode().modify(|_, w| {
        w.blend_bypass().clear_bit();
        w.blend_fix_pixel_fill_en().clear_bit();
        w.blend_en().set_bit()
    });
    ppa.blend_trans_mode().modify(|_, w| w.update().set_bit());
}

/// Blends queued behind the next scale. Dropping it stops them.
pub(crate) struct BlendJob {
    /// The rows they change.
    rows: (usize, usize),
}

impl BlendJob {
    /// Once the scale is done: wait for the blends. False if one failed.
    pub(crate) async fn wait(self) -> bool {
        let done = poll_fn(|cx| {
            // Register first, so a finish between the check and the sleep
            // wakes us.
            BLEND_WAKER.register(cx.waker());
            match BLEND_STATE.load(Ordering::Acquire) {
                DONE => Poll::Ready(true),
                FAILED => Poll::Ready(false),
                _ => Poll::Pending,
            }
        });
        let ok = with_timeout(Duration::from_micros(TIMEOUT_US), done).await.unwrap_or(false);
        let (addr, bytes) = self.rows;
        drop(self);
        // SAFETY: the rows are whole cache lines (`blend_queue`), and the DMA
        // is done with them.
        unsafe { DmaAlignedRef::new_unchecked(core::slice::from_raw_parts(addr as *const u8, bytes)).invalidate() };
        ok
    }
}

impl Drop for BlendJob {
    fn drop(&mut self) {
        critical_section::with(|_| {
            BLEND_STATE.store(IDLE, Ordering::Release);
            // SAFETY: zero is a valid value (every interrupt masked).
            DMA2D::regs().in_int_ena_ch(BLEND_RX_CH).write(|w| unsafe { w.bits(0) });
            PPA::regs().blend_trans_mode().modify(|_, w| w.blend_en().clear_bit());
            blend_channels_reset();
        });
        BLEND_BUSY.store(false, Ordering::Release);
    }
}

/// Queue `blends` over `dst` (`dst_size`, whose rows must be whole cache
/// lines) behind the scale started next, which must write `dst`'s caches
/// back ([`srm_start`] does). None if the PPA cannot do them.
///
/// # Safety
///
/// The foregrounds are live pictures; they and `dst` stay untouched, but for
/// that scale, until the job is dropped.
pub(crate) unsafe fn blend_queue(blends: &[Blend], dst: &mut [u16], dst_size: (u32, u32), opaque: bool, dirty: bool) -> Option<BlendJob> {
    let (dw, dh) = dst_size;
    let (dst_addr, row_bytes) = (dst.as_mut_ptr() as usize, dw as usize * 2);
    if blends.is_empty() || blends.len() > BLENDS || dw > 0x3fff || dh > 0x3fff || dst.len() < (dw * dh) as usize {
        return None;
    }
    if row_bytes % LINE != 0 || dst_addr % LINE != 0 || !dma_range(dst_addr, dh as usize * row_bytes) {
        return None;
    }
    for b in blends {
        let (fw, fh) = (b.fg_pic_w, b.y + b.h);
        if b.w == 0 || b.h == 0 || fw > 0x3fff || b.fg_x + b.w > fw || b.x + b.w > dw || fh > dh {
            return None;
        }
        if !dma_range(b.fg as usize, (fw * fh * 2) as usize) {
            return None;
        }
    }
    if BLEND_BUSY.swap(true, Ordering::Acquire) {
        return None;
    }
    const DMA2D_MODE: u32 = 1 << 29;
    const EOF: u32 = 1 << 30;
    const OWNER: u32 = 1 << 31;
    // SAFETY: `BLEND_BUSY` is held and the state is `IDLE`: nothing else
    // uses the queue.
    let queue = unsafe { &mut *(&raw mut BLEND_QUEUE) };
    queue.1 = blends.len();
    queue.2 = opaque;
    for (descs, b) in queue.0.iter_mut().zip(blends) {
        let (size, pic) = (b.h | (b.w << 14) | DMA2D_MODE | EOF | OWNER, |w: u32, h: u32| h | (w << 14) | (DSCR_RGB565 << 28));
        let below = [size, pic(dw, dh), b.y | (b.x << 14), dst_addr as u32, 0, 0];
        let above = [size, pic(b.fg_pic_w, b.y + b.h), b.y | (b.fg_x << 14), b.fg as u32, 0, 0];
        *descs = [below, above, below];
        // SAFETY: live pixels (caller); writing back only makes memory
        // current.
        if dirty {
            unsafe {
                DmaAlignedRef::new_unchecked(core::slice::from_raw_parts(b.fg.cast::<u8>(), (b.fg_pic_w * (b.y + b.h) * 2) as usize)).writeback();
            }
        }
    }
    // SAFETY: the queue is alone in its cache lines.
    unsafe { DmaAlignedMut::new_unchecked(core::slice::from_mut(queue)).writeback() };
    let first = blends.iter().map(|b| b.y).min().unwrap_or(0) as usize;
    let end = blends.iter().map(|b| b.y + b.h).max().unwrap_or(0) as usize;
    BLEND_STATE.store(QUEUED, Ordering::Release);
    Some(BlendJob { rows: (dst_addr + first * row_bytes, (end - first) * row_bytes) })
}
