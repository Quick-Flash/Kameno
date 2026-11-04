/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#[cfg(not(feature = "scheduler-static-compact"))]
use core::cell::RefCell;
use core::ptr::{NonNull, addr_of_mut};
#[cfg(not(feature = "scheduler-static-compact"))]
use core::sync::atomic::{AtomicBool, Ordering};

use cordyceps::Linked;
use cordyceps::sorted_list::Links;

#[cfg(target_has_atomic = "ptr")]
type TransferStack<T> = cordyceps::TransferStack<T>;

#[cfg(not(target_has_atomic = "ptr"))]
type TransferStack<T> = MutexTransferStack<T>;

use super::{TaskHeader, TaskRef};

/// Use `cordyceps::sorted_list::Links` as the singly linked list
/// for RunQueueItems.
pub(crate) type RunQueueItem = Links<TaskHeader>;

/// Implements the `Linked` trait, allowing for singly linked list usage
/// of `cordyceps::TransferStack` — every task, whether pinned or not,
/// lives in at most one `TransferStack` at a time (its own executor's
/// `pinned` stack, or whichever executor's `local` stack placement
/// selected — see `RunQueue` below), so one shared link field is
/// enough regardless of which stack currently holds it.
///
/// SUPREN: this project doesn't use the `scheduler-priority`/
/// `scheduler-deadline` features (hence no `SortedList`-based dequeue path
/// here, unlike stock embassy-executor) — this fork's run queue is
/// deliberately uses two stacks per executor.
unsafe impl Linked<Links<TaskHeader>> for TaskHeader {
    type Handle = TaskRef;

    // Convert a TaskRef into a TaskHeader ptr
    fn into_ptr(r: TaskRef) -> NonNull<TaskHeader> {
        r.ptr
    }

    // Convert a TaskHeader into a TaskRef
    unsafe fn from_ptr(ptr: NonNull<TaskHeader>) -> TaskRef {
        TaskRef { ptr }
    }

    // Given a pointer to a TaskHeader, obtain a pointer to the Links structure,
    // which can be used to traverse to other TaskHeader nodes in the linked list
    unsafe fn links(ptr: NonNull<TaskHeader>) -> NonNull<Links<TaskHeader>> {
        let ptr: *mut TaskHeader = ptr.as_ptr();
        NonNull::new_unchecked(addr_of_mut!((*ptr).run_queue_item))
    }
}

/// SUPREN: per-executor run queue, now with two independent stacks —
/// this is the core of the SMP redesign (replacing the single
/// `cordyceps::MpscQueue`-based `SHARED_RUN_QUEUE` an earlier iteration
/// used). See each field's doc comment, and `SyncExecutor::poll`/
/// `SyncExecutor::enqueue` in `mod.rs` for how they're actually used.
///
/// Enqueue uses TransferStack. Pinned batches remain private; migratable
/// batches are detached into shared storage and claimed one task at a time.
/// Finish the current batch before importing new wakes, preserving batch
/// fairness without hiding ready tasks behind a long-running poll.
pub(crate) struct RunQueue {
    /// Tasks still pinned to their boot core (see `TaskHeader::pinned`'s
    /// doc comment) — this executor's own private stack, pushed to only
    /// when `self` is the task's home executor, and drained
    /// only by `self`'s own `poll()`. Never stolen from — that's the whole
    /// point: a still-pinned task must only ever run on this one core.
    pinned: TransferStack<TaskHeader>,

    /// Producers push migratable tasks here without acquiring the batch lock.
    #[cfg(not(feature = "scheduler-static-compact"))]
    local: TransferStack<TaskHeader>,

    /// Detached local batch stays shared. Owner and thief claim one task at a
    /// time, so a long poll cannot hide the remainder from the other core.
    /// Critical section covers pointer operations only, never a task poll.
    #[cfg(not(feature = "scheduler-static-compact"))]
    local_batch: critical_section::Mutex<RefCell<cordyceps::Stack<TaskHeader>>>,
    /// Empty fast path must avoid RMW/critical-section acquisition before WFE.
    #[cfg(not(feature = "scheduler-static-compact"))]
    local_batch_ready: AtomicBool,
}

impl RunQueue {
    pub const fn new() -> Self {
        Self {
            pinned: TransferStack::new(),
            #[cfg(not(feature = "scheduler-static-compact"))]
            local: TransferStack::new(),
            #[cfg(not(feature = "scheduler-static-compact"))]
            local_batch: critical_section::Mutex::new(RefCell::new(cordyceps::Stack::new())),
            #[cfg(not(feature = "scheduler-static-compact"))]
            local_batch_ready: AtomicBool::new(false),
        }
    }

    /// # Safety
    ///
    /// `item` must NOT be already enqueued in any queue.
    #[inline(always)]
    pub(crate) unsafe fn enqueue_pinned(&self, task: TaskRef, _tok: super::state::Token) {
        self.pinned.push_was_empty(
            task,
            #[cfg(not(target_has_atomic = "ptr"))]
            _tok,
        );
    }

    /// # Safety
    ///
    /// `item` must NOT be already enqueued in any queue.
    #[inline(always)]
    #[cfg(not(feature = "scheduler-static-compact"))]
    pub(crate) unsafe fn enqueue_local(&self, task: TaskRef, _tok: super::state::Token) {
        self.local.push_was_empty(
            task,
            #[cfg(not(target_has_atomic = "ptr"))]
            _tok,
        );
    }

    /// SUPREN PATCH (backported from a post-0.10.0 upstream commit,
    /// embassy-rs/embassy@a568760, `raw/run_queue.rs`): a cheap peek before
    /// the real (expensive) `take_all()`. Confirmed on real hardware to
    /// matter a lot on RP2350: an atomic exclusive-access instruction sets
    /// the CPU's event register as a side effect, which is exactly what
    /// keeps the idle-loop `wfe` from ever actually sleeping — measured via
    /// this project's own scheduler-overhead tracing at ~2 million
    /// poll/wfe cycles/sec (~30-40% "overhead") before this patch. Only
    /// this one small, self-contained addition was backported — NOT the
    /// rest of that commit's changes, several of which caused an
    /// unidentified total boot freeze when the whole crate was vendored
    /// at HEAD; this is hand-applied on top of the known-good 0.10.0
    /// release specifically to avoid that risk.
    #[inline]
    fn definitely_empty(stack: &TransferStack<TaskHeader>) -> bool {
        #[cfg(target_has_atomic = "ptr")]
        {
            stack.is_empty()
        }
        #[cfg(not(target_has_atomic = "ptr"))]
        {
            false
        }
    }

    /// Drains and runs everything currently in the pinned stack. Returns
    /// whether anything was actually found.
    ///
    /// NOTE: it's OK for `on_task` to enqueue more tasks — they're left in
    /// the queue and processed by the *next* call, not this one.
    pub(crate) fn dequeue_all_pinned(&self, on_task: impl Fn(TaskRef)) -> bool {
        Self::dequeue_all_from(&self.pinned, on_task)
    }

    /// Claim one migratable task, leaving the rest accessible to either worker.
    /// Callers enforce that only a busy peer is eligible for stealing.
    // SUPREN PATCH: forced into RAM — this (with `dequeue_all_from` below)
    // is the actual bulk of `SyncExecutor::poll`'s per-cycle work, on both
    // cores, every drain/steal attempt; `run_one` inlines into it via
    // `#[inline(always)]`. See `record_migration`'s doc comment in mod.rs
    // for why.
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    #[cfg(not(feature = "scheduler-static-compact"))]
    pub(crate) fn dequeue_one_local(&self, on_task: impl Fn(TaskRef)) -> bool {
        if !self.local_batch_ready.load(Ordering::Acquire) && Self::definitely_empty(&self.local) {
            return false;
        }

        let task = critical_section::with(|cs| {
            let mut batch = self.local_batch.borrow(cs).borrow_mut();
            if batch.is_empty() && !Self::definitely_empty(&self.local) {
                *batch = self.local.take_all();
            }
            let task = batch.pop();
            self.local_batch_ready
                .store(!batch.is_empty(), Ordering::Release);
            task
        });
        if let Some(task) = task {
            // pop() detached the intrusive link. Keep RUN_QUEUED set until
            // then, preventing a wake from inserting the same link twice.
            run_dequeue(&task);
            on_task(task);
            true
        } else {
            false
        }
    }

    // See `dequeue_one_local`'s doc comment above.
    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    fn dequeue_all_from(stack: &TransferStack<TaskHeader>, on_task: impl Fn(TaskRef)) -> bool {
        if Self::definitely_empty(stack) {
            return false;
        }

        let taken = stack.take_all();
        let mut any = false;
        for taskref in taken {
            any = true;
            run_dequeue(&taskref);
            on_task(taskref);
        }
        any
    }
}

/// atomic state does not require a cs...
#[cfg(target_has_atomic = "ptr")]
#[inline(always)]
fn run_dequeue(taskref: &TaskRef) {
    taskref.header().state.run_dequeue();
}

/// ...while non-atomic state does
#[cfg(not(target_has_atomic = "ptr"))]
#[inline(always)]
fn run_dequeue(taskref: &TaskRef) {
    critical_section::with(|cs| {
        taskref.header().state.run_dequeue(cs);
    })
}

/// A wrapper type that acts like TransferStack by wrapping a normal Stack in a CS mutex
#[cfg(not(target_has_atomic = "ptr"))]
struct MutexTransferStack<T: Linked<cordyceps::stack::Links<T>>> {
    inner: critical_section::Mutex<core::cell::UnsafeCell<cordyceps::Stack<T>>>,
}

#[cfg(not(target_has_atomic = "ptr"))]
impl<T: Linked<cordyceps::stack::Links<T>>> MutexTransferStack<T> {
    const fn new() -> Self {
        Self {
            inner: critical_section::Mutex::new(core::cell::UnsafeCell::new(
                cordyceps::Stack::new(),
            )),
        }
    }

    /// Push an item to the transfer stack, returning whether the stack was previously empty
    fn push_was_empty(&self, item: T::Handle, token: super::state::Token) -> bool {
        // SAFETY: The critical-section mutex guarantees that there is no *concurrent* access
        // for the lifetime of the token, but does NOT protect against re-entrant access.
        // However, we never *return* the reference, nor do we recurse (or call another method
        // like `take_all`) that could ever allow for re-entrant aliasing. Therefore, the
        // presence of the critical section is sufficient to guarantee exclusive access to
        // the `inner` field for the purposes of this function.
        let inner = unsafe { &mut *self.inner.borrow(token).get() };
        let is_empty = inner.is_empty();
        inner.push(item);
        is_empty
    }

    fn take_all(&self) -> cordyceps::Stack<T> {
        critical_section::with(|cs| {
            // SAFETY: The critical-section mutex guarantees that there is no *concurrent* access
            // for the lifetime of the token, but does NOT protect against re-entrant access.
            // However, we never *return* the reference, nor do we recurse (or call another method
            // like `push_was_empty`) that could ever allow for re-entrant aliasing. Therefore, the
            // presence of the critical section is sufficient to guarantee exclusive access to
            // the `inner` field for the purposes of this function.
            let inner = unsafe { &mut *self.inner.borrow(cs).get() };
            inner.take_all()
        })
    }
}
