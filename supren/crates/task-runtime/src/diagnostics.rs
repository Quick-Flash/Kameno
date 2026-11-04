/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![cfg_attr(not(target_os = "none"), allow(dead_code))]

//! Five-second aggregation of existing samples. No additions to trace hooks.
use crate::task_handle::TaskStatsSnapshot;

#[derive(Clone, Copy, Default)]
pub(crate) struct TaskWindow {
    pub ticks: u64,
    pub iterations: u64,
    pub missed: u64,
    pub max_poll: u32,
    pub max_late: u32,
    pub migrations: u64,
}
#[derive(Clone, Copy, Default)]
pub(crate) struct CoreWindow {
    pub task: u64,
    pub scheduler: u64,
}
pub(crate) struct Window<const TASKS: usize, const CORES: usize> {
    pub ticks: u64,
    pub tasks: [TaskWindow; TASKS],
    pub cores: [CoreWindow; CORES],
}
#[supren_no_panic::no_panic]
pub(crate) fn permille(ticks: u64, window: u64) -> u64 {
    ticks.saturating_mul(1000) / window.max(1)
}
impl<const TASKS: usize, const CORES: usize> Window<TASKS, CORES> {
    #[supren_no_panic::no_panic]
    pub fn new() -> Self {
        Self {
            ticks: 0,
            tasks: [TaskWindow::default(); TASKS],
            cores: [CoreWindow::default(); CORES],
        }
    }
    #[supren_no_panic::no_panic]
    pub fn task(&mut self, index: usize, sample: &TaskStatsSnapshot) {
        let Some(task) = self.tasks.get_mut(index) else {
            return;
        };
        task.ticks += u64::from(sample.total_runtime_ticks);
        task.iterations += u64::from(sample.run_count);
        task.missed += u64::from(sample.missed_deadlines);
        task.max_poll = task.max_poll.max(sample.max_poll_ticks);
        task.max_late = task.max_late.max(sample.max_lateness_ticks);
        task.migrations += u64::from(sample.migrations);
    }
    #[supren_no_panic::no_panic]
    pub fn core(&mut self, index: usize, task: u32, scheduler: u32) {
        let Some(core) = self.cores.get_mut(index) else {
            return;
        };
        core.task += u64::from(task);
        core.scheduler += u64::from(scheduler);
    }
    #[supren_no_panic::no_panic]
    pub fn advance(&mut self, ticks: u32) -> bool {
        self.ticks += u64::from(ticks);
        self.ticks >= embassy_time::Duration::from_secs(5).as_ticks()
    }

    #[cfg(target_os = "none")]
    #[supren_no_panic::panic_unproven(
        reason = "Async future has resume traps and awaits code outside synchronous panic proof"
    )]
    pub async fn emit(&self, seq: u32) {
        use embassy_time::{Duration, Instant, Timer};
        let started = Instant::now();
        defmt::info!(
            "DIAG begin v=1 seq={} window_us={} tasks={} cores={} cpu_scale=1000",
            seq,
            Duration::from_ticks(self.ticks).as_micros(),
            TASKS,
            CORES
        );
        Timer::after_millis(1).await;
        unsafe extern "Rust" {
            fn __supren_diag_context(seq: u32);
        }
        unsafe {
            __supren_diag_context(seq);
        }
        for (index, core) in self.cores.iter().enumerate() {
            Timer::after_millis(1).await;
            defmt::info!(
                "DIAG core seq={} id={} task_pm={} scheduler_pm={}",
                seq,
                index,
                permille(core.task, self.ticks),
                permille(core.scheduler, self.ticks)
            );
        }
        for (index, task) in self.tasks.iter().enumerate() {
            Timer::after_millis(1).await;
            let Some(handle) = crate::linker::all_task_handles().get(index) else {
                break;
            };
            let name = handle.name;
            defmt::info!(
                "DIAG task seq={} name={} cpu_pm={} iterations={} max_poll_us={} missed={} max_late_us={} migrations={}",
                seq,
                name,
                permille(task.ticks, self.ticks),
                task.iterations,
                Duration::from_ticks(u64::from(task.max_poll)).as_micros(),
                task.missed,
                Duration::from_ticks(u64::from(task.max_late)).as_micros(),
                task.migrations
            );
        }
        emit_zones(seq, Duration::from_ticks(self.ticks).as_micros()).await;
        emit_stats(seq).await;
        Timer::after_millis(1).await;
        defmt::info!(
            "DIAG end seq={} emit_wall_us={}",
            seq,
            Duration::from_ticks(Instant::now().as_ticks().wrapping_sub(started.as_ticks()))
                .as_micros()
        );
    }
}

/// Average and maximum nanoseconds, and window share in permille, for a zone
/// that ran `count` times in the window. Divisors are `NonZero`, so there is
/// no zero check.
#[cfg(target_os = "none")]
#[supren_no_panic::no_panic]
fn zone_row(
    count: core::num::NonZeroU32,
    cycles: u32,
    max: u32,
    cycles_per_us: core::num::NonZeroU64,
    window_us: u64,
) -> (u64, u64, u64) {
    let cycles = u64::from(cycles);
    (
        cycles * 1000 / cycles_per_us / core::num::NonZeroU64::from(count),
        u64::from(max) * 1000 / cycles_per_us,
        permille(cycles / cycles_per_us, window_us),
    )
}

/// One row per zone and core that ran during the window.
#[cfg(target_os = "none")]
#[supren_no_panic::panic_unproven(
    reason = "Async future has resume traps and awaits code outside synchronous panic proof; the arithmetic is in the proven `zone_row`"
)]
async fn emit_zones(seq: u32, window_us: u64) {
    unsafe extern "Rust" {
        fn __supren_diag_cycles_per_us() -> u32;
    }
    let cycles_per_us =
        core::num::NonZeroU64::new(u64::from(unsafe { __supren_diag_cycles_per_us() }))
            .unwrap_or(core::num::NonZeroU64::MIN);
    for zone in crate::perf::all_zones() {
        for core in 0..crate::trace::MAX_CORES {
            let (count, cycles, max) = zone.take_window(core);
            let Some(count) = core::num::NonZeroU32::new(count) else {
                continue;
            };
            embassy_time::Timer::after_millis(1).await;
            let (avg_ns, max_ns, pm) = zone_row(count, cycles, max, cycles_per_us, window_us);
            defmt::info!(
                "DIAG zone seq={} name={} core={} count={} avg_ns={} max_ns={} pm={}",
                seq,
                zone.name,
                core,
                count.get(),
                avg_ns,
                max_ns,
                pm
            );
        }
    }
}

/// One row per stat that recorded anything during the window. Spans are
/// microseconds, with `hist` counts below 1/2/4/8/16/32 ms and above.
#[cfg(target_os = "none")]
#[supren_no_panic::panic_unproven(
    reason = "Async future has resume traps and awaits code outside synchronous panic proof; the only arithmetic is a NonZero division"
)]
async fn emit_stats(seq: u32) {
    for stat in crate::perf::all_stats() {
        let window = stat.take_window();
        let Some(count) = core::num::NonZeroU32::new(window.count) else {
            continue;
        };
        embassy_time::Timer::after_millis(1).await;
        let avg = window.sum / count;
        if stat.is_span {
            defmt::info!(
                "DIAG span seq={} name={} count={} avg_us={} min_us={} max_us={} hist={}",
                seq,
                stat.name,
                window.count,
                avg,
                window.min,
                window.max,
                window.buckets
            );
        } else {
            defmt::info!(
                "DIAG value seq={} name={} count={} avg={} min={} max={}",
                seq,
                stat.name,
                window.count,
                avg,
                window.min,
                window.max
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aggregates_raw_counts_over_unequal_intervals_without_averaging_percentages() {
        let mut window = Window::<1, 1>::new();
        let mut sample = TaskStatsSnapshot {
            total_runtime_ticks: 100,
            runtime_ticks_by_core: core::array::from_fn(|core| if core == 0 { 100 } else { 0 }),
            run_count: 3,
            max_runtime_ticks: 0,
            min_runtime_ticks: 0,
            missed_deadlines: 1,
            max_lateness_ticks: 8,
            max_poll_ticks: 20,
            migrations: 2,
        };
        window.task(0, &sample);
        window.core(0, 100, 10);
        window.advance(1000);
        sample.total_runtime_ticks = 600;
        sample.max_poll_ticks = 12;
        sample.max_lateness_ticks = 30;
        window.task(usize::MAX, &sample);
        window.core(usize::MAX, u32::MAX, u32::MAX);
        window.task(0, &sample);
        window.core(0, 600, 40);
        window.advance(2000);
        assert_eq!(permille(window.tasks[0].ticks, window.ticks), 233);
        assert_eq!(window.tasks[0].iterations, 6);
        assert_eq!(window.tasks[0].max_poll, 20);
        assert_eq!(window.tasks[0].max_late, 30);
        assert_eq!(window.tasks[0].missed, 2);
        assert_eq!(window.tasks[0].migrations, 4);
        assert_eq!(window.cores[0].task, 700);
        assert_eq!(window.cores[0].scheduler, 50);
    }
    #[test]
    fn uses_elapsed_time_and_preserves_over_accounting_evidence() {
        let mut window = Window::<0, 0>::new();
        let second = embassy_time::Duration::from_secs(1).as_ticks() as u32;
        assert!(!window.advance(2 * second));
        assert!(window.advance(4 * second));
        assert_eq!(window.ticks, u64::from(6 * second));
        assert_eq!(permille(120, 100), 1200);
        assert_eq!(permille(0, 0), 0);
    }
}
