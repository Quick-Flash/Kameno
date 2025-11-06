use crate::io::{THREE_POS_SWITCH_MAX_COUNT, TWO_POS_SWITCH_MAX_COUNT};
use crate::{
    ButtonAction, EncoderAction, SwitchAction, ThreePosSwitchPosition, TwoPosSwitchPosition,
};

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
