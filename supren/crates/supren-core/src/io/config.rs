/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use postcard::experimental::max_size::MaxSize;
use serde::{Deserialize, Serialize};

use crate::io::{THREE_POS_SWITCH_MAX_COUNT, TWO_POS_SWITCH_MAX_COUNT};

#[derive(Copy, Clone, Debug, Serialize, Deserialize, MaxSize)]
pub enum Active {
    High,
    Low,
}

impl Active {
    #[inline]
    pub fn is_active(self, bit: bool) -> bool {
        matches!((self, bit), (Active::High, true) | (Active::Low, false))
    }
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize, MaxSize)]
pub struct InputConfig {
    pub pin: u8,
    pub active: Active,
}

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
