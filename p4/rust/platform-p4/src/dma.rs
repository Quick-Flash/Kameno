/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Hardware copies, fills and scaling, with `platform-idf`'s `dma` interface.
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
use core::sync::atomic::{AtomicU32, Ordering};
use core::task::Poll;

use critical_section::Mutex;
use esp_hal::Blocking;
use esp_hal::dma::aligned::{DmaAlignedMut, DmaAlignedRef, InternalMemory};
use esp_hal::dma::{
    AxiExternalBurst, AxiGdma, AxiGdmaConfig, AxiInternalBurst, BurstSize, DmaDescriptor, DmaRxBuffer, DmaTxBuffer,
    Mem2Mem, Mem2MemRx, Mem2MemRxTransfer, Mem2MemTx, Mem2MemTxTransfer, Preparation,
};
use esp_hal::peripherals::{DMA2D_RX_CH0, DMA2D_TX_CH0, DMA_AXI_CH0, PPA};
use esp_hal::ppa::srm::{Config, Input, Offset, Output, PixelFormat, Rotation, Size, Srm};

use crate::board::EspError;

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
        let Some(mut engine) = critical_section::with(|cs| ENGINE.borrow_ref_mut(cs).take()) else {
            count(DMA_BUSY);
            return None;
        };
        engine.rx_chain.0.clear();
        engine.tx_chain.0.clear();
        Some(Self { engine: Some(engine), running: None, queued: 0 })
    }

    /// Queue `n` bytes (a multiple of 128 at a 128-aligned `dst`) from `src`,
    /// or from the fill block. False if the batch is full: run it first.
    fn push(&mut self, dst: *mut u8, src: Option<*const u8>, n: usize) -> bool {
        let Some(engine) = self.engine.as_mut() else { return false };
        if engine.rx_chain.0.len + n.div_ceil(CHUNK) > MAX_DESC {
            return false;
        }
        // SAFETY: `dst` is valid for `n` bytes (caller); the range is whole
        // cache lines, nothing reads it until the batch is done, and any
        // dirty lines in it are about to be overwritten in full.
        unsafe { DmaAlignedRef::new_unchecked(core::slice::from_raw_parts(dst, n)) }.invalidate();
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
}

pub struct RectCopier(());

impl RectCopier {
    /// The renderer's single rectangular copy engine.
    ///
    /// # Safety
    /// Only one instance may exist (as on `platform-idf`, where it owns a
    /// completion signal).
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

/// Scale `src` (`src_size` RGB565 pixels), turn it `turns_cw` quarter turns
/// clockwise, mirror it left to right if `mirror`, and write it into the
/// `dst_size` RGB565 picture at `x, y`, on the PPA. `scale16` is the factor in
/// 16ths. False if the PPA cannot do it (engine busy or missing, picture not
/// aligned, overhangs the destination, factor out of range): nothing was
/// drawn.
///
/// The PPA writes back and then invalidates the whole of `dst`, so it must be
/// a multiple of 128 bytes long at a 128-byte aligned address.
pub(crate) fn srm_scale(
    src: &[u16], src_size: (u32, u32), dst: &mut [u16], dst_size: (u32, u32), x: u32, y: u32, scale16: u32, turns_cw: u8,
    mirror: bool,
) -> bool {
    let Some(mut srm) = critical_section::with(|cs| SRM.borrow_ref_mut(cs).take()) else { return false };
    let size = |(width, height): (u32, u32)| Size { width: width as usize, height: height as usize };
    let rotation = match turns_cw % 4 {
        0 => Rotation::Degrees0,
        1 => Rotation::Degrees270,
        2 => Rotation::Degrees180,
        _ => Rotation::Degrees90,
    };
    let scale = scale16 as f32 / 16.0;
    let config = Config::default().with_rotation(rotation).with_scale_x(scale).with_scale_y(scale).with_mirror_x(mirror);
    let ok = (|| {
        let out = config.output_size(size(src_size)).ok()?;
        // SAFETY: any `u16` slice is a valid, suitably aligned `u8` slice.
        let (src, dst) = unsafe {
            (
                core::slice::from_raw_parts(src.as_ptr().cast::<u8>(), src.len() * 2),
                core::slice::from_raw_parts_mut(dst.as_mut_ptr().cast::<u8>(), dst.len() * 2),
            )
        };
        let offset = Offset { x: x as usize, y: y as usize };
        // The PPA writes 2x2 blocks: an odd size or offset could spill a
        // pixel past the region.
        if (x | y) as usize % 2 != 0 || out.width % 2 != 0 || out.height % 2 != 0 {
            return None;
        }
        if x as usize + out.width > dst_size.0 as usize || y as usize + out.height > dst_size.1 as usize {
            return None;
        }
        srm.run(
            Input { data: src, size: size(src_size), format: PixelFormat::Rgb565 },
            Output { data: dst, size: size(dst_size), format: PixelFormat::Rgb565, offset },
            config,
        )
        .ok()
    })()
    .is_some();
    critical_section::with(|cs| *SRM.borrow_ref_mut(cs) = Some(srm));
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
}
