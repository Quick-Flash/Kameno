/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::trace::TaskCpuAccum;
use core::cell::UnsafeCell;
use core::cmp::{max, min};

pub struct TaskStatsSnapshot {
    pub total_runtime_ticks: u32,
    pub run_count: u32,
    pub max_runtime_ticks: u32,
    pub min_runtime_ticks: u32,
}

pub struct TaskStats {
    pub total_runtime_ticks: UnsafeCell<u32>,
    pub run_count: UnsafeCell<u32>,
    pub max_runtime_ticks: UnsafeCell<u32>,
    pub min_runtime_ticks: UnsafeCell<u32>,
}

unsafe impl Sync for TaskStats {}

impl TaskStats {
    pub const fn new() -> Self {
        Self {
            total_runtime_ticks: UnsafeCell::new(0),
            run_count: UnsafeCell::new(0),
            max_runtime_ticks: UnsafeCell::new(0),
            min_runtime_ticks: UnsafeCell::new(u32::MAX),
        }
    }

    #[inline]
    #[unsafe(link_section = ".ram")]
    pub unsafe fn reset(&self) {
        unsafe {
            *self.total_runtime_ticks.get() = 0;
            *self.run_count.get() = 0;
            *self.max_runtime_ticks.get() = 0;
            *self.min_runtime_ticks.get() = u32::MAX;
        }
    }

    #[inline]
    #[unsafe(link_section = ".ram")]
    pub fn snapshot(&self) -> TaskStatsSnapshot {
        unsafe {
            TaskStatsSnapshot {
                total_runtime_ticks: *self.total_runtime_ticks.get(),
                run_count: *self.run_count.get(),
                max_runtime_ticks: *self.max_runtime_ticks.get(),
                min_runtime_ticks: *self.min_runtime_ticks.get(),
            }
        }
    }
}

pub struct TaskHandle {
    pub name: &'static str,
    pub core: u8,
    pub task_id: UnsafeCell<u32>,
    pub stats: TaskStats,
    pub cpu_accum: TaskCpuAccum,
}

unsafe impl Sync for TaskHandle {}

impl TaskHandle {
    pub const fn new(name: &'static str, core: u8) -> Self {
        Self {
            name,
            core,
            task_id: UnsafeCell::new(0),
            stats: TaskStats::new(),
            cpu_accum: TaskCpuAccum::new(),
        }
    }

    #[inline]
    pub fn update_stats(&self) {
        unsafe {
            let cpu_ticks = self.cpu_accum.take_and_reset();

            *self.stats.total_runtime_ticks.get() += cpu_ticks;
            *self.stats.run_count.get() += 1;
            *self.stats.max_runtime_ticks.get() =
                max(cpu_ticks, *self.stats.max_runtime_ticks.get());
            *self.stats.min_runtime_ticks.get() =
                min(cpu_ticks, *self.stats.min_runtime_ticks.get());
        }
    }

    #[inline]
    #[unsafe(link_section = ".ram")]
    pub fn task_id(&self) -> u32 {
        unsafe { *self.task_id.get() }
    }

    #[inline]
    pub unsafe fn set_task_id(&self, id: u32) {
        unsafe {
            *self.task_id.get() = id;
        }
    }
}
