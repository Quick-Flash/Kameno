/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::linker::all_task_handles;
use crate::periodic_task;
use crate::task_handle::TaskHandle;
use core::array::from_fn;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Instant};

#[derive(Copy, Clone)]
pub struct TaskCpuStats {
    pub core: u8,
    pub name: &'static str,
    pub cpu_percent: f32,
    /// Completed logical iterations normalized to configured report window.
    /// With current one-second window, this is iterations per second.
    pub run_count: u32,
    pub avg_runtime_ticks: u32,
    pub max_runtime_ticks: u32,
    pub min_runtime_ticks: u32,
    pub missed_deadlines: u32,
    pub max_lateness_ticks: u32,
    pub max_poll_ticks: u32,
    pub migrations: u32,
}

impl TaskCpuStats {
    #[supren_no_panic::no_panic]
    fn new() -> Self {
        Self {
            core: 0,
            name: "",
            cpu_percent: 0.0,
            run_count: 0,
            avg_runtime_ticks: 0,
            max_runtime_ticks: 0,
            min_runtime_ticks: 0,
            missed_deadlines: 0,
            max_lateness_ticks: 0,
            max_poll_ticks: 0,
            migrations: 0,
        }
    }
}

#[derive(Copy, Clone)]
pub struct ExecutorTotalStats {
    pub core: u8,
    /// Total active time on this core: task execution plus scheduler overhead.
    pub total_cpu_percent: f32,
    pub task_ticks: u32,
    /// Time this core was idle, not spent on tasks or scheduler dispatch.
    pub non_task_ticks: u32,
    /// Time spent in the scheduler's own dispatch step (finding and
    /// switching to ready tasks) — a subset of what used to be lumped
    /// into `non_task_ticks`, now broken out.
    pub scheduler_overhead_ticks: u32,
    /// `scheduler_overhead_ticks` as a percentage of the reporting period —
    /// same normalization as `total_cpu_percent`, for callers (telemetry,
    /// the GUI) that want a percent rather than raw ticks.
    pub scheduler_overhead_percent: f32,
    /// Tasks per report window whose polling executor changed to this core.
    pub migrations_in: u32,
    /// Tasks per report window stolen from a busy peer by this core.
    pub tasks_stolen: u32,
}

impl ExecutorTotalStats {
    #[supren_no_panic::no_panic]
    pub const fn new() -> Self {
        Self {
            core: 0,
            total_cpu_percent: 0.0,
            task_ticks: 0,
            non_task_ticks: 0,
            scheduler_overhead_ticks: 0,
            scheduler_overhead_percent: 0.0,
            migrations_in: 0,
            tasks_stolen: 0,
        }
    }
}

impl Default for ExecutorTotalStats {
    #[supren_no_panic::no_panic]
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone)]
pub struct CpuStats<const TASKS: usize, const CORES: usize> {
    pub task_stats: [TaskCpuStats; TASKS],
    pub executor_stats: [ExecutorTotalStats; CORES],
}

impl<const TASKS: usize, const CORES: usize> CpuStats<TASKS, CORES> {
    #[supren_no_panic::no_panic]
    pub fn new() -> Self {
        Self {
            task_stats: [TaskCpuStats::new(); TASKS],
            executor_stats: [ExecutorTotalStats::new(); CORES],
        }
    }
}

impl<const TASKS: usize, const CORES: usize> Default for CpuStats<TASKS, CORES> {
    #[supren_no_panic::no_panic]
    fn default() -> Self {
        Self::new()
    }
}

#[supren_no_panic::no_panic]
fn normalize_run_count(run_count: u32, measured_ticks: u32, report_ticks: u32) -> u32 {
    let measured_ticks = u64::from(measured_ticks.max(1));
    let scaled = u64::from(run_count)
        .saturating_mul(u64::from(report_ticks))
        .saturating_add(measured_ticks / 2)
        / measured_ticks;
    scaled.min(u64::from(u32::MAX)) as u32
}

#[macro_export]
macro_rules! define_cpu_monitor_task {
    (
        task_count = $task_count:expr,
        core_count = $core_count:expr
    ) => {
        #[allow(clippy::manual_async_fn)]
        pub fn cpu_monitor_task(
            handle: &'static task_runtime::task_handle::TaskHandle,
            report_interval_usecs: u64,
            cpu_state: &'static Signal<CriticalSectionRawMutex, CpuStats<$task_count, $core_count>>,
        ) -> impl core::future::Future<Output = ()> + Send {
            async move {
                task_runtime::cpu_monitor::cpu_monitor_task_impl::<$task_count, $core_count>(
                    handle,
                    report_interval_usecs,
                    cpu_state,
                )
                .await;
            }
        }
    };
}

#[inline(always)]
#[supren_no_panic::no_panic]
fn collect_stats<const TASKS: usize, const CORES: usize>(
    period_ticks: u32,
    report_ticks: u32,
    task_handles: &'static [&'static TaskHandle; TASKS],
    last_scheduler_ticks: &mut [u32; CORES],
    last_smp_stats: &mut [embassy_executor::raw::SmpExecutorStats; CORES],
    #[cfg(feature = "diagnostics")] diagnostic_window: &mut crate::diagnostics::Window<
        TASKS,
        CORES,
    >,
) -> CpuStats<TASKS, CORES> {
    let mut total_core_run_ticks = [0u32; CORES];

    let task_stats_array: [TaskCpuStats; TASKS] = from_fn(|task| {
        // `from_fn` supplies indices in `0..TASKS`, matching array length.
        let task_handle = unsafe { *task_handles.get_unchecked(task) };
        let stats = task_handle.stats.take_and_reset();
        #[cfg(feature = "diagnostics")]
        diagnostic_window.task(task, &stats);

        let cpu_percent = (stats.total_runtime_ticks as f32 / period_ticks as f32) * 100.0;
        let avg_runtime_ticks = stats
            .total_runtime_ticks
            .checked_div(stats.run_count)
            .unwrap_or(0);
        let run_count = normalize_run_count(stats.run_count, period_ticks, report_ticks);

        for (core, ticks) in stats.runtime_ticks_by_core.iter().take(CORES).enumerate() {
            total_core_run_ticks[core] = total_core_run_ticks[core].wrapping_add(*ticks);
        }

        // Retained for current protocol compatibility. CPU totals no
        // longer use this last-polled-core label.
        let core = task_handle.core();

        TaskCpuStats {
            core,
            name: task_handle.name,
            cpu_percent,
            run_count,
            avg_runtime_ticks,
            max_runtime_ticks: stats.max_runtime_ticks,
            min_runtime_ticks: stats.min_runtime_ticks,
            missed_deadlines: stats.missed_deadlines,
            max_lateness_ticks: stats.max_lateness_ticks,
            max_poll_ticks: stats.max_poll_ticks,
            migrations: normalize_run_count(stats.migrations, period_ticks, report_ticks),
        }
    });

    let executor_array: [ExecutorTotalStats; CORES] = from_fn(|core| {
        let scheduler_total = crate::trace::scheduler_overhead_total_for_core(core as u8);
        let scheduler_overhead_ticks = scheduler_total.wrapping_sub(last_scheduler_ticks[core]);
        last_scheduler_ticks[core] = scheduler_total;
        #[cfg(feature = "diagnostics")]
        diagnostic_window.core(core, total_core_run_ticks[core], scheduler_overhead_ticks);
        let active_ticks = total_core_run_ticks[core].saturating_add(scheduler_overhead_ticks);
        let total_cpu_percent = (active_ticks as f32 / period_ticks as f32) * 100.0;
        let non_task_ticks = period_ticks.saturating_sub(active_ticks);
        let scheduler_overhead_percent =
            (scheduler_overhead_ticks as f32 / period_ticks as f32) * 100.0;
        let smp_total = embassy_executor::raw::smp_executor_stats(core);
        let migrations_in = normalize_run_count(
            smp_total
                .migrations_in
                .wrapping_sub(last_smp_stats[core].migrations_in),
            period_ticks,
            report_ticks,
        );
        let tasks_stolen = normalize_run_count(
            smp_total
                .tasks_stolen
                .wrapping_sub(last_smp_stats[core].tasks_stolen),
            period_ticks,
            report_ticks,
        );
        last_smp_stats[core] = smp_total;

        ExecutorTotalStats {
            core: core as u8,
            total_cpu_percent,
            task_ticks: total_core_run_ticks[core],
            non_task_ticks,
            scheduler_overhead_ticks,
            scheduler_overhead_percent,
            migrations_in,
            tasks_stolen,
        }
    });

    CpuStats {
        task_stats: task_stats_array,
        executor_stats: executor_array,
    }
}

#[supren_no_panic::panic_unproven(
    reason = "Async future has resume traps and awaits code outside synchronous panic proof"
)]
pub async fn cpu_monitor_task_impl<const TASKS: usize, const CORES: usize>(
    handle: &'static TaskHandle,
    report_interval_usecs: u64,
    cpu_state: &'static Signal<CriticalSectionRawMutex, CpuStats<TASKS, CORES>>,
) {
    // Every task starts pinned to its boot core (see `TaskHeader::pinned`'s
    // doc comment in the vendored embassy-executor); this task touches no
    // hardware shared with another task's own init, so release immediately.
    // SAFETY: generated task wrapper requires complete future to be Send.
    unsafe { embassy_executor::raw::release_boot_pin().await };

    let Some(task_handles) = all_task_handles()
        .get(..TASKS)
        .and_then(|handles| handles.try_into().ok())
    else {
        return;
    };

    #[cfg(feature = "diagnostics")]
    let mut diagnostic_window = crate::diagnostics::Window::<TASKS, CORES>::new();
    #[cfg(all(feature = "diagnostics", target_os = "none"))]
    let mut diagnostic_seq = 0u32;
    let mut last_start_time = Instant::now();
    let report_ticks = Duration::from_micros(report_interval_usecs)
        .as_ticks()
        .max(1) as u32;
    let mut last_scheduler_ticks: [u32; CORES] =
        from_fn(|core| crate::trace::scheduler_overhead_total_for_core(core as u8));
    let mut last_smp_stats: [embassy_executor::raw::SmpExecutorStats; CORES] =
        from_fn(embassy_executor::raw::smp_executor_stats);
    #[cfg(all(feature = "diagnostics", target_os = "none"))]
    let mut last_wake_cycles: [(u32, u32); CORES] =
        from_fn(|core| crate::trace::wake_cycles_for_core(core as u8));

    periodic_task!(handle = handle, interval_us = report_interval_usecs, {
        #[cfg(all(feature = "diagnostics", target_os = "none"))]
        for (core, last) in last_wake_cycles.iter_mut().enumerate() {
            let now = crate::trace::wake_cycles_for_core(core as u8);
            defmt::info!(
                "DIAG wakes core={} cycles={} empty={}",
                core,
                now.0.wrapping_sub(last.0),
                now.1.wrapping_sub(last.1)
            );
            *last = now;
        }
        let period_ticks = Instant::now()
            .as_ticks()
            .wrapping_sub(last_start_time.as_ticks())
            .max(1) as u32;
        last_start_time = Instant::now();

        cpu_state.signal(collect_stats::<TASKS, CORES>(
            period_ticks,
            report_ticks,
            task_handles,
            &mut last_scheduler_ticks,
            &mut last_smp_stats,
            #[cfg(feature = "diagnostics")]
            &mut diagnostic_window,
        ));
        #[cfg(all(feature = "diagnostics", target_os = "none"))]
        if diagnostic_window.advance(period_ticks) {
            diagnostic_seq = diagnostic_seq.wrapping_add(1);
            diagnostic_window.emit(diagnostic_seq).await;
            diagnostic_window = crate::diagnostics::Window::new();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::normalize_run_count;

    #[test]
    fn run_count_is_normalized_to_report_window() {
        assert_eq!(normalize_run_count(985, 985_000, 1_000_000), 1000);
        assert_eq!(normalize_run_count(1000, 1_000_000, 1_000_000), 1000);
        assert_eq!(normalize_run_count(1015, 1_015_000, 1_000_000), 1000);
    }
}
