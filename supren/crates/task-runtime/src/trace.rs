use core::cell::UnsafeCell;

pub struct TaskCpuAccum {
    current_start: UnsafeCell<u32>,
    accumulated: UnsafeCell<u32>,
}

unsafe impl Sync for TaskCpuAccum {}

impl TaskCpuAccum {
    pub const fn new() -> Self {
        Self {
            current_start: UnsafeCell::new(0),
            accumulated: UnsafeCell::new(0),
        }
    }

    #[inline]
    #[unsafe(link_section = ".ram")]
    pub unsafe fn exec_begin(&self, now: u32) {
        unsafe {
            *self.current_start.get() = now;
        }
    }

    #[inline]
    #[unsafe(link_section = ".ram")]
    pub unsafe fn exec_end(&self, now: u32) {
        let start = unsafe { *self.current_start.get() };
        let delta = now.wrapping_sub(start);
        unsafe {
            *self.accumulated.get() += delta;
        }
    }

    #[inline]
    #[unsafe(link_section = ".ram")]
    pub unsafe fn take_and_reset(&self) -> u32 {
        let old_accum = unsafe { *self.accumulated.get() };
        unsafe {
            *self.accumulated.get() = 0;
        }
        old_accum
    }
}

#[cfg(target_os = "none")]
mod embassy_trace {
    use crate::linker::all_task_handles;

    // start measuring a task
    #[unsafe(link_section = ".ram")]
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_task_exec_begin(_executor_id: u32, task_id: u32) {
        let now = embassy_time::Instant::now().as_ticks() as u32;

        for handle in all_task_handles() {
            if handle.task_id() == task_id {
                unsafe {
                    handle.cpu_accum.exec_begin(now);
                }
                break;
            }
        }
    }

    // finish measuring a task
    #[unsafe(link_section = ".ram")]
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_task_exec_end(_executor_id: u32, task_id: u32) {
        let now = embassy_time::Instant::now().as_ticks() as u32;

        for handle in all_task_handles() {
            if handle.task_id() == task_id {
                unsafe {
                    handle.cpu_accum.exec_end(now);
                }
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
