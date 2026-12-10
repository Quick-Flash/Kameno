/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Run blocking ESP-IDF calls (SD transfers, JPEG decode, PPA scaling) off
//! the executor workers, on dedicated FreeRTOS threads ("lanes").
//!
//! A blocking call on a worker stalls every task queued on that core for
//! its whole duration (a photo load is ~300 ms), which is what made swipes
//! stutter. [`run`] hands the call to a dedicated FreeRTOS task ("I/O
//! thread", created over FFI, no C) and suspends the calling Embassy task
//! until it finishes, so the workers keep polling.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::mutex::Mutex;
use embassy_sync::signal::Signal;

type TaskHandle = *mut core::ffi::c_void;

unsafe extern "C" {
    fn xTaskCreatePinnedToCore(
        code: extern "C" fn(*mut core::ffi::c_void),
        name: *const u8,
        stack_depth: u32,
        param: *mut core::ffi::c_void,
        priority: u32,
        handle: *mut TaskHandle,
        core: i32,
    ) -> i32;
    fn ulTaskGenericNotifyTake(index: u32, clear_on_exit: i32, ticks: u32) -> u32;
    fn xTaskGenericNotify(task: TaskHandle, index: u32, value: u32, action: u32, previous: *mut u32) -> i32;
    fn xTaskCreatePinnedToCoreWithCaps(
        code: extern "C" fn(*mut core::ffi::c_void),
        name: *const u8,
        stack_depth: u32,
        param: *mut core::ffi::c_void,
        priority: u32,
        handle: *mut TaskHandle,
        core: i32,
        caps: u32,
    ) -> i32;
}

/// `MALLOC_CAP_SPIRAM | MALLOC_CAP_8BIT`.
const CAPS_PSRAM: u32 = (1 << 10) | (1 << 2);

/// FreeRTOS `eIncrement`.
const NOTIFY_INCREMENT: u32 = 2;
/// `tskNO_AFFINITY`: either core.
const NO_AFFINITY: i32 = 0x7FFF_FFFF;
/// Same priority as the executor workers, so FreeRTOS time-slices fairly.
const PRIORITY: u32 = 5;
/// Stack for the blocking calls (FAT, JPEG and PPA drivers).
const STACK: u32 = 8 * 1024;

/// A job: a type-erased call and its context, valid until the lane's
/// `done` signal.
struct Job {
    call: unsafe fn(*mut ()),
    ctx: *mut (),
}

/// One I/O thread with its job slot. Separate lanes keep a slow device
/// (the Wi-Fi co-processor can take seconds, or never answer) from holding
/// up fast I/O (SD, JPEG, PPA).
pub struct Lane {
    name: &'static [u8],
    /// Stack bytes, and whether the stack is in PSRAM.
    stack: u32,
    psram_stack: bool,
    job: UnsafeCell<Option<Job>>,
    thread: AtomicPtr<core::ffi::c_void>,
    started: AtomicUsize,
    user: Mutex<CriticalSectionRawMutex, ()>,
    done: Signal<CriticalSectionRawMutex, ()>,
    /// Jobs handed to / finished by the thread (diagnostics).
    pub started_jobs: AtomicUsize,
    pub finished_jobs: AtomicUsize,
}

// SAFETY: the job slot is written by the one caller holding `user`, read by
// the lane's thread only between the notify and `done`.
unsafe impl Sync for Lane {}

impl Lane {
    const fn new(name: &'static [u8]) -> Self {
        Self::with_stack(name, STACK, false)
    }

    const fn with_stack(name: &'static [u8], stack: u32, psram_stack: bool) -> Self {
        Self {
            name,
            stack,
            psram_stack,
            job: UnsafeCell::new(None),
            thread: AtomicPtr::new(core::ptr::null_mut()),
            started: AtomicUsize::new(0),
            user: Mutex::new(()),
            done: Signal::new(),
            started_jobs: AtomicUsize::new(0),
            finished_jobs: AtomicUsize::new(0),
        }
    }
}

/// SD transfers, JPEG decode, PPA scaling.
pub static IO: Lane = Lane::new(b"supren_io\0");
/// Wi-Fi and Bluetooth calls through the co-processor link.
pub static NET: Lane = Lane::new(b"supren_net\0");
/// Interpreters that recurse deeply (the PICO-8 player): a large stack in
/// PSRAM, made the first time it is used.
pub static DEEP: Lane = Lane::with_stack(b"supren_deep\0", 256 * 1024, true);

extern "C" fn lane_thread(arg: *mut core::ffi::c_void) {
    // SAFETY: `arg` is one of the static lanes (see `ensure_thread`).
    let lane = unsafe { &*(arg as *const Lane) };
    loop {
        // SAFETY: waits on this task's own notification.
        unsafe { ulTaskGenericNotifyTake(0, 1, u32::MAX) };
        // SAFETY: the caller filled the slot before notifying and does not
        // touch it until `done`.
        if let Some(job) = unsafe { (*lane.job.get()).take() } {
            // SAFETY: `ctx` matches `call` (see `run_on`).
            unsafe { (job.call)(job.ctx) };
            lane.finished_jobs.fetch_add(1, Ordering::Relaxed);
        }
        lane.done.signal(());
    }
}

fn ensure_thread(lane: &'static Lane) {
    if lane.started.swap(1, Ordering::AcqRel) == 0 {
        let mut handle: TaskHandle = core::ptr::null_mut();
        let param = (lane as *const Lane).cast_mut().cast();
        // SAFETY: static entry point, name and lane.
        unsafe {
            if lane.psram_stack {
                xTaskCreatePinnedToCoreWithCaps(
                    lane_thread,
                    lane.name.as_ptr(),
                    lane.stack,
                    param,
                    PRIORITY,
                    &mut handle,
                    NO_AFFINITY,
                    CAPS_PSRAM,
                )
            } else {
                xTaskCreatePinnedToCore(lane_thread, lane.name.as_ptr(), lane.stack, param, PRIORITY, &mut handle, NO_AFFINITY)
            }
        };
        lane.thread.store(handle, Ordering::Release);
    }
}

/// Context of one call: the closure, then its result.
struct Call<F, R> {
    f: Option<F>,
    result: Option<R>,
}

unsafe fn trampoline<F: FnOnce() -> R, R>(ctx: *mut ()) {
    // SAFETY: `ctx` is the `Call<F, R>` that `run_on` keeps alive until done.
    let call = unsafe { &mut *ctx.cast::<Call<F, R>>() };
    if let Some(f) = call.f.take() {
        call.result = Some(f());
    }
}

/// Run `f` on the fast I/O lane (SD, JPEG, PPA) and await its result.
pub async fn run<F, R>(f: F) -> R
where
    F: FnOnce() -> R + Send,
    R: Send,
{
    run_on(&IO, f).await
}

/// Run `f` on `lane` and await its result. Calls on one lane are
/// serialized.
///
/// The future must be polled to completion: it holds `f` and the result
/// buffer the thread writes. (Dropping it early would leave the thread with
/// dangling pointers, so do not race it against timeouts or `select`.)
pub async fn run_on<F, R>(lane: &'static Lane, f: F) -> R
where
    F: FnOnce() -> R + Send,
    R: Send,
{
    ensure_thread(lane);
    let _user = lane.user.lock().await;
    let mut call = Call { f: Some(f), result: None };
    lane.done.reset();
    // SAFETY: only the `user` holder writes the slot; the thread is idle.
    unsafe {
        *lane.job.get() = Some(Job { call: trampoline::<F, R>, ctx: (&raw mut call).cast() });
        lane.started_jobs.fetch_add(1, Ordering::Relaxed);
        xTaskGenericNotify(lane.thread.load(Ordering::Acquire), 0, 0, NOTIFY_INCREMENT, core::ptr::null_mut());
    }
    lane.done.wait().await;
    match call.result.take() {
        Some(r) => r,
        // Unreachable: the thread always runs the job before signalling.
        None => loop {
            core::hint::spin_loop();
        },
    }
}
