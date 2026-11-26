/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Rust's heap (`alloc`), in PSRAM through ESP-IDF's `heap_caps`. Only
//! occasional large, short-lived work uses it (software PNG decode); the
//! firmware's steady state allocates nothing.

use core::alloc::{GlobalAlloc, Layout};

const MALLOC_CAP_8BIT: u32 = 1 << 2;
const MALLOC_CAP_SPIRAM: u32 = 1 << 10;

unsafe extern "C" {
    fn heap_caps_aligned_alloc(alignment: usize, size: usize, caps: u32) -> *mut u8;
    fn heap_caps_free(ptr: *mut u8);
}

struct Psram;

// SAFETY: heap_caps is thread-safe; alignments are passed through (at least
// 4, which heap_caps_aligned_alloc requires).
unsafe impl GlobalAlloc for Psram {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: plain allocator call.
        unsafe { heap_caps_aligned_alloc(layout.align().max(4), layout.size(), MALLOC_CAP_SPIRAM | MALLOC_CAP_8BIT) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, _layout: Layout) {
        // SAFETY: `ptr` came from `alloc` above.
        unsafe { heap_caps_free(ptr) }
    }
}

#[global_allocator]
static HEAP: Psram = Psram;
