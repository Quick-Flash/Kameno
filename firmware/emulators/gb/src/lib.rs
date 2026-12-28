/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(test)]
extern crate std;

pub mod apu;
pub mod bench;
pub mod bus;
pub mod cartridge;
pub mod core;
pub mod cpu;
pub mod lcd;
pub mod link;
pub mod machine;
pub mod peripherals;
#[cfg(test)]
mod sm83_test_bus;
#[cfg(test)]
mod sm83_vectors;
pub mod state;
pub mod system;
#[cfg(test)]
mod system_tests;
pub mod timing;
