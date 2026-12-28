/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![no_std]

pub mod arm7tdmi;
#[cfg(feature = "jit")]
pub mod jit;

extern crate alloc;

pub mod video;

mod audio;
mod bits;
mod dma;
mod eeprom;
mod machine;
mod psg;
pub mod packed;
mod ram;
mod rtc;
mod save;
mod serial;
mod timer;

pub use machine::{
    AUDIO_FRAME_SAMPLES, AUDIO_RATE, BIOS_SIZE, Boot, CpuStatus, GameBoyAdvance, LoadError, MASTER_CLOCK_HZ,
    IWRAM_WORDS, MAX_ROM_SIZE, RunResult, Work, rom_words,
};
pub use ram::Words;
pub use save::SaveType;
pub use serial::Message as LinkMessage;
pub use video::{FrameRenderer, RenderMode};
