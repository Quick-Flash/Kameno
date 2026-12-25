/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::future::{Future, poll_fn};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Poll, Waker};

use embassy_executor::raw::{Executor, TaskStorage, release_boot_pin, smp_executor_stats};

#[unsafe(export_name = "__pender")]
fn pender(context: *mut ()) {
    // Every test executor owns a leaked atomic counter as its context.
    unsafe { &*context.cast::<AtomicUsize>() }.fetch_add(1, Ordering::Relaxed);
}

fn executor(core: Option<u8>) -> (&'static Executor, &'static AtomicUsize) {
    let pends = Box::leak(Box::new(AtomicUsize::new(0)));
    let context = std::ptr::from_mut(pends).cast();
    let executor = match core {
        Some(core) => Executor::new_for_core(context, core),
        None => Executor::new(context),
    };
    (Box::leak(Box::new(executor)), pends)
}

fn spawn(executor: &'static Executor, future: impl Future<Output = ()> + 'static) {
    let storage = Box::leak(Box::new(TaskStorage::new()));
    executor
        .spawner()
        .spawn(storage.spawn(move || future).unwrap());
}

// One scenario owns the process-wide worker registry. Affine executors can
// coexist with both workers, retain released tasks, and never steal from them.
/// As a worker's loop does: `poll` returns after each round of work.
unsafe fn run_until_idle(worker: &'static Executor) {
    while !unsafe { worker.poll() } {}
}

#[test]
fn affine_executors_are_isolated_from_smp_workers() {
    let (worker0, _) = executor(Some(0));
    let (worker1, _) = executor(Some(1));
    let (medium, pends) = executor(None);
    let (high, _) = executor(None);
    unsafe {
        run_until_idle(worker1); // Reverse startup order remains valid.
        run_until_idle(worker0);
        medium.poll();
        high.poll();
    }

    let irq_polls = Arc::new(AtomicUsize::new(0));
    let count = irq_polls.clone();
    spawn(medium, async move {
        unsafe { release_boot_pin().await };
        poll_fn(|cx| {
            count.fetch_add(1, Ordering::Relaxed);
            cx.waker().wake_by_ref();
            cx.waker().wake_by_ref();
            Poll::<()>::Pending
        })
        .await;
    });
    assert_eq!(pends.load(Ordering::Relaxed), 1);
    unsafe { medium.poll() };
    assert_eq!(irq_polls.load(Ordering::Relaxed), 1);
    assert_eq!(pends.load(Ordering::Relaxed), 2);
    unsafe {
        run_until_idle(worker0);
        run_until_idle(worker1);
        high.poll();
    }
    assert_eq!(irq_polls.load(Ordering::Relaxed), 1);
    unsafe { medium.poll() };
    assert_eq!(irq_polls.load(Ordering::Relaxed), 2);
    assert_eq!(pends.load(Ordering::Relaxed), 3);

    let worker_polls = Arc::new(AtomicUsize::new(0));
    let wake = Arc::new(Mutex::new(None::<Waker>));
    let count = worker_polls.clone();
    let saved = wake.clone();
    spawn(worker0, async move {
        unsafe { release_boot_pin().await };
        poll_fn(|cx| {
            count.fetch_add(1, Ordering::Relaxed);
            *saved.lock().unwrap() = Some(cx.waker().clone());
            Poll::<()>::Pending
        })
        .await;
    });
    unsafe { run_until_idle(worker0) };
    assert_eq!(worker_polls.load(Ordering::Relaxed), 1);

    let count = worker_polls.clone();
    spawn(worker0, async move {
        // Worker0 is now busy. Keep worker1 non-idle so wake placement
        // leaves queued work behind worker0's current poll.
        spawn(worker1, async {});
        wake.lock().unwrap().as_ref().unwrap().wake_by_ref();
        unsafe { high.poll() };
        assert_eq!(count.load(Ordering::Relaxed), 1);
        // A real peer worker can still steal that exact queued task.
        unsafe { run_until_idle(worker1) };
        assert_eq!(count.load(Ordering::Relaxed), 2);
    });
    unsafe { run_until_idle(worker0) };
    assert_eq!(smp_executor_stats(1).tasks_stolen, 1);
    assert_eq!(smp_executor_stats(1).migrations_in, 1);
    assert_eq!(irq_polls.load(Ordering::Relaxed), 2);

    // Both tasks are already queued before worker0 detaches its ready batch.
    // Long poll must not hide the second task from worker1.
    let rescued = Arc::new(AtomicUsize::new(0));
    let short_wake = Arc::new(Mutex::new(None::<Waker>));
    let count = rescued.clone();
    let saved = short_wake.clone();
    spawn(worker0, async move {
        unsafe { release_boot_pin().await };
        poll_fn(|cx| {
            count.fetch_add(1, Ordering::Relaxed);
            *saved.lock().unwrap() = Some(cx.waker().clone());
            Poll::<()>::Pending
        }).await;
    });
    let long_wake = Arc::new(Mutex::new(None::<Waker>));
    let saved = long_wake.clone();
    let count = rescued.clone();
    spawn(worker0, async move {
        unsafe { release_boot_pin().await };
        let mut first = true;
        poll_fn(|cx| {
            if first {
                first = false;
                *saved.lock().unwrap() = Some(cx.waker().clone());
            } else {
                unsafe { high.poll() };
                assert_eq!(count.load(Ordering::Relaxed), 1, "affine executor stole worker task");
                unsafe { run_until_idle(worker1) };
                assert_eq!(count.load(Ordering::Relaxed), 2,
                    "ready task stranded in peer's detached batch");
            }
            Poll::<()>::Pending
        }).await;
    });
    unsafe { run_until_idle(worker0) };
    assert_eq!(rescued.load(Ordering::Relaxed), 1);
    // Keep wake placement on worker0 so this tests stealing, not placement.
    spawn(worker1, async {});
    // TransferStack is LIFO: queue long last so it executes first.
    short_wake.lock().unwrap().as_ref().unwrap().wake_by_ref();
    long_wake.lock().unwrap().as_ref().unwrap().wake_by_ref();
    unsafe { run_until_idle(worker0) };
    assert_eq!(rescued.load(Ordering::Relaxed), 2);
    assert_eq!(smp_executor_stats(1).tasks_stolen, 2);


    // A task that is always ready doesn't keep the worker from its loop.
    spawn(worker0, poll_fn(|cx| {
        cx.waker().wake_by_ref();
        Poll::<()>::Pending
    }));
    assert!(!unsafe { worker0.poll() });
    assert!(!unsafe { worker0.poll() });
}
