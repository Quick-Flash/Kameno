/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::sync::atomic::{AtomicU32, Ordering};

pub struct SystemTelemetry {
    pub uptime_ms: AtomicU32,
    pub frame_count: AtomicU32,
    pub crash_count: AtomicU32,
    pub crash_info: AtomicU32,
    pub stack_hwm: AtomicU32,
    /// Core 0 total CPU load, scaled ×10 (0–1000 = 0.0–100.0 %).
    pub cpu0_load_x10: AtomicU32,
    /// Core 1 total CPU load, scaled ×10.
    pub cpu1_load_x10: AtomicU32,
}

impl SystemTelemetry {
    pub const fn new() -> Self {
        Self {
            uptime_ms: AtomicU32::new(0),
            frame_count: AtomicU32::new(0),
            crash_count: AtomicU32::new(0),
            crash_info: AtomicU32::new(0),
            stack_hwm: AtomicU32::new(0),
            cpu0_load_x10: AtomicU32::new(0),
            cpu1_load_x10: AtomicU32::new(0),
        }
    }

    pub fn uptime_ms(&self) -> u32 {
        self.uptime_ms.load(Ordering::Relaxed)
    }

    pub fn frame_count(&self) -> u32 {
        self.frame_count.load(Ordering::Relaxed)
    }

    pub fn crash_count(&self) -> u32 {
        self.crash_count.load(Ordering::Relaxed)
    }

    pub fn crash_info(&self) -> u32 {
        self.crash_info.load(Ordering::Relaxed)
    }

    pub fn init_from_crash_record(&self, count: u32, info: u32) {
        self.crash_count.store(count, Ordering::Relaxed);
        self.crash_info.store(info, Ordering::Relaxed);
    }

    /// Highest core0 stack usage (in bytes, measured from `_stack_start`)
    /// observed during the *previous* run, via `stack_paint::measure_and_repaint`.
    pub fn stack_hwm(&self) -> u32 {
        self.stack_hwm.load(Ordering::Relaxed)
    }

    pub fn init_stack_hwm(&self, bytes: u32) {
        self.stack_hwm.store(bytes, Ordering::Relaxed);
    }

    pub fn cpu0_load_x10(&self) -> u32 {
        self.cpu0_load_x10.load(Ordering::Relaxed)
    }

    pub fn cpu1_load_x10(&self) -> u32 {
        self.cpu1_load_x10.load(Ordering::Relaxed)
    }

    /// Update CPU load from the cpu_monitor snapshot. `core0_pct` and
    /// `core1_pct` are the `total_cpu_percent` values from `ExecutorTotalStats`.
    pub fn set_cpu_load(&self, core0_pct: f32, core1_pct: f32) {
        self.cpu0_load_x10.store(
            (core0_pct.clamp(0.0, 100.0) * 10.0) as u32,
            Ordering::Relaxed,
        );
        self.cpu1_load_x10.store(
            (core1_pct.clamp(0.0, 100.0) * 10.0) as u32,
            Ordering::Relaxed,
        );
    }
}

impl Default for SystemTelemetry {
    fn default() -> Self {
        Self::new()
    }
}

pub static SYSTEM_TELEMETRY: SystemTelemetry = SystemTelemetry::new();

pub fn update_system_telemetry() {
    let uptime = (embassy_time::Instant::now().as_millis() & 0xFFFF_FFFF) as u32;
    SYSTEM_TELEMETRY.uptime_ms.store(uptime, Ordering::Relaxed);
    SYSTEM_TELEMETRY.frame_count.fetch_add(1, Ordering::Relaxed);
}
