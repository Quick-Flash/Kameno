/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SD card file service: directory listings for the protocol
//! (`FileListReq`) and photo uploads from the phone (HTTP, see `upload`).
//! The FAT filesystem is not `Sync`, so its owner (the SD task, see
//! `photo::run`) answers requests between slideshow steps, like the RP2350
//! firmware's `sd_service`.

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::mutex::Mutex;
use embassy_time::{Duration, with_timeout};
use supren_protocol::file_ops::{FILE_LIST_PAGE_MAX, FILE_NAME_MAX_LEN, FILE_PATH_MAX_LEN};

use crate::sd_probe::FatFs;

pub struct ListRequest {
    pub path: [u8; FILE_PATH_MAX_LEN],
    pub path_len: usize,
    pub start_index: u16,
}

#[derive(Clone, Copy)]
pub struct Entry {
    pub name: [u8; FILE_NAME_MAX_LEN],
    pub name_len: u8,
    pub is_dir: bool,
    pub size: u32,
}

pub struct ListReply {
    pub entries: [Entry; FILE_LIST_PAGE_MAX],
    pub count: usize,
    pub has_more: bool,
    pub next_start_index: u16,
    /// False: no card, or the directory could not be opened.
    pub ok: bool,
}

const EMPTY: Entry = Entry { name: [0; FILE_NAME_MAX_LEN], name_len: 0, is_dir: false, size: 0 };

/// Longest uploaded file name kept.
pub const UPLOAD_NAME_MAX: usize = 64;
/// Upload data travels to the SD owner in chunks of this size.
pub const CHUNK: usize = 2048;

pub enum Request {
    List(ListRequest),
    /// Write `/PHOTOS/<name>`; data follows on the chunk channel.
    Upload { name: [u8; UPLOAD_NAME_MAX], name_len: usize },
}

pub struct Chunk {
    pub data: [u8; CHUNK],
    pub len: usize,
    /// Last chunk of the file (may be empty).
    pub last: bool,
}

/// What the owner did, for the slideshow.
pub enum Served {
    Nothing,
    /// A photo was stored: its name and size.
    Uploaded { name: [u8; UPLOAD_NAME_MAX], name_len: usize, size: u32 },
}

static REQUESTS: Channel<CriticalSectionRawMutex, Request, 1> = Channel::new();
static CHUNKS: Channel<CriticalSectionRawMutex, Chunk, 2> = Channel::new();
static UPLOAD_RESULT: Channel<CriticalSectionRawMutex, bool, 1> = Channel::new();
static REPLIES: Channel<CriticalSectionRawMutex, ListReply, 1> = Channel::new();
/// One request in flight at a time (USB and TCP may both ask).
static CLIENT: Mutex<CriticalSectionRawMutex, ()> = Mutex::new(());

/// Ask the SD owner for one page of `path`. `None` if it did not answer.
pub async fn list(request: ListRequest) -> Option<ListReply> {
    let _guard = CLIENT.lock().await;
    REQUESTS.send(Request::List(request)).await;
    with_timeout(Duration::from_secs(3), REPLIES.receive()).await.ok()
}

/// An upload in progress: send its data with [`Upload::write`], then
/// [`Upload::finish`].
pub struct Upload {
    _guard: embassy_sync::mutex::MutexGuard<'static, CriticalSectionRawMutex, ()>,
    chunk: Chunk,
}

/// Start writing `/PHOTOS/<name>`. `None` if no card is being served.
pub async fn upload(name: &str) -> Option<Upload> {
    let guard = CLIENT.lock().await;
    let mut buf = [0u8; UPLOAD_NAME_MAX];
    let n = name.len().min(UPLOAD_NAME_MAX);
    buf.get_mut(..n)?.copy_from_slice(name.as_bytes().get(..n)?);
    with_timeout(Duration::from_secs(3), REQUESTS.send(Request::Upload { name: buf, name_len: n })).await.ok()?;
    Some(Upload { _guard: guard, chunk: Chunk { data: [0; CHUNK], len: 0, last: false } })
}

impl Upload {
    /// Append `bytes` to the file.
    pub async fn write(&mut self, mut bytes: &[u8]) {
        while !bytes.is_empty() {
            let room = CHUNK - self.chunk.len;
            let n = room.min(bytes.len());
            if let (Some(d), Some(s)) = (self.chunk.data.get_mut(self.chunk.len..self.chunk.len + n), bytes.get(..n)) {
                d.copy_from_slice(s);
            }
            self.chunk.len += n;
            bytes = bytes.get(n..).unwrap_or(&[]);
            if self.chunk.len == CHUNK {
                let full = core::mem::replace(&mut self.chunk, Chunk { data: [0; CHUNK], len: 0, last: false });
                CHUNKS.send(full).await;
            }
        }
    }

    /// Finish the file; true if it was stored.
    pub async fn finish(mut self) -> bool {
        self.chunk.last = true;
        let last = core::mem::replace(&mut self.chunk, Chunk { data: [0; CHUNK], len: 0, last: false });
        CHUNKS.send(last).await;
        with_timeout(Duration::from_secs(10), UPLOAD_RESULT.receive()).await.unwrap_or(false)
    }

    /// Abandon the file (connection lost): the owner deletes it.
    pub async fn abort(mut self) {
        self.chunk.last = true;
        self.chunk.len = usize::MAX;
        let last = core::mem::replace(&mut self.chunk, Chunk { data: [0; CHUNK], len: 0, last: false });
        CHUNKS.send(last).await;
        let _ = with_timeout(Duration::from_secs(10), UPLOAD_RESULT.receive()).await;
    }
}

/// The owner's side: wait for the next request.
pub async fn next_request() -> Request {
    REQUESTS.receive().await
}

/// The owner's side: carry out `request` on `fs`.
pub async fn serve(fs: &'static FatFs, request: Request) -> Served {
    match request {
        Request::List(list) => {
            serve_list(fs, &list).await;
            Served::Nothing
        }
        Request::Upload { name, name_len } => serve_upload(fs, name, name_len).await,
    }
}

async fn serve_upload(fs: &'static FatFs, name: [u8; UPLOAD_NAME_MAX], name_len: usize) -> Served {
    use embedded_io_async::Write;
    let text = core::str::from_utf8(name.get(..name_len).unwrap_or(&[])).unwrap_or("");
    let dir = match fs.root_dir().open_dir("PHOTOS").await {
        Ok(d) => Some(d),
        Err(_) => fs.root_dir().create_dir("PHOTOS").await.ok(),
    };
    let mut file = match dir.as_ref() {
        Some(dir) => dir.create_file(text).await.ok(),
        None => None,
    };
    if let Some(f) = file.as_mut() {
        // An existing file of that name is replaced.
        let _ = f.truncate().await;
    }
    let mut size = 0u32;
    let mut ok = file.is_some();
    let mut aborted = false;
    loop {
        let chunk = CHUNKS.receive().await;
        if chunk.len == usize::MAX {
            aborted = true;
            break;
        }
        if let (true, Some(f), Some(data)) = (ok, file.as_mut(), chunk.data.get(..chunk.len)) {
            ok = f.write_all(data).await.is_ok();
            size += chunk.len as u32;
        }
        if chunk.last {
            break;
        }
    }
    if let Some(mut f) = file {
        ok &= f.flush().await.is_ok();
    }
    if (aborted || !ok) && let Some(dir) = dir.as_ref() {
        let _ = dir.remove(text).await;
    }
    let stored = ok && !aborted && size > 0;
    UPLOAD_RESULT.send(stored).await;
    if stored { Served::Uploaded { name, name_len, size } } else { Served::Nothing }
}

async fn serve_list(fs: &'static FatFs, request: &ListRequest) {
    let mut reply = ListReply { entries: [EMPTY; FILE_LIST_PAGE_MAX], count: 0, has_more: false, next_start_index: 0, ok: false };
    let path = core::str::from_utf8(request.path.get(..request.path_len).unwrap_or(&[])).unwrap_or("");
    let path = path.trim_matches('/');
    let dir = if path.is_empty() { Ok(fs.root_dir()) } else { fs.root_dir().open_dir(path).await };
    if let Ok(dir) = dir {
        reply.ok = true;
        let mut iter = dir.iter();
        let mut index = 0u16;
        while let Some(Ok(entry)) = iter.next().await {
            let name = entry.short_file_name_as_bytes();
            if name == b"." || name == b".." {
                continue;
            }
            if index < request.start_index {
                index += 1;
                continue;
            }
            if reply.count == FILE_LIST_PAGE_MAX {
                reply.has_more = true;
                break;
            }
            let mut e = EMPTY;
            let mut n = 0usize;
            match entry.long_file_name_as_ucs2_units() {
                Some(units) => {
                    for &u in units {
                        let Some(slot) = e.name.get_mut(n) else { break };
                        // Non-ASCII becomes '?': the protocol names are bytes.
                        *slot = if u < 0x80 { u as u8 } else { b'?' };
                        n += 1;
                    }
                }
                None => {
                    for &b in name {
                        let Some(slot) = e.name.get_mut(n) else { break };
                        *slot = b;
                        n += 1;
                    }
                }
            }
            e.name_len = n as u8;
            e.is_dir = entry.is_dir();
            e.size = entry.len() as u32;
            if let Some(slot) = reply.entries.get_mut(reply.count) {
                *slot = e;
            }
            reply.count += 1;
            index += 1;
        }
        reply.next_start_index = index;
    }
    REPLIES.send(reply).await;
}
