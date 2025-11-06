// TODO RENAME/REMOVE THIS

use crate::storage::{
    get_cached_active_profile, get_cached_global_settings, update_and_store_active_profile,
};
use crate::tasks::DisplayChannel;
use crate::tasks::mcp23017::IO_STATE;
use embassy_sync::channel::Channel;
use embassy_time::{Instant, Timer};
use supren_core::{App, AppConfig, DisplayData, RadioIOState};

pub static DISPLAY_CHANNEL: DisplayChannel = Channel::new();

#[embassy_executor::task]
pub async fn main_loop_task() {
    // Get settings from storage
    let settings = get_cached_global_settings();
    let initial_counter = get_cached_active_profile().counter;

    // Create app config
    let config = AppConfig {
        target_fps: settings.target_fps,
        auto_save_interval_secs: settings.auto_save_interval as u64,
    };

    // Create the app (pure business logic)
    let mut app = App::new(config, initial_counter, Instant::now());

    let sender = DISPLAY_CHANNEL.sender();
    let mut io_state: RadioIOState = RadioIOState::empty();

    let mut next_update_instant = Instant::now();

    loop {
        let frame_start = Instant::now();

        // Update app logic
        app.update();

        // Check if we should save
        if app.should_save(Instant::now()) {
            update_and_store_active_profile(|profile| {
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
            work_time_us: app.last_frame_duration_us(),
            target_fps: app.target_fps(),
            target_frame_us: app.target_frame_us(),
            io_state,
        };
        sender.try_send(data).ok();

        next_update_instant += app.target_frame_duration();
        Timer::at(next_update_instant).await;

        // Record frame timing
        let time_spent_us = frame_start.elapsed().as_micros() as u32;
        app.record_frame_time(time_spent_us);
    }
}
