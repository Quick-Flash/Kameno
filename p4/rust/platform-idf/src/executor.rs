/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SMP worker executors on FreeRTOS.
//!
//! The RP2350 port (`vendor/embassy-rp/src/executor.rs`) sleeps each worker
//! with WFE and wakes them with SEV, which reaches both cores. Here each
//! worker is a FreeRTOS task pinned to its core: it blocks in
//! `ulTaskNotifyTake`, and its pender notifies exactly that worker (the
//! fork's `wake_idle` already picks the target executor, so no broadcast is
//! needed). Notifications latch (counting semaphore), so a pend between
//! `poll()` marking the worker idle and the worker blocking is never lost.
//! That is the same contract as a latched SEV event, so the fork's idle
//! handshake (`poll` returns whether sleeping is safe, `clear_idle` after
//! waking) is used unchanged.

use core::marker::PhantomData;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use embassy_executor::{Spawner, raw};

use crate::ffi;

/// Number of worker cores (ESP32-P4 HP cores).
pub const CORES: usize = 2;

/// Per-core idle accounting. Statistics only: races between the reporter
/// and the worker can misattribute a few microseconds.
struct IdleStats {
    /// Completed sleeps, wrapping microseconds.
    idle_us: AtomicU32,
    /// Start of the sleep in progress (low 32 bits of µs), if `sleeping`.
    since: AtomicU32,
    sleeping: AtomicBool,
    sleeps: AtomicU32,
}

impl IdleStats {
    const fn new() -> Self {
        Self {
            idle_us: AtomicU32::new(0),
            since: AtomicU32::new(0),
            sleeping: AtomicBool::new(false),
            sleeps: AtomicU32::new(0),
        }
    }
}

static IDLE: [IdleStats; CORES] = [IdleStats::new(), IdleStats::new()];

#[unsafe(export_name = "__pender")]
fn __pender(context: *mut ()) {
    // SAFETY: the shim handles task, ISR and critical-section callers;
    // `context` is the worker's core number from `new_for_core`.
    unsafe { ffi::supren_exec_notify(context as usize as u32) };
}

/// A worker executor bound to one physical core.
pub struct Executor {
    inner: raw::Executor,
    core: u8,
    not_send: PhantomData<*mut ()>,
}

impl Executor {
    /// Create the worker for `core`. It must run on a task pinned to `core`.
    pub fn new_for_core(core: u8) -> Self {
        Self {
            inner: raw::Executor::new_for_core(usize::from(core) as *mut (), core),
            core,
            not_send: PhantomData,
        }
    }

    /// Register with the pender, run `init`, then poll forever.
    pub fn run(&'static mut self, init: impl FnOnce(Spawner)) -> ! {
        // SAFETY: called from the FreeRTOS task that will run this worker.
        unsafe { ffi::supren_exec_register_current(u32::from(self.core)) };
        init(self.inner.spawner());
        worker_loop(&self.inner, usize::from(self.core))
    }
}

/// Wrapping microseconds `core`'s worker has spent blocked, including a
/// sleep still in progress.
pub fn idle_us(core: usize) -> u32 {
    let Some(stats) = IDLE.get(core) else {
        return 0;
    };
    let done = stats.idle_us.load(Ordering::Relaxed);
    if stats.sleeping.load(Ordering::Acquire) {
        let since = stats.since.load(Ordering::Relaxed);
        done.wrapping_add((crate::now_us() as u32).wrapping_sub(since))
    } else {
        done
    }
}

/// Times `core`'s worker has blocked.
pub fn sleeps(core: usize) -> u32 {
    IDLE.get(core).map_or(0, |s| s.sleeps.load(Ordering::Relaxed))
}

/// Worker loop; runs on every wake, so it is placed in IRAM (see the
/// `supren_ramfunc` linker fragment), like the RP2350 SRAM placement.
#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
fn worker_loop(inner: &'static raw::Executor, core: usize) -> ! {
    let stats = IDLE.get(core);
    loop {
        // SAFETY: only this task polls this executor.
        if unsafe { inner.poll() } {
            let start = crate::now_us() as u32;
            if let Some(s) = stats {
                s.since.store(start, Ordering::Relaxed);
                s.sleeping.store(true, Ordering::Release);
            }
            // SAFETY: blocks this FreeRTOS task until notified.
            unsafe { ffi::supren_exec_wait() };
            if let Some(s) = stats {
                let slept = (crate::now_us() as u32).wrapping_sub(start);
                s.sleeping.store(false, Ordering::Release);
                s.idle_us.fetch_add(slept, Ordering::Relaxed);
                s.sleeps.fetch_add(1, Ordering::Relaxed);
            }
            inner.clear_idle();
        }
    }
}
