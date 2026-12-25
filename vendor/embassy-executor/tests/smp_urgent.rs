/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::future::{Future, poll_fn};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Poll, Waker};

use embassy_executor::raw::{Executor, TaskStorage, make_urgent, release_boot_pin};

#[unsafe(export_name = "__pender")]
fn pender(_: *mut ()) {}

fn spawn(executor: &'static Executor, future: impl Future<Output = ()> + Send + 'static) {
    let storage = Box::leak(Box::new(TaskStorage::new()));
    executor.spawner().spawn(storage.spawn(move || future).unwrap());
}

fn worker(core: u8) -> &'static Executor {
    Box::leak(Box::new(Executor::new_for_core(std::ptr::null_mut(), core)))
}

/// A task woken while the core it last ran on is busy (here: never polled
/// again) runs on the other within one round, though that one always has
/// work, and that work goes on.
#[test]
fn a_busy_peer_runs_an_urgent_task_next() {
    let (home, peer) = (worker(0), worker(1));
    let runs = Arc::new(AtomicUsize::new(0));
    let work = Arc::new(AtomicUsize::new(0));
    let wake: Arc<Mutex<Option<Waker>>> = Arc::default();

    let (count, waker) = (runs.clone(), wake.clone());
    spawn(home, async move {
        // SAFETY: `spawn` requires the whole future to be `Send`.
        unsafe { release_boot_pin().await };
        make_urgent().await;
        poll_fn(|cx| {
            count.fetch_add(1, Ordering::SeqCst);
            *waker.lock().unwrap() = Some(cx.waker().clone());
            Poll::<()>::Pending
        })
        .await;
    });
    while !unsafe { home.poll() } {}
    home.clear_idle();
    assert_eq!(runs.load(Ordering::SeqCst), 1);

    for _ in 0..3 {
        let work = work.clone();
        spawn(peer, async move {
            // SAFETY: as above.
            unsafe { release_boot_pin().await };
            poll_fn(|cx| {
                work.fetch_add(1, Ordering::SeqCst);
                cx.waker().wake_by_ref();
                Poll::<()>::Pending
            })
            .await;
        });
    }
    for _ in 0..4 {
        assert!(!unsafe { peer.poll() });
    }

    for round in 2..10 {
        let before = work.load(Ordering::SeqCst);
        wake.lock().unwrap().as_ref().unwrap().wake_by_ref();
        assert!(!unsafe { peer.poll() });
        assert_eq!(runs.load(Ordering::SeqCst), round);
        assert!(work.load(Ordering::SeqCst) > before);
    }
}
