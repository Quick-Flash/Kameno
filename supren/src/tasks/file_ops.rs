/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Request/reply types for SD-card file management, served by `sd_card_task`'s
//! event loop (`tasks::sd_card`) and driven by `usb_serial`'s dispatch.
//!
//! Sizes are the exact `supren_protocol::file_ops` wire constants, imported
//! directly rather than mirrored, so the two ends can't drift apart.

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::signal::Signal;
use supren_protocol::file_ops::{FILE_LIST_PAGE_MAX, FILE_PATH_MAX_LEN};
use supren_protocol::messages::ErrorCode;

pub const FILE_NAME_MAX_LEN: usize = supren_protocol::file_ops::FILE_NAME_MAX_LEN;

pub struct FileEntryData {
    pub index: u16,
    pub is_dir: bool,
    pub size: u32,
    pub name: [u8; FILE_NAME_MAX_LEN],
    pub name_len: usize,
}

pub enum FileOpRequest {
    List {
        path: [u8; FILE_PATH_MAX_LEN],
        path_len: usize,
        start_index: u16,
    },
    Delete {
        path: [u8; FILE_PATH_MAX_LEN],
        path_len: usize,
    },
    Mkdir {
        path: [u8; FILE_PATH_MAX_LEN],
        path_len: usize,
    },
    Rename {
        old_path: [u8; FILE_PATH_MAX_LEN],
        old_path_len: usize,
        new_path: [u8; FILE_PATH_MAX_LEN],
        new_path_len: usize,
    },
}

/// The `List` variant's fixed 32-entry buffer (`FILE_LIST_PAGE_MAX`) makes
/// this permanently ~2.4KB in `FILE_OP_REPLY`'s static storage regardless of
/// which variant is active — a deliberate, bounded size (not something
/// copied in a hot loop), not an oversight; boxing it would need a heap
/// allocator this crate doesn't have.
#[allow(clippy::large_enum_variant)]
pub enum FileOpReply {
    Ok,
    List {
        entries: heapless::Vec<FileEntryData, FILE_LIST_PAGE_MAX>,
        has_more: bool,
        next_start_index: u16,
    },
    Err(ErrorCode),
}

/// Single USB dispatcher only. IDs survive dispatcher cancellation/reconnection,
/// so a late SD reply cannot complete the next USB request.
pub struct FileOpCall {
    pub id: u32,
    pub request: FileOpRequest,
}

pub struct FileOpResponse {
    pub id: u32,
    pub reply: FileOpReply,
}

pub static FILE_OP_QUEUE: Channel<CriticalSectionRawMutex, FileOpCall, 1> = Channel::new();
pub static FILE_OP_REPLY: Signal<CriticalSectionRawMutex, FileOpResponse> = Signal::new();

/// Single caller: the USB dispatcher. Signal has one consumer/waker slot;
/// another task must use its own request/reply pair.
pub async fn request_file_op(request: FileOpRequest) -> FileOpReply {
    use core::sync::atomic::{AtomicU32, Ordering};
    static NEXT_ID: AtomicU32 = AtomicU32::new(0);
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    FILE_OP_QUEUE.send(FileOpCall { id, request }).await;
    loop {
        let response = FILE_OP_REPLY.wait().await;
        if response.id == id {
            return response.reply;
        }
    }
}

/// Dedicated to `display_task`'s Music page so it cannot steal USB replies.
/// No request
/// payload needed (the path is always `/MUSIC`, page 0); the reply reuses
/// `FileOpReply` since the shape (a directory listing) is identical.
pub static MUSIC_LIST_QUEUE: Channel<CriticalSectionRawMutex, (), 1> = Channel::new();
pub static MUSIC_LIST_REPLY: Signal<CriticalSectionRawMutex, FileOpReply> = Signal::new();
