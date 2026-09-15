/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#[derive(Copy, Clone)]
pub struct TaskCpuStats {
    pub core: u8,
    pub name: &'static str,
    pub cpu_percent: f32,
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
    pub const fn new() -> Self {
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

impl Default for TaskCpuStats {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Copy, Clone)]
pub struct ExecutorTotalStats {
    pub core: u8,
    pub total_cpu_percent: f32,
    pub task_ticks: u32,
    pub non_task_ticks: u32,
    pub scheduler_overhead_ticks: u32,
    pub scheduler_overhead_percent: f32,
    pub migrations_in: u32,
    pub tasks_stolen: u32,
}

impl ExecutorTotalStats {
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
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone)]
pub struct CpuStats<const TASKS: usize, const CORES: usize> {
    pub task_stats: [TaskCpuStats; TASKS],
    pub executor_stats: [ExecutorTotalStats; CORES],
    pub audio_underruns: u32,
    pub dma_delayed_stops: u32,
    pub adc_dma_overruns: u32,
    pub adc_stale_blocks: u32,
    pub adc_handoff_drops: u32,
}

impl<const TASKS: usize, const CORES: usize> CpuStats<TASKS, CORES> {
    pub fn new() -> Self {
        Self {
            task_stats: [TaskCpuStats::new(); TASKS],
            executor_stats: [ExecutorTotalStats::new(); CORES],
            audio_underruns: 0,
            dma_delayed_stops: 0,
            adc_dma_overruns: 0,
            adc_stale_blocks: 0,
            adc_handoff_drops: 0,
        }
    }
}

impl<const TASKS: usize, const CORES: usize> Default for CpuStats<TASKS, CORES> {
    fn default() -> Self {
        Self::new()
    }
}
