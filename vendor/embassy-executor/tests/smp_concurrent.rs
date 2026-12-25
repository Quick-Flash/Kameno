/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::future::{Future, poll_fn};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::task::{Poll, Waker};
use std::time::Duration;

use embassy_executor::raw::{Executor, TaskStorage, release_boot_pin, smp_executor_stats};

const TASKS: usize = 8;
const TIMEOUT: Duration = Duration::from_secs(5);

#[unsafe(export_name = "__pender")]
fn pender(_: *mut ()) {}

fn spawn(executor: &'static Executor, future: impl Future<Output = ()> + Send + 'static) {
    let storage = Box::leak(Box::new(TaskStorage::new()));
    executor.spawner().spawn(storage.spawn(move || future).unwrap());
}

/// As a worker's loop does: `poll` returns after each round of work.
unsafe fn run_until_idle(worker: &'static Executor) {
    while !unsafe { worker.poll() } {}
}

// Separate process owns its worker registry. Each executor is constructed and
// polled only on its own thread. Only Send futures migrate between workers.
#[test]
fn peer_rescues_prequeued_batch_while_owner_is_blocked() {
    let (wakes_tx, wakes_rx) = mpsc::channel::<(usize, Waker)>();
    let (go0_tx, go0_rx) = mpsc::channel();
    let (go1_tx, go1_rx) = mpsc::channel();
    let (ready_tx, ready_rx) = mpsc::channel();
    let (started_tx, started_rx) = mpsc::channel();
    let (rescue_tx, rescue_rx) = mpsc::channel();
    let counts = Arc::new([const { AtomicUsize::new(0) }; TASKS]);
    let completed = Arc::new(AtomicUsize::new(0));
    let observed = counts.clone();
    let worker0 = std::thread::spawn(move || {
        let executor = Box::leak(Box::new(Executor::new_for_core(std::ptr::null_mut(), 0)));
        unsafe { run_until_idle(executor) };
        for index in 0..TASKS {
            let wakes = wakes_tx.clone();
            let counts = observed.clone();
            let completed = completed.clone();
            let rescued = rescue_tx.clone();
            spawn(executor, async move {
                // SAFETY: spawn() requires complete future to be Send.
                unsafe { release_boot_pin().await };
                let mut first = true;
                poll_fn(move |cx| {
                    if first {
                        first = false;
                        wakes.send((index, cx.waker().clone())).unwrap();
                        return Poll::Pending;
                    }
                    assert_eq!(counts[index].fetch_add(1, Ordering::SeqCst), 0);
                    if completed.fetch_add(1, Ordering::SeqCst) + 1 == TASKS {
                        rescued.send(()).unwrap();
                    }
                    Poll::Ready(())
                }).await;
            });
        }
        spawn(executor, async move {
            unsafe { release_boot_pin().await };
            let mut first = true;
            poll_fn(move |cx| {
                if first {
                    first = false;
                    wakes_tx.send((TASKS, cx.waker().clone())).unwrap();
                    return Poll::Pending;
                }
                started_tx.send(()).unwrap();
                rescue_rx.recv_timeout(TIMEOUT)
                    .expect("peer could not rescue already-queued tasks during long poll");
                Poll::Ready(())
            }).await;
        });
        unsafe { run_until_idle(executor) };
        go0_rx.recv_timeout(TIMEOUT).unwrap();
        unsafe { run_until_idle(executor) };
    });
    let worker1 = std::thread::spawn(move || {
        let executor = Box::leak(Box::new(Executor::new_for_core(std::ptr::null_mut(), 1)));
        unsafe { run_until_idle(executor) };
        // Disable idle-aware placement while main queues work on worker0.
        executor.clear_idle();
        ready_tx.send(()).unwrap();
        go1_rx.recv_timeout(TIMEOUT).unwrap();
        unsafe { run_until_idle(executor) };
        smp_executor_stats(1).tasks_stolen
    });

    let mut wakes: Vec<Option<Waker>> = (0..=TASKS).map(|_| None).collect();
    for _ in 0..=TASKS {
        let (index, waker) = wakes_rx.recv_timeout(TIMEOUT).unwrap();
        wakes[index] = Some(waker);
    }
    ready_rx.recv_timeout(TIMEOUT).unwrap();
    // LIFO queues blocker last, ahead of every short task. Duplicate wakes
    // must not create duplicate intrusive links or concurrent poll owners.
    for waker in wakes.into_iter().flatten() {
        waker.wake_by_ref();
        waker.wake_by_ref();
    }
    go0_tx.send(()).unwrap();
    started_rx.recv_timeout(TIMEOUT).unwrap();
    go1_tx.send(()).unwrap();
    worker0.join().unwrap();
    assert_eq!(worker1.join().unwrap(), TASKS as u32);
    for count in counts.iter() {
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }
}
