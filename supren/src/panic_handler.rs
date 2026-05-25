/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicBool, Ordering};

const CRASH_MAGIC: u32 = 0x43525348; // "CRSH"

#[repr(C)]
struct CrashRecord {
    magic: u32,
    count: u32,
    // upper 16 bits: FNV-16 of source file path; lower 16 bits: line number
    info: u32,
}

#[unsafe(link_section = ".uninit")]
static mut CRASH_RECORD: MaybeUninit<CrashRecord> = MaybeUninit::uninit();

// Re-entrancy guard: prevents a nested panic inside the handler itself.
static PANICKING: AtomicBool = AtomicBool::new(false);

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    // If we're already in a panic (e.g. defmt triggered one), just spin.
    if PANICKING.swap(true, Ordering::Relaxed) {
        loop {
            core::hint::spin_loop();
        }
    }

    // Disable all maskable interrupts to prevent ISR re-entry.
    unsafe {
        core::arch::asm!("cpsid i", options(nomem, nostack));
    }

    let info_word = if let Some(loc) = info.location() {
        let file_hash = fnv16(loc.file().as_bytes());
        let line = (loc.line() as u16).saturating_add(0); // truncate to u16
        ((file_hash as u32) << 16) | (line as u32)
    } else {
        0
    };

    // Read previous record (if valid) to preserve crash count across resets.
    let old_count = unsafe {
        let r = (core::ptr::addr_of!(CRASH_RECORD) as *const CrashRecord).read();
        if r.magic == CRASH_MAGIC { r.count } else { 0 }
    };

    unsafe {
        (core::ptr::addr_of_mut!(CRASH_RECORD) as *mut CrashRecord).write(CrashRecord {
            magic: CRASH_MAGIC,
            count: old_count.saturating_add(1),
            info: info_word,
        });
    }

    if let Some(loc) = info.location() {
        defmt::error!("PANIC at {}:{}", loc.file(), loc.line());
    } else {
        defmt::error!("PANIC (no location)");
    }

    loop {
        unsafe {
            core::arch::asm!("bkpt #0", options(nomem, nostack));
        }
    }
}

fn fnv16(data: &[u8]) -> u16 {
    let mut hash: u32 = 2_166_136_261;
    for &b in data {
        hash ^= b as u32;
        hash = hash.wrapping_mul(16_777_619);
    }
    ((hash >> 16) ^ (hash & 0xFFFF)) as u16
}

/// Read crash telemetry from the `.uninit` record that persists across soft resets.
/// Returns `(crash_count, crash_info)` where `crash_info` is
/// `(fnv16(file) << 16) | line_number`.
pub fn read_crash_record() -> (u32, u32) {
    unsafe {
        let r = (core::ptr::addr_of!(CRASH_RECORD) as *const CrashRecord).read();
        if r.magic == CRASH_MAGIC {
            (r.count, r.info)
        } else {
            (0, 0)
        }
    }
}
