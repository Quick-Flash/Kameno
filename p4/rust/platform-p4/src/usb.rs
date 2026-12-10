/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! USB CDC link for the host protocol. Stub until the USB device driver
//! exists (PLAN.md "Later"): `cdc_init` fails, so the protocol task logs and
//! exits.

/// Bring up the CDC device. Returns 0 on success, nonzero on failure.
pub fn cdc_init() -> i32 {
    -1
}

/// Queue `data` for the host. Returns the bytes accepted (0 if the queue is full).
pub fn cdc_write(_data: &[u8]) -> i32 {
    0
}
