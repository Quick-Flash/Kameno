/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::time::InstantExt;
use embassy_time::{Duration, Instant};
use supren_no_panic::no_panic;

const TAP_WINDOW: Duration = Duration::from_millis(200);

pub struct DoubleTapDetector {
    last_release_time: Instant,
    waiting_for_second_tap: bool,
}

impl DoubleTapDetector {
    #[no_panic]
    pub fn new(now: Instant) -> Self {
        DoubleTapDetector {
            last_release_time: now,
            waiting_for_second_tap: false,
        }
    }

    /// Call when a release event happens (button release, switch return to original)
    /// Returns: (is_double_tap)
    #[inline]
    #[no_panic]
    pub fn on_release(&mut self, now: Instant) -> bool {
        let time_since_last_release = now.wrapping_duration_since(self.last_release_time);

        if self.waiting_for_second_tap && time_since_last_release < TAP_WINDOW {
            // This is the second tap - it's a double tap!
            self.waiting_for_second_tap = false;
            self.last_release_time = now;
            true
        } else {
            // This is the first tap - start waiting to see if there's a second one
            self.waiting_for_second_tap = true;
            self.last_release_time = now;
            false
        }
    }

    /// Call on timer updates to check if we should report a single tap
    /// Returns: is_single_tap
    #[inline]
    #[no_panic]
    pub fn on_timer(&mut self, now: Instant) -> bool {
        if self.waiting_for_second_tap {
            let time_since_last_release = now.wrapping_duration_since(self.last_release_time);
            if time_since_last_release >= TAP_WINDOW {
                self.waiting_for_second_tap = false;
                return true;
            }
        }
        false
    }

    #[inline]
    #[no_panic]
    pub fn cancel_waiting(&mut self) {
        self.waiting_for_second_tap = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_tap_detection() {
        let now = Instant::from_micros(0);
        let mut detector = DoubleTapDetector::new(now);

        // First release
        let is_double = detector.on_release(now + Duration::from_millis(50));
        assert!(!is_double);

        // Wait for window to expire
        let is_single = detector.on_timer(now + Duration::from_millis(250));
        assert!(is_single);
    }

    #[test]
    fn test_double_tap_detection() {
        let now = Instant::from_micros(0);
        let mut detector = DoubleTapDetector::new(now);

        // First release
        let is_double = detector.on_release(now + Duration::from_millis(50));
        assert!(!is_double);

        // Second release within window
        let is_double = detector.on_release(now + Duration::from_millis(150));
        assert!(is_double);
    }

    #[test]
    fn test_double_tap_timeout() {
        let now = Instant::from_micros(0);
        let mut detector = DoubleTapDetector::new(now);

        // First release
        detector.on_release(now + Duration::from_millis(50));

        // Wait for window to expire
        let is_single = detector.on_timer(now + Duration::from_millis(300));
        assert!(is_single);

        // Second release too late - should start new tap sequence
        let is_double = detector.on_release(now + Duration::from_millis(400));
        assert!(!is_double);
    }

    #[test]
    fn test_cancel_waiting() {
        let now = Instant::from_micros(0);
        let mut detector = DoubleTapDetector::new(now);

        // Start waiting for second tap
        detector.on_release(now);

        // Cancel it
        detector.cancel_waiting();

        // Timer should not report a tap
        let is_single = detector.on_timer(now + Duration::from_millis(300));
        assert!(!is_single);
    }

    #[test]
    fn test_multiple_double_taps() {
        let now = Instant::from_micros(0);
        let mut detector = DoubleTapDetector::new(now);

        // First double tap
        detector.on_release(now);
        let is_double = detector.on_release(now + Duration::from_millis(100));
        assert!(is_double);

        // Second double tap
        detector.on_release(now + Duration::from_millis(300));
        let is_double = detector.on_release(now + Duration::from_millis(400));
        assert!(is_double);
    }

    #[test]
    fn test_timer_no_false_positives() {
        let now = Instant::from_micros(0);
        let mut detector = DoubleTapDetector::new(now);

        // Timer should not report anything when not waiting
        let is_single = detector.on_timer(now + Duration::from_millis(100));
        assert!(!is_single);

        let is_single = detector.on_timer(now + Duration::from_millis(500));
        assert!(!is_single);
    }
}
