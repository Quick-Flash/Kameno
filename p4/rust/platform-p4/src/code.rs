/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Running code written at run time (the GBA block translator). PSRAM is
//! executable in machine mode (esp-hal's PMP locks only internal RAM), so
//! code runs from the address it was written at; the caches just need
//! syncing: the L1 data cache written back to the unified L2, and both L1
//! instruction caches invalidated, then `fence.i` on each core.

/// Cache line size the range is widened to (the L2's, the largest).
const LINE: usize = 128;
const CACHE_MAP_L1_ICACHE_MASK: u32 = 0b11;
const CACHE_MAP_L1_DCACHE: u32 = 1 << 4;

unsafe extern "C" {
    // Mask-ROM cache routines (addresses from esp-rom-sys's ROM linker script).
    fn Cache_WriteBack_Addr(map: u32, addr: u32, size: u32) -> i32;
    fn Cache_Invalidate_Addr(map: u32, addr: u32, size: u32) -> i32;
}

/// Make code written to `addr..addr + len` visible to instruction fetch on
/// both cores. Each core must still run `fence.i` before it jumps there.
pub fn publish(addr: *const u8, len: usize) {
    let start = addr as usize & !(LINE - 1);
    let end = (addr as usize + len).next_multiple_of(LINE);
    // SAFETY: cache maintenance on a range the caller owns; it writes back
    // and drops cached copies, never changing memory contents.
    unsafe {
        Cache_WriteBack_Addr(CACHE_MAP_L1_DCACHE, start as u32, (end - start) as u32);
        Cache_Invalidate_Addr(CACHE_MAP_L1_ICACHE_MASK, start as u32, (end - start) as u32);
        core::arch::asm!("fence.i");
    }
}

