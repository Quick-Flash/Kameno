use crate::linker::tasks_for_core;
use crate::periodic_task;
use crate::task_handle::TaskHandle;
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
    fn default() -> Self {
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

pub static CPU_STATE: Signal<CriticalSectionRawMutex, TaskCpuStats> = Signal::new();

// TODO make this also check the CPU load of context switching
#[macro_export]
macro_rules! define_cpu_monitor_task {
    ($n:expr) => {
        #[embassy_executor::task]
        pub async fn cpu_monitor_task(
            handle: &'static task_runtime::task_handle::TaskHandle,
            report_interval_usecs: u64,
            cpu_state: &'static Signal<CriticalSectionRawMutex, [TaskCpuStats; $n]>,
        ) {
            task_runtime::cpu_monitor::cpu_monitor_task_impl::<$n>(
                handle,
                report_interval_usecs,
                cpu_state,
            )
            .await;
        }
    };
}

pub async fn cpu_monitor_task_impl<const N: usize>(
    handle: &'static TaskHandle,
    report_interval_usecs: u64,
    cpu_state: &'static Signal<CriticalSectionRawMutex, [TaskCpuStats; N]>,
) {
    let mut last_task_end = Instant::now();

    periodic_task!(handle = handle, interval_us = report_interval_usecs, {
        let period_ticks = last_task_end.elapsed().as_ticks().max(1) as u32;

        let mut stats_array = [TaskCpuStats::default(); N];
        let mut idx = 0;

        for core in [0u8, 1u8] {
            for &task_handle in tasks_for_core(core) {
                let stats = task_handle.stats.snapshot();

                let cpu_percent = (stats.total_runtime_ticks as f32 / period_ticks as f32) * 100.0;
                let avg_runtime_us = if stats.run_count > 0 {
                    stats.total_runtime_ticks / stats.run_count
                } else {
                    0
                };

                stats_array[idx] = TaskCpuStats {
                    core,
                    name: task_handle.name,
                    cpu_percent,
                    run_count: stats.run_count,
                    avg_runtime_ticks: avg_runtime_us,
                    max_runtime_ticks: stats.max_runtime_ticks,
                    min_runtime_ticks: stats.min_runtime_ticks,
                };
                idx += 1;

                task_handle.stats.reset();
            }
        }
        cpu_state.signal(stats_array);

        last_task_end = Instant::now();
    });
}
