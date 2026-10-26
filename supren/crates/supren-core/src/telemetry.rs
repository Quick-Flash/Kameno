/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::sync::atomic::{AtomicU32, Ordering};

pub struct SystemTelemetry {
    /// Display frames rendered since boot.
    pub frame_count: AtomicU32,
    /// Core 0 total CPU load, scaled ×10 (0–1000 = 0.0–100.0 %).
    pub cpu0_load_x10: AtomicU32,
    /// Core 1 total CPU load, scaled ×10.
    pub cpu1_load_x10: AtomicU32,
    /// Core 0 scheduler-overhead share of `cpu0_load_x10`'s remainder
    /// (time in the scheduler's own dispatch step, not any task) — scaled ×10.
    pub scheduler0_overhead_x10: AtomicU32,
    /// Core 1 scheduler-overhead, scaled ×10.
    pub scheduler1_overhead_x10: AtomicU32,
    /// Filtered battery voltage in mV. 0 = no reading.
    pub battery_mv: AtomicU32,
}

impl SystemTelemetry {
    pub const fn new() -> Self {
        Self {
            frame_count: AtomicU32::new(0),
            cpu0_load_x10: AtomicU32::new(0),
            cpu1_load_x10: AtomicU32::new(0),
            scheduler0_overhead_x10: AtomicU32::new(0),
            scheduler1_overhead_x10: AtomicU32::new(0),
            battery_mv: AtomicU32::new(0),
        }
    }

    pub fn uptime_ms(&self) -> u32 {
        (embassy_time::Instant::now().as_millis() & 0xFFFF_FFFF) as u32
    }

    pub fn frame_count(&self) -> u32 {
        self.frame_count.load(Ordering::Relaxed)
    }

    pub fn count_frame(&self) {
        self.frame_count.fetch_add(1, Ordering::Relaxed);
    }

    pub fn cpu0_load_x10(&self) -> u32 {
        self.cpu0_load_x10.load(Ordering::Relaxed)
    }

    pub fn cpu1_load_x10(&self) -> u32 {
        self.cpu1_load_x10.load(Ordering::Relaxed)
    }

    pub fn scheduler0_overhead_x10(&self) -> u32 {
        self.scheduler0_overhead_x10.load(Ordering::Relaxed)
    }

    pub fn scheduler1_overhead_x10(&self) -> u32 {
        self.scheduler1_overhead_x10.load(Ordering::Relaxed)
    }

    pub fn battery_mv(&self) -> u32 {
        self.battery_mv.load(Ordering::Relaxed)
    }

    pub fn set_battery_mv(&self, mv: u32) {
        self.battery_mv.store(mv, Ordering::Relaxed);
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

    /// Update scheduler-overhead share from the cpu_monitor snapshot.
    /// `core0_pct`/`core1_pct` are `scheduler_overhead_percent` from
    /// `ExecutorTotalStats`.
    pub fn set_scheduler_overhead(&self, core0_pct: f32, core1_pct: f32) {
        self.scheduler0_overhead_x10.store(
            (core0_pct.clamp(0.0, 100.0) * 10.0) as u32,
            Ordering::Relaxed,
        );
        self.scheduler1_overhead_x10.store(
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
