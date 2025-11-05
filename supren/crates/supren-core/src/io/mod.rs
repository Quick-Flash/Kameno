use embassy_time::{Duration, Instant};
use postcard::experimental::max_size::MaxSize;
use serde::{Deserialize, Serialize};

const TWO_POS_SWITCH_MAX_COUNT: usize = 4;
const THREE_POS_SWITCH_MAX_COUNT: usize = 4;

#[derive(Copy, Clone, Debug, Serialize, Deserialize, MaxSize)]
pub enum Active {
    High,
    Low,
}

impl Active {
    #[inline]
    fn is_active(self, bit: bool) -> bool {
        matches!((self, bit), (Active::High, true) | (Active::Low, false))
    }
}

const TAP_WINDOW: Duration = Duration::from_millis(200);
const HELD_TIME: Duration = Duration::from_millis(500);
const REPEAT_DELAY: Duration = Duration::from_millis(100);

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum ButtonAction {
    None,
    Pressed,
    Released,
    Tapped,
    DoubleTapped,
    Held,
    HeldRepeating,
}

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum TwoPosSwitchPosition {
    High,
    Low,
}

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum ThreePosSwitchPosition {
    High,
    Middle,
    Low,
}

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum SwitchAction {
    None,
    Moved,
    Tapped,
    DoubleTapped,
}

#[derive(Copy, Clone, Debug)]
pub struct TwoPositionState {
    pub position: TwoPosSwitchPosition,
    pub action: SwitchAction,
    pub switched: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct ThreePositionState {
    pub position: ThreePosSwitchPosition,
    pub action: SwitchAction,
    pub switched: bool,
}

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum EncoderAction {
    ClockwiseBetween,
    CounterClockwiseBetween,
    ClockwiseDetent,
    CounterClockwiseDetent,
    None,
}

// Organized state groups
#[derive(Copy, Clone)]
pub struct UIControls {
    pub left: ButtonAction,
    pub up: ButtonAction,
    pub right: ButtonAction,
    pub down: ButtonAction,
    pub center: ButtonAction,
    pub encoder: EncoderAction,
}

#[derive(Copy, Clone)]
pub struct TrimButtons {
    pub roll_up: ButtonAction,
    pub roll_down: ButtonAction,
    pub pitch_up: ButtonAction,
    pub pitch_down: ButtonAction,
    pub yaw_up: ButtonAction,
    pub yaw_down: ButtonAction,
    pub throttle_up: ButtonAction,
    pub throttle_down: ButtonAction,
}

#[derive(Copy, Clone, Debug)]
pub struct Switches {
    pub two_pos: [TwoPositionState; TWO_POS_SWITCH_MAX_COUNT],
    pub three_pos: [ThreePositionState; THREE_POS_SWITCH_MAX_COUNT],
}

#[derive(Copy, Clone)]
pub struct RadioIOState {
    pub ui: UIControls,
    pub trims: TrimButtons,
    pub switches: Switches,
}

impl RadioIOState {
    pub fn empty() -> RadioIOState {
        RadioIOState {
            ui: UIControls {
                left: ButtonAction::None,
                up: ButtonAction::None,
                right: ButtonAction::None,
                down: ButtonAction::None,
                center: ButtonAction::None,
                encoder: EncoderAction::None,
            },
            trims: TrimButtons {
                roll_up: ButtonAction::None,
                roll_down: ButtonAction::None,
                pitch_up: ButtonAction::None,
                pitch_down: ButtonAction::None,
                yaw_up: ButtonAction::None,
                yaw_down: ButtonAction::None,
                throttle_up: ButtonAction::None,
                throttle_down: ButtonAction::None,
            },
            switches: Switches {
                two_pos: [TwoPositionState {
                    position: TwoPosSwitchPosition::Low,
                    action: SwitchAction::None,
                    switched: false,
                }; TWO_POS_SWITCH_MAX_COUNT],
                three_pos: [ThreePositionState {
                    position: ThreePosSwitchPosition::Low,
                    action: SwitchAction::None,
                    switched: false,
                }; THREE_POS_SWITCH_MAX_COUNT],
            },
        }
    }
}

struct DoubleTapDetector {
    last_release_time: Instant,
    waiting_for_second_tap: bool,
}

impl DoubleTapDetector {
    fn new(now: Instant) -> Self {
        DoubleTapDetector {
            last_release_time: now,
            waiting_for_second_tap: false,
        }
    }

    /// Call when a release event happens (button release, switch return to original)
    /// Returns: (should_wait_for_double, is_double_tap)
    fn on_release(&mut self, now: Instant) -> (bool, bool) {
        let time_since_last_release = now.duration_since(self.last_release_time);

        if self.waiting_for_second_tap && time_since_last_release < TAP_WINDOW {
            // This is the second tap - it's a double tap!
            self.waiting_for_second_tap = false;
            self.last_release_time = now;
            (false, true)
        } else {
            // This is the first tap - start waiting to see if there's a second one
            self.waiting_for_second_tap = true;
            self.last_release_time = now;
            (true, false)
        }
    }

    /// Call on timer updates to check if we should report a single tap
    /// Returns: is_single_tap
    fn on_timer(&mut self, now: Instant) -> bool {
        if self.waiting_for_second_tap {
            let time_since_last_release = now.duration_since(self.last_release_time);
            if time_since_last_release >= TAP_WINDOW {
                self.waiting_for_second_tap = false;
                return true;
            }
        }
        false
    }

    fn cancel_waiting(&mut self) {
        self.waiting_for_second_tap = false;
    }
}

struct Button {
    press_start_time: Instant,
    last_repeat_time: Instant,
    is_pressed: bool,
    held_triggered: bool,
    tap_detector: DoubleTapDetector,
}

impl Button {
    fn new(now: Instant) -> Button {
        Button {
            press_start_time: now,
            last_repeat_time: now,
            is_pressed: false,
            held_triggered: false,
            tap_detector: DoubleTapDetector::new(now),
        }
    }

    fn update_input(&mut self, is_pressed: bool, now: Instant) -> ButtonAction {
        let was_pressed = self.is_pressed;
        let mut action = ButtonAction::None;

        if is_pressed != was_pressed {
            if is_pressed {
                action = ButtonAction::Pressed;
                self.press_start_time = now;
                self.held_triggered = false;
            } else {
                // Button released
                action = ButtonAction::Released;
                let press_duration = now.duration_since(self.press_start_time);

                // Only detect taps if it was a quick press (not held)
                if press_duration < HELD_TIME {
                    let (_, is_double_tap) = self.tap_detector.on_release(now);
                    if is_double_tap {
                        action = ButtonAction::DoubleTapped;
                    }
                }
            }
            self.is_pressed = is_pressed;
        }
        action
    }

    fn update_time(&mut self, now: Instant) -> ButtonAction {
        let mut action = ButtonAction::None;

        if self.is_pressed {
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
        } else {
            // Check if tap window expired and we should report a single tap
            if self.tap_detector.on_timer(now) {
                action = ButtonAction::Tapped;
            }
        }
        action
    }
}

struct TwoPositionSwitch {
    previous_position: TwoPosSwitchPosition,
    tap_detector: DoubleTapDetector,
}

impl TwoPositionSwitch {
    fn new(now: Instant) -> TwoPositionSwitch {
        TwoPositionSwitch {
            previous_position: TwoPosSwitchPosition::Low,
            tap_detector: DoubleTapDetector::new(now),
        }
    }

    fn update_input(&mut self, position: TwoPosSwitchPosition, now: Instant) -> TwoPositionState {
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

    fn update_time(&mut self, now: Instant) -> TwoPositionState {
        self.tap_detector.on_timer(now);

        TwoPositionState {
            position: self.previous_position,
            action: SwitchAction::None,
            switched: false,
        }
    }
}

struct ThreePosSwitch {
    previous_position: ThreePosSwitchPosition,
    original_position: ThreePosSwitchPosition,
    tap_detector: DoubleTapDetector,
}

impl ThreePosSwitch {
    fn new(now: Instant) -> ThreePosSwitch {
        ThreePosSwitch {
            previous_position: ThreePosSwitchPosition::Middle,
            original_position: ThreePosSwitchPosition::Middle,
            tap_detector: DoubleTapDetector::new(now),
        }
    }

    fn update_input(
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

    fn update_time(&mut self, now: Instant) -> ThreePositionState {
        self.tap_detector.on_timer(now);

        ThreePositionState {
            position: self.previous_position,
            action: SwitchAction::None,
            switched: false,
        }
    }
}

pub struct Encoder {
    last_state: u8,
    progress: i8, // -2..2 used to track a full rotation section
}

impl Encoder {
    pub fn new() -> Self {
        Self {
            last_state: 0,
            progress: 0,
        }
    }

    pub fn update(&mut self, a: bool, b: bool) -> EncoderAction {
        let current = ((a as u8) << 1) | (b as u8);
        let last = self.last_state;
        self.last_state = current;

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

// Configuration structs (no state)
#[derive(Copy, Clone, Debug, Serialize, Deserialize, MaxSize)]
pub struct InputConfig {
    pub pin: u8,
    pub active: Active,
}

// Organized config groups - now serializable
#[derive(Copy, Clone, Debug, Serialize, Deserialize, MaxSize)]
pub struct UIButtonsConfig {
    pub left: InputConfig,
    pub up: InputConfig,
    pub right: InputConfig,
    pub down: InputConfig,
    pub center: InputConfig,
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize, MaxSize)]
pub struct TrimButtonsConfig {
    pub roll_up: InputConfig,
    pub roll_down: InputConfig,
    pub pitch_up: InputConfig,
    pub pitch_down: InputConfig,
    pub yaw_up: InputConfig,
    pub yaw_down: InputConfig,
    pub throttle_up: InputConfig,
    pub throttle_down: InputConfig,
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize, MaxSize)]
pub struct TwoPosSwitchConfig {
    pub pin: InputConfig,
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize, MaxSize)]
pub struct ThreePosSwitchConfig {
    pub high: InputConfig,
    pub low: InputConfig,
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize, MaxSize)]
pub struct EncoderConfig {
    pub a: InputConfig,
    pub b: InputConfig,
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize, MaxSize)]
pub struct SwitchesConfig {
    pub two_pos: [TwoPosSwitchConfig; TWO_POS_SWITCH_MAX_COUNT],
    pub three_pos: [ThreePosSwitchConfig; THREE_POS_SWITCH_MAX_COUNT],
}

// Consolidated configuration - now uses organized structs directly
#[derive(Serialize, Deserialize, MaxSize, Copy, Clone, Debug)]
pub struct RadioIOConfig {
    pub ui: UIButtonsConfig,
    pub encoder: EncoderConfig,
    pub trims: TrimButtonsConfig,
    pub switches: SwitchesConfig,
}

impl RadioIOConfig {
    pub const fn new(
        ui: UIButtonsConfig,
        encoder: EncoderConfig,
        trims: TrimButtonsConfig,
        switches: SwitchesConfig,
    ) -> Self {
        RadioIOConfig {
            ui,
            encoder,
            trims,
            switches,
        }
    }
}

// RadioIO now only holds state
pub struct RadioIO {
    // State only - organized same way as output
    ui_buttons: [Button; 5],
    encoder: Encoder,
    trim_buttons: [Button; 8],
    two_pos_switches: [TwoPositionSwitch; TWO_POS_SWITCH_MAX_COUNT],
    three_pos_switches: [ThreePosSwitch; THREE_POS_SWITCH_MAX_COUNT],
}

impl RadioIO {
    pub fn new(now: Instant) -> Self {
        RadioIO {
            ui_buttons: core::array::from_fn(|_| Button::new(now)),
            encoder: Encoder::new(),
            trim_buttons: core::array::from_fn(|_| Button::new(now)),
            two_pos_switches: core::array::from_fn(|_| TwoPositionSwitch::new(now)),
            three_pos_switches: core::array::from_fn(|_| ThreePosSwitch::new(now)),
        }
    }

    // Unified helper to extract bit and apply active logic
    #[inline]
    fn apply_active(io: u32, cfg: &InputConfig) -> bool {
        let bit = (io >> cfg.pin) & 1 != 0;
        cfg.active.is_active(bit)
    }

    #[inline]
    fn decode_button(io: u32, cfg: &InputConfig) -> bool {
        Self::apply_active(io, cfg)
    }

    #[inline]
    fn decode_two_pos(io: u32, cfg: &TwoPosSwitchConfig) -> TwoPosSwitchPosition {
        if Self::apply_active(io, &cfg.pin) {
            TwoPosSwitchPosition::High
        } else {
            TwoPosSwitchPosition::Low
        }
    }

    #[inline]
    fn decode_three_pos(io: u32, cfg: &ThreePosSwitchConfig) -> ThreePosSwitchPosition {
        let active_high = Self::apply_active(io, &cfg.high);
        let active_low = Self::apply_active(io, &cfg.low);

        match (active_high, active_low) {
            (true, false) => ThreePosSwitchPosition::High,
            (false, true) => ThreePosSwitchPosition::Low,
            _ => ThreePosSwitchPosition::Middle,
        }
    }

    // Generic button update helper
    #[inline]
    fn update_buttons<const N: usize>(
        buttons: &mut [Button; N],
        configs: &[InputConfig; N],
        io: u32,
        io_changed: u32,
        now: Instant,
    ) -> [ButtonAction; N] {
        core::array::from_fn(|i| {
            if (io_changed >> configs[i].pin) & 1 != 0 {
                let pressed = Self::decode_button(io, &configs[i]);
                buttons[i].update_input(pressed, now)
            } else {
                buttons[i].update_time(now)
            }
        })
    }

    // Encoder update helper
    #[inline]
    fn update_encoder(
        encoder: &mut Encoder,
        config: &EncoderConfig,
        io: u32,
        io_changed: u32,
    ) -> EncoderAction {
        let encoder_changed =
            ((io_changed >> config.a.pin) & 1 != 0) || ((io_changed >> config.b.pin) & 1 != 0);

        if encoder_changed {
            let encoder_a = Self::apply_active(io, &config.a);
            let encoder_b = Self::apply_active(io, &config.b);
            encoder.update(encoder_a, encoder_b)
        } else {
            EncoderAction::None
        }
    }

    // Two-position switches update helper
    #[inline]
    fn update_two_pos_switches<const N: usize>(
        switches: &mut [TwoPositionSwitch; N],
        configs: &[TwoPosSwitchConfig; N],
        io: u32,
        io_changed: u32,
        now: Instant,
    ) -> [TwoPositionState; N] {
        core::array::from_fn(|i| {
            let cfg = &configs[i];
            let position = Self::decode_two_pos(io, cfg);
            let changed = (io_changed >> cfg.pin.pin) & 1 != 0;
            if changed {
                switches[i].update_input(position, now)
            } else {
                switches[i].update_time(now)
            }
        })
    }

    // Three-position switches update helper
    #[inline]
    fn update_three_pos_switches<const N: usize>(
        switches: &mut [ThreePosSwitch; N],
        configs: &[ThreePosSwitchConfig; N],
        io: u32,
        io_changed: u32,
        now: Instant,
    ) -> [ThreePositionState; N] {
        core::array::from_fn(|i| {
            let cfg = &configs[i];
            let position = Self::decode_three_pos(io, cfg);
            let changed =
                ((io_changed >> cfg.high.pin) & 1 != 0) || ((io_changed >> cfg.low.pin) & 1 != 0);
            if changed {
                switches[i].update_input(position, now)
            } else {
                switches[i].update_time(now)
            }
        })
    }

    pub fn update(
        &mut self,
        config: &RadioIOConfig,
        io: u32,
        io_changed: u32,
        now: Instant,
    ) -> RadioIOState {
        // Extract config arrays for this update
        let ui_configs = [
            config.ui.left,
            config.ui.up,
            config.ui.right,
            config.ui.down,
            config.ui.center,
        ];

        let trim_configs = [
            config.trims.roll_up,
            config.trims.roll_down,
            config.trims.pitch_up,
            config.trims.pitch_down,
            config.trims.yaw_up,
            config.trims.yaw_down,
            config.trims.throttle_up,
            config.trims.throttle_down,
        ];

        // Update UI buttons
        let ui_actions =
            Self::update_buttons(&mut self.ui_buttons, &ui_configs, io, io_changed, now);

        // Update encoder
        let encoder = Self::update_encoder(&mut self.encoder, &config.encoder, io, io_changed);

        // Update trim buttons
        let trim_actions =
            Self::update_buttons(&mut self.trim_buttons, &trim_configs, io, io_changed, now);

        // Update two-position switches
        let two_pos_switches = Self::update_two_pos_switches(
            &mut self.two_pos_switches,
            &config.switches.two_pos,
            io,
            io_changed,
            now,
        );

        // Update three-position switches
        let three_pos_switches = Self::update_three_pos_switches(
            &mut self.three_pos_switches,
            &config.switches.three_pos,
            io,
            io_changed,
            now,
        );

        RadioIOState {
            ui: UIControls {
                left: ui_actions[0],
                up: ui_actions[1],
                right: ui_actions[2],
                down: ui_actions[3],
                center: ui_actions[4],
                encoder,
            },
            trims: TrimButtons {
                roll_up: trim_actions[0],
                roll_down: trim_actions[1],
                pitch_up: trim_actions[2],
                pitch_down: trim_actions[3],
                yaw_up: trim_actions[4],
                yaw_down: trim_actions[5],
                throttle_up: trim_actions[6],
                throttle_down: trim_actions[7],
            },
            switches: Switches {
                two_pos: two_pos_switches,
                three_pos: three_pos_switches,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_button_press_and_release() {
        let now = Instant::from_micros(0);
        let mut button = Button::new(now);

        // Press button
        let action = button.update_input(true, now);
        assert_eq!(action, ButtonAction::Pressed);

        // Release button
        let action = button.update_input(false, now + Duration::from_millis(100));
        assert_eq!(action, ButtonAction::Released);
    }

    #[test]
    fn test_button_tap() {
        let now = Instant::from_micros(0);
        let mut button = Button::new(now);

        // Quick press and release
        button.update_input(true, now);
        button.update_input(false, now + Duration::from_millis(50));

        // Wait for tap window to expire
        let action = button.update_time(now + Duration::from_millis(250));
        assert_eq!(action, ButtonAction::Tapped);
    }

    #[test]
    fn test_button_double_tap() {
        let now = Instant::from_micros(0);
        let mut button = Button::new(now);

        // First tap
        button.update_input(true, now);
        button.update_input(false, now + Duration::from_millis(50));

        // Second tap within window
        button.update_input(true, now + Duration::from_millis(100));
        let action = button.update_input(false, now + Duration::from_millis(150));

        assert_eq!(action, ButtonAction::DoubleTapped);
    }

    #[test]
    fn test_button_held() {
        let now = Instant::from_micros(0);
        let mut button = Button::new(now);

        // Press button
        button.update_input(true, now);

        // Hold for more than HELD_TIME
        let action = button.update_time(now + Duration::from_millis(600));
        assert_eq!(action, ButtonAction::Held);
    }

    #[test]
    fn test_button_held_repeating() {
        let now = Instant::from_micros(0);
        let mut button = Button::new(now);

        // Press and trigger held
        button.update_input(true, now);
        button.update_time(now + Duration::from_millis(600));

        // Wait for repeat
        let action = button.update_time(now + Duration::from_millis(700));
        assert_eq!(action, ButtonAction::HeldRepeating);
    }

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

        assert_eq!(encoder.update(false, false), EncoderAction::None); // 00
        assert_eq!(encoder.update(false, true), EncoderAction::ClockwiseBetween); // 01
        assert_eq!(
            encoder.update(false, false),
            EncoderAction::CounterClockwiseBetween
        ); // back to 00, no detent
    }

    #[test]
    fn test_encoder_reverse_midway() {
        let mut encoder = Encoder::new();

        assert_eq!(encoder.update(false, false), EncoderAction::None); // 00
        assert_eq!(encoder.update(false, true), EncoderAction::ClockwiseBetween); // 01
        assert_eq!(encoder.update(true, true), EncoderAction::ClockwiseDetent); // 11

        // Reverse direction!
        assert_eq!(
            encoder.update(false, true),
            EncoderAction::CounterClockwiseBetween
        ); // 01

        // Back to detent = no detent event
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

        // Move to high
        let state = switch.update_input(ThreePosSwitchPosition::High, now);
        assert_eq!(state.position, ThreePosSwitchPosition::High);
        assert!(state.switched);

        // Move to low
        let state = switch.update_input(
            ThreePosSwitchPosition::Low,
            now + Duration::from_millis(100),
        );
        assert_eq!(state.position, ThreePosSwitchPosition::Low);
        assert!(state.switched);
    }
}
