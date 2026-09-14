/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::task_handle::TaskHandle;
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};

pub const MAX_CORES: usize = 4;

const TRACE_TASK_SLOTS: usize = 32;

struct TraceTaskSlot {
    task_id: AtomicU32,
    handle: AtomicPtr<TaskHandle>,
}

impl TraceTaskSlot {
    const fn new() -> Self {
        Self {
            task_id: AtomicU32::new(0),
            handle: AtomicPtr::new(core::ptr::null_mut()),
        }
    }
}

static TRACE_TASKS: [TraceTaskSlot; TRACE_TASK_SLOTS] =
    [const { TraceTaskSlot::new() }; TRACE_TASK_SLOTS];

/// Register direct task-id lookup once during spawn. Trace hooks run for every
/// poll, so they must not linearly scan all task handles.
pub fn register_task_handle(task_id: u32, handle: &'static TaskHandle) {
    let start = (task_id as usize >> 4) % TRACE_TASK_SLOTS;
    for offset in 0..TRACE_TASK_SLOTS {
        let slot = &TRACE_TASKS[(start + offset) % TRACE_TASK_SLOTS];
        let current = slot.task_id.load(Ordering::Acquire);
        if current == task_id {
            return;
        }
        if current == 0 {
            slot.handle
                .store(core::ptr::from_ref(handle).cast_mut(), Ordering::Relaxed);
            if slot
                .task_id
                .compare_exchange(0, task_id, Ordering::Release, Ordering::Relaxed)
                .is_ok()
            {
                return;
            }
        }
    }
    panic!("task trace lookup table full");
}

#[cfg(target_os = "none")]
fn task_handle_for(task_id: u32) -> Option<&'static TaskHandle> {
    let start = (task_id as usize >> 4) % TRACE_TASK_SLOTS;
    for offset in 0..TRACE_TASK_SLOTS {
        let slot = &TRACE_TASKS[(start + offset) % TRACE_TASK_SLOTS];
        let current = slot.task_id.load(Ordering::Acquire);
        if current == task_id {
            let handle = slot.handle.load(Ordering::Relaxed);
            if let Some(handle) = unsafe { handle.as_ref() } {
                return Some(handle);
            }
            break;
        }
        if current == 0 {
            break;
        }
    }
    // RP executors can assign task IDs after their cross-core spawn handoff.
    // Hash registration then races that first poll and silently loses all
    // accounting. Bounded fallback keeps telemetry correct; task count is
    // small and this runs only once per poll.
    let handles = crate::linker::all_task_handles();
    handles
        .iter()
        .copied()
        .find(|handle| handle.task_id() == task_id)
}

pub struct TaskCpuAccum {
    current_start: AtomicU32,
    accumulated_by_core: [AtomicU32; MAX_CORES],
    max_poll_ticks: AtomicU32,
    migrations: AtomicU32,
}

impl TaskCpuAccum {
    pub const fn new() -> Self {
        Self {
            current_start: AtomicU32::new(0),
            accumulated_by_core: [const { AtomicU32::new(0) }; MAX_CORES],
            max_poll_ticks: AtomicU32::new(0),
            migrations: AtomicU32::new(0),
        }
    }

    #[inline]
    pub fn exec_begin(&self, now: u32) {
        self.current_start.store(now, Ordering::Relaxed);
    }

    /// Returns the just-measured delta (`now` minus the matching `exec_begin`),
    /// in addition to folding it into the running accumulator.
    #[inline]
    pub fn exec_end(&self, now: u32, core: usize) -> u32 {
        let start = self.current_start.load(Ordering::Relaxed);
        let delta = now.wrapping_sub(start);
        if let Some(accumulated) = self.accumulated_by_core.get(core) {
            // Poll ownership guarantees one writer for this task. Avoid an
            // atomic RMW: RP2350 exclusive stores set its event register and
            // make following WFE return without sleeping.
            let total = accumulated.load(Ordering::Relaxed);
            accumulated.store(total.wrapping_add(delta), Ordering::Relaxed);
        }
        let max_poll = self.max_poll_ticks.load(Ordering::Relaxed);
        if delta > max_poll {
            self.max_poll_ticks.store(delta, Ordering::Relaxed);
        }
        delta
    }

    #[inline]
    pub fn take_and_reset(&self) -> [u32; MAX_CORES] {
        // Called only from this task's poll. `exec_end` cannot run
        // concurrently for same task because scheduler owns each poll.
        core::array::from_fn(|core| {
            let accumulated = &self.accumulated_by_core[core];
            let ticks = accumulated.load(Ordering::Relaxed);
            accumulated.store(0, Ordering::Relaxed);
            ticks
        })
    }

    pub fn take_max_poll_and_reset(&self) -> u32 {
        let ticks = self.max_poll_ticks.load(Ordering::Relaxed);
        self.max_poll_ticks.store(0, Ordering::Relaxed);
        ticks
    }

    #[inline]
    pub fn record_migration(&self) {
        // Poll ownership gives one writer. Avoid exclusive RMW in trace path.
        let current = self.migrations.load(Ordering::Relaxed);
        self.migrations
            .store(current.wrapping_add(1), Ordering::Relaxed);
    }

    pub fn take_migrations_and_reset(&self) -> u32 {
        let migrations = self.migrations.load(Ordering::Relaxed);
        self.migrations.store(0, Ordering::Relaxed);
        migrations
    }
}

impl Default for TaskCpuAccum {
    fn default() -> Self {
        Self::new()
    }
}

/// Per-executor accounting for time spent inside the scheduler's own
/// dispatch step (`poll_start` .. `executor_idle`) that ISN'T accounted
/// for by any task's own `TaskCpuAccum` — i.e. the scheduler's own
/// overhead for that wake/drain cycle, not the tasks it ran.
///
/// One slot per explicitly declared physical worker core. Executor address
/// verifies no second worker claims same core.
struct SchedulerCpuAccum {
    executor_id: AtomicU32,
    #[cfg_attr(not(target_os = "none"), allow(dead_code))]
    cycle_start: AtomicU32,
    #[cfg_attr(not(target_os = "none"), allow(dead_code))]
    task_busy_this_cycle: AtomicU32,
    accumulated_total: AtomicU32,
}

impl SchedulerCpuAccum {
    const fn new() -> Self {
        Self {
            executor_id: AtomicU32::new(0),
            cycle_start: AtomicU32::new(0),
            task_busy_this_cycle: AtomicU32::new(0),
            accumulated_total: AtomicU32::new(0),
        }
    }
}

const MAX_EXECUTORS: usize = 4;

static SCHEDULER_ACCUMS: [SchedulerCpuAccum; MAX_EXECUTORS] =
    [const { SchedulerCpuAccum::new() }; MAX_EXECUTORS];

/// Finds scheduler accumulator using executor's explicitly declared physical
/// core. `executor_id` rejects disagreement between telemetry tables.
fn slot_for(executor_id: u32) -> Option<(usize, &'static SchedulerCpuAccum)> {
    let core = embassy_executor::raw::worker_core_for_executor(executor_id)? as usize;
    let slot = SCHEDULER_ACCUMS.get(core)?;
    let current = slot.executor_id.load(Ordering::Acquire);
    if current == executor_id {
        return Some((core, slot));
    }
    if current == 0
        && slot
            .executor_id
            .compare_exchange(0, executor_id, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    {
        return Some((core, slot));
    }
    panic!("multiple scheduler executors declared for core {}", core);
}

/// Looks up explicitly declared physical core for worker executor.
pub fn core_index_for(executor_id: u32) -> u8 {
    slot_for(executor_id)
        .map(|(index, _)| index as u8)
        // `embassy_rp::executor::Executor::new()` is the RP-provided main
        // executor, but its public constructor does not expose a worker-core
        // assignment. Keep accounting instead of dropping every tick as
        // CORE_UNKNOWN; core 0 is its actual boot/execution core.
        .unwrap_or(0)
}

/// Read monotonic scheduler-overhead counter for physical core.
///
/// Executor is sole writer and uses plain atomic load/store. An atomic RMW
/// here would set RP2350 event register immediately before executor WFE,
/// turning idle loop into self-sustaining busy spin.
pub fn scheduler_overhead_total_for_core(core: u8) -> u32 {
    let Some(slot) = SCHEDULER_ACCUMS.get(core as usize) else {
        return 0;
    };
    if slot.executor_id.load(Ordering::Relaxed) == 0 {
        return 0;
    }
    slot.accumulated_total.load(Ordering::Relaxed)
}

#[cfg(target_os = "none")]
mod embassy_trace {
    use super::{slot_for, task_handle_for};
    use core::sync::atomic::Ordering;

    // Executor begins a wake/drain cycle: reset this cycle's task-busy
    // tally and mark when it started.
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_poll_start(executor_id: u32) {
        let now = embassy_time::Instant::now().as_ticks() as u32;

        if let Some((_, slot)) = slot_for(executor_id) {
            slot.cycle_start.store(now, Ordering::Relaxed);
            slot.task_busy_this_cycle.store(0, Ordering::Relaxed);
        }
    }

    // start measuring a task
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_task_exec_begin(executor_id: u32, task_id: u32) {
        let now = embassy_time::Instant::now().as_ticks() as u32;
        // Resolve physical core from explicit worker configuration.
        let core_index = super::core_index_for(executor_id);

        if let Some(handle) = task_handle_for(task_id) {
            let previous_core = handle.core.load(Ordering::Relaxed);
            if previous_core != crate::task_handle::CORE_UNKNOWN && previous_core != core_index {
                handle.cpu_accum.record_migration();
            }
            handle.cpu_accum.exec_begin(now);
            handle.core.store(core_index, Ordering::Relaxed);
        }
    }

    // finish measuring a task — also folds this task's just-measured busy
    // time into its executor's per-cycle tally, so `executor_idle` can
    // subtract it back out.
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_task_exec_end(executor_id: u32, task_id: u32) {
        let now = embassy_time::Instant::now().as_ticks() as u32;

        if let Some(handle) = task_handle_for(task_id) {
            let core = super::core_index_for(executor_id) as usize;
            let delta = handle.cpu_accum.exec_end(now, core);
            if let Some((_, slot)) = slot_for(executor_id) {
                // Executor is sole writer for its slot. Plain store avoids
                // setting RP2350 event register through exclusive RMW.
                let busy = slot.task_busy_this_cycle.load(Ordering::Relaxed);
                slot.task_busy_this_cycle
                    .store(busy.wrapping_add(delta), Ordering::Relaxed);
            }
        }
    }

    // Executor has finished draining ready tasks for this cycle: whatever
    // time isn't accounted for by the tasks it ran is this cycle's
    // scheduler overhead.
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_executor_idle(executor_id: u32) {
        let now = embassy_time::Instant::now().as_ticks() as u32;

        if let Some((_, slot)) = slot_for(executor_id) {
            let cycle_total = now.wrapping_sub(slot.cycle_start.load(Ordering::Relaxed));
            let task_busy = slot.task_busy_this_cycle.load(Ordering::Relaxed);
            let overhead = cycle_total.saturating_sub(task_busy);
            // Critical: no atomic RMW between this point and executor WFE.
            // RP2350 exclusive store sets event register; WFE would consume
            // that event immediately and spin through another empty poll.
            let total = slot.accumulated_total.load(Ordering::Relaxed);
            slot.accumulated_total
                .store(total.wrapping_add(overhead), Ordering::Relaxed);
        }
    }

    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_task_ready_begin(_executor_id: u32, _task_id: u32) {}
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_task_new(_executor_id: u32, _task_id: u32) {}
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_task_end(_executor_id: u32, _task_id: u32) {}
}
