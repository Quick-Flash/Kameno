/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::board_settings::{
    get_cached_active_profiles, get_cached_global_settings, update_and_queue_profiles,
};
use embassy_time::Instant;
use supren_core::telemetry::update_system_telemetry;
use supren_core::{App, AppConfig};
use task_runtime::periodic_task;
use task_runtime::task_handle::TaskHandle;

#[embassy_executor::task]
#[allow(clippy::manual_async_fn)]
pub fn main_loop_task(handle: &'static TaskHandle) -> impl Future<Output = ()> + Send {
    async move {
        // Every task starts pinned to its boot core (see `TaskHeader::pinned`'s
        // doc comment in the vendored embassy-executor); nothing here touches
        // hardware shared with another task's own init, so release immediately.
        // SAFETY: function return type proves complete future is Send.
        unsafe { embassy_executor::raw::release_boot_pin().await };

        // Get settings from storage
        let settings = get_cached_global_settings();
        let initial_counter = get_cached_active_profiles().counter;

        // Create app config
        let config = AppConfig {
            target_fps: settings.target_fps,
            auto_save_interval_secs: settings.auto_save_interval as u64,
        };

        // Create the app (pure business logic)
        let mut app = App::new(config, initial_counter, Instant::now());

        let mut frame: u32 = 0;
        let fps = app.target_fps() as u32;

        periodic_task!(handle = handle, interval_us = app.target_frame_us(), {
            update_system_telemetry();

            // Update app logic
            app.update();

            // Log once per second so defmt output is visible during testing
            frame = frame.wrapping_add(1);
            if frame.is_multiple_of(fps) {
                defmt::info!(
                    "frame={} uptime={}ms counter={}",
                    frame,
                    Instant::now().as_millis(),
                    app.counter()
                );
            }

            // Check if we should save
            if app.should_save(Instant::now()) {
                update_and_queue_profiles(|profile| {
                    profile.counter = app.counter();
                })
                .await
                .unwrap();
            }
        });
    }
}
