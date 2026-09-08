/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

pub const fn looprate_to_interval_us(rate_hz: u32) -> u64 {
    1_000_000 / rate_hz as u64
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
pub fn advance_deadline(
    deadline: embassy_time::Instant,
    interval: embassy_time::Duration,
) -> embassy_time::Instant {
    advance_deadline_with_misses(deadline, interval).0
}

pub fn advance_deadline_with_misses(
    deadline: embassy_time::Instant,
    interval: embassy_time::Duration,
) -> (embassy_time::Instant, u32) {
    let now = embassy_time::Instant::now();
    let interval_ticks = interval.as_ticks().max(1);
    let elapsed_ticks = now.as_ticks().saturating_sub(deadline.as_ticks());
    let periods = 1 + elapsed_ticks.saturating_sub(interval_ticks) / interval_ticks;
    (
        deadline + interval * periods as u32,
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
        let mut next_deadline = embassy_time::Instant::now() + interval;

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

        let task = $task_fn(&TASK_HANDLE, $( $args ),* ).expect("Failed to create task");
        let task_id = task.id();

        unsafe { TASK_HANDLE.set_task_id(task_id); }
        $crate::trace::register_task_handle(task_id, &TASK_HANDLE);
        $spawner.spawn(task);

        #[used]
        #[unsafe(link_section = ".task_handles")]
        static TASK_HANDLE_REF: &'static $crate::task_handle::TaskHandle = &TASK_HANDLE;
    }};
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
