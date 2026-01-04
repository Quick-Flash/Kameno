use core::sync::atomic::{AtomicU32, Ordering};

pub struct TaskCpuAccum {
    current_start: AtomicU32,
    accumulated: AtomicU32,
}

impl TaskCpuAccum {
    pub const fn new() -> Self {
        Self {
            current_start: AtomicU32::new(0),
            accumulated: AtomicU32::new(0),
        }
    }

    #[inline]
    pub fn exec_begin(&self, now: u32) {
        self.current_start.store(now, Ordering::Relaxed);
    }

    #[inline]
    pub fn exec_end(&self, now: u32) {
        let start = self.current_start.load(Ordering::Relaxed);
        let delta = now.wrapping_sub(start);
        self.accumulated.fetch_add(delta, Ordering::Relaxed);
    }

    #[inline]
    pub fn add_one(&self) {
        self.accumulated.fetch_add(1, Ordering::Relaxed);
    }

    #[inline]
    pub fn take_and_reset(&self) -> u32 {
        self.accumulated.swap(0, Ordering::Relaxed)
    }
}

#[cfg(target_os = "none")]
mod embassy_trace {
    use crate::linker::all_task_handles;
    use core::sync::atomic::Ordering;

    // start measuring a task
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_task_exec_begin(_executor_id: u32, task_id: u32) {
        let now = embassy_time::Instant::now().as_ticks() as u32;

        for handle in all_task_handles() {
            if handle.task_id.load(Ordering::Relaxed) == task_id {
                handle.cpu_accum.exec_begin(now);
                break;
            }
        }
    }

    // finish measuring a task
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_task_exec_end(_executor_id: u32, task_id: u32) {
        let now = embassy_time::Instant::now().as_ticks() as u32;

        for handle in all_task_handles() {
            if handle.task_id.load(Ordering::Relaxed) == task_id {
                handle.cpu_accum.exec_end(now);
                break;
            }
        }
    }

    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_executor_idle(_executor_id: u32) {}
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_task_ready_begin(_executor_id: u32, _task_id: u32) {}
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_task_new(_executor_id: u32, _task_id: u32) {}
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_task_end(_executor_id: u32, _task_id: u32) {}
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_poll_start(_executor_id: u32, _task_id: u32) {}
}
