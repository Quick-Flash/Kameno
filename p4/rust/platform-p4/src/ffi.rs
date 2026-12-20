/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Heap usage type shared with `platform-idf` (ESP-IDF build, branch crowpanel-idf)'s interface.

/// Heap usage in bytes. On this port, "internal" is unused (0) and "psram"
/// is the whole Rust heap.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct HeapStats {
    pub internal_free: u32,
    pub internal_min_free: u32,
    pub internal_largest: u32,
    pub internal_total: u32,
    pub psram_free: u32,
    pub psram_min_free: u32,
    pub psram_largest: u32,
    pub psram_total: u32,
}
