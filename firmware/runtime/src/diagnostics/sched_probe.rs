/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Scheduler probe: measures the SMP executor.
//!
//! - Per-core load from worker idle time (1 - idle/elapsed), once a second.
//! - Wake latency: `ping` signals `pong` and times how long until `pong`
//!   runs, noting whether it ran on the other core.
//! - Placement: two CPU-bound `spinner` tasks run 10 s on / 10 s off and
//!   count which core polls them, showing load spreading across workers.
//!
//! Probe tasks release their boot pin (as Kameno tasks do), so the fork
//! may place and steal them on either core.

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use embassy_executor::Spawner;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer};
use log::info;
use platform::executor::{CORES, idle_us, sleeps};

const SPINNERS: usize = 2;

static PING: Signal<CriticalSectionRawMutex, u64> = Signal::new();
static PONG: Signal<CriticalSectionRawMutex, ()> = Signal::new();

/// Wake latency statistics for the current report window (microseconds).
static LAT_MIN: AtomicU32 = AtomicU32::new(u32::MAX);
static LAT_MAX: AtomicU32 = AtomicU32::new(0);
static LAT_SUM: AtomicU32 = AtomicU32::new(0);
static LAT_COUNT: AtomicU32 = AtomicU32::new(0);
static LAT_CROSS: AtomicU32 = AtomicU32::new(0);

/// Polls of each spinner on each core in the current window.
static SPIN_POLLS: [[AtomicU32; CORES]; SPINNERS] = [
    [AtomicU32::new(0), AtomicU32::new(0)],
    [AtomicU32::new(0), AtomicU32::new(0)],
];
static SPIN_ENABLED: AtomicBool = AtomicBool::new(false);

pub fn spawn(spawner: Spawner) {
    crate::diagnostics::task_stats::spawn(spawner, "report", report().unwrap());
    crate::diagnostics::task_stats::spawn(spawner, "ping", ping().unwrap());
    crate::diagnostics::task_stats::spawn(spawner, "pong", pong().unwrap());
    crate::diagnostics::task_stats::spawn(spawner, "load_phases", load_phases().unwrap());
    for id in 0..SPINNERS {
        crate::diagnostics::task_stats::spawn(spawner, if id == 0 { "spinner_0" } else { "spinner_1" }, spinner(id).unwrap());
    }
}

#[embassy_executor::task]
async fn ping() {
    // SAFETY: the future is Send (statics + Copy locals), so it may move cores.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    loop {
        let core = platform::core_id();
        PING.signal(platform::now_us() << 1 | u64::from(core));
        PONG.wait().await;
        Timer::after(Duration::from_millis(10)).await;
    }
}

#[embassy_executor::task]
async fn pong() {
    // SAFETY: the future is Send (statics + Copy locals), so it may move cores.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    loop {
        let sent = PING.wait().await;
        let latency = platform::now_us().wrapping_sub(sent >> 1) as u32;
        if (sent & 1) as u8 != platform::core_id() {
            LAT_CROSS.fetch_add(1, Ordering::Relaxed);
        }
        LAT_MIN.fetch_min(latency, Ordering::Relaxed);
        LAT_MAX.fetch_max(latency, Ordering::Relaxed);
        LAT_SUM.fetch_add(latency, Ordering::Relaxed);
        LAT_COUNT.fetch_add(1, Ordering::Relaxed);
        PONG.signal(());
    }
}

/// Alternates idle and loaded 10 s phases.
#[embassy_executor::task]
async fn load_phases() {
    loop {
        Timer::after(Duration::from_secs(10)).await;
        SPIN_ENABLED.store(true, Ordering::Relaxed);
        info!("probe: spinners ON");
        Timer::after(Duration::from_secs(10)).await;
        SPIN_ENABLED.store(false, Ordering::Relaxed);
        info!("probe: spinners OFF");
    }
}

/// CPU-bound task: 2 ms of busy work per poll while enabled.
#[embassy_executor::task(pool_size = SPINNERS)]
async fn spinner(id: usize) {
    // SAFETY: the future is Send (statics + Copy locals), so it may move cores.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    let polls = SPIN_POLLS.get(id);
    loop {
        if !SPIN_ENABLED.load(Ordering::Relaxed) {
            Timer::after(Duration::from_millis(50)).await;
            continue;
        }
        let until = platform::now_us() + 2_000;
        let mut x = 0u32;
        while platform::now_us() < until {
            x = core::hint::black_box(x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223));
        }
        if let Some(core) = polls.and_then(|p| p.get(usize::from(platform::core_id()))) {
            core.fetch_add(1, Ordering::Relaxed);
        }
        embassy_futures::yield_now().await;
    }
}

#[embassy_executor::task]
async fn report() {
    let mut last_t = platform::now_us();
    let mut last_idle = [idle_us(0), idle_us(1)];
    let mut last_sleeps = [sleeps(0), sleeps(1)];
    loop {
        Timer::after(Duration::from_secs(1)).await;
        let now = platform::now_us();
        let elapsed = now.wrapping_sub(last_t).max(1) as u32;
        last_t = now;

        let mut load_permille = [0u32; CORES];
        let mut wakes = [0u32; CORES];
        for core in 0..CORES {
            let idle = idle_us(core);
            let delta = idle.wrapping_sub(last_idle[core]).min(elapsed);
            last_idle[core] = idle;
            load_permille[core] = 1000 - delta / (elapsed / 1000).max(1);
            let s = sleeps(core);
            wakes[core] = s.wrapping_sub(last_sleeps[core]);
            last_sleeps[core] = s;
        }

        let count = LAT_COUNT.swap(0, Ordering::Relaxed);
        let sum = LAT_SUM.swap(0, Ordering::Relaxed);
        let min = LAT_MIN.swap(u32::MAX, Ordering::Relaxed);
        let max = LAT_MAX.swap(0, Ordering::Relaxed);
        let cross = LAT_CROSS.swap(0, Ordering::Relaxed);
        let avg = sum / count.max(1);

        let mut spin = [[0u32; CORES]; SPINNERS];
        for (id, row) in SPIN_POLLS.iter().enumerate() {
            for (core, cell) in row.iter().enumerate() {
                spin[id][core] = cell.swap(0, Ordering::Relaxed);
            }
        }

        info!(
            "load c0 {}.{}% c1 {}.{}% | sleeps/s {} {} | wake us min {} avg {} max {} ({} of {} cross-core) | spin0 {:?} spin1 {:?}",
            load_permille[0] / 10,
            load_permille[0] % 10,
            load_permille[1] / 10,
            load_permille[1] % 10,
            wakes[0],
            wakes[1],
            if count == 0 { 0 } else { min },
            avg,
            max,
            cross,
            count,
            spin[0],
            spin[1],
        );
    }
}
