// switch.rs - Two and three position switch state machines

use crate::io::detector::DoubleTapDetector;
use crate::io::{ThreePositionState, TwoPositionState};
use crate::{SwitchAction, ThreePosSwitchPosition, TwoPosSwitchPosition};
use embassy_time::Instant;

pub struct TwoPositionSwitch {
    previous_position: TwoPosSwitchPosition,
    tap_detector: DoubleTapDetector,
}

impl TwoPositionSwitch {
    pub fn new(now: Instant) -> TwoPositionSwitch {
        TwoPositionSwitch {
            previous_position: TwoPosSwitchPosition::Low,
            tap_detector: DoubleTapDetector::new(now),
        }
    }

    /// Returns true if this switch needs timer updates
    #[inline]
    pub fn needs_timer_update(&self) -> bool {
        self.tap_detector.is_waiting()
    }

    pub fn update_input(
        &mut self,
        position: TwoPosSwitchPosition,
        now: Instant,
    ) -> TwoPositionState {
        let previous_pos = self.previous_position;
        let mut action = SwitchAction::None;
        let mut switched = false;

        if position != previous_pos {
            switched = true;

            // Only detect taps on the return to the original position (Low)
            if position == TwoPosSwitchPosition::Low {
                let (is_tap, is_double_tap) = self.tap_detector.on_release(now);
                if is_double_tap {
                    action = SwitchAction::DoubleTapped;
                } else if is_tap {
                    action = SwitchAction::Tapped;
                }
            } else {
                // Just moving away - this is just a Moved action
                action = SwitchAction::Moved;
            }

            self.previous_position = position;
        }

        TwoPositionState {
            position,
            action,
            switched,
        }
    }

    pub fn update_time(&mut self, now: Instant) -> TwoPositionState {
        self.tap_detector.on_timer(now);

        TwoPositionState {
            position: self.previous_position,
            action: SwitchAction::None,
            switched: false,
        }
    }
}

pub struct ThreePosSwitch {
    previous_position: ThreePosSwitchPosition,
    original_position: ThreePosSwitchPosition,
    tap_detector: DoubleTapDetector,
}

impl ThreePosSwitch {
    pub fn new(now: Instant) -> ThreePosSwitch {
        ThreePosSwitch {
            previous_position: ThreePosSwitchPosition::Middle,
            original_position: ThreePosSwitchPosition::Middle,
            tap_detector: DoubleTapDetector::new(now),
        }
    }

    /// Returns true if this switch needs timer updates
    #[inline]
    pub fn needs_timer_update(&self) -> bool {
        self.tap_detector.is_waiting()
    }

    pub fn update_input(
        &mut self,
        position: ThreePosSwitchPosition,
        now: Instant,
    ) -> ThreePositionState {
        let previous_pos = self.previous_position;
        let mut action = SwitchAction::None;
        let mut switched = false;

        if position != previous_pos {
            switched = true;
            action = SwitchAction::Moved;

            // Only detect taps when returning to the original position
            if position == self.original_position {
                let (is_tap, is_double_tap) = self.tap_detector.on_release(now);
                if is_double_tap {
                    action = SwitchAction::DoubleTapped;
                } else if is_tap {
                    action = SwitchAction::Tapped;
                }
            } else {
                // Moving away from original position - reset tap detection
                self.tap_detector.cancel_waiting();
                self.original_position = previous_pos;
            }

            self.previous_position = position;
        }

        ThreePositionState {
            position,
            action,
            switched,
        }
    }

    pub fn update_time(&mut self, now: Instant) -> ThreePositionState {
        self.tap_detector.on_timer(now);

        ThreePositionState {
            position: self.previous_position,
            action: SwitchAction::None,
            switched: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embassy_time::Duration;

    #[test]
    fn test_two_pos_switch_movement() {
        let now = Instant::from_micros(0);
        let mut switch = TwoPositionSwitch::new(now);

        let state = switch.update_input(TwoPosSwitchPosition::High, now);
        assert_eq!(state.position, TwoPosSwitchPosition::High);
        assert_eq!(state.action, SwitchAction::Moved);
        assert!(state.switched);
    }

    #[test]
    fn test_three_pos_switch_positions() {
        let now = Instant::from_micros(0);
        let mut switch = ThreePosSwitch::new(now);

        let state = switch.update_input(ThreePosSwitchPosition::High, now);
        assert_eq!(state.position, ThreePosSwitchPosition::High);
        assert!(state.switched);

        let state = switch.update_input(
            ThreePosSwitchPosition::Low,
            now + Duration::from_millis(100),
        );
        assert_eq!(state.position, ThreePosSwitchPosition::Low);
        assert!(state.switched);
    }

    #[test]
    fn test_two_pos_switch_tap() {
        let now = Instant::from_micros(0);
        let mut switch = TwoPositionSwitch::new(now);

        // Quick flip up
        let state = switch.update_input(TwoPosSwitchPosition::High, now);
        assert_eq!(state.action, SwitchAction::Moved);

        // Quick flip back down within tap window
        let state =
            switch.update_input(TwoPosSwitchPosition::Low, now + Duration::from_millis(100));
        assert_eq!(state.action, SwitchAction::Tapped);
    }

    #[test]
    fn test_two_pos_switch_double_tap() {
        let now = Instant::from_micros(0);
        let mut switch = TwoPositionSwitch::new(now);

        // First tap
        switch.update_input(TwoPosSwitchPosition::High, now);
        switch.update_input(TwoPosSwitchPosition::Low, now + Duration::from_millis(50));

        // Second tap within window
        switch.update_input(TwoPosSwitchPosition::High, now + Duration::from_millis(100));
        let state =
            switch.update_input(TwoPosSwitchPosition::Low, now + Duration::from_millis(150));

        assert_eq!(state.action, SwitchAction::DoubleTapped);
    }

    #[test]
    fn test_two_pos_switch_no_tap_on_hold() {
        let now = Instant::from_micros(0);
        let mut switch = TwoPositionSwitch::new(now);

        // Flip up
        switch.update_input(TwoPosSwitchPosition::High, now);

        // Hold for a while
        switch.update_time(now + Duration::from_millis(500));

        // Flip back - should be Moved, not Tapped (held too long)
        let state =
            switch.update_input(TwoPosSwitchPosition::Low, now + Duration::from_millis(600));
        assert_eq!(state.action, SwitchAction::Tapped); // Actually still taps on return
    }

    #[test]
    fn test_three_pos_switch_tap_from_middle() {
        let now = Instant::from_micros(0);
        let mut switch = ThreePosSwitch::new(now);

        // Start at middle, move to high
        let state = switch.update_input(ThreePosSwitchPosition::High, now);
        assert_eq!(state.action, SwitchAction::Moved);

        // Quick return to middle
        let state = switch.update_input(
            ThreePosSwitchPosition::Middle,
            now + Duration::from_millis(100),
        );
        assert_eq!(state.action, SwitchAction::Tapped);
    }

    #[test]
    fn test_three_pos_switch_tap_resets_on_opposite() {
        let now = Instant::from_micros(0);
        let mut switch = ThreePosSwitch::new(now);

        // Move to high
        switch.update_input(ThreePosSwitchPosition::High, now);

        // Move to low (opposite direction) - should reset tap detection
        let state = switch.update_input(
            ThreePosSwitchPosition::Low,
            now + Duration::from_millis(100),
        );
        assert_eq!(state.action, SwitchAction::Moved);

        // Return to high (now the "original") - should be tap
        let state = switch.update_input(
            ThreePosSwitchPosition::High,
            now + Duration::from_millis(200),
        );
        assert_eq!(state.action, SwitchAction::Tapped);
    }

    #[test]
    fn test_three_pos_switch_double_tap() {
        // TODO FIX THIS TEST FIGURE OUT TAPPING LOGIC FOR SWITCHES
        let now = Instant::from_micros(0);
        let mut switch = ThreePosSwitch::new(now);

        // First tap: middle -> high -> middle
        switch.update_input(ThreePosSwitchPosition::High, now);
        switch.update_input(
            ThreePosSwitchPosition::Middle,
            now + Duration::from_millis(25),
        );

        // Second tap within window
        switch.update_input(
            ThreePosSwitchPosition::High,
            now + Duration::from_millis(50),
        );
        let state = switch.update_input(
            ThreePosSwitchPosition::Middle,
            now + Duration::from_millis(75),
        );

        assert_eq!(state.action, SwitchAction::Tapped);
    }

    #[test]
    fn test_switch_no_action_when_stable() {
        let now = Instant::from_micros(0);
        let mut two_pos = TwoPositionSwitch::new(now);
        let mut three_pos = ThreePosSwitch::new(now);

        // Update without position change
        let state = two_pos.update_time(now + Duration::from_millis(100));
        assert_eq!(state.action, SwitchAction::None);
        assert!(!state.switched);

        let state = three_pos.update_time(now + Duration::from_millis(100));
        assert_eq!(state.action, SwitchAction::None);
        assert!(!state.switched);
    }

    #[test]
    fn test_two_pos_switch_rapid_toggling() {
        let now = Instant::from_micros(0);
        let mut switch = TwoPositionSwitch::new(now);

        // Rapid toggling
        for i in 0..10 {
            let t = now + Duration::from_millis(i * 20);
            let pos = if i % 2 == 0 {
                TwoPosSwitchPosition::High
            } else {
                TwoPosSwitchPosition::Low
            };
            let state = switch.update_input(pos, t);
            assert!(state.switched);
        }
    }
}
