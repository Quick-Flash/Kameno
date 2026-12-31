/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Hardware copies, fills and scaling.
//!
//! - Copies and fills run on one AXI-GDMA channel in memory-to-memory mode
//!   with 128-byte bursts. Descriptors live in internal RAM (256 per side,
//!   3968 bytes each, so about 1 MB per batch; bigger jobs run in batches).
//! - Cache coherency: before a batch, the source range is written back and
//!   the destination range invalidated, with the cache helpers behind
//!   `esp_hal::dma::aligned` (the ones esp-hal's own DMA buffers use). A
//!   destination range must cover whole 128-byte cache lines, so the head and
//!   tail of a copy that do not are done by the CPU. Nothing touches the
//!   destination interior while the batch runs.
//! - One engine exists. If it is busy (another task's copy in flight) or
//!   missing (`install` not called), or the DMA fails, the work runs on the
//!   CPU instead; callers never see a failure.
//! - Fills copy from one pre-filled block that every source descriptor
//!   points at.
//! - Scaling and rotation use the PPA SRM engine through [`srm_scale`].

use core::cell::RefCell;
use core::future::poll_fn;
use core::ops::Deref;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering, compiler_fence};
use core::task::Poll;

use critical_section::Mutex;
use embassy_sync::waitqueue::AtomicWaker;
use embassy_time::{Duration, with_timeout};
use esp_hal::Blocking;
use esp_hal::dma::aligned::{DmaAlignedMut, DmaAlignedRef, InternalMemory};
use esp_hal::dma::{
    AxiExternalBurst, AxiGdma, AxiGdmaConfig, AxiInternalBurst, BurstSize, DmaDescriptor, DmaRxBuffer, DmaTxBuffer,
    Mem2Mem, Mem2MemRx, Mem2MemRxTransfer, Mem2MemTx, Mem2MemTxTransfer, Preparation,
};
use esp_hal::interrupt::{InterruptHandler, Priority, bind_handler};
use esp_hal::peripherals::{DMA2D, Interrupt, DMA2D_RX_CH0, DMA2D_TX_CH0, DMA_AXI_CH0, PPA};
use esp_hal::ppa::srm::Srm;

use crate::board::{Blend, EspError};
use crate::pie::{Pixels, double_line};

/// Descriptors per side in one batch.
const MAX_DESC: usize = 256;
/// Bytes per descriptor: the largest multiple of 128 below 4096.
const CHUNK: usize = 3968;

mod blend;
mod copy;
mod scale;

use blend::{QUEUED, blend_done, blend_next};
pub(crate) use blend::{BLENDS, blend_queue};
pub use copy::{DmaCopier, RectCopier, fill_rows};
pub use scale::Doubler;
pub(crate) use scale::integer_scale;

/// Cache line size the DMA ranges must respect (the L2 line, PSRAM's cache).
const LINE: usize = 128;
/// A batch that has not finished by then failed.
const TIMEOUT_US: u64 = 100_000;
/// Copies and fills below this many bytes stay on the CPU.
pub(crate) const MIN_DMA_BYTES: usize = 16 * 1024;

/// Mapped PSRAM and HP RAM (cached); only these are DMA'd.
const PSRAM: core::ops::Range<usize> = 0x4800_0000..0x4C00_0000;
const HP_RAM: core::ops::Range<usize> = 0x4FF0_0000..0x4FFC_0000;

type Rx = Mem2MemRx<'static, Blocking, AxiGdma>;
type Tx = Mem2MemTx<'static, Blocking, AxiGdma>;
type RxRun = Mem2MemRxTransfer<'static, RxChain, Blocking, AxiGdma>;
type TxRun = Mem2MemTxTransfer<'static, TxChain, Blocking, AxiGdma>;
type Descs = InternalMemory<[DmaDescriptor; MAX_DESC]>;

static mut TX_DESCS: Descs = InternalMemory::new([DmaDescriptor::EMPTY; MAX_DESC]);
static mut RX_DESCS: Descs = InternalMemory::new([DmaDescriptor::EMPTY; MAX_DESC]);

/// The block every fill descriptor reads, `FILL_COLOR` repeated.
#[repr(C, align(128))]
struct Block([u8; CHUNK]);
static mut FILL_BLOCK: Block = Block([0; CHUNK]);
/// The color in `FILL_BLOCK`; above 0xFFFF when it holds none yet.
static FILL_COLOR: AtomicU32 = AtomicU32::new(u32::MAX);

/// A linked list of descriptors being built for one side of a batch.
struct Chain {
    descs: &'static mut Descs,
    len: usize,
    /// Some address is in PSRAM.
    psram: bool,
    /// First address, for the burst alignment promise.
    first: usize,
}

impl Chain {
    fn clear(&mut self) {
        self.len = 0;
        self.psram = false;
    }

    fn add(&mut self, buffer: *mut u8, n: usize) {
        if self.len == 0 {
            self.first = buffer as usize;
        }
        self.psram |= PSRAM.contains(&(buffer as usize));
        let mut descs = self.descs.get_mut();
        let d = &mut descs[self.len];
        d.buffer = buffer;
        d.set_size(n);
        d.set_length(n);
        self.len += 1;
    }

    /// Link the descriptors, hand them to the DMA, and describe the chain.
    fn prepare(&mut self, rx: bool) -> Preparation {
        let n = self.len;
        let mut descs = self.descs.get_mut();
        let start = descs.as_mut_ptr();
        for i in 0..n {
            let last = i + 1 == n;
            // SAFETY: `i < n <= MAX_DESC`, inside the array.
            let next = if last { null_mut() } else { unsafe { start.add(i + 1) } };
            let d = &mut descs[i];
            d.next = next;
            if rx {
                d.reset_for_rx();
            } else {
                d.reset_for_tx(last);
            }
        }
        // SAFETY: the array is 64-byte aligned internal RAM; its lines hold
        // only descriptors, so writing back a partial last line is harmless.
        unsafe { DmaAlignedMut::new_unchecked(&mut descs[..n]) }.writeback();
        Preparation {
            start,
            accesses_psram: self.psram,
            burst_align: burst_for(self.first),
            check_owner: None,
            auto_write_back: rx,
        }
    }
}

/// The largest burst a buffer at `addr` can promise.
fn burst_for(addr: usize) -> Option<BurstSize> {
    match addr.trailing_zeros() {
        0..=1 => None,
        2 => Some(BurstSize::Size4),
        3 => Some(BurstSize::Size8),
        4 => Some(BurstSize::Size16),
        5 => Some(BurstSize::Size32),
        6 => Some(BurstSize::Size64),
        _ => Some(BurstSize::Size128),
    }
}

struct TxChain(Chain);
struct RxChain(Chain);

// SAFETY: the chain's descriptors are statics, and the buffers they point at
// stay valid until the transfer ends (`Lease` keeps the batch's contract:
// callers keep the buffers untouched until the future completes).
unsafe impl DmaTxBuffer for TxChain {
    type View = Self;
    type Final = Self;

    fn prepare(&mut self) -> Preparation {
        self.0.prepare(false)
    }

    fn into_view(self) -> Self {
        self
    }

    fn from_view(view: Self) -> Self {
        view
    }
}

// SAFETY: as for `TxChain`; the destination ranges are whole cache lines and
// were invalidated when queued.
unsafe impl DmaRxBuffer for RxChain {
    type View = Self;
    type Final = Self;

    fn prepare(&mut self) -> Preparation {
        self.0.prepare(true)
    }

    fn into_view(self) -> Self {
        self
    }

    fn from_view(view: Self) -> Self {
        view
    }
}

impl RxChain {
    /// The DMA gave the last receive descriptor back.
    fn finished(&self) -> bool {
        let n = self.0.len;
        let descs = self.0.descs.get_ref();
        let last = &descs[n - 1];
        // SAFETY: the descriptor is in the aligned internal-RAM array and
        // the CPU does not write it while the DMA runs, so dropping its
        // cache line only discards a stale copy of what the DMA writes back.
        unsafe { DmaAlignedRef::new_unchecked(last) }.invalidate();
        // SAFETY: `last` is a valid descriptor; the DMA updates it.
        !unsafe { core::ptr::read_volatile(&last.flags) }.owner()
    }
}

/// The channel and its descriptor chains.
struct Engine {
    rx: Rx,
    tx: Tx,
    rx_chain: RxChain,
    tx_chain: TxChain,
}

// SAFETY: the DMA channel halves, the descriptor statics and the raw buffer
// pointers inside are only used by whoever holds the engine (it moves
// through `ENGINE` one owner at a time).
unsafe impl Send for Engine {}

static ENGINE: Mutex<RefCell<Option<Engine>>> = Mutex::new(RefCell::new(None));

struct Running {
    rx: Option<RxRun>,
    tx: Option<TxRun>,
}

// SAFETY: as for `Engine`.
unsafe impl Send for Running {}

impl Running {
    fn into_engine(&mut self) -> Option<Engine> {
        let (rx, rx_chain) = self.rx.take()?.stop();
        let (tx, tx_chain) = self.tx.take()?.stop();
        Some(Engine { rx, tx, rx_chain, tx_chain })
    }
}

impl Engine {
    /// Start the queued batch.
    fn start(self) -> Result<Running, Engine> {
        let Engine { rx, tx, rx_chain, tx_chain } = self;
        let rx_run = match rx.receive(rx_chain) {
            Ok(run) => run,
            Err((_, rx, rx_chain)) => return Err(Engine { rx, tx, rx_chain, tx_chain }),
        };
        match tx.send(tx_chain) {
            Ok(tx_run) => Ok(Running { rx: Some(rx_run), tx: Some(tx_run) }),
            Err((_, tx, tx_chain)) => {
                let (rx, rx_chain) = rx_run.stop();
                Err(Engine { rx, tx, rx_chain, tx_chain })
            }
        }
    }
}

/// Exclusive use of the engine for one job; hands it back when dropped, even
/// if the job's future was dropped mid-transfer.
struct Lease {
    engine: Option<Engine>,
    running: Option<Running>,
    queued: usize,
}

impl Lease {
    fn acquire() -> Option<Self> {
        let lease = Self::try_acquire();
        if lease.is_none() {
            count(DMA_BUSY);
        }
        lease
    }

    fn try_acquire() -> Option<Self> {
        let mut engine = critical_section::with(|cs| ENGINE.borrow_ref_mut(cs).take())?;
        engine.rx_chain.0.clear();
        engine.tx_chain.0.clear();
        Some(Self { engine: Some(engine), running: None, queued: 0 })
    }

    /// Queue `n` bytes (a multiple of 128 at a 128-aligned `dst`) from `src`,
    /// or from the fill block. False if the batch is full: run it first.
    fn push(&mut self, dst: *mut u8, src: Option<*const u8>, n: usize) -> bool {
        // SAFETY: `dst` is valid for `n` bytes (caller); the range is whole
        // cache lines, nothing reads it until the batch is done, and any
        // dirty lines in it are about to be overwritten in full.
        unsafe { DmaAlignedRef::new_unchecked(core::slice::from_raw_parts(dst, n)) }.invalidate();
        self.add(dst, src, n)
    }

    /// As `push`, for a `dst` of which nothing is in the cache.
    fn add(&mut self, dst: *mut u8, src: Option<*const u8>, n: usize) -> bool {
        let Some(engine) = self.engine.as_mut() else { return false };
        if engine.rx_chain.0.len + n.div_ceil(CHUNK) > MAX_DESC {
            return false;
        }
        if let Some(src) = src {
            // SAFETY: `src` is valid for `n` bytes (caller); writing back
            // the cache lines it covers only makes memory current.
            unsafe { DmaAlignedRef::new_unchecked(core::slice::from_raw_parts(src, n)) }.writeback();
        }
        let mut off = 0;
        while off < n {
            let c = CHUNK.min(n - off);
            // SAFETY: `off < n`, inside both ranges.
            let (d, s) = unsafe {
                (dst.add(off), src.map_or((&raw mut FILL_BLOCK).cast::<u8>(), |s| s.add(off).cast_mut()))
            };
            engine.rx_chain.0.add(d, c);
            engine.tx_chain.0.add(s, c);
            off += c;
        }
        self.queued += n;
        true
    }

    /// Queue each `row`-byte row of the `n` bytes at `src`, `times` times in
    /// a row. False if that is no job for the DMA in one batch.
    ///
    /// # Safety
    ///
    /// As [`DmaCopier::repeat_rows`].
    unsafe fn push_repeated(&mut self, dst: *mut u8, src: *const u8, n: usize, row: usize, times: usize) -> bool {
        let Some(engine) = self.engine.as_mut() else { return false };
        let rows = n / row;
        if !(dst as usize | row).is_multiple_of(LINE) || row > CHUNK || rows * times > MAX_DESC {
            return false;
        }
        // SAFETY of both: as in `push`; the destination is whole lines.
        unsafe { DmaAlignedRef::new_unchecked(core::slice::from_raw_parts(dst, n * times)) }.invalidate();
        unsafe { DmaAlignedRef::new_unchecked(core::slice::from_raw_parts(src, n)) }.writeback();
        for i in 0..rows * times {
            // SAFETY: inside the two ranges.
            let (d, s) = unsafe { (dst.add(i * row), src.add(i / times * row).cast_mut()) };
            engine.rx_chain.0.add(d, row);
            engine.tx_chain.0.add(s, row);
        }
        self.queued += n * times;
        true
    }

    /// Start whatever is queued. False if the DMA refused it.
    fn start(&mut self) -> bool {
        if self.queued == 0 {
            return true;
        }
        let Some(engine) = self.engine.take() else { return false };
        match engine.start() {
            Ok(running) => {
                self.running = Some(running);
                true
            }
            Err(engine) => {
                self.engine = Some(engine);
                false
            }
        }
    }

    fn done(&self) -> bool {
        match &self.running {
            Some(running) => running.rx.as_ref().is_some_and(|rx| Deref::deref(rx).finished()),
            None => true,
        }
    }

    /// Stop the channel and take the engine back, ready for another batch.
    fn finish(&mut self) {
        if let Some(mut running) = self.running.take() {
            self.engine = running.into_engine();
        }
        if let Some(engine) = self.engine.as_mut() {
            engine.rx_chain.0.clear();
            engine.tx_chain.0.clear();
        }
        self.queued = 0;
    }

    /// Run the queued batch to the end, polling from the calling core.
    fn run_blocking(&mut self) -> bool {
        if !self.start() {
            return false;
        }
        let t0 = crate::now_us();
        while !self.done() && crate::now_us().wrapping_sub(t0) < TIMEOUT_US {
            core::hint::spin_loop();
        }
        let ok = self.done();
        self.finish();
        count(if ok { DMA_OK } else { DMA_FAIL });
        ok
    }

    /// As `run_blocking`, but lets other tasks run while it waits.
    async fn run(&mut self) -> bool {
        if !self.start() {
            return false;
        }
        let t0 = crate::now_us();
        let ok = poll_fn(|cx| {
            if self.done() {
                Poll::Ready(true)
            } else if crate::now_us().wrapping_sub(t0) >= TIMEOUT_US {
                Poll::Ready(false)
            } else {
                cx.waker().wake_by_ref();
                Poll::Pending
            }
        })
        .await;
        self.finish();
        count(if ok { DMA_OK } else { DMA_FAIL });
        ok
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        if let Some(mut running) = self.running.take() {
            self.engine = running.into_engine();
        }
        if let Some(engine) = self.engine.take() {
            critical_section::with(|cs| *ENGINE.borrow_ref_mut(cs) = Some(engine));
        }
    }
}

/// Whether the DMA can reach `[addr, addr + n)`.
fn dma_range(addr: usize, n: usize) -> bool {
    let end = addr.saturating_add(n);
    [&PSRAM, &HP_RAM].iter().any(|r| r.contains(&addr) && end <= r.end)
}

/// Jobs by outcome, for diagnostics: DMA batches run / failed (timeout or
/// refused), fills and copies that stayed on the CPU (busy engine), and SRM
/// scales run / refused.
pub static STATS: [AtomicU32; 6] = [const { AtomicU32::new(0) }; 6];
const DMA_OK: usize = 0;
const DMA_FAIL: usize = 1;
const DMA_BUSY: usize = 2;
const SRM_OK: usize = 3;
const SRM_FAIL: usize = 4;

fn count(i: usize) {
    let n = STATS[i].fetch_add(1, Ordering::Relaxed) + 1;
    if n == 1 || n % 256 == 0 {
        const NAMES: [&str; 5] = ["dma ok", "dma failed", "dma busy (CPU)", "srm ok", "srm refused (CPU)"];
        log::info!("dma: {} x{}", NAMES[i], n);
    }
}

static SRM: Mutex<RefCell<Option<Srm<'static, Blocking>>>> = Mutex::new(RefCell::new(None));

/// SRM descriptors (tx, rx), alone in their cache lines.
#[repr(C, align(128))]
struct SrmDescs([[u32; 6]; 2]);
static mut SRM_DESCS: SrmDescs = SrmDescs([[0; 6]; 2]);

/// DMA2D channel pair the SRM uses (`install` hands out channel 0 of each).
const SRM_CH: usize = 0;
const SRM_TRIGGER: u8 = 1;
const BURST_128_BYTES: u8 = 4;
const MACRO_BLOCK_NONE: u8 = 3;
/// Input block, in pixels: 34 for a 32-pixel SRM block.
const SRM_BLOCK: u16 = 34;
const SRM_RGB565: u8 = 2;
/// DMA2D descriptor pixel size code for RGB565.
const DSCR_RGB565: u32 = 3;

static SRM_WAKER: AtomicWaker = AtomicWaker::new();

/// The SRM's receive channel finished or failed: wake the waiting task, and
/// mask the interrupt (the raw status stays set for `srm_poll`).
/// Blends queued behind the scale start here.
#[esp_hal::ram]
extern "C" fn srm_done() {
    // SAFETY: zero is a valid value (every interrupt masked).
    DMA2D::regs().in_int_ena_ch(SRM_CH).write(|w| unsafe { w.bits(0) });
    if srm_poll() == Some(true) {
        blend_next(QUEUED);
    }
    SRM_WAKER.wake();
}

/// Stop and reset the SRM's DMA2D channels and drop their interrupt flags
/// (as esp-hal's `Channels::reset`).
fn srm_channels_reset() {
    let dma = DMA2D::regs();
    dma.out_link_conf_ch(SRM_CH).modify(|_, w| w.outlink_stop_ch().set_bit());
    dma.in_link_conf_ch(SRM_CH).modify(|_, w| w.inlink_stop_ch().set_bit());
    dma.out_conf0_ch(SRM_CH).modify(|_, w| w.out_cmd_disable_ch().set_bit());
    dma.in_conf0_ch(SRM_CH).modify(|_, w| w.in_cmd_disable_ch().set_bit());
    // Outstanding AXI transactions must drain before the channels reset.
    while !dma.out_state_ch(SRM_CH).read().out_reset_avail_ch().bit() || !dma.in_state_ch(SRM_CH).read().in_reset_avail_ch().bit() {
        core::hint::spin_loop();
    }
    dma.out_conf0_ch(SRM_CH).modify(|_, w| w.out_rst_ch().set_bit());
    dma.in_conf0_ch(SRM_CH).modify(|_, w| w.in_rst_ch().set_bit());
    dma.out_conf0_ch(SRM_CH).modify(|_, w| w.out_rst_ch().clear_bit());
    dma.in_conf0_ch(SRM_CH).modify(|_, w| w.in_rst_ch().clear_bit());
    dma.out_conf0_ch(SRM_CH).reset();
    dma.in_conf0_ch(SRM_CH).reset();
    dma.out_color_convert_ch(SRM_CH).reset();
    dma.out_scramble_ch(SRM_CH).reset();
    // The JPEG decoder converts color on this RX channel.
    dma.in_color_convert_ch0().reset();
    dma.in_scramble_ch0().reset();
    dma.out_peri_sel_ch(SRM_CH).reset();
    dma.in_peri_sel_ch(SRM_CH).reset();
    // SAFETY: all bits of the clear registers are valid.
    unsafe {
        dma.out_int_clr_ch(SRM_CH).write(|w| w.bits(u32::MAX));
        dma.in_int_clr_ch(SRM_CH).write(|w| w.bits(u32::MAX));
    }
}

/// The SRM's transfer: `Some(true)` when done, `Some(false)` on a hardware error.
fn srm_poll() -> Option<bool> {
    let dma = DMA2D::regs();
    let ppa = PPA::regs();
    let rx = dma.in_int_raw_ch(SRM_CH).read();
    let tx = dma.out_int_raw_ch(SRM_CH).read();
    if rx.in_dscr_err_ch_int_raw().bit()
        || rx.in_err_eof_ch_int_raw().bit()
        || rx.in_dscr_empty_ch_int_raw().bit()
        || tx.out_dscr_err_ch_int_raw().bit()
        || ppa.srm_param_err_st().read().bits() != 0
    {
        static LOGGED: AtomicBool = AtomicBool::new(false);
        if !LOGGED.swap(true, Ordering::Relaxed) {
            log::warn!(
                "srm_poll error: rx={:#x} tx={:#x} param_err={:#x}",
                rx.bits(),
                tx.bits(),
                ppa.srm_param_err_st().read().bits()
            );
        }
        return Some(false);
    }
    rx.in_suc_eof_ch_int_raw().bit().then_some(true)
}

/// An SRM transfer in flight. Holds the engine (the `Srm` owns the PPA and
/// both channels); dropping it stops the channels and gives the engine back.
struct SrmJob {
    srm: Option<Srm<'static, Blocking>>,
    dst: (usize, usize),
}

impl SrmJob {
    /// Wait for the transfer, yielding to other tasks, then make the
    /// destination visible to the CPU.
    async fn wait(self) -> bool {
        let done = poll_fn(|cx| {
            // Register first, so a finish between the poll and the sleep wakes us.
            SRM_WAKER.register(cx.waker());
            srm_poll().map_or(Poll::Pending, Poll::Ready)
        });
        let ok = with_timeout(Duration::from_micros(TIMEOUT_US), done).await.unwrap_or(false);
        self.finish(ok)
    }

    fn wait_blocking(self) -> bool {
        let t0 = crate::now_us();
        let ok = loop {
            match srm_poll() {
                Some(ok) => break ok,
                None if crate::now_us().wrapping_sub(t0) >= TIMEOUT_US => break false,
                None => core::hint::spin_loop(),
            }
        };
        self.finish(ok)
    }

    fn finish(self, ok: bool) -> bool {
        if ok {
            // SAFETY: `srm_start` checked that the destination covers whole
            // cache lines, and the DMA is done writing it.
            unsafe {
                DmaAlignedRef::new_unchecked(core::slice::from_raw_parts(self.dst.0 as *const u8, self.dst.1)).invalidate();
            }
        }
        ok
    }
}

impl Drop for SrmJob {
    fn drop(&mut self) {
        srm_channels_reset();
        if let Some(srm) = self.srm.take() {
            critical_section::with(|cs| *SRM.borrow_ref_mut(cs) = Some(srm));
        }
    }
}

/// DMA2D channel 0 of both directions (the SRM's), lent to the JPEG
/// decoder: RX channel 0 is the only one that reorders macro blocks and
/// converts color. Taking it fails while a scale runs; dropping it resets
/// the channels and gives them back.
pub(crate) struct Channel0(Option<Srm<'static, Blocking>>);

impl Channel0 {
    pub(crate) fn take() -> Option<Self> {
        let srm = critical_section::with(|cs| SRM.borrow_ref_mut(cs).take())?;
        srm_channels_reset();
        Some(Channel0(Some(srm)))
    }
}

impl Drop for Channel0 {
    fn drop(&mut self) {
        srm_channels_reset();
        if let Some(srm) = self.0.take() {
            critical_section::with(|cs| *SRM.borrow_ref_mut(cs) = Some(srm));
        }
    }
}

/// Validate and start scaling `src` (`src_size` RGB565 pixels), turned
/// `turns_cw` quarter turns clockwise, mirrored left to right if `mirror`,
/// into the `dst_size` RGB565 picture at `x, y`. `scale16` is the factor in
/// 16ths. `None` if the PPA cannot do it (engine busy or missing, picture
/// not aligned, overhangs the destination, factor out of range): nothing was
/// drawn. The buffers must stay untouched until the job is waited on or
/// dropped.
///
/// The PPA writes back and then invalidates the whole of `dst`, so it must be
/// a multiple of 128 bytes long at a 128-byte aligned address.
/// `crop` is the source columns to use, `(first, count)`: the DMA reads that
/// block of each `src_size.0`-wide row.
fn srm_start(
    src: &[u16], src_size: (u32, u32), crop: (u32, u32), dst: &mut [u16], dst_size: (u32, u32), x: u32, y: u32, scale16: (u32, u32), turns_cw: u8, mirror: bool,
) -> Option<SrmJob> {
    let (sw, sh) = src_size;
    let (cx, cw) = crop;
    if cw == 0 || cx.checked_add(cw).is_none_or(|end| end > sw) {
        return None;
    }
    let (dw, dh) = dst_size;
    if sw == 0 || sh == 0 || dw == 0 || dh == 0 || sw > 0x3fff || sh > 0x3fff || dw > 0x3fff || dh > 0x3fff {
        return None;
    }
    let (sx, sy) = scale16;
    if !(1..256 * 16).contains(&sx) || !(1..256 * 16).contains(&sy) || src.len() < (sw * sh) as usize || dst.len() < (dw * dh) as usize {
        return None;
    }
    let (uw, uh) = (cw * sx / 16, sh * sy / 16);
    let (ow, oh) = if turns_cw % 2 == 1 { (uh, uw) } else { (uw, uh) };
    // The PPA writes 2x2 blocks: an odd size or offset could spill a pixel
    // past the region. Output sizes are 13 bits.
    if (x | y | ow | oh) % 2 != 0 || ow == 0 || oh == 0 || ow > 0x1fff || oh > 0x1fff {
        return None;
    }
    if x + ow > dw || y + oh > dh {
        return None;
    }
    let (src_addr, src_bytes) = (src.as_ptr() as usize, src.len() * 2);
    let (dst_addr, dst_bytes) = (dst.as_mut_ptr() as usize, dst.len() * 2);
    if !dma_range(src_addr, src_bytes) || !dma_range(dst_addr, dst_bytes) || dst_addr % LINE != 0 || dst_bytes % LINE != 0 {
        return None;
    }
    let srm = critical_section::with(|cs| SRM.borrow_ref_mut(cs).take())?;
    // From here the job's drop gives the engine back.
    let job = SrmJob { srm: Some(srm), dst: (dst_addr, dst_bytes) };
    let angle = match turns_cw % 4 {
        0 => 0,
        1 => 3,
        2 => 2,
        _ => 1,
    };
    let dma = DMA2D::regs();
    let ppa = PPA::regs();
    srm_channels_reset();
    ppa.srm_scal_rotate().modify(|_, w| w.scal_rotate_rst().set_bit());
    ppa.srm_scal_rotate().modify(|_, w| w.scal_rotate_rst().clear_bit());
    // SAFETY: every field written takes the values given (as esp-hal's
    // `Srm::run`).
    unsafe {
        dma.out_peri_sel_ch(SRM_CH).modify(|_, w| w.out_peri_sel_ch().bits(SRM_TRIGGER));
        dma.in_peri_sel_ch(SRM_CH).modify(|_, w| w.in_peri_sel_ch().bits(SRM_TRIGGER));
        dma.out_conf0_ch(SRM_CH).modify(|_, w| {
            w.out_dscr_port_en_ch().set_bit();
            w.out_page_bound_en_ch().set_bit();
            w.out_mem_burst_length_ch().bits(BURST_128_BYTES);
            w.out_macro_block_size_ch().bits(MACRO_BLOCK_NONE);
            w.outdscr_burst_en_ch().set_bit()
        });
        dma.in_conf0_ch(SRM_CH).modify(|_, w| {
            w.in_dscr_port_en_ch().set_bit();
            w.in_page_bound_en_ch().set_bit();
            w.in_mem_burst_length_ch().bits(BURST_128_BYTES);
            w.in_macro_block_size_ch().bits(MACRO_BLOCK_NONE);
            w.indscr_burst_en_ch().set_bit()
        });
        dma.out_dscr_port_blk_ch(SRM_CH).write(|w| {
            w.out_dscr_port_blk_h_ch().bits(SRM_BLOCK);
            w.out_dscr_port_blk_v_ch().bits(SRM_BLOCK)
        });
        ppa.srm_byte_order().write(|w| w.srm_bk_size_sel().clear_bit());
        ppa.srm_color_mode().write(|w| {
            w.srm_rx_cm().bits(SRM_RGB565);
            w.srm_tx_cm().bits(SRM_RGB565);
            w.yuv_rx_range().clear_bit();
            w.yuv2rgb_protocal().clear_bit();
            w.yuv_tx_range().clear_bit();
            w.rgb2yuv_protocal().clear_bit();
            w.yuv422_rx_byte_order().bits(0)
        });
        ppa.srm_fix_alpha().reset();
        ppa.rgb2gray().reset();
        ppa.srm_scal_rotate().write(|w| {
            w.srm_scal_x_int().bits((sx >> 4) as u8);
            w.srm_scal_x_frag().bits((sx & 15) as u8);
            w.srm_scal_y_int().bits((sy >> 4) as u8);
            w.srm_scal_y_frag().bits((sy & 15) as u8);
            w.srm_rotate_angle().bits(angle);
            w.srm_mirror_x().bit(mirror);
            w.srm_mirror_y().bit(false)
        });
    }
    const DMA2D_MODE: u32 = 1 << 29;
    const EOF: u32 = 1 << 30;
    const OWNER: u32 = 1 << 31;
    let descriptor = |buffer: usize, pic: (u32, u32), block: (u32, u32), offset: (u32, u32)| {
        [
            block.1 | (block.0 << 14) | DMA2D_MODE | EOF | OWNER,
            pic.1 | (pic.0 << 14) | (DSCR_RGB565 << 28),
            offset.1 | (offset.0 << 14),
            buffer as u32,
            0,
            0,
        ]
    };
    // SAFETY: the descriptors are only used here, by one job at a time (the
    // job holds the engine), and the hardware is idle.
    let descs = unsafe { &mut *(&raw mut SRM_DESCS) };
    descs.0 = [descriptor(src_addr, src_size, (cw, sh), (cx, 0)), descriptor(dst_addr, dst_size, (2, 2), (x, y))];
    // SAFETY: the buffers stay untouched until the job ends and the
    // descriptors are alone in their cache lines; writing back only makes
    // memory current.
    unsafe {
        DmaAlignedRef::new_unchecked(core::slice::from_raw_parts(src_addr as *const u8, src_bytes)).writeback();
        DmaAlignedRef::new_unchecked(core::slice::from_raw_parts(dst_addr as *const u8, dst_bytes)).writeback();
        DmaAlignedMut::new_unchecked(&mut descs.0).writeback();
    }
    compiler_fence(Ordering::SeqCst);
    // SAFETY: the descriptors address valid buffers, as above.
    unsafe {
        dma.out_link_addr_ch(SRM_CH).write(|w| w.outlink_addr_ch().bits(&raw const descs.0[0] as u32));
        dma.in_link_addr_ch(SRM_CH).write(|w| w.inlink_addr_ch().bits(&raw const descs.0[1] as u32));
    }
    dma.in_int_ena_ch(SRM_CH).write(|w| {
        w.in_suc_eof_ch_int_ena().set_bit();
        w.in_err_eof_ch_int_ena().set_bit();
        w.in_dscr_err_ch_int_ena().set_bit();
        w.in_dscr_empty_ch_int_ena().set_bit()
    });
    dma.out_link_conf_ch(SRM_CH).modify(|_, w| w.outlink_start_ch().set_bit());
    dma.in_link_conf_ch(SRM_CH).modify(|_, w| w.inlink_start_ch().set_bit());
    ppa.srm_scal_rotate().modify(|_, w| w.scal_rotate_start().set_bit());
    Some(job)
}

/// Scale on the PPA, waiting for it on the CPU. See [`srm_start`]; false if
/// nothing was drawn.
pub(crate) fn srm_scale(
    src: &[u16], src_size: (u32, u32), crop: (u32, u32), dst: &mut [u16], dst_size: (u32, u32), x: u32, y: u32, scale16: u32, turns_cw: u8,
    mirror: bool,
) -> bool {
    let ok = srm_start(src, src_size, crop, dst, dst_size, x, y, (scale16, scale16), turns_cw, mirror).is_some_and(SrmJob::wait_blocking);
    count(if ok { SRM_OK } else { SRM_FAIL });
    ok
}

/// [`srm_scale`], yielding to other tasks while the PPA runs.
pub(crate) async fn srm_scale_async(
    src: &[u16], src_size: (u32, u32), crop: (u32, u32), dst: &mut [u16], dst_size: (u32, u32), x: u32, y: u32, scale16: u32, turns_cw: u8,
    mirror: bool,
) -> bool {
    let ok = match srm_start(src, src_size, crop, dst, dst_size, x, y, (scale16, scale16), turns_cw, mirror) {
        Some(job) => job.wait().await,
        None => false,
    };
    count(if ok { SRM_OK } else { SRM_FAIL });
    ok
}

/// Scale a picture with non-square source pixels.
pub(crate) async fn srm_stretch(
    src: &crate::gfx::Image, dst: &mut [u16], dst_size: (u32, u32),
    x: u32, y: u32, scale: (u32, u32),
) -> bool {
    let rows = &src.pixels()[..(src.pic_w * src.height) as usize];
    let job = srm_start(rows, (src.pic_w, src.height), (0, src.width), dst, dst_size, x, y, scale, 2, false);
    match job {
        Some(job) => job.wait().await,
        None => false,
    }
}

/// Take the DMA and PPA peripherals; call once from `platform::init`.
pub fn install(axi: DMA_AXI_CH0<'static>, ppa: PPA<'static>, srm_tx: DMA2D_TX_CH0<'static>, srm_rx: DMA2D_RX_CH0<'static>) {
    let config = AxiGdmaConfig::default()
        .with_internal_burst(AxiInternalBurst::Size128)
        .with_external_burst(AxiExternalBurst::Size128);
    let mut m2m = Mem2Mem::new(axi);
    if m2m.apply_dma_config(&config).is_err() {
        log::warn!("dma: burst config rejected; copies and fills stay on the CPU");
        return;
    }
    // SAFETY: `install` runs once, so these are the only references to the
    // descriptor statics.
    let (tx_descs, rx_descs) = unsafe { (&mut *(&raw mut TX_DESCS), &mut *(&raw mut RX_DESCS)) };
    let engine = Engine {
        rx: m2m.rx,
        tx: m2m.tx,
        rx_chain: RxChain(Chain { descs: rx_descs, len: 0, psram: false, first: 0 }),
        tx_chain: TxChain(Chain { descs: tx_descs, len: 0, psram: false, first: 0 }),
    };
    critical_section::with(|cs| {
        *ENGINE.borrow_ref_mut(cs) = Some(engine);
        *SRM.borrow_ref_mut(cs) = Some(Srm::new(ppa, srm_tx, srm_rx));
    });
    bind_handler(Interrupt::DMA2D_IN_CH0, InterruptHandler::new(srm_done, Priority::Priority1));
    bind_handler(Interrupt::DMA2D_IN_CH1, InterruptHandler::new(blend_done, Priority::Priority1));
}

/// While this lives, the PPA's DMA leaves gaps between its transfers. Without
/// them a CPU core that misses its caches waits three times as long, and a
/// game's emulation, which misses all the time, takes a tenth longer.
/// Scaling a picture then takes about 14 ms instead of 10.
pub struct Paced(());

impl Paced {
    #[expect(clippy::new_without_default, reason = "changes the hardware")]
    pub fn new() -> Self {
        // In 1/65536 of the bus's cycles: a transfer every 114 cycles, twice
        // that at most, one ahead of time. 640 is not enough for Final
        // Fantasy VI; at 256 a picture takes 29 ms.
        const RATE: u32 = 576;
        pace_dma2d(1, RATE << 17 | RATE);
        pace_dma2d(0, 1 << 16 | 1);
        Self(())
    }
}

impl Drop for Paced {
    fn drop(&mut self) {
        pace_dma2d(0, 0);
    }
}

/// Set the bus's regulator for the 2D-DMA's reads and writes, as ESP-IDF's
/// `axi_icm_ll_set_qos_burstiness` (`command` 0; bit 0 of `data` turns it
/// on) and `axi_icm_ll_set_qos_peak_transaction_rate` (1).
fn pace_dma2d(command: u32, data: u32) {
    // ICM_AXI_QOS, which esp-hal does not export.
    const COMMAND: *mut u32 = 0x500a_4408 as *mut u32;
    const DATA: *mut u32 = 0x500a_440c as *mut u32;
    const DMA2D_WRITE: u32 = 1 << 30 | 10 << 8;
    const START: u32 = 1 << 31;
    critical_section::with(|_| {
        for channel in [0, 1 << 7] {
            // SAFETY: valid registers that only this function uses. A command
            // ends after a few bus cycles.
            unsafe {
                DATA.write_volatile(data);
                COMMAND.write_volatile(DMA2D_WRITE | channel | command);
                COMMAND.write_volatile(START | DMA2D_WRITE | channel | command);
                while COMMAND.read_volatile() & START != 0 {}
            }
        }
    });
}
