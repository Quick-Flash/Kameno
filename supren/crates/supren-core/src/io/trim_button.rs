/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::io::radio_io::InputHelper;
use crate::io::{InputConfig, TrimButtonAction};
use crate::time::InstantExt;
use embassy_time::{Duration, Instant};
use supren_no_panic::no_panic;

const HELD_TIME: Duration = Duration::from_millis(500);
const REPEAT_DELAY: Duration = Duration::from_millis(100);

pub struct TrimButton {
    press_start_time: Instant,
    last_repeat_time: Instant,
    is_pressed: bool,
    held_triggered: bool,
}

impl TrimButton {
    #[no_panic]
    pub fn new(now: Instant) -> TrimButton {
        TrimButton {
            press_start_time: now,
            last_repeat_time: now,
            is_pressed: false,
            held_triggered: false,
        }
    }

    #[inline]
    #[no_panic]
    pub fn decode(io: u32, cfg: &InputConfig) -> bool {
        InputHelper::apply_active(io, cfg)
    }

    #[inline]
    #[no_panic]
    pub fn update(&mut self, is_pressed: bool, now: Instant) -> TrimButtonAction {
        let mut action = TrimButtonAction::None;

        if self.is_pressed != is_pressed {
            self.is_pressed = is_pressed;
            if is_pressed {
                action = TrimButtonAction::Pressed;
                self.press_start_time = now;
                self.held_triggered = false;
            } else {
                action = TrimButtonAction::Released;
            }
        } else {
            let press_duration = now.wrapping_duration_since(self.press_start_time);
            if press_duration >= HELD_TIME {
                if !self.held_triggered {
                    action = TrimButtonAction::Held;
                    self.held_triggered = true;
                    self.last_repeat_time = now;
                } else {
                    let time_since_repeat = now.wrapping_duration_since(self.last_repeat_time);
                    if time_since_repeat >= REPEAT_DELAY {
                        action = TrimButtonAction::HeldRepeating;
                        self.last_repeat_time = now;
                    }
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
    fn test_trim_button_press_and_release() {
        let now = Instant::from_micros(0);
        let mut button = TrimButton::new(now);

        let action = button.update(true, now);
        assert_eq!(action, TrimButtonAction::Pressed);

        let action = button.update(false, now + Duration::from_millis(100));
        assert_eq!(action, TrimButtonAction::Released);
    }

    #[test]
    fn test_trim_button_no_tap() {
        let now = Instant::from_micros(0);
        let mut button = TrimButton::new(now);

        // Quick press and release
        button.update(true, now);
        button.update(false, now + Duration::from_millis(50));

        // Should NOT generate any tap action
        let action = button.update(false, now + Duration::from_millis(250));
        assert_eq!(action, TrimButtonAction::None);
    }

    #[test]
    fn test_trim_button_held() {
        let now = Instant::from_micros(0);
        let mut button = TrimButton::new(now);

        button.update(true, now);

        let action = button.update(true, now + Duration::from_millis(600));
        assert_eq!(action, TrimButtonAction::Held);
    }

    #[test]
    fn test_trim_button_held_repeating() {
        let now = Instant::from_micros(0);
        let mut button = TrimButton::new(now);

        button.update(true, now);
        button.update(true, now + Duration::from_millis(600));

        let action = button.update(true, now + Duration::from_millis(700));
        assert_eq!(action, TrimButtonAction::HeldRepeating);
    }

    #[test]
    fn test_trim_button_held_multiple_repeats() {
        let now = Instant::from_micros(0);
        let mut button = TrimButton::new(now);

        button.update(true, now);

        let action = button.update(true, now + Duration::from_millis(600));
        assert_eq!(action, TrimButtonAction::Held);

        let action = button.update(true, now + Duration::from_millis(700));
        assert_eq!(action, TrimButtonAction::HeldRepeating);

        let action = button.update(true, now + Duration::from_millis(800));
        assert_eq!(action, TrimButtonAction::HeldRepeating);

        let action = button.update(true, now + Duration::from_millis(900));
        assert_eq!(action, TrimButtonAction::HeldRepeating);
    }

    #[test]
    fn test_trim_button_repeat_timing() {
        let now = Instant::from_micros(0);
        let mut button = TrimButton::new(now);

        button.update(true, now);
        button.update(true, now + Duration::from_millis(600));

        // Just before repeat delay
        let action = button.update(true, now + Duration::from_millis(699));
        assert_eq!(action, TrimButtonAction::None);

        // At repeat delay
        let action = button.update(true, now + Duration::from_millis(700));
        assert_eq!(action, TrimButtonAction::HeldRepeating);
    }
}
