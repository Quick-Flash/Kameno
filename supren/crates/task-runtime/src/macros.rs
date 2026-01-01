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
        let mut previous_elapsed = 0;

        loop {
            let start = embassy_time::Instant::now();

            $body

            $crate::task_handle::update_stats($handle, previous_elapsed);
            previous_elapsed = start.elapsed().as_ticks() as u32;

            ticker.next().await;
        }
    }};

    (
        handle = $handle:expr,
        interval_us = $interval_us:expr,
        $body:block
    ) => {{
        let mut ticker = embassy_time::Ticker::every(embassy_time::Duration::from_micros($interval_us));
        let mut previous_elapsed = 0;

        loop {
            let start = embassy_time::Instant::now();

            $body

            $crate::task_handle::update_stats($handle, previous_elapsed);
            previous_elapsed = start.elapsed().as_ticks() as u32;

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
        let mut previous_elapsed = 0;

        loop {
            let start = embassy_time::Instant::now();

            $body

            $crate::task_handle::update_stats($handle, previous_elapsed);
            previous_elapsed = start.elapsed().as_ticks() as u32;
        }
    }};
}

#[macro_export]
macro_rules! spawn_task {
    (
        spawner = $spawner:expr,
        core = 0,
        name = $name:expr,
        task = $task_fn:ident ( $( $args:expr ),* $(,)? )
    ) => {{
        static HANDLE: $crate::task_handle::TaskHandle =
            $crate::task_handle::TaskHandle::new($name);

        #[used]
        #[unsafe(link_section = ".tasks.core0")]
        static HANDLE_REF: &'static $crate::task_handle::TaskHandle = &HANDLE;

        $spawner.spawn($task_fn(&HANDLE, $( $args ),* )).unwrap();
    }};

    (
        spawner = $spawner:expr,
        core = 1,
        name = $name:expr,
        task = $task_fn:ident ( $( $args:expr ),* $(,)? )
    ) => {{
        static HANDLE: $crate::task_handle::TaskHandle =
            $crate::task_handle::TaskHandle::new($name);

        #[used]
        #[unsafe(link_section = ".tasks.core1")]
        static HANDLE_REF: &'static $crate::task_handle::TaskHandle = &HANDLE;

        $spawner.spawn($task_fn(&HANDLE, $( $args ),* )).unwrap();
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
        core = $core:tt,
        task_count = $expected:expr,
        tasks = [
            $(
                {
                    name = $name:expr,
                    task = $task_fn:ident ( $($args:expr),* $(,)? )
                }
            ),* $(,)?
        ]
    ) => {{
        const _: [(); $expected] = [(); $crate::__count_tasks!($( { $name } )*)];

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
