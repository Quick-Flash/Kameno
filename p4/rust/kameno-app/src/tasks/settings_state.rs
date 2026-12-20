/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Owned snapshots with serialized asynchronous writers.
use core::cell::UnsafeCell;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::mutex::{Mutex, MutexGuard};

/// A value behind a critical section (cross-core on the RP2350) that readers
/// borrow briefly and one serialized writer replaces whole.
///
/// This is an `UnsafeCell` rather than a `RefCell` so `read` has no borrow
/// check that could panic. The aliasing rule the `RefCell` enforced at run time
/// holds by construction: the value is only touched inside a critical section,
/// `read`'s closure gets a shared reference that cannot outlive it, and the only
/// writer is [`Mutation::replace`], which needs the writer lock. A `read` closure
/// that called `replace` would alias, so closures passed to `read` must only
/// project fields out of the value (every caller does).
pub struct SettingsState<T> {
    value: critical_section::Mutex<UnsafeCell<T>>,
    writer: Mutex<CriticalSectionRawMutex, ()>,
}
impl<T> SettingsState<T> {
    pub const fn new(value: T) -> Self {
        Self {
            value: critical_section::Mutex::new(UnsafeCell::new(value)),
            writer: Mutex::new(()),
        }
    }
    pub fn read<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        critical_section::with(|cs| {
            // SAFETY: inside the critical section nothing else can access the
            // cell, and the only writer (`Mutation::replace`) is not called by
            // projection closures (see the type's doc comment).
            read(unsafe { &*self.value.borrow(cs).get() })
        })
    }
    pub async fn lock(&self) -> Mutation<'_, T> {
        Mutation {
            state: self,
            _guard: self.writer.lock().await,
        }
    }
}
pub struct Mutation<'a, T> {
    state: &'a SettingsState<T>,
    _guard: MutexGuard<'a, CriticalSectionRawMutex, ()>,
}
impl<T> Mutation<'_, T> {
    pub fn replace(&self, value: T) {
        critical_section::with(|cs| {
            // SAFETY: inside the critical section, and no `read` closure is
            // running (they only project fields; see the type's doc comment).
            unsafe { *self.state.value.borrow(cs).get() = value };
        });
    }
}

/// Counts accepted writes until completion, including a dequeued in-flight write.
pub struct WriteQueue<T, const N: usize> {
    queue: embassy_sync::channel::Channel<CriticalSectionRawMutex, T, N>,
    pending: core::sync::atomic::AtomicUsize,
    failed: core::sync::atomic::AtomicBool,
}
impl<T, const N: usize> WriteQueue<T, N> {
    pub const fn new() -> Self {
        Self {
            queue: embassy_sync::channel::Channel::new(),
            pending: core::sync::atomic::AtomicUsize::new(0),
            failed: core::sync::atomic::AtomicBool::new(false),
        }
    }
    pub fn try_send(&self, value: T) -> Result<(), embassy_sync::channel::TrySendError<T>> {
        critical_section::with(|_| {
            self.queue.try_send(value)?;
            self.pending
                .fetch_add(1, core::sync::atomic::Ordering::Release);
            Ok(())
        })
    }
    pub fn try_send_batch(&self, values: heapless::Vec<T, N>) -> Result<(), ()> {
        critical_section::with(|_| {
            if self.queue.len() + values.len() > N {
                return Err(());
            }
            for value in values {
                self.try_send(value).map_err(|_| ())?;
            }
            Ok(())
        })
    }
    pub async fn receive(&self) -> T {
        self.queue.receive().await
    }
    pub fn complete(&self, success: bool) {
        if !success {
            self.failed
                .store(true, core::sync::atomic::Ordering::Release);
        }
        self.pending
            .fetch_sub(1, core::sync::atomic::Ordering::Release);
    }
    pub fn len(&self) -> usize {
        self.queue.len()
    }
    pub fn pending(&self) -> usize {
        self.pending.load(core::sync::atomic::Ordering::Acquire)
    }
    pub fn failed(&self) -> bool {
        self.failed.load(core::sync::atomic::Ordering::Acquire)
    }
}
