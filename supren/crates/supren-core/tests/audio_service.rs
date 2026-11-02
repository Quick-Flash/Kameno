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
/// What the client wrote: played words, drains, stops. `room` words fit
/// before `space` waits forever.
#[derive(Default)]
struct OutLog {
    words: Vec<u32>,
    drains: usize,
    stops: usize,
}
struct FakeOut {
    log: std::rc::Rc<std::cell::RefCell<OutLog>>,
    scratch: Vec<u32>,
    room: usize,
}
impl audio_client::PcmOut for FakeOut {
    async fn space(&mut self) -> &mut [u32] {
        if self.room == 0 {
            std::future::pending::<()>().await;
        }
        let words = self.room.min(self.scratch.len());
        &mut self.scratch[..words]
    }
    fn commit(&mut self, words: usize) {
        self.room -= words;
        self.log
            .borrow_mut()
            .words
            .extend_from_slice(&self.scratch[..words]);
    }
    async fn drain(&mut self) {
        self.log.borrow_mut().drains += 1;
    }
    async fn stop(&mut self) {
        self.log.borrow_mut().stops += 1;
    }
}

fn stopped() {
    assert!(matches!(
        NOW_PLAYING.try_take().expect("status expected").status,
        PlaybackStatus::Stopped
    ));
}

#[test]
fn unavailable_sd_and_playback_failures_reply_then_wait_for_user() {
    // Two listings coexist without copies. Resetting stale USB reply returns
    // only its slot, leaving Music data intact during reuse.
    let entry = |index: u16, marker: u8| FileEntryData {
        index,
        is_dir: index % 2 == 0,
        size: u32::from(index) * 4096,
        name: [marker; FILE_NAME_MAX_LEN],
        name_len: FILE_NAME_MAX_LEN as u8,
    };
    let mut usb_entries = FileEntries::acquire().unwrap();
    let mut music_entries = FileEntries::acquire().unwrap();
    assert!(FileEntries::acquire().is_none());
    for index in 0..supren_protocol::file_ops::FILE_LIST_PAGE_MAX {
        usb_entries.push(entry(index as u16, b'U')).ok().unwrap();
        music_entries.push(entry(index as u16, b'M')).ok().unwrap();
    }
    assert!(usb_entries.push(entry(33, b'X')).is_err());
    FILE_OP_REPLY.signal(FileOpResponse {
        id: 99,
        reply: FileOpReply::List {
            entries: usb_entries,
            has_more: true,
            next_start_index: 32,
        },
    });
    UI_LIST_REPLY.signal(FileOpReply::List {
        entries: music_entries,
        has_more: false,
        next_start_index: 32,
    });
    assert!(FileEntries::acquire().is_none());
    FILE_OP_REPLY.reset();
    let mut next_entries = FileEntries::acquire().unwrap();
    assert_eq!(next_entries.len(), 0);
    next_entries.push(entry(77, b'N')).ok().unwrap();
    let FileOpReply::List {
        entries: music_entries,
        ..
    } = UI_LIST_REPLY.try_take().unwrap()
    else {
        panic!("missing Music list")
    };
    for (index, entry) in music_entries.as_slice().iter().enumerate() {
        assert_eq!(entry.index, index as u16);
        assert_eq!(entry.size, index as u32 * 4096);
        assert_eq!(entry.name, [b'M'; FILE_NAME_MAX_LEN]);
    }
    drop(music_entries);
    FILE_OP_REPLY.signal(FileOpResponse {
        id: 100,
        reply: FileOpReply::List {
            entries: next_entries,
            has_more: false,
            next_start_index: 78,
        },
    });
    let mut consumer = Box::pin(async {
        let response = FILE_OP_REPLY.wait().await;
        let FileOpReply::List { entries, .. } = &response.reply else {
            panic!("missing USB list")
        };
        assert_eq!(entries.as_slice()[0].name, [b'N'; FILE_NAME_MAX_LEN]);
        std::future::pending::<()>().await;
        drop(response);
    });
    pending(consumer.as_mut());
    let other = FileEntries::acquire().unwrap();
    assert!(FileEntries::acquire().is_none());
    drop(consumer);
    let recovered = FileEntries::acquire().unwrap();
    assert_eq!(recovered.len(), 0);
    drop((other, recovered));
    assert!(core::mem::size_of::<FileOpReply>() < 64);

    // Clearing stale values must retain current dispatcher's registered waker.
    struct CountWake(std::sync::atomic::AtomicUsize);
    impl std::task::Wake for CountWake {
        fn wake(self: std::sync::Arc<Self>) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }
    let wake = std::sync::Arc::new(CountWake(std::sync::atomic::AtomicUsize::new(0)));
    let waker = Waker::from(wake.clone());
    let mut waiting = Box::pin(FILE_OP_REPLY.wait());
    assert!(
        waiting
            .as_mut()
            .poll(&mut Context::from_waker(&waker))
            .is_pending()
    );
    FILE_OP_REPLY.reset();
    FILE_OP_REPLY.signal(FileOpResponse {
        id: 101,
        reply: FileOpReply::Ok,
    });
    assert_eq!(wake.0.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert!(poll(waiting.as_mut()).is_ready());
    drop(waiting);

    // Lease prevents overlapping reads; dropping rejected replies restores it.
    let mut pcm = PcmBuffer::acquire().unwrap();
    assert!(PcmBuffer::acquire().is_none());
    assert_eq!(pcm.bytes().as_ptr() as usize % 4, 0);
    pcm.bytes_mut().fill(0x5a);
    let address = pcm.bytes().as_ptr();
    drop(SdPlaybackReply::Data {
        bytes: AUDIO_READ_BYTES,
        end: false,
        data: pcm,
    });
    let pcm = PcmBuffer::acquire().unwrap();
    assert_eq!(pcm.bytes().as_ptr(), address);
    assert!(pcm.bytes().iter().all(|&byte| byte == 0x5a));
    drop(pcm);
    assert!(core::mem::size_of::<SdPlaybackReply>() < AUDIO_READ_BYTES / 4);

    let ((mut requests_tx, mut requests_rx), (mut replies_tx, mut replies_rx)) =
        split_playback_channels();
    replies_tx.try_send(SdPlaybackReply::Complete).ok().unwrap();
    let rejected = replies_tx.try_send(SdPlaybackReply::Data {
        bytes: 0,
        end: true,
        data: PcmBuffer::acquire().unwrap(),
    });
    assert!(rejected.is_err());
    assert!(PcmBuffer::acquire().is_none());
    drop(rejected);
    assert!(PcmBuffer::acquire().is_some());
    assert!(matches!(
        replies_rx.try_receive(),
        Some(SdPlaybackReply::Complete)
    ));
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

    assert!(
        UI_LIST_QUEUE
            .try_send((supren_core::ui::ListFolder::Music, 0))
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
        UI_LIST_REPLY.try_take(),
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

    let log = std::rc::Rc::new(std::cell::RefCell::new(OutLog::default()));
    // Two reads' worth of mono frames fit; the third waits.
    let out = FakeOut {
        log: log.clone(),
        scratch: vec![0; 4096],
        room: 2 + 2 + 2 + AUDIO_READ_BYTES,
    };
    let mut client = Box::pin(audio_client::run(
        requests_tx,
        replies_rx,
        out,
        || {},
        || 100,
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
    reply(
        &mut replies_tx,
        SdPlaybackReply::Opened {
            channels: 1,
            length_secs: 0,
        },
    );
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
    assert_eq!(log.borrow().drains, 1);
    stopped();
    pending(client.as_mut());
    assert!(requests_rx.try_receive().is_none());

    // Last PCM reply precedes exactly one drain; no extra read beyond EOF.
    play();
    pending(client.as_mut());
    assert!(matches!(
        request(&mut requests_rx),
        SdPlaybackRequest::Open { .. }
    ));
    reply(
        &mut replies_tx,
        SdPlaybackReply::Opened {
            channels: 1,
            length_secs: 0,
        },
    );
    pending(client.as_mut());
    assert!(matches!(request(&mut requests_rx), SdPlaybackRequest::Read));
    let mut data = PcmBuffer::acquire().unwrap();
    data.bytes_mut()[..4].copy_from_slice(&[1, 0, 2, 0]);
    reply(
        &mut replies_tx,
        SdPlaybackReply::Data {
            bytes: 4,
            end: true,
            data,
        },
    );
    pending(client.as_mut());
    assert_eq!(log.borrow().words, [0x0001_0001, 0x0002_0002]);
    assert!(matches!(
        request(&mut requests_rx),
        SdPlaybackRequest::Close
    ));
    assert_eq!(log.borrow().drains, 1);
    reply(&mut replies_tx, SdPlaybackReply::Complete);
    pending(client.as_mut());
    assert_eq!(log.borrow().drains, 2);
    stopped();
    pending(client.as_mut());
    assert!(requests_rx.try_receive().is_none());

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
    // Stop cuts off queued audio once the in-flight SD exchange completes;
    // the block that exchange returned is still written first.
    play();
    pending(client.as_mut());
    assert!(matches!(
        request(&mut requests_rx),
        SdPlaybackRequest::Open { .. }
    ));
    reply(
        &mut replies_tx,
        SdPlaybackReply::Opened {
            channels: 1,
            length_secs: 0,
        },
    );
    pending(client.as_mut());
    assert!(matches!(request(&mut requests_rx), SdPlaybackRequest::Read));
    let stops = log.borrow().stops;
    PLAYBACK_CONTROL.signal(PlaybackCommand::Stop);
    let mut data = PcmBuffer::acquire().unwrap();
    data.bytes_mut()[..4].copy_from_slice(&[1, 0, 2, 0]);
    reply(
        &mut replies_tx,
        SdPlaybackReply::Data {
            bytes: 4,
            end: false,
            data,
        },
    );
    pending(client.as_mut());
    assert_eq!(log.borrow().words.len(), 4);
    assert_eq!(log.borrow().stops, stops + 1);
    // Stop pauses: the file stays open and nothing is read.
    stopped();
    assert!(requests_rx.try_receive().is_none());
    // Resume reads on from the same file, without reopening it.
    PLAYBACK_CONTROL.signal(PlaybackCommand::Resume);
    pending(client.as_mut());
    assert!(matches!(
        NOW_PLAYING.try_take().expect("status expected").status,
        PlaybackStatus::Playing
    ));
    assert!(matches!(request(&mut requests_rx), SdPlaybackRequest::Read));
    PLAYBACK_CONTROL.signal(PlaybackCommand::Stop);
    reply(
        &mut replies_tx,
        SdPlaybackReply::Data {
            bytes: 4,
            end: false,
            data: PcmBuffer::acquire().unwrap(),
        },
    );
    pending(client.as_mut());
    stopped();
    assert!(requests_rx.try_receive().is_none());
    // Playing something else closes the paused file first.
    play();
    pending(client.as_mut());
    assert!(matches!(
        request(&mut requests_rx),
        SdPlaybackRequest::Close
    ));
    reply(&mut replies_tx, SdPlaybackReply::Complete);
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
    assert!(requests_rx.try_receive().is_none());
    // Fill the output, then cancel while the third PCM reply waits for room.
    // The SD buffer lease must survive backpressure and release on
    // cancellation.
    play();
    pending(client.as_mut());
    assert!(matches!(
        request(&mut requests_rx),
        SdPlaybackRequest::Open { .. }
    ));
    reply(
        &mut replies_tx,
        SdPlaybackReply::Opened {
            channels: 1,
            length_secs: 0,
        },
    );
    pending(client.as_mut());
    assert!(matches!(request(&mut requests_rx), SdPlaybackRequest::Read));
    for sample in 1..=3 {
        let mut data = PcmBuffer::acquire().unwrap();
        for frame in data.bytes_mut().chunks_exact_mut(2) {
            frame.copy_from_slice(&[sample, 0]);
        }
        reply(
            &mut replies_tx,
            SdPlaybackReply::Data {
                bytes: AUDIO_READ_BYTES,
                end: false,
                data,
            },
        );
        pending(client.as_mut());
        if sample < 3 {
            assert!(matches!(request(&mut requests_rx), SdPlaybackRequest::Read));
        }
    }
    assert!(PcmBuffer::acquire().is_none());
    assert!(requests_rx.try_receive().is_none());
    drop(client);
    assert!(PcmBuffer::acquire().is_some());
    let log = log.borrow();
    let words = &log.words[6..];
    assert_eq!(words.len(), AUDIO_READ_BYTES);
    for (sample, read) in (1..=2).zip(words.chunks(AUDIO_READ_BYTES / 2)) {
        assert!(read.iter().all(|&word| word == sample * 0x0001_0001));
    }
}
