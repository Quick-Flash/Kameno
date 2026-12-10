/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Embassy poll statistics for the dashboard. Time is measured on the worker
//! that actually polls the future. A poll includes any FreeRTOS preemption
//! during that poll, so this is elapsed poll time, not exclusive CPU time.

use core::cell::RefCell;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use embassy_executor::{SpawnToken, Spawner};
use embassy_sync::blocking_mutex::{Mutex, raw::CriticalSectionRawMutex};
use platform_idf::executor::CORES;

const TASK_SLOTS: usize = 32;

#[derive(Clone, Copy)]
struct Task {
    id: u32,
    stats: Stats,
    pending_us: u32,
    pending_max_us: u32,
}

#[derive(Clone, Copy)]
pub struct Stats {
    pub name: &'static str,
    pub core: u8,
    pub cpu_x10: u32,
    pub run_count: u32,
    pub max_poll_us: u32,
}

static TASKS: Mutex<CriticalSectionRawMutex, RefCell<[Option<Task>; TASK_SLOTS]>> =
    Mutex::new(RefCell::new([None; TASK_SLOTS]));
static START_US: [AtomicU32; CORES] = [const { AtomicU32::new(0) }; CORES];

pub fn spawn<S>(spawner: Spawner, name: &'static str, token: SpawnToken<S>) {
    let id = token.id();
    let registered = TASKS.lock(|tasks| {
        let mut tasks = tasks.borrow_mut();
        let Some(slot) = tasks
            .iter_mut()
            .find(|slot| slot.is_none_or(|task| task.id == id))
        else {
            return false;
        };
        *slot = Some(Task {
            id,
            stats: Stats {
                name,
                core: platform_idf::core_id(),
                cpu_x10: 0,
                run_count: 0,
                max_poll_us: 0,
            },
            pending_us: 0,
            pending_max_us: 0,
        });
        true
    });
    if !registered {
        log::warn!("Task statistics table is full");
    }
    spawner.spawn(token);
}

pub fn sample(elapsed_us: u64) {
    let elapsed_us = elapsed_us.max(1);
    TASKS.lock(|tasks| {
        for task in tasks.borrow_mut().iter_mut().flatten() {
            task.stats.cpu_x10 = (u64::from(task.pending_us) * 1000 / elapsed_us).min(1000) as u32;
            task.stats.max_poll_us = task.pending_max_us;
            task.pending_us = 0;
            task.pending_max_us = 0;
        }
    });
}

pub fn snapshot() -> [Option<Stats>; TASK_SLOTS] {
    TASKS.lock(|tasks| tasks.borrow().map(|task| task.map(|task| task.stats)))
}

#[unsafe(no_mangle)]
fn _embassy_trace_task_exec_begin(_: u32, _: u32) {
    if let Some(start) = START_US.get(usize::from(platform_idf::core_id())) {
        start.store(platform_idf::now_us() as u32, Relaxed);
    }
}

#[unsafe(no_mangle)]
fn _embassy_trace_task_exec_end(_: u32, id: u32) {
    let end = platform_idf::now_us() as u32;
    let core = platform_idf::core_id();
    let Some(start) = START_US.get(usize::from(core)) else {
        return;
    };
    let poll_us = end.wrapping_sub(start.load(Relaxed));
    TASKS.lock(|tasks| {
        if let Some(task) = tasks
            .borrow_mut()
            .iter_mut()
            .flatten()
            .find(|task| task.id == id)
        {
            task.stats.core = core;
            task.stats.run_count = task.stats.run_count.wrapping_add(1);
            task.pending_us = task.pending_us.saturating_add(poll_us);
            task.pending_max_us = task.pending_max_us.max(poll_us);
        }
    });
}

// Only poll begin/end are needed. In particular, ready can run in an ISR.
#[unsafe(no_mangle)]
fn _embassy_trace_poll_start(_: u32) {}
#[unsafe(no_mangle)]
fn _embassy_trace_executor_idle(_: u32) {}
#[unsafe(no_mangle)]
fn _embassy_trace_task_new(_: u32, _: u32) {}
#[unsafe(no_mangle)]
fn _embassy_trace_task_end(_: u32, _: u32) {}
#[unsafe(no_mangle)]
fn _embassy_trace_task_ready_begin(_: u32, _: u32) {}
