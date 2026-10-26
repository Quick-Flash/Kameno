/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![cfg_attr(not(test), no_std)]
#![allow(dead_code)]
#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(non_upper_case_globals)]
#![allow(unused_assignments)]
#![allow(unused_mut)]
// C2Rust output keeps Rust callback pointers inside opaque `nes_t` and models
// libc FILE handles as separate opaque stubs across modules.
#![allow(clashing_extern_declarations, improper_ctypes, unused_variables)]
#![feature(extern_types)]

#[macro_use]
extern crate c2rust_bitfields;

pub mod bench;
pub mod bus;
pub mod cartridge;
pub mod instance;
pub use instance::{BatteryError, Host, InitError, Nes};
#[cfg(test)]
mod cpu_test_bus;
#[cfg(test)]
mod cpu_vectors;
pub mod nes;
pub mod nes_apu;
pub mod nes_cpu;
pub mod nes_default;
pub mod nes_mapper;
pub mod nes_ppu;
pub mod nes_rom;
pub mod nes_state;
pub mod output;
