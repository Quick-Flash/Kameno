use core::cmp::PartialEq;
use embassy_time::{Duration, Instant};

const ONE_POS_SWITCH_MAX_COUNT: usize = 6;
const TWO_POS_SWITCH_MAX_COUNT: usize = 6;

pub struct RadioIO {
    left: Button,
    up: Button,
    right: Button,
    down: Button,
    center: Button,
    encoder: Encoder,
    roll_trim_up: Button,
    roll_trim_down: Button,
    pitch_trim_up: Button,
    pitch_trim_down: Button,
    yaw_trim_up: Button,
    yaw_trim_down: Button,
    throttle_trim_up: Button,
    throttle_trim_down: Button,
    two_pos_switches: [Button; ONE_POS_SWITCH_MAX_COUNT],
    three_pos_switches: [ThreePosSwitch; TWO_POS_SWITCH_MAX_COUNT],
}

#[derive(Copy, Clone, PartialEq)]
pub enum ButtonAction {
    None,
    Pressed,      // Triggered once when button becomes active
    Released,     // Triggered once when button becomes inactive
    Tapped,       // Short press and release
    DoubleTapped, // Two taps in quick succession
    Held,         // Continues firing while held after HELD_TIME
}

enum Active {
    High,
    Low,
}

const TAP_WINDOW: Duration = Duration::from_millis(200);
const HELD_TIME: Duration = Duration::from_millis(500);

struct Button {
    io_pin: u8,
    active: Active,
    press_start_time: Instant,
    last_release_time: Instant,
    is_pressed: bool,
    held_triggered: bool,
    waiting_for_double_tap: bool,
}

impl Button {
    fn new(io_pin: u8, active: Active) -> Button {
        Button {
            io_pin,
            active,
            press_start_time: Instant::now(),
            last_release_time: Instant::now(),
            is_pressed: false,
            held_triggered: false,
            waiting_for_double_tap: false,
        }
    }

    fn is_active(&self, io: u32) -> bool {
        let bit = (io >> self.io_pin) & 1 != 0;
        match self.active {
            Active::High => bit,
            Active::Low => !bit,
        }
    }

    fn update(&mut self, io: u32, now: Instant) -> ButtonAction {
        let currently_pressed = self.is_active(io);
        let was_pressed = self.is_pressed;

        let mut action = ButtonAction::None;

        // Check if state changed
        if currently_pressed != was_pressed {
            if currently_pressed {
                // Just pressed
                action = ButtonAction::Pressed;
                self.press_start_time = now;
                self.held_triggered = false;
            } else {
                // Just released
                action = ButtonAction::Released;

                let press_duration = now.duration_since(self.press_start_time);
                let time_since_last_release = now.duration_since(self.last_release_time);

                // Check if this was a tap (short press)
                if press_duration < HELD_TIME {
                    // Check for double tap
                    if self.waiting_for_double_tap && time_since_last_release < TAP_WINDOW {
                        action = ButtonAction::DoubleTapped;
                        self.waiting_for_double_tap = false;
                    } else {
                        // Might be first tap of a double tap, wait to see
                        self.waiting_for_double_tap = true;
                    }
                }

                self.last_release_time = now;
            }
        } else if currently_pressed {
            // Still pressed - check for held
            let press_duration = now.duration_since(self.press_start_time);

            if press_duration >= HELD_TIME {
                action = ButtonAction::Held;
                if !self.held_triggered {
                    self.held_triggered = true;
                    self.waiting_for_double_tap = false; // Cancel any pending double tap
                }
            }
        } else {
            // Still released - check if we should finalize a tap
            let time_since_last_release = now.duration_since(self.last_release_time);

            if self.waiting_for_double_tap && time_since_last_release >= TAP_WINDOW {
                action = ButtonAction::Tapped;
                self.waiting_for_double_tap = false;
            }
        }

        self.is_pressed = currently_pressed;
        action
    }
}

// Two-position switch with full state tracking
#[derive(Copy, Clone)]
pub struct TwoPositionState {
    position: TwoPosSwitchPosition,
    action: SwitchAction,
    switched: bool,
}

#[derive(Copy, Clone, PartialEq)]
pub enum TwoPosSwitchPosition {
    High,
    Low,
}

#[derive(Copy, Clone, PartialEq)]
pub enum SwitchAction {
    None,
    Moved,        // Switch changed position
    Tapped,       // Quick move and back
    DoubleTapped, // Two quick moves and backs
}

struct TwoPositionSwitch {
    io_pin: u8,
    previous_position: TwoPosSwitchPosition,
    last_move_time: Instant,
    last_return_time: Instant,
    waiting_for_double_tap: bool,
}

impl TwoPositionSwitch {
    fn new(io_pin: u8) -> TwoPositionSwitch {
        TwoPositionSwitch {
            io_pin,
            previous_position: TwoPosSwitchPosition::Low,
            last_move_time: Instant::now(),
            last_return_time: Instant::now(),
            waiting_for_double_tap: false,
        }
    }

    fn get_position(&self, io: u32) -> TwoPosSwitchPosition {
        let bit = (io >> self.io_pin) & 1 != 0;
        if bit {
            TwoPosSwitchPosition::High
        } else {
            TwoPosSwitchPosition::Low
        }
    }

    fn update(&mut self, io: u32, now: Instant) -> TwoPositionState {
        let current_pos = self.get_position(io);
        let previous_pos = self.previous_position;

        let mut action = SwitchAction::None;
        let mut switched = false;

        if current_pos != previous_pos {
            switched = true;
            action = SwitchAction::Moved;

            let time_since_last_move = now.duration_since(self.last_move_time);
            let time_since_last_return = now.duration_since(self.last_return_time);

            // Check if this is a return to original position (potential tap)
            if time_since_last_move < TAP_WINDOW {
                // Quick return - this is a tap
                if self.waiting_for_double_tap && time_since_last_return < TAP_WINDOW {
                    action = SwitchAction::DoubleTapped;
                    self.waiting_for_double_tap = false;
                } else {
                    self.waiting_for_double_tap = true;
                    self.last_return_time = now;
                }
            } else {
                // Slow return or move away - just a normal move
                self.waiting_for_double_tap = false;
            }

            self.last_move_time = now;
        } else {
            // No position change - check if we should finalize a tap
            let time_since_last_return = now.duration_since(self.last_return_time);

            if self.waiting_for_double_tap && time_since_last_return >= TAP_WINDOW {
                action = SwitchAction::Tapped;
                self.waiting_for_double_tap = false;
            }
        }

        self.previous_position = current_pos;

        TwoPositionState {
            position: current_pos,
            action,
            switched,
        }
    }
}

// Three-position switch - all three positions are valid states
#[derive(Copy, Clone)]
pub struct ThreePositionState {
    position: ThreePosSwitchPosition,
    action: SwitchAction,
    switched: bool,
}

#[derive(Copy, Clone, PartialEq)]
pub enum ThreePosSwitchPosition {
    High,
    Middle,
    Low,
}

struct ThreePosSwitch {
    io_pin_high: u8,
    io_pin_low: u8,
    previous_position: ThreePosSwitchPosition,
    last_move_time: Instant,
    last_return_time: Instant,
    waiting_for_double_tap: bool,
    original_position: ThreePosSwitchPosition,
}

impl ThreePosSwitch {
    fn new(io_pin_high: u8, io_pin_low: u8) -> ThreePosSwitch {
        ThreePosSwitch {
            io_pin_high,
            io_pin_low,
            previous_position: ThreePosSwitchPosition::Middle,
            last_move_time: Instant::now(),
            last_return_time: Instant::now(),
            waiting_for_double_tap: false,
            original_position: ThreePosSwitchPosition::Middle,
        }
    }

    fn get_position(&self, io: u32) -> ThreePosSwitchPosition {
        let switch_high = (io >> self.io_pin_high) & 1 != 0;
        let switch_low = (io >> self.io_pin_low) & 1 != 0;

        match (switch_high, switch_low) {
            (true, false) => ThreePosSwitchPosition::High,
            (false, true) => ThreePosSwitchPosition::Low,
            _ => ThreePosSwitchPosition::Middle,
        }
    }

    fn update(&mut self, io: u32, now: Instant) -> ThreePositionState {
        let current_pos = self.get_position(io);
        let previous_pos = self.previous_position;

        let mut action = SwitchAction::None;
        let mut switched = false;

        if current_pos != previous_pos {
            switched = true;
            action = SwitchAction::Moved;

            let time_since_last_move = now.duration_since(self.last_move_time);
            let time_since_last_return = now.duration_since(self.last_return_time);

            // Check if this is a return to original position (potential tap)
            if current_pos == self.original_position && time_since_last_move < TAP_WINDOW {
                // Quick return to original - this is a tap
                if self.waiting_for_double_tap && time_since_last_return < TAP_WINDOW {
                    action = SwitchAction::DoubleTapped;
                    self.waiting_for_double_tap = false;
                } else {
                    self.waiting_for_double_tap = true;
                    self.last_return_time = now;
                }
            } else {
                // Either moved away from original, or slow return
                self.waiting_for_double_tap = false;
                self.original_position = previous_pos; // Update what we consider "original"
            }

            self.last_move_time = now;
        } else {
            // No position change - check if we should finalize a tap
            let time_since_last_return = now.duration_since(self.last_return_time);

            if self.waiting_for_double_tap && time_since_last_return >= TAP_WINDOW {
                action = SwitchAction::Tapped;
                self.waiting_for_double_tap = false;
            }
        }

        self.previous_position = current_pos;

        ThreePositionState {
            position: current_pos,
            action,
            switched,
        }
    }
}

struct Encoder {
    io_pin_a: u8,
    io_pin_b: u8,
    last_state: u8,
}

#[derive(Copy, Clone, PartialEq)]
pub enum EncoderAction {
    Clockwise,
    CounterClockwise,
    None,
}

impl Encoder {
    fn new(io_pin_a: u8, io_pin_b: u8) -> Encoder {
        Encoder {
            io_pin_a,
            io_pin_b,
            last_state: 0,
        }
    }

    fn get_state(&self, io: u32) -> u8 {
        let a = ((io >> self.io_pin_a) & 1) as u8;
        let b = ((io >> self.io_pin_b) & 1) as u8;
        (a << 1) | b
    }

    fn update(&mut self, io: u32) -> EncoderAction {
        let current_state = self.get_state(io);
        let last = self.last_state;

        // State transition table for quadrature encoder
        // Using Gray code sequence: 00 -> 01 -> 11 -> 10 -> 00 (clockwise)
        let action = match (last, current_state) {
            // Clockwise transitions
            (0b00, 0b01) | (0b01, 0b11) | (0b11, 0b10) | (0b10, 0b00) => EncoderAction::Clockwise,
            // Counter-clockwise transitions
            (0b00, 0b10) | (0b10, 0b11) | (0b11, 0b01) | (0b01, 0b00) => EncoderAction::CounterClockwise,
            // No change or invalid transition
            _ => EncoderAction::None,
        };

        self.last_state = current_state;
        action
    }
}