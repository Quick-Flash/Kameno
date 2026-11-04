/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A one-shot affine startup future on its worker's temporary stack frame.
//! Identity, metadata, and timer storage outlive that frame and all its wakers.

use super::{
    Executor, StaticTaskDescriptor, static_scheduler, static_task::StaticTaskControl,
    util::UninitCell, waker,
};
use crate::_export::TaskFn;
use core::{
    cell::UnsafeCell,
    future::Future,
    marker::PhantomData,
    pin::Pin,
    ptr,
    sync::atomic::{AtomicBool, Ordering},
    task::{Context, Poll},
};

#[repr(C)]
/// Permanent control storage for one affine, temporary startup future.
pub struct StaticStartupStorage {
    control: StaticTaskControl,
    future: UnsafeCell<*mut ()>,
    complete: AtomicBool,
}

// SAFETY: only the declared affine worker accesses `future`. Other contexts
// access the synchronized permanent control record through ordinary TaskRef APIs.
unsafe impl Sync for StaticStartupStorage {}

impl StaticStartupStorage {
    /// Create an uninitialized one-shot startup identity.
    pub const fn new() -> Self {
        Self {
            control: StaticTaskControl::new(),
            future: UnsafeCell::new(ptr::null_mut()),
            complete: AtomicBool::new(false),
        }
    }

    /// Bind permanent control storage to a temporary future of the exact type.
    ///
    /// # Safety
    /// This storage must belong exclusively to one manifest slot. Activation
    /// must use run_static_startup with this same future constructor.
    pub const unsafe fn descriptor<F, Args, Fut>(
        &'static self,
        _: F,
        slot: u8,
        home: u8,
    ) -> StaticTaskDescriptor
    where
        F: TaskFn<Args, Fut = Fut>,
        Fut: Future<Output = ()> + 'static,
    {
        // repr(C) keeps the common control at offset zero for TaskRef accessors.
        unsafe {
            StaticTaskDescriptor::new((self as *const Self).cast(), poll::<Fut>, slot, home, false)
        }
    }
}

impl Default for StaticStartupStorage {
    fn default() -> Self {
        Self::new()
    }
}

unsafe fn poll<F: Future<Output = ()> + 'static>(
    descriptor: &'static StaticTaskDescriptor,
) -> bool {
    // Use the original allocation pointer, rather than widening a reference
    // borrowed from its control field back into a reference to the full record.
    let storage = unsafe { &*descriptor.storage.cast::<StaticStartupStorage>() };
    let waker = unsafe { waker::from_task(descriptor.task_ref()) };
    let mut cx = Context::from_waker(&waker);
    // LIVE and exclusive RUNNING ownership protect this pointer. This task is
    // permanently affine; the surrounding stack frame cannot return mid-poll.
    let pointer = unsafe { (*storage.future.get()).cast::<F>() };
    let ready = matches!(
        unsafe { Pin::new_unchecked(&mut *pointer) }.poll(&mut cx),
        Poll::Ready(())
    );
    if ready {
        static_scheduler::retire(descriptor.task_ref());
        // Relinquish destruction ownership before Drop, including if it unwinds.
        unsafe {
            *storage.future.get() = ptr::null_mut();
            ptr::drop_in_place(pointer);
        }
        storage.complete.store(true, Ordering::Release);
    }
    core::mem::forget(waker);
    ready
}

struct Scope<F> {
    descriptor: &'static StaticTaskDescriptor,
    storage: &'static StaticStartupStorage,
    future: PhantomData<F>,
}

impl<F> Drop for Scope<F> {
    fn drop(&mut self) {
        static_scheduler::retire(self.descriptor.task_ref());
        // Also close the lifetime on a host unwind from poll/wait. No other
        // worker can own this affine future, and no poll remains on this stack.
        let pointer = unsafe {
            self.storage
                .future
                .get()
                .replace(ptr::null_mut())
                .cast::<F>()
        };
        if !pointer.is_null() {
            unsafe { ptr::drop_in_place(pointer) };
        }
        static_scheduler::finish(usize::from(self.descriptor.slot), true);
    }
}

/// Run startup alongside normal worker tasks, then return its future's stack.
///
/// # Safety
/// The descriptor must be built by StaticStartupStorage::descriptor using
/// exactly `constructor`. Call on the executor's physical worker, before its
/// outer run loop starts; polling must not be reentrant. `wait` must preserve
/// pending notifications between the last readiness check and sleep.
#[inline(never)]
pub unsafe fn run_static_startup<F, Args, Fut>(
    descriptor: &'static StaticTaskDescriptor,
    executor: &'static Executor,
    _constructor: F,
    future: impl FnOnce() -> Fut,
    mut wait: impl FnMut(),
) -> bool
where
    F: TaskFn<Args, Fut = Fut>,
    Fut: Future<Output = ()> + 'static,
{
    assert!(
        !descriptor.migratable && executor.inner.worker_core == Some(descriptor.home),
        "wrong startup worker"
    );
    if !static_scheduler::initialize_static(descriptor) {
        return false;
    }
    let storage = unsafe { &*descriptor.storage.cast::<StaticStartupStorage>() };
    let buffer = core::pin::pin!(UninitCell::<Fut>::uninit());
    unsafe {
        buffer.write_in_place(future);
    }
    let _scope = Scope::<Fut> {
        descriptor,
        storage,
        future: PhantomData,
    };
    unsafe {
        *storage.future.get() = buffer.as_mut_ptr().cast();
    }
    static_scheduler::activate_static(&executor.inner, descriptor);
    while !storage.complete.load(Ordering::Acquire) {
        if unsafe { executor.poll() } && !storage.complete.load(Ordering::Acquire) {
            wait();
            executor.clear_idle();
        }
    }
    // Scope retires/cancels before `buffer` goes out of scope. Stale timer and
    // retained wakers continue to refer to the permanent control, never `buffer`.
    true
}
