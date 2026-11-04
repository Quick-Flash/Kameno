/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Exercise generated compact storage, wakers, timers, tracing, and migration.

use std::cell::{Cell, RefCell};
use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::task::{Poll, Waker};
use std::time::Duration;

use embassy_executor::{SendSpawner, Spawner, raw};
use task_runtime::task_handle::TaskHandle;

pub type Job = Pin<Box<dyn Future<Output = ()> + Send>>;
pub type FixedReport = (u8, Waker);
const TIMEOUT: Duration = Duration::from_secs(10);
thread_local! { static CORE: Cell<u8> = const { Cell::new(255) }; }
static STOP: AtomicBool = AtomicBool::new(false);
static POLLS: [AtomicUsize; 16] = [const { AtomicUsize::new(0) }; 16];
static MIGRATIONS: [AtomicUsize; 16] = [const { AtomicUsize::new(0) }; 16];

#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_static_poll_start(core: u8, _: u32) {
    assert_eq!(core, CORE.get());
}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_static_idle(core: u8, _: u32) {
    assert_eq!(core, CORE.get());
}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_static_exec_begin(
    core: u8,
    _: u32,
    context: *const (),
    migrated: bool,
) {
    assert_eq!(core, CORE.get());
    if let Some(handle) = unsafe { context.cast::<TaskHandle>().as_ref() } {
        let slot = trace_id(handle.task_id());
        POLLS[slot].fetch_add(1, Ordering::Relaxed);
        if migrated {
            MIGRATIONS[slot].fetch_add(1, Ordering::Relaxed);
        }
    }
}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_static_exec_end(core: u8, _: u32, context: *const ()) {
    assert_eq!(core, CORE.get());
    if let Some(handle) = unsafe { context.cast::<TaskHandle>().as_ref() } {
        trace_id(handle.task_id());
    }
}

async fn run(_handle: &'static TaskHandle, task: Job) {
    task.await
}
async fn boot(task: Job) {
    task.await
}
async fn fixed(_handle: &'static TaskHandle, reports: mpsc::Sender<FixedReport>) {
    let local = Rc::new(RefCell::new(0));
    poll_fn(move |cx| {
        *local.borrow_mut() += 1;
        assert_eq!(CORE.get(), 0);
        reports.send((CORE.get(), cx.waker().clone())).unwrap();
        Poll::<()>::Pending
    })
    .await;
}

#[embassy_executor::task]
async fn irq_task(_handle: &'static TaskHandle, task: Job) {
    task.await
}

task_runtime::define_task_manifest! {
    mod app {
        cores: 2;
        tracked {
            Fixed => fixed {
                name: "FIXED", core: 0, policy: Affine, profiles: 1,
                task: crate::fixed, args: (reports: std::sync::mpsc::Sender<crate::FixedReport>)
            }
            Progress => progress {
                name: "PROGRESS", core: 0, policy: Movable, profiles: 1,
                task: crate::run, args: (task: crate::Job)
            }
            Blocker => blocker {
                name: "BLOCKER", core: 0, policy: Movable, profiles: 1,
                task: crate::run, args: (task: crate::Job)
            }
            Stress => stress {
                name: "STRESS", core: 0, policy: Movable, profiles: 1,
                task: crate::run, args: (task: crate::Job)
            }
            Delayed => delayed {
                name: "DELAYED", core: 1, policy: Affine, profiles: 1,
                task: crate::run, args: (task: crate::Job)
            }
            Marker0 => marker0 {
                name: "MARKER0", core: 0, policy: Affine, profiles: 1,
                task: crate::run, args: (task: crate::Job)
            }
            Marker1 => marker1 {
                name: "MARKER1", core: 1, policy: Affine, profiles: 1,
                task: crate::run, args: (task: crate::Job)
            }
            Timer => timer {
                name: "TIMER", core: 0, policy: Movable, profiles: 1,
                task: crate::run, args: (task: crate::Job)
            }
            Irq => irq {
                name: "IRQ", core: 1, policy: Interrupt, profiles: 1,
                task: crate::irq_task, args: (task: crate::Job)
            }
        }
        services {
            Boot => boot {
                name: "BOOT", core: 0, policy: Affine, profiles: 1,
                task: crate::boot, arguments: plain, args: (task: crate::Job)
            }
        }
        external {}
    }
}

fn trace_id(id: u32) -> usize {
    let slot = raw::static_slot_from_id(id).expect("pointer ID escaped static tracing");
    assert!(slot < app::TASK_COUNT);
    assert_eq!(
        task_runtime::manifest::static_handle_for_id(id).is_some(),
        slot != app::TaskId::Boot as usize
    );
    slot
}

#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_poll_start(_: u32) {}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_executor_idle(_: u32) {}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_task_new(_: u32, task: u32) {
    trace_id(task);
}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_task_end(_: u32, task: u32) {
    trace_id(task);
}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_task_ready_begin(_: u32, task: u32) {
    trace_id(task);
}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_task_exec_begin(_: u32, task: u32) {
    POLLS[trace_id(task)].fetch_add(1, Ordering::Relaxed);
}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_task_exec_end(_: u32, task: u32) {
    trace_id(task);
}

macro_rules! send {
    ($slot:ident, $spawner:expr, $job:expr) => {{
        let job: Job = Box::pin($job);
        // SAFETY: exact generated factory, storage, and dispatch; Job is Send.
        unsafe {
            raw::spawn_static_send(&app::$slot::TASK, $spawner, app::$slot::future, move || {
                app::$slot::future(&app::$slot::HANDLE, job)
            })
        }
    }};
}

#[test]
fn compact_manifest_preserves_context_timer_lifetime_and_irq_abi() {
    embassy_time::MockDriver::get().reset();
    assert!(
        raw::static_task_size(app::progress::future)
            < embassy_executor::_export::task_pool_size::<_, _, _, 1>(app::progress::future)
    );
    assert_eq!(
        (app::WORKER_COUNT, app::IRQ_COUNT, app::TELEMETRY_COUNT),
        (9, 1, 9)
    );
    assert!(task_runtime::manifest::static_handle_for_id(0x2000_0000).is_none());
    assert!(core::ptr::eq(
        task_runtime::manifest::static_handle_for_id(
            raw::STATIC_TASK_ID_BASE | app::TaskId::Irq as u32
        )
        .unwrap(),
        &app::irq::HANDLE
    ));

    let (ready_tx, ready_rx) = mpsc::channel();
    let (fixed_tx, fixed_rx) = mpsc::channel();
    let workers: Vec<_> = [1, 0]
        .into_iter()
        .map(|core| {
            let ready = ready_tx.clone();
            let fixed = fixed_tx.clone();
            std::thread::spawn(move || {
                CORE.set(core);
                let executor = Box::leak(Box::new(embassy_executor::Executor::new_for_core(core)));
                executor.run_until(
                    |spawner| {
                        if core == 0 {
                            assert!(app::fixed::spawn(spawner, fixed));
                        }
                        ready
                            .send((core, spawner.make_send(), spawner.executor_id()))
                            .unwrap();
                    },
                    || STOP.load(Ordering::Acquire),
                );
            })
        })
        .collect();
    let mut spawners = [None; 2];
    let mut executor_ids = [0; 2];
    for _ in 0..2 {
        let (core, spawner, id) = ready_rx.recv_timeout(TIMEOUT).unwrap();
        spawners[core as usize] = Some(spawner);
        executor_ids[core as usize] = id;
    }
    let [spawner0, spawner1] = spawners.map(Option::unwrap);
    // Both sentinel encodings must resolve an inactive affine task to its home.
    assert_eq!(
        unsafe { app::delayed::TASK.task_ref().executor().unwrap().id() },
        executor_ids[1]
    );
    let (_, fixed_wake) = fixed_rx.recv_timeout(TIMEOUT).unwrap();

    let (progress_tx, progress_rx) = mpsc::channel();
    let (retained_tx, retained_rx) = mpsc::channel();
    assert!(send!(progress, spawner0, async move {
        unsafe { raw::release_boot_pin().await };
        let mut first = true;
        poll_fn(move |cx| {
            if first {
                first = false;
                retained_tx.send(cx.waker().clone()).unwrap();
                cx.waker().wake_by_ref();
                cx.waker().wake_by_ref();
                Poll::Pending
            } else {
                progress_tx.send(()).unwrap();
                Poll::Ready(())
            }
        })
        .await;
    }));
    let retained = retained_rx.recv_timeout(TIMEOUT).unwrap();
    progress_rx.recv_timeout(TIMEOUT).unwrap();
    assert!(!send!(progress, spawner0, async {}));

    let (timer_start_tx, timer_start_rx) = mpsc::channel();
    let (timer_done_tx, timer_done_rx) = mpsc::channel();
    assert!(send!(timer, spawner0, async move {
        unsafe { raw::release_boot_pin().await };
        let before = unsafe { Spawner::for_current_executor().await }.executor_id();
        poll_fn(|cx| {
            let task = raw::task_from_waker(cx.waker());
            // Only compare the node's address; no reference or queue mutation
            // escapes this poll. The real Timer owns subsequent queue access.
            let node = unsafe { task.timer_queue_item() } as *mut _ as usize;
            timer_start_tx
                .send((CORE.get(), before, task.id(), node))
                .unwrap();
            Poll::Ready(())
        })
        .await;
        embassy_time::Timer::after_millis(10).await;
        let after = unsafe { Spawner::for_current_executor().await }.executor_id();
        assert_eq!(
            SendSpawner::for_current_executor().await.executor_id(),
            after
        );
        poll_fn(|cx| {
            let task = raw::task_from_waker(cx.waker());
            let node = unsafe { task.timer_queue_item() } as *mut _ as usize;
            timer_done_tx
                .send((CORE.get(), after, task.id(), node))
                .unwrap();
            Poll::Ready(())
        })
        .await;
    }));
    let (core, before, id, node) = timer_start_rx.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(
        (core, before, id),
        (
            0,
            executor_ids[0],
            raw::STATIC_TASK_ID_BASE | app::TaskId::Timer as u32
        )
    );

    let (blocked_tx, blocked_rx) = mpsc::channel();
    let (unblock_tx, unblock_rx) = mpsc::channel();
    let (unblocked_tx, unblocked_rx) = mpsc::channel();
    assert!(send!(blocker, spawner0, async move {
        blocked_tx.send(()).unwrap();
        unblock_rx.recv_timeout(TIMEOUT).unwrap();
        unblocked_tx.send(()).unwrap();
    }));
    blocked_rx.recv_timeout(TIMEOUT).unwrap();
    fixed_wake.wake_by_ref();
    for _ in 0..100 {
        retained.wake_by_ref();
    }
    embassy_time::MockDriver::get().advance(embassy_time::Duration::from_millis(10));
    let (core, after, after_id, after_node) = timer_done_rx.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(
        (core, after, after_id, after_node),
        (1, executor_ids[1], id, node)
    );
    assert!(fixed_rx.try_recv().is_err());
    unblock_tx.send(()).unwrap();
    unblocked_rx.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(fixed_rx.recv_timeout(TIMEOUT).unwrap().0, 0);

    let (delayed_tx, delayed_rx) = mpsc::channel();
    // Reject a wrong initial executor before consuming the permanent slot.
    // A later correct activation must still succeed.
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            send!(delayed, spawner0, async {})
        }))
        .is_err()
    );
    assert!(send!(delayed, spawner1, async move {
        unsafe { raw::release_boot_pin().await }; // denied by immutable policy
        let mut count = 0;
        poll_fn(move |cx| {
            assert_eq!(CORE.get(), 1);
            count += 1;
            if count == 1_000 {
                delayed_tx.send(()).unwrap();
                Poll::Ready(())
            } else {
                cx.waker().wake_by_ref();
                Poll::Pending
            }
        })
        .await;
    }));
    let active = Arc::new(AtomicUsize::new(0));
    let concurrent = active.clone();
    let (wake_tx, wake_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    assert!(send!(stress, spawner0, async move {
        unsafe { raw::release_boot_pin().await };
        let count = Cell::new(0);
        poll_fn(move |cx| {
            assert_eq!(concurrent.fetch_add(1, Ordering::AcqRel), 0);
            let next = count.get() + 1;
            count.set(next);
            if next == 1 {
                wake_tx.send(cx.waker().clone()).unwrap();
            }
            cx.waker().wake_by_ref();
            std::thread::yield_now();
            assert_eq!(concurrent.fetch_sub(1, Ordering::AcqRel), 1);
            if next == 5_000 {
                done_tx.send(()).unwrap();
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
    }));
    let wake = wake_rx.recv_timeout(TIMEOUT).unwrap();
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
    done_rx.recv_timeout(TIMEOUT).unwrap();
    delayed_rx.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(active.load(Ordering::Acquire), 0);

    let (boot_tx, boot_rx) = mpsc::channel();
    let job: Job = Box::pin(async move {
        boot_tx.send(()).unwrap();
    });
    assert!(unsafe {
        raw::spawn_static_send(&app::boot::TASK, spawner0, app::boot::future, move || {
            app::boot::future(job)
        })
    });
    boot_rx.recv_timeout(TIMEOUT).unwrap();

    // IRQ keeps the legacy storage layout and private batch semantics, while
    // its trace identity is the same dense manifest ID convention.
    let irq_event = Box::leak(Box::new(AtomicUsize::new(0)));
    // Use the platform's genuine pender context from a private host executor.
    let irq = Box::leak(Box::new(embassy_executor::Executor::new()));
    let observed = irq_event as &'static AtomicUsize;
    irq.run_until(
        |spawner| {
            let job: Job = Box::pin(async move {
                poll_fn(move |cx| {
                    let count = observed.fetch_add(1, Ordering::Relaxed);
                    if count == 0 {
                        cx.waker().wake_by_ref();
                        Poll::Pending
                    } else {
                        Poll::Ready(())
                    }
                })
                .await;
            });
            assert!(app::irq::spawn(spawner.make_send(), job));
        },
        || observed.load(Ordering::Relaxed) == 2,
    );
    assert_eq!(observed.load(Ordering::Relaxed), 2);

    let (marker_tx, marker_rx) = mpsc::channel();
    let mark = marker_tx.clone();
    assert!(send!(
        marker0,
        spawner0,
        async move { mark.send(()).unwrap() }
    ));
    assert!(send!(marker1, spawner1, async move {
        marker_tx.send(()).unwrap()
    }));
    marker_rx.recv_timeout(TIMEOUT).unwrap();
    marker_rx.recv_timeout(TIMEOUT).unwrap();
    if raw::STATIC_TASK_TRACING {
        assert_eq!(
            POLLS[app::TaskId::Progress as usize].load(Ordering::Relaxed),
            2
        );
        assert_eq!(POLLS[app::TaskId::Irq as usize].load(Ordering::Relaxed), 2);
        assert!(POLLS[app::TaskId::Timer as usize].load(Ordering::Relaxed) >= 2);
        #[cfg(feature = "static-trace-context")]
        assert_eq!(
            MIGRATIONS[app::TaskId::Timer as usize].load(Ordering::Relaxed),
            1
        );
    }
    STOP.store(true, Ordering::Release);
    fixed_wake.wake_by_ref(); // the notifier pends both workers
    for worker in workers {
        worker.join().unwrap();
    }
}
