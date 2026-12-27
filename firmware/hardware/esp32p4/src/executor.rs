/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! One SMP executor worker per core (the `vendor/embassy-executor` fork).
//!
//! Built from:
//!
//! - `__pender(core)` sets that core's `PENDED` flag and, for the other
//!   core, raises its software interrupt (FROM_CPU_INTR2 for core 0,
//!   FROM_CPU_INTR3 for core 1; esp-hal keeps 0 and 1 for its own IPC).
//! - An idle worker masks interrupts, checks `PENDED`, and only then runs
//!   `wfi`. A wake that lands between the executor going idle and the
//!   `wfi` is therefore never lost: either the flag is already set, or the
//!   interrupt is pending and `wfi` returns at once (RISC-V `wfi` wakes on
//!   a pending enabled interrupt even with `mstatus.MIE` clear).
//! - The software interrupt handler only acknowledges the interrupt; its
//!   job is to end the `wfi`.

use core::marker::PhantomData;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use embassy_executor::{Spawner, raw};
use esp_hal::interrupt::software::SoftwareInterrupt;
use esp_hal::interrupt::{InterruptHandler, Priority};
use esp_hal::peripherals::{FROM_CPU_INTR2, FROM_CPU_INTR3};

pub const CORES: usize = 2;

struct IdleStats {
    idle_us: AtomicU32,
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

/// Set each time the worker passes through its loop, cleared by [`both_alive`].
static ALIVE: [AtomicBool; CORES] = [AtomicBool::new(false), AtomicBool::new(false)];

/// Set by `__pender`, cleared by the worker before it decides to sleep.
static PENDED: [AtomicBool; CORES] = [AtomicBool::new(false), AtomicBool::new(false)];

/// A worker's software interrupt is bound once its core registered it.
/// Before that the worker hasn't slept yet, so it needs no interrupt.
static REGISTERED: [AtomicBool; CORES] = [AtomicBool::new(false), AtomicBool::new(false)];

#[esp_hal::ram]
#[unsafe(export_name = "__pender")]
fn __pender(context: *mut ()) {
    let target = context as usize;
    let (Some(pended), Some(registered)) = (PENDED.get(target), REGISTERED.get(target)) else {
        return;
    };
    pended.store(true, Ordering::Release);
    if target != usize::from(crate::core_id()) && registered.load(Ordering::Acquire) {
        raise(target);
    }
}

#[esp_hal::ram]
fn raise(target: usize) {
    // SAFETY: only `raise`/`reset` touch these registers after the worker
    // bound the handler; both are single register writes.
    if target == 0 {
        SoftwareInterrupt::<2>::new(unsafe { FROM_CPU_INTR2::steal() }).raise();
    } else {
        SoftwareInterrupt::<3>::new(unsafe { FROM_CPU_INTR3::steal() }).raise();
    }
}

#[esp_hal::ram]
extern "C" fn wake_core0() {
    // SAFETY: see `raise`.
    SoftwareInterrupt::<2>::new(unsafe { FROM_CPU_INTR2::steal() }).reset();
}

#[esp_hal::ram]
extern "C" fn wake_core1() {
    // SAFETY: see `raise`.
    SoftwareInterrupt::<3>::new(unsafe { FROM_CPU_INTR3::steal() }).reset();
}

/// Binds this core's wake interrupt to this core (esp-hal binds a software
/// interrupt to the core that sets its handler).
fn register(core: usize) {
    // SAFETY: each core binds only its own interrupt, once, from `run`.
    if core == 0 {
        let mut sw = SoftwareInterrupt::<2>::new(unsafe { FROM_CPU_INTR2::steal() });
        sw.set_interrupt_handler(InterruptHandler::new(wake_core0, Priority::Priority1));
    } else {
        let mut sw = SoftwareInterrupt::<3>::new(unsafe { FROM_CPU_INTR3::steal() });
        sw.set_interrupt_handler(InterruptHandler::new(wake_core1, Priority::Priority1));
    }
    if let Some(r) = REGISTERED.get(core) {
        r.store(true, Ordering::Release);
    }
}

pub struct Executor {
    inner: raw::Executor,
    core: u8,
    not_send: PhantomData<*mut ()>,
}

impl Executor {
    pub fn new_for_core(core: u8) -> Self {
        Self {
            inner: raw::Executor::new_for_core(usize::from(core) as *mut (), core),
            core,
            not_send: PhantomData,
        }
    }

    /// Runs the worker on the current core, which must be `core`.
    pub fn run(&'static mut self, init: impl FnOnce(Spawner)) -> ! {
        register(usize::from(self.core));
        init(self.inner.spawner());
        worker_loop(&self.inner, usize::from(self.core))
    }
}

/// Microseconds core `core` has spent asleep since boot (wraps).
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

/// Number of times core `core` went to sleep (wraps).
pub fn sleeps(core: usize) -> u32 {
    IDLE.get(core).map_or(0, |s| s.sleeps.load(Ordering::Relaxed))
}

/// Whether both workers passed through their loop since the last `true`.
pub fn both_alive() -> bool {
    let alive = ALIVE.iter().all(|core| core.load(Ordering::Relaxed));
    if alive {
        ALIVE.iter().for_each(|core| core.store(false, Ordering::Relaxed));
    }
    // An idle worker has to wake to show it is alive next time.
    (0..CORES).for_each(|core| __pender(core as *mut ()));
    alive
}

/// Sleeps until `__pender` targets this core. Returns at once if it already did.
#[esp_hal::ram]
fn wait(core: usize) {
    let Some(pended) = PENDED.get(core) else {
        return;
    };
    // SAFETY: masks this core's interrupts (mstatus.MIE) around the check and
    // the `wfi`; the closing `csrsi` re-enables them so the pending wake
    // interrupt is taken. No memory is touched in between.
    unsafe { core::arch::asm!("csrci mstatus, 8") };
    if !pended.swap(false, Ordering::AcqRel) {
        unsafe { core::arch::asm!("wfi") };
    }
    unsafe { core::arch::asm!("csrsi mstatus, 8") };
}

#[esp_hal::ram]
fn worker_loop(inner: &'static raw::Executor, core: usize) -> ! {
    let stats = IDLE.get(core);
    loop {
        if let Some(alive) = ALIVE.get(core) {
            alive.store(true, Ordering::Relaxed);
        }
        // SAFETY: each executor is polled only by its own worker loop.
        if unsafe { inner.poll() } {
            let start = crate::now_us() as u32;
            if let Some(s) = stats {
                s.since.store(start, Ordering::Relaxed);
                s.sleeping.store(true, Ordering::Release);
            }
            wait(core);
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
