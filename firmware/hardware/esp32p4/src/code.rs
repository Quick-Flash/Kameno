/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Running code written at run time (the GBA block translator). PSRAM is
//! executable in machine mode (esp-hal's PMP locks only internal RAM), so
//! code runs from the address it was written at. Publishing writes the data
//! caches back and invalidates the instruction caches over the range, under
//! esp-hal's cross-core cache lock (vendored esp-hal, `kameno_sync_code`):
//! `fence.i` alone leaves stale lines, such as ones prefetched past the end
//! of code that ran before the next block was written there.

/// Make code written to `addr..addr + len` visible to instruction fetch on
/// both cores. Each core must still run `fence.i` before it jumps there.
pub fn publish(addr: *const u8, len: usize) {
    // SAFETY: the range is the caller's code; write-back and invalidate
    // keep memory contents, and widening to whole lines only affects
    // neighbours' cached copies, which were written back first.
    unsafe { esp_hal::kameno_sync_code(addr as u32, len as u32) };
    // SAFETY: an instruction barrier with no other effect.
    unsafe { core::arch::asm!("fence.i") };
}
