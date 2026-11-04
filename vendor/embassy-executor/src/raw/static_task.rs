/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Permanent worker storage. Descriptor addresses and poll entry points live
//! in the image; only timer state, last core, and the future occupy mutable RAM.

use core::cell::UnsafeCell;
use core::future::Future;
use core::pin::Pin;
use core::sync::atomic::{AtomicU8, Ordering};
use core::task::{Context, Poll};

use super::util::UninitCell;
use super::{IDLE_TABLE, TaskRef, static_scheduler, waker};
use crate::_export::TaskFn;
use crate::{Metadata, SendSpawner, Spawner};
use embassy_executor_timer_queue::TimerQueueItem;

/// Trace IDs for permanent slots; legacy RP2350 task pointers occupy SRAM.
pub const STATIC_TASK_ID_BASE: u32 = 0x8000_0000;
/// Whether task lifecycle callbacks are compiled into this backend.
pub const STATIC_TASK_TRACING: bool = cfg!(feature = "trace");

/// Decode an application task ID, including a manifest-bound legacy IRQ task.
pub fn static_slot_from_id(id: u32) -> Option<usize> {
    ((id & !15) == STATIC_TASK_ID_BASE).then_some((id & 15) as usize)
}

#[repr(C)]
pub(crate) struct StaticTaskControl {
    pub(super) timer: UnsafeCell<TimerQueueItem>,
    last_core: AtomicU8,
    pub(super) metadata: Metadata,
}

impl StaticTaskControl {
    pub(super) const fn new() -> Self {
        Self {
            timer: UnsafeCell::new(TimerQueueItem::new()),
            last_core: AtomicU8::new(if cfg!(feature = "scheduler-static-zero-init") {
                0
            } else {
                u8::MAX
            }),
            metadata: Metadata::new(),
        }
    }

    #[inline(always)]
    pub(super) fn last_core(&self, ordering: Ordering) -> u8 {
        let value = self.last_core.load(ordering);
        if cfg!(feature = "scheduler-static-zero-init") {
            value.wrapping_sub(1)
        } else {
            value
        }
    }

    #[inline(always)]
    pub(super) fn set_core(&self, core: u8, ordering: Ordering) {
        self.last_core.store(
            if cfg!(feature = "scheduler-static-zero-init") {
                core + 1
            } else {
                core
            },
            ordering,
        );
    }
}

/// Storage sized by the future constructor, without a reusable Embassy header.
#[repr(C)]
pub struct StaticTaskStorage<F: Future + 'static> {
    control: StaticTaskControl,
    future: UninitCell<F>,
}

impl<F: Future + 'static> StaticTaskStorage<F> {
    const fn new() -> Self {
        Self {
            control: StaticTaskControl::new(),
            future: UninitCell::uninit(),
        }
    }
}

/// Immutable identity and dispatch for one permanent worker task.
pub struct StaticTaskDescriptor {
    pub(super) storage: *const u8,
    pub(super) poll: unsafe fn(&'static Self) -> bool,
    /// Dense application slot, below 16.
    pub slot: u8,
    /// Physical core for initialization and all permanently affine polls.
    pub home: u8,
    /// Whether an audited boot-pin release may expand eligibility.
    pub migratable: bool,
    #[cfg(feature = "scheduler-static-trace-context")]
    pub(super) trace_context: *const (),
}

// SAFETY: mutable future access requires exclusive packed RUNNING ownership;
// control fields have their own synchronization or the timer queue's contract.
unsafe impl Sync for StaticTaskDescriptor {}

impl StaticTaskDescriptor {
    /// Build a descriptor referring to its exact typed storage and poll entry.
    ///
    /// # Safety
    /// `storage` must be permanent StaticTaskStorage<F> initialized by
    /// static_task_new, with the matching static_task_poll_fn constructor.
    pub const unsafe fn new(
        storage: *const u8,
        poll: unsafe fn(&'static Self) -> bool,
        slot: u8,
        home: u8,
        migratable: bool,
    ) -> Self {
        core::assert!(slot < 16 && home < 2);
        Self {
            storage,
            poll,
            slot,
            home,
            migratable,
            #[cfg(feature = "scheduler-static-trace-context")]
            trace_context: core::ptr::null(),
        }
    }

    /// Attach a permanent, platform-defined tracing context in flash.
    ///
    /// # Safety
    /// The context must have the exact type expected by the platform's static
    /// trace callbacks, or be null for an untracked service.
    #[cfg(feature = "scheduler-static-trace-context")]
    pub const unsafe fn with_trace_context(mut self, context: *const ()) -> Self {
        self.trace_context = context;
        self
    }

    pub(super) fn control(&self) -> &StaticTaskControl {
        // SAFETY: repr(C) places the control at the start of every storage.
        unsafe { &*self.storage.cast::<StaticTaskControl>() }
    }

    /// Permanent task/waker identity. Inactive and retired wakes are harmless.
    pub fn task_ref(&'static self) -> TaskRef {
        TaskRef::from_static(self)
    }

    /// Wake this permanent worker slot, including after migration. Inactive and
    /// retired slots are ignored without entering the legacy IRQ wake path.
    #[inline]
    pub fn wake(&'static self) {
        static_scheduler::wake(self.task_ref());
    }

    pub(super) fn executor(&self) -> Option<&'static super::SyncExecutor> {
        let last = self.control().last_core(Ordering::Acquire);
        let core = if last == u8::MAX { self.home } else { last };
        // Both the descriptor and poll writer restrict core to 0/1.
        unsafe {
            IDLE_TABLE[usize::from(core & 1)]
                .executor
                .load(Ordering::Acquire)
                .as_ref()
        }
    }
}

/// Read-only application registry exported once by the manifest macro.
pub struct StaticTaskTable {
    pub(super) tasks: [Option<&'static StaticTaskDescriptor>; 16],
    pub(super) home: [u32; 2],
}

impl StaticTaskTable {
    /// Compute eligibility masks and verify slot identities at compile time.
    pub const fn new(tasks: &[Option<&'static StaticTaskDescriptor>]) -> Self {
        core::assert!(tasks.len() <= 16);
        let mut result = Self {
            tasks: [None; 16],
            home: [0; 2],
        };
        let mut index = 0;
        while index < tasks.len() {
            if let Some(task) = tasks[index] {
                core::assert!(task.slot as usize == index && task.home < 2);
                result.tasks[index] = Some(task);
                result.home[task.home as usize] |= 1 << index;
            }
            index += 1;
        }
        result
    }
}

pub(super) fn table() -> &'static StaticTaskTable {
    unsafe extern "Rust" {
        static __embassy_static_task_table: StaticTaskTable;
    }
    // SAFETY: one manifest exports a permanent table with this exact Rust type.
    unsafe { &__embassy_static_task_table }
}

/// Storage size inferred from the future constructor.
pub const fn static_task_size<F, Args, Fut>(_: F) -> usize
where
    F: TaskFn<Args, Fut = Fut>,
    Fut: Future + 'static,
{
    size_of::<StaticTaskStorage<Fut>>()
}

/// Storage alignment inferred from the future constructor.
pub const fn static_task_align<F, Args, Fut>(_: F) -> usize
where
    F: TaskFn<Args, Fut = Fut>,
    Fut: Future + 'static,
{
    align_of::<StaticTaskStorage<Fut>>()
}

/// Initial control image for the constructor's exact future type.
pub const fn static_task_new<F, Args, Fut>(_: F) -> StaticTaskStorage<Fut>
where
    F: TaskFn<Args, Fut = Fut>,
    Fut: Future + 'static,
{
    StaticTaskStorage::new()
}

/// Compile-time poll dispatch for the constructor's exact future type.
pub const fn static_task_poll_fn<F, Args, Fut>(
    _: F,
) -> unsafe fn(&'static StaticTaskDescriptor) -> bool
where
    F: TaskFn<Args, Fut = Fut>,
    Fut: Future + 'static,
{
    poll::<Fut>
}

unsafe fn poll<F: Future + 'static>(descriptor: &'static StaticTaskDescriptor) -> bool {
    let storage = unsafe { &*descriptor.storage.cast::<StaticTaskStorage<F>>() };
    let waker = unsafe { waker::from_task(descriptor.task_ref()) };
    let mut context = Context::from_waker(&waker);
    let result = unsafe { Pin::new_unchecked(storage.future.as_mut()) }.poll(&mut context);
    let ready = matches!(result, Poll::Ready(_));
    if ready {
        static_scheduler::retire(descriptor.task_ref());
        unsafe { storage.future.drop_in_place() };
    }
    // Embassy's waker destructor is a no-op.
    core::mem::forget(waker);
    ready
}

/// Construct and activate a permanent task in place exactly once.
///
/// # Safety
/// Descriptor storage/poll entry must match `constructor`'s future type.
/// A migratable descriptor requires the complete future to be Send. The
/// manifest's generated constructor enforces this bound at its definition.
pub unsafe fn spawn_static<F, Args, Fut>(
    descriptor: &'static StaticTaskDescriptor,
    spawner: Spawner,
    _constructor: F,
    future: impl FnOnce() -> Fut,
) -> bool
where
    F: TaskFn<Args, Fut = Fut>,
    Fut: Future + 'static,
{
    let executor = &spawner.executor.inner;
    unsafe { initialize::<Fut>(descriptor, executor, future) }
}

/// Construct a Send future for its manifest home worker from another thread.
///
/// # Safety
/// Storage and poll entry must match the supplied constructor, as for
/// spawn_static. Construction itself must respect peripheral initialization
/// requirements; the complete future is required to be Send.
pub unsafe fn spawn_static_send<F, Args, Fut>(
    descriptor: &'static StaticTaskDescriptor,
    spawner: SendSpawner,
    _constructor: F,
    future: impl FnOnce() -> Fut,
) -> bool
where
    F: TaskFn<Args, Fut = Fut>,
    Fut: Future + Send + 'static,
{
    unsafe { initialize::<Fut>(descriptor, spawner.executor, future) }
}

unsafe fn initialize<Fut: Future + 'static>(
    descriptor: &'static StaticTaskDescriptor,
    executor: &'static super::SyncExecutor,
    future: impl FnOnce() -> Fut,
) -> bool {
    assert!(
        executor.worker_core == Some(descriptor.home),
        "wrong initial task core"
    );
    if !static_scheduler::initialize_static(descriptor) {
        return false;
    }
    let storage = unsafe { &*descriptor.storage.cast::<StaticTaskStorage<Fut>>() };
    unsafe { storage.future.write_in_place(future) };
    static_scheduler::activate_static(executor, descriptor);
    true
}
