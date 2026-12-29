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

// Weak so binaries without `overlay.x` (like `kameno-rescue`) link cleanly with 0.
core::arch::global_asm!(".weak kameno_ps1_bss_end");

/// Map PSRAM and give it to the allocator. Call once, before allocating.
pub fn init(psram: PSRAM<'static>) {
    let psram = esp_hal::psram::Psram::new(psram, esp_hal::psram::PsramConfig::default());
    let (mut start, mut size) = psram.raw_parts();
    // Reserve `.ps1.bss` placed at the start of PSRAM_BSS (see main/overlay.x).
    unsafe extern "C" {
        static kameno_ps1_bss_end: u8;
    }
    let raw_end = (&raw const kameno_ps1_bss_end) as usize;
    let ps1_end = if raw_end != 0 { (raw_end + 0xFFFF) & !0xFFFF } else { 0 };
    let start_addr = start as usize;
    if ps1_end > start_addr && ps1_end < start_addr + size {
        let skip = ps1_end - start_addr;
        // SAFETY: `ps1_end` lies within the mapped PSRAM range.
        start = unsafe { start.add(skip) };
        size -= skip;
    }
    // SAFETY: `[start, start + size)` is mapped, unused PSRAM.
    unsafe {
        HEAP.add_region(esp_alloc::HeapRegion::new(
            start,
            size,
            esp_alloc::MemoryCapability::External.into(),
        ));
    }
}

pub fn heap_stats() -> HeapStats {
    HeapStats { free: HEAP.free(), used: HEAP.used() }
}
