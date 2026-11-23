/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Audio task: decodes SD music and game audio straight into the I2S DMA
//! ring.

use core::sync::atomic::{AtomicU32, Ordering};

use super::audio_client::{self, PcmOut};
use crate::board_settings::get_cached_global_settings;
use crate::driver::pio_i2s::PioI2sRing;
use embassy_rp::peripherals::PIO1;
use embassy_time::{Duration, Instant, Timer};
use supren_core::audio_codec::dma_reader_crossed_writer;
use task_runtime::task_handle::TaskHandle;

// 23 ms of stereo frames: all of it is slack against the audio task running
// late, e.g. while Drone City draws on both cores.
const I2S_RING_WORDS: usize = 1024;
const MASK: usize = I2S_RING_WORDS - 1;

// DMA wraps the low address bits for this ring, so it is aligned to its size.
#[repr(C, align(4096))]
struct I2sRing([u32; I2S_RING_WORDS]);

const _: () = {
    let ring_bytes = I2S_RING_WORDS * core::mem::size_of::<u32>();
    assert!(ring_bytes.is_power_of_two());
    assert!(core::mem::align_of::<I2sRing>() == ring_bytes);
    assert!(core::mem::size_of::<I2sRing>() == ring_bytes);
};

// Dedicated first RAM section avoids imposing the ring's alignment on .bss.
// NOLOAD storage is cleared before every DMA start.
#[unsafe(link_section = ".audio_dma_ring")]
static mut I2S_RING: I2sRing = I2sRing([0; I2S_RING_WORDS]);

const AUDIO_SAMPLE_RATE: u64 = 44_100;
// While the ring is full, check back this often: 4 ms frees 176 frames.
const SERVICE_INTERVAL: Duration = Duration::from_millis(4);
// Smallest space worth a conversion pass; less waits for more.
const MIN_SPACE: usize = 64;

static AUDIO_UNDERRUNS: AtomicU32 = AtomicU32::new(0);
// Stops that needed at least one async wait for DMA abort completion.
static DMA_DELAYED_STOPS: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy)]
pub struct AudioHealthStats {
    pub underruns: u32,
    pub delayed_stops: u32,
}

pub fn audio_health_stats() -> AudioHealthStats {
    AudioHealthStats {
        underruns: AUDIO_UNDERRUNS.load(Ordering::Relaxed),
        delayed_stops: DMA_DELAYED_STOPS.load(Ordering::Relaxed),
    }
}

#[allow(clippy::manual_async_fn)]
pub fn audio_task(
    handle: &'static TaskHandle,
    requests: super::sd_service::RequestSender,
    replies: super::sd_service::ReplyReceiver,
    i2s: Option<PioI2sRing<'static, PIO1, 0>>,
) -> impl Future<Output = ()> + Send {
    audio_task_impl(handle, requests, replies, i2s)
}

async fn audio_task_impl(
    handle: &'static TaskHandle,
    requests: super::sd_service::RequestSender,
    replies: super::sd_service::ReplyReceiver,
    i2s: Option<PioI2sRing<'static, PIO1, 0>>,
) {
    // SAFETY: the wrapper's return type proves the whole future is Send.
    // DMA owns ring reads; this task is the only CPU writer of the ring on
    // whichever core polls it. Free to move, it runs on whichever core is
    // not busy, which matters while Drone City draws.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    audio_client::run(
        requests,
        replies,
        I2sOut::new(i2s),
        || handle.update_stats(),
        || {
            let preview = super::display::VOLUME_OVERRIDE.load(Ordering::Relaxed);
            u8::try_from(preview).unwrap_or_else(|_| get_cached_global_settings().volume)
        },
    )
    .await;
}

/// The I2S DMA ring. Without I2S hardware, a clock stands in for the DMA
/// so playback keeps real time.
struct I2sOut {
    i2s: Option<PioI2sRing<'static, PIO1, 0>>,
    /// Next word to write.
    write: usize,
    started: bool,
    started_at: Instant,
    /// Reader position at `last_read_at`, for underrun detection.
    last_read: usize,
    last_read_at: Instant,
}

impl I2sOut {
    fn new(i2s: Option<PioI2sRing<'static, PIO1, 0>>) -> Self {
        silence_ring(0, I2S_RING_WORDS);
        Self {
            i2s,
            write: 0,
            started: false,
            started_at: Instant::now(),
            last_read: 0,
            last_read_at: Instant::now(),
        }
    }

    fn read_position(&self) -> usize {
        match &self.i2s {
            Some(i2s) => i2s.read_position(ring_base(), I2S_RING_WORDS),
            None => {
                (self.started_at.elapsed().as_micros() * AUDIO_SAMPLE_RATE / 1_000_000) as usize
                    & MASK
            }
        }
    }

    fn start(&mut self) {
        if let Some(i2s) = &mut self.i2s {
            // SAFETY: the ring is initialized, aligned to its size, and only
            // written ahead of the DMA until `halt` sees the abort finish.
            unsafe { i2s.start(core::ptr::addr_of!(I2S_RING.0)) };
        }
        self.started = true;
        self.started_at = Instant::now();
        self.last_read = self.read_position();
        self.last_read_at = Instant::now();
    }

    /// Whether the reader caught up with the writer since the last check.
    fn underrun(&mut self) -> bool {
        let now = Instant::now();
        let read = self.read_position();
        let crossed = dma_reader_crossed_writer(
            self.last_read,
            read,
            self.write,
            now.duration_since(self.last_read_at).as_micros(),
            I2S_RING_WORDS,
            AUDIO_SAMPLE_RATE,
        );
        self.last_read = read;
        self.last_read_at = now;
        crossed
    }

    /// Stops output and empties the ring.
    async fn halt(&mut self) {
        if self.started
            && let Some(i2s) = &mut self.i2s
        {
            i2s.begin_stop();
            let mut delayed = false;
            while !i2s.try_finish_stop() {
                if !delayed {
                    DMA_DELAYED_STOPS.fetch_add(1, Ordering::Relaxed);
                    delayed = true;
                }
                Timer::after_millis(1).await;
            }
        }
        // DMA is idle: only this task touches the ring now.
        silence_ring(0, I2S_RING_WORDS);
        self.started = false;
        self.write = 0;
    }
}

impl PcmOut for I2sOut {
    async fn space(&mut self) -> &mut [u32] {
        loop {
            if self.started && self.underrun() {
                AUDIO_UNDERRUNS.fetch_add(1, Ordering::Relaxed);
                task_runtime::perf_value!("audio_underruns", 1);
                self.halt().await;
            }
            // Measured from the position the underrun check recorded, so the
            // writer never lands exactly on it: that would read as empty.
            let read = if self.started { self.last_read } else { 0 };
            let used = self.write.wrapping_sub(read) & MASK;
            if self.started {
                // Audio queued before this write; the window minimum is the
                // low-water mark before an underrun.
                task_runtime::perf_value!("audio_ring_frames", used);
            }
            let free = I2S_RING_WORDS - 1 - used;
            if free >= MIN_SPACE {
                let words = free.min(I2S_RING_WORDS - self.write);
                // SAFETY: these words are behind the reader and ahead of the
                // writer, so DMA reads none of them until `commit`.
                return unsafe {
                    core::slice::from_raw_parts_mut(
                        (core::ptr::addr_of_mut!(I2S_RING.0) as *mut u32).add(self.write),
                        words,
                    )
                };
            }
            Timer::after(SERVICE_INTERVAL).await;
        }
    }

    fn commit(&mut self, words: usize) {
        core::sync::atomic::compiler_fence(Ordering::Release);
        self.write = (self.write + words) & MASK;
        if !self.started && self.write >= I2S_RING_WORDS / 2 {
            self.start();
        }
    }

    async fn drain(&mut self) {
        if !self.started {
            if self.write == 0 {
                return;
            }
            // A stream shorter than the startup threshold.
            self.start();
        }
        if self.underrun() {
            // DMA may have prefetched the tail into PIO. Keep those words
            // playing while later reads see silence.
            silence_ring(0, I2S_RING_WORDS);
            Timer::after_micros((9 * 1_000_000u64).div_ceil(AUDIO_SAMPLE_RATE)).await;
            self.halt().await;
            return;
        }
        let read = self.last_read;
        let remaining = self.write.wrapping_sub(read) & MASK;
        // Queued PIO FIFO words plus the shift register play out too.
        let deadline = Instant::now()
            + Duration::from_micros(
                ((remaining as u64 + 9) * 1_000_000).div_ceil(AUDIO_SAMPLE_RATE),
            );
        // Silence freed words throughout: the tail plus FIFO time can exceed
        // one wrap of the DMA.
        silence_ring(self.write, I2S_RING_WORDS - remaining);
        let mut cleared_to = read;
        while Instant::now() < deadline {
            Timer::at((Instant::now() + SERVICE_INTERVAL).min(deadline)).await;
            let read = self.read_position();
            silence_ring(cleared_to, read.wrapping_sub(cleared_to) & MASK);
            cleared_to = read;
        }
        self.halt().await;
    }

    async fn stop(&mut self) {
        self.halt().await;
    }
}

fn ring_base() -> usize {
    // repr(C): the array starts the struct.
    (&raw const I2S_RING) as usize
}

fn silence_ring(start: usize, words: usize) {
    for offset in 0..words {
        // SAFETY: in bounds by the mask; callers pass only unqueued words.
        unsafe {
            (core::ptr::addr_of_mut!(I2S_RING.0) as *mut u32)
                .add((start + offset) & MASK)
                .write(0);
        }
    }
    core::sync::atomic::compiler_fence(Ordering::Release);
}
