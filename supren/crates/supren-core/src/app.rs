use embassy_time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
pub struct AppConfig {
    pub target_fps: u16,
    pub auto_save_interval_secs: u64,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            target_fps: 60,
            auto_save_interval_secs: 10,
        }
    }
}

pub struct AppState {
    pub counter: u32,
    pub last_frame_duration_us: u32,
}

impl AppState {
    pub fn new(initial_counter: u32) -> Self {
        Self {
            counter: initial_counter,
            last_frame_duration_us: 1000,
        }
    }
}

pub struct App {
    config: AppConfig,
    state: AppState,
    target_frame_duration: Duration,
    last_save_instant: Instant,
}

impl App {
    pub fn new(config: AppConfig, initial_counter: u32, now: Instant) -> Self {
        let target_frame_duration =
            Duration::from_micros((1_000_000 / config.target_fps as u32) as u64);

        Self {
            config,
            state: AppState::new(initial_counter),
            target_frame_duration,
            last_save_instant: now,
        }
    }

    /// Returns true if counter should be saved based on elapsed time
    pub fn should_save(&mut self, now: Instant) -> bool {
        let elapsed = now - self.last_save_instant;
        let save_interval = Duration::from_secs(self.config.auto_save_interval_secs);
        if elapsed >= save_interval {
            self.last_save_instant = now;
            true
        } else {
            false
        }
    }

    /// Update the app state for one frame
    pub fn update(&mut self) {
        self.state.counter = self.state.counter.wrapping_add(1);
    }

    /// Record how long the last frame took
    pub fn record_frame_time(&mut self, duration_us: u32) {
        self.state.last_frame_duration_us = duration_us.max(1);
    }

    pub fn counter(&self) -> u32 {
        self.state.counter
    }

    pub fn set_counter(&mut self, counter: u32) {
        self.state.counter = counter;
    }

    pub fn last_frame_duration_us(&self) -> u32 {
        self.state.last_frame_duration_us
    }

    pub fn target_fps(&self) -> u16 {
        self.config.target_fps
    }

    pub fn target_frame_duration(&self) -> Duration {
        self.target_frame_duration
    }

    pub fn target_frame_us(&self) -> u64 {
        self.target_frame_duration.as_micros()
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    #[test]
    fn test_counter_increments() {
        let mut app = App::new(AppConfig::default(), 0, Instant::from_micros(0));

        app.update();
        assert_eq!(app.counter(), 1);

        app.update();
        assert_eq!(app.counter(), 2);
    }

    #[test]
    fn test_counter_wraps() {
        let mut app = App::new(AppConfig::default(), u32::MAX, Instant::from_micros(0));

        app.update();
        assert_eq!(app.counter(), 0);
    }

    #[test]
    fn test_should_save() {
        let start = Instant::from_micros(0);
        let mut app = App::new(
            AppConfig {
                auto_save_interval_secs: 10,
                ..Default::default()
            },
            0,
            start,
        );

        assert!(!app.should_save(Instant::from_micros(5_000_000))); // 5 seconds
        assert!(app.should_save(app.last_save_instant + Duration::from_micros(10_000_000))); // 10 seconds
        assert!(app.should_save(app.last_save_instant + Duration::from_micros(15_000_000))); // 15 seconds
    }

    #[test]
    fn test_frame_time_recording() {
        let mut app = App::new(AppConfig::default(), 0, Instant::from_micros(0));

        app.record_frame_time(5000);
        assert_eq!(app.last_frame_duration_us(), 5000);

        // Zero should become 1
        app.record_frame_time(0);
        assert_eq!(app.last_frame_duration_us(), 1);
    }

    #[test]
    fn test_target_frame_calculation() {
        let config = AppConfig {
            target_fps: 60,
            auto_save_interval_secs: 10,
        };
        let app = App::new(config, 0, Instant::from_micros(0));

        // 60 FPS = 16,666 microseconds per frame
        assert_eq!(app.target_frame_us(), 16_666);
    }
}
