/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Actual executor/future tests. One scenario owns the process-wide registry;
//! two OS threads are the physical workers, with latched condition-variable pends.

use std::cell::{Cell, RefCell};
use std::future::{Future, poll_fn};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::task::{Poll, Waker};
use std::time::Duration;

use embassy_executor::raw::{Executor, TaskStorage, release_boot_pin};
use embassy_executor::{SendSpawner, Spawner};

const TIMEOUT: Duration = Duration::from_secs(10);
thread_local! { static CORE: Cell<u8> = const { Cell::new(255) }; }
static STOP: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Event {
    pending: Mutex<bool>,
    changed: Condvar,
}

impl Event {
    fn pend(&self) {
        *self.pending.lock().unwrap() = true;
        self.changed.notify_one();
    }

    fn wait(&self) {
        let pending = self.pending.lock().unwrap();
        let (mut pending, result) = self
            .changed
            .wait_timeout_while(pending, TIMEOUT, |pending| {
                !*pending && !STOP.load(Ordering::Acquire)
            })
            .unwrap();
        assert!(!result.timed_out(), "worker lost its wake notification");
        *pending = false;
    }
}

#[unsafe(export_name = "__pender")]
fn pender(context: *mut ()) {
    unsafe { &*context.cast::<Event>() }.pend();
}

fn spawn(spawner: SendSpawner, slot: usize, future: impl Future<Output = ()> + Send + 'static) {
    spawn_bound(spawner, slot, true, future);
}

fn spawn_bound(
    spawner: SendSpawner,
    slot: usize,
    migratable: bool,
    future: impl Future<Output = ()> + Send + 'static,
) {
    let storage = Box::leak(Box::new(TaskStorage::new()));
    let mut token = storage.spawn(move || future).unwrap();
    token.set_static_slot(slot, migratable);
    spawner.spawn(token);
}

fn spawn_local(spawner: Spawner, slot: usize, future: impl Future<Output = ()> + 'static) {
    let storage = Box::leak(Box::new(TaskStorage::new()));
    let mut token = storage.spawn(move || future).unwrap();
    token.set_static_slot(slot, false);
    spawner.spawn(token);
}

fn worker(
    core: u8,
    event: &'static Event,
    ready: mpsc::Sender<(u8, SendSpawner)>,
    pinned: mpsc::Sender<(u8, Waker)>,
    boot_polls: Arc<AtomicUsize>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        CORE.set(core);
        let executor = Box::leak(Box::new(Executor::new_for_core(
            std::ptr::from_ref(event).cast_mut().cast(),
            core,
        )));
        unsafe { executor.poll() };
        if core == 0 {
            // A genuinely !Send future must remain on its initial worker.
            let local = Rc::new(RefCell::new(0));
            spawn_local(executor.spawner(), 0, async move {
                poll_fn(|cx| {
                    *local.borrow_mut() += 1;
                    pinned.send((CORE.get(), cx.waker().clone())).unwrap();
                    Poll::<()>::Pending
                })
                .await;
            });
            // Embassy main has no manifest token yet; preserve this legacy path.
            let storage = Box::leak(Box::new(TaskStorage::new()));
            executor.spawner().spawn(
                storage
                    .spawn(move || async move {
                        boot_polls.fetch_add(1, Ordering::Relaxed);
                    })
                    .unwrap(),
            );
        }
        ready.send((core, executor.spawner().make_send())).unwrap();
        while !STOP.load(Ordering::Acquire) {
            executor.clear_idle();
            if unsafe { executor.poll() } && !STOP.load(Ordering::Acquire) {
                event.wait();
            }
        }
    })
}

#[test]
fn packed_workers_handle_real_concurrent_wakes_and_preserve_affinity() {
    let events: [&'static Event; 2] = [
        Box::leak(Box::new(Event::default())),
        Box::leak(Box::new(Event::default())),
    ];
    let (ready_tx, ready_rx) = mpsc::channel();
    let (pinned_tx, pinned_rx) = mpsc::channel();
    let boot = Arc::new(AtomicUsize::new(0));
    // Reverse worker startup must remain supported.
    let worker1 = worker(
        1,
        events[1],
        ready_tx.clone(),
        pinned_tx.clone(),
        boot.clone(),
    );
    let (core, spawner1) = ready_rx.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(core, 1);
    let worker0 = worker(0, events[0], ready_tx, pinned_tx, boot.clone());
    let (core, spawner0) = ready_rx.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(core, 0);
    let (core, pinned_waker) = pinned_rx.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(core, 0);

    // Duplicate/self wakes coalesce; retained wakers cannot poll a retired future.
    let (saved_tx, saved_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    let polls = Arc::new(AtomicUsize::new(0));
    let observed = polls.clone();
    spawn(spawner0, 1, async move {
        unsafe { release_boot_pin().await };
        poll_fn(|cx| {
            let poll = observed.fetch_add(1, Ordering::Relaxed);
            if poll == 0 {
                saved_tx.send(cx.waker().clone()).unwrap();
                cx.waker().wake_by_ref();
                cx.waker().wake_by_ref();
                Poll::Pending
            } else {
                assert_eq!(poll, 1);
                done_tx.send(()).unwrap();
                Poll::Ready(())
            }
        })
        .await;
    });
    let retired = saved_rx.recv_timeout(TIMEOUT).unwrap();
    done_rx.recv_timeout(TIMEOUT).unwrap();

    // Prime a movable task on core 0, then wake it while core 0 is blocked.
    let (rescue_tx, rescue_rx) = mpsc::channel();
    let (rescued_tx, rescued_rx) = mpsc::channel();
    spawn(spawner0, 3, async move {
        unsafe { release_boot_pin().await };
        let mut first = true;
        poll_fn(|cx| {
            if first {
                first = false;
                rescue_tx.send(cx.waker().clone()).unwrap();
                Poll::Pending
            } else {
                rescued_tx.send(CORE.get()).unwrap();
                Poll::Ready(())
            }
        })
        .await;
    });
    let rescue = rescue_rx.recv_timeout(TIMEOUT).unwrap();
    let (blocked_tx, blocked_rx) = mpsc::channel();
    let (unblock_tx, unblock_rx) = mpsc::channel();
    let (finished_tx, finished_rx) = mpsc::channel();
    spawn(spawner0, 2, async move {
        unsafe { release_boot_pin().await };
        let mut first = true;
        poll_fn(move |cx| {
            if first {
                first = false;
                blocked_tx.send((CORE.get(), cx.waker().clone())).unwrap();
                unblock_rx.recv_timeout(TIMEOUT).unwrap();
                Poll::Pending
            } else {
                finished_tx.send(()).unwrap();
                Poll::Ready(())
            }
        })
        .await;
    });
    let (core, blocked) = blocked_rx.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(core, 0);
    for _ in 0..100 {
        blocked.wake_by_ref();
        retired.wake_by_ref();
        pinned_waker.wake_by_ref();
    }
    rescue.wake_by_ref();
    assert_eq!(rescued_rx.recv_timeout(TIMEOUT).unwrap(), 1);
    unblock_tx.send(()).unwrap();
    finished_rx.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(pinned_rx.recv_timeout(TIMEOUT).unwrap().0, 0);

    // A dormant permanent slot can activate after both workers have started.
    let (late_tx, late_rx) = mpsc::channel();
    spawn(
        spawner1,
        4,
        async move { late_tx.send(CORE.get()).unwrap() },
    );
    assert_eq!(late_rx.recv_timeout(TIMEOUT).unwrap(), 1);

    // Thousands of real competing wakes while an exclusive mutable future is
    // polled. A self-wake keeps progress independent of external coalescing.
    let active = Arc::new(AtomicUsize::new(0));
    let concurrent = active.clone();
    let (stress_wake_tx, stress_wake_rx) = mpsc::channel();
    let (stress_done_tx, stress_done_rx) = mpsc::channel();
    spawn(spawner0, 5, async move {
        unsafe { release_boot_pin().await };
        let count = Cell::new(0);
        poll_fn(move |cx| {
            assert_eq!(concurrent.fetch_add(1, Ordering::AcqRel), 0);
            let next = count.get() + 1;
            count.set(next);
            if next == 1 {
                stress_wake_tx.send(cx.waker().clone()).unwrap();
            }
            cx.waker().wake_by_ref();
            std::thread::yield_now();
            assert_eq!(concurrent.fetch_sub(1, Ordering::AcqRel), 1);
            if next == 5_000 {
                stress_done_tx.send(()).unwrap();
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
    });
    let wake = stress_wake_rx.recv_timeout(TIMEOUT).unwrap();
    let wakers: Vec<_> = (0..2)
        .map(|_| {
            let wake = wake.clone();
            std::thread::spawn(move || {
                for _ in 0..10_000 {
                    wake.wake_by_ref();
                }
            })
        })
        .collect();
    for waker in wakers {
        waker.join().unwrap();
    }
    stress_done_rx.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(active.load(Ordering::Acquire), 0);

    // With core 1 blocked, a perpetually self-waking task on core 0 must not
    // starve another task. This exercises the per-worker rotating cursor.
    // An explicitly affine Send task cannot opt into migration accidentally.
    let (fixed_wake_tx, fixed_wake_rx) = mpsc::channel();
    let (fixed_done_tx, fixed_done_rx) = mpsc::channel();
    spawn_bound(spawner1, 12, false, async move {
        unsafe { release_boot_pin().await };
        let mut first = true;
        poll_fn(move |cx| {
            assert_eq!(CORE.get(), 1);
            if first {
                first = false;
                fixed_wake_tx.send(cx.waker().clone()).unwrap();
                Poll::Pending
            } else {
                fixed_done_tx.send(()).unwrap();
                Poll::Ready(())
            }
        })
        .await;
    });
    let fixed_wake = fixed_wake_rx.recv_timeout(TIMEOUT).unwrap();
    let (hold_tx, hold_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (released_tx, released_rx) = mpsc::channel();
    spawn(spawner1, 10, async move {
        hold_tx.send(()).unwrap();
        release_rx.recv_timeout(TIMEOUT).unwrap();
        released_tx.send(()).unwrap();
    });
    hold_rx.recv_timeout(TIMEOUT).unwrap();
    fixed_wake.wake_by_ref();
    let flood_stop = Arc::new(AtomicBool::new(false));
    let stop = flood_stop.clone();
    let (flood_started_tx, flood_started_rx) = mpsc::channel();
    let (flood_done_tx, flood_done_rx) = mpsc::channel();
    spawn(spawner0, 8, async move {
        let mut first = true;
        poll_fn(move |cx| {
            if first {
                first = false;
                flood_started_tx.send(()).unwrap();
            }
            if stop.load(Ordering::Acquire) {
                flood_done_tx.send(()).unwrap();
                Poll::Ready(())
            } else {
                cx.waker().wake_by_ref();
                Poll::Pending
            }
        })
        .await;
    });
    flood_started_rx.recv_timeout(TIMEOUT).unwrap();
    let (fair_tx, fair_rx) = mpsc::channel();
    spawn(
        spawner0,
        9,
        async move { fair_tx.send(CORE.get()).unwrap() },
    );
    assert_eq!(fair_rx.recv_timeout(TIMEOUT).unwrap(), 0);
    flood_stop.store(true, Ordering::Release);
    flood_done_rx.recv_timeout(TIMEOUT).unwrap();
    release_tx.send(()).unwrap();
    released_rx.recv_timeout(TIMEOUT).unwrap();
    fixed_done_rx.recv_timeout(TIMEOUT).unwrap();

    // Affine IRQ-style executors ignore assigned static slots and process only
    // one private ready batch per call, even for repeated self-wakes.
    let irq_event = Box::leak(Box::new(Event::default()));
    let irq = Box::leak(Box::new(Executor::new(
        std::ptr::from_mut(irq_event).cast(),
    )));
    let irq_polls = Arc::new(AtomicUsize::new(0));
    let count = irq_polls.clone();
    // Reuse a worker's numeric ID to check pointer identity, not just an empty
    // table entry, keeps the private IRQ task out of packed state.
    spawn_local(irq.spawner(), 0, async move {
        unsafe { release_boot_pin().await };
        poll_fn(|cx| {
            count.fetch_add(1, Ordering::Relaxed);
            cx.waker().wake_by_ref();
            Poll::<()>::Pending
        })
        .await;
    });
    assert!(!unsafe { irq.poll() });
    assert_eq!(irq_polls.load(Ordering::Relaxed), 1);
    assert!(!unsafe { irq.poll() });
    assert_eq!(irq_polls.load(Ordering::Relaxed), 2);

    // Markers on both cores establish that retained wakes have had a scheduling
    // opportunity without reviving the completed task.
    let (marker_tx, marker_rx) = mpsc::channel();
    for (slot, spawner) in [(6, spawner0), (7, spawner1)] {
        let marker = marker_tx.clone();
        spawn(spawner, slot, async move { marker.send(()).unwrap() });
    }
    marker_rx.recv_timeout(TIMEOUT).unwrap();
    marker_rx.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(polls.load(Ordering::Relaxed), 2);
    assert_eq!(boot.load(Ordering::Relaxed), 1);
    STOP.store(true, Ordering::Release);
    for event in events {
        event.pend();
    }
    worker0.join().unwrap();
    worker1.join().unwrap();
}
