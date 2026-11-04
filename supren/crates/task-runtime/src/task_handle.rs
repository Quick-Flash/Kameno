/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::trace::{MAX_CORES, TaskCpuAccum};
use core::sync::atomic::{AtomicU8, AtomicU32, Ordering};

/// Sentinel for `TaskHandle::core`: this task hasn't executed yet, so no
/// physical core has been observed for it.
pub const CORE_UNKNOWN: u8 = u8::MAX;

pub struct TaskStatsSnapshot {
    pub total_runtime_ticks: u32,
    pub runtime_ticks_by_core: [u32; MAX_CORES],
    pub run_count: u32,
    pub max_runtime_ticks: u32,
    pub min_runtime_ticks: u32,
    pub missed_deadlines: u32,
    pub max_lateness_ticks: u32,
    pub max_poll_ticks: u32,
    pub migrations: u32,
}

pub struct TaskStats {
    runtime_ticks_by_core: [AtomicU32; MAX_CORES],
    run_count: AtomicU32,
    max_runtime_ticks: AtomicU32,
    min_runtime_ticks: AtomicU32,
    missed_deadlines: AtomicU32,
    max_lateness_ticks: AtomicU32,
    max_poll_ticks: AtomicU32,
    migrations: AtomicU32,
}

impl TaskStats {
    #[supren_no_panic::no_panic]
    pub const fn new() -> Self {
        Self {
            runtime_ticks_by_core: [const { AtomicU32::new(0) }; MAX_CORES],
            run_count: AtomicU32::new(0),
            max_runtime_ticks: AtomicU32::new(0),
            min_runtime_ticks: AtomicU32::new(u32::MAX),
            missed_deadlines: AtomicU32::new(0),
            max_lateness_ticks: AtomicU32::new(0),
            max_poll_ticks: AtomicU32::new(0),
            migrations: AtomicU32::new(0),
        }
    }

    #[inline]
    #[supren_no_panic::no_panic]
    pub fn take_and_reset(&self) -> TaskStatsSnapshot {
        let runtime_ticks_by_core = core::array::from_fn(|core| {
            self.runtime_ticks_by_core[core].swap(0, Ordering::Relaxed)
        });
        TaskStatsSnapshot {
            total_runtime_ticks: runtime_ticks_by_core.iter().copied().sum(),
            runtime_ticks_by_core,
            run_count: self.run_count.swap(0, Ordering::Relaxed),
            max_runtime_ticks: self.max_runtime_ticks.swap(0, Ordering::Relaxed),
            min_runtime_ticks: self.min_runtime_ticks.swap(u32::MAX, Ordering::Relaxed),
            missed_deadlines: self.missed_deadlines.swap(0, Ordering::Relaxed),
            max_lateness_ticks: self.max_lateness_ticks.swap(0, Ordering::Relaxed),
            max_poll_ticks: self.max_poll_ticks.swap(0, Ordering::Relaxed),
            migrations: self.migrations.swap(0, Ordering::Relaxed),
        }
    }

    #[inline]
    #[supren_no_panic::no_panic]
    pub fn snapshot(&self) -> TaskStatsSnapshot {
        let runtime_ticks_by_core =
            core::array::from_fn(|core| self.runtime_ticks_by_core[core].load(Ordering::Relaxed));
        TaskStatsSnapshot {
            total_runtime_ticks: runtime_ticks_by_core.iter().copied().sum(),
            runtime_ticks_by_core,
            run_count: self.run_count.load(Ordering::Relaxed),
            max_runtime_ticks: self.max_runtime_ticks.load(Ordering::Relaxed),
            min_runtime_ticks: self.min_runtime_ticks.load(Ordering::Relaxed),
            missed_deadlines: self.missed_deadlines.load(Ordering::Relaxed),
            max_lateness_ticks: self.max_lateness_ticks.load(Ordering::Relaxed),
            max_poll_ticks: self.max_poll_ticks.load(Ordering::Relaxed),
            migrations: self.migrations.load(Ordering::Relaxed),
        }
    }
}

impl Default for TaskStats {
    #[supren_no_panic::no_panic]
    fn default() -> Self {
        Self::new()
    }
}

pub struct TaskHandle {
    pub name: &'static str,
    /// Which physical core last ran this task — discovered dynamically from
    /// the board's physical core ID in trace hooks, not assigned at spawn
    /// time. With the run queue shared across cores, a task's spawn-time
    /// "home" no longer determines where it actually executes, so a static
    /// label here would just be fiction; `CORE_UNKNOWN` until its first poll.
    pub core: AtomicU8,
    #[cfg(not(feature = "static-tasks"))]
    task_id: AtomicU32,
    pub stats: TaskStats,
    pub cpu_accum: TaskCpuAccum,
}

impl TaskHandle {
    #[supren_no_panic::no_panic]
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            core: AtomicU8::new(CORE_UNKNOWN),
            #[cfg(not(feature = "static-tasks"))]
            task_id: AtomicU32::new(0),
            stats: TaskStats::new(),
            cpu_accum: TaskCpuAccum::new(),
        }
    }

    #[inline]
    #[supren_no_panic::no_panic]
    pub fn core(&self) -> u8 {
        self.core.load(Ordering::Relaxed)
    }

    /// Known imprecision: this runs synchronously inside the task's own
    /// poll — before `_embassy_trace_task_exec_end` fires for the
    /// still-open poll segment that's mid-flight right now (that only
    /// happens later, when this poll() call actually suspends at a real
    /// `.await`). So `cpu_accum.take_and_reset()` here reads/zeroes ticks
    /// from every *already-completed* segment, but the current segment's
    /// ticks land in the accumulator only after this reset — picked up by
    /// the *next* `update_stats()` call instead. Total ticks are conserved
    /// over a full accounting window (nothing is lost, the lag is
    /// self-correcting), but per-call `runtime_ticks`/`cpu_percent` carry a
    /// systematic one-segment skew, and ticks near a DIAG-window boundary
    /// can leak into the adjacent window. Fixing this exactly would mean
    /// flushing the in-flight segment from inside the RAM-resident,
    /// deliberately atomic-RMW-free trace hot path (`trace.rs`'s
    /// `embassy_trace` module) — not attempted here given that path's
    /// fragility for what is a telemetry-precision issue, not a
    /// correctness or crash risk.
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    #[supren_no_panic::no_panic]
    pub fn update_stats(&self) {
        let cpu_ticks_by_core = self.cpu_accum.take_and_reset();
        let max_poll_ticks = self.cpu_accum.take_max_poll_and_reset();
        let migrations = self.cpu_accum.take_migrations_and_reset();
        let cpu_ticks = cpu_ticks_by_core.iter().copied().sum();

        for (core, ticks) in cpu_ticks_by_core.into_iter().enumerate() {
            self.stats.runtime_ticks_by_core[core].fetch_add(ticks, Ordering::Relaxed);
        }
        self.stats.run_count.fetch_add(1, Ordering::Relaxed);
        self.stats
            .max_runtime_ticks
            .fetch_max(cpu_ticks, Ordering::Relaxed);
        self.stats
            .min_runtime_ticks
            .fetch_min(cpu_ticks, Ordering::Relaxed);
        self.stats
            .max_poll_ticks
            .fetch_max(max_poll_ticks, Ordering::Relaxed);
        self.stats
            .migrations
            .fetch_add(migrations, Ordering::Relaxed);
    }

    #[inline]
    #[supren_no_panic::no_panic]
    pub fn record_deadline_result(&self, missed: u32, lateness_ticks: u32) {
        self.stats
            .missed_deadlines
            .fetch_add(missed, Ordering::Relaxed);
        self.stats
            .max_lateness_ticks
            .fetch_max(lateness_ticks, Ordering::Relaxed);
    }

    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    #[supren_no_panic::no_panic]
    pub fn task_id(&self) -> u32 {
        #[cfg(feature = "static-tasks")]
        {
            // Cold compatibility API. Poll tracing indexes this table directly.
            for (slot, handle) in crate::manifest::static_trace_table()
                .handles
                .iter()
                .enumerate()
            {
                if let Some(handle) = handle {
                    if core::ptr::eq(*handle, self) {
                        return embassy_executor::raw::STATIC_TASK_ID_BASE | slot as u32;
                    }
                }
            }
            return 0;
        }
        #[cfg(not(feature = "static-tasks"))]
        self.task_id.load(Ordering::Acquire)
    }

    /// Publish the Embassy pointer ID before enqueueing the task. Other cores
    /// may already inspect the manifest's permanent handle array during boot.
    #[supren_no_panic::no_panic]
    pub fn set_task_id(&self, id: u32) {
        #[cfg(feature = "static-tasks")]
        let _ = id;
        #[cfg(not(feature = "static-tasks"))]
        self.task_id.store(id, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::TaskHandle;

    #[test]
    fn runtime_is_retained_per_core_and_reset_without_loss() {
        let handle = TaskHandle::new("TEST");

        handle.cpu_accum.exec_begin(10);
        handle.cpu_accum.exec_end(30, 0);
        handle.cpu_accum.exec_begin(50);
        handle.cpu_accum.exec_end(80, 1);
        handle.update_stats();

        let stats = handle.stats.take_and_reset();
        assert_eq!(stats.runtime_ticks_by_core[0], 20);
        assert_eq!(stats.runtime_ticks_by_core[1], 30);
        assert_eq!(stats.total_runtime_ticks, 50);
        assert_eq!(stats.run_count, 1);
        assert_eq!(stats.max_runtime_ticks, 50);
        assert_eq!(stats.min_runtime_ticks, 50);
        assert_eq!(stats.missed_deadlines, 0);
        assert_eq!(stats.max_lateness_ticks, 0);
        assert_eq!(stats.max_poll_ticks, 30);
        assert_eq!(stats.migrations, 0);

        let reset = handle.stats.take_and_reset();
        assert_eq!(reset.runtime_ticks_by_core, [0; super::MAX_CORES]);
        assert_eq!(reset.total_runtime_ticks, 0);
        assert_eq!(reset.run_count, 0);
    }
}
