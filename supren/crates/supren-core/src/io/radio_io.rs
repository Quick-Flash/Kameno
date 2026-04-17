/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_time::Instant;

use crate::io::{EncoderConfig, ThreePosSwitchConfig, TwoPosSwitchConfig};
use crate::{
    EncoderAction,
    io::actions::{ThreePosSwitchPosition, TwoPosSwitchPosition},
    io::button::Button,
    io::config::{InputConfig, RadioIOConfig},
    io::encoder::Encoder,
    io::state::{RadioIOState, TrimButtons, UIControls},
    io::switch::{ThreePositionSwitch, TwoPositionSwitch},
    io::trim_button::TrimButton,
};

pub struct RadioIO {
    ui_buttons: [Button; 5],
    encoder: Encoder,
    trim_buttons: [TrimButton; 8],
    state: RadioIOState,
}

impl RadioIO {
    pub fn new(now: Instant) -> Self {
        RadioIO {
            ui_buttons: core::array::from_fn(|_| Button::new(now)),
            encoder: Encoder::new(),
            trim_buttons: core::array::from_fn(|_| TrimButton::new(now)),
            state: RadioIOState::empty(),
        }
    }

    pub fn state(&self) -> &RadioIOState {
        &self.state
    }

    #[inline(never)]
    #[unsafe(link_section = ".data.ramfunc")]
    pub fn update(&mut self, config: &RadioIOConfig, io: u32, now: Instant) {
        // Create slices of references to avoid copying config data
        let ui_config_refs = [
            &config.ui.left,
            &config.ui.up,
            &config.ui.right,
            &config.ui.down,
            &config.ui.center,
        ];

        let trim_config_refs = [
            &config.trims.roll_up,
            &config.trims.roll_down,
            &config.trims.pitch_up,
            &config.trims.pitch_down,
            &config.trims.yaw_up,
            &config.trims.yaw_down,
            &config.trims.throttle_up,
            &config.trims.throttle_down,
        ];

        // Update UI buttons
        let mut ui = InputHelper::update_buttons(&mut self.ui_buttons, &ui_config_refs, io, now);

        // Update encoder
        ui.encoder = InputHelper::update_encoder(&mut self.encoder, &config.encoder, io);

        // Update trim buttons
        let trims =
            InputHelper::update_trim_buttons(&mut self.trim_buttons, &trim_config_refs, io, now);

        // Update two-position switches
        let two_pos_switches = InputHelper::update_two_pos_switches(&config.switches.two_pos, io);

        // Update three-position switches
        let three_pos_switches =
            InputHelper::update_three_pos_switches(&config.switches.three_pos, io);

        self.state.ui = ui;
        self.state.trims = trims;
        self.state.switches.two_pos = two_pos_switches;
        self.state.switches.three_pos = three_pos_switches;
    }
}

// Helper struct to organize input decoding/updating functions
pub struct InputHelper;

impl InputHelper {
    #[inline]
    pub fn apply_active(io: u32, cfg: &InputConfig) -> bool {
        let bit = (io >> cfg.pin) & 1 != 0;
        cfg.active.is_active(bit)
    }

    #[inline]
    fn update_buttons(
        buttons: &mut [Button; 5],
        configs: &[&InputConfig; 5],
        io: u32,
        now: Instant,
    ) -> UIControls {
        let encoder = EncoderAction::None; // Placeholder, will be overwritten
        UIControls {
            left: buttons[0].update(Button::decode(io, configs[0]), now),
            up: buttons[1].update(Button::decode(io, configs[1]), now),
            right: buttons[2].update(Button::decode(io, configs[2]), now),
            down: buttons[3].update(Button::decode(io, configs[3]), now),
            center: buttons[4].update(Button::decode(io, configs[4]), now),
            encoder,
        }
    }

    #[inline]
    fn update_trim_buttons(
        trims: &mut [TrimButton; 8],
        configs: &[&InputConfig; 8],
        io: u32,
        now: Instant,
    ) -> TrimButtons {
        TrimButtons {
            roll_up: trims[0].update(TrimButton::decode(io, configs[0]), now),
            roll_down: trims[1].update(TrimButton::decode(io, configs[1]), now),
            pitch_up: trims[2].update(TrimButton::decode(io, configs[2]), now),
            pitch_down: trims[3].update(TrimButton::decode(io, configs[3]), now),
            yaw_up: trims[4].update(TrimButton::decode(io, configs[4]), now),
            yaw_down: trims[5].update(TrimButton::decode(io, configs[5]), now),
            throttle_up: trims[6].update(TrimButton::decode(io, configs[6]), now),
            throttle_down: trims[7].update(TrimButton::decode(io, configs[7]), now),
        }
    }

    #[inline]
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
