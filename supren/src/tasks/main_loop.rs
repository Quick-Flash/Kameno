/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::boards::{THREE_POS_SWITCH_MAX_COUNT, TWO_POS_SWITCH_MAX_COUNT};
use crate::boards::{
    get_cached_active_profiles, get_cached_global_settings, update_and_queue_profiles,
};
use crate::tasks::display::DisplayChannel;
use crate::tasks::mcp23017::IO_STATE;
use embassy_sync::channel::Channel;
use embassy_time::Instant;
use supren_core::telemetry::update_system_telemetry;
use supren_core::{App, AppConfig, DisplayData, RadioIOState};
use task_runtime::periodic_task;
use task_runtime::task_handle::TaskHandle;

pub static DISPLAY_CHANNEL: DisplayChannel = Channel::new();

#[embassy_executor::task]
pub async fn main_loop_task(handle: &'static TaskHandle) {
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

    let sender = DISPLAY_CHANNEL.sender();
    let mut io_state: RadioIOState<TWO_POS_SWITCH_MAX_COUNT, THREE_POS_SWITCH_MAX_COUNT> =
        RadioIOState::empty();

    defmt::info!("main_loop_task started, target fps={}", app.target_fps());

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

        // Get latest IO state
        if let Some(new_state) = IO_STATE.try_take() {
            io_state = new_state;
        }

        // Send data to display
        let data = DisplayData {
            counter: app.counter(),
            target_fps: app.target_fps(),
            target_frame_us: app.target_frame_us(),
            io_state,
        };
        sender.try_send(data).ok();
    });
}
