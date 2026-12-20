/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Hooks `task-runtime` calls on non-ARM targets (see its `arch` module).

/// Machine-mode interrupt enable bit in `mstatus`.
const MSTATUS_MIE: u32 = 1 << 3;

#[unsafe(no_mangle)]
fn __kameno_cycle_count() -> u32 {
    crate::cycles()
}

/// Mask interrupts on this core; returns the previous MIE state.
#[unsafe(no_mangle)]
fn __kameno_local_irq_save() -> u32 {
    let previous: u32;
    // SAFETY: atomically clears MIE and reads the old mstatus; affects only
    // this hart.
    unsafe { core::arch::asm!("csrrci {0}, mstatus, 8", out(reg) previous) };
    previous & MSTATUS_MIE
}

/// Restore the MIE state returned by `__kameno_local_irq_save`.
#[unsafe(no_mangle)]
fn __kameno_local_irq_restore(state: u32) {
    if state & MSTATUS_MIE != 0 {
        // SAFETY: re-enables interrupts that were enabled before the save.
        unsafe { core::arch::asm!("csrsi mstatus, 8") };
    }
}

/// Physical core for trace accounting.
#[unsafe(no_mangle)]
fn __kameno_trace_current_core() -> u8 {
    crate::core_id()
}
