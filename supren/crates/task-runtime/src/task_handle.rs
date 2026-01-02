use crate::trace::TaskCpuAccum;
use core::sync::atomic::{AtomicU32, Ordering};

pub struct TaskStatsSnapshot {
    pub total_runtime_ticks: u32,
    pub run_count: u32,
    pub max_runtime_ticks: u32,
    pub min_runtime_ticks: u32,
}

pub struct TaskStats {
    pub total_runtime_ticks: AtomicU32,
    pub run_count: AtomicU32,
    pub max_runtime_ticks: AtomicU32,
    pub min_runtime_ticks: AtomicU32,
}

impl TaskStats {
    pub const fn new() -> Self {
        Self {
            total_runtime_ticks: AtomicU32::new(0),
            run_count: AtomicU32::new(0),
            max_runtime_ticks: AtomicU32::new(0),
            min_runtime_ticks: AtomicU32::new(u32::MAX),
        }
    }

    pub fn reset(&self) {
        self.total_runtime_ticks.store(0, Ordering::Relaxed);
        self.run_count.store(0, Ordering::Relaxed);
        self.max_runtime_ticks.store(0, Ordering::Relaxed);
        self.min_runtime_ticks.store(u32::MAX, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> TaskStatsSnapshot {
        TaskStatsSnapshot {
            total_runtime_ticks: self.total_runtime_ticks.load(Ordering::Relaxed),
            run_count: self.run_count.load(Ordering::Relaxed),
            max_runtime_ticks: self.max_runtime_ticks.load(Ordering::Relaxed),
            min_runtime_ticks: self.min_runtime_ticks.load(Ordering::Relaxed),
        }
    }
}

pub struct TaskHandle {
    pub name: &'static str,
    pub core: u8,
    pub task_id: AtomicU32,
    pub stats: TaskStats,
    pub cpu_accum: TaskCpuAccum,
}

impl TaskHandle {
    pub const fn new(name: &'static str, core: u8) -> Self {
        Self {
            name,
            core,
            task_id: AtomicU32::new(0),
            stats: TaskStats::new(),
            cpu_accum: TaskCpuAccum::new(),
        }
    }
}

#[inline]
pub fn update_stats(handle: &'static TaskHandle) {
    let cpu_ticks = handle.cpu_accum.take_and_reset();

    handle
        .stats
        .total_runtime_ticks
        .fetch_add(cpu_ticks, Ordering::Relaxed);

    handle.stats.run_count.fetch_add(1, Ordering::Relaxed);

    handle
        .stats
        .max_runtime_ticks
        .fetch_max(cpu_ticks, Ordering::Relaxed);

    handle
        .stats
        .min_runtime_ticks
        .fetch_min(cpu_ticks, Ordering::Relaxed);
}
