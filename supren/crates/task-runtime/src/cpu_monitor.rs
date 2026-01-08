/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::linker::all_task_handles;
use crate::periodic_task;
use crate::task_handle::TaskHandle;
use core::array::from_fn;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::Instant;

#[derive(Copy, Clone)]
pub struct TaskCpuStats {
    pub core: u8,
    pub name: &'static str,
    pub cpu_percent: f32,
    pub run_count: u32,
    pub avg_runtime_ticks: u32,
    pub max_runtime_ticks: u32,
    pub min_runtime_ticks: u32,
}

impl TaskCpuStats {
    fn new() -> Self {
        Self {
            core: 0,
            name: "",
            cpu_percent: 0.0,
            run_count: 0,
            avg_runtime_ticks: 0,
            max_runtime_ticks: 0,
            min_runtime_ticks: 0,
        }
    }
}

#[derive(Copy, Clone)]
pub struct ExecutorTotalStats {
    pub core: u8,
    pub total_cpu_percent: f32,
    pub task_ticks: u32,
    pub non_task_ticks: u32,
}

impl ExecutorTotalStats {
    pub const fn new() -> Self {
        Self {
            core: 0,
            total_cpu_percent: 0.0,
            task_ticks: 0,
            non_task_ticks: 0,
        }
    }
}

pub struct CpuStats<const TASKS: usize, const CORES: usize> {
    pub task_stats: [TaskCpuStats; TASKS],
    pub executor_stats: [ExecutorTotalStats; CORES],
}

impl<const TASKS: usize, const CORES: usize> CpuStats<TASKS, CORES> {
    pub fn new() -> Self {
        Self {
            task_stats: [TaskCpuStats::new(); TASKS],
            executor_stats: [ExecutorTotalStats::new(); CORES],
        }
    }
}

// TODO make this also check the total CPU load
#[macro_export]
macro_rules! define_cpu_monitor_task {
    (
        task_count = $task_count:expr,
        core_count = $core_count:expr
    ) => {
        #[embassy_executor::task]
        pub async fn cpu_monitor_task(
            handle: &'static task_runtime::task_handle::TaskHandle,
            report_interval_usecs: u64,
            cpu_state: &'static Signal<CriticalSectionRawMutex, CpuStats<$task_count, $core_count>>,
        ) {
            task_runtime::cpu_monitor::cpu_monitor_task_impl::<$task_count, $core_count>(
                handle,
                report_interval_usecs,
                cpu_state,
            )
            .await;
        }
    };
}

pub async fn cpu_monitor_task_impl<const TASKS: usize, const CORES: usize>(
    handle: &'static TaskHandle,
    report_interval_usecs: u64,
    cpu_state: &'static Signal<CriticalSectionRawMutex, CpuStats<TASKS, CORES>>,
) {
    let mut last_start_time = Instant::now();

    periodic_task!(handle = handle, interval_us = report_interval_usecs, {
        let period_ticks = last_start_time.elapsed().as_ticks().max(1) as u32;
        last_start_time = Instant::now();

        let mut total_core_run_ticks = [0; CORES];

        let task_stats_array: [TaskCpuStats; TASKS] = from_fn(|task| {
            let task_handle = all_task_handles()[task];
            let stats = task_handle.stats.snapshot();

            let cpu_percent = (stats.total_runtime_ticks as f32 / period_ticks as f32) * 100.0;
            let avg_runtime_ticks = if stats.run_count > 0 {
                stats.total_runtime_ticks / stats.run_count
            } else {
                0
            };

            total_core_run_ticks[task_handle.core as usize] += stats.total_runtime_ticks;

            unsafe {
                task_handle.stats.reset();
            }

            TaskCpuStats {
                core: task_handle.core,
                name: task_handle.name,
                cpu_percent,
                run_count: stats.run_count,
                avg_runtime_ticks,
                max_runtime_ticks: stats.max_runtime_ticks,
                min_runtime_ticks: stats.min_runtime_ticks,
            }
        });

        let executor_array: [ExecutorTotalStats; CORES] = from_fn(|core| {
            let total_cpu_percent =
                (total_core_run_ticks[core] as f32 / period_ticks as f32) * 100.0;

            ExecutorTotalStats {
                core: core as u8,
                total_cpu_percent,
                task_ticks: total_core_run_ticks[core],
                non_task_ticks: period_ticks.wrapping_sub(total_core_run_ticks[core]),
            }
        });

        cpu_state.signal(CpuStats {
            task_stats: task_stats_array,
            executor_stats: executor_array,
        });
    });
}
