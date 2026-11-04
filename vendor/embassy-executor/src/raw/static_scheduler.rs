/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Manifest-bound worker backend. Future/control storage and timer ABI stay put.
//! READY and RUNNING share one atomic modification order; no intrusive queues
//! or cross-core critical sections participate in these tasks' scheduling.

#[cfg(not(feature = "scheduler-static-compact"))]
use core::ptr;
#[cfg(not(feature = "scheduler-static-compact"))]
use core::sync::atomic::AtomicPtr;
use core::sync::atomic::{AtomicU32, Ordering};

#[cfg(not(all(cortex_m, feature = "scheduler-static-broadcast")))]
use super::IDLE_TABLE;
#[cfg(not(feature = "scheduler-static-compact"))]
use super::TaskHeader;
#[cfg(feature = "scheduler-static-compact")]
use super::static_task::{self, StaticTaskDescriptor};
use super::{SyncExecutor, TaskRef, idle_slot_for};

#[cfg(not(feature = "scheduler-static-compact"))]
const CAPACITY: usize = 16;
static STATE: AtomicU32 = AtomicU32::new(0);
static LIVE: AtomicU32 = AtomicU32::new(0);
static MOVABLE: AtomicU32 = AtomicU32::new(0);
#[cfg(not(feature = "scheduler-static-compact"))]
static HOME: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
#[cfg(not(feature = "scheduler-static-compact"))]
static TASKS: [AtomicPtr<TaskHeader>; CAPACITY] =
    [const { AtomicPtr::new(ptr::null_mut()) }; CAPACITY];
#[cfg(feature = "scheduler-static-compact")]
static INITIALIZED: AtomicU32 = AtomicU32::new(0);

/// Publication must be globally observable before a remote core consumes SEV.
#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
fn notify_workers() {
    #[cfg(all(cortex_m, feature = "scheduler-static-broadcast"))]
    {
        unsafe extern "Rust" {
            fn __embassy_static_notify_workers();
        }
        // The platform hook publishes SRAM before broadcasting to both workers.
        unsafe { __embassy_static_notify_workers() };
    }
    #[cfg(not(all(cortex_m, feature = "scheduler-static-broadcast")))]
    {
        #[cfg(cortex_m)]
        cortex_m::asm::dsb();
        for worker in IDLE_TABLE.iter().take(2) {
            let executor = worker.executor.load(Ordering::Acquire);
            if let Some(executor) = unsafe { executor.as_ref() } {
                executor.pender.pend();
            }
        }
    }
}

// SUPREN PATCH (`scheduler-static-local-wake`): a wake raised in *thread mode*
// on a worker core runs inside that core's claim loop (a poll, or the finish
// that follows one). That loop reclaims before it can reach WFE, so if the
// task may run on this core, no event is needed and the idle peer is left
// asleep. Handler-mode wakes always notify: whether an exception return sets
// the event register before a racing WFE is not relied upon.
#[cfg(feature = "scheduler-static-local-wake")]
unsafe extern "Rust" {
    /// Physical core in bits 0..7; bit 7 set when called in handler mode.
    fn __embassy_static_local_worker() -> u8;
}

/// Per core: notifications skipped by local-wake, and notifications sent.
#[cfg(feature = "scheduler-static-local-wake")]
static NOTIFY_STATS: [[AtomicU32; 2]; 2] = [const { [const { AtomicU32::new(0) }; 2] }; 2];

/// Monotonic (skipped, sent) wake notifications for `core` (statistics only:
/// plain load/store, so a same-core preemption may drop an increment).
#[cfg(feature = "scheduler-static-local-wake")]
pub fn static_notify_stats(core: usize) -> (u32, u32) {
    let Some(stats) = NOTIFY_STATS.get(core) else {
        return (0, 0);
    };
    (stats[0].load(Ordering::Relaxed), stats[1].load(Ordering::Relaxed))
}

#[cfg(feature = "scheduler-static-local-wake")]
#[inline(always)]
fn count_notify(context: u8, skipped: bool) {
    let counter = &NOTIFY_STATS[usize::from(context & 1)][usize::from(!skipped)];
    counter.store(counter.load(Ordering::Relaxed).wrapping_add(1), Ordering::Relaxed);
}

/// Notify unless this thread-mode worker can claim `slot` itself.
#[cfg(feature = "scheduler-static-local-wake")]
#[inline(always)]
fn notify_unless_local(slot: usize) {
    let context = unsafe { __embassy_static_local_worker() };
    let local = context & 0x80 == 0
        && (static_task::table().home[usize::from(context & 1)] | MOVABLE.load(Ordering::Acquire))
            & (1 << slot)
            != 0;
    count_notify(context, local);
    if !local {
        notify_workers();
    }
}

#[inline(always)]
fn registered_slot(task: TaskRef) -> Option<usize> {
    #[cfg(feature = "scheduler-static-compact")]
    {
        task.compact()
            .map(|descriptor| usize::from(descriptor.slot))
    }
    #[cfg(not(feature = "scheduler-static-compact"))]
    {
        let slot = usize::from(task.header().static_slot.load(Ordering::Relaxed));
        TASKS.get(slot).and_then(|entry| {
            (entry.load(Ordering::Acquire) == task.as_ptr().cast_mut()).then_some(slot)
        })
    }
}

#[cfg(not(feature = "scheduler-static-compact"))]
pub(super) fn activate(executor: &'static SyncExecutor, task: TaskRef) {
    let slot = usize::from(task.header().static_slot.load(Ordering::Relaxed));
    let core = usize::from(executor.worker_core.unwrap());
    assert!(core < 2 && slot < CAPACITY);
    idle_slot_for(executor as *const SyncExecutor);
    // A permanent slot cannot replace a completed task or alias another future.
    assert!(
        TASKS[slot]
            .compare_exchange(
                ptr::null_mut(),
                task.as_ptr().cast_mut(),
                Ordering::Release,
                Ordering::Relaxed,
            )
            .is_ok(),
        "static worker slot already initialized"
    );
    let bit = 1 << slot;
    HOME[core].fetch_or(bit, Ordering::Release);
    LIVE.fetch_or(bit, Ordering::Release);
    STATE.fetch_or(bit, Ordering::AcqRel);
    notify_workers();
}

#[cfg(feature = "scheduler-static-compact")]
pub(super) fn initialize_static(descriptor: &'static StaticTaskDescriptor) -> bool {
    assert!(
        static_task::table().tasks[usize::from(descriptor.slot)]
            .is_some_and(|known| core::ptr::eq(known, descriptor)),
        "descriptor is not in manifest"
    );
    INITIALIZED.fetch_or(1 << descriptor.slot, Ordering::AcqRel) & (1 << descriptor.slot) == 0
}

#[cfg(feature = "scheduler-static-compact")]
pub(super) fn activate_static(
    executor: &'static SyncExecutor,
    descriptor: &'static StaticTaskDescriptor,
) {
    idle_slot_for(executor as *const SyncExecutor);
    descriptor
        .control()
        .set_core(descriptor.home, Ordering::Relaxed);
    #[cfg(feature = "_any_trace")]
    super::trace::task_new(executor, &descriptor.task_ref());
    let bit = 1 << descriptor.slot;
    LIVE.fetch_or(bit, Ordering::Release);
    STATE.fetch_or(bit, Ordering::AcqRel);
    notify_workers();
}

pub(super) fn release(task: TaskRef) -> bool {
    if let Some(slot) = registered_slot(task) {
        #[cfg(not(feature = "scheduler-static-compact"))]
        if !task.header().static_migratable.load(Ordering::Relaxed) {
            return false;
        }
        #[cfg(feature = "scheduler-static-compact")]
        if !task.compact().unwrap().migratable {
            return false;
        }
        MOVABLE.fetch_or(1 << slot, Ordering::Release);
        notify_workers();
    }
    true
}

pub(super) fn retire(task: TaskRef) {
    if let Some(slot) = registered_slot(task) {
        // Keep RUNNING until drop and trace completion have ended every borrow.
        LIVE.fetch_and(!(1 << slot), Ordering::Release);
    }
}

#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
pub(super) fn wake(task: TaskRef) -> bool {
    let Some(slot) = registered_slot(task) else {
        return false;
    };
    let ready = 1 << slot;
    if LIVE.load(Ordering::Acquire) & ready != 0 {
        let old = STATE.fetch_or(ready, Ordering::AcqRel);
        if old & (ready | (ready << 16)) == 0 {
            #[cfg(feature = "scheduler-static-local-wake")]
            notify_unless_local(slot);
            #[cfg(not(feature = "scheduler-static-local-wake"))]
            notify_workers();
        }
    }
    true
}

#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
pub(super) fn claim(core: usize, cursor: u8) -> Option<(usize, TaskRef)> {
    let mut observed = STATE.load(Ordering::Acquire);
    loop {
        // Worker construction restricts core to 0/1; masking encodes that
        // invariant without a bounds-check branch in every ownership attempt.
        #[cfg(not(feature = "scheduler-static-compact"))]
        let home = HOME[core & 1].load(Ordering::Acquire);
        #[cfg(feature = "scheduler-static-compact")]
        let home = static_task::table().home[core & 1];
        let allowed = home | MOVABLE.load(Ordering::Acquire);
        let candidates =
            observed & !(observed >> 16) & LIVE.load(Ordering::Acquire) & allowed & 0xffff;
        if candidates == 0 {
            // Load-only empty path: no exclusive instruction before WFE.
            return None;
        }
        let rotated = ((candidates | (candidates << 16)) >> cursor).trailing_zeros();
        let slot = ((u32::from(cursor) + rotated) & 15) as usize;
        let ready = 1 << slot;
        let running = ready << 16;
        let desired = (observed & !ready) | running;
        match STATE.compare_exchange_weak(observed, desired, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => {
                // A retained candidate may span retirement and a stale wake (ABA).
                if LIVE.load(Ordering::Acquire) & ready == 0 {
                    STATE.fetch_and(!running, Ordering::AcqRel);
                    observed = STATE.load(Ordering::Acquire);
                    continue;
                }
                // SAFETY: activation published a permanent valid TaskHeader;
                // RUNNING now grants this worker exclusive future access.
                #[cfg(not(feature = "scheduler-static-compact"))]
                let task = unsafe { TaskRef::from_ptr(TASKS[slot].load(Ordering::Acquire)) };
                #[cfg(feature = "scheduler-static-compact")]
                let task = static_task::table().tasks[slot].unwrap().task_ref();
                return Some((slot, task));
            }
            Err(actual) => observed = actual,
        }
    }
}

#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
pub(super) fn finish(slot: usize, complete: bool) {
    let ready = 1 << slot;
    let running = ready << 16;
    #[cfg(feature = "scheduler-static-direct-finish")]
    let live = !complete;
    #[cfg(not(feature = "scheduler-static-direct-finish"))]
    let live = {
        let _ = complete;
        LIVE.load(Ordering::Acquire) & ready != 0
    };
    let clear = if live { running } else { running | ready };
    let old = STATE.fetch_and(!clear, Ordering::AcqRel);
    // local-wake: the finishing worker loops back into claim immediately, and
    // it just ran this task, so it may run it again: no event needed.
    #[cfg(not(feature = "scheduler-static-local-wake"))]
    if live && old & ready != 0 {
        notify_workers();
    }
    #[cfg(feature = "scheduler-static-local-wake")]
    let _ = (live, old);
}
