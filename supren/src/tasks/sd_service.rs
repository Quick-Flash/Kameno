/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SD request channels and hardware-independent unavailable-card replies.

use super::file_ops::{
    FILE_OP_QUEUE, FILE_OP_REPLY, FileOpReply, MUSIC_LIST_QUEUE, MUSIC_LIST_REPLY,
};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use supren_protocol::file_ops::FILE_PATH_MAX_LEN;
use supren_protocol::messages::ErrorCode;

// 1 SD sector. WAV data isn't sector-aligned on disk (44-byte header), and
// since any multiple of 512 preserves that misalignment's offset residue,
// going bigger here (e.g. 1024) makes every read span 3 physical sectors
// instead of 2 - more command/token-wait handshakes per read, not fewer,
// which regressed both switch latency and playback smoothness with no CPU
// win. Revisit only after WAV assets are aligned with tools/align_wav.py,
// which removes the misalignment this constant can't work around alone.
pub const AUDIO_READ_BYTES: usize = 512;

pub enum SdPlaybackRequest {
    Open {
        path: [u8; FILE_PATH_MAX_LEN],
        path_len: usize,
    },
    Read,
    Close,
    ShuffleNext,
}

// Fixed channel storage, no heap. PCM payload is intentionally larger than control replies.
#[allow(clippy::large_enum_variant)]
pub enum SdPlaybackReply {
    Opened {
        channels: u16,
    },
    Data {
        bytes: usize,
        end: bool,
        data: [u8; AUDIO_READ_BYTES],
    },
    Complete,
    Failed,
    Track {
        path: [u8; FILE_PATH_MAX_LEN],
        path_len: usize,
    },
}

pub static PLAYBACK_REQUESTS: Channel<CriticalSectionRawMutex, SdPlaybackRequest, 1> =
    Channel::new();
pub static PLAYBACK_REPLIES: Channel<CriticalSectionRawMutex, SdPlaybackReply, 1> = Channel::new();

/// Answer one request even when card initialization or mounting failed.
pub async fn reject_unavailable_request() {
    use embassy_futures::select::{Either3, select3};
    match select3(
        FILE_OP_QUEUE.receive(),
        MUSIC_LIST_QUEUE.receive(),
        PLAYBACK_REQUESTS.receive(),
    )
    .await
    {
        Either3::First(_) => FILE_OP_REPLY.signal(FileOpReply::Err(ErrorCode::StorageFailed)),
        Either3::Second(()) => MUSIC_LIST_REPLY.signal(FileOpReply::Err(ErrorCode::StorageFailed)),
        Either3::Third(request) => {
            PLAYBACK_REPLIES
                .send(match request {
                    SdPlaybackRequest::Close => SdPlaybackReply::Complete,
                    _ => SdPlaybackReply::Failed,
                })
                .await
        }
    }
}
