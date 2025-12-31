use core::cell::RefCell;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::mutex::Mutex;

#[derive(Clone, Copy)]
pub struct TaskStats {
    pub total_runtime_us: u64,
    pub run_count: u32,
}

impl TaskStats {
    pub const fn new() -> Self {
        Self {
            total_runtime_us: 0,
            run_count: 0,
        }
    }
}

pub struct TaskHandle {
    pub name: &'static str,
    pub stats: Mutex<CriticalSectionRawMutex, RefCell<TaskStats>>,
}

impl TaskHandle {
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            stats: Mutex::new(RefCell::new(TaskStats::new())),
        }
    }
}

#[inline]
pub async fn update_stats(handle: &TaskHandle, elapsed_us: u32) {
    let stats = handle.stats.lock().await;
    let mut stats = stats.borrow_mut();
    stats.total_runtime_us += elapsed_us as u64;
    stats.run_count += 1;
}
