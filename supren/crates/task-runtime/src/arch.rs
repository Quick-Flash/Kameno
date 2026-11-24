/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The few CPU facilities CPU accounting needs, per architecture.
//!
//! Cortex-M (RP2350) uses the DWT cycle counter and PRIMASK directly. Other
//! bare-metal targets (the ESP32-P4 port) get them from the platform layer
//! through `extern "Rust"` hooks:
//!
//! - `__supren_cycle_count() -> u32`: this core's free-running cycle counter;
//! - `__supren_local_irq_save() -> u32` / `__supren_local_irq_restore(u32)`:
//!   mask and restore interrupts on the calling core only (never a
//!   cross-core lock), nestable through the returned state.

/// This core's free-running cycle counter.
#[cfg(all(target_arch = "arm", target_os = "none"))]
#[inline(always)]
#[supren_no_panic::no_panic]
pub(crate) fn cycle_count() -> u32 {
    cortex_m::peripheral::DWT::cycle_count()
}

/// This core's free-running cycle counter.
#[cfg(all(not(target_arch = "arm"), target_os = "none"))]
#[inline(always)]
#[supren_no_panic::no_panic]
pub(crate) fn cycle_count() -> u32 {
    unsafe extern "Rust" {
        fn __supren_cycle_count() -> u32;
    }
    // SAFETY: the platform hook only reads a counter.
    unsafe { __supren_cycle_count() }
}

/// Starts this core's cycle counter, where one must be enabled.
#[cfg(all(target_arch = "arm", target_os = "none"))]
#[supren_no_panic::no_panic]
pub(crate) fn enable_cycle_counter() {
    // SAFETY: only the trace-enable and cycle-counter-enable bits are set,
    // which nothing else in the firmware touches.
    let mut peripherals = unsafe { cortex_m::Peripherals::steal() };
    peripherals.DCB.enable_trace();
    peripherals.DWT.enable_cycle_counter();
}

/// Starts this core's cycle counter, where one must be enabled.
#[cfg(all(not(target_arch = "arm"), target_os = "none"))]
#[supren_no_panic::no_panic]
pub(crate) fn enable_cycle_counter() {}

/// Run `f` with interrupts masked on this core only.
#[cfg(all(target_arch = "arm", target_os = "none"))]
#[inline(always)]
pub(crate) fn local_irq_free<R>(f: impl FnOnce() -> R) -> R {
    cortex_m::interrupt::free(|_| f())
}

/// Run `f` with interrupts masked on this core only.
#[cfg(all(not(target_arch = "arm"), target_os = "none"))]
#[inline(always)]
pub(crate) fn local_irq_free<R>(f: impl FnOnce() -> R) -> R {
    unsafe extern "Rust" {
        fn __supren_local_irq_save() -> u32;
        fn __supren_local_irq_restore(state: u32);
    }
    // SAFETY: paired save/restore on the same core.
    let state = unsafe { __supren_local_irq_save() };
    let r = f();
    // SAFETY: restores the state saved above.
    unsafe { __supren_local_irq_restore(state) };
    r
}
