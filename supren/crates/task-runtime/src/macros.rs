pub const fn looprate_to_interval_us(rate_hz: u32) -> u64 {
    1_000_000 / rate_hz as u64
}

/// Periodic task that runs at a fixed loop rate
#[macro_export]
macro_rules! periodic_task {
    (
        handle: $handle:expr,
        looprate: $rate_hz:expr,
        $body:block
    ) => {{
        let interval_us = $crate::macros::looprate_to_interval_us($rate_hz);
        let mut ticker = embassy_time::Ticker::every(embassy_time::Duration::from_micros(interval_us));

        loop {
            let start = embassy_time::Instant::now();

            $body

            let elapsed = start.elapsed().as_micros() as u32;
            $crate::task_handle::update_stats($handle, elapsed).await;

            ticker.next().await;
        }
    }};

    (
        handle: $handle:expr,
        interval_us: $interval_us:expr,
        $body:block
    ) => {{
        let mut ticker = embassy_time::Ticker::every(embassy_time::Duration::from_micros($interval_us));

        loop {
            let start = embassy_time::Instant::now();

            $body

            let elapsed = start.elapsed().as_micros() as u32;
            $crate::task_handle::update_stats($handle, elapsed).await;

            ticker.next().await;
        }
    }};
}

/// Event-driven task that runs when triggered
#[macro_export]
macro_rules! event_task {
    (
        handle: $handle:expr,
        $body:block
    ) => {{
        loop {
            let start = embassy_time::Instant::now();

            $body

            let elapsed = start.elapsed().as_micros() as u32;
            $crate::task_handle::update_stats($handle, elapsed).await;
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
