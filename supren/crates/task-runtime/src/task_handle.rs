use crate::trace::TaskCpuAccum;
use core::cell::UnsafeCell;
use core::cmp::{max, min};

pub struct TaskStats {
    pub total_runtime_ticks: UnsafeCell<u32>,
    pub run_count: UnsafeCell<u32>,
    pub max_runtime_ticks: UnsafeCell<u32>,
    pub min_runtime_ticks: UnsafeCell<u32>,
}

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
    pub fn total_runtime_ticks(&self) -> u32 {
        unsafe { *self.total_runtime_ticks.get() }
    }

    #[inline]
    #[unsafe(link_section = ".ram")]
    pub fn run_count(&self) -> u32 {
        unsafe { *self.run_count.get() }
    }

    #[inline]
    #[unsafe(link_section = ".ram")]
    pub fn max_runtime_ticks(&self) -> u32 {
        unsafe { *self.max_runtime_ticks.get() }
    }

    #[inline]
    #[unsafe(link_section = ".ram")]
    pub fn min_runtime_ticks(&self) -> u32 {
        unsafe { *self.min_runtime_ticks.get() }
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

#[unsafe(link_section = ".ram")]
unsafe fn update_stats(handle: &TaskHandle) {
    unsafe {
        let cpu_ticks = handle.cpu_accum.take_and_reset();

        *handle.stats.total_runtime_ticks.get() += cpu_ticks;

        *handle.stats.run_count.get() += 1;

        *handle.stats.max_runtime_ticks.get() =
            max(*handle.stats.max_runtime_ticks.get(), cpu_ticks);

        *handle.stats.min_runtime_ticks.get() =
            min(*handle.stats.min_runtime_ticks.get(), cpu_ticks);
    }
}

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
    pub unsafe fn update_stats(&self) {
        unsafe {
            update_stats(self);
        }
    }

    #[inline]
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
