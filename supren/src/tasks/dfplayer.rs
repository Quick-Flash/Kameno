/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::boards::get_cached_global_settings;
use crate::driver::dfplayer::{DfPlayer, TimeSource};
use crate::tasks::storage::CACHE_UPDATE_COUNT;
use core::sync::atomic::Ordering;
use embassy_rp::gpio::Input;
use embassy_rp::uart::BufferedUart;
use embassy_time::{Duration, Instant, Timer};
use task_runtime::event_task;
use task_runtime::task_handle::TaskHandle;

/// DFPlayer Mini task. The UART and the busy sense line are constructed in the
/// board's `init_and_spawn` (physical pins chosen at runtime from the stored
/// hardware settings) and handed in already type-erased, so this task is not
/// generic over the pin set.
#[embassy_executor::task]
pub async fn dfplayer_task(
    handle: &'static TaskHandle,
    mut uart: BufferedUart,
    _busy: Input<'static>,
) {
    // now we can create the DFPlayer Mini instance. See driver documentation for more information on the parameters.
    let feedback_enable = true;
    let timeout_ms = 1000;
    let reset_duration_override = None;

    struct MyTimeSource;
    impl TimeSource for MyTimeSource {
        type Instant = Instant;

        fn now(&self) -> Self::Instant {
            Instant::now()
        }

        fn is_elapsed(&self, since: Self::Instant, timeout_ms: u64) -> bool {
            Instant::now().duration_since(since) >= Duration::from_millis(timeout_ms)
        }
    }

    // Create the DFPlayer Mini instance, handing in the UART instance and the TimeSource implementation as well as the other parameters.
    let mut dfplayer = match DfPlayer::new(
        &mut uart,
        feedback_enable,
        timeout_ms,
        MyTimeSource,
        reset_duration_override,
    )
    .await
    {
        Ok(dfplayer) => dfplayer,
        Err(_) => {
            defmt::warn!("Error initializing or no DFPlayer Mini");
            return;
        }
    };

    // Wait for the DFPlayer Mini to initialize
    Timer::after(Duration::from_millis(500)).await;

    let mut last_volume = get_cached_global_settings().volume;
    for _ in 0..10 {
        match dfplayer.set_volume(last_volume).await {
            Ok(_) => break,
            Err(_) => Timer::after_millis(5).await,
        }
    }

    for _ in 0..10 {
        match dfplayer.play_from_folder(1, 1).await {
            Ok(_) => break,
            Err(_) => Timer::after_millis(5).await,
        }
    }

    let mut last_cache_version = CACHE_UPDATE_COUNT.load(Ordering::Relaxed);

    event_task!(handle = handle, {
        Timer::after_millis(500).await;

        let current_version = CACHE_UPDATE_COUNT.load(Ordering::Relaxed);
        if current_version != last_cache_version {
            last_cache_version = current_version;
            let new_volume = ((get_cached_global_settings().volume as f32 / 100.0) * 30.0) as u8;
            if new_volume != last_volume {
                last_volume = new_volume;
                for _ in 0..3 {
                    match dfplayer.set_volume(new_volume).await {
                        Ok(_) => break,
                        Err(_) => Timer::after_millis(5).await,
                    }
                }
            }
        }
    });
}
