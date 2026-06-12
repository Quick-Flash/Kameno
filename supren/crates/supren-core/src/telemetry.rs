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
}

impl SystemTelemetry {
    pub const fn new() -> Self {
        Self {
            uptime_ms: AtomicU32::new(0),
            frame_count: AtomicU32::new(0),
            crash_count: AtomicU32::new(0),
            crash_info: AtomicU32::new(0),
            stack_hwm: AtomicU32::new(0),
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
