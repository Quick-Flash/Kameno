/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Host-only instruction trace hook (`insn-trace` feature). The interpreter
//! calls the installed function once per executed instruction, before it runs,
//! with the instruction's address, opcode, Thumb state and current CPSR.

use core::sync::atomic::{AtomicUsize, Ordering};

pub type Hook = fn(pc: u32, insn: u32, thumb: bool, cpsr: u32);

static HOOK: AtomicUsize = AtomicUsize::new(0);

/// Install (or with `None`, remove) the per-instruction hook.
pub fn set_hook(hook: Option<Hook>) {
    HOOK.store(hook.map_or(0, |hook| hook as usize), Ordering::Relaxed);
}

#[inline(always)]
pub(crate) fn record(pc: u32, insn: u32, thumb: bool, cpsr: u32) {
    let raw = HOOK.load(Ordering::Relaxed);
    if raw != 0 {
        // SAFETY: only `set_hook` stores nonzero values, each a `Hook`.
        let hook: Hook = unsafe { core::mem::transmute::<usize, Hook>(raw) };
        hook(pc, insn, thumb, cpsr);
    }
}
