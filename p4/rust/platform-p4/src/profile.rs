/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with
 * this file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Development PC sampler (feature `pc-profile`). TIMG0 timer 0 interrupts
//! core 0 and TIMG1 timer 0 interrupts core 1; each handler stores `mepc`
//! (the interrupted PC) in that core's ring. A task drains the rings with
//! [`drain`]. Each interrupt binds to the core that called [`bind_this_core`].

use core::sync::atomic::{AtomicU32, Ordering};

use esp_hal::interrupt::{InterruptHandler, Priority};
use esp_hal::peripherals::{TIMG0, TIMG1};
use esp_hal::time::Duration;
use esp_hal::timer::Timer as _;
use esp_hal::timer::timg::{Timer, TimerGroup};

/// Samples per ring (power of two).
const RING: usize = 2048;

struct Ring {
    pcs: [AtomicU32; RING],
    /// Samples ever written; only the handler stores to it.
    head: AtomicU32,
}

static RINGS: [Ring; 2] = [const { Ring { pcs: [const { AtomicU32::new(0) }; RING], head: AtomicU32::new(0) } }; 2];

/// Index = core. Written once by `install` before core 1 starts, then each
/// handler touches only its own entry.
static mut TIMERS: [Option<Timer<'static>>; 2] = [None, None];

/// Take the timers. Call once on core 0, before core 1 starts.
pub(crate) fn install(tg0: TIMG0<'static>, tg1: TIMG1<'static>) {
    let t0 = TimerGroup::new(tg0).timer0;
    let t1 = TimerGroup::new(tg1).timer0;
    // SAFETY: single call before any interrupt is bound or core 1 runs.
    unsafe { *(&raw mut TIMERS) = [Some(t0), Some(t1)] };
    bind_this_core();
}

/// Bind the calling core's timer interrupt to this core. Core 0 is done by
/// `install`; core 1 calls this at the start of its entry.
pub fn bind_this_core() {
    let core = crate::core_id() as usize;
    let handler = if core == 0 { handler0 } else { handler1 };
    // SAFETY: `install` ran before this core got here; the interrupt is not
    // enabled yet, so no handler races this access.
    if let Some(Some(timer)) = unsafe { (*(&raw mut TIMERS)).get_mut(core) } {
        timer.set_interrupt_handler(InterruptHandler::new(handler, Priority::Priority3));
    }
}

/// Start sampling on both cores at `hz`.
pub fn start(hz: u32) {
    for core in 0..2 {
        // SAFETY: the handlers only call `clear_interrupt` and re-read nothing
        // else here; register writes from another core are harmless.
        if let Some(Some(timer)) = unsafe { (*(&raw mut TIMERS)).get_mut(core) } {
            timer.stop();
            let _ = timer.load_value(Duration::from_micros(u64::from(1_000_000 / hz)));
            timer.enable_auto_reload(true);
            timer.clear_interrupt();
            timer.enable_interrupt(true);
            timer.start();
        }
    }
}

/// Stop sampling on both cores.
pub fn stop() {
    for core in 0..2 {
        // SAFETY: see `start`.
        if let Some(Some(timer)) = unsafe { (*(&raw mut TIMERS)).get_mut(core) } {
            timer.enable_interrupt(false);
            timer.stop();
            timer.clear_interrupt();
        }
    }
}

/// Copy new samples of `core` into `out`, advancing `seen`. If the ring
/// overran, the oldest samples are lost. Returns how many were copied.
pub fn drain(core: usize, seen: &mut u32, out: &mut [u32]) -> usize {
    let ring = &RINGS[core & 1];
    let head = ring.head.load(Ordering::Acquire);
    let mut from = *seen;
    let mut n = head.wrapping_sub(from) as usize;
    if n > RING {
        from = head.wrapping_sub(RING as u32);
        n = RING;
    }
    n = n.min(out.len());
    for (i, slot) in out.iter_mut().take(n).enumerate() {
        *slot = ring.pcs[from.wrapping_add(i as u32) as usize % RING].load(Ordering::Relaxed);
    }
    *seen = from.wrapping_add(n as u32);
    n
}

#[esp_hal::ram]
fn sample(core: usize) {
    let pc: u32;
    // SAFETY: reads a CSR; no side effects.
    unsafe { core::arch::asm!("csrr {0}, mepc", out(reg) pc) };
    // SAFETY: this core's handler is the only user of its timer entry.
    if let Some(Some(timer)) = unsafe { (*(&raw mut TIMERS)).get_mut(core) } {
        timer.clear_interrupt();
    }
    let ring = &RINGS[core];
    let head = ring.head.load(Ordering::Relaxed);
    ring.pcs[head as usize % RING].store(pc, Ordering::Relaxed);
    ring.head.store(head.wrapping_add(1), Ordering::Release);
}

#[esp_hal::ram]
extern "C" fn handler0() {
    sample(0);
}

#[esp_hal::ram]
extern "C" fn handler1() {
    sample(1);
}
