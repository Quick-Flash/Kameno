use embassy_time::Instant;

use crate::io::button::Button;
use crate::io::switch::{ThreePosSwitch, TwoPositionSwitch};
use crate::io::{
    Encoder, EncoderConfig, InputConfig, THREE_POS_SWITCH_MAX_COUNT, TWO_POS_SWITCH_MAX_COUNT,
    ThreePosSwitchConfig, ThreePositionState, TwoPosSwitchConfig, TwoPositionState,
};
use crate::{
    ButtonAction, RadioIOConfig, RadioIOState, Switches, ThreePosSwitchPosition, TrimButtons,
    TwoPosSwitchPosition, UIControls,
};

pub struct RadioIO {
    ui_buttons: [Button; 5],
    encoder: Encoder,
    trim_buttons: [Button; 8],
    two_pos_switches: [TwoPositionSwitch; TWO_POS_SWITCH_MAX_COUNT],
    three_pos_switches: [ThreePosSwitch; THREE_POS_SWITCH_MAX_COUNT],

    // Performance optimization: cache which inputs need timer updates
    buttons_needing_timer: u16, // Bitmask: bits 0-4 = ui, bits 5-12 = trims
    switches_needing_timer: u8, // Bitmask: bits 0-3 = two_pos, bits 4-7 = three_pos
}

impl RadioIO {
    pub fn new(now: Instant) -> Self {
        RadioIO {
            ui_buttons: core::array::from_fn(|_| Button::new(now)),
            encoder: Encoder::new(),
            trim_buttons: core::array::from_fn(|_| Button::new(now)),
            two_pos_switches: core::array::from_fn(|_| TwoPositionSwitch::new(now)),
            three_pos_switches: core::array::from_fn(|_| ThreePosSwitch::new(now)),
            buttons_needing_timer: 0,
            switches_needing_timer: 0,
        }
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
        let (ui_actions, ui_timer_mask) =
            InputHelper::update_buttons(&mut self.ui_buttons, &ui_configs, io, io_changed, now, 0);

        // Update encoder
        let encoder =
            InputHelper::update_encoder(&mut self.encoder, &config.encoder, io, io_changed);

        // Update trim buttons
        let (trim_actions, trim_timer_mask) = InputHelper::update_buttons(
            &mut self.trim_buttons,
            &trim_configs,
            io,
            io_changed,
            now,
            5,
        );

        // Update two-position switches
        let (two_pos_switches, two_pos_timer_mask) = InputHelper::update_two_pos_switches(
            &mut self.two_pos_switches,
            &config.switches.two_pos,
            io,
            io_changed,
            now,
        );

        // Update three-position switches
        let (three_pos_switches, three_pos_timer_mask) = InputHelper::update_three_pos_switches(
            &mut self.three_pos_switches,
            &config.switches.three_pos,
            io,
            io_changed,
            now,
        );

        // Cache which inputs need timer updates for next cycle
        self.buttons_needing_timer = ui_timer_mask | trim_timer_mask;
        self.switches_needing_timer = two_pos_timer_mask | three_pos_timer_mask;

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

// Helper struct to organize input decoding/updating functions
struct InputHelper;

impl InputHelper {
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

    #[inline]
    fn update_buttons<const N: usize>(
        buttons: &mut [Button; N],
        configs: &[InputConfig; N],
        io: u32,
        io_changed: u32,
        now: Instant,
        offset: usize, // Bit offset for tracking which buttons need timer updates
    ) -> ([ButtonAction; N], u16) {
        let mut needs_timer = 0u16;
        let actions = core::array::from_fn(|i| {
            let action = if (io_changed >> configs[i].pin) & 1 != 0 {
                let pressed = Self::decode_button(io, &configs[i]);
                buttons[i].update_input(pressed, now)
            } else {
                // Only call update_time if button needs it
                if buttons[i].needs_timer_update() {
                    buttons[i].update_time(now)
                } else {
                    ButtonAction::None
                }
            };

            // Track if this button will need timer updates next cycle
            if buttons[i].needs_timer_update() {
                needs_timer |= 1 << (offset + i);
            }

            action
        });
        (actions, needs_timer)
    }

    #[inline]
    fn update_encoder(
        encoder: &mut Encoder,
        config: &EncoderConfig,
        io: u32,
        io_changed: u32,
    ) -> crate::EncoderAction {
        let encoder_changed =
            ((io_changed >> config.a.pin) & 1 != 0) || ((io_changed >> config.b.pin) & 1 != 0);

        if encoder_changed {
            let encoder_a = Self::apply_active(io, &config.a);
            let encoder_b = Self::apply_active(io, &config.b);
            encoder.update(encoder_a, encoder_b)
        } else {
            crate::EncoderAction::None
        }
    }

    #[inline]
    fn update_two_pos_switches<const N: usize>(
        switches: &mut [TwoPositionSwitch; N],
        configs: &[TwoPosSwitchConfig; N],
        io: u32,
        io_changed: u32,
        now: Instant,
    ) -> ([TwoPositionState; N], u8) {
        let mut needs_timer = 0u8;
        let states = core::array::from_fn(|i| {
            let cfg = &configs[i];
            let position = Self::decode_two_pos(io, cfg);
            let changed = (io_changed >> cfg.pin.pin) & 1 != 0;

            let state = if changed {
                switches[i].update_input(position, now)
            } else if switches[i].needs_timer_update() {
                switches[i].update_time(now)
            } else {
                TwoPositionState {
                    position,
                    action: crate::SwitchAction::None,
                    switched: false,
                }
            };

            if switches[i].needs_timer_update() {
                needs_timer |= 1 << i;
            }

            state
        });
        (states, needs_timer)
    }

    #[inline]
    fn update_three_pos_switches<const N: usize>(
        switches: &mut [ThreePosSwitch; N],
        configs: &[ThreePosSwitchConfig; N],
        io: u32,
        io_changed: u32,
        now: Instant,
    ) -> ([ThreePositionState; N], u8) {
        let mut needs_timer = 0u8;
        let states = core::array::from_fn(|i| {
            let cfg = &configs[i];
            let position = Self::decode_three_pos(io, cfg);
            let changed =
                ((io_changed >> cfg.high.pin) & 1 != 0) || ((io_changed >> cfg.low.pin) & 1 != 0);

            let state = if changed {
                switches[i].update_input(position, now)
            } else if switches[i].needs_timer_update() {
                switches[i].update_time(now)
            } else {
                ThreePositionState {
                    position,
                    action: crate::SwitchAction::None,
                    switched: false,
                }
            };

            if switches[i].needs_timer_update() {
                needs_timer |= 1 << (4 + i); // Offset by 4 for three_pos switches
            }

            state
        });
        (states, needs_timer)
    }
}
