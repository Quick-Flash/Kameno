// SPDX-License-Identifier: GPL-3.0-or-later

//! What gpulib's GPU worker (`gpu_async.c`) asks of its platform: locks, waits
//! and a place to run. The worker is not a thread here: the host calls
//! [`run_gpu`] on the other core when woken, and it returns when its queue is
//! empty.
//!
//! The statics are initialized data on purpose: the host sets them before the
//! machine starts, which zeroes this crate's `.bss`.

use alloc::boxed::Box;
use core::ffi::c_void;
use core::hint::spin_loop;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

type Worker = extern "C" fn(*mut c_void);

#[unsafe(link_section = ".data.ps1_host")]
static WORKER: AtomicUsize = AtomicUsize::new(0);
#[unsafe(link_section = ".data.ps1_host")]
static NEED_FENCE: AtomicBool = AtomicBool::new(false);
#[unsafe(link_section = ".data.ps1_host")]
static WAKE: AtomicUsize = AtomicUsize::new(0);
/// The other core is in the worker.
#[unsafe(link_section = ".data.ps1_host")]
static DRAWING: AtomicBool = AtomicBool::new(false);

/// `wake` makes the other core call [`run_gpu`] soon.
pub fn set_gpu_wake(wake: fn()) {
    WAKE.store(wake as usize, Ordering::Release);
}

/// Draw what is queued. Only one caller, on the core that is not the machine's.
pub fn run_gpu() {
    DRAWING.store(true, Ordering::SeqCst);
    let worker = WORKER.load(Ordering::SeqCst);
    if worker != 0 {
        // The routines it runs were copied into RAM by the other core.
        // SAFETY: an instruction barrier with no other effect; `WORKER` holds a `Worker`.
        unsafe {
            if NEED_FENCE.swap(false, Ordering::AcqRel) {
                core::arch::asm!("fence.i");
            }
            core::mem::transmute::<usize, Worker>(worker)(core::ptr::null_mut());
        }
    }
    crate::mdec::run_pending();
    DRAWING.store(false, Ordering::SeqCst);
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn kameno_gpu_wake() {
    let wake = WAKE.load(Ordering::Acquire);
    if wake != 0 {
        // SAFETY: only `set_gpu_wake` stores here.
        unsafe { core::mem::transmute::<usize, fn()>(wake)() };
    }
}

#[unsafe(no_mangle)]
extern "C" fn pcsxr_sthread_create(worker: Worker, _kind: u32) -> *mut c_void {
    if WAKE.load(Ordering::Acquire) == 0 {
        return core::ptr::null_mut();
    }
    NEED_FENCE.store(true, Ordering::Relaxed);
    WORKER.store(worker as usize, Ordering::Release);
    kameno_gpu_wake();
    core::ptr::without_provenance_mut(1)
}

#[unsafe(no_mangle)]
extern "C" fn sthread_join(_thread: *mut c_void) {
    WORKER.store(0, Ordering::SeqCst);
    // The queue is about to be freed: the other core leaves it first.
    while DRAWING.load(Ordering::SeqCst) {
        spin_loop();
    }
}

#[unsafe(no_mangle)]
extern "C" fn slock_new() -> *mut AtomicBool {
    Box::into_raw(Box::new(AtomicBool::new(false)))
}

#[unsafe(no_mangle)]
unsafe extern "C" fn slock_free(lock: *mut AtomicBool) {
    // SAFETY: from `slock_new`, and no longer used.
    drop(unsafe { Box::from_raw(lock) });
}

#[unsafe(no_mangle)]
extern "C" fn slock_lock(lock: &AtomicBool) {
    while lock.swap(true, Ordering::Acquire) {
        spin_loop();
    }
}

#[unsafe(no_mangle)]
extern "C" fn slock_unlock(lock: &AtomicBool) {
    lock.store(false, Ordering::Release);
}

#[unsafe(no_mangle)]
extern "C" fn scond_new() -> *mut AtomicU32 {
    Box::into_raw(Box::new(AtomicU32::new(0)))
}

#[unsafe(no_mangle)]
unsafe extern "C" fn scond_free(cond: *mut AtomicU32) {
    // SAFETY: from `scond_new`, and no longer used.
    drop(unsafe { Box::from_raw(cond) });
}

#[unsafe(link_section = ".data.ps1_host")]
static WAIT_CYCLES: AtomicU32 = AtomicU32::new(0);

pub fn take_wait_cycles() -> u32 {
    WAIT_CYCLES.swap(0, Ordering::Relaxed)
}

static MDEC: AtomicU32 = AtomicU32::new(0);
static SPU: AtomicU32 = AtomicU32::new(0);
static JIT: AtomicU32 = AtomicU32::new(0);
static GPU_DMA: AtomicU32 = AtomicU32::new(0);

#[unsafe(no_mangle)]
extern "C" fn kameno_cycles() -> u32 {
    cycles()
}

#[unsafe(no_mangle)]
extern "C" fn kameno_mdec_end(start: u32) {
    MDEC.fetch_add(cycles().wrapping_sub(start), Ordering::Relaxed);
}

#[unsafe(no_mangle)]
extern "C" fn kameno_spu_end(start: u32) {
    SPU.fetch_add(cycles().wrapping_sub(start), Ordering::Relaxed);
}

#[unsafe(no_mangle)]
extern "C" fn kameno_jit_end(start: u32) {
    JIT.fetch_add(cycles().wrapping_sub(start), Ordering::Relaxed);
}

#[unsafe(no_mangle)]
extern "C" fn kameno_dma_end(start: u32) {
    GPU_DMA.fetch_add(cycles().wrapping_sub(start), Ordering::Relaxed);
}

pub fn take_core_cycles() -> (u32, u32, u32, u32) {
    (MDEC.swap(0, Ordering::Relaxed), SPU.swap(0, Ordering::Relaxed),
        JIT.swap(0, Ordering::Relaxed), GPU_DMA.swap(0, Ordering::Relaxed))
}

fn cycles() -> u32 {
    let count;
    // SAFETY: read-only cycle counter.
    unsafe { core::arch::asm!("rdcycle {}", out(reg) count) };
    count
}

/// Spins: what it waits for is the other core's drawing, which is short.
#[unsafe(no_mangle)]
extern "C" fn scond_wait(cond: &AtomicU32, lock: &AtomicBool) {
    let start = cycles();
    let seen = cond.load(Ordering::Acquire);
    slock_unlock(lock);
    while cond.load(Ordering::Acquire) == seen {
        spin_loop();
    }
    slock_lock(lock);
    WAIT_CYCLES.fetch_add(cycles().wrapping_sub(start), Ordering::Relaxed);
}

#[unsafe(no_mangle)]
extern "C" fn scond_signal(cond: &AtomicU32) {
    cond.fetch_add(1, Ordering::Release);
}

static COMMANDS: [AtomicU32; 6] = [const { AtomicU32::new(0) }; 6];
static DETAIL: [AtomicU32; 12] = [const { AtomicU32::new(0) }; 12];
static LAST_DIRECT_CF: AtomicU32 = AtomicU32::new(0);
static LAST_SPR_CF: AtomicU32 = AtomicU32::new(0);

pub fn gpu_profile() -> [u32; 6] {
    core::array::from_fn(|i| COMMANDS[i].swap(0, Ordering::Relaxed))
}

pub fn gpu_detail_profile() -> ([u32; 12], u32, u32) {
    (
        core::array::from_fn(|i| DETAIL[i].swap(0, Ordering::Relaxed)),
        LAST_DIRECT_CF.swap(0, Ordering::Relaxed),
        LAST_SPR_CF.swap(0, Ordering::Relaxed),
    )
}

#[cfg(feature = "profile")]
pub(crate) fn prof_add(slot: usize, start: u32) {
    DETAIL[slot].fetch_add(cycles().wrapping_sub(start), Ordering::Relaxed);
}

#[cfg(feature = "profile")]
pub(crate) fn prof_inc(slot: usize) {
    DETAIL[slot].fetch_add(1, Ordering::Relaxed);
}

#[cfg(feature = "profile")]
pub(crate) fn prof_direct_cf(cf: u32) {
    LAST_DIRECT_CF.store(cf, Ordering::Relaxed);
}

#[cfg(feature = "profile")]
pub(crate) fn prof_spr_cf(cf: u32) {
    LAST_SPR_CF.store(cf, Ordering::Relaxed);
}

#[unsafe(no_mangle)]
extern "C" fn kameno_gpu_cmd(cmd: u32, start: u32) {
    let i = match cmd {
        0x20..=0x3f => (cmd >> 2) as usize & 3,
        0x60..=0x7f => 4,
        _ => 5,
    };
    COMMANDS[i].fetch_add(cycles().wrapping_sub(start), Ordering::Relaxed);
}
