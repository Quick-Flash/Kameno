/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::sync::atomic::{AtomicU32, Ordering};

static SPAWN_FAILURES: AtomicU32 = AtomicU32::new(0);

#[supren_no_panic::no_panic]
pub const fn looprate_to_interval_us(rate_hz: u32) -> u64 {
    // Zero rate uses slowest supported positive rate.
    match 1_000_000u32.checked_div(rate_hz) {
        Some(interval) => interval as u64,
        None => 1_000_000,
    }
}

/// Advances a fixed-rate `deadline` by one `interval`, anchored to the
/// original schedule (no drift vs. wall-clock time).
///
/// If the previous tick ran long enough that the new deadline is still in
/// the past, that's allowed up to one `interval` of slack — a tick that's
/// only slightly late still fires right away. Beyond that, skip forward by
/// whole `interval`s until the deadline is within that slack again, rather
/// than returning a deadline that's already (further) elapsed for every
/// missed tick. Without this, callers using `Timer::at(deadline)` in a loop
/// would fire a burst of back-to-back zero-delay ticks to "catch up" after
/// any overrun larger than one interval.
#[supren_no_panic::no_panic]
pub fn advance_deadline(
    deadline: embassy_time::Instant,
    interval: embassy_time::Duration,
) -> embassy_time::Instant {
    advance_deadline_with_misses(deadline, interval).0
}

#[supren_no_panic::no_panic]
pub fn advance_deadline_with_misses(
    deadline: embassy_time::Instant,
    interval: embassy_time::Duration,
) -> (embassy_time::Instant, u32) {
    advance_deadline_at(deadline, interval, embassy_time::Instant::now())
}

#[inline(always)]
#[supren_no_panic::no_panic]
fn advance_deadline_at(
    deadline: embassy_time::Instant,
    interval: embassy_time::Duration,
    now: embassy_time::Instant,
) -> (embassy_time::Instant, u32) {
    let interval_ticks = interval.as_ticks().max(1);
    let elapsed_ticks = now.as_ticks().saturating_sub(deadline.as_ticks());
    let periods = 1 + elapsed_ticks.saturating_sub(interval_ticks) / interval_ticks;
    // Raw tick counters wrap. Avoid Embassy's checked Add/Mul operators;
    // valid deadlines keep identical arithmetic without overflow branches.
    (
        embassy_time::Instant::from_ticks(
            deadline
                .as_ticks()
                .wrapping_add(interval.as_ticks().wrapping_mul(periods as u32 as u64)),
        ),
        periods.saturating_sub(1).min(u64::from(u32::MAX)) as u32,
    )
}

/// Periodic task that runs at a fixed loop rate.
///
/// Uses a fixed-rate deadline (`next_deadline += interval` each tick, anchored
/// to wall-clock time, no drift) rather than `embassy_time::Ticker`, whose
/// `next()` accumulates debt (`expires_at += duration` even when already
/// overdue): if the body occasionally overruns `interval` (e.g. an `.await`
/// on a flash write), `Ticker` fires a burst of back-to-back zero-delay
/// iterations afterward to "catch up". Here, an overrun deadline is instead
/// skipped forward silently — the body just runs at most once per real
/// `interval`, never bursts.
#[macro_export]
macro_rules! periodic_task {
    (
        handle = $handle:expr,
        looprate = $rate_hz:expr,
        $body:block
    ) => {{
        $crate::periodic_task!(
            handle = $handle,
            interval_us = $crate::macros::looprate_to_interval_us($rate_hz),
            $body
        )
    }};

    (
        handle = $handle:expr,
        interval_us = $interval_us:expr,
        $body:block
    ) => {{
        let interval = embassy_time::Duration::from_micros($interval_us);
        let mut next_deadline = embassy_time::Instant::from_ticks(
            embassy_time::Instant::now().as_ticks().wrapping_add(interval.as_ticks()),
        );

        loop {
            $body
            $handle.update_stats();

            let (advanced_deadline, missed) =
                $crate::macros::advance_deadline_with_misses(next_deadline, interval);
            next_deadline = advanced_deadline;
            embassy_time::Timer::at(next_deadline).await;
            let lateness = embassy_time::Instant::now()
                .as_ticks()
                .saturating_sub(next_deadline.as_ticks())
                .min(u64::from(u32::MAX)) as u32;
            $handle.record_deadline_result(missed, lateness);
        }
    }};
}

/// Event-driven task that runs when triggered
#[macro_export]
macro_rules! event_task {
    (
        handle = $handle:expr,
        $body:block
    ) => {{
        loop {
            $body
            $handle.update_stats();
        }
    }};
}

#[macro_export]
macro_rules! spawn_task {
    (
        spawner = $spawner:expr,
        name = $name:expr,
        task = $task_fn:ident ( $( $args:expr ),* $(,)? )
    ) => {{
        static TASK_HANDLE: $crate::task_handle::TaskHandle =
            $crate::task_handle::TaskHandle::new($name);

        match $task_fn(&TASK_HANDLE, $( $args ),* ) {
            Ok(task) => {
                let task_id = task.id();
                TASK_HANDLE.set_task_id(task_id);
                $crate::trace::register_task_handle(task_id, &TASK_HANDLE);
                $spawner.spawn(task);
            }
            Err(_) => {
                // Embassy task pool exhausted: preserve already spawned tasks.
                $crate::macros::report_spawn_failure($name);
            }
        }

        #[used]
        #[unsafe(link_section = ".task_handles")]
        static TASK_HANDLE_REF: &'static $crate::task_handle::TaskHandle = &TASK_HANDLE;
    }};
}

/// Number of tasks that failed to spawn because their static pool was full.
#[supren_no_panic::no_panic]
pub fn spawn_failure_count() -> u32 {
    SPAWN_FAILURES.load(Ordering::Relaxed)
}

#[doc(hidden)]
#[supren_no_panic::no_panic]
pub fn report_spawn_failure(_name: &str) {
    SPAWN_FAILURES.fetch_add(1, Ordering::Relaxed);
}

#[macro_export]
macro_rules! __count_tasks {
    () => { 0 };
    ($head:tt $($tail:tt)*) => { 1 + $crate::__count_tasks!($($tail)*) };
}

#[macro_export]
macro_rules! spawn_all_tasks_core {
    (
        spawner = $spawner:expr,
        task_count = $task_count:expr,
        tasks = [
            $(
                {
                    name = $name:expr,
                    task = $task_fn:ident ( $($args:expr),* $(,)? )
                }
            ),* $(,)?
        ]
    ) => {{
        const _: [(); $task_count] = [(); $crate::__count_tasks!($( { $name } )*)];

        $(
            spawn_task!(
                spawner = $spawner,
                name = $name,
                task = $task_fn($($args),*)
            );
        )*
    }};
}

#[cfg(test)]
mod tests {
    use super::*;
    use embassy_time::{Duration, Instant};

    #[test]
    fn task_spawn_failures_are_counted_without_logging() {
        let before = spawn_failure_count();
        report_spawn_failure("test task");
        // Other activation tests may reject a slot concurrently.
        assert!(spawn_failure_count().wrapping_sub(before) >= 1);
    }

    #[test]
    fn loop_rates_preserve_intervals_and_zero_uses_one_hz() {
        assert_eq!(looprate_to_interval_us(0), 1_000_000);
        assert_eq!(looprate_to_interval_us(1), 1_000_000);
        assert_eq!(looprate_to_interval_us(60), 16_666);
        assert_eq!(looprate_to_interval_us(u32::MAX), 0);
    }

    #[test]
    fn deadlines_keep_schedule_and_skip_overruns_beyond_slack() {
        for (now, next, missed) in [
            (50, 110, 0),
            (110, 110, 0),
            (119, 110, 0),
            (120, 120, 1),
            (151, 150, 4),
        ] {
            assert_eq!(
                advance_deadline_at(
                    Instant::from_ticks(100),
                    Duration::from_ticks(10),
                    Instant::from_ticks(now)
                ),
                (Instant::from_ticks(next), missed),
            );
        }
    }

    #[test]
    fn deadline_ticks_wrap_without_overflow_checks() {
        let max = Instant::from_ticks(u64::MAX);
        assert_eq!(
            advance_deadline_at(
                Instant::from_ticks(u64::MAX - 5),
                Duration::from_ticks(10),
                max
            ),
            (Instant::from_ticks(4), 0),
        );
        assert_eq!(
            advance_deadline_at(
                Instant::from_ticks(1),
                Duration::from_ticks(u64::MAX),
                Instant::from_ticks(1)
            ),
            (Instant::from_ticks(0), 0),
        );
    }
}
