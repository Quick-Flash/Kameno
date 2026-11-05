/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![cfg_attr(not(test), no_std)]

#[cfg(not(target_os = "none"))]
extern crate alloc;

pub mod bench;
pub mod bus;
pub mod cartridge;
pub mod hooks;
pub mod instance;
pub mod mapper_state;
mod mapper_view;
mod mappers;
pub use instance::{BatteryError, Host, InitError, Nes, NesStorage};
#[cfg(test)]
mod cpu_test_bus;
#[cfg(test)]
mod cpu_vectors;
pub mod nes;
pub mod nes_apu;
pub mod nes_cpu;
pub mod nes_mapper;
pub mod nes_ppu;
pub mod nes_rom;
pub mod output;
pub mod registers;
