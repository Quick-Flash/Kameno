/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Kameno platform layer on bare esp-hal (no ESP-IDF, no FreeRTOS).
//!
//! Replaces `platform-idf` module by module, keeping its interface so
//! `supren-p4` barely changes. See PLAN.md step 3.

#![no_std]

extern crate alloc;

pub mod audio;
pub mod backlight;
pub mod board;
pub mod display;
pub mod dma;
pub mod executor;
pub mod ffi;
pub mod gamepad;
pub mod gfx;
pub mod heap;
pub mod logger;
pub mod net;
pub mod offload;
pub mod ota;
pub mod sd;
pub mod storage;
pub mod time;
pub mod touch;
pub mod wifi;

mod task_runtime_hooks;

/// The core this code runs on (0 or 1).
#[inline(always)]
pub fn core_id() -> u8 {
    esp_hal::system::Cpu::current() as u8
}

/// CPU cycle counter (`mcycle`, low 32 bits).
#[inline(always)]
pub fn cycles() -> u32 {
    let c: u32;
    // SAFETY: reads a user-readable counter CSR; no side effects.
    unsafe { core::arch::asm!("csrr {0}, mcycle", out(reg) c) };
    c
}

/// Microseconds since boot (SYSTIMER).
#[inline(always)]
pub fn now_us() -> u64 {
    esp_hal::time::Instant::now().duration_since_epoch().as_micros()
}

/// Current heap usage. Only the PSRAM heap exists here.
pub fn heap_stats() -> ffi::HeapStats {
    let h = heap::heap_stats();
    let psram_free = h.free as u32;
    ffi::HeapStats { psram_free, psram_total: (h.free + h.used) as u32, ..Default::default() }
}
