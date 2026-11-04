/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Temporary startup storage: real timers, interleaved tasks, and stale wakers.

use embassy_executor::{Spawner, raw};
use std::{
    cell::Cell,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    task::{Poll, Waker},
};

struct DropProbe(Arc<AtomicUsize>);
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_static_poll_start(_: u8, _: u32) {}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_static_idle(_: u8, _: u32) {}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_static_exec_begin(_: u8, _: u32, context: *const (), _: bool) {
    assert!(context.is_null());
}
#[unsafe(no_mangle)]
pub extern "Rust" fn _embassy_trace_static_exec_end(_: u8, _: u32, context: *const ()) {
    assert!(context.is_null());
}
impl Drop for DropProbe {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

async fn startup(
    spawner: Spawner,
    cancel: bool,
    retained: Arc<Mutex<Vec<Waker>>>,
    drops: Arc<AtomicUsize>,
    progress: Arc<AtomicBool>,
) {
    let _probe = DropProbe(drops);
    let local = Rc::new(Cell::new(0)); // This affine startup future is !Send.
    let payload = std::hint::black_box([0xa5u8; 8192]);
    let delay = embassy_time::Timer::after_millis(if cancel { 1000 } else { 10 });
    core::future::poll_fn(|cx| {
        retained.lock().unwrap().push(cx.waker().clone());
        local.set(local.get() + 1);
        Poll::Ready(())
    })
    .await;
    if !cancel {
        assert!(app::peer::spawn(spawner, progress));
    }
    delay.await;
    assert!(
        std::hint::black_box(&payload)
            .iter()
            .all(|&byte| byte == 0xa5)
    );
    assert_eq!(local.get(), 1);
}

async fn peer(progress: Arc<AtomicBool>) {
    progress.store(true, Ordering::Release);
    // This task can run only after startup's first poll has registered its timer.
    embassy_time::MockDriver::get().advance(embassy_time::Duration::from_millis(10));
}
async fn marker(done: Arc<AtomicBool>) {
    done.store(true, Ordering::Release);
}

task_runtime::define_task_manifest! {
    mod app {
        cores: 2;
        tracked {}
        services {
            Boot => boot { name: "BOOT", core: 0, policy: Startup, profiles: 1,
                task: crate::startup, arguments: plain,
                args: (spawner: embassy_executor::Spawner, cancel: bool, retained: std::sync::Arc<std::sync::Mutex<Vec<std::task::Waker>>>, drops: std::sync::Arc<std::sync::atomic::AtomicUsize>, progress: std::sync::Arc<std::sync::atomic::AtomicBool>)
            }
            Cancel => cancel { name: "CANCEL", core: 0, policy: Startup, profiles: 1,
                task: crate::startup, arguments: plain,
                args: (spawner: embassy_executor::Spawner, cancel: bool, retained: std::sync::Arc<std::sync::Mutex<Vec<std::task::Waker>>>, drops: std::sync::Arc<std::sync::atomic::AtomicUsize>, progress: std::sync::Arc<std::sync::atomic::AtomicBool>)
            }
            Peer => peer { name: "PEER", core: 0, policy: Affine, profiles: 1,
                task: crate::peer, arguments: plain, args: (progress: std::sync::Arc<std::sync::atomic::AtomicBool>)
            }
            Marker => marker { name: "MARKER", core: 0, policy: Affine, profiles: 1,
                task: crate::marker, arguments: plain, args: (done: std::sync::Arc<std::sync::atomic::AtomicBool>)
            }
        }
        external {}
    }
}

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

#[inline(never)]
fn overwrite_stack() {
    let mut bytes = std::hint::black_box([0u8; 32768]);
    for byte in &mut bytes {
        *byte = std::hint::black_box(0x3c);
    }
    std::hint::black_box(&bytes);
}

#[test]
fn startup_stack_returns_after_completion_and_unwind_without_dangling_wakers() {
    embassy_time::MockDriver::get().reset();
    assert!(size_of::<raw::StaticStartupStorage>() < raw::static_task_size(app::boot::future));
    let retained = Arc::new(Mutex::new(Vec::new()));
    let drops = Arc::new(AtomicUsize::new(0));
    let progress = Arc::new(AtomicBool::new(false));
    let done = Arc::new(AtomicBool::new(false));
    let executor = Box::leak(Box::new(embassy_executor::Executor::new_for_core(0)));
    executor.run_until_with_startup(
        |raw| {
            // SAFETY: this startup closure owns core 0 polling. These tests never
            // sleep; yield_now cannot consume a pending executor notification.
            assert!(unsafe {
                app::boot::run(
                    raw,
                    std::thread::yield_now,
                    raw.spawner(),
                    false,
                    retained.clone(),
                    drops.clone(),
                    progress.clone(),
                )
            });
            assert!(progress.load(Ordering::Acquire));
            assert_eq!(drops.load(Ordering::Relaxed), 1);
            assert!(!unsafe {
                app::boot::run(
                    raw,
                    std::thread::yield_now,
                    raw.spawner(),
                    false,
                    retained.clone(),
                    drops.clone(),
                    progress.clone(),
                )
            });
            let aborted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // Cancellation while a real timer is queued exercises Scope::drop.
                unsafe {
                    app::cancel::run(
                        raw,
                        || panic!("cancel startup scope"),
                        raw.spawner(),
                        true,
                        retained.clone(),
                        drops.clone(),
                        progress.clone(),
                    )
                };
            }));
            assert!(aborted.is_err());
            assert_eq!(drops.load(Ordering::Relaxed), 2);
            overwrite_stack();
            for waker in retained.lock().unwrap().iter() {
                let task = raw::task_from_waker(waker);
                assert!(raw::static_slot_from_id(task.id()).is_some());
                for _ in 0..100 {
                    waker.wake_by_ref();
                }
            }
            // Retained timer nodes outlive both returned stack frames.
            embassy_time::MockDriver::get().advance(embassy_time::Duration::from_millis(1000));
            assert!(app::marker::spawn(raw.spawner(), done.clone()));
        },
        || done.load(Ordering::Acquire),
    );
    assert_eq!(drops.load(Ordering::Relaxed), 2);
}
