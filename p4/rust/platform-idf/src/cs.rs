/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `critical-section` on one global IDF spinlock (`portENTER_CRITICAL_SAFE`).
//!
//! It masks interrupts on the calling core and excludes the other core, from
//! task or ISR context. Nesting is counted by the shim, so the restore state
//! carries nothing. The shim also defers any FreeRTOS yield requested while
//! the lock is held (see `supren_exec_notify_all`) until the outermost exit.

struct IdfCriticalSection;
critical_section::set_impl!(IdfCriticalSection);

// SAFETY: acquire/release are strictly paired by `critical-section`; the shim
// lock is reentrant per core and safe from ISRs.
unsafe impl critical_section::Impl for IdfCriticalSection {
    unsafe fn acquire() -> critical_section::RawRestoreState {
        unsafe { crate::ffi::supren_cs_enter() };
        0
    }

    unsafe fn release(_state: critical_section::RawRestoreState) {
        unsafe { crate::ffi::supren_cs_exit() };
    }
}
