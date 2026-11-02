/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SD request channels and hardware-independent unavailable-card replies.

use super::file_ops::{FILE_OP_QUEUE, FILE_OP_REPLY, FileOpReply, UI_LIST_QUEUE, UI_LIST_REPLY};
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use embassy_sync::waitqueue::AtomicWaker;
use heapless::spsc::{Consumer, Producer, Queue};
use static_cell::StaticCell;
use supren_protocol::file_ops::FILE_PATH_MAX_LEN;
use supren_protocol::messages::ErrorCode;

// 4 SD sectors per request. For sector-aligned WAV data (the GUI converter
// writes it that way; its "align WAV" tool fixes older files) each read is one
// multi-block SD command straight into `PcmBytes`, amortizing command, token
// wait, FAT seek and task round trip over 2 KB instead of 512 bytes.
// Unaligned data still plays, one cached sector at a time.
pub const AUDIO_READ_BYTES: usize = 2048;

/// Four-byte alignment preserves direct sector reads into PCM storage.
#[repr(C, align(4))]
struct PcmBytes([u8; AUDIO_READ_BYTES]);
struct PcmStorage(UnsafeCell<PcmBytes>);
// SAFETY: PCM_BUSY grants one non-cloneable PcmBuffer exclusive ownership.
// All references borrow that handle; Drop publishes release only after those
// borrows end. Acquire/release ordering transfers writes between cores.
unsafe impl Sync for PcmStorage {}
static PCM_STORAGE: PcmStorage = PcmStorage(UnsafeCell::new(PcmBytes([0; AUDIO_READ_BYTES])));
static PCM_BUSY: AtomicBool = AtomicBool::new(false);

/// Sole owner of PCM storage, moved from SD reader to audio decoder.
/// Dropping rejected replies or cancelled futures also returns ownership.
pub struct PcmBuffer {
    _private: (),
}
impl PcmBuffer {
    pub fn acquire() -> Option<Self> {
        PCM_BUSY
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .ok()
            .map(|_| Self { _private: () })
    }
    pub fn bytes(&self) -> &[u8; AUDIO_READ_BYTES] {
        // SAFETY: this handle owns storage until Drop; reference borrows self.
        unsafe { &(*PCM_STORAGE.0.get()).0 }
    }
    pub fn bytes_mut(&mut self) -> &mut [u8; AUDIO_READ_BYTES] {
        // SAFETY: exclusive handle borrow excludes concurrent reads/writes.
        unsafe { &mut (*PCM_STORAGE.0.get()).0 }
    }
}
impl Drop for PcmBuffer {
    fn drop(&mut self) {
        PCM_BUSY.store(false, Ordering::Release);
    }
}

pub enum SdPlaybackRequest {
    Open {
        path: [u8; FILE_PATH_MAX_LEN],
        path_len: usize,
    },
    Read,
    Close,
    ShuffleNext,
}

// PCM stays in aligned storage; only its ownership handle crosses ring.
pub enum SdPlaybackReply {
    Opened {
        channels: u16,
        length_secs: u32,
    },
    Data {
        bytes: usize,
        end: bool,
        data: PcmBuffer,
    },
    Complete,
    Failed,
    Track {
        path: [u8; FILE_PATH_MAX_LEN],
        path_len: usize,
    },
}

// Lock-free SPSC rings instead of embassy_sync::Channel: audio_client is the
// only requester and sd_card_task (or file_op_stub_task, mutually exclusive
// with it — see split_playback_channels) is the only responder, and the
// protocol is strictly lockstep (a side always awaits its counterpart's
// reply/request before sending its next one), so capacity-1 enqueue can
// never actually contend for space. Only the wake notification still takes
// a lock (AtomicWaker), not the request/reply payload itself.
static REQUEST_QUEUE: StaticCell<Queue<SdPlaybackRequest, 2>> = StaticCell::new();
static REQUEST_WAKER: AtomicWaker = AtomicWaker::new();
static REPLY_QUEUE: StaticCell<Queue<SdPlaybackReply, 2>> = StaticCell::new();
static REPLY_WAKER: AtomicWaker = AtomicWaker::new();

/// Should stay zero forever given the lockstep protocol; counted rather than
/// silently dropped so a broken invariant shows up in telemetry instead of
/// manifesting only as a mysterious hang on the other end.
static PLAYBACK_PROTOCOL_VIOLATIONS: AtomicU32 = AtomicU32::new(0);

#[allow(dead_code)]
pub fn playback_protocol_violations() -> u32 {
    PLAYBACK_PROTOCOL_VIOLATIONS.load(Ordering::Relaxed)
}

pub struct RequestSender(Producer<'static, SdPlaybackRequest>);
pub struct RequestReceiver(Consumer<'static, SdPlaybackRequest>);
pub struct ReplySender(Producer<'static, SdPlaybackReply>);
pub struct ReplyReceiver(Consumer<'static, SdPlaybackReply>);

impl RequestSender {
    // Same fixed-size, no-heap tradeoff as SdPlaybackReply's own
    // large_enum_variant allow: the Err payload is only the request handed
    // back for the (should-never-happen) full-queue case, never on the hot
    // path.
    #[allow(clippy::result_large_err)]
    pub fn try_send(&mut self, request: SdPlaybackRequest) -> Result<(), SdPlaybackRequest> {
        let result = self.0.enqueue(request);
        if result.is_ok() {
            REQUEST_WAKER.wake();
        }
        result
    }

    /// Never actually blocks in correct operation — see the lockstep note
    /// above — but a full queue is loud rather than silently dropped, since
    /// the other side would otherwise hang awaiting a request that never
    /// arrives.
    pub fn send(&mut self, request: SdPlaybackRequest) {
        if self.try_send(request).is_err() {
            PLAYBACK_PROTOCOL_VIOLATIONS.fetch_add(1, Ordering::Relaxed);
        }
    }
}

impl RequestReceiver {
    pub fn try_receive(&mut self) -> Option<SdPlaybackRequest> {
        self.0.dequeue()
    }

    pub async fn receive(&mut self) -> SdPlaybackRequest {
        core::future::poll_fn(|cx| {
            if let Some(request) = self.try_receive() {
                return core::task::Poll::Ready(request);
            }
            REQUEST_WAKER.register(cx.waker());
            match self.try_receive() {
                Some(request) => core::task::Poll::Ready(request),
                None => core::task::Poll::Pending,
            }
        })
        .await
    }
}

impl ReplySender {
    #[allow(clippy::result_large_err)]
    pub fn try_send(&mut self, reply: SdPlaybackReply) -> Result<(), SdPlaybackReply> {
        let result = self.0.enqueue(reply);
        if result.is_ok() {
            REPLY_WAKER.wake();
        }
        result
    }

    pub fn send(&mut self, reply: SdPlaybackReply) {
        if self.try_send(reply).is_err() {
            PLAYBACK_PROTOCOL_VIOLATIONS.fetch_add(1, Ordering::Relaxed);
        }
    }
}

impl ReplyReceiver {
    pub fn try_receive(&mut self) -> Option<SdPlaybackReply> {
        self.0.dequeue()
    }

    pub async fn receive(&mut self) -> SdPlaybackReply {
        core::future::poll_fn(|cx| {
            if let Some(reply) = self.try_receive() {
                return core::task::Poll::Ready(reply);
            }
            REPLY_WAKER.register(cx.waker());
            match self.try_receive() {
                Some(reply) => core::task::Poll::Ready(reply),
                None => core::task::Poll::Pending,
            }
        })
        .await
    }
}

/// Split both rings once at boot. Normal boot hands the request-consumer/
/// reply-producer half to `sd_card_task`; mass-storage boot hands that same
/// half to `file_op_stub_task` instead — the two are mutually exclusive
/// spawns, never both in the same running image, so a single split suffices
/// either way.
pub fn split_playback_channels() -> (
    (RequestSender, RequestReceiver),
    (ReplySender, ReplyReceiver),
) {
    let (request_tx, request_rx) = REQUEST_QUEUE.init(Queue::new()).split();
    let (reply_tx, reply_rx) = REPLY_QUEUE.init(Queue::new()).split();
    (
        (RequestSender(request_tx), RequestReceiver(request_rx)),
        (ReplySender(reply_tx), ReplyReceiver(reply_rx)),
    )
}

/// Answer one request even when card initialization or mounting failed.
pub async fn reject_unavailable_request(requests: &mut RequestReceiver, replies: &mut ReplySender) {
    use embassy_futures::select::{Either3, select3};
    match select3(
        FILE_OP_QUEUE.receive(),
        UI_LIST_QUEUE.receive(),
        requests.receive(),
    )
    .await
    {
        Either3::First(call) => FILE_OP_REPLY.signal(super::file_ops::FileOpResponse {
            id: call.id,
            reply: FileOpReply::Err(ErrorCode::StorageFailed),
        }),
        Either3::Second(_) => UI_LIST_REPLY.signal(FileOpReply::Err(ErrorCode::StorageFailed)),
        Either3::Third(request) => replies.send(match request {
            SdPlaybackRequest::Close => SdPlaybackReply::Complete,
            _ => SdPlaybackReply::Failed,
        }),
    }
}
