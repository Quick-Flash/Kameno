/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Playback control and PCM production, independent of I2S hardware.

use super::game_audio::GAME_AUDIO_EVENTS;
use super::playback::{NOW_PLAYING, NowPlaying, PLAYBACK_CONTROL, PlaybackCommand};
use super::sd_service::{ReplyReceiver, RequestSender, SdPlaybackReply, SdPlaybackRequest};
use core::cell::UnsafeCell;
use core::future::poll_fn;
use core::task::Poll;
use embassy_sync::waitqueue::AtomicWaker;
use heapless::spsc::{Consumer, Producer, Queue};
use static_cell::StaticCell;
use supren_games::GameAudioEvent;
use supren_games::blood_moon::data::{
    MUSIC_DATA as BLOOD_MOON_MUSIC_DATA, SFX_DATA as BLOOD_MOON_SFX_DATA,
};
use supren_games::cryomancer::audio::{MusicPlayer, SfxVoice};
use supren_games::cursed_flail::data::{
    MUSIC_DATA as CURSED_FLAIL_MUSIC_DATA, SFX_DATA as CURSED_FLAIL_SFX_DATA,
};
use supren_games::fissure_blade::data::{
    MUSIC_DATA as FISSURE_BLADE_MUSIC_DATA, SFX_DATA as FISSURE_BLADE_SFX_DATA,
};
use supren_games::hot_wax::data::{MUSIC_DATA as HOT_WAX_MUSIC_DATA, SFX_DATA as HOT_WAX_SFX_DATA};
use supren_games::just_one_boss::data::{
    MUSIC_DATA as JUST_ONE_BOSS_MUSIC_DATA, SFX_DATA as JUST_ONE_BOSS_SFX_DATA,
};
use supren_games::picozelda::data::SFX_DATA as PICOZELDA_SFX_DATA;
use supren_protocol::file_ops::FILE_PATH_MAX_LEN;

use core::sync::atomic::{AtomicU32, Ordering};

pub static AUDIO_GENERATION: AtomicU32 = AtomicU32::new(0);

// Must cover AUDIO_READ_BYTES at the smallest frame width (mono, 2 bytes/frame) or
// pcm_to_words silently truncates each read, dropping samples and speeding up playback.
pub const AUDIO_BUFFER_FRAMES: usize = super::sd_service::AUDIO_READ_BYTES / 2;
const _: () = assert!(AUDIO_BUFFER_FRAMES * 2 >= super::sd_service::AUDIO_READ_BYTES);
pub struct AudioChunk {
    pub generation: u32,
    pub frames: usize,
    pub data: [u32; AUDIO_BUFFER_FRAMES],
}

impl AudioChunk {
    pub fn end() -> Self {
        Self {
            generation: AUDIO_GENERATION.load(Ordering::Acquire),
            frames: 0,
            data: [0; AUDIO_BUFFER_FRAMES],
        }
    }
}

// Fixed pool of chunk storage plus two index-only rings, replacing a
// `Channel<AudioChunk, 1>` that copied a full ~1KB chunk in and back out on
// every handoff. Only a `u8` slot index crosses a ring now; the PCM data
// itself is written once (by pcm_to_words, directly into its resting slot)
// and read once (by the I2S ring copy), never duplicated in between.
//
// Lock-free SPSC rings (heapless::spsc + AtomicWaker), not
// embassy_sync::Channel: an earlier version used two Channels here, and
// measured *worse* combined core_total than the single-Channel-of-AudioChunk
// design it replaced — splitting one handoff into acquire+publish (producer)
// and receive+release (consumer) doubled critical-section entries on the
// shared spinlock, which cost more than the eliminated copy saved. This
// mirrors sd_service.rs's PLAYBACK_REQUESTS/REPLIES rings, which pay no lock
// cost at all for the payload, only for the AtomicWaker wake/register.
// Was 2 (~11.6ms of buffered audio ahead of the I2S DMA ring, itself another
// ~11.6ms deep) — thin margin against any stall on the strictly-lockstep
// SdPlaybackRequest::Read round trip. sd_card_task services that request
// from the same single-threaded, unprioritized queue as FileOpRequest
// (USB/GUI file browsing) and MUSIC_LIST_QUEUE (shuffle's full-directory
// scan in pick_random_music_track) — either one running concurrently with
// playback can delay the next Read past this pool's old margin, and
// audio_underruns_total climbed in every DIAG capture taken this session,
// including idle ones. Doubling the buffered depth doesn't fix a sustained
// throughput shortfall, but it does absorb the transient stalls this
// sharing can cause, at a small, fixed RAM cost (2 more ~1KB chunks).
const AUDIO_POOL_SLOTS: usize = 4;
// Usable capacity of heapless::spsc::Queue<T, N> is N-1. Both rings need to
// hold up to AUDIO_POOL_SLOTS items: at most one slot is ever held mid-fill
// by the producer (never two at once), so `ready` can hold the rest; `free`
// only ever holds what isn't currently acquired or in `ready`.
const AUDIO_QUEUE_CAP: usize = AUDIO_POOL_SLOTS + 1;

struct AudioChunkCell(UnsafeCell<AudioChunk>);
// SAFETY: a slot's contents are touched by at most one side at a time — the
// producer alone between `AudioProducer::acquire` and `publish`, the
// consumer alone between `AudioConsumer::receive`/`try_receive` and
// `release`. The free/ready rings enforce that handoff.
unsafe impl Sync for AudioChunkCell {}

static AUDIO_CHUNK_POOL: [AudioChunkCell; AUDIO_POOL_SLOTS] = [const {
    AudioChunkCell(UnsafeCell::new(AudioChunk {
        generation: 0,
        frames: 0,
        data: [0; AUDIO_BUFFER_FRAMES],
    }))
}; AUDIO_POOL_SLOTS];

static AUDIO_READY_QUEUE: StaticCell<Queue<u8, AUDIO_QUEUE_CAP>> = StaticCell::new();
static AUDIO_READY_WAKER: AtomicWaker = AtomicWaker::new();
static AUDIO_FREE_QUEUE: StaticCell<Queue<u8, AUDIO_QUEUE_CAP>> = StaticCell::new();
static AUDIO_FREE_WAKER: AtomicWaker = AtomicWaker::new();

/// Producer-held handle to a pool slot being filled; not visible to the
/// consumer until `AudioProducer::publish`.
pub struct FreeChunk(u8);

impl FreeChunk {
    fn chunk_mut(&mut self) -> &mut AudioChunk {
        // SAFETY: see AudioChunkCell's Sync impl above.
        unsafe { &mut *AUDIO_CHUNK_POOL[self.0 as usize].0.get() }
    }
}

/// Consumer-held handle to a published, ready-to-play chunk. Must be handed
/// back via `AudioConsumer::release` once no longer needed (fully drained,
/// or discarded on a generation change) — there is no automatic return, to
/// avoid a Drop impl needing its own access to the (task-owned, non-Sync)
/// free-list producer.
pub struct PooledChunk(u8);

impl PooledChunk {
    pub fn get(&self) -> &AudioChunk {
        // SAFETY: see AudioChunkCell's Sync impl above.
        unsafe { &*AUDIO_CHUNK_POOL[self.0 as usize].0.get() }
    }
}

/// Producer-side handle: acquires a free slot to fill, publishes it once full.
pub struct AudioProducer {
    free: Consumer<'static, u8>,
    ready: Producer<'static, u8>,
}

impl AudioProducer {
    pub async fn acquire(&mut self) -> FreeChunk {
        FreeChunk(
            poll_fn(|cx| {
                if let Some(slot) = self.free.dequeue() {
                    return Poll::Ready(slot);
                }
                AUDIO_FREE_WAKER.register(cx.waker());
                match self.free.dequeue() {
                    Some(slot) => Poll::Ready(slot),
                    None => Poll::Pending,
                }
            })
            .await,
        )
    }

    /// Never actually full in correct operation: this producer holds at most
    /// one acquired-not-yet-published slot at a time, and `ready`'s capacity
    /// covers the rest of the pool — see AUDIO_POOL_SLOTS.
    pub fn publish(&mut self, chunk: FreeChunk) {
        let _ = self.ready.enqueue(chunk.0);
        AUDIO_READY_WAKER.wake();
    }
}

/// Consumer-side handle: receives ready slots to play, releases them once done.
pub struct AudioConsumer {
    ready: Consumer<'static, u8>,
    free: Producer<'static, u8>,
}

impl AudioConsumer {
    pub async fn receive(&mut self) -> PooledChunk {
        PooledChunk(
            poll_fn(|cx| {
                if let Some(slot) = self.ready.dequeue() {
                    return Poll::Ready(slot);
                }
                AUDIO_READY_WAKER.register(cx.waker());
                match self.ready.dequeue() {
                    Some(slot) => Poll::Ready(slot),
                    None => Poll::Pending,
                }
            })
            .await,
        )
    }

    pub fn try_receive(&mut self) -> Option<PooledChunk> {
        self.ready.dequeue().map(PooledChunk)
    }

    /// Never actually full: mirror of `AudioProducer::publish`'s reasoning.
    pub fn release(&mut self, chunk: PooledChunk) {
        let _ = self.free.enqueue(chunk.0);
        AUDIO_FREE_WAKER.wake();
    }
}

/// Split the pool's two rings once at boot, seeding every slot as free.
pub fn split_audio_pool() -> (AudioProducer, AudioConsumer) {
    let (mut free_tx, free_rx) = AUDIO_FREE_QUEUE.init(Queue::new()).split();
    let (ready_tx, ready_rx) = AUDIO_READY_QUEUE.init(Queue::new()).split();
    for slot in 0..AUDIO_POOL_SLOTS as u8 {
        let _ = free_tx.enqueue(slot);
    }
    (
        AudioProducer {
            free: free_rx,
            ready: ready_tx,
        },
        AudioConsumer {
            ready: ready_rx,
            free: free_tx,
        },
    )
}

async fn close_file(requests: &mut RequestSender, replies: &mut ReplyReceiver) {
    requests.send(SdPlaybackRequest::Close);
    let _ = replies.receive().await;
}

async fn finish_track(
    requests: &mut RequestSender,
    replies: &mut ReplyReceiver,
    audio: &mut AudioProducer,
    shuffle: bool,
) {
    close_file(requests, replies).await;
    let mut slot = audio.acquire().await;
    *slot.chunk_mut() = AudioChunk::end();
    audio.publish(slot);
    NOW_PLAYING.signal(NowPlaying::stopped(shuffle));
}

fn playing(path: &[u8; FILE_PATH_MAX_LEN], path_len: usize, shuffle: bool) -> NowPlaying {
    let name_start = path[..path_len]
        .iter()
        .rposition(|&byte| byte == b'/')
        .map_or(0, |i| i + 1);
    NowPlaying::playing(&path[name_start..path_len], shuffle)
}

fn start_game_sfx(voices: &mut [SfxVoice; 2], data: &'static [u8], id: u8) {
    if let Some(slot) = voices.iter().position(|voice| !voice.is_active()) {
        voices[slot].start_from(data, id);
    }
}

async fn open_track(
    requests: &mut RequestSender,
    replies: &mut ReplyReceiver,
    path: [u8; FILE_PATH_MAX_LEN],
    path_len: usize,
    shuffle: bool,
) -> Option<u16> {
    if path_len > path.len() {
        NOW_PLAYING.signal(NowPlaying::stopped(shuffle));
        return None;
    }
    requests.send(SdPlaybackRequest::Open { path, path_len });
    match replies.receive().await {
        SdPlaybackReply::Opened {
            channels: channels @ (1 | 2),
        } => {
            NOW_PLAYING.signal(playing(&path, path_len, shuffle));
            Some(channels)
        }
        _ => {
            close_file(requests, replies).await;
            NOW_PLAYING.signal(NowPlaying::stopped(shuffle));
            None
        }
    }
}

async fn shuffle_track(
    requests: &mut RequestSender,
    replies: &mut ReplyReceiver,
    path: &mut [u8; FILE_PATH_MAX_LEN],
    path_len: &mut usize,
) -> Option<u16> {
    requests.send(SdPlaybackRequest::ShuffleNext);
    if let SdPlaybackReply::Track {
        path: next,
        path_len: len,
    } = replies.receive().await
    {
        *path = next;
        *path_len = len;
        open_track(requests, replies, next, len, true).await
    } else {
        NOW_PLAYING.signal(NowPlaying::stopped(true));
        None
    }
}

pub async fn run(
    mut requests: RequestSender,
    mut replies: ReplyReceiver,
    mut audio: AudioProducer,
    mut update_stats: impl FnMut(),
    mut volume: impl FnMut() -> u8,
) {
    let mut path = [0; FILE_PATH_MAX_LEN];
    path[..11].copy_from_slice(b"STARTUP.WAV");
    let mut path_len = 11;
    let mut shuffle = false;
    let mut game_voice = SfxVoice::new();
    let mut game_voices = [SfxVoice::new(); 2];
    let mut game_music = MusicPlayer::new();
    // True after game-only PCM entered the pool. Publish one end marker once
    // the voice drains so I2S stops cleanly instead of reporting an underrun.
    let mut game_stream_active = false;
    // None is stopped: no reads or retries until an explicit play command.
    let mut channels = open_track(&mut requests, &mut replies, path, path_len, shuffle).await;
    loop {
        update_stats();
        while let Ok(event) = GAME_AUDIO_EVENTS.try_receive() {
            match event {
                GameAudioEvent::StopGameAudio => {
                    game_voice = SfxVoice::new();
                    game_voices = [SfxVoice::new(); 2];
                    game_music.stop();
                }
                GameAudioEvent::CryomancerSfx(id) => game_voice.start(id),
                GameAudioEvent::FissureBladeSfx(id) => {
                    game_voice.start_from(FISSURE_BLADE_SFX_DATA, id);
                }
                GameAudioEvent::FissureBladeMusic(track) => {
                    game_music.start_from(
                        FISSURE_BLADE_MUSIC_DATA,
                        FISSURE_BLADE_SFX_DATA,
                        track,
                        7,
                    );
                }
                GameAudioEvent::HotWaxSfx(id) => game_voice.start_from(HOT_WAX_SFX_DATA, id),
                GameAudioEvent::HotWaxMusic(track) => {
                    game_music.start_from(HOT_WAX_MUSIC_DATA, HOT_WAX_SFX_DATA, track, 8);
                }
                GameAudioEvent::JustOneBossSfx(id) => {
                    game_voice.start_from(JUST_ONE_BOSS_SFX_DATA, id);
                }
                GameAudioEvent::JustOneBossMusic(track) => {
                    game_music.start_from(
                        JUST_ONE_BOSS_MUSIC_DATA,
                        JUST_ONE_BOSS_SFX_DATA,
                        track,
                        0,
                    );
                }
                GameAudioEvent::CursedFlailSfx(id) => {
                    game_voice.start_from(CURSED_FLAIL_SFX_DATA, id)
                }
                GameAudioEvent::CursedFlailMusic(track) => {
                    game_music.start_from(CURSED_FLAIL_MUSIC_DATA, CURSED_FLAIL_SFX_DATA, track, 0);
                }
                GameAudioEvent::PicoZeldaSfx(id) => game_voice.start_from(PICOZELDA_SFX_DATA, id),
                GameAudioEvent::BloodMoonSfx(id) => {
                    start_game_sfx(&mut game_voices, BLOOD_MOON_SFX_DATA, id)
                }
                GameAudioEvent::BloodMoonMusic(track) => {
                    game_music.start_from(BLOOD_MOON_MUSIC_DATA, BLOOD_MOON_SFX_DATA, track, 0);
                }
                GameAudioEvent::CryomancerMusic {
                    track,
                    fade: _,
                    mask,
                } => {
                    game_music.start(track, mask);
                }
            }
        }

        if channels.is_none()
            && (game_voice.is_active()
                || game_voices.iter().any(SfxVoice::is_active)
                || game_music.is_active())
        {
            let mut slot = audio.acquire().await;
            let chunk = slot.chunk_mut();
            chunk.generation = AUDIO_GENERATION.load(Ordering::Acquire);
            chunk.frames = chunk.data.len();
            chunk.data.fill(0);
            game_voice.mix_into(&mut chunk.data, volume());
            for voice in &mut game_voices {
                voice.mix_into(&mut chunk.data, volume());
            }
            game_music.mix_into(&mut chunk.data, volume());
            audio.publish(slot);
            game_stream_active = true;
            continue;
        }
        if channels.is_none() && game_stream_active {
            let mut slot = audio.acquire().await;
            *slot.chunk_mut() = AudioChunk::end();
            audio.publish(slot);
            game_stream_active = false;
            continue;
        }

        let command = if channels.is_none() {
            match embassy_futures::select::select(
                PLAYBACK_CONTROL.wait(),
                GAME_AUDIO_EVENTS.receive(),
            )
            .await
            {
                embassy_futures::select::Either::First(command) => Some(command),
                embassy_futures::select::Either::Second(event) => {
                    match event {
                        GameAudioEvent::StopGameAudio => {
                            game_voice = SfxVoice::new();
                            game_voices = [SfxVoice::new(); 2];
                            game_music.stop();
                        }
                        GameAudioEvent::CryomancerSfx(id) => game_voice.start(id),
                        GameAudioEvent::FissureBladeSfx(id) => {
                            game_voice.start_from(FISSURE_BLADE_SFX_DATA, id);
                        }
                        GameAudioEvent::FissureBladeMusic(track) => {
                            game_music.start_from(
                                FISSURE_BLADE_MUSIC_DATA,
                                FISSURE_BLADE_SFX_DATA,
                                track,
                                7,
                            );
                        }
                        GameAudioEvent::HotWaxSfx(id) => {
                            game_voice.start_from(HOT_WAX_SFX_DATA, id);
                        }
                        GameAudioEvent::HotWaxMusic(track) => {
                            game_music.start_from(HOT_WAX_MUSIC_DATA, HOT_WAX_SFX_DATA, track, 8);
                        }
                        GameAudioEvent::JustOneBossSfx(id) => {
                            game_voice.start_from(JUST_ONE_BOSS_SFX_DATA, id);
                        }
                        GameAudioEvent::JustOneBossMusic(track) => {
                            game_music.start_from(
                                JUST_ONE_BOSS_MUSIC_DATA,
                                JUST_ONE_BOSS_SFX_DATA,
                                track,
                                0,
                            );
                        }
                        GameAudioEvent::CursedFlailSfx(id) => {
                            game_voice.start_from(CURSED_FLAIL_SFX_DATA, id)
                        }
                        GameAudioEvent::CursedFlailMusic(track) => {
                            game_music.start_from(
                                CURSED_FLAIL_MUSIC_DATA,
                                CURSED_FLAIL_SFX_DATA,
                                track,
                                0,
                            );
                        }
                        GameAudioEvent::PicoZeldaSfx(id) => {
                            game_voice.start_from(PICOZELDA_SFX_DATA, id)
                        }
                        GameAudioEvent::BloodMoonSfx(id) => {
                            start_game_sfx(&mut game_voices, BLOOD_MOON_SFX_DATA, id)
                        }
                        GameAudioEvent::BloodMoonMusic(track) => {
                            game_music.start_from(
                                BLOOD_MOON_MUSIC_DATA,
                                BLOOD_MOON_SFX_DATA,
                                track,
                                0,
                            );
                        }
                        GameAudioEvent::CryomancerMusic {
                            track,
                            fade: _,
                            mask,
                        } => {
                            game_music.start(track, mask);
                        }
                    }
                    None
                }
            }
        } else {
            PLAYBACK_CONTROL.try_take()
        };
        if let Some(command) = command {
            if !matches!(command, PlaybackCommand::SetShuffle(_)) {
                // Any chunk already published for the old generation is left
                // for the consumer's own generation check to discard (see
                // audio.rs) rather than actively drained here: draining would
                // need this side to also consume from `ready`, which would
                // make AudioConsumer's ready-ring multi-consumer.
                AUDIO_GENERATION.fetch_add(1, Ordering::AcqRel);
            }
            match command {
                PlaybackCommand::Play {
                    path: next,
                    path_len: len,
                    shuffle: next_shuffle,
                } => {
                    if channels.take().is_some() {
                        close_file(&mut requests, &mut replies).await;
                    }
                    path = next;
                    path_len = len;
                    shuffle = next_shuffle;
                    channels =
                        open_track(&mut requests, &mut replies, path, path_len, shuffle).await;
                }
                PlaybackCommand::Stop => {
                    if channels.take().is_some() {
                        close_file(&mut requests, &mut replies).await;
                    }
                    NOW_PLAYING.signal(NowPlaying::stopped(shuffle));
                }
                PlaybackCommand::SetShuffle(value) => {
                    shuffle = value;
                    NOW_PLAYING.signal(if channels.is_some() {
                        playing(&path, path_len, shuffle)
                    } else {
                        NowPlaying::stopped(shuffle)
                    });
                }
                PlaybackCommand::ShuffleNext => {
                    if channels.take().is_some() {
                        close_file(&mut requests, &mut replies).await;
                    }
                    shuffle = true;
                    channels =
                        shuffle_track(&mut requests, &mut replies, &mut path, &mut path_len).await;
                }
            }
            continue;
        }

        let Some(channels_count) = channels else {
            continue;
        };
        requests.send(SdPlaybackRequest::Read);
        match replies.receive().await {
            SdPlaybackReply::Data { bytes, end, data }
                if bytes <= data.len()
                    && bytes % (channels_count as usize * 2) == 0
                    && (bytes > 0 || end) =>
            {
                if bytes > 0 {
                    let mut slot = audio.acquire().await;
                    let chunk = slot.chunk_mut();
                    chunk.generation = AUDIO_GENERATION.load(Ordering::Acquire);
                    let level = volume();
                    let used = supren_core::audio_codec::pcm_to_words(
                        &data[..bytes],
                        channels_count,
                        level,
                        &mut chunk.data,
                    )
                    .expect("validated PCM format");
                    chunk.frames = used / (channels_count as usize * 2);
                    game_voice.mix_into(&mut chunk.data[..chunk.frames], level);
                    for voice in &mut game_voices {
                        voice.mix_into(&mut chunk.data[..chunk.frames], level);
                    }
                    audio.publish(slot);
                }
                if end {
                    finish_track(&mut requests, &mut replies, &mut audio, shuffle).await;
                    channels = if shuffle {
                        shuffle_track(&mut requests, &mut replies, &mut path, &mut path_len).await
                    } else {
                        None
                    };
                }
            }
            _ => {
                // Read/open errors never trigger reads against a closed file.
                finish_track(&mut requests, &mut replies, &mut audio, shuffle).await;
                channels = None;
            }
        }
    }
}
