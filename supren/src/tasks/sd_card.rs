/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Serialized SD-card service protocol.
//!
//! `sd_card_task` will be sole owner of SPI, FAT filesystem, and open files.
//! Clients exchange bounded requests instead of borrowing FAT objects across
//! tasks. Keeping protocol types here lets file management and playback move
//! independently from the current in-task implementation.

use crate::driver::sd_init::{SdBus, init_sd_card};
use embassy_rp::gpio::Output;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::Timer;
use embedded_io_async::{Read, Seek, SeekFrom};
use static_cell::StaticCell;
use supren_protocol::file_ops::FILE_LIST_PAGE_MAX;
use supren_protocol::file_ops::FILE_PATH_MAX_LEN;
use task_runtime::task_handle::TaskHandle;

use super::file_ops::{
    FILE_NAME_MAX_LEN, FILE_OP_QUEUE, FILE_OP_REPLY, FileEntryData, FileOpReply, FileOpRequest,
    MUSIC_LIST_QUEUE, MUSIC_LIST_REPLY,
};
use embassy_time::Instant;
use supren_games::rng::{RandomGenerator, XorShift64};
use supren_protocol::messages::ErrorCode;

type FatFsStorage = block_device_adapters::StreamSlice<
    block_device_adapters::BufStream<crate::driver::sd_init::SdCard, 512>,
>;
type FatFs = embedded_fatfs::FileSystem<
    FatFsStorage,
    embedded_fatfs::DefaultTimeProvider,
    embedded_fatfs::LossyOemCpConverter,
>;
type FatFile = embedded_fatfs::File<
    'static,
    FatFsStorage,
    embedded_fatfs::DefaultTimeProvider,
    embedded_fatfs::LossyOemCpConverter,
>;
static FILESYSTEM: StaticCell<FatFs> = StaticCell::new();

// Max 256 mono frames or 128 stereo frames. Client consumes entire response
// for either format; larger buffers would leave mono tail bytes discarded.
pub const AUDIO_READ_BYTES: usize = 256 * 2;

pub enum SdPlaybackRequest {
    Open {
        path: [u8; FILE_PATH_MAX_LEN],
        path_len: usize,
    },
    Read,
    Close,
    ShuffleNext,
}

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

pub(crate) async fn handle_file_op(fs: &'static FatFs, req: FileOpRequest) -> FileOpReply {
    match req {
        FileOpRequest::List {
            path,
            path_len,
            start_index,
        } => handle_list(fs, &path[..path_len], start_index).await,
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

pub(crate) async fn handle_list(fs: &'static FatFs, path: &[u8], start_index: u16) -> FileOpReply {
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
    let mut entries = heapless::Vec::<FileEntryData, FILE_LIST_PAGE_MAX>::new();
    let mut has_more = false;
    while let Some(entry) = iter.next().await {
        let Ok(entry) = entry else {
            return FileOpReply::Err(ErrorCode::StorageFailed);
        };
        let short = entry.short_file_name_as_bytes();
        if short == b"." || short == b".." {
            continue;
        }
        if index < start_index {
            index += 1;
            continue;
        }
        if entries.len() == FILE_LIST_PAGE_MAX {
            has_more = true;
            break;
        }
        let mut name = [0u8; FILE_NAME_MAX_LEN];
        let name_len = entry_name_into(&entry, &mut name);
        let _ = entries.push(FileEntryData {
            index,
            is_dir: entry.is_dir(),
            size: entry.len() as u32,
            name,
            name_len,
        });
        index += 1;
    }
    FileOpReply::List {
        entries,
        has_more,
        next_start_index: index,
    }
}

fn entry_name_into<IO, TP, OCC>(
    entry: &embedded_fatfs::DirEntry<'_, IO, TP, OCC>,
    out: &mut [u8; FILE_NAME_MAX_LEN],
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

async fn serve_file_op_errors_forever(handle: &'static TaskHandle) {
    loop {
        match embassy_futures::select::select(FILE_OP_QUEUE.receive(), MUSIC_LIST_QUEUE.receive())
            .await
        {
            embassy_futures::select::Either::First(_) => {
                FILE_OP_REPLY.signal(FileOpReply::Err(ErrorCode::StorageFailed));
            }
            embassy_futures::select::Either::Second(_) => {
                MUSIC_LIST_REPLY.signal(FileOpReply::Err(ErrorCode::StorageFailed));
            }
        }
        handle.update_stats();
        Timer::after_secs(1).await;
    }
}

#[embassy_executor::task]
pub async fn file_op_stub_task(handle: &'static TaskHandle) {
    serve_file_op_errors_forever(handle).await;
}

/// Permanent SD owner. Legacy audio client is disabled during cutover.
#[embassy_executor::task]
pub async fn sd_card_task(
    handle: &'static TaskHandle,
    spi: Option<SdBus>,
    cs: Option<Output<'static>>,
) {
    let (Some(spi), Some(cs)) = (spi, cs) else {
        loop {
            handle.update_stats();
            Timer::after_secs(1).await;
        }
    };
    let Ok((card, _)) = init_sd_card(spi, cs).await else {
        loop {
            handle.update_stats();
            Timer::after_secs(1).await;
        }
    };
    let storage = block_device_adapters::BufStream::<_, 512>::new(card);
    let Ok(mbr) = embedded_partitions::mbr::Mbr::new(storage).await else {
        loop {
            handle.update_stats();
            Timer::after_secs(1).await;
        }
    };
    let Some((partition_index, _)) = mbr.iter_used().find(|(_, partition)| partition.is_fat())
    else {
        loop {
            handle.update_stats();
            Timer::after_secs(1).await;
        }
    };
    let Ok(storage) = mbr.into_partition(partition_index).await else {
        loop {
            handle.update_stats();
            Timer::after_secs(1).await;
        }
    };
    let Ok(filesystem) =
        embedded_fatfs::FileSystem::new(storage, embedded_fatfs::FsOptions::new()).await
    else {
        loop {
            handle.update_stats();
            Timer::after_secs(1).await;
        }
    };
    let fs = FILESYSTEM.init(filesystem);
    let mut current_file: Option<FatFile> = None;
    loop {
        let selected = embassy_futures::select::select(
            embassy_futures::select::select(FILE_OP_QUEUE.receive(), MUSIC_LIST_QUEUE.receive()),
            PLAYBACK_REQUESTS.receive(),
        )
        .await;
        match selected {
            embassy_futures::select::Either::First(file_request) => match file_request {
                embassy_futures::select::Either::First(request) => {
                    FILE_OP_REPLY.signal(handle_file_op(fs, request).await);
                }
                embassy_futures::select::Either::Second(()) => {
                    MUSIC_LIST_REPLY.signal(handle_list(fs, b"MUSIC", 0).await);
                }
            },
            embassy_futures::select::Either::Second(request) => {
                let reply = match request {
                    SdPlaybackRequest::Open { path, path_len } => {
                        let Some(name) = core::str::from_utf8(&path[..path_len]).ok() else {
                            PLAYBACK_REPLIES.send(SdPlaybackReply::Failed).await;
                            continue;
                        };
                        current_file = fs.root_dir().open_file(name).await.ok();
                        let Some(file) = current_file.as_mut() else {
                            PLAYBACK_REPLIES.send(SdPlaybackReply::Failed).await;
                            continue;
                        };
                        let mut riff = [0u8; 12];
                        if file.read(&mut riff).await.ok() != Some(riff.len())
                            || &riff[..4] != b"RIFF"
                            || &riff[8..] != b"WAVE"
                        {
                            current_file = None;
                            SdPlaybackReply::Failed
                        } else {
                            let mut format = 0u16;
                            let mut channels = 0u16;
                            let mut sample_rate = 0u32;
                            let mut bits = 0u16;
                            let mut found_data = false;
                            for _ in 0..32 {
                                let mut chunk = [0u8; 8];
                                if file.read(&mut chunk).await.ok() != Some(chunk.len()) {
                                    break;
                                }
                                let size =
                                    u32::from_le_bytes(chunk[4..8].try_into().unwrap()) as i64;
                                if &chunk[..4] == b"fmt " {
                                    if size < 16 {
                                        break;
                                    }
                                    let mut fmt = [0u8; 16];
                                    if file.read(&mut fmt).await.ok() != Some(fmt.len()) {
                                        break;
                                    }
                                    format = u16::from_le_bytes([fmt[0], fmt[1]]);
                                    channels = u16::from_le_bytes([fmt[2], fmt[3]]);
                                    sample_rate = u32::from_le_bytes(fmt[4..8].try_into().unwrap());
                                    bits = u16::from_le_bytes([fmt[14], fmt[15]]);
                                    if size > 16
                                        && file.seek(SeekFrom::Current(size - 16)).await.is_err()
                                    {
                                        break;
                                    }
                                } else if &chunk[..4] == b"data" {
                                    found_data = true;
                                    break;
                                } else if file.seek(SeekFrom::Current(size)).await.is_err() {
                                    break;
                                }
                                if size & 1 != 0 && file.seek(SeekFrom::Current(1)).await.is_err() {
                                    break;
                                }
                            }
                            if found_data
                                && format == 1
                                && (channels == 1 || channels == 2)
                                && sample_rate == 44_100
                                && bits == 16
                            {
                                SdPlaybackReply::Opened { channels }
                            } else {
                                current_file = None;
                                SdPlaybackReply::Failed
                            }
                        }
                    }
                    SdPlaybackRequest::Read => {
                        let mut data = [0u8; AUDIO_READ_BYTES];
                        match current_file.as_mut() {
                            Some(file) => match file.read(&mut data).await {
                                Ok(bytes) => SdPlaybackReply::Data {
                                    bytes,
                                    end: bytes == 0,
                                    data,
                                },
                                Err(_) => SdPlaybackReply::Failed,
                            },
                            None => SdPlaybackReply::Failed,
                        }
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
                PLAYBACK_REPLIES.send(reply).await;
            }
        }
        handle.update_stats();
    }
}
