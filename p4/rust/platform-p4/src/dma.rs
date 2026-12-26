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

/// Queue the 128-aligned interior of a copy and copy the head and tail with
/// the CPU. `false` means the batch is full: run it and call again.
///
/// # Safety
///
/// `dst` and `src` are valid for `n` bytes and do not overlap.
unsafe fn queue_copy(lease: &mut Lease, dst: *mut u8, src: *const u8, n: usize) -> bool {
    let head = (dst as usize).wrapping_neg() & (LINE - 1);
    let head = head.min(n);
    let mid = (n - head) & !(LINE - 1);
    if mid == 0 {
        // SAFETY: per the caller's contract.
        unsafe { core::ptr::copy_nonoverlapping(src, dst, n) };
        return true;
    }
    // SAFETY: `head + mid <= n`.
    let (mid_dst, mid_src) = unsafe { (dst.add(head), src.add(head)) };
    if !lease.push(mid_dst, Some(mid_src), mid) {
        return false;
    }
    let tail = n - head - mid;
    // SAFETY: the head and tail lie inside the ranges and outside the
    // interior the DMA owns (different cache lines).
    unsafe {
        core::ptr::copy_nonoverlapping(src, dst, head);
        core::ptr::copy_nonoverlapping(src.add(head + mid), dst.add(head + mid), tail);
    }
    true
}

/// A copy engine.
pub struct DmaCopier(());

impl DmaCopier {
    pub fn new() -> Result<Self, EspError> {
        Ok(Self(()))
    }

    /// As `new`; the engine always uses 128-byte bursts (the burst esp-hal
    /// is told to use for PSRAM and internal RAM), so the argument is not
    /// used.
    pub fn with_burst(_burst: usize) -> Result<Self, EspError> {
        Ok(Self(()))
    }

    /// Copy `n` bytes. Buffers must stay untouched during the copy. Large
    /// copies use the DMA; the rest, and any the DMA cannot do, the CPU.
    ///
    /// # Safety
    ///
    /// `dst` and `src` must be valid for `n` bytes and must not overlap. The
    /// future must run to completion.
    pub async unsafe fn copy(&mut self, dst: *mut u8, src: *const u8, n: usize) -> Result<(), EspError> {
        if n >= MIN_DMA_BYTES && dma_range(dst as usize, n) && dma_range(src as usize, n) {
            if let Some(mut lease) = Lease::acquire() {
                let mut done = 0;
                let mut ok = true;
                while done < n && ok {
                    // SAFETY: `done < n`; the sub-ranges are inside the caller's.
                    let (d, s) = unsafe { (dst.add(done), src.add(done)) };
                    let len = (n - done).min(MAX_DESC * CHUNK);
                    // SAFETY: per the caller's contract.
                    if unsafe { queue_copy(&mut lease, d, s, len) } {
                        ok = lease.run().await;
                        done += len;
                    } else {
                        ok = false;
                    }
                }
                if ok {
                    return Ok(());
                }
            }
        }
        // SAFETY: per the caller's contract (a failed DMA left `dst` in an
        // unspecified state, which this overwrites).
        unsafe { core::ptr::copy_nonoverlapping(src, dst, n) };
        Ok(())
    }

    /// Write each `row`-byte row of the `n` bytes at `src`, `times` times in
    /// a row, to `dst`: zoom a picture whose rows are zoomed already.
    ///
    /// # Safety
    ///
    /// `src` must be valid for `n` bytes, whole rows, and `dst` for `times`
    /// as many; they must not overlap, and stay untouched until the future
    /// completes, which it must.
    pub async unsafe fn repeat_rows(&mut self, dst: *mut u8, src: *const u8, n: usize, row: usize, times: usize) {
        if dma_range(dst as usize, n * times)
            && dma_range(src as usize, n)
            && let Some(mut lease) = Lease::acquire()
            // SAFETY: per the caller's contract.
            && unsafe { lease.push_repeated(dst, src, n, row, times) }
            && lease.run().await
        {
            return;
        }
        for i in 0..n / row * times {
            // SAFETY: per the caller's contract.
            unsafe { core::ptr::copy_nonoverlapping(src.add(i / times * row), dst.add(i * row), row) };
        }
    }
}

pub struct RectCopier(());

impl RectCopier {
    /// The renderer's single rectangular copy engine.
    ///
    /// # Safety
    /// Only one instance may exist.
    pub unsafe fn new() -> Result<Self, EspError> {
        Ok(Self(()))
    }

    /// Copy columns across all rows of equal-sized RGB565 pictures.
    ///
    /// # Safety
    /// The column ranges must fit within their rows. The distinct pictures
    /// must remain valid and untouched until the future completes.
    pub async unsafe fn copy_columns(
        &mut self, dst: *mut u16, src: *const u16, size: (u32, u32), dst_x: u32, src_x: u32, width: u32,
    ) -> Result<(), EspError> {
        let (stride, height) = size;
        let row_bytes = stride as usize * 2;
        let bytes = width as usize * 2 * height as usize;
        if bytes >= MIN_DMA_BYTES
            && dma_range(dst as usize, row_bytes * height as usize)
            && dma_range(src as usize, row_bytes * height as usize)
        {
            if let Some(mut lease) = Lease::acquire() {
                // SAFETY: per the caller's contract.
                if unsafe { rect_batches(&mut lease, dst, src, size, dst_x, src_x, width) }.await {
                    return Ok(());
                }
            }
        }
        for row in 0..height as usize {
            let offset = row * stride as usize;
            // SAFETY: per the caller's contract, both column ranges lie in
            // row `row` of their pictures, which do not overlap.
            unsafe {
                core::ptr::copy_nonoverlapping(
                    src.add(offset + src_x as usize),
                    dst.add(offset + dst_x as usize),
                    width as usize,
                );
            }
        }
        Ok(())
    }
}

/// The rows of a column copy, one span each (the whole picture as one span
/// when the columns are the full width), run in batches. False on failure.
///
/// # Safety
///
/// As [`RectCopier::copy_columns`].
async unsafe fn rect_batches(
    lease: &mut Lease, dst: *mut u16, src: *const u16, size: (u32, u32), dst_x: u32, src_x: u32, width: u32,
) -> bool {
    let (stride, height) = size;
    let (dst, src) = (dst.cast::<u8>(), src.cast::<u8>());
    let (span, spans, step) = if width == stride {
        (width as usize * 2 * height as usize, 1, 0)
    } else {
        (width as usize * 2, height as usize, stride as usize * 2)
    };
    let (dst_off, src_off) = (dst_x as usize * 2, src_x as usize * 2);
    for i in 0..spans {
        // SAFETY: row `i` of both pictures, per the caller's contract.
        let (d, s) = unsafe { (dst.add(i * step + dst_off), src.add(i * step + src_off)) };
        let mut done = 0;
        while done < span {
            let len = (span - done).min(MAX_DESC * CHUNK);
            // SAFETY: inside the span.
            let (d, s) = unsafe { (d.add(done), s.add(done)) };
            // SAFETY: per the caller's contract.
            while !unsafe { queue_copy(lease, d, s, len) } {
                if !lease.run().await {
                    return false;
                }
            }
            done += len;
        }
    }
    lease.run().await
}

/// Fill the `x0..x1`, `y0..y1` rectangle of an RGB565 picture (`stride`
/// pixels per row) with `color`, the aligned middle of each row by DMA and
/// the ragged ends by CPU. Runs to completion before returning. False if the
/// DMA could not be used (nothing, or only part, was drawn: draw it again).
///
/// # Safety
///
/// The rectangle lies inside the picture at `base`, which nothing else
/// accesses during the call.
pub unsafe fn fill_rows(base: *mut u16, stride: usize, x0: usize, x1: usize, y0: usize, y1: usize, color: u16) -> bool {
    let Some(mut lease) = Lease::acquire() else { return false };
    if FILL_COLOR.load(Ordering::Relaxed) != u32::from(color) {
        let pair = u32::from(color) | (u32::from(color) << 16);
        // SAFETY: the block is a private static; this runs only while the
        // lease (the sole user of the engine) is held.
        let block = unsafe { &mut *(&raw mut FILL_BLOCK) };
        for word in block.0.chunks_exact_mut(4) {
            word.copy_from_slice(&pair.to_le_bytes());
        }
        // SAFETY: the block is 128-byte aligned and sized, in internal RAM.
        unsafe { DmaAlignedMut::new_unchecked(&mut block.0[..]) }.writeback();
        FILL_COLOR.store(u32::from(color), Ordering::Relaxed);
    }
    // The span of aligned bytes not yet queued: (start, length).
    let mut pending: Option<(*mut u8, usize)> = None;
    for y in y0..y1 {
        // SAFETY: inside the rectangle, per the caller's contract.
        let row = unsafe { base.add(y * stride + x0) };
        let start = row as usize;
        let end = start + (x1 - x0) * 2;
        let a = start.next_multiple_of(LINE);
        let b = end & !(LINE - 1);
        let (cpu_a, cpu_b) = if a < b { (a, b) } else { (end, end) };
        for (from, to) in [(start, cpu_a.min(end)), (cpu_b, end)] {
            // SAFETY: inside the row; these lines are not part of any span
            // the DMA owns.
            unsafe { core::slice::from_raw_parts_mut(from as *mut u16, (to - from) / 2) }.fill(color);
        }
        if a >= b {
            continue;
        }
        let (ptr, len) = (a as *mut u8, b - a);
        pending = match pending {
            // SAFETY: stays inside the picture.
            Some((p, n)) if unsafe { p.add(n) } == ptr => Some((p, n + len)),
            Some((p, n)) => {
                if !push_fill(&mut lease, p, n) {
                    return false;
                }
                Some((ptr, len))
            }
            None => Some((ptr, len)),
        };
    }
    if let Some((p, n)) = pending {
        if !push_fill(&mut lease, p, n) {
            return false;
        }
    }
    lease.run_blocking()
}

/// Queue a fill span, running full batches as needed.
fn push_fill(lease: &mut Lease, ptr: *mut u8, n: usize) -> bool {
    let mut done = 0;
    while done < n {
        let len = (n - done).min(MAX_DESC * CHUNK);
        // SAFETY: inside the span.
        let at = unsafe { ptr.add(done) };
        while !lease.push(at, None, len) {
            if !lease.run_blocking() {
                return false;
            }
        }
        done += len;
    }
    true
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
    src: &[u16], src_size: (u32, u32), crop: (u32, u32), dst: &mut [u16], dst_size: (u32, u32), x: u32, y: u32, scale16: u32, turns_cw: u8, mirror: bool,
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
    if !(1..256 * 16).contains(&scale16) || src.len() < (sw * sh) as usize || dst.len() < (dw * dh) as usize {
        return None;
    }
    let (uw, uh) = (cw * scale16 / 16, sh * scale16 / 16);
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
            w.srm_scal_x_int().bits((scale16 >> 4) as u8);
            w.srm_scal_x_frag().bits((scale16 & 15) as u8);
            w.srm_scal_y_int().bits((scale16 >> 4) as u8);
            w.srm_scal_y_frag().bits((scale16 & 15) as u8);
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
    let ok = srm_start(src, src_size, crop, dst, dst_size, x, y, scale16, turns_cw, mirror).is_some_and(SrmJob::wait_blocking);
    count(if ok { SRM_OK } else { SRM_FAIL });
    ok
}

/// [`srm_scale`], yielding to other tasks while the PPA runs.
pub(crate) async fn srm_scale_async(
    src: &[u16], src_size: (u32, u32), crop: (u32, u32), dst: &mut [u16], dst_size: (u32, u32), x: u32, y: u32, scale16: u32, turns_cw: u8,
    mirror: bool,
) -> bool {
    let ok = match srm_start(src, src_size, crop, dst, dst_size, x, y, scale16, turns_cw, mirror) {
        Some(job) => job.wait().await,
        None => false,
    };
    count(if ok { SRM_OK } else { SRM_FAIL });
    ok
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
const QUEUED: usize = BLENDS;
const DONE: usize = BLENDS + 1;
const FAILED: usize = BLENDS + 2;
static BLEND_STATE: AtomicUsize = AtomicUsize::new(IDLE);
static BLEND_BUSY: AtomicBool = AtomicBool::new(false);
static BLEND_WAKER: AtomicWaker = AtomicWaker::new();

/// The queued blends' descriptors (background, foreground, output), alone in
/// their cache lines, and their number.
#[repr(C, align(128))]
struct BlendQueue([[[u32; 6]; 3]; BLENDS], usize);
static mut BLEND_QUEUE: BlendQueue = BlendQueue([[[0; 6]; 3]; BLENDS], 0);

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
fn blend_next(from: usize) {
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
        blend_start(descs);
    });
}

/// The running blend finished or failed.
#[esp_hal::ram]
extern "C" fn blend_done() {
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
fn blend_start(descs: &[[u32; 6]; 3]) {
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
        // Background opaque, foreground at half: replace both alphas.
        ppa.blend_fix_alpha().write(|w| {
            w.blend0_rx_fix_alpha().bits(0xff);
            w.blend0_rx_alpha_mod().bits(1);
            w.blend1_rx_fix_alpha().bits(0x80);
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
pub(crate) unsafe fn blend_queue(blends: &[Blend], dst: &mut [u16], dst_size: (u32, u32)) -> Option<BlendJob> {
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
    for (descs, b) in queue.0.iter_mut().zip(blends) {
        let (size, pic) = (b.h | (b.w << 14) | DMA2D_MODE | EOF | OWNER, |w: u32, h: u32| h | (w << 14) | (DSCR_RGB565 << 28));
        let below = [size, pic(dw, dh), b.y | (b.x << 14), dst_addr as u32, 0, 0];
        let above = [size, pic(b.fg_pic_w, b.y + b.h), b.y | (b.fg_x << 14), b.fg as u32, 0, 0];
        *descs = [below, above, below];
        // SAFETY: live pixels (caller); writing back only makes memory
        // current.
        unsafe {
            DmaAlignedRef::new_unchecked(core::slice::from_raw_parts(b.fg.cast::<u8>(), (b.fg_pic_w * (b.y + b.h) * 2) as usize)).writeback();
        }
    }
    // SAFETY: the queue is alone in its cache lines.
    unsafe { DmaAlignedMut::new_unchecked(core::slice::from_mut(queue)).writeback() };
    let first = blends.iter().map(|b| b.y).min().unwrap_or(0) as usize;
    let end = blends.iter().map(|b| b.y + b.h).max().unwrap_or(0) as usize;
    BLEND_STATE.store(QUEUED, Ordering::Release);
    Some(BlendJob { rows: (dst_addr + first * row_bytes, (end - first) * row_bytes) })
}

/// Pixels of [`ROWS`]: 8 rows of a 640-pixel picture.
const ROWS_PIXELS: usize = 5120;

#[repr(C, align(128))]
struct Rows([u16; ROWS_PIXELS]);

/// Rows of an integer scale, widened by the CPU and copied out by the DMA.
/// Only touched while holding the engine's [`Lease`]. In the RAM the boot
/// loader ran from (left after `session`'s region): internal, so the CPU
/// widens without reading PSRAM, and needs no zeroing.
#[unsafe(link_section = ".dram2_uninit")]
static mut ROWS: core::mem::MaybeUninit<Rows> = core::mem::MaybeUninit::uninit();

/// Enlarges rows twice into `out` as they are drawn, each pixel an exact
/// square, from RGB555 to RGB565. The CPU widens a few rows in internal RAM and the DMA writes them
/// out while the caller draws the next ones. Without the DMA (busy, as when
/// two of these run at once), the CPU writes them.
pub struct Doubler<'a> {
    // Before `out`: dropping it stops the DMA.
    lease: Option<Lease>,
    out: &'a mut [u16],
    /// Nothing of `out` is in the cache.
    is_clean: bool,
}

impl<'a> Doubler<'a> {
    /// `out` takes the enlarged rows in order.
    pub fn new(out: &'a mut [u16]) -> Self {
        let lease = if dma_range(out.as_ptr() as usize, out.len() * 2) { Lease::try_acquire() } else { None };
        // All at once, as each time takes long. Rows that are not whole cache lines do it themselves.
        let is_clean = (out.as_ptr() as usize | out.len() * 2).is_multiple_of(LINE);
        if lease.is_some() && is_clean {
            // SAFETY: the range is whole cache lines, and all of it is about to be overwritten, but for rows left
            // out, which `finish` said were not only in the cache.
            unsafe { DmaAlignedRef::new_unchecked(&*out) }.invalidate();
        }
        Self { lease, out, is_clean }
    }

    /// Convert and enlarge the next rows (see [`double_line`]), `width` pixels
    /// each and `stride` apart: at most [`ROWS_PIXELS`] once enlarged, or the
    /// CPU writes them.
    pub fn push(&mut self, src: &[Pixels], width: usize, stride: usize) {
        let size = if stride == 0 { 0 } else { src.len() * 8 / stride * width * 4 };
        self.write(size, |out| double(out, src, width, stride));
    }

    /// The same for rows that are as wide as those of `out` already: each is only written twice. All rows of `src` have
    /// `width` pixels.
    pub fn push_wide(&mut self, src: &[u16], width: usize) {
        self.write(src.len() * 2, |out| {
            for (row, rows) in src.chunks_exact(width.max(1)).zip(out.chunks_exact_mut(width.max(1) * 2)) {
                let (first, second) = rows.split_at_mut(width);
                let pairs = first.as_chunks_mut().0.iter_mut().zip(second.as_chunks_mut().0);
                for ((first, second), &pixels) in pairs.zip(row.as_chunks().0) {
                    let pixels = two_in_565(pixels);
                    (*first, *second) = (pixels, pixels);
                }
            }
        });
    }

    fn write(&mut self, size: usize, make: impl Fn(&mut [u16])) {
        self.wait();
        if size == 0 || self.out.len() < size {
            return;
        }
        let (out, rest) = core::mem::take(&mut self.out).split_at_mut(size);
        self.out = rest;
        if size <= ROWS_PIXELS && let Some(lease) = self.lease.as_mut() {
            // SAFETY: the lease is held and its last batch is done, so
            // nothing else uses `ROWS`; any bit pattern is a valid pixel.
            let rows = unsafe { core::slice::from_raw_parts_mut((&raw mut ROWS).cast::<u16>(), size) };
            make(rows);
            let (to, from) = (out.as_mut_ptr().cast::<u8>(), rows.as_ptr().cast::<u8>());
            let queued = if self.is_clean && (to as usize | size * 2).is_multiple_of(LINE) {
                lease.add(to, Some(from), size * 2)
            } else {
                // SAFETY: `out` stays borrowed by `self`'s lifetime, and is not
                // touched again; `rows` holds as many bytes, elsewhere.
                unsafe { queue_copy(lease, to, from, size * 2) }
            };
            if queued && lease.start() {
                return;
            }
            self.lease = None;
        }
        make(out);
    }

    /// Leaves out this many of the enlarged pixels, which stay as they are.
    pub fn skip(&mut self, size: usize) {
        self.out = core::mem::take(&mut self.out).get_mut(size..).unwrap_or(&mut []);
    }

    /// Ends it. Whether the DMA wrote all rows, so that none are only in the cache.
    pub fn finish(mut self) -> bool {
        self.wait();
        self.lease.is_some()
    }

    /// Until the DMA has written the rows pushed last.
    fn wait(&mut self) {
        let Some(lease) = self.lease.as_mut() else { return };
        let start = crate::now_us();
        while !lease.done() && crate::now_us().wrapping_sub(start) < TIMEOUT_US {
            core::hint::spin_loop();
        }
        let ok = lease.done();
        lease.finish();
        if !ok {
            count(DMA_FAIL);
            self.lease = None;
        }
    }
}

impl Drop for Doubler<'_> {
    fn drop(&mut self) {
        self.wait();
    }
}

/// Two pixels from RGB555 to RGB565.
fn two_in_565([left, right]: [u16; 2]) -> [u16; 2] {
    let two = u32::from(left) | u32::from(right) << 16;
    let out = (two & 0x001F_001F) << 11 | (two & 0x03E0_03E0) << 1 | two >> 4 & 0x0020_0020 | two >> 10 & 0x001F_001F;
    [out as u16, (out >> 16) as u16]
}

/// `src`'s rows of `width` pixels (a multiple of 8), converted and enlarged
/// into `out`, which is 16-byte aligned.
#[esp_hal::ram]
fn double(out: &mut [u16], src: &[Pixels], width: usize, stride: usize) {
    // SAFETY: eight pixels are a valid `Pixels`.
    let (_, out, _) = unsafe { out.align_to_mut::<Pixels>() };
    for (line, rows) in src.chunks_exact(stride / 8).zip(out.chunks_exact_mut(width / 2)) {
        double_line(rows, &line[..width / 8]);
    }
}

/// Scale the `width x height` RGB565 picture at `src` (`src_stride` pixels
/// per row) by a whole `factor` into the picture at `dst` (`dst_stride`
/// pixels per row) with its top-left at `x, y`: each pixel an exact square.
/// The CPU widens rows into internal RAM and the DMA writes each one out
/// `factor` times, so the PSRAM destination is written once and never read
/// (a CPU store into PSRAM first reads the cache line). False if the DMA
/// was busy or failed; then any part may have been drawn.
///
/// # Safety
///
/// Both pictures are valid, the scaled picture lies inside `dst`, nothing
/// else touches `dst`'s rectangle until the future completes, and `src`
/// stays unchanged until then.
#[allow(clippy::too_many_arguments)]
pub(crate) async unsafe fn integer_scale(
    dst: *mut u16, dst_stride: usize, x: usize, y: usize, src: &[u16], src_stride: usize, width: usize, height: usize,
    factor: usize,
) -> bool {
    let row = width * factor;
    if factor == 0 || row == 0 || row > ROWS_PIXELS || !dma_range(dst as usize, dst_stride * 2 * (y + height * factor)) {
        return false;
    }
    let Some(mut lease) = Lease::acquire() else { return false };
    // SAFETY: the lease is held, so no other call uses `ROWS`; any bit
    // pattern is a valid `Rows`.
    let rows = unsafe { (*(&raw mut ROWS)).assume_init_mut() };
    let per_batch = ROWS_PIXELS / row;
    let mut sy = 0;
    while sy < height {
        let batch = per_batch.min(height - sy);
        for (i, out) in rows.0.chunks_exact_mut(row).take(batch).enumerate() {
            let first = (sy + i) * src_stride;
            let Some(line) = src.get(first..first + width) else { return false };
            for (block, &pixel) in out.chunks_exact_mut(factor).zip(line) {
                block.fill(pixel);
            }
        }
        for i in 0..batch {
            let from = rows.0.as_ptr().wrapping_add(i * row).cast::<u8>();
            for copy in 0..factor {
                let dy = y + (sy + i) * factor + copy;
                // SAFETY: inside `dst` (caller); `ROWS` and `dst` are distinct.
                let to = unsafe { dst.add(dy * dst_stride + x) }.cast::<u8>();
                // SAFETY: as above; a full batch runs and frees the queue.
                while !unsafe { queue_copy(&mut lease, to, from, row * 2) } {
                    if !lease.run().await {
                        return false;
                    }
                }
            }
        }
        if !lease.run().await {
            return false;
        }
        sy += batch;
    }
    true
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
