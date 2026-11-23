/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SD card access: listing and changes over the serial protocol, and uploads
//! through USB drive mode (the protocol has no file write).

pub mod drive;

use std::time::Duration;

use supren_protocol::body::{
    ErrorBody, FileEntryBody, FileListBody, FileListDoneBody, PathBody, RenameBody, StatusBody,
    decode_body, encode_body,
};
use supren_protocol::file_ops::FILE_PATH_MAX_LEN;
use supren_protocol::frame::MAX_PAYLOAD_SIZE;
use supren_protocol::messages::MessageType;

use crate::device::{Device, Frame};

#[derive(Clone, Debug, PartialEq)]
pub struct FileEntry {
    pub name: String,
    pub size: u32,
    pub is_dir: bool,
}

/// One page of a directory.
pub struct Page {
    pub entries: Vec<FileEntry>,
    /// Where the next page starts, when there is one.
    pub next: Option<u16>,
}

macro_rules! encode {
    ($body:expr) => {{
        let mut buf = [0_u8; MAX_PAYLOAD_SIZE];
        encode_body($body, &mut buf).and_then(|n| buf.get(..n).map(<[u8]>::to_vec))
    }};
}

/// `music` + `race.wav` → `music/race.wav`; the root is the empty path.
pub fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

fn path_bytes(path: &str) -> Result<&[u8], String> {
    (path.len() <= FILE_PATH_MAX_LEN)
        .then_some(path.as_bytes())
        .ok_or_else(|| format!("Paths are limited to {FILE_PATH_MAX_LEN} bytes"))
}

fn error_name(code: u8) -> &'static str {
    match code {
        5 => "out of range",
        8 => "storage failed",
        11 => "not found",
        12 => "the card is full",
        13 => "the path is too long",
        14 => "the file is busy",
        16 => "the folder is not empty",
        17 => "it already exists",
        _ => "the radio refused",
    }
}

fn refused(what: &str, frame: &Frame) -> String {
    let code = decode_body::<ErrorBody>(&frame.payload).map_or(0, |e| e.code);
    format!("{what}: {}", error_name(code))
}

pub fn list(device: &Device, dir: &str, start_index: u16) -> Result<Page, String> {
    let payload = encode!(&FileListBody {
        path: path_bytes(dir)?,
        start_index,
    })
    .ok_or("Path too long")?;
    let frames = device.request(
        MessageType::FileListReq,
        payload,
        Box::new(|f| f.msg_type != MessageType::FileEntry as u8),
        Duration::from_secs(5),
    )?;
    let malformed = || "The radio sent a malformed listing".to_string();
    let (last, entries) = frames.split_last().ok_or_else(malformed)?;
    if last.msg_type == MessageType::Error as u8 {
        return Err(refused("Cannot list the folder", last));
    }
    let done: FileListDoneBody = decode_body(&last.payload).ok_or_else(malformed)?;
    let entries = entries
        .iter()
        .map(|f| {
            let body: FileEntryBody = decode_body(&f.payload)?;
            Some(FileEntry {
                name: String::from_utf8_lossy(body.name).into_owned(),
                size: body.size,
                is_dir: body.is_dir,
            })
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(malformed)?;
    if usize::from(done.total_returned) != entries.len() {
        return Err("The listing was incomplete".into());
    }
    Ok(Page {
        entries,
        next: done.has_more.then_some(done.next_start_index),
    })
}

/// Entries read from one folder at most; a larger folder shows its first ones.
pub const FOLDER_LIMIT: usize = 4096;

/// Lists a whole folder, page by page. Returns the entries and whether the
/// folder had more than [`FOLDER_LIMIT`].
pub fn list_all(device: &Device, dir: &str) -> Result<(Vec<FileEntry>, bool), String> {
    let mut entries = Vec::new();
    let mut start = 0;
    loop {
        let page = list(device, dir, start)?;
        entries.extend(page.entries);
        match page.next {
            Some(next) if entries.len() < FOLDER_LIMIT && next > start => start = next,
            Some(_) => return Ok((entries, true)),
            None => return Ok((entries, false)),
        }
    }
}

/// Sends a request answered by one status frame.
fn status(
    device: &Device,
    msg_type: MessageType,
    payload: Vec<u8>,
    ok: MessageType,
    what: &str,
) -> Result<(), String> {
    let frames = device.request(
        msg_type,
        payload,
        Box::new(|_| true),
        Duration::from_secs(5),
    )?;
    match frames.last() {
        Some(f)
            if f.msg_type == ok as u8
                && decode_body::<StatusBody>(&f.payload).is_some_and(|s| s.status == 0) =>
        {
            Ok(())
        }
        Some(f) if f.msg_type == MessageType::Error as u8 => Err(refused(what, f)),
        _ => Err(format!("{what}: no answer from the radio")),
    }
}

pub fn delete(device: &Device, path: &str) -> Result<(), String> {
    let payload = encode!(&PathBody {
        path: path_bytes(path)?
    })
    .ok_or("Path too long")?;
    status(
        device,
        MessageType::FileDeleteReq,
        payload,
        MessageType::FileDeleteResp,
        "Cannot delete",
    )
}

pub fn mkdir(device: &Device, path: &str) -> Result<(), String> {
    let payload = encode!(&PathBody {
        path: path_bytes(path)?
    })
    .ok_or("Path too long")?;
    status(
        device,
        MessageType::FileMkdirReq,
        payload,
        MessageType::FileMkdirResp,
        "Cannot create the folder",
    )
}

pub fn rename(device: &Device, old: &str, new: &str) -> Result<(), String> {
    let payload = encode!(&RenameBody {
        old_path: path_bytes(old)?,
        new_path: path_bytes(new)?,
    })
    .ok_or("Path too long")?;
    status(
        device,
        MessageType::FileRenameReq,
        payload,
        MessageType::FileRenameResp,
        "Cannot rename",
    )
}

/// Asks for USB drive mode, or back. A lost reply can mean the radio already
/// switched, so only an explicit refusal is an error.
pub fn set_drive_mode(device: &Device, on: bool) -> Result<(), String> {
    let (request, reply) = if on {
        (
            MessageType::EnterMassStorageReq,
            MessageType::EnterMassStorageResp,
        )
    } else {
        (
            MessageType::ExitMassStorageReq,
            MessageType::ExitMassStorageResp,
        )
    };
    match device.request(
        request,
        Vec::new(),
        Box::new(|_| true),
        Duration::from_secs(3),
    ) {
        Ok(frames) => match frames.last() {
            Some(f)
                if f.msg_type == reply as u8
                    && decode_body::<StatusBody>(&f.payload).is_some_and(|s| s.status == 0) =>
            {
                Ok(())
            }
            Some(f) if f.msg_type == MessageType::Error as u8 => Err(refused("USB drive mode", f)),
            _ => Ok(()),
        },
        Err(_) => Ok(()),
    }
}
