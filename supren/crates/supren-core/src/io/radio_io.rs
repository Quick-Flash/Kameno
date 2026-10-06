/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_time::Instant;
use supren_no_panic::no_panic;

use crate::io::{EncoderConfig, ThreePosSwitchConfig, TwoPosSwitchConfig};
use crate::{
    io::actions::{
        ButtonAction, RawButtons, ThreePosSwitchPosition, TrimButtonAction, TwoPosSwitchPosition,
    },
    io::button::Button,
    io::config::{InputConfig, RadioIOConfig},
    io::encoder::Encoder,
    io::state::{RadioIOState, Switches, TrimButtons, UIControls},
    io::switch::{ThreePositionSwitch, TwoPositionSwitch},
    io::trim_button::TrimButton,
};

pub struct RadioIO {
    ui_buttons: [Button; 11],
    encoder: Encoder,
    trim_buttons: [TrimButton; 8],
}

impl RadioIO {
    #[no_panic]
    pub fn new(now: Instant) -> Self {
        RadioIO {
            ui_buttons: core::array::from_fn(|_| Button::new(now)),
            encoder: Encoder::new(),
            trim_buttons: core::array::from_fn(|_| TrimButton::new(now)),
        }
    }

    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    #[no_panic]
    pub fn update<const N2: usize, const N3: usize>(
        &mut self,
        config: &RadioIOConfig<N2, N3>,
        io: u32,
        now: Instant,
    ) -> RadioIOState<N2, N3> {
        // Extract config arrays for this update
        let ui_configs = [
            config.ui.left,
            config.ui.up,
            config.ui.right,
            config.ui.down,
            config.ui.center,
            config.ui.a,
            config.ui.b,
            config.ui.x,
            config.ui.y,
            config.ui.start,
            config.ui.back,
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
        let ui_actions = InputHelper::update_buttons(&mut self.ui_buttons, &ui_configs, io, now);

        // Raw "physically down this instant" snapshot, decoded straight from
        // `io` — deliberately bypasses the edge/hold-repeat state machine
        // above so real-time games can read continuous button state without
        // racing other buttons' pulse timing. See `UIControls::raw`.
        let raw = RawButtons {
            left: InputHelper::apply_active(io, &ui_configs[0]),
            up: InputHelper::apply_active(io, &ui_configs[1]),
            right: InputHelper::apply_active(io, &ui_configs[2]),
            down: InputHelper::apply_active(io, &ui_configs[3]),
            center: InputHelper::apply_active(io, &ui_configs[4]),
            a: InputHelper::apply_active(io, &ui_configs[5]),
            b: InputHelper::apply_active(io, &ui_configs[6]),
            x: InputHelper::apply_active(io, &ui_configs[7]),
            y: InputHelper::apply_active(io, &ui_configs[8]),
            start: InputHelper::apply_active(io, &ui_configs[9]),
            back: InputHelper::apply_active(io, &ui_configs[10]),
        };

        // Update encoder
        let encoder = InputHelper::update_encoder(&mut self.encoder, &config.encoder, io);

        // Update trim buttons
        let trim_actions =
            InputHelper::update_trim_buttons(&mut self.trim_buttons, &trim_configs, io, now);

        let two_pos_switches = InputHelper::update_two_pos_switches(&config.switches.two_pos, io);
        let three_pos_switches =
            InputHelper::update_three_pos_switches(&config.switches.three_pos, io);

        RadioIOState {
            ui: UIControls {
                left: ui_actions[0],
                up: ui_actions[1],
                right: ui_actions[2],
                down: ui_actions[3],
                center: ui_actions[4],
                a: ui_actions[5],
                b: ui_actions[6],
                x: ui_actions[7],
                y: ui_actions[8],
                start: ui_actions[9],
                back: ui_actions[10],
                encoder,
                raw,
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
pub struct InputHelper;

impl InputHelper {
    #[inline]
    #[no_panic]
    pub fn apply_active(io: u32, cfg: &InputConfig) -> bool {
        let bit = (io >> cfg.pin) & 1 != 0;
        cfg.active.is_active(bit)
    }

    #[inline]
    #[no_panic]
    fn update_buttons<const N: usize>(
        buttons: &mut [Button; N],
        configs: &[InputConfig; N],
        io: u32,
        now: Instant,
    ) -> [ButtonAction; N] {
        core::array::from_fn(|i| {
            let pressed = Button::decode(io, &configs[i]);
            buttons[i].update(pressed, now)
        })
    }

    #[inline]
    #[no_panic]
    fn update_trim_buttons<const N: usize>(
        trims: &mut [TrimButton; N],
        configs: &[InputConfig; N],
        io: u32,
        now: Instant,
    ) -> [TrimButtonAction; N] {
        core::array::from_fn(|i| {
            let pressed = TrimButton::decode(io, &configs[i]);
            trims[i].update(pressed, now)
        })
    }

    #[inline]
    #[no_panic]
    fn update_encoder(
        encoder: &mut Encoder,
        config: &EncoderConfig,
        io: u32,
    ) -> crate::EncoderAction {
        let encoder_a = Self::apply_active(io, &config.a);
        let encoder_b = Self::apply_active(io, &config.b);
        encoder.update(encoder_a, encoder_b)
    }

    #[inline]
    #[no_panic]
    fn update_two_pos_switches<const N: usize>(
        configs: &[TwoPosSwitchConfig; N],
        io: u32,
    ) -> [TwoPosSwitchPosition; N] {
        core::array::from_fn(|i| {
            let cfg = &configs[i];
            TwoPositionSwitch::decode(io, cfg)
        })
    }

    #[inline]
    #[no_panic]
    fn update_three_pos_switches<const N: usize>(
        configs: &[ThreePosSwitchConfig; N],
        io: u32,
    ) -> [ThreePosSwitchPosition; N] {
        core::array::from_fn(|i| {
            let cfg = &configs[i];
            ThreePositionSwitch::decode(io, cfg)
        })
    }
}
