/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Supren platform layer on ESP-IDF.
//!
//! ESP-IDF (FreeRTOS SMP) owns boot, clocks, interrupts and drivers. Supren's
//! SMP executor fork runs on top: one worker per core, each a FreeRTOS task
//! pinned to that core (created by the C shim in `components/supren_shim`).
//! This crate supplies everything the fork and `embassy-time` expect from a
//! platform:
//!
//! - [`executor`]: the per-core worker loop and the shared `__pender`
//!   (FreeRTOS task notification instead of WFE/SEV).
//! - [`time`]: an `embassy-time` driver on `esp_timer` (1 MHz ticks).
//! - [`cs`]: a `critical-section` implementation on an IDF spinlock.
//! - [`logger`]: a `log` backend writing through ESP-IDF's console.
//! - [`board`]: display, touch and other board drivers (C, per board).
//! - the panic handler (prints, then `abort()` into the IDF panic handler).

#![no_std]

pub mod audio;
pub mod board;
pub mod cs;
pub mod dma;
pub mod executor;
pub mod ffi;
pub mod gamepad;
pub mod gfx;
mod heap;
pub mod logger;
pub mod net;
pub mod offload;
pub mod ota;
pub mod sd;
pub mod storage;
pub mod time;
pub mod wifi;

mod panic;
mod task_runtime_hooks;

/// Physical core executing the caller (0 or 1).
#[inline(always)]
pub fn core_id() -> u8 {
    // SAFETY: reads the core-ID CSR; no side effects.
    unsafe { ffi::supren_cpu_core_id() as u8 }
}

/// This core's free-running CPU cycle counter.
#[inline(always)]
pub fn cycles() -> u32 {
    // SAFETY: reads the cycle-count CSR; no side effects.
    unsafe { ffi::supren_cpu_cycles() }
}

/// Microseconds since boot (`esp_timer`), the same clock as `embassy-time`.
#[inline(always)]
pub fn now_us() -> u64 {
    // SAFETY: `esp_timer_get_time` is callable from any context once the
    // system has started, which happens before any Rust code runs.
    unsafe { ffi::supren_time_now_us() }
}

/// Current ESP-IDF heap usage.
pub fn heap_stats() -> ffi::HeapStats {
    let mut stats = ffi::HeapStats::default();
    // SAFETY: valid out-pointer.
    unsafe { ffi::supren_heap_stats(&mut stats) };
    stats
}
