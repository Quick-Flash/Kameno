use embassy_time::{Duration, Instant};

const TWO_POS_SWITCH_MAX_COUNT: usize = 4;
const THREE_POS_SWITCH_MAX_COUNT: usize = 4;

#[derive(Copy, Clone)]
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

#[derive(Copy, Clone, PartialEq)]
pub enum ButtonAction {
    None,
    Pressed,
    Released,
    Tapped,
    DoubleTapped,
    Held,
}

#[derive(Copy, Clone, PartialEq)]
pub enum TwoPosSwitchPosition {
    High,
    Low,
}

#[derive(Copy, Clone, PartialEq)]
pub enum ThreePosSwitchPosition {
    High,
    Middle,
    Low,
}

#[derive(Copy, Clone, PartialEq)]
pub enum SwitchAction {
    None,
    Moved,
    Tapped,
    DoubleTapped,
}

#[derive(Copy, Clone)]
pub struct TwoPositionState {
    pub position: TwoPosSwitchPosition,
    pub action: SwitchAction,
    pub switched: bool,
}

#[derive(Copy, Clone)]
pub struct ThreePositionState {
    pub position: ThreePosSwitchPosition,
    pub action: SwitchAction,
    pub switched: bool,
}

#[derive(Copy, Clone, PartialEq)]
pub enum EncoderAction {
    Clockwise,
    CounterClockwise,
    None,
}

// Organized state groups
#[derive(Copy, Clone)]
pub struct UIButtons {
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

#[derive(Copy, Clone)]
pub struct Switches {
    pub two_pos: [TwoPositionState; TWO_POS_SWITCH_MAX_COUNT],
    pub three_pos: [ThreePositionState; THREE_POS_SWITCH_MAX_COUNT],
}

#[derive(Copy, Clone)]
pub struct RadioIOState {
    pub ui: UIButtons,
    pub trims: TrimButtons,
    pub switches: Switches,
}

impl RadioIOState {
    pub fn empty() -> RadioIOState {
        RadioIOState {
            ui: UIButtons {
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

// State-only structs (no config)
struct Button {
    press_start_time: Instant,
    last_release_time: Instant,
    is_pressed: bool,
    held_triggered: bool,
    waiting_for_double_tap: bool,
}

impl Button {
    fn new() -> Button {
        Button {
            press_start_time: Instant::now(),
            last_release_time: Instant::now(),
            is_pressed: false,
            held_triggered: false,
            waiting_for_double_tap: false,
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
                action = ButtonAction::Released;
                let press_duration = now.duration_since(self.press_start_time);
                let time_since_last_release = now.duration_since(self.last_release_time);

                if press_duration < HELD_TIME {
                    if self.waiting_for_double_tap && time_since_last_release < TAP_WINDOW {
                        action = ButtonAction::DoubleTapped;
                        self.waiting_for_double_tap = false;
                    } else {
                        self.waiting_for_double_tap = true;
                    }
                }
                self.last_release_time = now;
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
                action = ButtonAction::Held;
                if !self.held_triggered {
                    self.held_triggered = true;
                    self.waiting_for_double_tap = false;
                }
            }
        } else {
            let time_since_last_release = now.duration_since(self.last_release_time);
            if self.waiting_for_double_tap && time_since_last_release >= TAP_WINDOW {
                action = ButtonAction::Tapped;
                self.waiting_for_double_tap = false;
            }
        }
        action
    }
}

struct TwoPositionSwitch {
    previous_position: TwoPosSwitchPosition,
    last_move_time: Instant,
    last_return_time: Instant,
    waiting_for_double_tap: bool,
}

impl TwoPositionSwitch {
    fn new() -> TwoPositionSwitch {
        TwoPositionSwitch {
            previous_position: TwoPosSwitchPosition::Low,
            last_move_time: Instant::now(),
            last_return_time: Instant::now(),
            waiting_for_double_tap: false,
        }
    }

    fn update_input(&mut self, position: TwoPosSwitchPosition, now: Instant) -> TwoPositionState {
        let previous_pos = self.previous_position;
        let mut action = SwitchAction::None;
        let mut switched = false;

        if position != previous_pos {
            switched = true;
            action = SwitchAction::Moved;

            let time_since_last_move = now.duration_since(self.last_move_time);
            let time_since_last_return = now.duration_since(self.last_return_time);

            if time_since_last_move < TAP_WINDOW {
                if self.waiting_for_double_tap && time_since_last_return < TAP_WINDOW {
                    action = SwitchAction::DoubleTapped;
                    self.waiting_for_double_tap = false;
                } else {
                    self.waiting_for_double_tap = true;
                    self.last_return_time = now;
                }
            } else {
                self.waiting_for_double_tap = false;
            }

            self.last_move_time = now;
            self.previous_position = position;
        }

        TwoPositionState {
            position,
            action,
            switched,
        }
    }

    fn update_time(&mut self, now: Instant) -> TwoPositionState {
        let mut action = SwitchAction::None;
        let time_since_last_return = now.duration_since(self.last_return_time);

        if self.waiting_for_double_tap && time_since_last_return >= TAP_WINDOW {
            action = SwitchAction::Tapped;
            self.waiting_for_double_tap = false;
        }

        TwoPositionState {
            position: self.previous_position,
            action,
            switched: false,
        }
    }
}

struct ThreePosSwitch {
    previous_position: ThreePosSwitchPosition,
    last_move_time: Instant,
    last_return_time: Instant,
    waiting_for_double_tap: bool,
    original_position: ThreePosSwitchPosition,
}

impl ThreePosSwitch {
    fn new() -> ThreePosSwitch {
        ThreePosSwitch {
            previous_position: ThreePosSwitchPosition::Middle,
            last_move_time: Instant::now(),
            last_return_time: Instant::now(),
            waiting_for_double_tap: false,
            original_position: ThreePosSwitchPosition::Middle,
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

            let time_since_last_move = now.duration_since(self.last_move_time);
            let time_since_last_return = now.duration_since(self.last_return_time);

            if position == self.original_position && time_since_last_move < TAP_WINDOW {
                if self.waiting_for_double_tap && time_since_last_return < TAP_WINDOW {
                    action = SwitchAction::DoubleTapped;
                    self.waiting_for_double_tap = false;
                } else {
                    self.waiting_for_double_tap = true;
                    self.last_return_time = now;
                }
            } else {
                self.waiting_for_double_tap = false;
                self.original_position = previous_pos;
            }

            self.last_move_time = now;
            self.previous_position = position;
        }

        ThreePositionState {
            position,
            action,
            switched,
        }
    }

    fn update_time(&mut self, now: Instant) -> ThreePositionState {
        let mut action = SwitchAction::None;
        let time_since_last_return = now.duration_since(self.last_return_time);

        if self.waiting_for_double_tap && time_since_last_return >= TAP_WINDOW {
            action = SwitchAction::Tapped;
            self.waiting_for_double_tap = false;
        }

        ThreePositionState {
            position: self.previous_position,
            action,
            switched: false,
        }
    }
}

struct Encoder {
    last_state: u8,
}

impl Encoder {
    fn new() -> Encoder {
        Encoder { last_state: 0 }
    }

    fn update(&mut self, a: bool, b: bool) -> EncoderAction {
        let current_state = ((a as u8) << 1) | (b as u8);
        let last = self.last_state;

        let action = match (last, current_state) {
            (0b00, 0b01) | (0b01, 0b11) | (0b11, 0b10) | (0b10, 0b00) => EncoderAction::Clockwise,
            (0b00, 0b10) | (0b10, 0b11) | (0b11, 0b01) | (0b01, 0b00) => {
                EncoderAction::CounterClockwise
            }
            _ => EncoderAction::None,
        };

        self.last_state = current_state;
        action
    }
}

// Configuration structs (no state)
#[derive(Copy, Clone)]
struct ButtonConfig {
    pin: u8,
    active: Active,
}

#[derive(Copy, Clone)]
struct TwoPosSwitchConfig {
    pin: u8,
    active: Active,
}

#[derive(Copy, Clone)]
struct ThreePosSwitchConfig {
    pin_high: u8,
    active_high: Active,
    pin_low: u8,
    active_low: Active,
}

#[derive(Copy, Clone)]
struct EncoderConfig {
    pin_a: u8,
    active_a: Active,
    pin_b: u8,
    active_b: Active,
}

// Organized config groups
#[derive(Copy, Clone)]
pub struct UIButtonsConfig {
    pub left: (u8, Active),
    pub up: (u8, Active),
    pub right: (u8, Active),
    pub down: (u8, Active),
    pub center: (u8, Active),
}

#[derive(Copy, Clone)]
pub struct TrimButtonsConfig {
    pub roll_up: (u8, Active),
    pub roll_down: (u8, Active),
    pub pitch_up: (u8, Active),
    pub pitch_down: (u8, Active),
    pub yaw_up: (u8, Active),
    pub yaw_down: (u8, Active),
    pub throttle_up: (u8, Active),
    pub throttle_down: (u8, Active),
}

#[derive(Copy, Clone)]
pub struct SwitchesConfig {
    pub two_pos: [(u8, Active); TWO_POS_SWITCH_MAX_COUNT],
    pub three_pos: [(u8, Active, u8, Active); THREE_POS_SWITCH_MAX_COUNT],
}

// Consolidated configuration
#[derive(Copy, Clone)]
pub struct RadioIOConfig {
    ui_buttons: [ButtonConfig; 5],
    encoder: EncoderConfig,
    trim_buttons: [ButtonConfig; 8],
    two_pos_switches: [TwoPosSwitchConfig; TWO_POS_SWITCH_MAX_COUNT],
    three_pos_switches: [ThreePosSwitchConfig; THREE_POS_SWITCH_MAX_COUNT],
}

impl RadioIOConfig {
    pub fn new(
        ui: UIButtonsConfig,
        encoder: (u8, Active, u8, Active),
        trims: TrimButtonsConfig,
        switches: SwitchesConfig,
    ) -> Self {
        let btn_cfg = |pin, active| ButtonConfig { pin, active };

        RadioIOConfig {
            ui_buttons: [
                btn_cfg(ui.left.0, ui.left.1),
                btn_cfg(ui.up.0, ui.up.1),
                btn_cfg(ui.right.0, ui.right.1),
                btn_cfg(ui.down.0, ui.down.1),
                btn_cfg(ui.center.0, ui.center.1),
            ],
            encoder: EncoderConfig {
                pin_a: encoder.0,
                active_a: encoder.1,
                pin_b: encoder.2,
                active_b: encoder.3,
            },
            trim_buttons: [
                btn_cfg(trims.roll_up.0, trims.roll_up.1),
                btn_cfg(trims.roll_down.0, trims.roll_down.1),
                btn_cfg(trims.pitch_up.0, trims.pitch_up.1),
                btn_cfg(trims.pitch_down.0, trims.pitch_down.1),
                btn_cfg(trims.yaw_up.0, trims.yaw_up.1),
                btn_cfg(trims.yaw_down.0, trims.yaw_down.1),
                btn_cfg(trims.throttle_up.0, trims.throttle_up.1),
                btn_cfg(trims.throttle_down.0, trims.throttle_down.1),
            ],
            two_pos_switches: switches
                .two_pos
                .map(|(pin, active)| TwoPosSwitchConfig { pin, active }),
            three_pos_switches: switches
                .three_pos
                .map(|(ph, ah, pl, al)| ThreePosSwitchConfig {
                    pin_high: ph,
                    active_high: ah,
                    pin_low: pl,
                    active_low: al,
                }),
        }
    }
}

// RadioIO now only holds state + reference to config
pub struct RadioIO {
    config: RadioIOConfig,

    // State only - organized same way as output
    ui_buttons: [Button; 5],
    encoder: Encoder,
    trim_buttons: [Button; 8],
    two_pos_switches: [TwoPositionSwitch; TWO_POS_SWITCH_MAX_COUNT],
    three_pos_switches: [ThreePosSwitch; THREE_POS_SWITCH_MAX_COUNT],
}

impl RadioIO {
    pub fn new(config: RadioIOConfig) -> Self {
        RadioIO {
            config,
            ui_buttons: core::array::from_fn(|_| Button::new()),
            encoder: Encoder::new(),
            trim_buttons: core::array::from_fn(|_| Button::new()),
            two_pos_switches: core::array::from_fn(|_| TwoPositionSwitch::new()),
            three_pos_switches: core::array::from_fn(|_| ThreePosSwitch::new()),
        }
    }

    // Unified helper to extract bit and apply active logic
    #[inline]
    fn apply_active(io: u32, pin: u8, active: Active) -> bool {
        let bit = (io >> pin) & 1 != 0;
        active.is_active(bit)
    }

    #[inline]
    fn decode_button(io: u32, cfg: &ButtonConfig) -> bool {
        Self::apply_active(io, cfg.pin, cfg.active)
    }

    #[inline]
    fn decode_two_pos(io: u32, cfg: &TwoPosSwitchConfig) -> TwoPosSwitchPosition {
        if Self::apply_active(io, cfg.pin, cfg.active) {
            TwoPosSwitchPosition::High
        } else {
            TwoPosSwitchPosition::Low
        }
    }

    #[inline]
    fn decode_three_pos(io: u32, cfg: &ThreePosSwitchConfig) -> ThreePosSwitchPosition {
        let active_high = Self::apply_active(io, cfg.pin_high, cfg.active_high);
        let active_low = Self::apply_active(io, cfg.pin_low, cfg.active_low);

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
        configs: &[ButtonConfig; N],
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
            ((io_changed >> config.pin_a) & 1 != 0) || ((io_changed >> config.pin_b) & 1 != 0);

        if encoder_changed {
            let encoder_a = Self::apply_active(io, config.pin_a, config.active_a);
            let encoder_b = Self::apply_active(io, config.pin_b, config.active_b);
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
            let changed = (io_changed >> cfg.pin) & 1 != 0;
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
                ((io_changed >> cfg.pin_high) & 1 != 0) || ((io_changed >> cfg.pin_low) & 1 != 0);
            if changed {
                switches[i].update_input(position, now)
            } else {
                switches[i].update_time(now)
            }
        })
    }

    pub fn update(&mut self, io: u32, io_changed: u32, now: Instant) -> RadioIOState {
        // Update UI buttons
        let ui_actions = Self::update_buttons(
            &mut self.ui_buttons,
            &self.config.ui_buttons,
            io,
            io_changed,
            now,
        );

        // Update encoder
        let encoder = Self::update_encoder(&mut self.encoder, &self.config.encoder, io, io_changed);

        // Update trim buttons
        let trim_actions = Self::update_buttons(
            &mut self.trim_buttons,
            &self.config.trim_buttons,
            io,
            io_changed,
            now,
        );

        // Update two-position switches
        let two_pos_switches = Self::update_two_pos_switches(
            &mut self.two_pos_switches,
            &self.config.two_pos_switches,
            io,
            io_changed,
            now,
        );

        // Update three-position switches
        let three_pos_switches = Self::update_three_pos_switches(
            &mut self.three_pos_switches,
            &self.config.three_pos_switches,
            io,
            io_changed,
            now,
        );

        RadioIOState {
            ui: UIButtons {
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
