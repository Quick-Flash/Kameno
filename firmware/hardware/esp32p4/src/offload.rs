/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Blocking work runs inline on the calling executor: there are no helper
//! threads on bare esp-hal. Work that needs a deep stack gets one of its
//! own in PSRAM, as core 0's main stack is only what internal RAM is left.

use core::alloc::Layout;
use core::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};

/// A lane. Kept for API compatibility; it only counts jobs.
pub struct Lane {
    /// Jobs started / finished (diagnostics).
    pub started_jobs: AtomicUsize,
    pub finished_jobs: AtomicUsize,
}

impl Lane {
    const fn new() -> Self {
        Self { started_jobs: AtomicUsize::new(0), finished_jobs: AtomicUsize::new(0) }
    }
}

/// SD transfers, JPEG decode, PPA scaling.
pub static IO: Lane = Lane::new();
/// Wi-Fi and Bluetooth calls.
pub static NET: Lane = Lane::new();
/// Decoders with large frames and interpreters that recurse deeply (the
/// PICO-8 player): runs on a stack of [`DEEP_STACK`] bytes.
pub static DEEP: Lane = Lane::new();

/// Run `f` on the fast I/O lane.
pub async fn run<F, R>(f: F) -> R
where
    F: FnOnce() -> R + Send,
    R: Send,
{
    run_on(&IO, f).await
}

/// Run `f` inline and return its result.
pub async fn run_on<F, R>(lane: &'static Lane, f: F) -> R
where
    F: FnOnce() -> R + Send,
    R: Send,
{
    lane.started_jobs.fetch_add(1, Ordering::Relaxed);
    let r = if core::ptr::eq(lane, &DEEP) { on_deep_stack(f) } else { f() };
    lane.finished_jobs.fetch_add(1, Ordering::Relaxed);
    r
}

/// Bytes of the deep stack.
pub const DEEP_STACK: usize = 256 * 1024;
const DEEP_LAYOUT: Layout = match Layout::from_size_align(DEEP_STACK, 128) {
    Ok(layout) => layout,
    Err(_) => unreachable!(),
};
/// The deep stack when nobody runs on it; null while in use, or before the
/// first use.
static SPARE_STACK: AtomicPtr<u8> = AtomicPtr::new(core::ptr::null_mut());

/// Run `f` on the deep stack (on another one if both cores need it at once,
/// or in place if there is no memory for that).
pub fn on_deep_stack<F: FnOnce() -> R, R>(f: F) -> R {
    let mut stack = SPARE_STACK.swap(core::ptr::null_mut(), Ordering::Acquire);
    if stack.is_null() {
        // SAFETY: the layout has a size.
        stack = unsafe { alloc::alloc::alloc(DEEP_LAYOUT) };
        if stack.is_null() {
            return f();
        }
    }
    let mut job = (Some(f), None);
    // SAFETY: the stack is ours alone and aligned, and `job` outlives the
    // call. A panic halts the core, so nothing unwinds through this.
    unsafe {
        core::arch::asm!(
            "mv t0, sp",
            "mv sp, s2",
            "mv s2, t0",
            "jalr {run}",
            "mv sp, s2",
            run = in(reg) run_job::<F, R> as extern "C" fn(*mut (Option<F>, Option<R>)),
            inout("s2") stack.add(DEEP_STACK) => _,
            inout("a0") &raw mut job => _,
            out("t0") _,
            clobber_abi("C"),
        );
    }
    let other = SPARE_STACK.swap(stack, Ordering::Release);
    if !other.is_null() {
        // SAFETY: allocated above with this layout, and nobody runs on it.
        unsafe { alloc::alloc::dealloc(other, DEEP_LAYOUT) };
    }
    match job.1 {
        Some(result) => result,
        None => unreachable!("the job ran"),
    }
}

extern "C" fn run_job<F: FnOnce() -> R, R>(job: *mut (Option<F>, Option<R>)) {
    // SAFETY: `on_deep_stack` passes its own live job.
    let job = unsafe { &mut *job };
    if let Some(f) = job.0.take() {
        job.1 = Some(f());
    }
}
