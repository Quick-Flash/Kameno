/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Message bodies: the payload of each frame, encoded with postcard.
//!
//! Firmware and host (Supren's desktop GUI) use these same types, so a field is defined once.
//! Variable-length data (values, paths, names) is a length-prefixed `&[u8]` borrowed from
//! the payload; the firmware copies it into fixed arrays, the host into owned buffers.
//! The frame's `msg_type` says which body a payload holds.

use core::marker::PhantomData;
use serde::{Deserialize, Serialize};
use kameno_no_panic::no_panic;

/// Encodes `body` into `buf`. `None` if it does not fit.
#[no_panic]
pub fn encode_body<T: Serialize>(body: &T, buf: &mut [u8]) -> Option<usize> {
    postcard::to_slice(body, buf)
        .ok()
        .map(|written| written.len())
}

/// Decodes a body from a frame payload. `None` if the payload is malformed or has
/// trailing bytes.
#[no_panic]
pub fn decode_body<'a, T: Deserialize<'a>>(payload: &'a [u8]) -> Option<T> {
    match postcard::take_from_bytes(payload) {
        Ok((body, [])) => Some(body),
        _ => None,
    }
}

/// A request that names one entity: `Describe`, `Get`, `Read`, `Unsubscribe`, `Reset`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdBody {
    pub id: u16,
}

/// An entity id and a value: `Set` request, `GetResp`/`ReadResp` response.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValueBody<'a> {
    pub id: u16,
    #[serde(borrow)]
    pub value: &'a [u8],
}

/// `SetInstance`: write to one instance of an entity without changing the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetInstanceBody<'a> {
    pub instance_idx: u8,
    pub id: u16,
    #[serde(borrow)]
    pub value: &'a [u8],
}

/// `Subscribe`: send `Event`s for `id` at most `rate_hz` times a second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubscribeBody {
    pub id: u16,
    pub rate_hz: u16,
}

/// `SetMultiple` is one or more of these back to back (see [`Items`]).
pub type SetItem<'a> = ValueBody<'a>;

/// Most items a `SetMultiple` request, `ValueChunk` or `ListSubsResp` carries.
pub const SET_MULTIPLE_MAX_ITEMS: usize = 16;
/// Longest value in a `SetMultiple` item, `ValueChunk` item or `Event`.
pub const SET_ITEM_MAX_VALUE: usize = 8;

/// Appends `item` to `buf[len..]`, returning the new length. Messages that carry a list
/// (`SetMultiple`, `ValueChunk`, `ListSubsResp`) are their items encoded back to back with
/// no count; read them with [`Items`].
#[no_panic]
pub fn push_item<T: Serialize>(item: &T, buf: &mut [u8], len: usize) -> Option<usize> {
    let rest = buf.get_mut(len..)?;
    Some(len + encode_body(item, rest)?)
}

/// Iterates the items of a list message. Stops at the first item that does not decode;
/// check [`Items::is_malformed`] after the loop.
pub struct Items<'a, T> {
    rest: &'a [u8],
    malformed: bool,
    item: PhantomData<fn() -> T>,
}

impl<'a, T: Deserialize<'a>> Items<'a, T> {
    #[no_panic]
    pub fn new(payload: &'a [u8]) -> Self {
        Self {
            rest: payload,
            malformed: false,
            item: PhantomData,
        }
    }

    /// True if iteration ended on bytes that were not a whole item.
    #[no_panic]
    pub fn is_malformed(&self) -> bool {
        self.malformed
    }
}

impl<'a, T: Deserialize<'a>> Iterator for Items<'a, T> {
    type Item = T;

    #[no_panic]
    fn next(&mut self) -> Option<T> {
        if self.rest.is_empty() {
            return None;
        }
        match postcard::take_from_bytes(self.rest) {
            Ok((item, tail)) => {
                self.rest = tail;
                Some(item)
            }
            Err(_) => {
                self.malformed = true;
                self.rest = &[];
                None
            }
        }
    }
}

/// `FileList`: list the directory at `path`, starting at entry `start_index`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileListBody<'a> {
    #[serde(borrow)]
    pub path: &'a [u8],
    pub start_index: u16,
}

/// `FileDelete` and `FileMkdir`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathBody<'a> {
    #[serde(borrow)]
    pub path: &'a [u8],
}

/// `FileRename`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenameBody<'a> {
    #[serde(borrow)]
    pub old_path: &'a [u8],
    #[serde(borrow)]
    pub new_path: &'a [u8],
}

/// `FileUpload`: `data` belongs at `offset` in the `total`-byte file `name`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileUploadBody<'a> {
    #[serde(borrow)]
    pub name: &'a [u8],
    pub total: u32,
    pub offset: u32,
    #[serde(borrow)]
    pub data: &'a [u8],
}

/// `FileReadReq`: up to `len` bytes of the file at `path`, from `offset`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileReadBody<'a> {
    #[serde(borrow)]
    pub path: &'a [u8],
    pub offset: u32,
    pub len: u16,
}

/// `FileReadResp`: `data` read at `offset` of the `total`-byte file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileReadRespBody<'a> {
    pub total: u32,
    pub offset: u32,
    #[serde(borrow)]
    pub data: &'a [u8],
}

/// `StartCalibration`: `0` buttons, `1` sticks (see `CalibrationTarget`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalibrationBody {
    pub target: u8,
}

/// `StartGame`: the game's display name, and what to open in it (empty for
/// nothing).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartGameBody<'a> {
    #[serde(borrow)]
    pub name: &'a [u8],
    #[serde(borrow)]
    pub arg: &'a [u8],
}

/// `Error` response. `id` is the entity the request named, when it named one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorBody {
    pub code: u8,
    pub id: Option<u16>,
}

/// A response that is only a result: `ResetAllResp`, `EnterMassStorageResp`,
/// `ExitMassStorageResp`, `StartCalibrationResp`, `StartGameResp` and the file status replies. `0` is success.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusBody {
    pub status: u8,
}

/// `SyncResp`: writes still waiting to reach flash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncBody {
    pub queue_len: u8,
}

/// `GetAllDone`: how many settings were sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoneBody {
    pub total_count: u16,
}

/// `SubResp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubRespBody {
    pub id: u16,
    pub status: u8,
}

/// `SetMultipleResp`: `failed_mask` bit N is set when item N failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetMultipleRespBody {
    pub success_count: u8,
    pub failed_count: u8,
    pub failed_mask: u16,
}

/// `InstanceContext`: precedes the `ValueChunk`s of one entity instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstanceContextBody {
    pub entity_group: u8,
    pub instance_idx: u8,
}

/// `GroupInfo`: display name for one entity group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupInfoBody<'a> {
    pub entity_group: u8,
    #[serde(borrow)]
    pub name: &'a [u8],
}

/// One enum choice in an `EntityInfo` body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnumVariantBody<'a> {
    pub value: u8,
    #[serde(borrow)]
    pub name: &'a [u8],
}

// Serialize static descriptors directly, without building a second variant table.
impl Serialize for crate::entity::EnumVariant {
    #[no_panic]
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let bytes = self.name.as_bytes();
        EnumVariantBody {
            value: self.value,
            name: bytes.get(..31).unwrap_or(bytes),
        }
        .serialize(serializer)
    }
}

/// Firmware serializes `V = &[EnumVariant]`; host decodes `Vec<EnumVariantBody>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityInfoBody<'a, V> {
    pub id: u16,
    pub flags: u8,
    pub entity_group: u8,
    pub field_offset: u16,
    pub constraints: [u8; 16],
    #[serde(borrow)]
    pub name: &'a [u8],
    pub variants: V,
}

/// `FileEntry`: one row of a paginated directory listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntryBody<'a> {
    pub index: u16,
    pub is_dir: bool,
    pub size: u32,
    #[serde(borrow)]
    pub name: &'a [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileListDoneBody {
    pub total_returned: u16,
    pub has_more: bool,
    pub next_start_index: u16,
}

/// `TaskStatFrame`: CPU aggregates for one task over the reporting window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskStatBody<'a> {
    pub index: u8,
    pub core: u8,
    pub cpu_x10: u32,
    pub run_count: u32,
    pub missed_deadlines: u32,
    pub max_lateness_ticks: u32,
    pub max_poll_ticks: u32,
    #[serde(borrow)]
    pub name: &'a [u8],
}
