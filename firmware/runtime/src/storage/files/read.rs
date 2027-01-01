/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

pub(super) const OPEN_SLOTS: usize = 12;

pub(super) async fn serve_read_into(fs: &'static FatFs, path: &Path, offset: u32, data: &mut [u8]) -> Result<(u32, usize), kameno_protocol::messages::ErrorCode> {
    use embedded_io_async::{Read, Seek, SeekFrom};
    use kameno_protocol::messages::ErrorCode;
    let name = path.as_str().ok_or(ErrorCode::PathTooLong)?;
    let mut kept = OPEN_VIDEO.lock().await;
    let video = Kind::of(name.as_bytes()) == Some(Kind::Video);
    // A PS1 disc image is read the same way, block by block as the game asks.
    let disc = name.trim_start_matches('/').starts_with("ROMS/")
        && [".bin", ".img"].iter().any(|end| name.len() > 4 && name.as_bytes().get(name.len() - 4..).is_some_and(|e| e.eq_ignore_ascii_case(end.as_bytes())));
    let video = video || (cfg!(feature = "ps1") && disc);

    // Pick the best open handle for `name`: exact match or closest forward seek
    // (`at <= offset`). Keeping multiple slots avoids walking a 700 MB FAT32
    // cluster chain whenever a PS1 game alternates between data and CD audio.
    let mut best_idx: Option<usize> = None;
    let mut best_dist: u32 = u32::MAX;
    if video {
        for (i, slot) in kept.iter().enumerate() {
            if let Some(open) = slot
                && open.path.as_str() == Some(name)
            {
                if open.at <= offset {
                    let dist = offset - open.at;
                    if dist < best_dist {
                        best_dist = dist;
                        best_idx = Some(i);
                    }
                }
            }
        }
    }

    // Only reuse an existing handle if it is at or before `offset` and within
    // 16 MiB (leaving earlier handles parked as checkpoints so backward seeks
    // do not have to walk from cluster 0).
    let open = best_idx.and_then(|i| {
        if best_dist <= 16 * 1024 * 1024 {
            kept[i].take()
        } else {
            None
        }
    });
    let (mut file, total, at) = match open {
        Some(open) => (open.file, open.total, open.at),
        None => {
            // A copy of a handle that is kept spares looking the name up in
            // its folder again: 70 ms in `/ROMS`, seen as a stall in a game
            // each time its disc is read somewhere else.
            let copy = kept.iter().flatten().find(|open| video && open.path.as_str() == Some(name));
            match copy {
                Some(open) => (open.file.clone(), open.total, open.at),
                None => {
                    let mut file = fs.root_dir().open_file(name).await.map_err(|_| ErrorCode::FileNotFound)?;
                    let total = file.seek(SeekFrom::End(0)).await.map_err(|_| ErrorCode::StorageFailed)? as u32;
                    (file, total, total)
                }
            }
        }
    };
    let start = offset.min(total);
    if start != at {
        file.seek(SeekFrom::Start(u64::from(start))).await.map_err(|_| ErrorCode::StorageFailed)?;
    }
    let want = data.len().min((total - start) as usize);
    let mut len = 0;
    while len < want {
        match file.read(data.get_mut(len..want).unwrap_or(&mut [])).await {
            Ok(0) => break,
            Ok(n) => len += n,
            Err(_) => return Err(ErrorCode::StorageFailed),
        }
    }
    if video {
        static TICK: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(1);
        let used = TICK.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        let entry = OpenVideo { path: *path, file, total, at: start + len as u32, used };
        if let Some(empty) = kept.iter_mut().find(|s| s.is_none()) {
            *empty = Some(entry);
        } else {
            // Evict the least recently used handle (preferring handles of other files).
            let evict = kept
                .iter()
                .enumerate()
                .min_by_key(|(_, s)| match s {
                    Some(o) if o.path.as_str() == Some(name) => (1u8, o.used),
                    Some(o) => (0u8, o.used),
                    None => (0u8, 0),
                })
                .map_or(0, |(i, _)| i);
            kept[evict] = Some(entry);
        }
    }
    Ok((total, len))
}

/// The video being read, kept open: finding a place in a large file walks
/// its whole cluster chain, too long to do for each block.
pub(super) struct OpenVideo {
    path: Path,
    file: FatFile,
    total: u32,
    at: u32,
    used: u32,
}

// SAFETY: only the SD owner task uses it.
unsafe impl Send for OpenVideo {}

pub(super) static OPEN_VIDEO: Mutex<CriticalSectionRawMutex, [Option<OpenVideo>; OPEN_SLOTS]> =
    Mutex::new([const { None }; OPEN_SLOTS]);

/// Bytes the card is read in for protocol reads: a download asks for
/// `READ_MAX` at a time, and opening and seeking the file for each would
/// walk its cluster chain every time.
const READ_AHEAD: usize = 32 * 1024;

/// The last `READ_AHEAD` block read for the protocol (only the SD owner
/// task uses it).
pub(super) struct ReadAhead {
    path: Path,
    start: u32,
    total: u32,
    len: usize,
    data: alloc::boxed::Box<ReadBlock>,
}

/// Aligned to PSRAM's 128-byte cache line, so the SD driver reads straight
/// into it in the largest steps.
#[repr(C, align(128))]
pub struct ReadBlock(pub(super) [u8; READ_AHEAD]);

impl ReadBlock {
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

pub(super) static READ_CACHE: Mutex<CriticalSectionRawMutex, Option<ReadAhead>> = Mutex::new(None);

pub(super) async fn serve_read(fs: &'static FatFs, path: &Path, offset: u32) -> Result<ReadReply, kameno_protocol::messages::ErrorCode> {
    use embedded_io_async::{Read, Seek, SeekFrom};
    use kameno_protocol::messages::ErrorCode;
    let mut cache = READ_CACHE.lock().await;
    let hit = cache.as_ref().is_some_and(|c| {
        c.path.bytes.get(..c.path.len) == path.bytes.get(..path.len)
            && (offset >= c.total
                || (offset >= c.start && offset + (c.total - offset).min(READ_MAX as u32) <= c.start + c.len as u32))
    });
    if !hit {
        let name = path.as_str().ok_or(ErrorCode::PathTooLong)?;
        let mut file = fs.root_dir().open_file(name).await.map_err(|_| ErrorCode::FileNotFound)?;
        let total = file.seek(SeekFrom::End(0)).await.map_err(|_| ErrorCode::StorageFailed)? as u32;
        // Whole sectors, so the card reads straight into the block.
        let start = offset.min(total) & !511;
        file.seek(SeekFrom::Start(u64::from(start))).await.map_err(|_| ErrorCode::StorageFailed)?;
        let data = match cache.take() {
            Some(old) => old.data,
            // SAFETY: all-zero bytes are a valid `ReadBlock`.
            None => unsafe { alloc::boxed::Box::<ReadBlock>::new_zeroed().assume_init() },
        };
        let mut block = ReadAhead { path: *path, start, total, len: 0, data };
        let want = READ_AHEAD.min((total - start) as usize);
        while block.len < want {
            match file.read(block.data.0.get_mut(block.len..want).unwrap_or(&mut [])).await {
                Ok(0) => break,
                Ok(n) => block.len += n,
                Err(_) => return Err(ErrorCode::StorageFailed),
            }
        }
        *cache = Some(block);
    }
    let block = cache.as_ref().ok_or(ErrorCode::StorageFailed)?;
    let mut reply = ReadReply { total: block.total, len: 0, data: [0; READ_MAX] };
    if offset < block.total {
        let from = (offset - block.start) as usize;
        let part = block.data.0.get(from..block.len).unwrap_or(&[]);
        reply.len = part.len().min(READ_MAX);
        reply.data.get_mut(..reply.len).unwrap_or(&mut []).copy_from_slice(part.get(..reply.len).unwrap_or(&[]));
    }
    Ok(reply)
}
