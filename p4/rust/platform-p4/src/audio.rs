/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Speaker output with `platform-idf`'s `audio` interface: interleaved
//! 16-bit stereo PCM to the ES8311 codec (`es8311`) and NS4150B amplifier.
//!
//! I2S0 is the master (BCLK 12, WS 10, DOUT 9, MCLK 13 = 256 x fs), Philips
//! format, 16-bit stereo, fed by an AHB GDMA channel from a ring of
//! [`Audio::RING_FRAMES`] frames in internal RAM (esp-hal's stream buffer:
//! 8 descriptors of 240 frames).
//!
//! The stream buffer is not a hardware loop: the descriptor chain ends where
//! the CPU has not yet queued data, so a ring that runs dry stops the DMA.
//! `write` notices that (every descriptor back with the CPU), counts an
//! underrun and restarts the stream from the new data. A stopped stream
//! (start-up, after an underrun, after `set_amp(false)`) collects data
//! first and starts once half the ring is queued, so a sound shorter than
//! half the ring (about 29 ms at 32 kHz) stays queued until more follows.
//!
//! A ring that runs dry also stops the I2S clocks (esp-hal sets
//! `TX_STOP_EN`), which makes the codec pop loudly. So [`keep_fed`] tops a
//! nearly empty ring up with a short fade to silence, and the next samples
//! fade back in: a late producer only makes the sound dip.

use core::sync::atomic::{AtomicU32, Ordering};

use core::cell::RefCell;

use critical_section::Mutex;
use esp_hal::Blocking;
use esp_hal::dma::DmaTxStreamBuf;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::i2s::master::{I2s, I2sTx, I2sTxDmaTransfer, TdmConfig, UnitConfig};
use esp_hal::peripherals::{DMA_CH2, GPIO9, GPIO10, GPIO12, GPIO13, GPIO53, I2S0};
use esp_hal::time::Rate;

use crate::board::EspError;

#[path = "es8311.rs"]
mod es8311;

const ESP_ERR_INVALID_ARG: i32 = 0x102;
const ESP_ERR_INVALID_STATE: i32 = 0x103;

/// Bytes per stereo frame.
const FRAME_BYTES: usize = 4;
const DESCRIPTORS: usize = 8;
const CHUNK_FRAMES: usize = 240;
const RING_BYTES: usize = DESCRIPTORS * CHUNK_FRAMES * FRAME_BYTES;
/// A stopped stream starts once this much is queued.
const START_BYTES: usize = RING_BYTES / 2;

static UNDERRUNS: AtomicU32 = AtomicU32::new(0);

/// Times the producer fell behind while playing: the ring was topped up
/// with silence (see [`keep_fed`]) or ran dry and the stream restarted.
pub fn underruns() -> u32 {
    UNDERRUNS.load(Ordering::Relaxed)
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

type Transfer = I2sTxDmaTransfer<'static, Blocking, DmaTxStreamBuf>;

enum State {
    /// Not streaming; `Stream::prefilled` bytes are queued in the buffer.
    Stopped(I2sTx<'static, Blocking>, DmaTxStreamBuf),
    Running(Transfer),
    /// Only while a transition is in progress (or one failed for good).
    Lost,
}

/// Frames of a fade to or from silence (2 ms at 32 kHz).
const FADE_FRAMES: usize = 64;
/// [`keep_fed`] tops the ring up when less than this is queued (µs)...
const LOW_US: u64 = 12_000;
/// ...to this.
const TOP_UP_US: u64 = 20_000;

/// The stream, shared by [`Audio`] and [`keep_fed`].
struct Stream {
    state: State,
    rate: u32,
    /// Bytes queued while stopped.
    prefilled: usize,
    /// When the stream last started (µs).
    started: u64,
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
    /// Frames the DMA ring holds when full (8 descriptors of 240 frames).
    pub const RING_FRAMES: u32 = (DESCRIPTORS * CHUNK_FRAMES) as u32;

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
        let buf = esp_hal::dma_tx_stream_buffer!(RING_BYTES, CHUNK_FRAMES * FRAME_BYTES);
        let amp = Output::new(parts.amp, Level::Low, OutputConfig::default());
        let stream = Stream { state: State::Stopped(tx, buf), rate: sample_rate, prefilled: 0, started: 0, last: [0; 2], faded: false };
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

/// Keep a playing stream from running dry while its producer is late (an
/// emulator frame running long): top the ring up with a short fade to
/// silence. Run dry, the I2S stops its clocks and the codec pops loudly;
/// faded, the sound only dips. Runs on whichever core is free.
#[embassy_executor::task]
pub async fn keep_fed() {
    loop {
        with_stream(Stream::top_up);
        embassy_time::Timer::after_millis(4).await;
    }
}

impl Stream {
    /// Stop streaming, discarding what is queued.
    fn stop(&mut self) {
        self.state = match core::mem::replace(&mut self.state, State::Lost) {
            State::Running(transfer) => {
                let (tx, buf) = transfer.stop();
                self.prefilled = 0;
                State::Stopped(tx, buf)
            }
            other => other,
        };
    }

    /// Queue silence (after a fade from the last frame) if a running ring
    /// is nearly empty.
    fn top_up(&mut self) {
        let State::Running(transfer) = &mut self.state else {
            return;
        };
        let bytes_per_us = u64::from(self.rate) * FRAME_BYTES as u64;
        let queued = RING_BYTES.saturating_sub(transfer.available_bytes()) as u64;
        if queued * 1_000_000 >= LOW_US * bytes_per_us {
            return;
        }
        let mut frames = (TOP_UP_US * bytes_per_us / 1_000_000 - queued) as usize / FRAME_BYTES;
        if !self.faded {
            // The producer fell behind: as good as an underrun, if quieter.
            UNDERRUNS.fetch_add(1, Ordering::Relaxed);
        }
        let mut fade = if self.faded { FADE_FRAMES } else { 0 };
        let last = self.last;
        // The free space may wrap around the buffer's end: two pieces.
        for _ in 0..2 {
            let pushed = transfer.push_with(|dst| {
                let count = (dst.len() / FRAME_BYTES).min(frames);
                for frame in dst.chunks_exact_mut(FRAME_BYTES).take(count) {
                    let gain = FADE_FRAMES.saturating_sub(fade) as i32;
                    fade += 1;
                    for (out, sample) in frame.chunks_exact_mut(2).zip(last) {
                        let value = (i32::from(sample) * gain / FADE_FRAMES as i32) as i16;
                        out.copy_from_slice(&value.to_le_bytes());
                    }
                }
                count * FRAME_BYTES
            }) / FRAME_BYTES;
            frames -= pushed.min(frames);
            if frames == 0 || pushed == 0 {
                break;
            }
        }
        self.last = [0; 2];
        self.faded = true;
    }

    /// Queue as many of `frames` as fit now. Returns the samples queued.
    fn push(&mut self, frames: &[i16]) -> Result<usize, EspError> {
        // After silence, fade the first frames in.
        let mut ramp = [0i16; FADE_FRAMES * 2];
        let ramped = if self.faded {
            let count = (frames.len() / 2).min(FADE_FRAMES);
            for (i, (out, &sample)) in ramp.iter_mut().zip(frames).take(count * 2).enumerate() {
                *out = (i32::from(sample) * (i / 2) as i32 / FADE_FRAMES as i32) as i16;
            }
            ramp.get(..count * 2).unwrap_or(&[])
        } else {
            frames
        };
        let queued = self.push_now(ramped)?;
        if self.faded && queued != ramped.len() {
            // Part of the ramp only: the rest fades in next time.
            return Ok(queued);
        }
        self.faded = false;
        if let Some(&[left, right]) = frames.get(queued.saturating_sub(2)..queued) {
            self.last = [left, right];
        }
        Ok(queued)
    }

    fn push_now(&mut self, frames: &[i16]) -> Result<usize, EspError> {
        match core::mem::replace(&mut self.state, State::Lost) {
            State::Running(mut transfer) => {
                let avail = transfer.available_bytes();
                // The I2S going idle with audio still queued means the DMA
                // halted: a descriptor linked behind one the DMA had already
                // fetched is never followed. (The flag stays set for a
                // moment after the start.)
                let halted = transfer.is_done() && crate::now_us().wrapping_sub(self.started) > 2_000;
                if avail < RING_BYTES && !halted {
                    let mut done = 0;
                    // The free space may wrap around the buffer's end: two pieces.
                    for _ in 0..2 {
                        let rest = frames.get(done..).unwrap_or(&[]);
                        let bytes = transfer.push_with(|dst| copy_samples(dst, rest));
                        if bytes == 0 {
                            break;
                        }
                        done += bytes / 2;
                    }
                    self.state = State::Running(transfer);
                    return Ok(done);
                }
                // Every descriptor is back with the CPU (the ring ran dry
                // and the DMA stopped), or the DMA halted with some queued.
                UNDERRUNS.fetch_add(1, Ordering::Relaxed);
                let (tx, buf) = transfer.stop();
                self.prefilled = 0;
                self.faded = true;
                self.fill(tx, buf, frames)
            }
            State::Stopped(tx, buf) => self.fill(tx, buf, frames),
            State::Lost => Err(EspError(ESP_ERR_INVALID_STATE)),
        }
    }

    /// Queue `frames` into a stopped stream and start it once enough is queued.
    fn fill(&mut self, tx: I2sTx<'static, Blocking>, mut buf: DmaTxStreamBuf, frames: &[i16]) -> Result<usize, EspError> {
        let bytes = buf.push_with(|dst| copy_samples(dst, frames));
        self.prefilled += bytes;
        if self.prefilled < START_BYTES {
            self.state = State::Stopped(tx, buf);
            return Ok(bytes / 2);
        }
        self.prefilled = 0;
        match tx.write(buf) {
            Ok(transfer) => {
                self.started = crate::now_us();
                self.state = State::Running(transfer);
                Ok(bytes / 2)
            }
            Err((_, tx, buf)) => {
                self.state = State::Stopped(tx, buf);
                Err(EspError(ESP_ERR_INVALID_STATE))
            }
        }
    }
}

/// Copy whole frames of `src` as little-endian bytes into `dst`. Returns the
/// bytes written.
fn copy_samples(dst: &mut [u8], src: &[i16]) -> usize {
    let frames = (dst.len() / FRAME_BYTES).min(src.len() / 2);
    let bytes = frames * FRAME_BYTES;
    for (out, sample) in dst.chunks_exact_mut(2).zip(src).take(frames * 2) {
        out.copy_from_slice(&sample.to_le_bytes());
    }
    bytes
}
