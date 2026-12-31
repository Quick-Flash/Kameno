/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Speaker output: interleaved
//! 16-bit stereo PCM to the ES8311 codec (`es8311`) and NS4150B amplifier.
//!
//! I2S0 is the master (BCLK 12, WS 10, DOUT 9, MCLK 13 = 256 x fs), Philips
//! format, 16-bit stereo, fed by an AHB GDMA channel from a ring of 13
//! descriptors of 240 frames in internal RAM linked in a loop, so the DMA
//! never stops while the stream runs.
//!
//! The DMA's current descriptor tells how far it has read; `write` fills the
//! ring ahead of it. A producer that falls behind (an emulator frame running
//! long) would let the DMA replay old audio, so every 4 ms [`keep_fed`] tops
//! a nearly empty ring up with a short fade to silence, and the next samples
//! fade back in: a late producer only makes the sound dip. (esp-hal's stream buffer, used before, ends its chain where
//! the data ends: the DMA stopped whenever it caught up, sometimes with data
//! still queued, and every restart stopped the I2S clocks, which pops.)

use core::cell::RefCell;
use core::sync::atomic::{AtomicU32, Ordering};

use critical_section::Mutex;
use esp_hal::Blocking;
use esp_hal::dma::aligned::{DmaAlignedRef, InternalMemory};
use esp_hal::dma::{DmaDescriptor, DmaTxBuffer, Preparation};
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::i2s::master::{I2s, I2sTx, I2sTxDmaTransfer, TdmConfig, UnitConfig};
use esp_hal::peripherals::{DMA, DMA_CH2, GPIO9, GPIO10, GPIO12, GPIO13, GPIO53, I2S0};
use esp_hal::time::Rate;

use crate::board::EspError;

#[path = "es8311.rs"]
mod es8311;

/// Power the codec down before a deep sleep.
pub fn suspend_codec() {
    es8311::suspend();
}

const ESP_ERR_INVALID_ARG: i32 = 0x102;
const ESP_ERR_INVALID_STATE: i32 = 0x103;

/// Bytes per stereo frame.
const FRAME_BYTES: usize = 4;
/// Two more than the chunks writable at once: the one playing and the one
/// the DMA has fetched next.
const DESCRIPTORS: usize = 13;
/// Chunks the writer keeps off: playing and fetched.
const BUSY: u64 = 2 * CHUNK_BYTES as u64;
const CHUNK_FRAMES: usize = 240;
const CHUNK_BYTES: usize = CHUNK_FRAMES * FRAME_BYTES;
const RING_BYTES: usize = DESCRIPTORS * CHUNK_BYTES;
/// The AHB GDMA channel `DMA_CH2` is.
const DMA_CHANNEL: usize = 2;

/// Frames of a fade to or from silence (2 ms at 32 kHz).
const FADE_FRAMES: usize = 64;
/// The timer tops the ring up when less than this is queued past the chunk
/// the DMA is reading (µs)...
const LOW_US: u64 = 12_000;
/// ...to this.
const TOP_UP_US: u64 = 20_000;

static UNDERRUNS: AtomicU32 = AtomicU32::new(0);
static DRY_OUTS: AtomicU32 = AtomicU32::new(0);

/// Times the producer fell behind while playing: the ring was topped up
/// with a fade to silence (see [`keep_fed`]) or the DMA caught up.
pub fn underruns() -> u32 {
    UNDERRUNS.load(Ordering::Relaxed)
}

/// Times the DMA caught up with the written audio (it replays old audio
/// for a moment).
pub fn dry_outs() -> u32 {
    DRY_OUTS.load(Ordering::Relaxed)
}

/// The peripherals the speaker uses, handed to [`install`] once.
struct Parts {
    i2s: I2S0<'static>,
    dma: DMA_CH2<'static>,
    mclk: GPIO13<'static>,
    bclk: GPIO12<'static>,
    ws: GPIO10<'static>,
    dout: GPIO9<'static>,
    amp: GPIO53<'static>,
}

static PARTS: Mutex<RefCell<Option<Parts>>> = Mutex::new(RefCell::new(None));

/// Store the speaker's peripherals for [`Audio::init`].
pub fn install(
    i2s: I2S0<'static>, dma: DMA_CH2<'static>, mclk: GPIO13<'static>, bclk: GPIO12<'static>,
    ws: GPIO10<'static>, dout: GPIO9<'static>, amp: GPIO53<'static>,
) {
    let parts = Parts { i2s, dma, mclk, bclk, ws, dout, amp };
    critical_section::with(|cs| *PARTS.borrow(cs).borrow_mut() = Some(parts));
}

static mut DESCS: InternalMemory<[DmaDescriptor; DESCRIPTORS]> =
    InternalMemory::new([DmaDescriptor::EMPTY; DESCRIPTORS]);

#[repr(C, align(128))]
struct RingBytes([u8; RING_BYTES]);
static mut RING: RingBytes = RingBytes([0; RING_BYTES]);

/// The looped descriptor chain over `RING`. Only one exists (held by the
/// stream), so it alone reaches `DESCS` and `RING`.
struct Ring;

// SAFETY: the descriptors and buffer are statics in internal RAM that only
// the one `Ring` reaches; the CPU writes the buffer only where the DMA is
// not reading (`Stream::free`) and writes each piece back from the cache.
unsafe impl DmaTxBuffer for Ring {
    type View = Self;
    type Final = Self;

    fn prepare(&mut self) -> Preparation {
        // SAFETY: the DMA is stopped while a transfer is prepared, and only
        // this `Ring` reaches `DESCS`.
        let descs = unsafe { &mut *(&raw mut DESCS) };
        let mut descs = descs.get_mut();
        let start = descs.as_mut_ptr();
        let ring = (&raw mut RING).cast::<u8>();
        for (i, d) in descs.iter_mut().enumerate() {
            // SAFETY: `i < DESCRIPTORS`: inside `RING` and `DESCS`.
            d.buffer = unsafe { ring.add(i * CHUNK_BYTES) };
            d.set_size(CHUNK_BYTES);
            d.set_length(CHUNK_BYTES);
            d.reset_for_tx(false);
            // SAFETY: as above; the last links back to the first.
            d.next = unsafe { start.add((i + 1) % DESCRIPTORS) };
        }
        descs.writeback();
        writeback(0, RING_BYTES);
        Preparation {
            start,
            accesses_psram: false,
            burst_align: None,
            // A loop: the owner bits are never handed back.
            check_owner: Some(false),
            auto_write_back: false,
        }
    }

    fn into_view(self) -> Self {
        self
    }

    fn from_view(view: Self) -> Self {
        view
    }
}

/// Write the ring's bytes `offset..offset + len` back from the cache.
fn writeback(offset: usize, len: usize) {
    // SAFETY: the range is inside `RING`; the CPU is its only writer, so
    // writing back whole cache lines only makes memory current.
    unsafe {
        let ptr = (&raw const RING).cast::<u8>().add(offset);
        DmaAlignedRef::new_unchecked(core::slice::from_raw_parts(ptr, len)).writeback();
    }
}

/// The chunk playing, if the DMA is in the ring. The DMA's current
/// descriptor (`OUT_DSCR_BF0`) is already the next one: it fetches ahead
/// while the I2S plays the one before.
fn playing_chunk() -> Option<usize> {
    let addr = DMA::regs().ch(DMA_CHANNEL).out_dscr_bf0().read().bits() as usize;
    let start = (&raw const DESCS) as usize;
    let offset = addr.checked_sub(start)?;
    let size = core::mem::size_of::<DmaDescriptor>();
    (offset % size == 0 && offset / size < DESCRIPTORS).then_some((offset / size + DESCRIPTORS - 1) % DESCRIPTORS)
}

type Transfer = I2sTxDmaTransfer<'static, Blocking, Ring>;

enum State {
    Stopped(I2sTx<'static, Blocking>, Ring),
    Running(Transfer),
    /// Only while a transition is in progress (or one failed for good).
    Lost,
}

/// The stream, shared by [`Audio`] and [`keep_fed`].
struct Stream {
    state: State,
    rate: u32,
    /// Bytes written since the start, and bytes before the chunk the DMA is
    /// reading (`chunk`).
    written: u64,
    played: u64,
    chunk: usize,
    /// Silence written since the last samples (the whole ring is silent
    /// past `RING_BYTES`).
    silent: usize,
    /// The last frame queued, where a fade to silence starts.
    last: [i16; 2],
    /// Silence was queued: the next samples fade in from it.
    faded: bool,
}

// SAFETY: the stream is only reached under `STREAM`'s critical section; the
// DMA buffer and I2S driver hold no core-local state.
unsafe impl Send for Stream {}

static STREAM: Mutex<RefCell<Option<Stream>>> = Mutex::new(RefCell::new(None));

fn with_stream<T>(f: impl FnOnce(&mut Stream) -> T) -> Option<T> {
    critical_section::with(|cs| STREAM.borrow(cs).borrow_mut().as_mut().map(f))
}

pub struct Audio {
    amp: Output<'static>,
}

impl Audio {
    /// Frames queued when the ring is full (11 descriptors of 240 frames
    /// besides the one playing and the one fetched next): 80 ms at the GBA's 32 kHz, enough
    /// for a scene change's slowest frames.
    pub const RING_FRAMES: u32 = ((DESCRIPTORS - 2) * CHUNK_FRAMES) as u32;

    pub fn init(sample_rate: u32) -> Result<Self, EspError> {
        let parts = critical_section::with(|cs| PARTS.borrow(cs).borrow_mut().take())
            .ok_or(EspError(ESP_ERR_INVALID_STATE))?;
        let config = TdmConfig::new_tdm_philips().with_sample_rate(Rate::from_hz(sample_rate));
        let i2s = I2s::new(parts.i2s, parts.dma, config)
            .map_err(|_| EspError(ESP_ERR_INVALID_ARG))?
            .with_mclk(parts.mclk);
        let tx = i2s.i2s_tx.with_bclk(parts.bclk).with_ws(parts.ws).with_dout(parts.dout).build();
        // MCLK runs from here on; the codec needs it to accept its clock setup.
        es8311::init(sample_rate)?;
        let amp = Output::new(parts.amp, Level::Low, OutputConfig::default());
        let stream = Stream {
            state: State::Stopped(tx, Ring),
            rate: sample_rate,
            written: 0,
            played: 0,
            chunk: 0,
            silent: 0,
            last: [0; 2],
            faded: true,
        };
        critical_section::with(|cs| *STREAM.borrow(cs).borrow_mut() = Some(stream));
        Ok(Self { amp })
    }

    /// Change the sample rate (drops queued audio).
    pub fn set_rate(&mut self, sample_rate: u32) -> Result<(), EspError> {
        let applied = with_stream(|stream| {
            stream.stop();
            if let State::Stopped(tx, _) = &mut stream.state {
                tx.apply_config(&UnitConfig::new_tdm_philips().with_sample_rate(Rate::from_hz(sample_rate)))
                    .map_err(|_| EspError(ESP_ERR_INVALID_ARG))?;
                stream.rate = sample_rate;
            }
            Ok(())
        })
        .unwrap_or(Err(EspError(ESP_ERR_INVALID_STATE)));
        applied?;
        es8311::set_rate(sample_rate)
    }

    /// Amplifier on or off. Off also stops the stream and drops queued audio.
    pub fn set_amp(&mut self, on: bool) {
        if !on {
            with_stream(Stream::stop);
        }
        self.amp.set_level(Level::from(on));
    }

    /// Queued frames beyond the two DMA-owned chunks.
    pub fn queued_frames(&self) -> u32 {
        with_stream(|stream| {
            if !matches!(stream.state, State::Running(_)) {
                return 0;
            }
            stream.advance();
            ((stream.written - stream.played - BUSY) / FRAME_BYTES as u64) as u32
        }).unwrap_or(0)
    }

    /// Queue all of `frames` (interleaved L/R), awaiting DMA space. Returns
    /// whether it had to wait, which means the ring is now full.
    pub async fn write(&mut self, frames: &[i16]) -> Result<bool, EspError> {
        let mut frames = frames.get(..frames.len() & !1).unwrap_or(&[]);
        let mut waited = false;
        while !frames.is_empty() {
            let samples = with_stream(|stream| stream.push(frames)).unwrap_or(Err(EspError(ESP_ERR_INVALID_STATE)))?;
            frames = frames.get(samples..).unwrap_or(&[]);
            if !frames.is_empty() {
                waited = true;
                embassy_time::Timer::after_micros(500).await;
            }
        }
        Ok(waited)
    }
}

/// Keep a playing stream ahead of the DMA while its producer is late (an
/// emulator frame running long): every 4 ms, top a nearly empty ring up with
/// a short fade to silence. Runs on whichever core is free. (A SYSTIMER
/// alarm interrupt instead hung the board within minutes; cause unknown.)
#[embassy_executor::task]
pub async fn keep_fed() {
    loop {
        top_up();
        embassy_time::Timer::after_millis(4).await;
    }
}

/// What [`keep_fed`] does every 4 ms, for a busy loop that may keep it
/// from running.
pub fn top_up() {
    with_stream(Stream::top_up);
}

impl Stream {
    /// Stop streaming, discarding what is queued.
    fn stop(&mut self) {
        self.state = match core::mem::replace(&mut self.state, State::Lost) {
            State::Running(transfer) => {
                let (tx, ring) = transfer.stop();
                State::Stopped(tx, ring)
            }
            other => other,
        };
    }

    /// Start a stopped stream on a silent ring; the first two chunks stay
    /// silent, written audio follows them.
    fn start(&mut self) -> Result<(), EspError> {
        if !matches!(self.state, State::Stopped(..)) {
            return Ok(());
        }
        let State::Stopped(tx, ring) = core::mem::replace(&mut self.state, State::Lost) else {
            return Ok(());
        };
        // SAFETY: the DMA is stopped; only the stream reaches `RING`.
        unsafe { core::ptr::write_bytes((&raw mut RING).cast::<u8>(), 0, RING_BYTES) };
        self.played = 0;
        self.chunk = 0;
        self.written = BUSY;
        self.silent = RING_BYTES;
        self.last = [0; 2];
        self.faded = true;
        match tx.write(ring) {
            Ok(transfer) => {
                self.state = State::Running(transfer);
                Ok(())
            }
            Err((_, tx, ring)) => {
                self.state = State::Stopped(tx, ring);
                Err(EspError(ESP_ERR_INVALID_STATE))
            }
        }
    }

    /// Follow the DMA. If it caught up with the written audio, skip ahead
    /// and silence the ring (it would replay old audio).
    fn advance(&mut self) {
        if let Some(chunk) = playing_chunk() {
            let moved = (chunk + DESCRIPTORS - self.chunk) % DESCRIPTORS;
            self.played += (moved * CHUNK_BYTES) as u64;
            self.chunk = chunk;
        }
        let next = self.played + BUSY;
        if self.written < next {
            UNDERRUNS.fetch_add(1, Ordering::Relaxed);
            DRY_OUTS.fetch_add(1, Ordering::Relaxed);
            self.written = next;
            self.last = [0; 2];
            self.faded = true;
            self.silent = 0;
            let free = self.free();
            self.put(free, |_| [0; 2]);
        }
    }

    /// Frames that can be written: up to the chunk playing.
    fn free(&self) -> usize {
        (self.played + RING_BYTES as u64).saturating_sub(self.written) as usize / FRAME_BYTES
    }

    /// Write `count` frames (`frame(i)` each) at the write position.
    fn put(&mut self, count: usize, mut frame: impl FnMut(usize) -> [i16; 2]) {
        let mut i = 0;
        while i < count {
            let offset = (self.written % RING_BYTES as u64) as usize;
            let n = ((RING_BYTES - offset) / FRAME_BYTES).min(count - i);
            // SAFETY: `offset + n * FRAME_BYTES <= RING_BYTES`, a range the
            // DMA is not reading (`free`); only the stream writes `RING`.
            let dst = unsafe { core::slice::from_raw_parts_mut((&raw mut RING).cast::<u8>().add(offset), n * FRAME_BYTES) };
            for (j, out) in dst.chunks_exact_mut(FRAME_BYTES).enumerate() {
                let [left, right] = frame(i + j);
                out[..2].copy_from_slice(&left.to_le_bytes());
                out[2..].copy_from_slice(&right.to_le_bytes());
            }
            writeback(offset, n * FRAME_BYTES);
            self.written += (n * FRAME_BYTES) as u64;
            i += n;
        }
    }

    /// Queue silence (after a fade from the last frame) if a running ring
    /// is nearly empty.
    fn top_up(&mut self) {
        if !matches!(self.state, State::Running(_)) {
            return;
        }
        self.advance();
        let bytes_per_us = u64::from(self.rate) * FRAME_BYTES as u64;
        let ahead = self.written - self.played - BUSY;
        if ahead * 1_000_000 >= LOW_US * bytes_per_us {
            return;
        }
        let want = (TOP_UP_US * bytes_per_us / 1_000_000 - ahead) as usize / FRAME_BYTES;
        let count = want.min(self.free());
        if !self.faded {
            // The producer fell behind: as good as an underrun, if quieter.
            UNDERRUNS.fetch_add(1, Ordering::Relaxed);
        }
        if self.silent >= RING_BYTES {
            // The whole ring is silence already.
            self.written += (count * FRAME_BYTES) as u64;
        } else {
            let last = self.last;
            let fade = if self.faded { FADE_FRAMES } else { 0 };
            self.put(count, |i| {
                let gain = FADE_FRAMES.saturating_sub(fade + i) as i32;
                last.map(|sample| (i32::from(sample) * gain / FADE_FRAMES as i32) as i16)
            });
            self.silent += count * FRAME_BYTES;
        }
        self.last = [0; 2];
        self.faded = true;
    }

    /// Queue as many of `frames` as fit now. Returns the samples queued.
    fn push(&mut self, frames: &[i16]) -> Result<usize, EspError> {
        self.start()?;
        self.advance();
        let count = (frames.len() / 2).min(self.free());
        if count == 0 {
            return Ok(0);
        }
        // After silence, fade the first frames in.
        let ramp = if self.faded { FADE_FRAMES.min(count) } else { 0 };
        self.put(ramp, |i| {
            let left = frames.get(2 * i).copied().unwrap_or(0);
            let right = frames.get(2 * i + 1).copied().unwrap_or(0);
            [left, right].map(|sample| (i32::from(sample) * i as i32 / FADE_FRAMES as i32) as i16)
        });
        let mut i = ramp;
        while i < count {
            let offset = (self.written % RING_BYTES as u64) as usize;
            let n = ((RING_BYTES - offset) / FRAME_BYTES).min(count - i);
            let bytes = n * FRAME_BYTES;
            // SAFETY: free() bounds the writable ring region. Stereo i16 PCM
            // has the DMA byte order on ESP32-P4. Source and ring are disjoint.
            unsafe {
                core::ptr::copy_nonoverlapping(
                    frames.as_ptr().add(2 * i).cast::<u8>(),
                    (&raw mut RING).cast::<u8>().add(offset),
                    bytes,
                );
            }
            writeback(offset, bytes);
            self.written += bytes as u64;
            i += n;
        }
        self.faded = false;
        self.silent = 0;
        if let Some(&[left, right]) = frames.get(2 * count - 2..2 * count) {
            self.last = [left, right];
        }
        Ok(count * 2)
    }
}
