/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// No-op defmt logger for builds where no transport is selected.
// Satisfies the linker requirement for _defmt_acquire/_defmt_release/_defmt_write
// without emitting any output. All defmt! calls compile away to nothing.

#[defmt::global_logger]
struct NopLogger;

unsafe impl defmt::Logger for NopLogger {
    fn acquire() {}
    unsafe fn flush() {}
    unsafe fn release() {}
    unsafe fn write(_bytes: &[u8]) {}
}
