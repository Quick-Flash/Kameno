/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Audio decode client and I2S playback.

use core::sync::atomic::{AtomicU32, Ordering};

use embassy_rp::peripherals::PIO1;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::{Instant, Timer};
use task_runtime::periodic_task;
use task_runtime::task_handle::TaskHandle;

use crate::boards::get_cached_global_settings;
use crate::driver::pio_i2s::PioI2sRing;
use crate::tasks::playback::{NOW_PLAYING, NowPlaying, PLAYBACK_CONTROL, PlaybackCommand};
use crate::tasks::sd_card::{
    PLAYBACK_REPLIES, PLAYBACK_REQUESTS, SdPlaybackReply, SdPlaybackRequest,
};
use supren_protocol::file_ops::FILE_PATH_MAX_LEN;

// Smaller/shallower than they need to be for steady-state throughput —
// deliberately, to bound how much audio can be buffered ahead of
// real-time. That lookahead is exactly what a track switch has to drain
// before it can take effect: at the old sizes (2048 frames * 3 deep),
// up to ~139ms of already-decoded audio could be queued ahead, and
// measurement showed that dominating total switch latency (~100ms of a
// ~140ms switch) — the new track's own startup was always fast (<1ms).
// Smaller values trade some margin against SD-read hiccups (less
// buffered ahead to absorb a slow read) for much faster response to a
// skip/track-change. `I2S_RING_WORDS` (the real-time DMA ring, not a
// lookahead buffer) is untouched — that's underrun margin, not latency.
const AUDIO_BUFFER_FRAMES: usize = 256;
const I2S_RING_WORDS: usize = 512;

#[repr(C, align(8192))]
struct I2sRing([u32; I2S_RING_WORDS]);

static mut I2S_RING: I2sRing = I2sRing([0; I2S_RING_WORDS]);

struct AudioChunk {
    frames: usize,
    data: [u32; AUDIO_BUFFER_FRAMES],
}

impl AudioChunk {
    const fn end() -> Self {
        Self {
            frames: 0,
            data: [0; AUDIO_BUFFER_FRAMES],
        }
    }
}

static AUDIO_QUEUE: Channel<CriticalSectionRawMutex, AudioChunk, 1> = Channel::new();

const AUDIO_SAMPLE_RATE: u64 = 44_100;
// 256-frame chunks last 5.8 ms; DMA ring lasts 11.6 ms. Servicing every
// 2 ms keeps multiple refill chances per chunk while halving timer wakes.
const PLAYBACK_SERVICE_INTERVAL_US: u64 = 2_000;

static AUDIO_UNDERRUNS: AtomicU32 = AtomicU32::new(0);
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

fn dma_reader_crossed_writer(
    previous_read: usize,
    current_read: usize,
    write_position: usize,
    elapsed_us: u64,
) -> bool {
    let ring_mask = I2S_RING_WORDS - 1;
    let full_ring_us = (I2S_RING_WORDS as u64 * 1_000_000).div_ceil(AUDIO_SAMPLE_RATE);
    if elapsed_us >= full_ring_us {
        return true;
    }

    let advanced = current_read.wrapping_sub(previous_read) & ring_mask;
    let available = write_position.wrapping_sub(previous_read) & ring_mask;
    advanced > 0 && (available == 0 || advanced >= available)
}

/// Permanent playback client. SD ownership lives in `sd_card_task`; this task
/// converts bounded PCM replies into I2S chunks and owns playback state.
#[embassy_executor::task]
pub async fn audio_sd_client_task(handle: &'static TaskHandle) {
    let mut path = [0u8; FILE_PATH_MAX_LEN];
    let name = b"STARTUP.WAV";
    path[..name.len()].copy_from_slice(name);
    let mut path_len = name.len();
    PLAYBACK_REQUESTS
        .send(SdPlaybackRequest::Open { path, path_len })
        .await;
    let mut channels = match PLAYBACK_REPLIES.receive().await {
        SdPlaybackReply::Opened { channels, .. } => channels as usize,
        _ => 0,
    };
    signal_now_playing(&path, path_len, false);
    let mut stopped = false;
    let mut shuffle = false;
    loop {
        let command = if stopped {
            Some(PLAYBACK_CONTROL.wait().await)
        } else {
            PLAYBACK_CONTROL.try_take()
        };
        if let Some(command) = command {
            match command {
                PlaybackCommand::Play {
                    path: next,
                    path_len: next_len,
                    shuffle: next_shuffle,
                } => {
                    PLAYBACK_REQUESTS.send(SdPlaybackRequest::Close).await;
                    let _ = PLAYBACK_REPLIES.receive().await;
                    path = next;
                    path_len = next_len;
                    shuffle = next_shuffle;
                    PLAYBACK_REQUESTS
                        .send(SdPlaybackRequest::Open {
                            path,
                            path_len: next_len,
                        })
                        .await;
                    channels = match PLAYBACK_REPLIES.receive().await {
                        SdPlaybackReply::Opened { channels, .. } => channels as usize,
                        _ => 0,
                    };
                    stopped = false;
                    signal_now_playing(&path, path_len, shuffle);
                    AUDIO_QUEUE.send(AudioChunk::end()).await;
                    continue;
                }
                PlaybackCommand::Stop => {
                    PLAYBACK_REQUESTS.send(SdPlaybackRequest::Close).await;
                    let _ = PLAYBACK_REPLIES.receive().await;
                    AUDIO_QUEUE.send(AudioChunk::end()).await;
                    NOW_PLAYING.signal(NowPlaying::stopped(false));
                    stopped = true;
                    Timer::after_millis(10).await;
                    continue;
                }
                PlaybackCommand::SetShuffle(value) => shuffle = value,
                PlaybackCommand::ShuffleNext => {
                    shuffle = true;
                    PLAYBACK_REQUESTS.send(SdPlaybackRequest::ShuffleNext).await;
                    if let SdPlaybackReply::Track {
                        path: next,
                        path_len: next_len,
                    } = PLAYBACK_REPLIES.receive().await
                    {
                        PLAYBACK_REQUESTS.send(SdPlaybackRequest::Close).await;
                        let _ = PLAYBACK_REPLIES.receive().await;
                        path = next;
                        path_len = next_len;
                        PLAYBACK_REQUESTS
                            .send(SdPlaybackRequest::Open { path, path_len })
                            .await;
                        channels = match PLAYBACK_REPLIES.receive().await {
                            SdPlaybackReply::Opened { channels, .. } => channels as usize,
                            _ => 0,
                        };
                        stopped = false;
                        AUDIO_QUEUE.send(AudioChunk::end()).await;
                    }
                    continue;
                }
            }
        }
        PLAYBACK_REQUESTS.send(SdPlaybackRequest::Read).await;
        match PLAYBACK_REPLIES.receive().await {
            SdPlaybackReply::Data { bytes, end, data } if channels == 1 || channels == 2 => {
                let chunk =
                    pcm_to_chunk(&data, bytes, channels, get_cached_global_settings().volume);
                AUDIO_QUEUE.send(chunk).await;
                if end {
                    AUDIO_QUEUE.send(AudioChunk::end()).await;
                    PLAYBACK_REQUESTS.send(SdPlaybackRequest::Close).await;
                    let _ = PLAYBACK_REPLIES.receive().await;
                    if shuffle {
                        PLAYBACK_REQUESTS.send(SdPlaybackRequest::ShuffleNext).await;
                        if let SdPlaybackReply::Track {
                            path: next,
                            path_len: next_len,
                        } = PLAYBACK_REPLIES.receive().await
                        {
                            path = next;
                            path_len = next_len;
                            PLAYBACK_REQUESTS
                                .send(SdPlaybackRequest::Open { path, path_len })
                                .await;
                            channels = match PLAYBACK_REPLIES.receive().await {
                                SdPlaybackReply::Opened { channels, .. } => channels as usize,
                                _ => 0,
                            };
                            signal_now_playing(&path, path_len, shuffle);
                        }
                    } else {
                        NOW_PLAYING.signal(NowPlaying::stopped(shuffle));
                        stopped = true;
                    }
                }
            }
            SdPlaybackReply::Data { .. } | SdPlaybackReply::Failed => {
                PLAYBACK_REQUESTS.send(SdPlaybackRequest::Close).await;
                let _ = PLAYBACK_REPLIES.receive().await;
                Timer::after_secs(1).await;
            }
            _ => {}
        }
        handle.update_stats();
    }
}

fn signal_now_playing(path: &[u8; FILE_PATH_MAX_LEN], path_len: usize, shuffle: bool) {
    let start = path[..path_len]
        .iter()
        .rposition(|&byte| byte == b'/')
        .map_or(0, |index| index + 1);
    NOW_PLAYING.signal(NowPlaying::playing(&path[start..path_len], shuffle));
}

fn pcm_to_chunk(
    data: &[u8; crate::tasks::sd_card::AUDIO_READ_BYTES],
    bytes: usize,
    channels: usize,
    volume: u8,
) -> AudioChunk {
    let mut chunk = AudioChunk::end();
    let used = supren_core::audio_codec::pcm_to_words(
        &data[..bytes.min(data.len())],
        channels as u16,
        volume,
        &mut chunk.data,
    )
    .unwrap_or(0);
    chunk.frames = used / (channels * 2);
    chunk
}

#[embassy_executor::task]
#[allow(clippy::manual_async_fn)]
pub fn audio_playback_task(
    handle: &'static TaskHandle,
    i2s: Option<PioI2sRing<'static, PIO1, 0>>,
) -> impl Future<Output = ()> + Send {
    audio_playback_task_impl(handle, i2s)
}

async fn audio_playback_task_impl(
    handle: &'static TaskHandle,
    mut i2s: Option<PioI2sRing<'static, PIO1, 0>>,
) {
    // SAFETY: wrapper return type proves complete future is Send. DMA owns
    // ring reads between polls; task remains sole CPU owner of ring writes
    // regardless of which core polls it.
    unsafe { embassy_executor::raw::release_boot_pin().await };

    let Some(mut i2s) = i2s.take() else {
        loop {
            handle.update_stats();
            Timer::after_secs(1).await;
        }
    };

    let ring_base = unsafe { core::ptr::addr_of!(I2S_RING.0) as usize };

    // One `periodic_task!` run per WAV stream — its `break` (on the
    // end-of-stream sentinel) only exits that one loop, so this outer loop
    // resets state and goes back to waiting for the next stream instead of
    // falling off the end of the task after the first track. Without it,
    // `audio_playback_task` would permanently stop consuming `AUDIO_QUEUE`
    // after one WAV, and every later `AUDIO_QUEUE.send()` elsewhere would
    // block forever the moment the depth-1 queue fills up.
    // How long the producer (`playback_driver_loop`) may go quiet, once a
    // stream is already under way, before this task gives up on it rather
    // than letting the DMA free-wheel. The DMA has no idea the producer
    // stalled — it just keeps consuming from the ring on the I2S clock
    // regardless. If nothing refills `write_position` for long enough, the
    // DMA's own `read_position` eventually laps it, and the `used`/`free`
    // math below (which assumes read is always chasing write, never
    // ahead of it) misreads the ring as nearly full — permanently
    // refusing new data even once the producer recovers, since nothing
    // ever resets that misread state on its own. Bounded stalls (a chunk
    // taking a bit longer than usual, e.g. contending for the SD card
    // with a directory listing) are normal and expected; this is only for
    // a producer that's stopped entirely.
    const STALL_TICKS_LIMIT: u32 = 500;

    loop {
        let mut started = false;
        let mut write_position = 0usize;
        let mut pending: Option<AudioChunk> = None;
        let mut pending_offset = 0usize;
        let mut stall_ticks = 0u32;
        let mut last_read_position = 0usize;
        let mut last_read_at = Instant::now();
        let mut underrun_recorded = false;

        // `start()` fires once only half the ring is freshly written (a
        // buffering safety margin, see below) — the other half still
        // holds whatever the *previous* track left there. Steady playback
        // keeps the writer ahead of the DMA reader, but if a read stalls
        // even briefly right at the start of a new track (SD contention,
        // a slow read), the reader can catch up into that still-stale
        // half before this track has overwritten it, playing leftover
        // bytes from an earlier track as noise. Zeroing the whole ring
        // once per track, before filling it, means anywhere the reader
        // might race ahead of the writer is silence instead of garbage.
        // DMA is stopped here (previous iteration's `i2s.stop()`, or this
        // is the very first track), so this is safe against concurrent access.
        unsafe {
            core::ptr::write_bytes(
                core::ptr::addr_of_mut!(I2S_RING.0) as *mut u32,
                0,
                I2S_RING_WORDS,
            );
        }

        periodic_task!(
            handle = handle,
            interval_us = PLAYBACK_SERVICE_INTERVAL_US,
            {
                if started && !underrun_recorded {
                    let now = Instant::now();
                    let current_read = i2s.read_position(ring_base, I2S_RING_WORDS);
                    if dma_reader_crossed_writer(
                        last_read_position,
                        current_read,
                        write_position,
                        now.duration_since(last_read_at).as_micros(),
                    ) {
                        AUDIO_UNDERRUNS.fetch_add(1, Ordering::Relaxed);
                        underrun_recorded = true;
                    }
                    last_read_position = current_read;
                    last_read_at = now;
                }

                if pending.is_none() {
                    pending = AUDIO_QUEUE.try_receive().ok();
                    pending_offset = 0;
                    if pending.is_some() {
                        stall_ticks = 0;
                    } else if started {
                        stall_ticks += 1;
                        if stall_ticks >= STALL_TICKS_LIMIT {
                            defmt::warn!("Audio I2S producer stalled, resetting ring");
                            break;
                        }
                    }
                }

                if let Some(chunk) = pending.as_ref() {
                    if chunk.frames == 0 {
                        // Drain the tail before stopping — but the DMA's live
                        // read position keeps advancing continuously (ENDLESS
                        // mode) while this polls at a coarse 1ms interval
                        // (~88 words per poll at 44.1kHz stereo). Waiting for
                        // it to land on the *exact* `write_position` word can
                        // step right over that one value forever — the ring
                        // just keeps wrapping and replaying its last real
                        // content for however long it takes to get lucky,
                        // which is exactly the "last fraction of a second
                        // loops for a few seconds" glitch. "Close enough"
                        // (within one poll's worth of words) plus a hard cap
                        // is robust to that; `i2s.stop()` aborts unconditionally
                        // right after regardless of exactly where the DMA is.
                        if started {
                            const DRAIN_MARGIN: usize = 256;
                            const DRAIN_TIMEOUT_TICKS: u32 = 200;
                            let mut drain_ticks = 0u32;
                            loop {
                                let read_position = i2s.read_position(ring_base, I2S_RING_WORDS);
                                let remaining = write_position.wrapping_sub(read_position)
                                    & (I2S_RING_WORDS - 1);
                                if remaining <= DRAIN_MARGIN {
                                    break;
                                }
                                drain_ticks += 1;
                                if drain_ticks >= DRAIN_TIMEOUT_TICKS {
                                    defmt::warn!("Audio I2S drain wait timed out, stopping anyway");
                                    break;
                                }
                                handle.update_stats();
                                Timer::after_millis(1).await;
                            }
                            Timer::after_millis(2).await;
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
                    let read_position = if started {
                        i2s.read_position(ring_base, I2S_RING_WORDS)
                    } else {
                        0
                    };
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
                    if pending_offset == chunk.frames {
                        pending = None;
                    }
                }
            }
        );

        if started {
            // Never clear or reuse ring while aborted DMA still reports
            // BUSY. A delayed abort is recoverable; concurrent ring reuse is
            // memory corruption.
            let mut delayed_stop_recorded = false;
            while !i2s.stop() {
                if !delayed_stop_recorded {
                    DMA_DELAYED_STOPS.fetch_add(1, Ordering::Relaxed);
                    delayed_stop_recorded = true;
                }
                handle.update_stats();
                Timer::after_millis(1).await;
            }
        }
    }
}
