/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

pub const fn looprate_to_interval_us(rate_hz: u32) -> u64 {
    1_000_000 / rate_hz as u64
}

/// Periodic task that runs at a fixed loop rate
#[macro_export]
macro_rules! periodic_task {
    (
        handle = $handle:expr,
        looprate = $rate_hz:expr,
        $body:block
    ) => {{
        let interval_us = $crate::macros::looprate_to_interval_us($rate_hz);
        let mut ticker = embassy_time::Ticker::every(embassy_time::Duration::from_micros(interval_us));

        loop {
            $body
            $handle.update_stats();
            ticker.next().await;
        }
    }};

    (
        handle = $handle:expr,
        interval_us = $interval_us:expr,
        $body:block
    ) => {{
        let mut ticker = embassy_time::Ticker::every(embassy_time::Duration::from_micros($interval_us));

        loop {
            $body
            $handle.update_stats();
            ticker.next().await;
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
        core = $core:expr,
        name = $name:expr,
        task = $task_fn:ident ( $( $args:expr ),* $(,)? )
    ) => {{
        static TASK_HANDLE: $crate::task_handle::TaskHandle =
            $crate::task_handle::TaskHandle::new($name, $core);

        let task = $task_fn(&TASK_HANDLE, $( $args ),* ).expect("Failed to create task");
        let task_id = task.id();

        unsafe { TASK_HANDLE.set_task_id(task_id); }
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
        core = $core:expr,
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
                core = $core,
                name = $name,
                task = $task_fn($($args),*)
            );
        )*
    }};
}
