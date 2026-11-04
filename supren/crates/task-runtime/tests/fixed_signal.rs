/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Fixed mailboxes across cancellation, migration, completion, and concurrent sends.

use std::{
    cell::Cell,
    future::{Future, poll_fn},
    pin::Pin,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    task::{Poll, Waker},
    time::Duration,
};
use task_runtime::{fixed_signal::FixedSignal, task_handle::TaskHandle};

pub type Job = Pin<Box<dyn Future<Output = ()> + Send>>;
const TIMEOUT: Duration = Duration::from_secs(10);
static STOP: AtomicBool = AtomicBool::new(false);
thread_local! { static CORE: Cell<u8> = const { Cell::new(255) }; }

async fn tracked(_handle: &'static TaskHandle, job: Job) {
    job.await;
}
async fn plain(job: Job) {
    job.await;
}

task_runtime::define_task_manifest! {
    mod app {
        cores: 2;
        tracked {
            Receiver => receiver { name: "RECEIVER", core: 0, policy: Movable, profiles: 1,
                task: crate::tracked, args: (job: crate::Job)
            }
        }
        services {
            Blocker => blocker { name: "BLOCKER", core: 0, policy: Affine, profiles: 1,
                task: crate::plain, arguments: plain, args: (job: crate::Job)
            }
            Park => park { name: "PARK", core: 0, policy: Affine, profiles: 1,
                task: crate::plain, arguments: plain, args: (job: crate::Job)
            }
            Marker => marker { name: "MARKER", core: 1, policy: Affine, profiles: 1,
                task: crate::plain, arguments: plain, args: (job: crate::Job)
            }
        }
        external {}
    }
}

static VALUES: FixedSignal<app::receiver::Recipient, u32> = FixedSignal::new();
static ALTERNATE: FixedSignal<app::receiver::Recipient, u32> = FixedSignal::new();
static BURST: FixedSignal<app::receiver::Recipient, u32> = FixedSignal::new();

#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_poll_start(_: u32) {}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_executor_idle(_: u32) {}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_task_new(_: u32, _: u32) {}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_task_end(_: u32, _: u32) {}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_task_ready_begin(_: u32, _: u32) {}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_task_exec_begin(_: u32, _: u32) {}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_task_exec_end(_: u32, _: u32) {}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_static_poll_start(core: u8, _: u32) {
    assert_eq!(core, CORE.get());
}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_static_idle(core: u8, _: u32) {
    assert_eq!(core, CORE.get());
}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_static_exec_begin(core: u8, _: u32, _: *const (), _: bool) {
    assert_eq!(core, CORE.get());
}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_static_exec_end(core: u8, _: u32, _: *const ()) {
    assert_eq!(core, CORE.get());
}

macro_rules! send {
    ($slot:ident, $spawner:expr, $job:expr, $handle:expr) => {{
        let job: Job = Box::pin($job);
        // SAFETY: exact generated descriptor/factory and a complete Send future.
        unsafe {
            embassy_executor::raw::spawn_static_send(
                &app::$slot::TASK,
                $spawner,
                app::$slot::future,
                move || $handle(job),
            )
        }
    }};
}

#[test]
fn fixed_recipient_signals_keep_latest_values_and_wakes_across_cores() {
    assert!(
        size_of::<FixedSignal<app::receiver::Recipient, u32>>()
            < size_of::<
                embassy_sync::signal::Signal<
                    embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex,
                    u32,
                >,
            >()
    );
    VALUES.signal(1);
    VALUES.signal(2); // before activation: latest value is retained
    let (ready_tx, ready_rx) = mpsc::channel();
    let (park_tx, park_rx) = mpsc::channel();
    let workers: Vec<_> = [0, 1]
        .into_iter()
        .map(|core| {
            let ready = ready_tx.clone();
            let parked = park_tx.clone();
            std::thread::spawn(move || {
                CORE.set(core);
                let executor = Box::leak(Box::new(embassy_executor::Executor::new_for_core(core)));
                executor.run_until(
                    |spawner| {
                        if core == 0 {
                            let job: Job = Box::pin(async move {
                                let mut sender = Some(parked);
                                poll_fn(|cx| {
                                    if let Some(sender) = sender.take() {
                                        sender.send(cx.waker().clone()).unwrap();
                                    }
                                    Poll::<()>::Pending
                                })
                                .await;
                            });
                            assert!(app::park::spawn(spawner, job));
                        }
                        ready.send((core, spawner.make_send())).unwrap();
                    },
                    || STOP.load(Ordering::Acquire),
                );
            })
        })
        .collect();
    let mut spawners = [None; 2];
    for _ in 0..2 {
        let (core, spawner) = ready_rx.recv_timeout(TIMEOUT).unwrap();
        spawners[core as usize] = Some(spawner);
    }
    let [spawner0, spawner1] = spawners.map(Option::unwrap);
    let park_waker: Waker = park_rx.recv_timeout(TIMEOUT).unwrap();
    let (cancel_tx, cancel_rx) = mpsc::channel();
    let (prepared_tx, prepared_rx) = mpsc::channel();
    let (ack_tx, ack_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    assert!(send!(
        receiver,
        spawner0,
        async move {
            assert_eq!(VALUES.wait().await, 2);
            unsafe { embassy_executor::raw::release_boot_pin().await };
            {
                let mut cancelled = std::pin::pin!(VALUES.wait());
                poll_fn(|cx| {
                    assert!(cancelled.as_mut().poll(cx).is_pending());
                    Poll::Ready(())
                })
                .await;
            }
            cancel_tx.send(()).unwrap();
            assert_eq!(ALTERNATE.wait().await, 9);
            assert_eq!(VALUES.wait().await, 3);
            prepared_tx.send(()).unwrap();
            let mut previous = 3;
            while previous < 2004 {
                let value = VALUES.wait().await;
                if value > previous {
                    previous = value;
                    ack_tx.send((value, CORE.get())).unwrap();
                }
            }
            loop {
                if BURST.wait().await == u32::MAX {
                    break;
                }
            }
            done_tx.send(()).unwrap();
        },
        |job| app::receiver::future(&app::receiver::HANDLE, job)
    ));
    cancel_rx.recv_timeout(TIMEOUT).unwrap();
    ALTERNATE.signal(9);
    VALUES.signal(3);
    prepared_rx.recv_timeout(TIMEOUT).unwrap();
    let (blocked_tx, blocked_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    assert!(send!(
        blocker,
        spawner0,
        async move {
            blocked_tx.send(()).unwrap();
            release_rx.recv_timeout(TIMEOUT).unwrap();
        },
        app::blocker::future
    ));
    blocked_rx.recv_timeout(TIMEOUT).unwrap();
    VALUES.signal(4);
    assert_eq!(ack_rx.recv_timeout(TIMEOUT).unwrap(), (4, 1));
    release_tx.send(()).unwrap();
    for sequence in 5..=2004 {
        VALUES.signal(sequence);
        VALUES.signal(sequence);
        assert_eq!(ack_rx.recv_timeout(TIMEOUT).unwrap().0, sequence);
    }
    let senders: Vec<_> = [0, 1]
        .into_iter()
        .map(|producer| {
            std::thread::spawn(move || {
                for sequence in 0..5000 {
                    BURST.signal(sequence + producer * 5000);
                }
            })
        })
        .collect();
    for sender in senders {
        sender.join().unwrap();
    }
    BURST.signal(u32::MAX);
    done_rx.recv_timeout(TIMEOUT).unwrap();
    VALUES.signal(123);
    ALTERNATE.signal(456);
    BURST.signal(789); // after completion
    assert_eq!(VALUES.try_take(), Some(123));
    VALUES.reset();
    assert_eq!(VALUES.try_take(), None);
    let (marker_tx, marker_rx) = mpsc::channel();
    assert!(send!(
        marker,
        spawner1,
        async move {
            marker_tx.send(()).unwrap();
        },
        app::marker::future
    ));
    marker_rx.recv_timeout(TIMEOUT).unwrap();
    STOP.store(true, Ordering::Release);
    park_waker.wake_by_ref();
    for worker in workers {
        worker.join().unwrap();
    }
}
