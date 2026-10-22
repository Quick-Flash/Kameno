/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![allow(
    dead_code,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals
)]
#![allow(unused_assignments, unused_mut)]
#![feature(extern_types, label_break_value, raw_ref_op)]
#![no_std]

#[cfg(test)]
extern crate std;

#[macro_use]
extern crate c2rust_bitfields;

pub mod apu;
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
pub mod system;
pub mod timing;
#[cfg(test)]
mod system_tests;
