/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Stub: flash layout around updates (PLAN.md Later).

/// This chip's revision, major * 100 + minor (v3.0 = 300).
pub fn chip_revision() -> u16 {
    esp_hal::efuse::chip_revision().combined()
}

/// Largest image the update slot holds; 0 means updates are refused.
pub fn update_capacity() -> u32 {
    0
}

/// Restart into the rescue app. Does nothing yet.
pub fn restart_into_rescue() {}

/// Read the running app's partition at `offset`. Always false yet.
pub fn read_running(_offset: u32, _buf: &mut [u8]) -> bool {
    false
}
