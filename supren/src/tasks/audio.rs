/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Audio decode client and I2S playback.

use core::sync::atomic::{AtomicU32, Ordering};

use super::audio_client::{self, AUDIO_GENERATION, AudioConsumer, AudioProducer};

pub use super::audio_client::split_audio_pool;
use crate::board_settings::get_cached_global_settings;
use crate::driver::pio_i2s::PioI2sRing;
use embassy_rp::peripherals::PIO1;
use embassy_time::{Instant, Timer};
use supren_core::audio_codec::dma_reader_crossed_writer;
use task_runtime::periodic_task;
use task_runtime::task_handle::TaskHandle;

const I2S_RING_WORDS: usize = 512;

// DMA wraps the low 11 address bits for this 2 KiB ring. Align to the
// wrap boundary without padding the allocation to the old 8 KiB boundary.
#[repr(C, align(2048))]
struct I2sRing([u32; I2S_RING_WORDS]);

const _: () = {
    let ring_bytes = I2S_RING_WORDS * core::mem::size_of::<u32>();
    assert!(ring_bytes.is_power_of_two());
    assert!(core::mem::align_of::<I2sRing>() == ring_bytes);
    assert!(core::mem::size_of::<I2sRing>() == ring_bytes);
};

// Dedicated first RAM section avoids imposing 2 KiB alignment on whole .bss.
// NOLOAD storage is cleared by clear_ring() before every DMA start.
#[unsafe(link_section = ".audio_dma_ring")]
static mut I2S_RING: I2sRing = I2sRing([0; I2S_RING_WORDS]);

const AUDIO_SAMPLE_RATE: u64 = 44_100;
// 256-frame chunks last 5.8 ms; DMA ring lasts 11.6 ms. Servicing every
// 2 ms keeps multiple refill chances per chunk while halving timer wakes.
const PLAYBACK_SERVICE_INTERVAL_US: u64 = 2_000;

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

#[embassy_executor::task]
pub async fn audio_sd_client_task(
    handle: &'static TaskHandle,
    requests: super::sd_service::RequestSender,
    replies: super::sd_service::ReplyReceiver,
    audio: AudioProducer,
) {
    audio_client::run(
        requests,
        replies,
        audio,
        || handle.update_stats(),
        || get_cached_global_settings().volume,
    )
    .await;
}

#[embassy_executor::task]
#[allow(clippy::manual_async_fn)]
pub fn audio_playback_task(
    handle: &'static TaskHandle,
    i2s: Option<PioI2sRing<'static, PIO1, 0>>,
    audio: AudioConsumer,
) -> impl Future<Output = ()> + Send {
    audio_playback_task_impl(handle, i2s, audio)
}

async fn audio_playback_task_impl(
    handle: &'static TaskHandle,
    mut i2s: Option<PioI2sRing<'static, PIO1, 0>>,
    mut audio: AudioConsumer,
) {
    // SAFETY: wrapper return type proves complete future is Send. DMA owns
    // ring reads between polls; task remains sole CPU owner of ring writes
    // regardless of which core polls it.
    unsafe { embassy_executor::raw::release_boot_pin().await };

    let Some(mut i2s) = i2s.take() else {
        loop {
            handle.update_stats();
            // Keep command/error handling live when I2S is disabled, without
            // reading entire files at full SD speed into a discard sink.
            let chunk = audio.receive().await;
            let frames = chunk.get().frames;
            audio.release(chunk);
            if frames > 0 {
                Timer::after_micros((frames as u64 * 1_000_000).div_ceil(AUDIO_SAMPLE_RATE)).await;
            }
        }
    };

    let ring_base = unsafe { core::ptr::addr_of!(I2S_RING.0) as usize };

    let mut carry = None;
    // Each outer iteration handles one stream; underruns rebuffer within it.
    loop {
        let mut started = false;
        let mut write_position = 0usize;
        // DMA is stopped: wait for actual audio instead of polling at 500 Hz.
        let first = match carry.take() {
            Some(chunk) => chunk,
            None => audio.receive().await,
        };
        let generation = first.get().generation;
        if generation != AUDIO_GENERATION.load(Ordering::Acquire) {
            audio.release(first);
            continue;
        }
        let mut pending = Some(first);
        let mut pending_offset = 0usize;
        let mut last_read_position = 0usize;
        let mut last_read_at = Instant::now();

        // DMA stopped before every clear, including underrun recovery.
        clear_ring();

        periodic_task!(
            handle = handle,
            interval_us = PLAYBACK_SERVICE_INTERVAL_US,
            {
                // No early break on a generation change here: `pending` may
                // already hold a chunk from a prior tick, and only the
                // check below (after the refill attempt) knows how to
                // release-or-carry whatever `pending` currently holds.
                if pending.is_none() {
                    pending = if started {
                        audio.try_receive()
                    } else {
                        Some(audio.receive().await)
                    };
                    pending_offset = 0;
                }

                if generation != AUDIO_GENERATION.load(Ordering::Acquire) {
                    // A receive while rebuffering may have taken the new stream's
                    // first chunk. Preserve it for the next outer iteration; an
                    // even-older-generation chunk is released back to the pool.
                    if let Some(chunk) = pending.take() {
                        if chunk.get().generation == AUDIO_GENERATION.load(Ordering::Acquire) {
                            carry = Some(chunk);
                        } else {
                            audio.release(chunk);
                        }
                    }
                    break;
                }

                if started {
                    let now = Instant::now();
                    let current_read = i2s.read_position(ring_base, I2S_RING_WORDS);
                    if dma_reader_crossed_writer(
                        last_read_position,
                        current_read,
                        write_position,
                        now.duration_since(last_read_at).as_micros(),
                        I2S_RING_WORDS,
                        AUDIO_SAMPLE_RATE,
                    ) {
                        // End marker needs only a stop. Otherwise recover every
                        // underrun, preserving the pending chunk and its offset.
                        if pending
                            .as_ref()
                            .is_some_and(|chunk| chunk.get().frames == 0)
                        {
                            // DMA may have prefetched the tail into PIO. Keep
                            // those words playing while future reads see silence.
                            silence_ring(0, I2S_RING_WORDS);
                            Timer::after_micros((9 * 1_000_000u64).div_ceil(AUDIO_SAMPLE_RATE))
                                .await;
                        } else {
                            AUDIO_UNDERRUNS.fetch_add(1, Ordering::Relaxed);
                            task_runtime::perf_value!("audio_underruns", 1);
                        }
                        stop_i2s(&mut i2s, handle).await;
                        clear_ring();
                        started = false;
                        write_position = 0;
                    }
                    last_read_position = current_read;
                    last_read_at = now;
                }

                if let Some(chunk) = pending.as_ref() {
                    let chunk = chunk.get();
                    if chunk.frames == 0 {
                        let drain_start = Instant::now();
                        // Measure before start: DMA can prefetch beyond a tiny
                        // tail immediately, making modulo distance look nearly full.
                        let read = if started {
                            i2s.read_position(ring_base, I2S_RING_WORDS)
                        } else {
                            0
                        };
                        let remaining = write_position.wrapping_sub(read) & (I2S_RING_WORDS - 1);
                        // Short streams/rebuffered tails may never reach the
                        // normal half-ring startup threshold. Play them too.
                        if !started && write_position > 0 {
                            unsafe {
                                i2s.start(
                                    core::ptr::addr_of!(I2S_RING.0) as *const u32,
                                    I2S_RING_WORDS,
                                );
                            }
                            started = true;
                        }
                        if started {
                            // Allow queued PIO FIFO words plus current shift register to drain.
                            let drain_us =
                                ((remaining as u64 + 9) * 1_000_000).div_ceil(AUDIO_SAMPLE_RATE);
                            let deadline =
                                drain_start + embassy_time::Duration::from_micros(drain_us);
                            // Clear freed words throughout draining: a nearly full
                            // tail plus FIFO time can exceed one DMA ring wrap.
                            silence_ring(write_position, I2S_RING_WORDS - remaining);
                            let mut cleared_to = read;
                            while Instant::now() < deadline
                                && generation == AUDIO_GENERATION.load(Ordering::Acquire)
                            {
                                let next = Instant::now()
                                    + embassy_time::Duration::from_micros(
                                        PLAYBACK_SERVICE_INTERVAL_US,
                                    );
                                Timer::at(next.min(deadline)).await;
                                let read = i2s.read_position(ring_base, I2S_RING_WORDS);
                                silence_ring(
                                    cleared_to,
                                    read.wrapping_sub(cleared_to) & (I2S_RING_WORDS - 1),
                                );
                                cleared_to = read;
                                handle.update_stats();
                            }
                        }
                        if let Some(finished) = pending.take() {
                            audio.release(finished);
                        }
                        break;
                    }
                    // Before `start()`, the DMA channel is idle and its
                    // read_addr register still holds whatever stale value was
                    // left over from the *previous* track's abort — not
                    // meaningful against this track's fresh `write_position`
                    // baseline of 0. Treat unstarted as "nothing read yet"
                    // instead of trusting that stale register, or the
                    // wrapping-sub math below can misread the ring as full
                    // before a single byte is written, so `write_position`
                    // never reaches the half-ring mark that would call
                    // `start()` at all — silently wedging playback with no
                    // stall ever detected (`started` never flips true).
                    //
                    // Once started, measure free space from the position this
                    // tick's underrun check recorded, not a fresh read. Filling
                    // up to a fresher position lets `write_position` land exactly
                    // on `last_read_position` (the DMA moved one word between the
                    // two reads), which the next check cannot tell from an empty
                    // ring: a false underrun that stops and rebuffers playback.
                    let read_position = if started { last_read_position } else { 0 };
                    let used = write_position.wrapping_sub(read_position) & (I2S_RING_WORDS - 1);
                    let free = I2S_RING_WORDS - used - 1;
                    let remaining = chunk.frames - pending_offset;
                    if free > 0 && (free >= remaining || free >= 256) {
                        let count = core::cmp::min(free, remaining);
                        unsafe {
                            let ring = core::slice::from_raw_parts_mut(
                                core::ptr::addr_of_mut!(I2S_RING.0) as *mut u32,
                                I2S_RING_WORDS,
                            );
                            for index in 0..count {
                                ring[(write_position + index) & (I2S_RING_WORDS - 1)] =
                                    chunk.data[pending_offset + index];
                            }
                        }
                        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
                        write_position = (write_position + count) & (I2S_RING_WORDS - 1);
                        pending_offset += count;
                        if !started && write_position >= I2S_RING_WORDS / 2 {
                            unsafe {
                                i2s.start(
                                    core::ptr::addr_of!(I2S_RING.0) as *const u32,
                                    I2S_RING_WORDS,
                                );
                            }
                            started = true;
                            last_read_position = i2s.read_position(ring_base, I2S_RING_WORDS);
                            last_read_at = Instant::now();
                        }
                    }
                    if pending_offset == chunk.frames
                        && let Some(finished) = pending.take()
                    {
                        audio.release(finished);
                    }
                }

                // Audio buffered ahead of the DMA after this refill; the
                // window minimum is the low-water mark before an underrun.
                if started {
                    task_runtime::perf_value!(
                        "audio_ring_frames",
                        write_position.wrapping_sub(i2s.read_position(ring_base, I2S_RING_WORDS))
                            & (I2S_RING_WORDS - 1)
                    );
                    task_runtime::perf_value!(
                        "audio_ready_chunks",
                        audio.ready_len() + usize::from(pending.is_some())
                    );
                }
            }
        );

        if started {
            stop_i2s(&mut i2s, handle).await;
        }
    }
}

fn clear_ring() {
    // Only playback task writes this ring, after stop_i2s acknowledges DMA idle.
    unsafe {
        core::ptr::write_bytes(
            core::ptr::addr_of_mut!(I2S_RING.0) as *mut u32,
            0,
            I2S_RING_WORDS,
        );
    }
}

fn silence_ring(start: usize, words: usize) {
    for offset in 0..words {
        unsafe {
            (core::ptr::addr_of_mut!(I2S_RING.0) as *mut u32)
                .add((start + offset) & (I2S_RING_WORDS - 1))
                .write(0);
        }
    }
    core::sync::atomic::compiler_fence(Ordering::Release);
}

async fn stop_i2s(i2s: &mut PioI2sRing<'static, PIO1, 0>, handle: &'static TaskHandle) {
    i2s.begin_stop();
    let mut delayed_stop_recorded = false;
    while !i2s.try_finish_stop() {
        if !delayed_stop_recorded {
            DMA_DELAYED_STOPS.fetch_add(1, Ordering::Relaxed);
            delayed_stop_recorded = true;
        }
        handle.update_stats();
        Timer::after_millis(1).await;
    }
}
