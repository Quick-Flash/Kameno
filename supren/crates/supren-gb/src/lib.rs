/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(test)]
extern crate std;

pub mod apu;
pub mod bench;
pub mod peripherals;
pub mod machine;
pub mod cpu;
pub mod lcd;
pub mod bus;
pub mod cartridge;
pub mod core;
#[cfg(test)]
mod sm83_test_bus;
#[cfg(test)]
mod sm83_vectors;
pub mod state;
pub mod system;
pub mod timing;
#[cfg(test)]
mod system_tests;
