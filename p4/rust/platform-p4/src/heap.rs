/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Rust's heap (`alloc`), in PSRAM through `esp-alloc`. Only occasional
//! large, short-lived work uses it; the firmware's steady state allocates
//! nothing.

use esp_alloc::HEAP;
use esp_hal::peripherals::PSRAM;

/// Heap usage in bytes.
#[derive(Clone, Copy, Debug)]
pub struct HeapStats {
    pub free: usize,
    pub used: usize,
}

/// Map PSRAM and give it to the allocator. Call once, before allocating.
pub fn init(psram: PSRAM<'static>) {
    esp_alloc::psram_allocator!(psram, esp_hal::psram);
}

pub fn heap_stats() -> HeapStats {
    HeapStats { free: HEAP.free(), used: HEAP.used() }
}
