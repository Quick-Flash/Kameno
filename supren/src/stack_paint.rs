/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Core0 stack high-water-mark measurement.
//!
//! There is no debug probe on this hardware, so a stack overflow is
//! invisible: the cooperative executor just stops, with no panic and no
//! defmt output (the corrupted memory is typically the next thing below the
//! stack, not the code that overflowed it). To measure real stack usage
//! without a probe: paint the unused portion of the stack with a sentinel
//! pattern at boot, then on the *next* boot (after a freeze + reset, SRAM
//! survives a RUN-pin reset) scan how far into that region the previous
//! run's stack reached before repainting for the current run.

const SENTINEL: u32 = 0xACAC_ACAC;
// Don't paint right up to the live stack pointer — leave headroom for the
// frames currently executing this function and its callers.
const MARGIN: usize = 512;

unsafe extern "C" {
    static __sheap: u8;
    static _stack_start: u8;
}

/// Returns the previous run's peak core0 stack usage in bytes (measured down
/// from `_stack_start`), then repaints the currently-unused stack region with
/// `SENTINEL` so the *next* boot can measure this run.
pub fn measure_and_repaint() -> u32 {
    let heap_end = core::ptr::addr_of!(__sheap) as usize;
    let stack_start = core::ptr::addr_of!(_stack_start) as usize;

    let sp: usize;
    unsafe {
        core::arch::asm!("mov {}, sp", out(reg) sp, options(nomem, nostack, preserves_flags));
    }
    let paint_end = sp.saturating_sub(MARGIN);

    // Scan upward from the heap/stack boundary for the first word that no
    // longer holds the sentinel — that marks how deep the previous run's
    // stack reached.
    let mut addr = heap_end;
    let used = loop {
        if addr + 4 > stack_start {
            break 0;
        }
        let word = unsafe { core::ptr::read_volatile(addr as *const u32) };
        if word != SENTINEL {
            break (stack_start - addr) as u32;
        }
        addr += 4;
    };

    // Repaint the currently-unused region for this run.
    let mut addr = heap_end;
    while addr + 4 <= paint_end {
        unsafe { core::ptr::write_volatile(addr as *mut u32, SENTINEL) };
        addr += 4;
    }

    used
}
