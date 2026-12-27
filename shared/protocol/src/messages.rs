/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use kameno_no_panic::no_panic;

/// Wire protocol version, sent in the `Hello` response. Bump it when framing or a
/// message body changes; the host refuses a device that reports a different one.
pub const PROTOCOL_VERSION: u16 = 1;

/// Payload of `HelloResp`. `protocol_version` comes first so a host can read it
/// even from a future layout of the fields after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HelloInfo {
    pub protocol_version: u16,
    pub device_id: u32,
    pub fw_version: u32,
    pub schema_hash: u32,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageType {
    HelloReq = 0x01,
    HelloResp = 0x02,

    GetSchemaReq = 0x10,
    EntityInfo = 0x11,
    SchemaDone = 0x12,
    /// Entity group metadata — name for a group id.
    /// Payload: postcard `GroupInfoBody`.
    /// Sent before EntityInfo frames in the GetSchema response stream.
    GroupInfo = 0x13,

    DescribeReq = 0x20,
    DescribeResp = 0x21,

    GetReq = 0x30,
    GetResp = 0x31,

    SetReq = 0x40,
    SetResp = 0x41,
    /// Write a setting to a specific entity instance without changing the active selection.
    /// Payload: postcard `SetInstanceBody`.
    /// Response: SetResp (same format as a normal Set).
    SetInstanceReq = 0x42,

    ReadReq = 0x50,
    ReadResp = 0x51,

    SubReq = 0x60,
    SubResp = 0x61,
    UnsubReq = 0x62,
    ListSubsReq = 0x63,
    ListSubsResp = 0x64,
    Event = 0x65,

    GetAllSettingsReq = 0x70,
    GetAllTelemetryReq = 0x71,
    ValueChunk = 0x72,
    GetAllDone = 0x73,

    SetMultipleReq = 0x74,
    SetMultipleResp = 0x75,

    /// Request all instances of every entity group in one shot.
    /// Response: stream of InstanceContext(group, idx) + ValueChunk(s) per instance, then GetAllDone.
    GetAllInstancesReq = 0x76,
    /// Precedes ValueChunk frames for one entity instance.
    /// Payload: postcard `InstanceContextBody`.
    InstanceContext = 0x77,

    ResetReq = 0x80,
    ResetResp = 0x81,

    ResetAllReq = 0x82,
    ResetAllResp = 0x83,

    SyncReq = 0x90,
    SyncResp = 0x91,

    LogMessage = 0xA0,

    /// Create a directory (or no-op if it already exists) by path.
    /// Payload: postcard `PathBody`.
    FileMkdirReq = 0xA1,
    /// Payload: [status:u8]
    FileMkdirResp = 0xA2,

    /// Rename/move a file or directory in place (same parent directory).
    /// Payload: postcard `RenameBody`.
    FileRenameReq = 0xA3,
    /// Payload: [status:u8]
    FileRenameResp = 0xA4,

    /// Request per-task CPU statistics. Response: stream of `TaskStatFrame` then `GetAllDone`.
    GetTaskStatsReq = 0xC0,
    /// Payload: postcard `TaskStatBody`.
    TaskStatFrame = 0xC1,

    // ── File management (SD card) ──────────────────────────────────────
    /// List a page of a directory. Payload: postcard `FileListBody`.
    /// Empty path means the SD card root. Response: stream of FileEntry then FileListDone.
    FileListReq = 0xB0,
    /// One streamed directory entry.
    /// Payload: postcard `FileEntryBody`.
    FileEntry = 0xB1,
    /// Terminates a FileListReq stream.
    /// Payload: postcard `FileListDoneBody`.
    FileListDone = 0xB2,
    /// Read part of a file. Payload: postcard `FileReadBody`. Response:
    /// `FileReadResp`. Devices that do not support reads answer
    /// `Error(UnknownMessage)`.
    FileReadReq = 0xB3,
    /// Payload: postcard `FileReadRespBody`; `data` is empty at or past the
    /// end of the file.
    FileReadResp = 0xB4,
    /// Delete a file or empty directory by path. Payload: postcard `PathBody`.
    FileDeleteReq = 0xBB,
    /// Payload: [status:u8]
    FileDeleteResp = 0xBC,
    /// Write part of a file, in order. Payload: postcard `FileUploadBody`.
    /// The chunk at offset 0 creates the file (replacing one of that name);
    /// the chunk that reaches `total` stores it. Devices that do not support
    /// uploads answer `Error(UnknownMessage)`.
    FileUploadReq = 0xBD,
    /// Payload: [status:u8], sent once the chunk is accepted.
    FileUploadResp = 0xBE,
    // 0xBF reserved for future file-management messages.
    /// Reboot into mass-storage boot mode: the SD card mounts as a normal
    /// USB drive on the host. No payload.
    EnterMassStorageReq = 0xD0,
    /// Payload: [status:u8]. Sent just before the device self-resets.
    EnterMassStorageResp = 0xD1,
    /// Reboot back into normal firmware from mass-storage boot mode. No payload.
    ExitMassStorageReq = 0xD2,
    /// Payload: [status:u8]. Sent just before the device self-resets.
    ExitMassStorageResp = 0xD3,
    /// Open on-device input calibration. Payload: [target:u8].
    StartCalibrationReq = 0xD4,
    /// Payload: [status:u8].
    StartCalibrationResp = 0xD5,
    /// Open a game by its display name. Payload: [name:bytes, arg:bytes];
    /// the Game Boy entry starts the ROM file `arg` when it is not empty.
    StartGameReq = 0xD6,
    /// Payload: [status:u8]; `1` when no game has that name.
    StartGameResp = 0xD7,

    Error = 0xFF,
}

impl MessageType {
    #[no_panic]
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0x01 => Some(Self::HelloReq),
            0x02 => Some(Self::HelloResp),
            0x10 => Some(Self::GetSchemaReq),
            0x11 => Some(Self::EntityInfo),
            0x12 => Some(Self::SchemaDone),
            0x13 => Some(Self::GroupInfo),
            0x20 => Some(Self::DescribeReq),
            0x21 => Some(Self::DescribeResp),
            0x30 => Some(Self::GetReq),
            0x31 => Some(Self::GetResp),
            0x40 => Some(Self::SetReq),
            0x41 => Some(Self::SetResp),
            0x42 => Some(Self::SetInstanceReq),
            0x50 => Some(Self::ReadReq),
            0x51 => Some(Self::ReadResp),
            0x60 => Some(Self::SubReq),
            0x61 => Some(Self::SubResp),
            0x62 => Some(Self::UnsubReq),
            0x63 => Some(Self::ListSubsReq),
            0x64 => Some(Self::ListSubsResp),
            0x65 => Some(Self::Event),
            0x70 => Some(Self::GetAllSettingsReq),
            0x71 => Some(Self::GetAllTelemetryReq),
            0x72 => Some(Self::ValueChunk),
            0x73 => Some(Self::GetAllDone),
            0x74 => Some(Self::SetMultipleReq),
            0x75 => Some(Self::SetMultipleResp),
            0x76 => Some(Self::GetAllInstancesReq),
            0x77 => Some(Self::InstanceContext),
            0x80 => Some(Self::ResetReq),
            0x81 => Some(Self::ResetResp),
            0x82 => Some(Self::ResetAllReq),
            0x83 => Some(Self::ResetAllResp),
            0x90 => Some(Self::SyncReq),
            0x91 => Some(Self::SyncResp),
            0xA0 => Some(Self::LogMessage),
            0xA1 => Some(Self::FileMkdirReq),
            0xA2 => Some(Self::FileMkdirResp),
            0xA3 => Some(Self::FileRenameReq),
            0xA4 => Some(Self::FileRenameResp),
            0xC0 => Some(Self::GetTaskStatsReq),
            0xC1 => Some(Self::TaskStatFrame),
            0xB0 => Some(Self::FileListReq),
            0xB1 => Some(Self::FileEntry),
            0xB2 => Some(Self::FileListDone),
            0xB3 => Some(Self::FileReadReq),
            0xB4 => Some(Self::FileReadResp),
            0xBB => Some(Self::FileDeleteReq),
            0xBC => Some(Self::FileDeleteResp),
            0xBD => Some(Self::FileUploadReq),
            0xBE => Some(Self::FileUploadResp),
            0xD0 => Some(Self::EnterMassStorageReq),
            0xD1 => Some(Self::EnterMassStorageResp),
            0xD2 => Some(Self::ExitMassStorageReq),
            0xD3 => Some(Self::ExitMassStorageResp),
            0xD4 => Some(Self::StartCalibrationReq),
            0xD5 => Some(Self::StartCalibrationResp),
            0xD6 => Some(Self::StartGameReq),
            0xD7 => Some(Self::StartGameResp),
            0xFF => Some(Self::Error),
            _ => None,
        }
    }
}

/// Each received frame is a new request. `seq` correlates responses, not retries.
/// Host retries connection/Hello only; it never automatically resends mutations.
/// Settings writes/resets can enqueue flash writes or switch the active profile.
/// File mutations, calibration and boot-mode changes also have side effects;
/// after a lost reply, inspect device state before issuing another mutation.
#[derive(Debug)]
pub enum Request {
    Hello,
    GetSchema,
    Describe {
        id: u16,
    },
    Get {
        id: u16,
    },
    Set {
        id: u16,
        value: [u8; crate::entity::MAX_BYTES_LEN],
        len: usize,
    },
    SetInstance {
        instance_idx: u8,
        id: u16,
        value: [u8; crate::entity::MAX_BYTES_LEN],
        len: usize,
    },
    Read {
        id: u16,
    },
    Subscribe {
        id: u16,
        rate_hz: u16,
    },
    Unsubscribe {
        id: u16,
    },
    ListSubscriptions,
    GetAllSettings,
    GetAllTelemetry,
    GetAllInstances,
    SetMultiple {
        count: u8,
        // Array of (id, value_len, value_bytes)
        items: [(u16, u8, [u8; 8]); 16],
    },
    Reset {
        id: u16,
    },
    ResetAll,
    Sync,
    GetTaskStats,
    FileList {
        path: [u8; crate::file_ops::FILE_PATH_MAX_LEN],
        path_len: usize,
        start_index: u16,
    },
    FileDelete {
        path: [u8; crate::file_ops::FILE_PATH_MAX_LEN],
        path_len: usize,
    },
    FileMkdir {
        path: [u8; crate::file_ops::FILE_PATH_MAX_LEN],
        path_len: usize,
    },
    FileRename {
        old_path: [u8; crate::file_ops::FILE_PATH_MAX_LEN],
        old_path_len: usize,
        new_path: [u8; crate::file_ops::FILE_PATH_MAX_LEN],
        new_path_len: usize,
    },
    EnterMassStorage,
    ExitMassStorage,
    StartCalibration {
        target: CalibrationTarget,
    },
    StartGame {
        name: [u8; GAME_NAME_MAX_LEN],
        name_len: usize,
        arg: [u8; GAME_ARG_MAX_LEN],
        arg_len: usize,
    },
}

/// Longest game display name `StartGame` carries.
pub const GAME_NAME_MAX_LEN: usize = 32;
/// Longest `StartGame` argument (Game Boy: a ROM file name in `/GB`).
pub const GAME_ARG_MAX_LEN: usize = 100;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationTarget {
    Buttons = 0,
    Sticks = 1,
}

impl CalibrationTarget {
    #[no_panic]
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Buttons),
            1 => Some(Self::Sticks),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub enum Response {
    Hello {
        device_id: u32,
        fw_version: u32,
        schema_hash: u32,
    },
    Error {
        code: u8,
        id: Option<u16>,
    },
    GetResp {
        id: u16,
        value: [u8; crate::entity::MAX_BYTES_LEN],
        len: usize,
    },
    SetResp {
        id: u16,
    },
    SetMultipleResp {
        success_count: u8,
        failed_count: u8,
        // Bitmap of which items failed (bit N = item N)
        failed_mask: u16,
    },
    ValueChunk {
        count: u8,
        values: [(u16, [u8; 8]); 16],
    },
    GetAllDone {
        total_count: u16,
    },
}

#[repr(u8)]
#[derive(Debug, Clone, Copy)]
pub enum ErrorCode {
    UnknownMessage = 1,
    InvalidEntity = 2,
    ReadOnly = 3,
    WriteOnly = 4,
    OutOfRange = 5,
    NotSubscribable = 6,
    BufferOverflow = 7,
    StorageFailed = 8,
    QueueFull = 10,
    FileNotFound = 11,
    DiskFull = 12,
    PathTooLong = 13,
    FileBusy = 14,
    OffsetMismatch = 15,
    DirectoryNotEmpty = 16,
    AlreadyExists = 17,
}
