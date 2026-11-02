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
const _: () = assert!(FILE_NAME_MAX_LEN <= u8::MAX as usize);

pub struct FileEntryData {
    pub index: u16,
    pub is_dir: bool,
    pub size: u32,
    pub name: [u8; FILE_NAME_MAX_LEN],
    pub name_len: u8,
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

// USB and Music each permit one live listing. SD serializes construction and
// clears stale signal replies before serving that stream's next request.
const LIST_SLOTS: usize = 2;
struct ListStorage {
    entries: core::cell::UnsafeCell<heapless::Vec<FileEntryData, FILE_LIST_PAGE_MAX>>,
    busy: core::sync::atomic::AtomicBool,
}
// SAFETY: one non-cloneable FileEntries owns each slot; references borrow it.
// Signal handoff transfers ownership; release/acquire ordering protects reuse.
unsafe impl Sync for ListStorage {}
static LIST_STORAGE: [ListStorage; LIST_SLOTS] = [const {
    ListStorage {
        entries: core::cell::UnsafeCell::new(heapless::Vec::new()),
        busy: core::sync::atomic::AtomicBool::new(false),
    }
}; LIST_SLOTS];

pub struct FileEntries {
    slot: usize,
}
impl FileEntries {
    pub fn acquire() -> Option<Self> {
        use core::sync::atomic::Ordering;
        for (slot, storage) in LIST_STORAGE.iter().enumerate() {
            if storage
                .busy
                .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
                .is_ok()
            {
                // SAFETY: successful acquisition grants exclusive access.
                unsafe { (*storage.entries.get()).clear() };
                return Some(Self { slot });
            }
        }
        None
    }
    pub fn as_slice(&self) -> &[FileEntryData] {
        // SAFETY: reference borrows sole slot owner; Drop cannot run yet.
        unsafe { (&*LIST_STORAGE[self.slot].entries.get()).as_slice() }
    }
    pub fn len(&self) -> usize {
        self.as_slice().len()
    }
    pub fn push(&mut self, entry: FileEntryData) -> Result<(), FileEntryData> {
        // SAFETY: exclusive handle borrow excludes concurrent slot access.
        unsafe { (&mut *LIST_STORAGE[self.slot].entries.get()).push(entry) }
    }
}
impl Drop for FileEntries {
    fn drop(&mut self) {
        LIST_STORAGE[self.slot]
            .busy
            .store(false, core::sync::atomic::Ordering::Release);
    }
}

pub enum FileOpReply {
    Ok,
    List {
        entries: FileEntries,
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

/// Dedicated to `display_task`'s music page and ROM lists so they cannot
/// steal USB replies: a folder and the index of the page's first entry.
/// The reply reuses `FileOpReply` since the shape (a directory listing) is
/// identical.
pub static UI_LIST_QUEUE: Channel<CriticalSectionRawMutex, (supren_core::ui::ListFolder, u16), 1> =
    Channel::new();
/// The listing; for `/MUSIC`, each entry's `size` holds the track's length
/// in seconds instead of its byte size (0 when it cannot be read).
pub static UI_LIST_REPLY: Signal<CriticalSectionRawMutex, FileOpReply> = Signal::new();
