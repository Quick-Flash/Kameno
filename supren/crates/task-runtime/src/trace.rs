/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::task_handle::TaskHandle;
#[cfg(not(feature = "static-tasks"))]
use core::sync::atomic::AtomicPtr;
use core::sync::atomic::{AtomicU32, Ordering};

/// Compile-time accounting capacity, selected by SUPREN_TELEMETRY_CORES (2 or 4).
pub const MAX_CORES: usize = include!(concat!(env!("OUT_DIR"), "/telemetry_cores.rs"));

#[cfg(any(target_os = "none", test))]
mod nested;

#[cfg(not(feature = "static-tasks"))]
const TRACE_TASK_SLOTS: usize = 32;

#[cfg(not(feature = "static-tasks"))]
struct TraceTaskSlot {
    task_id: AtomicU32,
    handle: AtomicPtr<TaskHandle>,
}

#[cfg(all(test, not(feature = "static-tasks")))]
mod registration_tests {
    use super::*;

    #[test]
    fn full_table_preserves_registered_handles() {
        static HANDLES: [TaskHandle; TRACE_TASK_SLOTS + 1] =
            [const { TaskHandle::new("TEST") }; TRACE_TASK_SLOTS + 1];
        for (index, handle) in HANDLES.iter().take(TRACE_TASK_SLOTS).enumerate() {
            register_task_handle((index as u32 + 1) << 4, handle);
        }
        let before: [(u32, *mut TaskHandle); TRACE_TASK_SLOTS] = core::array::from_fn(|index| {
            let slot = &TRACE_TASKS[index];
            (
                slot.task_id.load(Ordering::Relaxed),
                slot.handle.load(Ordering::Relaxed),
            )
        });
        register_task_handle(
            ((TRACE_TASK_SLOTS + 1) as u32) << 4,
            &HANDLES[TRACE_TASK_SLOTS],
        );
        for (slot, expected) in TRACE_TASKS.iter().zip(before) {
            assert_ne!(expected.0, 0);
            assert_eq!(
                (
                    slot.task_id.load(Ordering::Relaxed),
                    slot.handle.load(Ordering::Relaxed)
                ),
                expected
            );
        }
    }
}

#[cfg(not(feature = "static-tasks"))]
impl TraceTaskSlot {
    #[supren_no_panic::no_panic]
    const fn new() -> Self {
        Self {
            task_id: AtomicU32::new(0),
            handle: AtomicPtr::new(core::ptr::null_mut()),
        }
    }
}

#[cfg(not(feature = "static-tasks"))]
static TRACE_TASKS: [TraceTaskSlot; TRACE_TASK_SLOTS] =
    [const { TraceTaskSlot::new() }; TRACE_TASK_SLOTS];

/// Register direct task-id lookup once during spawn. Trace hooks run for every
/// poll, so they must not linearly scan all task handles.
#[supren_no_panic::no_panic]
pub fn register_task_handle(task_id: u32, handle: &'static TaskHandle) {
    #[cfg(feature = "static-tasks")]
    let _ = (task_id, handle);
    #[cfg(not(feature = "static-tasks"))]
    {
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
        // Full table still works: task_handle_for falls back to linker handles.
    }
}

#[cfg(all(target_os = "none", not(feature = "static-tasks")))]
#[supren_no_panic::no_panic]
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

#[cfg(all(target_os = "none", feature = "static-tasks"))]
#[supren_no_panic::no_panic]
fn task_handle_for(task_id: u32) -> Option<&'static TaskHandle> {
    crate::manifest::static_handle_for_id(task_id)
}

pub struct TaskCpuAccum {
    current_start: AtomicU32,
    accumulated_by_core: [AtomicU32; MAX_CORES],
    max_poll_ticks: AtomicU32,
    migrations: AtomicU32,
}

impl TaskCpuAccum {
    #[supren_no_panic::no_panic]
    pub const fn new() -> Self {
        Self {
            current_start: AtomicU32::new(0),
            accumulated_by_core: [const { AtomicU32::new(0) }; MAX_CORES],
            max_poll_ticks: AtomicU32::new(0),
            migrations: AtomicU32::new(0),
        }
    }

    /// `now` uses the executor's exclusive clock, excluding nested executor time.
    #[inline]
    #[supren_no_panic::no_panic]
    pub fn exec_begin(&self, now: u32) {
        self.current_start.store(now, Ordering::Relaxed);
    }

    /// Returns exclusive CPU ticks, using the same clock as `exec_begin`.
    /// Maximum poll ticks also exclude preemption; deadline lateness stays wall time.
    #[inline]
    #[supren_no_panic::no_panic]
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
    #[supren_no_panic::no_panic]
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

    #[supren_no_panic::no_panic]
    pub fn take_max_poll_and_reset(&self) -> u32 {
        let ticks = self.max_poll_ticks.load(Ordering::Relaxed);
        self.max_poll_ticks.store(0, Ordering::Relaxed);
        ticks
    }

    #[inline]
    #[supren_no_panic::no_panic]
    pub fn record_migration(&self) {
        // Poll ownership gives one writer. Avoid exclusive RMW in trace path.
        let current = self.migrations.load(Ordering::Relaxed);
        self.migrations
            .store(current.wrapping_add(1), Ordering::Relaxed);
    }

    #[supren_no_panic::no_panic]
    pub fn take_migrations_and_reset(&self) -> u32 {
        let migrations = self.migrations.load(Ordering::Relaxed);
        self.migrations.store(0, Ordering::Relaxed);
        migrations
    }
}

impl Default for TaskCpuAccum {
    #[supren_no_panic::no_panic]
    fn default() -> Self {
        Self::new()
    }
}

// Each physical core is sole writer. Readers on either core take atomic snapshots.
static SCHEDULER_TOTALS: [AtomicU32; MAX_CORES] = [const { AtomicU32::new(0) }; MAX_CORES];

/// Read monotonic scheduler-overhead counter for physical core.
///
/// Core is sole writer and uses plain atomic load/store. An atomic RMW
/// here would set RP2350 event register immediately before executor WFE,
/// turning idle loop into self-sustaining busy spin.
#[supren_no_panic::no_panic]
pub fn scheduler_overhead_total_for_core(core: u8) -> u32 {
    let Some(total) = SCHEDULER_TOTALS.get(core as usize) else {
        return 0;
    };
    total.load(Ordering::Relaxed)
}

// Diagnostics only: worker wake cycles and cycles that polled no task.
// Each core is sole writer; plain load/store keeps the pre-WFE path RMW-free.
#[cfg(feature = "diagnostics")]
static WAKE_CYCLES: [AtomicU32; MAX_CORES] = [const { AtomicU32::new(0) }; MAX_CORES];
#[cfg(feature = "diagnostics")]
static EMPTY_CYCLES: [AtomicU32; MAX_CORES] = [const { AtomicU32::new(0) }; MAX_CORES];

#[cfg(all(feature = "diagnostics", target_os = "none"))]
#[inline(always)]
#[supren_no_panic::no_panic]
fn record_cycle(core: usize, polls: Option<u32>) {
    let Some(polls) = polls else {
        return;
    };
    let (Some(cycles), Some(empty)) = (WAKE_CYCLES.get(core), EMPTY_CYCLES.get(core)) else {
        return;
    };
    cycles.store(
        cycles.load(Ordering::Relaxed).wrapping_add(1),
        Ordering::Relaxed,
    );
    if polls == 0 {
        empty.store(
            empty.load(Ordering::Relaxed).wrapping_add(1),
            Ordering::Relaxed,
        );
    }
}

/// Monotonic (wake cycles, empty wake cycles) for a core's thread worker.
#[cfg(feature = "diagnostics")]
#[supren_no_panic::no_panic]
pub fn wake_cycles_for_core(core: u8) -> (u32, u32) {
    let (Some(cycles), Some(empty)) = (
        WAKE_CYCLES.get(core as usize),
        EMPTY_CYCLES.get(core as usize),
    ) else {
        return (0, 0);
    };
    (
        cycles.load(Ordering::Relaxed),
        empty.load(Ordering::Relaxed),
    )
}

#[cfg(target_os = "none")]
mod embassy_trace {
    #[cfg(feature = "static-trace-context")]
    use super::TaskHandle;
    use super::{MAX_CORES, SCHEDULER_TOTALS, nested::CoreTrace, task_handle_for};
    use core::cell::UnsafeCell;
    use core::sync::atomic::Ordering;

    struct LocalTrace(UnsafeCell<CoreTrace>);
    // SAFETY: only the matching physical core accesses each slot, with local
    // interrupts masked. NMI/fault handlers must not invoke executor tracing.
    unsafe impl Sync for LocalTrace {}
    static CORES: [LocalTrace; MAX_CORES] =
        [const { LocalTrace(UnsafeCell::new(CoreTrace::new())) }; MAX_CORES];

    // Forced into RAM along with the four real trace hooks below: these run
    // on every single task poll on both cores, easily the hottest code
    // path in the firmware by call count — a comparably hot (1kHz) ADC
    // function measured real average-case CPU cost from XIP flash-cache
    // contention this session (see docs/smp-adc-validation.md), and this
    // runs far more often than that. See also the scheduler hot-path
    // functions forced into RAM in vendor/embassy-executor's raw/mod.rs
    // (`record_migration`'s doc comment there).
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    #[supren_no_panic::no_panic]
    fn with_core(f: impl FnOnce(usize, &mut CoreTrace, u32)) {
        unsafe extern "Rust" {
            // Board supplies physical identity, including inside interrupt executors.
            fn __supren_trace_current_core() -> u8;
        }
        // Local PRIMASK only: never acquire RP's cross-core critical-section lock.
        // Mask timestamp sampling and state updates together so preemption cannot
        // pair an old timestamp with a newer nesting state.
        crate::arch::local_irq_free(|| {
            let core = unsafe { __supren_trace_current_core() } as usize;
            let Some(local) = CORES.get(core) else {
                return;
            };
            let trace = unsafe { &mut *local.0.get() };
            let now = embassy_time::Instant::now().as_ticks() as u32;
            f(core, trace, now);
        });
    }

    #[cfg(feature = "static-trace-context")]
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    #[supren_no_panic::no_panic]
    fn with_known_core(core: u8, f: impl FnOnce(usize, &mut CoreTrace, u32)) {
        crate::arch::local_irq_free(|| {
            let Some(local) = CORES.get(usize::from(core)) else {
                return;
            };
            // Same sole-core/local-PRIMASK contract as with_core. The worker
            // supplies its physical identity; no SIO/core-ID lookup is needed.
            let trace = unsafe { &mut *local.0.get() };
            let now = embassy_time::Instant::now().as_ticks() as u32;
            f(usize::from(core), trace, now);
        });
    }

    #[cfg(feature = "static-trace-context")]
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    #[unsafe(no_mangle)]
    #[supren_no_panic::no_panic]
    pub extern "Rust" fn _embassy_trace_static_poll_start(core: u8, executor: u32) {
        with_known_core(core, |_, trace, now| trace.start(executor, now));
    }

    #[cfg(feature = "static-trace-context")]
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    #[unsafe(no_mangle)]
    #[supren_no_panic::no_panic]
    pub extern "Rust" fn _embassy_trace_static_idle(core: u8, executor: u32) {
        with_known_core(core, |core, trace, now| {
            #[cfg(feature = "diagnostics")]
            super::record_cycle(core, trace.outer_polls(executor));
            let Some(overhead) = trace.finish(executor, now) else {
                return;
            };
            let Some(total) = SCHEDULER_TOTALS.get(core) else {
                return;
            };
            // Preserve the load/store-only path immediately before WFE.
            total.store(
                total.load(Ordering::Relaxed).wrapping_add(overhead),
                Ordering::Relaxed,
            );
        });
    }

    /// # Safety
    /// Context is a permanent TaskHandle supplied by the manifest, or null.
    #[cfg(feature = "static-trace-context")]
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    #[unsafe(no_mangle)]
    #[supren_no_panic::no_panic]
    pub unsafe extern "Rust" fn _embassy_trace_static_exec_begin(
        core: u8,
        executor: u32,
        context: *const (),
        migrated: bool,
    ) {
        let handle = unsafe { context.cast::<TaskHandle>().as_ref() };
        with_known_core(core, |core, trace, now| {
            trace.task_begin(executor, now, core, handle, migrated)
        });
    }

    /// # Safety
    /// Context is a permanent TaskHandle supplied by the manifest, or null.
    #[cfg(feature = "static-trace-context")]
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    #[unsafe(no_mangle)]
    #[supren_no_panic::no_panic]
    pub unsafe extern "Rust" fn _embassy_trace_static_exec_end(
        core: u8,
        executor: u32,
        context: *const (),
    ) {
        let handle = unsafe { context.cast::<TaskHandle>().as_ref() };
        with_known_core(core, |core, trace, now| {
            trace.task_end(executor, now, core, handle)
        });
    }

    // Executor begins a wake/drain cycle: reset this cycle's task-busy
    // tally and mark when it started.
    // See `with_core`'s doc comment above.
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    #[unsafe(no_mangle)]
    #[supren_no_panic::no_panic]
    pub extern "Rust" fn _embassy_trace_poll_start(executor_id: u32) {
        with_core(|_, trace, now| trace.start(executor_id, now));
    }

    // start measuring a task
    // See `with_core`'s doc comment above.
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    #[unsafe(no_mangle)]
    #[supren_no_panic::no_panic]
    pub extern "Rust" fn _embassy_trace_task_exec_begin(executor_id: u32, task_id: u32) {
        with_core(|core, trace, now| {
            let handle = task_handle_for(task_id);
            let migrated = if let Some(handle) = handle {
                let previous_core = handle.core.load(Ordering::Relaxed);
                previous_core != crate::task_handle::CORE_UNKNOWN && previous_core != core as u8
            } else {
                false
            };
            trace.task_begin(executor_id, now, core, handle, migrated);
        });
    }

    // finish measuring a task — also folds this task's just-measured busy
    // time into its executor's per-cycle tally, so `executor_idle` can
    // subtract it back out.
    // See `with_core`'s doc comment above.
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    #[unsafe(no_mangle)]
    #[supren_no_panic::no_panic]
    pub extern "Rust" fn _embassy_trace_task_exec_end(executor_id: u32, task_id: u32) {
        with_core(|core, trace, now| {
            trace.task_end(executor_id, now, core, task_handle_for(task_id));
        });
    }

    // Executor has finished draining ready tasks for this cycle: whatever
    // time isn't accounted for by the tasks it ran is this cycle's
    // scheduler overhead.
    // See `with_core`'s doc comment above.
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    #[unsafe(no_mangle)]
    #[supren_no_panic::no_panic]
    pub extern "Rust" fn _embassy_trace_executor_idle(executor_id: u32) {
        with_core(|core, trace, now| {
            #[cfg(feature = "diagnostics")]
            super::record_cycle(core, trace.outer_polls(executor_id));
            let Some(overhead) = trace.finish(executor_id, now) else {
                return;
            };
            // Critical: no atomic RMW between this point and executor WFE.
            // RP2350 exclusive store sets event register; WFE would consume
            // that event immediately and spin through another empty poll.
            let Some(total) = SCHEDULER_TOTALS.get(core) else {
                return;
            };
            total.store(
                total.load(Ordering::Relaxed).wrapping_add(overhead),
                Ordering::Relaxed,
            );
        });
    }

    #[unsafe(no_mangle)]
    #[supren_no_panic::no_panic]
    pub extern "Rust" fn _embassy_trace_task_ready_begin(_executor_id: u32, _task_id: u32) {}
    #[unsafe(no_mangle)]
    #[supren_no_panic::no_panic]
    pub extern "Rust" fn _embassy_trace_task_new(_executor_id: u32, _task_id: u32) {}
    #[unsafe(no_mangle)]
    #[supren_no_panic::no_panic]
    pub extern "Rust" fn _embassy_trace_task_end(_executor_id: u32, _task_id: u32) {}
}
