/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Playback control and PCM production, independent of I2S hardware.

use super::game_audio::GAME_AUDIO_EVENTS;
use core::sync::atomic::Ordering;

use super::playback::{
    NOW_PLAYING, NowPlaying, PLAYBACK_CONTROL, PlaybackCommand, TRACK_FRAMES, TRACK_LENGTH_S,
};
use super::sd_service::{ReplyReceiver, RequestSender, SdPlaybackReply, SdPlaybackRequest};
use supren_games::audio::GameAudioPlayer;
use supren_protocol::file_ops::FILE_PATH_MAX_LEN;

/// Where PCM goes: on hardware, the I2S DMA ring, written just ahead of the
/// DMA. There is no queue in between, so the whole ring is slack against
/// this task being late.
pub trait PcmOut {
    /// Free stereo words ahead of the writer, up to the ring's end; waits
    /// while too few are free. Detects and recovers underruns.
    async fn space(&mut self) -> &mut [u32];
    /// Queues the first `words` of [`PcmOut::space`] for playback; output
    /// starts once enough is queued.
    fn commit(&mut self, words: usize);
    /// Plays out everything queued, then stops.
    async fn drain(&mut self);
    /// Stops at once, dropping everything queued.
    async fn stop(&mut self);
}

/// Converts `bytes` of PCM straight into `out`, mixing game audio over it.
async fn write_pcm(
    out: &mut impl PcmOut,
    game_audio: &mut GameAudioPlayer,
    bytes: &[u8],
    channels: u16,
    level: u8,
) {
    let width = channels as usize * 2;
    let mut rest = bytes;
    while !rest.is_empty() {
        let space = {
            // Long waits here are good: the ring is full.
            task_runtime::perf_span!("audio_ring_wait");
            out.space().await
        };
        let used = supren_core::audio_codec::pcm_to_words(rest, channels, level, space)
            .expect("validated PCM format");
        let frames = used / width;
        game_audio.mix_over_sd(&mut space[..frames], level);
        out.commit(frames);
        rest = &rest[used..];
    }
}

async fn close_file(requests: &mut RequestSender, replies: &mut ReplyReceiver) {
    requests.send(SdPlaybackRequest::Close);
    let _ = replies.receive().await;
}

async fn finish_track(
    requests: &mut RequestSender,
    replies: &mut ReplyReceiver,
    out: &mut impl PcmOut,
    shuffle: bool,
) {
    close_file(requests, replies).await;
    out.drain().await;
    NOW_PLAYING.signal(NowPlaying::stopped(shuffle));
}

fn playing(path: &[u8; FILE_PATH_MAX_LEN], path_len: usize, shuffle: bool) -> NowPlaying {
    let name_start = path[..path_len]
        .iter()
        .rposition(|&byte| byte == b'/')
        .map_or(0, |i| i + 1);
    NowPlaying::playing(&path[name_start..path_len], shuffle)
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
    task_runtime::perf_span!("sd_open_rtt");
    match replies.receive().await {
        SdPlaybackReply::Opened {
            channels: channels @ (1 | 2),
            length_secs,
        } => {
            TRACK_LENGTH_S.store(length_secs, Ordering::Relaxed);
            TRACK_FRAMES.store(0, Ordering::Relaxed);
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
    mut out: impl PcmOut,
    mut update_stats: impl FnMut(),
    mut volume: impl FnMut() -> u8,
) {
    let mut path = [0; FILE_PATH_MAX_LEN];
    path[..11].copy_from_slice(b"STARTUP.WAV");
    let mut path_len = 11;
    let mut shuffle = false;
    // Mixer stays in final future storage across awaits. No large return-value
    // copies. Cancellation may drop MaybeUninit without running mixer Drop:
    // all voices own plain state / ROM references, enforced at compile time.
    const {
        assert!(!core::mem::needs_drop::<GameAudioPlayer>());
    }
    let mut game_audio_storage = core::mem::MaybeUninit::<GameAudioPlayer>::uninit();
    let game_audio = unsafe {
        GameAudioPlayer::init_in_place(game_audio_storage.as_mut_ptr());
        game_audio_storage.assume_init_mut()
    };
    // True after game-only PCM entered the ring. Drain once the voice ends so
    // I2S stops cleanly instead of reporting an underrun.
    let mut game_stream_active = false;
    // None is stopped: no reads or retries until an explicit play command.
    let mut channels = open_track(&mut requests, &mut replies, path, path_len, shuffle).await;
    // Stopped mid-track: the file stays open so Resume continues from here.
    let mut paused = false;
    loop {
        let active = channels.is_some() && !paused;
        update_stats();
        while let Ok(event) = GAME_AUDIO_EVENTS.try_receive() {
            game_audio.handle_event(event);
        }

        if !active && game_audio.is_active() {
            let space = out.space().await;
            space.fill(0);
            game_audio.mix_into(space, volume());
            let words = space.len();
            out.commit(words);
            game_stream_active = true;
            continue;
        }
        if !active && game_stream_active {
            out.drain().await;
            game_stream_active = false;
            continue;
        }

        let command = if !active {
            match embassy_futures::select::select(
                PLAYBACK_CONTROL.wait(),
                GAME_AUDIO_EVENTS.receive(),
            )
            .await
            {
                embassy_futures::select::Either::First(command) => Some(command),
                embassy_futures::select::Either::Second(event) => {
                    game_audio.handle_event(event);
                    None
                }
            }
        } else {
            PLAYBACK_CONTROL.try_take()
        };
        if let Some(command) = command {
            if !matches!(command, PlaybackCommand::SetShuffle(_)) {
                // Cut off what is still queued from the old stream.
                out.stop().await;
                game_stream_active = false;
            }
            if !matches!(
                command,
                PlaybackCommand::SetShuffle(_) | PlaybackCommand::Stop
            ) {
                paused = false;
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
                    paused = channels.is_some();
                    NOW_PLAYING.signal(NowPlaying::stopped(shuffle));
                }
                PlaybackCommand::Resume => {
                    if channels.is_some() {
                        NOW_PLAYING.signal(playing(&path, path_len, shuffle));
                    } else if path_len > 0 {
                        channels =
                            open_track(&mut requests, &mut replies, path, path_len, shuffle).await;
                    }
                }
                PlaybackCommand::SetShuffle(value) => {
                    shuffle = value;
                    NOW_PLAYING.signal(if channels.is_some() && !paused {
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
        let reply = {
            // Request to reply, including time queued behind file ops.
            task_runtime::perf_span!("sd_read_rtt");
            replies.receive().await
        };
        match reply {
            SdPlaybackReply::Data { bytes, end, data }
                if bytes <= data.bytes().len()
                    && bytes % (channels_count as usize * 2) == 0
                    && (bytes > 0 || end) =>
            {
                TRACK_FRAMES.fetch_add(
                    (bytes / (usize::from(channels_count) * 2)) as u32,
                    Ordering::Relaxed,
                );
                write_pcm(
                    &mut out,
                    game_audio,
                    &data.bytes()[..bytes],
                    channels_count,
                    volume(),
                )
                .await;
                if end {
                    finish_track(&mut requests, &mut replies, &mut out, shuffle).await;
                    channels = if shuffle {
                        shuffle_track(&mut requests, &mut replies, &mut path, &mut path_len).await
                    } else {
                        None
                    };
                }
            }
            _ => {
                // Read/open errors never trigger reads against a closed file.
                finish_track(&mut requests, &mut replies, &mut out, shuffle).await;
                channels = None;
            }
        }
    }
}
