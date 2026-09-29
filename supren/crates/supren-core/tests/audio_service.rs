/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Compile the real hardware-independent firmware service/client on the host.
#![allow(dead_code)]
#[path = "../../../src/tasks/audio_client.rs"]
mod audio_client;
#[path = "../../../src/tasks/file_ops.rs"]
mod file_ops;
#[path = "../../../src/tasks/game_audio.rs"]
mod game_audio;
#[path = "../../../src/tasks/playback.rs"]
mod playback;
#[path = "../../../src/tasks/sd_service.rs"]
mod sd_service;

use file_ops::*;
use playback::*;
use sd_service::*;
use std::future::Future;
use std::pin::{Pin, pin};
use std::task::{Context, Poll, Waker};
use supren_core::playback::PlaybackStatus;
use supren_protocol::file_ops::FILE_PATH_MAX_LEN;
use supren_protocol::messages::ErrorCode;

fn poll<F: Future>(future: Pin<&mut F>) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(Waker::noop()))
}
fn pending<F: Future>(future: Pin<&mut F>) {
    assert!(poll(future).is_pending());
}
fn reply(replies: &mut ReplySender, reply: SdPlaybackReply) {
    assert!(replies.try_send(reply).is_ok());
}
fn request(requests: &mut RequestReceiver) -> SdPlaybackRequest {
    requests.try_receive().expect("request expected")
}
fn play() {
    let mut path = [0; FILE_PATH_MAX_LEN];
    path[..8].copy_from_slice(b"GOOD.WAV");
    PLAYBACK_CONTROL.signal(PlaybackCommand::Play {
        path,
        path_len: 8,
        shuffle: false,
    });
}
fn stopped() {
    assert!(matches!(
        NOW_PLAYING.try_take().expect("status expected").status,
        PlaybackStatus::Stopped
    ));
}

#[test]
fn unavailable_sd_and_playback_failures_reply_then_wait_for_user() {
    let ((mut requests_tx, mut requests_rx), (mut replies_tx, mut replies_rx)) =
        split_playback_channels();
    let path = [0; FILE_PATH_MAX_LEN];
    for request in [
        FileOpRequest::List {
            path,
            path_len: 0,
            start_index: 0,
        },
        FileOpRequest::Delete { path, path_len: 0 },
        FileOpRequest::Mkdir { path, path_len: 0 },
        FileOpRequest::Rename {
            old_path: path,
            old_path_len: 0,
            new_path: path,
            new_path_len: 0,
        },
    ] {
        assert!(
            FILE_OP_QUEUE
                .try_send(FileOpCall { id: 42, request })
                .is_ok()
        );
        assert!(
            poll(pin!(reject_unavailable_request(
                &mut requests_rx,
                &mut replies_tx
            )))
            .is_ready()
        );
        assert!(matches!(
            FILE_OP_REPLY.try_take(),
            Some(FileOpResponse {
                id: 42,
                reply: FileOpReply::Err(ErrorCode::StorageFailed)
            })
        ));
    }
    // Cancel A while SD owns it, then deliver A's late reply while B waits.
    let old_id = {
        let mut old = pin!(request_file_op(FileOpRequest::Delete { path, path_len: 0 }));
        pending(old.as_mut());
        FILE_OP_QUEUE.try_receive().unwrap().id
    };
    let mut next = pin!(request_file_op(FileOpRequest::Mkdir { path, path_len: 0 }));
    pending(next.as_mut());
    let next_id = FILE_OP_QUEUE.try_receive().unwrap().id;
    assert_ne!(old_id, next_id);
    FILE_OP_REPLY.signal(FileOpResponse {
        id: old_id,
        reply: FileOpReply::Ok,
    });
    pending(next.as_mut());
    FILE_OP_REPLY.signal(FileOpResponse {
        id: next_id,
        reply: FileOpReply::Err(ErrorCode::StorageFailed),
    });
    assert!(matches!(
        poll(next.as_mut()),
        Poll::Ready(FileOpReply::Err(ErrorCode::StorageFailed))
    ));

    assert!(MUSIC_LIST_QUEUE.try_send(()).is_ok());
    assert!(
        poll(pin!(reject_unavailable_request(
            &mut requests_rx,
            &mut replies_tx
        )))
        .is_ready()
    );
    assert!(matches!(
        MUSIC_LIST_REPLY.try_take(),
        Some(FileOpReply::Err(ErrorCode::StorageFailed))
    ));
    for (request, closing) in [
        (SdPlaybackRequest::Open { path, path_len: 0 }, false),
        (SdPlaybackRequest::Read, false),
        (SdPlaybackRequest::ShuffleNext, false),
        (SdPlaybackRequest::Close, true),
    ] {
        assert!(requests_tx.try_send(request).is_ok());
        assert!(
            poll(pin!(reject_unavailable_request(
                &mut requests_rx,
                &mut replies_tx
            )))
            .is_ready()
        );
        let reply = replies_rx.try_receive().unwrap();
        assert!(if closing {
            matches!(reply, SdPlaybackReply::Complete)
        } else {
            matches!(reply, SdPlaybackReply::Failed)
        });
    }

    let (audio_producer, mut audio_consumer) = audio_client::split_audio_pool();
    let mut client = pin!(audio_client::run(
        requests_tx,
        replies_rx,
        audio_producer,
        || {},
        || 100
    ));
    pending(client.as_mut());
    assert!(matches!(
        request(&mut requests_rx),
        SdPlaybackRequest::Open { .. }
    ));
    reply(&mut replies_tx, SdPlaybackReply::Failed);
    pending(client.as_mut());
    assert!(matches!(
        request(&mut requests_rx),
        SdPlaybackRequest::Close
    ));
    reply(&mut replies_tx, SdPlaybackReply::Complete);
    pending(client.as_mut());
    stopped();
    for _ in 0..5 {
        pending(client.as_mut());
        assert!(requests_rx.try_receive().is_none());
    }
    PLAYBACK_CONTROL.signal(PlaybackCommand::SetShuffle(true));
    pending(client.as_mut());
    stopped();
    assert!(requests_rx.try_receive().is_none());

    // A new play command recovers from failed startup; a later read error stops once.
    play();
    pending(client.as_mut());
    assert!(matches!(
        request(&mut requests_rx),
        SdPlaybackRequest::Open { .. }
    ));
    reply(&mut replies_tx, SdPlaybackReply::Opened { channels: 1 });
    pending(client.as_mut());
    assert!(matches!(
        NOW_PLAYING.try_take().unwrap().status,
        PlaybackStatus::Playing
    ));
    assert!(matches!(request(&mut requests_rx), SdPlaybackRequest::Read));
    reply(&mut replies_tx, SdPlaybackReply::Failed);
    pending(client.as_mut());
    assert!(matches!(
        request(&mut requests_rx),
        SdPlaybackRequest::Close
    ));
    reply(&mut replies_tx, SdPlaybackReply::Complete);
    pending(client.as_mut());
    let end_marker = audio_consumer.try_receive().unwrap();
    assert_eq!(end_marker.get().frames, 0);
    audio_consumer.release(end_marker);
    stopped();
    pending(client.as_mut());
    assert!(requests_rx.try_receive().is_none());

    // Last PCM reply precedes exactly one end marker; no extra read beyond EOF.
    play();
    pending(client.as_mut());
    assert!(matches!(
        request(&mut requests_rx),
        SdPlaybackRequest::Open { .. }
    ));
    reply(&mut replies_tx, SdPlaybackReply::Opened { channels: 1 });
    pending(client.as_mut());
    assert!(matches!(request(&mut requests_rx), SdPlaybackRequest::Read));
    let mut data = PcmBytes([0; AUDIO_READ_BYTES]);
    data.0[..4].copy_from_slice(&[1, 0, 2, 0]);
    reply(
        &mut replies_tx,
        SdPlaybackReply::Data {
            bytes: 4,
            end: true,
            data,
        },
    );
    pending(client.as_mut());
    let chunk = audio_consumer.try_receive().unwrap();
    assert_eq!(chunk.get().frames, 2);
    assert_eq!(&chunk.get().data[..2], &[0x0001_0001, 0x0002_0002]);
    audio_consumer.release(chunk);
    assert!(matches!(
        request(&mut requests_rx),
        SdPlaybackRequest::Close
    ));
    reply(&mut replies_tx, SdPlaybackReply::Complete);
    pending(client.as_mut());
    let end_marker = audio_consumer.try_receive().unwrap();
    assert_eq!(end_marker.get().frames, 0);
    audio_consumer.release(end_marker);
    stopped();
    pending(client.as_mut());
    assert!(requests_rx.try_receive().is_none());
    assert!(audio_consumer.try_receive().is_none());

    // Empty music directory leaves shuffle stopped rather than reading closed file.
    PLAYBACK_CONTROL.signal(PlaybackCommand::ShuffleNext);
    pending(client.as_mut());
    assert!(matches!(
        request(&mut requests_rx),
        SdPlaybackRequest::ShuffleNext
    ));
    reply(&mut replies_tx, SdPlaybackReply::Failed);
    pending(client.as_mut());
    stopped();
    assert!(requests_rx.try_receive().is_none());
    // Stop bumps the generation once the in-flight SD exchange completes;
    // a chunk already published for the old generation is left in place
    // (not actively drained — see audio_client::run's comment) for the
    // real consumer's own generation check to discard.
    play();
    pending(client.as_mut());
    assert!(matches!(
        request(&mut requests_rx),
        SdPlaybackRequest::Open { .. }
    ));
    reply(&mut replies_tx, SdPlaybackReply::Opened { channels: 1 });
    pending(client.as_mut());
    assert!(matches!(request(&mut requests_rx), SdPlaybackRequest::Read));
    let generation = audio_client::AUDIO_GENERATION.load(core::sync::atomic::Ordering::Acquire);
    PLAYBACK_CONTROL.signal(PlaybackCommand::Stop);
    reply(
        &mut replies_tx,
        SdPlaybackReply::Data {
            bytes: 4,
            end: false,
            data,
        },
    );
    pending(client.as_mut());
    assert!(matches!(
        request(&mut requests_rx),
        SdPlaybackRequest::Close
    ));
    let stale = audio_consumer
        .try_receive()
        .expect("chunk published before Stop bumped the generation");
    assert_eq!(stale.get().generation, generation);
    audio_consumer.release(stale);
    assert_ne!(
        generation,
        audio_client::AUDIO_GENERATION.load(core::sync::atomic::Ordering::Acquire)
    );
    reply(&mut replies_tx, SdPlaybackReply::Complete);
    pending(client.as_mut());
    stopped();
    assert!(audio_consumer.try_receive().is_none());
    assert!(requests_rx.try_receive().is_none());
}
