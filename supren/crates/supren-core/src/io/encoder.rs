/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::EncoderAction;
use supren_no_panic::no_panic;

#[derive(Default)]
pub struct Encoder {
    last_state: u8,
    progress: i8, // -2..2 used to track a full rotation section
}

impl Encoder {
    #[no_panic]
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    #[no_panic]
    pub fn update(&mut self, a: bool, b: bool) -> EncoderAction {
        let current = ((a as u8) << 1) | (b as u8);
        let last = self.last_state;
        self.last_state = current;

        if self.last_state == last {
            return EncoderAction::None;
        }

        let is_detent = current == 0b00 || current == 0b11;

        let delta = match (last, current) {
            // CW transitions
            (0b00, 0b01) | (0b01, 0b11) | (0b11, 0b10) | (0b10, 0b00) => 1,

            // CCW transitions
            (0b00, 0b10) | (0b10, 0b11) | (0b11, 0b01) | (0b01, 0b00) => -1,

            _ => 0,
        };

        // No movement ⇒ no event
        if delta == 0 {
            return EncoderAction::None;
        }

        self.progress += delta;
        // Between-detents events
        if !is_detent {
            return if delta > 0 {
                EncoderAction::ClockwiseBetween
            } else {
                EncoderAction::CounterClockwiseBetween
            };
        }

        // Only fire a detent if full detent cycle achieved
        if self.progress >= 2 {
            self.progress = 0;
            return EncoderAction::ClockwiseDetent;
        } else if self.progress <= -2 {
            self.progress = 0;
            return EncoderAction::CounterClockwiseDetent;
        }

        // Return to detent without enough motion → reset progress, no detent event
        let action = if delta == 1 {
            EncoderAction::ClockwiseBetween
        } else {
            EncoderAction::CounterClockwiseBetween
        };

        self.progress = 0;
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encoder_clockwise() {
        let mut encoder = Encoder::new();

        assert_eq!(encoder.update(false, false), EncoderAction::None);
        assert_eq!(encoder.update(false, true), EncoderAction::ClockwiseBetween);
        assert_eq!(encoder.update(true, true), EncoderAction::ClockwiseDetent);
        assert_eq!(encoder.update(true, false), EncoderAction::ClockwiseBetween);
        assert_eq!(encoder.update(false, false), EncoderAction::ClockwiseDetent);
    }

    #[test]
    fn test_encoder_counter_clockwise() {
        let mut encoder = Encoder::new();

        assert_eq!(encoder.update(false, false), EncoderAction::None);
        assert_eq!(
            encoder.update(true, false),
            EncoderAction::CounterClockwiseBetween
        );
        assert_eq!(
            encoder.update(true, true),
            EncoderAction::CounterClockwiseDetent
        );
        assert_eq!(
            encoder.update(false, true),
            EncoderAction::CounterClockwiseBetween
        );
        assert_eq!(
            encoder.update(false, false),
            EncoderAction::CounterClockwiseDetent
        );
    }

    #[test]
    fn test_encoder_no_partial_detent() {
        let mut encoder = Encoder::new();

        assert_eq!(encoder.update(false, false), EncoderAction::None);
        assert_eq!(encoder.update(false, true), EncoderAction::ClockwiseBetween);
        assert_eq!(
            encoder.update(false, false),
            EncoderAction::CounterClockwiseBetween
        );
    }

    #[test]
    fn test_encoder_reverse_midway() {
        let mut encoder = Encoder::new();

        assert_eq!(encoder.update(false, false), EncoderAction::None);
        assert_eq!(encoder.update(false, true), EncoderAction::ClockwiseBetween);
        assert_eq!(encoder.update(true, true), EncoderAction::ClockwiseDetent);

        assert_eq!(
            encoder.update(false, true),
            EncoderAction::CounterClockwiseBetween
        );

        assert_eq!(
            encoder.update(false, false),
            EncoderAction::CounterClockwiseDetent
        );
    }

    #[test]
    fn test_encoder_wiggle_between_both() {
        let mut encoder = Encoder::new();

        assert_eq!(encoder.update(false, false), EncoderAction::None);
        assert_eq!(encoder.update(false, true), EncoderAction::ClockwiseBetween);
        assert_eq!(
            encoder.update(false, false),
            EncoderAction::CounterClockwiseBetween
        );
    }

    #[test]
    fn test_encoder_full_cw_rotation() {
        let mut encoder = Encoder::new();

        // Complete two full detent cycles clockwise
        assert_eq!(encoder.update(false, false), EncoderAction::None);
        assert_eq!(encoder.update(false, true), EncoderAction::ClockwiseBetween);
        assert_eq!(encoder.update(true, true), EncoderAction::ClockwiseDetent);
        assert_eq!(encoder.update(true, false), EncoderAction::ClockwiseBetween);
        assert_eq!(encoder.update(false, false), EncoderAction::ClockwiseDetent);

        // Second cycle
        assert_eq!(encoder.update(false, true), EncoderAction::ClockwiseBetween);
        assert_eq!(encoder.update(true, true), EncoderAction::ClockwiseDetent);
    }

    #[test]
    fn test_encoder_full_ccw_rotation() {
        let mut encoder = Encoder::new();

        // Complete two full detent cycles counter-clockwise
        assert_eq!(encoder.update(false, false), EncoderAction::None);
        assert_eq!(
            encoder.update(true, false),
            EncoderAction::CounterClockwiseBetween
        );
        assert_eq!(
            encoder.update(true, true),
            EncoderAction::CounterClockwiseDetent
        );
        assert_eq!(
            encoder.update(false, true),
            EncoderAction::CounterClockwiseBetween
        );
        assert_eq!(
            encoder.update(false, false),
            EncoderAction::CounterClockwiseDetent
        );

        // Second cycle
        assert_eq!(
            encoder.update(true, false),
            EncoderAction::CounterClockwiseBetween
        );
        assert_eq!(
            encoder.update(true, true),
            EncoderAction::CounterClockwiseDetent
        );
    }

    #[test]
    fn test_encoder_bounce_at_detent() {
        let mut encoder = Encoder::new();

        // Arrive at detent
        assert_eq!(encoder.update(false, false), EncoderAction::None);
        assert_eq!(encoder.update(false, true), EncoderAction::ClockwiseBetween);
        assert_eq!(encoder.update(true, true), EncoderAction::ClockwiseDetent);

        // Bounce back and forth at detent (noise)
        assert_eq!(
            encoder.update(false, true),
            EncoderAction::CounterClockwiseBetween
        );
        assert_eq!(encoder.update(true, true), EncoderAction::ClockwiseBetween);
        assert_eq!(
            encoder.update(false, true),
            EncoderAction::CounterClockwiseBetween
        );
        assert_eq!(encoder.update(true, true), EncoderAction::ClockwiseBetween);
    }

    #[test]
    fn test_encoder_incomplete_transitions() {
        let mut encoder = Encoder::new();

        // Start transition but don't complete
        assert_eq!(encoder.update(false, false), EncoderAction::None);
        assert_eq!(encoder.update(false, true), EncoderAction::ClockwiseBetween);

        // Jump to different state (simulating noise)
        assert_eq!(encoder.update(true, false), EncoderAction::None);

        // Should still function correctly after noise
        assert_eq!(encoder.update(false, false), EncoderAction::ClockwiseDetent);
    }

    #[test]
    fn test_encoder_alternating_directions() {
        let mut encoder = Encoder::new();

        // CW then CCW repeatedly
        assert_eq!(encoder.update(false, false), EncoderAction::None);

        // One CW step
        assert_eq!(encoder.update(false, true), EncoderAction::ClockwiseBetween);

        // Reverse immediately
        assert_eq!(
            encoder.update(false, false),
            EncoderAction::CounterClockwiseBetween
        );

        // CCW step
        assert_eq!(
            encoder.update(true, false),
            EncoderAction::CounterClockwiseBetween
        );

        // Reverse again
        assert_eq!(
            encoder.update(false, false),
            EncoderAction::ClockwiseBetween
        );
    }

    #[test]
    fn test_encoder_no_duplicate_states() {
        let mut encoder = Encoder::new();

        // Update with same state should produce None
        assert_eq!(encoder.update(false, false), EncoderAction::None);
        assert_eq!(encoder.update(false, false), EncoderAction::None);
        assert_eq!(encoder.update(false, false), EncoderAction::None);

        // Make a change
        assert_eq!(encoder.update(false, true), EncoderAction::ClockwiseBetween);

        // Repeat same state
        assert_eq!(encoder.update(false, true), EncoderAction::None);
        assert_eq!(encoder.update(false, true), EncoderAction::None);
    }

    #[test]
    fn test_encoder_progress_tracking() {
        let mut encoder = Encoder::new();

        // Verify that progress accumulates correctly
        assert_eq!(encoder.update(false, false), EncoderAction::None);
        assert_eq!(encoder.progress, 0);

        assert_eq!(encoder.update(false, true), EncoderAction::ClockwiseBetween);
        assert_eq!(encoder.progress, 1);

        assert_eq!(encoder.update(true, true), EncoderAction::ClockwiseDetent);
        assert_eq!(encoder.progress, 0); // Reset after detent
    }
}
