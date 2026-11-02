/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Music-player control/status statics, driven by the on-device Music page
//! (`display_task`) and served by `audio_task`'s playback loop
//! (`tasks::audio`). The command/status types themselves live in
//! `supren_core::playback` since `UiRenderer` (a separate library crate)
//! needs them too — this module only owns the cross-task `Signal`s, the
//! same split already used for `CpuStats`/`CPU_STATE`.

use core::sync::atomic::AtomicU32;

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;

pub use supren_core::playback::{NowPlaying, PlaybackCommand};

/// Producer: `display_task` (UI thread), on button press. Consumer:
/// `audio_task`'s playback driver loop. Only the latest command matters —
/// same "one outstanding thing" idiom as `FILE_OP_REPLY`.
pub static PLAYBACK_CONTROL: Signal<CriticalSectionRawMutex, PlaybackCommand> = Signal::new();

/// Producer: `audio_task`'s playback driver loop, on every state change.
/// Consumer: `display_task`, polled once per frame via `try_take()` (same
/// idiom as `CPU_STATE`) and cached locally — not a locked Mutex.
pub static NOW_PLAYING: Signal<CriticalSectionRawMutex, NowPlaying> = Signal::new();

/// Length of the open track in seconds; set when it opens.
pub static TRACK_LENGTH_S: AtomicU32 = AtomicU32::new(0);
/// 44.1 kHz frames of the open track read so far; reset when it opens.
pub static TRACK_FRAMES: AtomicU32 = AtomicU32::new(0);
