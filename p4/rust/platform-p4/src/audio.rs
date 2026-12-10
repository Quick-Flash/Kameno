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

/// Times the DMA ring ran dry while playing (the stream had to restart).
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
    /// Not streaming; `Audio::prefilled` bytes are queued in the buffer.
    Stopped(I2sTx<'static, Blocking>, DmaTxStreamBuf),
    Running(Transfer),
    /// Only while a transition is in progress (or one failed for good).
    Lost,
}

pub struct Audio {
    state: State,
    amp: Output<'static>,
    rate: u32,
    /// Bytes queued while stopped.
    prefilled: usize,
    /// When the stream last started (µs).
    started: u64,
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
        Ok(Self { state: State::Stopped(tx, buf), amp, rate: sample_rate, prefilled: 0, started: 0 })
    }

    /// Change the sample rate (drops queued audio).
    pub fn set_rate(&mut self, sample_rate: u32) -> Result<(), EspError> {
        self.stop();
        if let State::Stopped(tx, _) = &mut self.state {
            tx.apply_config(&UnitConfig::new_tdm_philips().with_sample_rate(Rate::from_hz(sample_rate)))
                .map_err(|_| EspError(ESP_ERR_INVALID_ARG))?;
            self.rate = sample_rate;
            es8311::set_rate(sample_rate)?;
        }
        Ok(())
    }

    /// Amplifier on or off. Off also stops the stream and drops queued audio.
    pub fn set_amp(&mut self, on: bool) {
        if !on {
            self.stop();
        }
        self.amp.set_level(Level::from(on));
    }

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

    /// Queue all of `frames` (interleaved L/R), awaiting DMA space. Returns
    /// whether it had to wait, which means the ring is now full.
    pub async fn write(&mut self, frames: &[i16]) -> Result<bool, EspError> {
        let mut frames = frames.get(..frames.len() & !1).unwrap_or(&[]);
        let mut waited = false;
        while !frames.is_empty() {
            let samples = self.push(frames)?;
            frames = frames.get(samples..).unwrap_or(&[]);
            if !frames.is_empty() {
                waited = true;
                embassy_time::Timer::after_micros(500).await;
            }
        }
        Ok(waited)
    }

    /// Queue as many of `frames` as fit now. Returns the samples queued.
    fn push(&mut self, frames: &[i16]) -> Result<usize, EspError> {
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
