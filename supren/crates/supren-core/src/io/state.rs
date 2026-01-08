/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::io::{THREE_POS_SWITCH_MAX_COUNT, TWO_POS_SWITCH_MAX_COUNT, TrimButtonAction};
use crate::{ButtonAction, EncoderAction, ThreePosSwitchPosition, TwoPosSwitchPosition};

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
    pub roll_up: TrimButtonAction,
    pub roll_down: TrimButtonAction,
    pub pitch_up: TrimButtonAction,
    pub pitch_down: TrimButtonAction,
    pub yaw_up: TrimButtonAction,
    pub yaw_down: TrimButtonAction,
    pub throttle_up: TrimButtonAction,
    pub throttle_down: TrimButtonAction,
}

#[derive(Copy, Clone, Debug)]
pub struct Switches {
    pub two_pos: [TwoPosSwitchPosition; TWO_POS_SWITCH_MAX_COUNT],
    pub three_pos: [ThreePosSwitchPosition; THREE_POS_SWITCH_MAX_COUNT],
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
                roll_up: TrimButtonAction::None,
                roll_down: TrimButtonAction::None,
                pitch_up: TrimButtonAction::None,
                pitch_down: TrimButtonAction::None,
                yaw_up: TrimButtonAction::None,
                yaw_down: TrimButtonAction::None,
                throttle_up: TrimButtonAction::None,
                throttle_down: TrimButtonAction::None,
            },
            switches: Switches {
                two_pos: [TwoPosSwitchPosition::Low; TWO_POS_SWITCH_MAX_COUNT],
                three_pos: [ThreePosSwitchPosition::Low; THREE_POS_SWITCH_MAX_COUNT],
            },
        }
    }
}
