// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The memory functions every copy calls. esp-rom-sys sets their names to the
//! ROM's, so kameno-p4/mem.x sets them again, to these.
//! In internal RAM: they also run while the flash cannot be read.

use kameno_pie::copy;

/// # Safety
///
/// As C's `memcpy`.
#[unsafe(no_mangle)]
#[esp_hal::ram]
unsafe extern "C" fn kameno_memcpy(to: *mut u8, from: *const u8, len: usize) -> *mut u8 {
    // SAFETY: passed on to the caller.
    unsafe { copy::copy(to, from, len) };
    to
}

/// # Safety
///
/// As C's `memmove`.
#[unsafe(no_mangle)]
#[esp_hal::ram]
unsafe extern "C" fn kameno_memmove(to: *mut u8, from: *const u8, len: usize) -> *mut u8 {
    // SAFETY: passed on to the caller.
    unsafe { copy::copy_overlapping(to, from, len) };
    to
}

/// # Safety
///
/// As C's `memset`.
#[unsafe(no_mangle)]
#[esp_hal::ram]
unsafe extern "C" fn kameno_memset(to: *mut u8, value: i32, len: usize) -> *mut u8 {
    // SAFETY: passed on to the caller.
    unsafe { copy::set(to, value as u8, len) };
    to
}
