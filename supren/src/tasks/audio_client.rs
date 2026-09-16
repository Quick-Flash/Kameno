/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Playback control and PCM production, independent of I2S hardware.

use super::playback::{NOW_PLAYING, NowPlaying, PLAYBACK_CONTROL, PlaybackCommand};
use super::sd_service::{ReplyReceiver, RequestSender, SdPlaybackReply, SdPlaybackRequest};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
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

pub static AUDIO_QUEUE: Channel<CriticalSectionRawMutex, AudioChunk, 1> = Channel::new();

async fn close_file(requests: &mut RequestSender, replies: &mut ReplyReceiver) {
    requests.send(SdPlaybackRequest::Close);
    let _ = replies.receive().await;
}

async fn finish_track(requests: &mut RequestSender, replies: &mut ReplyReceiver, shuffle: bool) {
    close_file(requests, replies).await;
    AUDIO_QUEUE.send(AudioChunk::end()).await;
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
    mut update_stats: impl FnMut(),
    mut volume: impl FnMut() -> u8,
) {
    let mut path = [0; FILE_PATH_MAX_LEN];
    path[..11].copy_from_slice(b"STARTUP.WAV");
    let mut path_len = 11;
    let mut shuffle = false;
    // None is stopped: no reads or retries until an explicit play command.
    let mut channels = open_track(&mut requests, &mut replies, path, path_len, shuffle).await;
    loop {
        update_stats();
        let command = if channels.is_none() {
            Some(PLAYBACK_CONTROL.wait().await)
        } else {
            PLAYBACK_CONTROL.try_take()
        };
        if let Some(command) = command {
            if !matches!(command, PlaybackCommand::SetShuffle(_)) {
                AUDIO_GENERATION.fetch_add(1, Ordering::AcqRel);
                AUDIO_QUEUE.clear();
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
                    let mut chunk = AudioChunk::end();
                    let used = supren_core::audio_codec::pcm_to_words(
                        &data[..bytes],
                        channels_count,
                        volume(),
                        &mut chunk.data,
                    )
                    .expect("validated PCM format");
                    chunk.frames = used / (channels_count as usize * 2);
                    AUDIO_QUEUE.send(chunk).await;
                }
                if end {
                    finish_track(&mut requests, &mut replies, shuffle).await;
                    channels = if shuffle {
                        shuffle_track(&mut requests, &mut replies, &mut path, &mut path_len).await
                    } else {
                        None
                    };
                }
            }
            _ => {
                // Read/open errors never trigger reads against a closed file.
                finish_track(&mut requests, &mut replies, shuffle).await;
                channels = None;
            }
        }
    }
}
