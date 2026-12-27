/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The Super Nintendo: [`Console`] runs a game a frame at a time.
//!
//! A fork of [snesemu](https://github.com/emuforge/snesemu) at 953f345, which is MPL-2.0 too. See
//! `ATTRIBUTION.md` for what it rests on, and what was changed.
#![no_std]
#![deny(unsafe_code)]

extern crate alloc;
#[cfg(test)]
#[macro_use]
extern crate std;

mod boot;
mod bus;
pub mod cartridge;
mod cadence;
mod chip;
mod console;
pub mod cpu;
mod dma;
pub mod dsp;
mod cx4;
mod dsp1;
mod gsu;
pub mod input;
mod math;
mod painter;
pub mod ppu;
mod sa1;
mod sdd1;
mod screens;
mod sound;
mod sound_side;
pub mod spc;
#[cfg(feature = "jit")]
mod translated;

pub use cadence::Cadence;
pub use console::Console;
pub use painter::{Log, Painter};
pub use ppu::Picture;
pub use screens::{Screens, Showing, Shown};
pub use sound_side::SoundSide;
