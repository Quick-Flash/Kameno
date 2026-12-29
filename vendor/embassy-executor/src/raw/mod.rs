//! Raw executor.
//!
//! This module exposes "raw" Executor and Task structs for more low level control.
//!
//! ## WARNING: here be dragons!
//!
//! Using this module requires respecting subtle safety contracts. If you can, prefer using the safe
//! [executor wrappers](crate::Executor) and the [`embassy_executor::task`](embassy_executor_macros::task) macro, which are fully safe.

mod run_queue;
#[cfg(feature = "scheduler-static")]
mod static_scheduler;
#[cfg(feature = "scheduler-static-local-wake")]
pub use static_scheduler::static_notify_stats;
#[cfg(feature = "scheduler-static-compact")]
mod static_startup;
#[cfg(feature = "scheduler-static-compact")]
mod static_task;
#[cfg(feature = "scheduler-static-compact")]
pub use static_startup::{StaticStartupStorage, run_static_startup};
#[cfg(feature = "scheduler-static-compact")]
pub use static_task::{
    STATIC_TASK_ID_BASE, STATIC_TASK_TRACING, StaticTaskDescriptor, StaticTaskStorage,
    StaticTaskTable, spawn_static, spawn_static_send, static_slot_from_id, static_task_align,
    static_task_new, static_task_poll_fn, static_task_size,
};
#[cfg(all(
    feature = "scheduler-static-compact",
    any(
        feature = "nightly",
        feature = "rtos-trace",
        feature = "scheduler-priority",
        feature = "scheduler-deadline",
        feature = "turbowakers"
    )
))]
compile_error!("compact static workers require stable task storage and basic Embassy tracing");

#[cfg_attr(all(cortex_m, target_has_atomic = "32"), path = "state_atomics_arm.rs")]
#[cfg_attr(
    all(not(cortex_m), any(target_has_atomic = "8", target_has_atomic = "32")),
    path = "state_atomics.rs"
)]
#[cfg_attr(
    not(any(target_has_atomic = "8", target_has_atomic = "32")),
    path = "state_critical_section.rs"
)]
mod state;

#[cfg(feature = "_any_trace")]
pub mod trace;
pub(crate) mod util;
#[cfg_attr(feature = "turbowakers", path = "waker_turbo.rs")]
mod waker;

#[cfg(feature = "scheduler-deadline")]
mod deadline;

use core::future::Future;
use core::marker::PhantomData;
use core::mem;
use core::pin::Pin;
use core::ptr::NonNull;
#[cfg(not(feature = "platform-avr"))]
use core::sync::atomic::AtomicPtr;
use core::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use core::task::{Context, Poll, Waker};

#[cfg(feature = "scheduler-deadline")]
pub(crate) use deadline::Deadline;
use embassy_executor_timer_queue::TimerQueueItem;
#[cfg(feature = "platform-avr")]
use portable_atomic::AtomicPtr;

use self::run_queue::{RunQueue, RunQueueItem};
use self::state::State;
use self::util::{SyncUnsafeCell, UninitCell};
pub use self::waker::task_from_waker;
use self::waker::try_task_from_waker;
use super::SpawnToken;
use crate::{Metadata, SpawnError};

#[unsafe(no_mangle)]
extern "Rust" fn __embassy_time_queue_item_from_waker(
    waker: &Waker,
) -> &'static mut TimerQueueItem {
    unsafe { task_from_waker(waker).timer_queue_item() }
}

#[unsafe(no_mangle)]
extern "Rust" fn __try_embassy_time_queue_item_from_waker(
    waker: &Waker,
) -> Option<&'static mut TimerQueueItem> {
    unsafe { try_task_from_waker(waker).map(|task| task.timer_queue_item()) }
}

/// Raw task header for use in task pointers.
///
/// A task can be in one of the following states:
///
/// - Not spawned: the task is ready to spawn.
/// - `SPAWNED`: the task is currently spawned and may be running.
/// - `RUN_ENQUEUED`: the task is enqueued to be polled. Note that the task may be `!SPAWNED`.
///    In this case, the `RUN_ENQUEUED` state will be cleared when the task is next polled, without
///    polling the task's future.
///
/// A task's complete life cycle is as follows:
///
/// ```text
/// ┌────────────┐   ┌────────────────────────┐
/// │Not spawned │◄─5┤Not spawned|Run enqueued│
/// │            ├6─►│                        │
/// └─────┬──────┘   └──────▲─────────────────┘
///       1                 │
///       │    ┌────────────┘
///       │    4
/// ┌─────▼────┴─────────┐
/// │Spawned|Run enqueued│
/// │                    │
/// └─────┬▲─────────────┘
///       2│
///       │3
/// ┌─────▼┴─────┐
/// │  Spawned   │
/// │            │
/// └────────────┘
/// ```
///
/// Transitions:
/// - 1: Task is spawned - `AvailableTask::claim -> Executor::spawn`
/// - 2: During poll - `RunQueue::dequeue_all -> State::run_dequeue`
/// - 3: Task wakes itself, waker wakes task, or task exits - `Waker::wake -> wake_task -> State::run_enqueue`
/// - 4: A run-queued task exits - `TaskStorage::poll -> Poll::Ready`
/// - 5: Task is dequeued. The task's future is not polled, because exiting the task replaces its `poll_fn`.
/// - 6: A task is waken when it is not spawned - `wake_task -> State::run_enqueue`
pub(crate) struct TaskHeader {
    pub(crate) state: State,
    pub(crate) run_queue_item: RunQueueItem,

    /// SUPREN PATCH: starts `true` for every task and is checked at every
    /// enqueue (spawn AND wake) to decide which stack a task lands in — see
    /// `SyncExecutor::enqueue`. A task calls `release_boot_pin()` once it's past
    /// whatever sensitive, order/timing-dependent hardware setup its first
    /// poll(s) need to do, to become eligible for real cross-core dispatch.
    ///
    /// This exists because "same code, moved outside the task" isn't what
    /// actually matters for safety here — it's "same *core*, for the
    /// duration of the sensitive window". Two tasks doing PIO/DMA setup on
    /// physically different cores at the literal same instant can corrupt
    /// shared hardware state in a way cooperative single-core interleaving
    /// never could (a single core executes one instruction at a time, so
    /// two "concurrent" tasks on it can only ever take turns, never
    /// literally write a register simultaneously) — confirmed on real
    /// hardware: DISPLAY's PIO0/SM1 init corrupted against AUDIO's PIO0/SM2
    /// SD-card init only once both could genuinely run in parallel on two
    /// cores, despite the exact same code having run safely on a single
    /// core (via the old AMP-style static dispatch) for the entire rest of
    /// this project's history.
    ///
    /// Defaults `true` (not opt-in) because the race is *at the first poll
    /// itself* — by the time a task's own code runs at all, the scheduler
    /// has already committed to some core for that first poll, so a task
    /// can't retroactively ask to be pinned. Tasks with nothing sensitive
    /// to protect just call `release_boot_pin()` as their first statement,
    /// restoring today's free-migration behavior for them immediately.
    pub(crate) pinned: AtomicBool,

    /// KAMENO: goes to the queue both workers look at first (see `URGENT`).
    #[cfg(not(feature = "scheduler-static-compact"))]
    urgent: AtomicBool,

    /// SMP poll ownership. `NOTIFIED` coalesces wakes; `RUNNING` prevents
    /// another executor from polling this future before current poll ends.
    poll_state: AtomicU8,

    #[cfg(feature = "scheduler-static")]
    pub(crate) static_slot: AtomicU8,
    #[cfg(feature = "scheduler-static")]
    pub(crate) static_migratable: AtomicBool,

    pub(crate) executor: AtomicPtr<SyncExecutor>,
    poll_fn: SyncUnsafeCell<Option<unsafe fn(TaskRef)>>,

    /// Integrated timer queue storage. This field should not be accessed outside of the timer queue.
    pub(crate) timer_queue_item: TimerQueueItem,

    pub(crate) metadata: Metadata,

    #[cfg(feature = "rtos-trace")]
    all_tasks_next: AtomicPtr<TaskHeader>,
}

const POLL_STATE_RUNNING: u8 = 1 << 0;
const POLL_STATE_NOTIFIED: u8 = 1 << 1;

/// Claims exclusive poll ownership while consuming notification which caused
/// this queue entry. `false` means another worker already owns current poll;
/// notification remains recorded for that worker to enqueue after it yields.
#[inline(always)]
fn try_begin_poll(state: &AtomicU8) -> bool {
    let previous = state.swap(POLL_STATE_RUNNING, Ordering::AcqRel);
    if previous & POLL_STATE_RUNNING == 0 {
        true
    } else {
        state.fetch_or(POLL_STATE_NOTIFIED, Ordering::Release);
        false
    }
}

/// Releases poll ownership. Returns whether wake arrived during poll and task
/// therefore needs another queue entry.
#[inline(always)]
fn finish_poll(state: &AtomicU8) -> bool {
    state.fetch_and(!POLL_STATE_RUNNING, Ordering::AcqRel) & POLL_STATE_NOTIFIED != 0
}

/// Records wake. Returns whether caller owns idle-to-notified transition and
/// therefore must create queue entry.
#[inline(always)]
fn notify_task(state: &AtomicU8) -> bool {
    state.fetch_or(POLL_STATE_NOTIFIED, Ordering::AcqRel)
        & (POLL_STATE_RUNNING | POLL_STATE_NOTIFIED)
        == 0
}

/// KAMENO: undo [`release_boot_pin`]: the calling task goes to core 0, where
/// every task is spawned, and is polled there from now on. Returns once it is
/// there.
pub fn restore_boot_pin() -> impl Future<Output = ()> {
    let mut moved = false;
    core::future::poll_fn(move |cx| {
        if moved {
            return core::task::Poll::Ready(());
        }
        moved = true;
        let task = task_from_waker(cx.waker());
        let header = task.header();
        header.pinned.store(true, Ordering::Release);
        // Every poll records the executor that runs it: put core 0's back.
        let first = IDLE_TABLE[0].executor.load(Ordering::Acquire);
        if !first.is_null() {
            header.executor.store(first, Ordering::Release);
        }
        cx.waker().wake_by_ref();
        core::task::Poll::Pending
    })
}

/// SUPREN PATCH: marks the currently-polling task as free to migrate
/// between cores from now on — see `TaskHeader::pinned`'s doc comment for
/// why every task starts pinned and must explicitly release itself rather
/// than the reverse. A task with nothing sensitive to protect should call
/// this as its very first statement, before doing anything else, to
/// restore fully dynamic dispatch for itself immediately.
///
/// This only ever affects the calling task's own pin state — there is no
/// way (nor a safety justification) to release a *different* task's pin
/// from outside it.
/// # Safety
///
/// The calling task's complete future must implement [`Send`]. Releasing
/// the pin allows later polls to execute on another core.
pub unsafe fn release_boot_pin() -> impl Future<Output = ()> {
    core::future::poll_fn(|cx| {
        let task = task_from_waker(cx.waker());
        #[cfg(feature = "scheduler-static")]
        if !static_scheduler::release(task) {
            return core::task::Poll::Ready(());
        }
        #[cfg(feature = "scheduler-static-compact")]
        if task.compact().is_some() {
            return core::task::Poll::Ready(());
        }
        task.header().pinned.store(false, Ordering::Release);
        core::task::Poll::Ready(())
    })
}

/// KAMENO: from now on, whichever worker first ends a task's poll runs the
/// calling task next once woken, before the tasks that wait in either queue.
/// Only once it may migrate ([`release_boot_pin`]). For tasks that do little
/// at a time but hold up hardware, such as the display.
#[cfg(not(feature = "scheduler-static-compact"))]
pub fn make_urgent() -> impl Future<Output = ()> {
    core::future::poll_fn(|cx| {
        task_from_waker(cx.waker()).header().urgent.store(true, Ordering::Release);
        core::task::Poll::Ready(())
    })
}

/// This is essentially a `&'static TaskStorage<F>` where the type of the future has been erased.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TaskRef {
    ptr: NonNull<TaskHeader>,
}

unsafe impl Send for TaskRef where &'static TaskHeader: Send {}
unsafe impl Sync for TaskRef where &'static TaskHeader: Sync {}

impl TaskRef {
    #[cfg(feature = "scheduler-static-compact")]
    pub(crate) fn from_static(descriptor: &'static StaticTaskDescriptor) -> Self {
        let pointer = (descriptor as *const StaticTaskDescriptor)
            .map_addr(|address| address | 1)
            .cast_mut()
            .cast::<TaskHeader>();
        // SAFETY: descriptor alignment leaves the low bit available. This tagged
        // pointer is decoded before any access and is never used as TaskHeader.
        Self {
            ptr: unsafe { NonNull::new_unchecked(pointer) },
        }
    }

    #[cfg(feature = "scheduler-static-compact")]
    pub(crate) fn compact(self) -> Option<&'static StaticTaskDescriptor> {
        let pointer = self.ptr.as_ptr();
        if pointer.addr() & 1 == 0 {
            return None;
        }
        // SAFETY: only from_static creates this tag, retaining its provenance.
        Some(unsafe {
            &*pointer
                .map_addr(|address| address & !1)
                .cast::<StaticTaskDescriptor>()
        })
    }
    fn new<F: Future + 'static>(task: &'static TaskStorage<F>) -> Self {
        Self {
            ptr: NonNull::from(task).cast(),
        }
    }

    /// Safety: The pointer must have been obtained with `Task::as_ptr`
    pub(crate) unsafe fn from_ptr(ptr: *const TaskHeader) -> Self {
        Self {
            ptr: NonNull::new_unchecked(ptr as *mut TaskHeader),
        }
    }

    pub(crate) fn header(self) -> &'static TaskHeader {
        #[cfg(feature = "scheduler-static-compact")]
        debug_assert!(
            self.compact().is_none(),
            "compact task used as legacy header"
        );
        unsafe { self.ptr.as_ref() }
    }

    pub(crate) fn metadata(self) -> &'static Metadata {
        #[cfg(feature = "scheduler-static-compact")]
        if let Some(descriptor) = self.compact() {
            return &descriptor.control().metadata;
        }
        unsafe { &self.ptr.as_ref().metadata }
    }

    /// Returns a reference to the executor that the task is currently running on.
    // SUPREN PATCH: strengthened from `Ordering::Relaxed` to `Acquire` (same
    // change in spawner.rs's two `executor.load(...)` call sites) — under
    // SMP, `executor` is written with `Release` by whichever core migrates
    // this task into `run_one` (see that store in this file), from a
    // *different* core than may later read it here. A `Relaxed` load has no
    // pairing guarantee with that `Release` store, so a reader could
    // observe the new executor pointer without also observing everything
    // the writer published before it — `Acquire` closes that gap.
    pub unsafe fn executor(self) -> Option<&'static Executor> {
        #[cfg(feature = "scheduler-static-compact")]
        if let Some(descriptor) = self.compact() {
            return descriptor
                .executor()
                .map(|executor| unsafe { Executor::wrap(executor) });
        }
        let executor = self.header().executor.load(Ordering::Acquire);
        executor.as_ref().map(|e| Executor::wrap(e))
    }

    /// Returns a mutable reference to the timer queue item.
    ///
    /// Safety
    ///
    /// This function must only be called in the context of the integrated timer queue.
    pub unsafe fn timer_queue_item(mut self) -> &'static mut TimerQueueItem {
        #[cfg(feature = "scheduler-static-compact")]
        if let Some(descriptor) = self.compact() {
            return unsafe { &mut *descriptor.control().timer.get() };
        }
        unsafe { &mut self.ptr.as_mut().timer_queue_item }
    }

    /// Legacy storage address or tagged static descriptor identity. Internal
    /// users must decode the compact tag before accessing storage fields.
    pub(crate) fn as_ptr(self) -> *const TaskHeader {
        self.ptr.as_ptr()
    }

    /// Returns the task ID.
    /// This can be used in combination with rtos-trace to match task names with IDs
    pub fn id(&self) -> u32 {
        #[cfg(feature = "scheduler-static-compact")]
        {
            if let Some(descriptor) = self.compact() {
                return STATIC_TASK_ID_BASE | u32::from(descriptor.slot);
            }
            let slot = self.header().static_slot.load(Ordering::Relaxed);
            if slot < 16 {
                return STATIC_TASK_ID_BASE | u32::from(slot);
            }
        }
        self.as_ptr() as u32
    }
}

/// Raw storage in which a task can be spawned.
///
/// This struct holds the necessary memory to spawn one task whose future is `F`.
/// At a given time, the `TaskStorage` may be in spawned or not-spawned state. You
/// may spawn it with [`TaskStorage::spawn()`], which will fail if it is already spawned.
///
/// A `TaskStorage` must live forever, it may not be deallocated even after the task has finished
/// running. Hence the relevant methods require `&'static self`. It may be reused, however.
///
/// Internally, the [embassy_executor::task](embassy_executor_macros::task) macro allocates an array of `TaskStorage`s
/// in a `static`. The most common reason to use the raw `Task` is to have control of where
/// the memory for the task is allocated: on the stack, or on the heap with e.g. `Box::leak`, etc.

// repr(C) is needed to guarantee that the Task is located at offset 0
// This makes it safe to cast between TaskHeader and TaskStorage pointers.
#[repr(C)]
pub struct TaskStorage<F: Future + 'static> {
    raw: TaskHeader,
    future: UninitCell<F>, // Valid if STATE_SPAWNED
}

unsafe fn poll_exited(_p: TaskRef) {
    // Nothing to do, the task is already !SPAWNED and dequeued.
}

impl<F: Future + 'static> TaskStorage<F> {
    const NEW: Self = Self::new();

    /// Create a new TaskStorage, in not-spawned state.
    pub const fn new() -> Self {
        Self {
            raw: TaskHeader {
                state: State::new(),
                run_queue_item: RunQueueItem::new(),
                pinned: AtomicBool::new(true),
                #[cfg(not(feature = "scheduler-static-compact"))]
                urgent: AtomicBool::new(false),
                poll_state: AtomicU8::new(0),
                #[cfg(feature = "scheduler-static")]
                static_slot: AtomicU8::new(u8::MAX),
                #[cfg(feature = "scheduler-static")]
                static_migratable: AtomicBool::new(false),
                executor: AtomicPtr::new(core::ptr::null_mut()),
                // Note: this is lazily initialized so that a static `TaskStorage` will go in `.bss`
                poll_fn: SyncUnsafeCell::new(None),

                timer_queue_item: TimerQueueItem::new(),
                metadata: Metadata::new(),
                #[cfg(feature = "rtos-trace")]
                all_tasks_next: AtomicPtr::new(core::ptr::null_mut()),
            },
            future: UninitCell::uninit(),
        }
    }

    /// Try to spawn the task.
    ///
    /// The `future` closure constructs the future. It's only called if spawning is
    /// actually possible. It is a closure instead of a simple `future: F` param to ensure
    /// the future is constructed in-place, avoiding a temporary copy in the stack thanks to
    /// NRVO optimizations.
    ///
    /// This function will fail if the task is already spawned and has not finished running.
    /// In this case, the error is delayed: a "poisoned" SpawnToken is returned, which will
    /// cause [`Spawner::spawn()`](super::Spawner::spawn) to return the error.
    ///
    /// Once the task has finished running, you may spawn it again. It is allowed to spawn it
    /// on a different executor.
    pub fn spawn(
        &'static self,
        future: impl FnOnce() -> F,
    ) -> Result<SpawnToken<impl Sized>, SpawnError> {
        let task = AvailableTask::claim(self);
        match task {
            Some(task) => Ok(task.initialize(future)),
            None => Err(SpawnError::Busy),
        }
    }

    unsafe fn poll(p: TaskRef) {
        let this = &*p.as_ptr().cast::<TaskStorage<F>>();

        let future = Pin::new_unchecked(this.future.as_mut());
        let waker = waker::from_task(p);
        let mut cx = Context::from_waker(&waker);
        match future.poll(&mut cx) {
            Poll::Ready(_) => {
                #[cfg(feature = "scheduler-static")]
                static_scheduler::retire(p);
                #[cfg(feature = "_any_trace")]
                let exec_ptr: *const SyncExecutor = this.raw.executor.load(Ordering::Relaxed);

                // As the future has finished and this function will not be called
                // again, we can safely drop the future here.
                this.future.drop_in_place();

                // We replace the poll_fn with a despawn function, so that the task is cleaned up
                // when the executor polls it next.
                this.raw.poll_fn.set(Some(poll_exited));

                // Make sure we despawn last, so that other threads can only spawn the task
                // after we're done with it.
                this.raw.state.despawn();

                #[cfg(feature = "_any_trace")]
                trace::task_end(exec_ptr, &p);
            }
            Poll::Pending => {}
        }

        // the compiler is emitting a virtual call for waker drop, but we know
        // it's a noop for our waker.
        mem::forget(waker);
    }

    #[doc(hidden)]
    #[allow(dead_code)]
    fn _assert_sync(self) {
        fn assert_sync<T: Sync>(_: T) {}

        assert_sync(self)
    }
}

/// An uninitialized [`TaskStorage`].
pub struct AvailableTask<F: Future + 'static> {
    task: &'static TaskStorage<F>,
}

impl<F: Future + 'static> AvailableTask<F> {
    /// Try to claim a [`TaskStorage`].
    ///
    /// This function returns `None` if a task has already been spawned and has not finished running.
    pub fn claim(task: &'static TaskStorage<F>) -> Option<Self> {
        task.raw.state.spawn().then(|| Self { task })
    }

    fn initialize_impl<S>(self, future: impl FnOnce() -> F) -> SpawnToken<S> {
        unsafe {
            self.task.raw.metadata.reset();
            self.task
                .raw
                .poll_state
                .store(POLL_STATE_NOTIFIED, Ordering::Relaxed);
            self.task.raw.poll_fn.set(Some(TaskStorage::<F>::poll));
            self.task.future.write_in_place(future);

            let task = TaskRef::new(self.task);

            SpawnToken::new(task)
        }
    }

    /// Initialize the [`TaskStorage`] to run the given future.
    pub fn initialize(self, future: impl FnOnce() -> F) -> SpawnToken<F> {
        self.initialize_impl::<F>(future)
    }

    /// Initialize the [`TaskStorage`] to run the given future.
    ///
    /// # Safety
    ///
    /// `future` must be a closure of the form `move || my_async_fn(args)`, where `my_async_fn`
    /// is an `async fn`, NOT a hand-written `Future`.
    #[doc(hidden)]
    pub unsafe fn __initialize_async_fn<FutFn>(
        self,
        future: impl FnOnce() -> F,
    ) -> SpawnToken<FutFn> {
        // When send-spawning a task, we construct the future in this thread, and effectively
        // "send" it to the executor thread by enqueuing it in its queue. Therefore, in theory,
        // send-spawning should require the future `F` to be `Send`.
        //
        // The problem is this is more restrictive than needed. Once the future is executing,
        // it is never sent to another thread. It is only sent when spawning. It should be
        // enough for the task's arguments to be Send. (and in practice it's super easy to
        // accidentally make your futures !Send, for example by holding an `Rc` or a `&RefCell` across an `.await`.)
        //
        // We can do it by sending the task args and constructing the future in the executor thread
        // on first poll. However, this cannot be done in-place, so it'll waste stack space for a copy
        // of the args.
        //
        // Luckily, an `async fn` future contains just the args when freshly constructed. So, if the
        // args are Send, it's OK to send a !Send future, as long as we do it before first polling it.
        //
        // (Note: this is how the generators are implemented today, it's not officially guaranteed yet,
        // but it's possible it'll be guaranteed in the future. See zulip thread:
        // https://rust-lang.zulipchat.com/#narrow/stream/187312-wg-async/topic/.22only.20before.20poll.22.20Send.20futures )
        //
        // The `FutFn` captures all the args, so if it's Send, the task can be send-spawned.
        // This is why we return `SpawnToken<FutFn>` below.
        //
        // This ONLY holds for `async fn` futures. The other `spawn` methods can be called directly
        // by the user, with arbitrary hand-implemented futures. This is why these return `SpawnToken<F>`.
        self.initialize_impl::<FutFn>(future)
    }
}

/// Raw storage that can hold up to N tasks of the same type.
///
/// This is essentially a `[TaskStorage<F>; N]`.
pub struct TaskPool<F: Future + 'static, const N: usize> {
    pool: [TaskStorage<F>; N],
}

impl<F: Future + 'static, const N: usize> TaskPool<F, N> {
    /// Create a new TaskPool, with all tasks in non-spawned state.
    pub const fn new() -> Self {
        Self {
            pool: [TaskStorage::NEW; N],
        }
    }

    fn spawn_impl<T>(
        &'static self,
        future: impl FnOnce() -> F,
    ) -> Result<SpawnToken<T>, SpawnError> {
        match self.pool.iter().find_map(AvailableTask::claim) {
            Some(task) => Ok(task.initialize_impl::<T>(future)),
            None => Err(SpawnError::Busy),
        }
    }

    /// Try to spawn a task in the pool.
    ///
    /// See [`TaskStorage::spawn()`] for details.
    ///
    /// This will loop over the pool and spawn the task in the first storage that
    /// is currently free. If none is free, a "poisoned" SpawnToken is returned,
    /// which will cause [`Spawner::spawn()`](super::Spawner::spawn) to return the error.
    pub fn spawn(
        &'static self,
        future: impl FnOnce() -> F,
    ) -> Result<SpawnToken<impl Sized>, SpawnError> {
        self.spawn_impl::<F>(future)
    }

    /// Like spawn(), but allows the task to be send-spawned if the args are Send even if
    /// the future is !Send.
    ///
    /// Not covered by semver guarantees. DO NOT call this directly. Intended to be used
    /// by the Embassy macros ONLY.
    ///
    /// SAFETY: `future` must be a closure of the form `move || my_async_fn(args)`, where `my_async_fn`
    /// is an `async fn`, NOT a hand-written `Future`.
    #[doc(hidden)]
    pub unsafe fn _spawn_async_fn<FutFn>(
        &'static self,
        future: FutFn,
    ) -> Result<SpawnToken<impl Sized>, SpawnError>
    where
        FutFn: FnOnce() -> F,
    {
        // See the comment in AvailableTask::__initialize_async_fn for explanation.
        self.spawn_impl::<FutFn>(future)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Pender(*mut ());

unsafe impl Send for Pender {}
unsafe impl Sync for Pender {}

impl Pender {
    pub(crate) fn pend(self) {
        unsafe extern "Rust" {
            fn __pender(context: *mut ());
        }
        unsafe { __pender(self.0) };
    }
}

/// SUPREN PATCH: cross-executor idle-wake coordination plus explicit worker
/// identity. Each physical core owns one fixed slot. Every enqueue targets
/// one registered worker; table tracks target idle state.
#[cfg(not(feature = "scheduler-static-compact"))]
const MAX_EXECUTORS: usize = 4;
#[cfg(feature = "scheduler-static-compact")]
const MAX_EXECUTORS: usize = 2;

struct IdleSlot {
    executor: AtomicPtr<SyncExecutor>,
    #[cfg(not(feature = "scheduler-static-compact"))]
    idle: AtomicBool,
    /// True only while this executor is inside one task's poll. Peer may
    /// steal queued migratable work only during this explicit busy window.
    #[cfg(not(feature = "scheduler-static-compact"))]
    polling_task: AtomicBool,
    /// Tasks whose polling executor changed to this executor. This executor
    /// is sole writer; telemetry may read concurrently.
    migrations_in: AtomicU32,
    /// Tasks removed from a busy peer's migratable queue by this executor.
    /// This executor is sole writer; telemetry may read concurrently.
    #[cfg(not(feature = "scheduler-static-compact"))]
    tasks_stolen: AtomicU32,
}

impl IdleSlot {
    const fn new() -> Self {
        Self {
            executor: AtomicPtr::new(core::ptr::null_mut()),
            #[cfg(not(feature = "scheduler-static-compact"))]
            idle: AtomicBool::new(false),
            #[cfg(not(feature = "scheduler-static-compact"))]
            polling_task: AtomicBool::new(false),
            migrations_in: AtomicU32::new(0),
            #[cfg(not(feature = "scheduler-static-compact"))]
            tasks_stolen: AtomicU32::new(0),
        }
    }
}

static IDLE_TABLE: [IdleSlot; MAX_EXECUTORS] = [const { IdleSlot::new() }; MAX_EXECUTORS];

/// Monotonic SMP scheduler counters for one explicitly assigned worker.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SmpExecutorStats {
    /// Tasks whose polling executor changed to this worker.
    pub migrations_in: u32,
    /// Tasks this worker stole from a busy peer's migratable queue.
    pub tasks_stolen: u32,
}

/// Read monotonic SMP scheduler counters for one physical core.
pub fn smp_executor_stats(executor_index: usize) -> SmpExecutorStats {
    let Some(slot) = IDLE_TABLE.get(executor_index) else {
        return SmpExecutorStats::default();
    };

    SmpExecutorStats {
        migrations_in: slot.migrations_in.load(Ordering::Relaxed),
        #[cfg(not(feature = "scheduler-static-compact"))]
        tasks_stolen: slot.tasks_stolen.load(Ordering::Relaxed),
        #[cfg(feature = "scheduler-static-compact")]
        tasks_stolen: 0,
    }
}

// SUPREN PATCH: this whole cluster of small scheduler helpers is forced
// into RAM (`.data.ramfunc`, same technique as `TaskHandle::update_stats`/
// `task_id` and `supren::tasks::adc::adc_poll_once`) rather than left to
// execute from flash via the shared XIP cache. Every one of these runs on
// every task poll/wake/migration on both cores — by far the hottest code
// in the firmware in aggregate call count — and this project already
// measured real XIP-cache cross-core contention costing a comparably hot
// (1kHz) function real average-case CPU (see docs/smp-adc-validation.md).
// `#[inline(never)]` makes each one a real, separately-placed function
// instead of relying on current inlining decisions to sweep it into some
// other RAM-resident caller, which would silently stop working the next
// time an unrelated code change shifts the inliner's heuristics.
#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
fn record_migration(executor: &'static SyncExecutor) {
    let counter = &idle_slot_for(executor as *const SyncExecutor).migrations_in;
    let current = counter.load(Ordering::Relaxed);
    counter.store(current.wrapping_add(1), Ordering::Relaxed);
}

#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
#[cfg(not(feature = "scheduler-static"))]
fn record_steal(executor: &'static SyncExecutor) {
    let counter = &idle_slot_for(executor as *const SyncExecutor).tasks_stolen;
    let current = counter.load(Ordering::Relaxed);
    counter.store(current.wrapping_add(1), Ordering::Relaxed);
}

#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
fn idle_slot_for(executor: *const SyncExecutor) -> &'static IdleSlot {
    let executor_ref = unsafe { &*executor };
    let core = executor_ref
        .worker_core
        .expect("affine executor has no worker slot") as usize;
    let slot = IDLE_TABLE
        .get(core)
        .unwrap_or_else(|| panic!("executor core {} exceeds MAX_EXECUTORS", core));
    let ptr = executor.cast_mut();
    let current = slot.executor.load(Ordering::Acquire);
    if current == ptr {
        return slot;
    }
    if current.is_null()
        && slot
            .executor
            .compare_exchange(
                core::ptr::null_mut(),
                ptr,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
    {
        return slot;
    }
    panic!("multiple worker executors declared for core {}", core);
}

/// Return declared physical core for registered worker executor address.
pub fn worker_core_for_executor(executor_id: u32) -> Option<u8> {
    IDLE_TABLE.iter().enumerate().find_map(|(core, slot)| {
        (slot.executor.load(Ordering::Acquire) as u32 == executor_id).then_some(core as u8)
    })
}

/// Marks `executor` idle. Must be called, in order, before the final
/// race-safe recheck in `SyncExecutor::poll` — see that function's doc
/// comment for why the ordering matters.
// See `record_migration`'s doc comment above.
#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
#[cfg(not(feature = "scheduler-static-compact"))]
fn mark_idle(executor: &'static SyncExecutor) {
    idle_slot_for(executor as *const SyncExecutor)
        .idle
        .store(true, Ordering::Release);
}

/// Clears `executor`'s idle flag. Must be called immediately after waking
/// from `wfe` (by the arch layer, e.g. `platform/cortex_m.rs`) — a woken
/// executor is by definition no longer idle, regardless of *why* it woke
/// (a real pend, or any other event/interrupt).
// See `record_migration`'s doc comment above.
#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
#[cfg(not(feature = "scheduler-static-compact"))]
pub(crate) fn clear_idle(executor: &'static SyncExecutor) {
    if executor.worker_core.is_none() {
        return;
    }
    idle_slot_for(executor as *const SyncExecutor)
        .idle
        .store(false, Ordering::Release);
}

/// Wakes exactly one executor if it's idle — every enqueue now targets a
/// specific executor (its own pinned stack, or whichever executor
/// placement picked for a local-stack push — see `placement_target`
/// and `SyncExecutor::enqueue`), so there's no need to broadcast to every
/// idle peer the way an earlier, single-shared-queue iteration of this
/// design did.
// See `record_migration`'s doc comment above.
#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
#[cfg(not(feature = "scheduler-static-compact"))]
fn wake_idle(executor: &'static SyncExecutor) {
    let slot = idle_slot_for(executor as *const SyncExecutor);
    if slot.idle.swap(false, Ordering::AcqRel) {
        executor.pender.pend();
    }
}

// See `record_migration`'s doc comment above.
#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
#[cfg(not(feature = "scheduler-static-compact"))]
fn set_polling_task(executor: &'static SyncExecutor, polling: bool) {
    idle_slot_for(executor as *const SyncExecutor)
        .polling_task
        .store(polling, Ordering::Release);
}

/// Picks executor for newly-woken migratable task. Keep last executor unless
/// it is currently inside another task poll and peer is idle. An executor
/// between polls can service its own wake promptly; moving work during that
/// short scheduler window causes cache churn without useful parallelism.
///
/// Idle state is only hint and may change after load. Queue ownership plus
/// wake protocol keeps stale choices safe.
///
/// Only first two slots matter because RP2350 has two cores. Before core1
/// registers, use available executor or fallback.
// See `record_migration`'s doc comment above.
#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
#[cfg(not(feature = "scheduler-static-compact"))]
fn placement_target(fallback: &'static SyncExecutor) -> &'static SyncExecutor {
    let ptr0 = IDLE_TABLE[0].executor.load(Ordering::Acquire);
    let ptr1 = IDLE_TABLE[1].executor.load(Ordering::Acquire);
    let fallback_ptr = (fallback as *const SyncExecutor).cast_mut();
    let idle0 = !ptr0.is_null() && IDLE_TABLE[0].idle.load(Ordering::Acquire);
    let idle1 = !ptr1.is_null() && IDLE_TABLE[1].idle.load(Ordering::Acquire);
    // A sleeping peer should receive migratable work immediately. Waiting
    // for fallback to be inside another poll leaves core 1 idle whenever
    // core 0's workload consists mostly of timer-driven tasks.
    let peer = if idle0 && ptr0 != fallback_ptr {
        ptr0
    } else if idle1 && ptr1 != fallback_ptr {
        ptr1
    } else {
        return fallback;
    };

    // SAFETY: pointer came from registered live static executor.
    unsafe { &*peer }
}

/// KAMENO: ready urgent tasks, for either worker. Without it, one woken waits
/// for a long poll on the core it last ran on, or behind the other's queue.
#[cfg(not(feature = "scheduler-static-compact"))]
static URGENT: RunQueue = RunQueue::new();

pub(crate) struct SyncExecutor {
    run_queue: RunQueue,
    pender: Pender,
    // None: private affine executor, excluded from SMP placement/stealing.
    worker_core: Option<u8>,
    #[cfg(feature = "scheduler-static")]
    static_cursor: AtomicU8,
}

impl SyncExecutor {
    pub(crate) fn new(pender: Pender, worker_core: Option<u8>) -> Self {
        if let Some(core) = worker_core {
            assert!((core as usize) < MAX_EXECUTORS);
            #[cfg(feature = "scheduler-static")]
            assert!(core < 2, "static worker backend requires exactly two cores");
        }
        Self {
            run_queue: RunQueue::new(),
            pender,
            worker_core,
            #[cfg(feature = "scheduler-static")]
            static_cursor: AtomicU8::new(0),
        }
    }

    /// Enqueue a task in the task queue
    ///
    /// # Safety
    /// - `task` must be a valid pointer to a spawned task.
    /// - `task` must be set up to run in this executor.
    /// - `task` must NOT be already enqueued (in this executor or another one).
    #[inline(always)]
    unsafe fn enqueue(&'static self, task: TaskRef, l: state::Token) {
        #[cfg(feature = "_any_trace")]
        trace::task_ready_begin(self, &task);

        #[cfg(feature = "scheduler-static-compact")]
        {
            assert!(
                self.worker_core.is_none(),
                "legacy task on a compact worker"
            );
            unsafe { self.run_queue.enqueue_pinned(task, l) };
            self.pender.pend();
        }
        #[cfg(not(feature = "scheduler-static-compact"))]
        {
            // Affine executors always retain their own tasks, even if a shared
            // task implementation releases its boot pin. Pend every enqueue:
            // interrupt executors have no worker idle/sleep handshake.
            if self.worker_core.is_none() {
                unsafe { self.run_queue.enqueue_pinned(task, l) };
                self.pender.pend();
                return;
            }

            // SUPREN PATCH: still-pinned tasks (see `TaskHeader::pinned`) go
            // into `self`'s own pinned stack — `self` here is always the
            // task's home executor (set once at spawn, never changed by a
            // later wake), which is always core0 since every task spawns via
            // core0's `Spawner`, so this is exactly the one stack core0's own
            // `poll()` drains and nothing else ever looks at. Wake exactly
            // `self`, since only `self` could possibly service it.
            if task.header().pinned.load(Ordering::Acquire) {
                unsafe { self.run_queue.enqueue_pinned(task, l) };
                wake_idle(self);
                return;
            }

            // Either worker takes it: wake one that sleeps, if any.
            if task.header().urgent.load(Ordering::Acquire) {
                unsafe { URGENT.enqueue_local(task, l) };
                wake_idle(placement_target(self));
                return;
            }

            // Unpinned: idle-aware placement into *some* executor's `local`
            // stack (not necessarily `self`'s own). Wake exactly target; only
            // that executor polls this stack. Cross-queue stealing stays
            // disabled because it lets IRQ-favored core0 consume work before
            // core1 wakes.
            let target = placement_target(self);
            unsafe { target.run_queue.enqueue_local(task, l) };
            wake_idle(target);
        }
    }

    pub(super) unsafe fn spawn(&'static self, task: TaskRef) {
        #[cfg(feature = "scheduler-static-compact")]
        assert!(
            self.worker_core.is_none(),
            "worker tasks must use the static manifest"
        );
        task.header()
            .executor
            .store((self as *const Self).cast_mut(), Ordering::Release);

        #[cfg(feature = "_any_trace")]
        trace::task_new(self, &task);

        #[cfg(all(
            feature = "scheduler-static",
            not(feature = "scheduler-static-compact")
        ))]
        if self.worker_core.is_some()
            && task.header().static_slot.load(Ordering::Relaxed) != u8::MAX
        {
            static_scheduler::activate(self, task);
            return;
        }

        state::locked(|l| {
            self.enqueue(task, l);
        })
    }

    /// SUPREN PATCH: runs one task, with tracing — factored out since
    /// `poll` below now has two call sites for this (the main drain loop,
    /// and the race-window recheck after marking idle).
    #[inline(always)]
    unsafe fn run_one(&'static self, p: TaskRef) {
        let task = p.header();

        if !try_begin_poll(&task.poll_state) {
            return;
        }

        unsafe { self.poll_owned(p, true) };

        if finish_poll(&task.poll_state) {
            // KAMENO: to the task's home, which is this executor unless the
            // task asked to move (`restore_boot_pin`).
            task.state.run_enqueue(|l| unsafe {
                let home = task.executor.load(Ordering::Acquire).as_ref().unwrap_or(self);
                home.enqueue(p, l)
            });
        }
    }

    /// Caller owns this future through either queue poll-state or packed state.
    #[inline(always)]
    unsafe fn poll_owned(&'static self, p: TaskRef, advertise_queue: bool) -> bool {
        #[cfg(feature = "scheduler-static-compact")]
        let _ = advertise_queue;
        #[cfg(feature = "scheduler-static-compact")]
        if let Some(descriptor) = p.compact() {
            let core = self.worker_core.unwrap_unchecked();
            let previous = descriptor.control().last_core(Ordering::Relaxed);
            descriptor.control().set_core(core, Ordering::Release);
            let migrated = previous != u8::MAX && previous != core;
            if migrated {
                record_migration(self);
            }
            #[cfg(feature = "_any_trace")]
            trace::static_exec_begin(self, &p, descriptor, migrated);
            let complete = unsafe { (descriptor.poll)(descriptor) };
            #[cfg(feature = "_any_trace")]
            if complete {
                trace::task_end(self, &p);
            }
            #[cfg(not(feature = "_any_trace"))]
            let _ = complete;
            #[cfg(feature = "_any_trace")]
            trace::static_exec_end(self, &p, descriptor);
            return complete;
        }
        let task = p.header();

        // A migratable task belongs to the executor currently polling it.
        // This keeps `Spawner::for_current_executor`, no-pend wakes, and
        // completion tracing tied to the physical worker running the task.
        #[cfg(not(feature = "scheduler-static-compact"))]
        {
            let self_ptr = (self as *const Self).cast_mut();
            let previous_executor = task.executor.load(Ordering::Acquire);
            task.executor.store(self_ptr, Ordering::Release);
            if self.worker_core.is_some()
                && previous_executor != self_ptr
                && !task.pinned.load(Ordering::Acquire)
            {
                record_migration(self);
            }
        }

        // Advertise bounded steal window only after this executor has
        // claimed actual task work. Merely waking or entering `poll()` is
        // not enough; that distinction prevents fast core0 from stealing
        // core1's queue before core1 gets its first scheduling chance.
        #[cfg(not(feature = "scheduler-static-compact"))]
        if advertise_queue && self.worker_core.is_some() {
            set_polling_task(self, true);
        }

        #[cfg(feature = "_any_trace")]
        trace::task_exec_begin(self, &p);

        task.poll_fn.get().unwrap_unchecked()(p);

        #[cfg(feature = "_any_trace")]
        trace::task_exec_end(self, &p);

        #[cfg(not(feature = "scheduler-static-compact"))]
        if advertise_queue && self.worker_core.is_some() {
            set_polling_task(self, false);
        }
        false
    }

    /// Claim one urgent task, then
    /// drain one pinned batch and claim one migratable task from own queues —
    /// its pinned stack and its own `local` stack. It does not touch another
    /// executor's queue.
    #[cfg(not(feature = "scheduler-static-compact"))]
    unsafe fn drain_own(&'static self) -> bool {
        let mut ran = unsafe { self.run_one_from(&URGENT) };

        if self
            .run_queue
            .dequeue_all_pinned(|taskref| unsafe { self.run_one(taskref) })
        {
            ran = true;
        }

        if unsafe { self.run_one_from(&self.run_queue) } {
            ran = true;
        }

        ran
    }

    /// Claim one migratable task from `queue`. One copy for every caller:
    /// the poll is inlined into it, in RAM.
    #[cfg(not(feature = "scheduler-static-compact"))]
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    unsafe fn run_one_from(&'static self, queue: &RunQueue) -> bool {
        queue.dequeue_one_local(|taskref| unsafe { self.run_one(taskref) })
    }

    /// Steal migratable work only from peer currently stuck inside a task
    /// poll. Never touches pinned queue. Sleeping, waking, and between-task
    /// peers are not eligible, preventing IRQ-favored core0 starvation.
    #[cfg(not(feature = "scheduler-static"))]
    unsafe fn steal_from_polling_peer(&'static self) -> bool {
        let self_ptr = (self as *const SyncExecutor).cast_mut();

        for slot in IDLE_TABLE.iter().take(2) {
            let peer_ptr = slot.executor.load(Ordering::Acquire);
            if peer_ptr.is_null()
                || peer_ptr == self_ptr
                || !slot.polling_task.load(Ordering::Acquire)
            {
                continue;
            }

            // SAFETY: registered executor is static. Local transfer stack
            // supports concurrent producer/consumer take. `run_one` still
            // enforces exclusive poll ownership per task.
            let peer = unsafe { &*peer_ptr };
            if peer.run_queue.dequeue_one_local(|taskref| {
                record_steal(self);
                unsafe { self.run_one(taskref) };
            }) {
                return true;
            }
        }

        false
    }

    /// # Safety
    ///
    /// Same as [`Executor::poll`], plus you must only call this on the thread this executor was created.
    ///
    /// Returns `true` if it's safe for the caller to actually sleep (`wfe`)
    /// — in which case this executor has been marked idle (via
    /// `mark_idle`), and the caller MUST call `clear_idle(self)` immediately
    /// after waking, before calling `poll` again. Returns `false` if a task
    /// was found and run; the caller should just call `poll` again
    /// immediately rather than sleep.
    ///
    /// SUPREN PATCH: executor drains own queues first. Stealing is allowed
    /// only while peer is already polling another task; sleeping or merely
    /// waking peer retains its queue and cannot be starved by IRQ-favored
    /// core0.
    ///
    /// The mark-then-recheck sequence closes the classic missed-wakeup
    /// race: if `mark_idle` happened *after* checking one last time, a task
    /// enqueued in the gap between that check and the mark would see this
    /// executor not-yet-idle (so its enqueue's `wake_idle` wouldn't wake
    /// it) while this executor is about to sleep anyway — a task stuck
    /// forever with nothing left to wake it. Marking idle *first*, then
    /// checking its own queues again guarantees
    /// anything that arrived from that point on is caught either by the
    /// enqueuing `wake_idle` (sees the flag already set) or by this
    /// recheck (if it arrived just before that).
    pub(crate) unsafe fn poll(&'static self) -> bool {
        if self.worker_core.is_none() {
            #[cfg(feature = "_any_trace")]
            trace::poll_start(self);

            // One detached batch per interrupt entry. A self-wake queues a
            // later batch and pends another interrupt; never drain forever
            // or steal potentially unbounded worker polls into this context.
            unsafe { self.run_queue.dequeue_all_pinned(|task| self.run_one(task)) };

            #[cfg(feature = "_any_trace")]
            trace::executor_idle(self);
            return false;
        }
        // Register in declared physical-core slot before trace hooks use
        // executor address to resolve core identity.
        idle_slot_for(self as *const SyncExecutor);

        #[cfg(feature = "_any_trace")]
        trace::worker_poll_start(self);

        #[cfg(feature = "scheduler-static")]
        return unsafe { self.poll_static() };

        #[cfg(not(feature = "scheduler-static"))]
        {
            // Back to the worker after each round, so it can show it is alive
            // when there is always work.
            if unsafe { self.drain_own() } {
                return false;
            }

            // Own work exhausted. Rescue work queued behind peer's current
            // long cooperative poll before sleeping.
            if unsafe { self.steal_from_polling_peer() } {
                return false;
            }

            mark_idle(self);

            if unsafe { self.drain_own() } {
                clear_idle(self);
                return false;
            }

            #[cfg(feature = "_any_trace")]
            trace::worker_idle(self);

            true
        }
    }

    #[cfg(feature = "scheduler-static")]
    unsafe fn poll_static(&'static self) -> bool {
        loop {
            #[cfg(feature = "scheduler-static-compact")]
            {
                if unsafe { self.run_static_one() } {
                    continue;
                }
                #[cfg(feature = "_any_trace")]
                trace::worker_idle(self);
                return true;
            }
            #[cfg(not(feature = "scheduler-static-compact"))]
            {
                // Compatibility path for Embassy's externally-created main future.
                // IRQ executors never enter this worker loop.
                let legacy = unsafe { self.drain_own() };
                if unsafe { self.run_static_one() } || legacy {
                    continue;
                }
                // Legacy bootstrap wakes still use wake_idle's mark/recheck protocol.
                mark_idle(self);
                if unsafe { self.drain_own() } || unsafe { self.run_static_one() } {
                    clear_idle(self);
                    continue;
                }
                #[cfg(feature = "_any_trace")]
                trace::worker_idle(self);
                return true;
            }
        }
    }

    #[cfg(feature = "scheduler-static")]
    unsafe fn run_static_one(&'static self) -> bool {
        let core = self.worker_core.unwrap_unchecked() as usize;
        let cursor = self.static_cursor.load(Ordering::Relaxed);
        let Some((slot, task)) = static_scheduler::claim(core, cursor) else {
            return false;
        };
        self.static_cursor
            .store(((slot + 1) & 15) as u8, Ordering::Relaxed);
        let complete = unsafe { self.poll_owned(task, false) };
        static_scheduler::finish(slot, complete);
        true
    }
}

/// Raw executor.
///
/// This is the core of the Embassy executor. It is low-level, requiring manual
/// handling of wakeups and task polling. If you can, prefer using one of the
/// [higher level executors](crate::Executor).
///
/// The raw executor leaves it up to you to handle wakeups and scheduling:
///
/// - To get the executor to do work, call `poll()`. This will poll all queued tasks (all tasks
///   that "want to run").
/// - You must supply a pender function, as shown below. The executor will call it to notify you
///   it has work to do. You must arrange for `poll()` to be called as soon as possible.
/// - Enabling `arch-xx` features will define a pender function for you. This means that you
///   are limited to using the executors provided to you by the architecture/platform
///   implementation. If you need a different executor, you must not enable `arch-xx` features.
///
/// The pender can be called from *any* context: any thread, any interrupt priority
/// level, etc. It may be called synchronously from any `Executor` method call as well.
/// You must deal with this correctly.
///
/// In particular, you must NOT call `poll` directly from the pender callback, as this violates
/// the requirement for `poll` to not be called reentrantly.
///
/// The pender function must be exported with the name `__pender` and have the following signature:
///
/// ```rust
/// #[unsafe(export_name = "__pender")]
/// fn pender(context: *mut ()) {
///    // schedule `poll()` to be called
/// }
/// ```
///
/// The `context` argument is a piece of arbitrary data the executor will pass to the pender.
/// You can set the `context` when calling [`Executor::new()`]. You can use it to, for example,
/// differentiate between executors, or to pass a pointer to a callback that should be called.
#[repr(transparent)]
pub struct Executor {
    pub(crate) inner: SyncExecutor,

    _not_sync: PhantomData<*mut ()>,
}

impl Executor {
    pub(crate) unsafe fn wrap(inner: &SyncExecutor) -> &Self {
        mem::transmute(inner)
    }

    /// Create a new executor.
    ///
    /// When the executor has work to do, it will call the pender function and pass `context` to it.
    ///
    /// Tasks remain affine to this executor. Each `poll` handles one ready
    /// batch; queued self-wakes pend a later call. Use `new_for_core` for an
    /// SMP worker with placement and stealing.
    ///
    /// See [`Executor`] docs for details on the pender.
    pub fn new(context: *mut ()) -> Self {
        Self {
            inner: SyncExecutor::new(Pender(context), None),
            _not_sync: PhantomData,
        }
    }

    /// Create worker executor assigned to explicit physical core.
    pub fn new_for_core(context: *mut (), core: u8) -> Self {
        Self {
            inner: SyncExecutor::new(Pender(context), Some(core)),
            _not_sync: PhantomData,
        }
    }

    /// Spawn a task in this executor.
    ///
    /// # Safety
    ///
    /// `task` must be a valid pointer to an initialized but not-already-spawned task.
    ///
    /// It is OK to use `unsafe` to call this from a thread that's not the executor thread.
    /// In this case, the task's Future must be Send. This is because this is effectively
    /// sending the task to the executor thread.
    pub(super) unsafe fn spawn(&'static self, task: TaskRef) {
        self.inner.spawn(task)
    }

    /// Poll all queued tasks in this executor.
    ///
    /// This loops over all tasks that are queued to be polled (i.e. they're
    /// freshly spawned or they've been woken). Other tasks are not polled.
    ///
    /// You must call `poll` after receiving a call to the pender. It is OK
    /// to call `poll` even when not requested by the pender, but it wastes
    /// energy.
    ///
    /// # Safety
    ///
    /// You must NOT call `poll` reentrantly on the same executor.
    ///
    /// In particular, note that `poll` may call the pender synchronously. Therefore, you
    /// must NOT directly call `poll()` from the pender callback. Instead, the callback has to
    /// somehow schedule for `poll()` to be called later, at a time you know for sure there's
    /// no `poll()` already running.
    /// SUPREN PATCH: now returns whether the caller may safely sleep — see
    /// `SyncExecutor::poll`'s doc comment for the full contract, including
    /// the required `clear_idle()` call after waking.
    /// Affine executors always return `false`; their pender schedules each
    /// batch directly, without the SMP worker idle handshake.
    // See `record_migration`'s doc comment in this module for why this and
    // the other scheduler hot-path functions below are forced into RAM.
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    pub unsafe fn poll(&'static self) -> bool {
        self.inner.poll()
    }

    /// SUPREN PATCH: must be called by the arch layer immediately after
    /// waking from sleep (e.g. `wfe`), before calling `poll` again — see
    /// `SyncExecutor::poll`'s doc comment.
    #[cfg_attr(not(target_os = "none"), allow(dead_code))]
    #[cfg_attr(not(feature = "scheduler-static-compact"), inline(never))]
    #[cfg_attr(
        not(feature = "scheduler-static-compact"),
        unsafe(link_section = ".data.ramfunc")
    )]
    #[cfg_attr(feature = "scheduler-static-compact", inline(always))]
    pub fn clear_idle(&'static self) {
        #[cfg(not(feature = "scheduler-static-compact"))]
        clear_idle(&self.inner);
    }

    /// Get a spawner that spawns tasks in this executor.
    ///
    /// It is OK to call this method multiple times to obtain multiple
    /// `Spawner`s. You may also copy `Spawner`s.
    pub fn spawner(&'static self) -> super::Spawner {
        super::Spawner::new(self)
    }

    /// Get a unique ID for this Executor.
    pub fn id(&'static self) -> usize {
        &self.inner as *const SyncExecutor as usize
    }
}

/// Wake a task by `TaskRef`.
///
/// You can obtain a `TaskRef` from a `Waker` using [`task_from_waker`].
// See `record_migration`'s doc comment above.
#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
pub fn wake_task(task: TaskRef) {
    #[cfg(feature = "scheduler-static")]
    if static_scheduler::wake(task) {
        return;
    }
    let header = task.header();
    if !notify_task(&header.poll_state) {
        return;
    }

    header.state.run_enqueue(|l| unsafe {
        let executor = header
            .executor
            .load(Ordering::Acquire)
            .as_ref()
            .unwrap_unchecked();
        executor.enqueue(task, l);
    });
}

/// Wake a task by `TaskRef` without calling pend.
///
/// You can obtain a `TaskRef` from a `Waker` using [`task_from_waker`].
// See `record_migration`'s doc comment above.
#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
pub fn wake_task_no_pend(task: TaskRef) {
    // SMP ownership handoff needs same notification protocol. Extra pend is
    // harmless and avoids stranding work on a different executor.
    wake_task(task);
}

#[cfg(test)]
mod poll_state_tests {
    extern crate std;

    use core::sync::atomic::{AtomicU8, Ordering};
    use std::sync::{Arc, Barrier};
    use std::thread;

    use super::{
        POLL_STATE_NOTIFIED, POLL_STATE_RUNNING, finish_poll, notify_task, try_begin_poll,
    };

    #[test]
    fn wake_before_poll_creates_one_queue_entry() {
        let state = AtomicU8::new(0);

        assert!(notify_task(&state));
        assert!(!notify_task(&state));
        assert_eq!(state.load(Ordering::Acquire), POLL_STATE_NOTIFIED);

        assert!(try_begin_poll(&state));
        assert_eq!(state.load(Ordering::Acquire), POLL_STATE_RUNNING);
        assert!(!finish_poll(&state));
        assert_eq!(state.load(Ordering::Acquire), 0);
    }

    #[test]
    fn wake_during_poll_requeues_after_owner_finishes() {
        let state = AtomicU8::new(POLL_STATE_NOTIFIED);

        assert!(try_begin_poll(&state));
        assert!(!notify_task(&state));
        assert_eq!(
            state.load(Ordering::Acquire),
            POLL_STATE_RUNNING | POLL_STATE_NOTIFIED
        );

        assert!(finish_poll(&state));
        assert_eq!(state.load(Ordering::Acquire), POLL_STATE_NOTIFIED);
        assert!(try_begin_poll(&state));
    }

    #[test]
    fn competing_poll_preserves_notification_for_owner() {
        let state = AtomicU8::new(POLL_STATE_RUNNING);

        assert!(!try_begin_poll(&state));
        assert_eq!(
            state.load(Ordering::Acquire),
            POLL_STATE_RUNNING | POLL_STATE_NOTIFIED
        );
        assert!(finish_poll(&state));
    }

    #[test]
    fn concurrent_duplicate_wakes_have_one_queue_owner() {
        const THREADS: usize = 8;

        let state = Arc::new(AtomicU8::new(0));
        let barrier = Arc::new(Barrier::new(THREADS));
        let mut handles = std::vec::Vec::new();

        for _ in 0..THREADS {
            let state = Arc::clone(&state);
            let barrier = Arc::clone(&barrier);
            handles.push(thread::spawn(move || {
                barrier.wait();
                notify_task(&state)
            }));
        }

        let queue_owners = handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .filter(|owns_queue| *owns_queue)
            .count();

        assert_eq!(queue_owners, 1);
        assert_eq!(state.load(Ordering::Acquire), POLL_STATE_NOTIFIED);
    }
}
