/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Owned snapshots with serialized asynchronous writers.
use core::cell::RefCell;
use embassy_sync::blocking_mutex::{Mutex as BlockingMutex, raw::CriticalSectionRawMutex};
use embassy_sync::mutex::{Mutex, MutexGuard};

pub struct SettingsState<T> {
    value: BlockingMutex<CriticalSectionRawMutex, RefCell<T>>,
    writer: Mutex<CriticalSectionRawMutex, ()>,
}
impl<T> SettingsState<T> {
    pub const fn new(value: T) -> Self {
        Self {
            value: BlockingMutex::new(RefCell::new(value)),
            writer: Mutex::new(()),
        }
    }
    pub fn read<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        self.value.lock(|value| read(&value.borrow()))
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
        self.state.value.lock(|cell| *cell.borrow_mut() = value);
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
