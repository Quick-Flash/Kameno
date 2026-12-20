/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Wire-format constants shared by the file-management messages
//! (`MessageType`'s `0xB0-0xBC` block: list/delete/mkdir/rename on the SD
//! card). Bulk file transfer is handled by mass-storage boot mode instead —
//! see `MessageType::EnterMassStorageReq` — not by chunking data through
//! these messages.

/// Full `/`-separated relative path, e.g. `"MUSIC/ROCK/song.wav"`.
pub const FILE_PATH_MAX_LEN: usize = 128;
/// One directory entry's own name, as returned by a directory listing.
pub const FILE_NAME_MAX_LEN: usize = 64;
/// Max directory entries returned per `FileListReq` page.
pub const FILE_LIST_PAGE_MAX: usize = 32;
