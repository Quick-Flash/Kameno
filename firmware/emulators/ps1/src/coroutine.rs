// SPDX-License-Identifier: GPL-3.0-or-later

//! The core's own stack. It reads the disc from deep inside a frame and wants
//! the sector there and then, while the host has to await the card; so the
//! core stops where it is, and goes on when the host has read.

use alloc::alloc::{Layout, alloc, dealloc};
use core::sync::atomic::{AtomicUsize, Ordering};

const STACK: usize = 128 * 1024;
const LAYOUT: Layout = match Layout::from_size_align(STACK, 16) {
    Ok(layout) => layout,
    Err(_) => unreachable!(),
};
/// `ra`, `s0`-`s11` and `fs0`-`fs11`.
const FRAME: usize = 112;

#[unsafe(link_section = ".data.ps1_host")]
static HOST_SP: AtomicUsize = AtomicUsize::new(0);
#[unsafe(link_section = ".data.ps1_host")]
static CORE_SP: AtomicUsize = AtomicUsize::new(0);

core::arch::global_asm!(
    ".section .text.kameno_ps1_switch, \"ax\"",
    ".global kameno_ps1_switch",
    "kameno_ps1_switch:",
    "addi sp, sp, -112",
    "sw ra, 0(sp)",
    "sw s0, 4(sp)",
    "sw s1, 8(sp)",
    "sw s2, 12(sp)",
    "sw s3, 16(sp)",
    "sw s4, 20(sp)",
    "sw s5, 24(sp)",
    "sw s6, 28(sp)",
    "sw s7, 32(sp)",
    "sw s8, 36(sp)",
    "sw s9, 40(sp)",
    "sw s10, 44(sp)",
    "sw s11, 48(sp)",
    "fsw fs0, 52(sp)",
    "fsw fs1, 56(sp)",
    "fsw fs2, 60(sp)",
    "fsw fs3, 64(sp)",
    "fsw fs4, 68(sp)",
    "fsw fs5, 72(sp)",
    "fsw fs6, 76(sp)",
    "fsw fs7, 80(sp)",
    "fsw fs8, 84(sp)",
    "fsw fs9, 88(sp)",
    "fsw fs10, 92(sp)",
    "fsw fs11, 96(sp)",
    "sw sp, 0(a0)",
    "mv sp, a1",
    "lw ra, 0(sp)",
    "lw s0, 4(sp)",
    "lw s1, 8(sp)",
    "lw s2, 12(sp)",
    "lw s3, 16(sp)",
    "lw s4, 20(sp)",
    "lw s5, 24(sp)",
    "lw s6, 28(sp)",
    "lw s7, 32(sp)",
    "lw s8, 36(sp)",
    "lw s9, 40(sp)",
    "lw s10, 44(sp)",
    "lw s11, 48(sp)",
    "flw fs0, 52(sp)",
    "flw fs1, 56(sp)",
    "flw fs2, 60(sp)",
    "flw fs3, 64(sp)",
    "flw fs4, 68(sp)",
    "flw fs5, 72(sp)",
    "flw fs6, 76(sp)",
    "flw fs7, 80(sp)",
    "flw fs8, 84(sp)",
    "flw fs9, 88(sp)",
    "flw fs10, 92(sp)",
    "flw fs11, 96(sp)",
    "addi sp, sp, 112",
    "ret",
);

unsafe extern "C" {
    fn kameno_ps1_switch(from: *mut usize, to: usize);
}

pub struct Stack(*mut u8);

impl Stack {
    /// A stack on which the first [`resume`] calls `entry`, which never returns.
    pub fn new(entry: extern "C" fn() -> !) -> Option<Self> {
        // SAFETY: the layout has a size.
        let base = unsafe { alloc(LAYOUT) };
        if base.is_null() {
            return None;
        }
        // SAFETY: the frame that `kameno_ps1_switch` takes off is at the top
        // of the block, its `ra` the entry.
        unsafe {
            let frame = base.add(STACK - FRAME);
            frame.write_bytes(0, FRAME);
            frame.cast::<usize>().write(entry as usize);
            CORE_SP.store(frame as usize, Ordering::Relaxed);
        }
        Some(Self(base))
    }
}

impl Drop for Stack {
    fn drop(&mut self) {
        // SAFETY: from `new`; what was on it is left behind.
        unsafe { dealloc(self.0, LAYOUT) };
    }
}

/// Run the core until it calls [`suspend`].
///
/// # Safety
/// A [`Stack`] is alive, and the caller is not on it.
pub unsafe fn resume() {
    // SAFETY: per the caller.
    unsafe { kameno_ps1_switch(HOST_SP.as_ptr(), CORE_SP.load(Ordering::Relaxed)) };
}

/// Back to the caller of [`resume`].
///
/// # Safety
/// On the core's stack.
pub unsafe fn suspend() {
    // SAFETY: per the caller.
    unsafe { kameno_ps1_switch(CORE_SP.as_ptr(), HOST_SP.load(Ordering::Relaxed)) };
}
