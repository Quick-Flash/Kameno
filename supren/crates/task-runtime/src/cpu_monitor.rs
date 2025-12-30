use embassy_sync::signal::Signal;
use embassy_time::{Duration, Instant, Ticker};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use crate::linker::tasks_for_core;
use crate::task_handle::TaskHandle;

pub struct TaskCpuStats {
    pub core: u8,
    pub name: &'static str,
    pub cpu_percent: f32,
    pub run_count: u32,
    pub avg_runtime_us: u64,
}

pub static CPU_STATE: Signal<CriticalSectionRawMutex, TaskCpuStats> = Signal::new();

#[embassy_executor::task]
pub async fn cpu_monitor_task(
    handle: &'static TaskHandle,
    report_interval_usecs: u64,
) {
    let mut ticker =
        Ticker::every(Duration::from_micros(report_interval_usecs));

    loop {
        // Wait for next report interval
        ticker.next().await;

        let start = Instant::now();

        let period_us = start.elapsed().as_micros().max(1); // avoid div-by-zero later

        // Collect stats from all tasks (including self)
        for core in [0u8, 1u8] {
            for &task_handle in tasks_for_core(core) {
                if handle.name == "CPU_MONITOR" {
                    continue;
                }
                let guard = task_handle.stats.lock().await;
                let stats = guard.borrow();

                let cpu_percent = (stats.total_runtime_us / period_us) as f32 * 100.0;

                let avg_runtime_us = if stats.run_count > 0 {
                    stats.total_runtime_us / stats.run_count as u64
                } else {
                    0
                };

                CPU_STATE.signal(TaskCpuStats {
                    core,
                    name: task_handle.name,
                    cpu_percent,
                    run_count: stats.run_count,
                    avg_runtime_us,
                });

                // Reset counters
                guard.borrow_mut().total_runtime_us = 0;
                guard.borrow_mut().run_count = 0;
            }
        }

        // Measure *this* task’s runtime explicitly
        let elapsed_us = start.elapsed().as_micros();

        // Single accounting point — no reentrancy possible
        let guard = handle.stats.lock().await;
        let mut stats = guard.borrow_mut();
        stats.total_runtime_us += elapsed_us;
        stats.run_count = 1;
    }
}