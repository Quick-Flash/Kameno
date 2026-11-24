/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! C shim entry points (`components/supren_shim/include/supren_shim.h`).
//! Keep this list and the header in sync.

unsafe extern "C" {
    // Executor workers.
    pub fn supren_exec_register_current(core: u32);
    pub fn supren_exec_wait();
    pub fn supren_exec_notify(core: u32);

    // Critical section: one global spinlock, nestable, ISR-safe.
    pub fn supren_cs_enter();
    pub fn supren_cs_exit();

    // Time.
    pub fn supren_time_now_us() -> u64;
    /// Fire `supren_alarm_fired` at `at_us` (absolute). `u64::MAX` cancels.
    pub fn supren_alarm_set(at_us: u64);

    // CPU.
    pub fn supren_cpu_core_id() -> u32;
    pub fn supren_cpu_cycles() -> u32;

    // Memory.
    pub fn supren_heap_stats(out: *mut HeapStats);

    // Console.
    pub fn supren_log_write(level: u32, ptr: *const u8, len: usize);
    pub fn supren_abort(ptr: *const u8, len: usize) -> !;
}

/// ESP-IDF heap usage in bytes (`supren_heap_stats_t`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct HeapStats {
    pub internal_free: u32,
    pub internal_min_free: u32,
    pub internal_largest: u32,
    pub internal_total: u32,
    pub psram_free: u32,
    pub psram_min_free: u32,
    pub psram_largest: u32,
    pub psram_total: u32,
}
