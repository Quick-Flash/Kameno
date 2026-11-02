/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Music-player command/status types, shared between the on-device UI
//! (`UiRenderer`, this crate) and the firmware task that drives playback
//! (`supren::tasks::audio`/`playback`). Pure data types only — the
//! `Signal`s carrying these live in the firmware binary crate, since that's
//! where cross-task static wiring happens (same split as `CpuStats`, defined
//! in `task-runtime`, with its `Signal` static in the firmware board file).

use supren_no_panic::no_panic;
use supren_protocol::file_ops::{FILE_NAME_MAX_LEN, FILE_PATH_MAX_LEN};

#[derive(Clone, Copy)]
pub enum PlaybackCommand {
    /// Play this path from the beginning. `shuffle` seeds the driver's
    /// auto-continue flag going forward.
    Play {
        path: [u8; FILE_PATH_MAX_LEN],
        path_len: usize,
        shuffle: bool,
    },
    /// Pick and play a new random `/MUSIC` track right now; also sets
    /// shuffle = true going forward. Used by "Shuffle All" and by "skip
    /// next" while shuffle is already on.
    ShuffleNext,
    /// Live update to the shuffle flag only — does not interrupt whatever
    /// is currently streaming, only governs the next natural end-of-track.
    SetShuffle(bool),
    /// Pause whatever's playing (if anything); the track stays open.
    Stop,
    /// Continue the paused track where it stopped, or replay the last
    /// track from the start once it has ended.
    Resume,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PlaybackStatus {
    Stopped,
    Playing,
}

#[derive(Clone, Copy)]
pub struct NowPlaying {
    pub status: PlaybackStatus,
    pub shuffle: bool,
    pub name: [u8; FILE_NAME_MAX_LEN],
    pub name_len: usize,
}

impl NowPlaying {
    pub const fn stopped(shuffle: bool) -> Self {
        Self {
            status: PlaybackStatus::Stopped,
            shuffle,
            name: [0u8; FILE_NAME_MAX_LEN],
            name_len: 0,
        }
    }

    /// The valid part of `name`.
    #[inline]
    #[no_panic]
    pub fn name_bytes(&self) -> &[u8] {
        crate::ui::text::prefix(&self.name, self.name_len)
    }

    pub fn playing(name: &[u8], shuffle: bool) -> Self {
        let mut buf = [0u8; FILE_NAME_MAX_LEN];
        let len = name.len().min(FILE_NAME_MAX_LEN);
        buf[..len].copy_from_slice(&name[..len]);
        Self {
            status: PlaybackStatus::Playing,
            shuffle,
            name: buf,
            name_len: len,
        }
    }
}
