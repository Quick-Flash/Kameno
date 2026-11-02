/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Serialized SD-card service protocol.
//!
//! `sd_card_task` owns SPI, FAT filesystem, and open files.
//! Clients exchange bounded requests through `sd_service` instead of borrowing
//! FAT objects across tasks. Initialization failures still receive replies.

use super::sd_service::{
    PcmBuffer, ReplySender, RequestReceiver, SdPlaybackReply, SdPlaybackRequest,
    reject_unavailable_request,
};
use crate::driver::sd_init::{SdBus, init_sd_card};
use embassy_rp::gpio::Output;
use static_cell::StaticCell;
use supren_core::audio_codec::WavReader;

use supren_protocol::file_ops::FILE_LIST_PAGE_MAX;
use supren_protocol::file_ops::FILE_PATH_MAX_LEN;
use task_runtime::task_handle::TaskHandle;

use super::file_ops::{
    FILE_NAME_MAX_LEN, FILE_OP_QUEUE, FILE_OP_REPLY, FileEntries, FileEntryData, FileOpReply,
    FileOpRequest, UI_LIST_QUEUE, UI_LIST_REPLY,
};
use embassy_time::Instant;
use supren_games::rng::{RandomGenerator, XorShift64};
use supren_protocol::messages::ErrorCode;

type SdStream = block_device_adapters::BufStream<super::gb_card::SharedCard, 512>;
type FatFsStorage = block_device_adapters::StreamSlice<&'static mut SdStream>;
pub(crate) type FatFs = embedded_fatfs::FileSystem<
    FatFsStorage,
    embedded_fatfs::DefaultTimeProvider,
    embedded_fatfs::LossyOemCpConverter,
>;
pub(crate) type FatFile = embedded_fatfs::File<
    'static,
    FatFsStorage,
    embedded_fatfs::DefaultTimeProvider,
    embedded_fatfs::LossyOemCpConverter,
>;
static FILESYSTEM: StaticCell<FatFs> = StaticCell::new();
// SD owner initializes once, then moves this exclusive reference into FAT.
// Keeping sector cache here avoids copying it through mount futures/wrappers.
static SD_STREAM: StaticCell<SdStream> = StaticCell::new();
static SD_CARD: StaticCell<crate::driver::sd_init::SdCard> = StaticCell::new();

pub(crate) async fn handle_file_op(fs: &'static FatFs, req: FileOpRequest) -> FileOpReply {
    match req {
        FileOpRequest::List {
            path,
            path_len,
            start_index,
        } => handle_list(fs, &path[..path_len], start_index, None).await,
        FileOpRequest::Delete { path, path_len } => handle_delete(fs, &path[..path_len]).await,
        FileOpRequest::Mkdir { path, path_len } => handle_mkdir(fs, &path[..path_len]).await,
        FileOpRequest::Rename {
            old_path,
            old_path_len,
            new_path,
            new_path_len,
        } => handle_rename(fs, &old_path[..old_path_len], &new_path[..new_path_len]).await,
    }
}

#[inline(never)]
async fn handle_mkdir(fs: &'static FatFs, path: &[u8]) -> FileOpReply {
    let Ok(path) = core::str::from_utf8(path) else {
        return FileOpReply::Err(ErrorCode::PathTooLong);
    };
    match fs.root_dir().create_dir(path).await {
        Ok(_) => FileOpReply::Ok,
        Err(embedded_fatfs::Error::NotEnoughSpace) => FileOpReply::Err(ErrorCode::DiskFull),
        Err(embedded_fatfs::Error::InvalidFileNameLength)
        | Err(embedded_fatfs::Error::UnsupportedFileNameCharacter) => {
            FileOpReply::Err(ErrorCode::PathTooLong)
        }
        Err(_) => FileOpReply::Err(ErrorCode::StorageFailed),
    }
}

// Called from two sites in sd_card_task's loop (via handle_file_op's List
// arm, and directly for the music listing) — #[inline(never)] keeps its own
// ~2.4KB `entries` local (which crosses this function's own internal
// `iter.next().await`, so it can't just live on the raw stack) in its own
// frame instead of being duplicated into sd_card_task's. Narrow, known
// call-site count (2) — not the widely-shared-utility-function case that
// caused a real regression earlier this session.
#[inline(never)]
/// `ui`: a UI list. Only the files that folder accepts are listed and
/// indexed, the whole folder is walked so `next_start_index` is their total,
/// and for Music each `size` is the WAV length in seconds (0 when not a
/// playable WAV), read through the entry so no path lookup rescans the folder.
pub(crate) async fn handle_list(
    fs: &'static FatFs,
    path: &[u8],
    start_index: u16,
    ui: Option<supren_core::ui::ListFolder>,
) -> FileOpReply {
    use supren_core::ui::ListFolder;
    let Ok(path) = core::str::from_utf8(path) else {
        return FileOpReply::Err(ErrorCode::PathTooLong);
    };
    let dir = if path.is_empty() {
        fs.root_dir()
    } else {
        match fs.root_dir().open_dir(path).await {
            Ok(dir) => dir,
            Err(embedded_fatfs::Error::NotFound) => {
                return FileOpReply::Err(ErrorCode::FileNotFound);
            }
            Err(_) => return FileOpReply::Err(ErrorCode::StorageFailed),
        }
    };
    let mut iter = dir.iter();
    let mut index = 0u16;
    let mut entries = FileEntries::acquire().expect("directory listing overlaps live replies");
    let mut has_more = false;
    while let Some(entry) = iter.next().await {
        let Ok(entry) = entry else {
            return FileOpReply::Err(ErrorCode::StorageFailed);
        };
        let short = entry.short_file_name_as_bytes();
        if short == b"." || short == b".." {
            continue;
        }
        let mut name = [0u8; FILE_NAME_MAX_LEN];
        let name_len = entry_name_into(&entry, &mut name);
        if let Some(folder) = ui
            && (entry.is_dir() || !folder.accepts(&name[..name_len]))
        {
            continue;
        }
        if index < start_index {
            index = index.saturating_add(1);
            continue;
        }
        if entries.len() == FILE_LIST_PAGE_MAX {
            has_more = true;
            if ui.is_none() {
                break;
            }
            index = index.saturating_add(1);
            continue;
        }
        let size = if ui != Some(ListFolder::Music) {
            entry.len() as u32
        } else {
            // Size from the entry, channels from the header's first bytes:
            // no seek to the end, which walks the file's whole FAT chain.
            let mut head = [0u8; 24];
            let mut file = entry.to_file();
            match embedded_io_async::Read::read_exact(&mut file, &mut head).await {
                Ok(()) if &head[..4] == b"RIFF" && &head[8..12] == b"WAVE" => {
                    let channels = u32::from(u16::from_le_bytes([head[22], head[23]]));
                    (entry.len() as u32)
                        .saturating_sub(44)
                        .checked_div(channels * 2 * 44_100)
                        .unwrap_or(0)
                }
                _ => 0,
            }
        };
        let _ = entries.push(FileEntryData {
            index,
            is_dir: entry.is_dir(),
            size,
            name,
            name_len: name_len as u8,
        });
        index = index.saturating_add(1);
    }
    FileOpReply::List {
        entries,
        has_more,
        next_start_index: index,
    }
}

pub(crate) fn entry_name_into<IO, TP, OCC>(
    entry: &embedded_fatfs::DirEntry<'_, IO, TP, OCC>,
    out: &mut [u8],
) -> usize
where
    IO: embedded_fatfs::ReadWriteSeek,
    OCC: embedded_fatfs::OemCpConverter,
{
    if let Some(ucs2) = entry.long_file_name_as_ucs2_units() {
        let mut len = 0;
        for ch in char::decode_utf16(ucs2.iter().copied()) {
            let mut buf = [0u8; 4];
            let s = ch.unwrap_or('\u{FFFD}').encode_utf8(&mut buf);
            if len + s.len() > out.len() {
                break;
            }
            out[len..len + s.len()].copy_from_slice(s.as_bytes());
            len += s.len();
        }
        return len;
    }
    let short = entry.short_file_name_as_bytes();
    let len = short.len().min(out.len());
    out[..len].copy_from_slice(&short[..len]);
    len
}

#[inline(never)]
async fn handle_delete(fs: &'static FatFs, path: &[u8]) -> FileOpReply {
    let Ok(path) = core::str::from_utf8(path) else {
        return FileOpReply::Err(ErrorCode::PathTooLong);
    };
    match fs.root_dir().remove(path).await {
        Ok(()) => FileOpReply::Ok,
        Err(embedded_fatfs::Error::NotFound) => FileOpReply::Err(ErrorCode::FileNotFound),
        Err(embedded_fatfs::Error::DirectoryIsNotEmpty) => {
            FileOpReply::Err(ErrorCode::DirectoryNotEmpty)
        }
        Err(_) => FileOpReply::Err(ErrorCode::StorageFailed),
    }
}

#[inline(never)]
async fn handle_rename(fs: &'static FatFs, old_path: &[u8], new_path: &[u8]) -> FileOpReply {
    let (Ok(old_path), Ok(new_path)) = (
        core::str::from_utf8(old_path),
        core::str::from_utf8(new_path),
    ) else {
        return FileOpReply::Err(ErrorCode::PathTooLong);
    };
    let root = fs.root_dir();
    match root.rename(old_path, &root, new_path).await {
        Ok(()) => FileOpReply::Ok,
        Err(embedded_fatfs::Error::NotFound) => FileOpReply::Err(ErrorCode::FileNotFound),
        Err(embedded_fatfs::Error::AlreadyExists) => FileOpReply::Err(ErrorCode::AlreadyExists),
        Err(embedded_fatfs::Error::InvalidFileNameLength)
        | Err(embedded_fatfs::Error::UnsupportedFileNameCharacter) => {
            FileOpReply::Err(ErrorCode::PathTooLong)
        }
        Err(_) => FileOpReply::Err(ErrorCode::StorageFailed),
    }
}

// Same reasoning as handle_list above: `name`/`chosen`/`iter` persist
// across this function's own internal `iter.next().await`, so #[inline(never)]
// keeps that state in its own frame instead of merging into the caller's.
// Single call site (SdPlaybackRequest::ShuffleNext).
#[inline(never)]
pub(crate) async fn pick_random_music_track(
    fs: &'static FatFs,
) -> Option<([u8; FILE_PATH_MAX_LEN], usize)> {
    let dir = fs.root_dir().open_dir("MUSIC").await.ok()?;
    let mut iter = dir.iter();
    let mut rng = XorShift64::new(Instant::now().as_micros());
    let mut count = 0usize;
    let mut chosen = None;
    while let Some(entry) = iter.next().await {
        let Ok(entry) = entry else { continue };
        if entry.is_dir() {
            continue;
        }
        let mut name = [0u8; FILE_NAME_MAX_LEN];
        let name_len = entry_name_into(&entry, &mut name);
        if name_len < 4 || !name[name_len - 4..name_len].eq_ignore_ascii_case(b".wav") {
            continue;
        }
        count += 1;
        if supren_core::audio_codec::reservoir_pick(count, rng.bounded(count)) {
            chosen = Some((name, name_len));
        }
    }
    let (name, name_len) = chosen?;
    let mut path = [0u8; FILE_PATH_MAX_LEN];
    path[..6].copy_from_slice(b"MUSIC/");
    path[6..6 + name_len].copy_from_slice(&name[..name_len]);
    Some((path, 6 + name_len))
}

async fn serve_file_op_errors_forever(
    handle: &'static TaskHandle,
    requests: &mut RequestReceiver,
    replies: &mut ReplySender,
) -> ! {
    loop {
        reject_unavailable_request(requests, replies).await;
        handle.update_stats();
    }
}

pub async fn file_op_stub_task(
    handle: &'static TaskHandle,
    mut requests: RequestReceiver,
    mut replies: ReplySender,
) {
    serve_file_op_errors_forever(handle, &mut requests, &mut replies).await;
}

/// One-time SD/MBR/FAT bring-up, moved out of `sd_card_task`'s own body so
/// its stack cost (MBR/FAT parsing through third-party
/// `embedded_partitions`/`embedded_fatfs` — real on-stack scratch state
/// for BPB/FAT-table/directory-entry parsing) sits in its own frame
/// instead of sharing `sd_card_task`'s, which also has to cover its
/// recurring per-request loop body. Single call site. Never returns on
/// failure (`serve_file_op_errors_forever` is `-> !`), matching the
/// original code's own divergence pattern — just relocated.
#[inline(never)]
async fn init_filesystem(
    handle: &'static TaskHandle,
    spi: SdBus,
    cs: Output<'static>,
    requests: &mut RequestReceiver,
    replies: &mut ReplySender,
) -> &'static FatFs {
    let Ok((card, _)) = init_sd_card(spi, cs).await else {
        serve_file_op_errors_forever(handle, requests, replies).await;
    };
    let card = super::gb_card::SharedCard::publish(SD_CARD.init(card));
    let storage = SD_STREAM.init(SdStream::new(card));
    let Ok(mbr) = embedded_partitions::mbr::Mbr::new(storage).await else {
        serve_file_op_errors_forever(handle, requests, replies).await;
    };
    let Some((partition_index, _)) = mbr.iter_used().find(|(_, partition)| partition.is_fat())
    else {
        serve_file_op_errors_forever(handle, requests, replies).await;
    };
    let Ok(storage) = mbr.into_partition(partition_index).await else {
        serve_file_op_errors_forever(handle, requests, replies).await;
    };
    let Ok(filesystem) =
        embedded_fatfs::FileSystem::new(storage, embedded_fatfs::FsOptions::new()).await
    else {
        serve_file_op_errors_forever(handle, requests, replies).await;
    };
    let fs = FILESYSTEM.init(filesystem);
    super::gb_card::publish_fs(fs);
    fs
}

/// Permanent SD owner; initialization failures keep serving explicit error replies.
pub async fn sd_card_task(
    handle: &'static TaskHandle,
    spi: Option<SdBus>,
    cs: Option<Output<'static>>,
    mut requests: RequestReceiver,
    mut replies: ReplySender,
) {
    let (Some(spi), Some(cs)) = (spi, cs) else {
        serve_file_op_errors_forever(handle, &mut requests, &mut replies).await;
    };
    let fs = init_filesystem(handle, spi, cs, &mut requests, &mut replies).await;
    let mut current_file: Option<WavReader<FatFile>> = None;
    loop {
        // The Game Boy session's request goes first: music reads arrive back
        // to back and would otherwise starve it.
        let selected = embassy_futures::select::select3(
            super::gb_card::LEND_REQUEST.wait(),
            embassy_futures::select::select(FILE_OP_QUEUE.receive(), UI_LIST_QUEUE.receive()),
            requests.receive(),
        )
        .await;
        let selected = match selected {
            embassy_futures::select::Either3::First(ticket) => {
                current_file = None;
                super::gb_card::lend(ticket, &mut requests, &mut replies).await;
                handle.update_stats();
                continue;
            }
            embassy_futures::select::Either3::Second(request) => {
                embassy_futures::select::Either::First(request)
            }
            embassy_futures::select::Either3::Third(request) => {
                embassy_futures::select::Either::Second(request)
            }
        };
        match selected {
            embassy_futures::select::Either::First(file_request) => match file_request {
                embassy_futures::select::Either::First(request) => {
                    // New request means previous USB request finished or was cancelled.
                    // Drop any stale reply before acquiring listing storage.
                    FILE_OP_REPLY.reset();
                    task_runtime::perf_span!("sd_file_op");
                    FILE_OP_REPLY.signal(crate::tasks::file_ops::FileOpResponse {
                        id: request.id,
                        reply: handle_file_op(fs, request.request).await,
                    });
                }
                embassy_futures::select::Either::Second((folder, start)) => {
                    UI_LIST_REPLY.reset();
                    task_runtime::perf_span!("sd_music_list");
                    let reply = handle_list(fs, folder.path(), start, Some(folder)).await;
                    UI_LIST_REPLY.signal(reply);
                }
            },
            embassy_futures::select::Either::Second(request) => {
                let reply = match request {
                    SdPlaybackRequest::Open { path, path_len } => {
                        current_file = None;
                        let name = path
                            .get(..path_len)
                            .and_then(|bytes| core::str::from_utf8(bytes).ok());
                        if let Some(name) = name
                            && let Ok(file) = fs.root_dir().open_file(name).await
                        {
                            current_file = WavReader::open(file).await.ok();
                        }
                        // 0 = sector-aligned PCM: reads take the multi-block path.
                        #[cfg(feature = "diagnostics")]
                        if let Some(file) = current_file.as_ref() {
                            task_runtime::perf_value!(
                                "wav_data_offset_mod512",
                                file.data_offset() % 512
                            );
                        }
                        match current_file.as_ref() {
                            Some(file) => SdPlaybackReply::Opened {
                                channels: file.channels(),
                                length_secs: file.length_secs(),
                            },
                            None => SdPlaybackReply::Failed,
                        }
                    }
                    SdPlaybackRequest::Read => {
                        let mut data =
                            PcmBuffer::acquire().expect("PCM read overlaps previous reply");
                        let reply = match current_file.as_mut() {
                            Some(file) => {
                                let read = {
                                    // SD work alone, excluding queueing.
                                    task_runtime::perf_span!("sd_read_pcm");
                                    file.read_pcm(data.bytes_mut()).await
                                };
                                match read {
                                    Ok(bytes) => SdPlaybackReply::Data {
                                        bytes,
                                        end: file.is_finished(),
                                        data,
                                    },
                                    Err(_) => SdPlaybackReply::Failed,
                                }
                            }
                            None => SdPlaybackReply::Failed,
                        };
                        if matches!(reply, SdPlaybackReply::Failed) {
                            current_file = None;
                        }
                        reply
                    }
                    SdPlaybackRequest::ShuffleNext => match pick_random_music_track(fs).await {
                        Some((path, path_len)) => SdPlaybackReply::Track { path, path_len },
                        None => SdPlaybackReply::Failed,
                    },
                    SdPlaybackRequest::Close => {
                        current_file = None;
                        SdPlaybackReply::Complete
                    }
                };
                replies.send(reply);
            }
        }
        handle.update_stats();
    }
}
