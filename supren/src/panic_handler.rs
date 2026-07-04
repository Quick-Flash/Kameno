/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicBool, Ordering};

const CRASH_MAGIC: u32 = 0x43525348; // "CRSH" — Rust panic (info = file-hash<<16 | line)
const HARDFAULT_MAGIC: u32 = 0x48464C54; // "HFLT" — hard fault (info = faulting PC)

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

    write_crash_record(CRASH_MAGIC, info_word);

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

/// Writes the crash record, preserving the crash count across resets
/// (a prior valid record of either kind carries its count over).
fn write_crash_record(magic: u32, info: u32) {
    let old_count = unsafe {
        let r = (core::ptr::addr_of!(CRASH_RECORD) as *const CrashRecord).read();
        if r.magic == CRASH_MAGIC || r.magic == HARDFAULT_MAGIC {
            r.count
        } else {
            0
        }
    };
    unsafe {
        (core::ptr::addr_of_mut!(CRASH_RECORD) as *mut CrashRecord).write(CrashRecord {
            magic,
            count: old_count.saturating_add(1),
            info,
        });
    }
}

/// Hard faults (bus errors, wild pointers, miscompiled traps) never reach the
/// panic handler — and `panic = "immediate-abort"` means even panics don't.
/// Capture the faulting PC *and* LR: a wild jump (e.g. through a null
/// function pointer) faults with PC at the bogus target, and LR then names
/// the call site. LR is stored in the count slot (its low 31 bits — flash
/// and RAM addresses never use bit 31, which stays the hard-fault flag).
/// Decode against the matching unstripped build with `llvm-objdump`.
#[cortex_m_rt::exception]
unsafe fn HardFault(frame: &cortex_m_rt::ExceptionFrame) -> ! {
    unsafe {
        core::arch::asm!("cpsid i", options(nomem, nostack));
    }
    let lr = frame.lr();
    unsafe {
        (core::ptr::addr_of_mut!(CRASH_RECORD) as *mut CrashRecord).write(CrashRecord {
            magic: HARDFAULT_MAGIC,
            count: lr & 0x7FFF_FFFF,
            info: frame.pc(),
        });
    }
    loop {
        core::hint::spin_loop();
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
/// Returns `(crash_count, crash_info)`. For a panic, `crash_info` is
/// `(fnv16(file) << 16) | line_number` and `crash_count` counts crashes.
/// For a hard fault, `crash_info` is the faulting PC and `crash_count` is
/// the fault-time LR (call site) with the top bit set as the marker.
pub fn read_crash_record() -> (u32, u32) {
    unsafe {
        let r = (core::ptr::addr_of!(CRASH_RECORD) as *const CrashRecord).read();
        match r.magic {
            CRASH_MAGIC => (r.count, r.info),
            HARDFAULT_MAGIC => (r.count | 0x8000_0000, r.info),
            _ => (0, 0),
        }
    }
}
