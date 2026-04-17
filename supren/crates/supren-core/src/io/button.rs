/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::ButtonAction;
use crate::io::InputConfig;
use crate::io::detector::DoubleTapDetector;
use crate::io::radio_io::InputHelper;
use embassy_time::{Duration, Instant};

const HELD_TIME: Duration = Duration::from_millis(500);
const REPEAT_DELAY: Duration = Duration::from_millis(100);

pub struct Button {
    press_start_time: Instant,
    last_repeat_time: Instant,
    is_pressed: bool,
    held_triggered: bool,
    tap_detector: DoubleTapDetector,
}

impl Button {
    pub fn new(now: Instant) -> Button {
        Button {
            press_start_time: now,
            last_repeat_time: now,
            is_pressed: false,
            held_triggered: false,
            tap_detector: DoubleTapDetector::new(now),
        }
    }

    #[inline]
    pub fn decode(io: u32, cfg: &InputConfig) -> bool {
        InputHelper::apply_active(io, cfg)
    }

    #[inline]
    pub fn update(&mut self, is_pressed: bool, now: Instant) -> ButtonAction {
        let mut action = ButtonAction::None;

        if self.is_pressed != is_pressed {
            self.is_pressed = is_pressed;

            action = self.if_input_changed(is_pressed, now);
        } else if self.is_pressed {
            action = self.if_held_pressed(now);
        } else {
            // Check if tap window expired and we should report a single tap
            if self.tap_detector.on_timer(now) {
                action = ButtonAction::Tapped;
            }
        }

        action
    }

    #[inline]
    fn if_input_changed(&mut self, is_pressed: bool, now: Instant) -> ButtonAction {
        if is_pressed {
            self.press_start_time = now;
            self.held_triggered = false;

            ButtonAction::Pressed
        } else {
            // Button released
            let press_duration = now.duration_since(self.press_start_time);

            // Only detect taps if it was a quick press (not held)
            if press_duration < HELD_TIME {
                let is_double_tap = self.tap_detector.on_release(now);
                if is_double_tap {
                    return ButtonAction::DoubleTapped;
                }
            }

            ButtonAction::Released
        }
    }

    #[inline]
    fn if_held_pressed(&mut self, now: Instant) -> ButtonAction {
        let mut action = ButtonAction::None;
        let press_duration = now.duration_since(self.press_start_time);
        if press_duration >= HELD_TIME {
            if !self.held_triggered {
                action = ButtonAction::Held;
                self.held_triggered = true;
                self.last_repeat_time = now;
                // Cancel any tap detection since this is a hold
                self.tap_detector.cancel_waiting();
            } else {
                let time_since_repeat = now.duration_since(self.last_repeat_time);
                if time_since_repeat >= REPEAT_DELAY {
                    action = ButtonAction::HeldRepeating;
                    self.last_repeat_time = now;
                }
            }
        }

        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_button_press_and_release() {
        let now = Instant::from_micros(0);
        let mut button = Button::new(now);

        let action = button.update(true, now);
        assert_eq!(action, ButtonAction::Pressed);

        let action = button.update(false, now + Duration::from_millis(100));
        assert_eq!(action, ButtonAction::Released);
    }

    #[test]
    fn test_button_tap() {
        let now = Instant::from_micros(0);
        let mut button = Button::new(now);

        button.update(true, now);
        button.update(false, now + Duration::from_millis(50));

        let action = button.update(false, now + Duration::from_millis(250));
        assert_eq!(action, ButtonAction::Tapped);
    }

    #[test]
    fn test_button_double_tap() {
        let now = Instant::from_micros(0);
        let mut button = Button::new(now);

        button.update(true, now);
        button.update(false, now + Duration::from_millis(50));

        button.update(true, now + Duration::from_millis(100));
        let action = button.update(false, now + Duration::from_millis(150));

        assert_eq!(action, ButtonAction::DoubleTapped);
    }

    #[test]
    fn test_button_held() {
        let now = Instant::from_micros(0);
        let mut button = Button::new(now);

        button.update(true, now);

        let action = button.update(true, now + Duration::from_millis(600));
        assert_eq!(action, ButtonAction::Held);
    }

    #[test]
    fn test_button_held_repeating() {
        let now = Instant::from_micros(0);
        let mut button = Button::new(now);

        button.update(true, now);
        button.update(true, now + Duration::from_millis(600));

        let action = button.update(true, now + Duration::from_millis(700));
        assert_eq!(action, ButtonAction::HeldRepeating);
    }

    #[test]
    fn test_button_held_cancels_tap_detection() {
        let now = Instant::from_micros(0);
        let mut button = Button::new(now);

        // Press and hold
        button.update(true, now);
        let action = button.update(true, now + Duration::from_millis(600));
        assert_eq!(action, ButtonAction::Held);

        // Release after hold
        button.update(false, now + Duration::from_millis(700));

        // Waiting should not produce a tap
        let action = button.update(false, now + Duration::from_millis(1000));
        assert_eq!(action, ButtonAction::None);
    }

    #[test]
    fn test_button_double_tap_timeout() {
        let now = Instant::from_micros(0);
        let mut button = Button::new(now);

        // First tap
        button.update(true, now);
        button.update(false, now + Duration::from_millis(50));

        // Wait past tap window
        let action = button.update(false, now + Duration::from_millis(250));
        assert_eq!(action, ButtonAction::Tapped);

        // Second press too late
        button.update(true, now + Duration::from_millis(300));
        button.update(false, now + Duration::from_millis(350));

        // Should eventually produce another single tap, not double
        let action = button.update(false, now + Duration::from_millis(600));
        assert_eq!(action, ButtonAction::Tapped);
    }

    #[test]
    fn test_button_rapid_press_release() {
        let now = Instant::from_micros(0);
        let mut button = Button::new(now);

        // Very rapid press/release cycles
        for i in 0..5 {
            let t = now + Duration::from_millis(i * 10);
            let action = button.update(true, t);
            assert_eq!(action, ButtonAction::Pressed);

            let action = button.update(false, t + Duration::from_millis(5));
            // First release is Released, second is DoubleTapped
            assert!(matches!(
                action,
                ButtonAction::Released | ButtonAction::DoubleTapped
            ));
        }
    }

    #[test]
    fn test_button_held_multiple_repeats() {
        let now = Instant::from_micros(0);
        let mut button = Button::new(now);

        button.update(true, now);

        // Trigger held
        let action = button.update(true, now + Duration::from_millis(600));
        assert_eq!(action, ButtonAction::Held);

        // Multiple repeats
        let action = button.update(true, now + Duration::from_millis(700));
        assert_eq!(action, ButtonAction::HeldRepeating);

        let action = button.update(true, now + Duration::from_millis(800));
        assert_eq!(action, ButtonAction::HeldRepeating);

        let action = button.update(true, now + Duration::from_millis(900));
        assert_eq!(action, ButtonAction::HeldRepeating);

        // Check that repeat delay is respected
        let action = button.update(true, now + Duration::from_millis(950));
        assert_eq!(action, ButtonAction::None);
    }

    #[test]
    fn test_button_press_near_held_threshold() {
        let now = Instant::from_micros(0);
        let mut button = Button::new(now);

        button.update(true, now);

        // Just before held threshold
        let action = button.update(true, now + Duration::from_millis(499));
        assert_eq!(action, ButtonAction::None);

        // Release just before it becomes held
        let action = button.update(false, now + Duration::from_millis(499));
        assert_eq!(action, ButtonAction::Released);

        // Should still detect tap
        let action = button.update(false, now + Duration::from_millis(700));
        assert_eq!(action, ButtonAction::Tapped);
    }

    #[test]
    fn test_button_double_tap_returns_immediately() {
        let now = Instant::from_micros(0);
        let mut button = Button::new(now);

        // First tap
        button.update(true, now);
        button.update(false, now + Duration::from_millis(50));

        // Second tap within window - should return DoubleTapped immediately
        button.update(true, now + Duration::from_millis(100));
        let action = button.update(false, now + Duration::from_millis(150));

        // Verify it's DoubleTapped, not Released
        assert_eq!(action, ButtonAction::DoubleTapped);

        // Ensure tap detector is reset (no subsequent tap reported)
        let action = button.update(false, now + Duration::from_millis(400));
        assert_eq!(action, ButtonAction::None);
    }
}
