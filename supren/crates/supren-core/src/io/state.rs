/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::io::TrimButtonAction;
use crate::{ButtonAction, EncoderAction, ThreePosSwitchPosition, TwoPosSwitchPosition};

#[derive(Copy, Clone)]
pub struct UIControls {
    pub left: ButtonAction,
    pub up: ButtonAction,
    pub right: ButtonAction,
    pub down: ButtonAction,
    pub center: ButtonAction,
    pub a: ButtonAction,
    pub b: ButtonAction,
    pub x: ButtonAction,
    pub y: ButtonAction,
    pub start: ButtonAction,
    pub back: ButtonAction,
    pub encoder: EncoderAction,
    /// Raw "is this button physically down right now" snapshot, decoded
    /// straight from the GPIO word each poll — independent of the
    /// `ButtonAction` edge/hold-repeat state machine above.
    ///
    /// The `ButtonAction` fields are edge-triggered pulses (`Pressed` once,
    /// then `None` until `Held` fires at the hold threshold, then
    /// `HeldRepeating` pulses at the repeat interval) — great for menu
    /// navigation, but a real-time game recomputing its whole input snapshot
    /// on *any* button's edge will catch other still-held buttons mid-gap
    /// and misread them as released. Use `raw` for continuous/real-time
    /// state (movement, soft drop, steering); use the `ButtonAction` fields
    /// for discrete/edge-triggered input (menu nav, one-shot moves,
    /// hold-to-repeat stepping).
    pub raw: RawButtons,
}

/// Per-button "physically down this instant" snapshot — see [`UIControls::raw`].
#[derive(Copy, Clone, Default)]
pub struct RawButtons {
    pub left: bool,
    pub up: bool,
    pub right: bool,
    pub down: bool,
    pub center: bool,
    pub a: bool,
    pub b: bool,
    pub x: bool,
    pub y: bool,
    pub start: bool,
    pub back: bool,
}

impl UIControls {
    /// Returns `true` if any button or encoder has a non-idle action this frame.
    /// Used to suppress `UI_CONTROLS` signals when nothing has actually happened.
    pub fn is_active(&self) -> bool {
        !matches!(self.left, ButtonAction::None)
            || !matches!(self.up, ButtonAction::None)
            || !matches!(self.right, ButtonAction::None)
            || !matches!(self.down, ButtonAction::None)
            || !matches!(self.center, ButtonAction::None)
            || !matches!(self.a, ButtonAction::None)
            || !matches!(self.b, ButtonAction::None)
            || !matches!(self.x, ButtonAction::None)
            || !matches!(self.y, ButtonAction::None)
            || !matches!(self.start, ButtonAction::None)
            || !matches!(self.back, ButtonAction::None)
            || !matches!(self.encoder, EncoderAction::None)
    }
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
pub struct Switches<const N2: usize, const N3: usize> {
    pub two_pos: [TwoPosSwitchPosition; N2],
    pub three_pos: [ThreePosSwitchPosition; N3],
}

#[derive(Copy, Clone)]
pub struct RadioIOState<const N2: usize, const N3: usize> {
    pub ui: UIControls,
    pub trims: TrimButtons,
    pub switches: Switches<N2, N3>,
}

impl<const N2: usize, const N3: usize> RadioIOState<N2, N3> {
    pub fn empty() -> RadioIOState<N2, N3> {
        RadioIOState {
            ui: UIControls {
                left: ButtonAction::None,
                up: ButtonAction::None,
                right: ButtonAction::None,
                down: ButtonAction::None,
                center: ButtonAction::None,
                a: ButtonAction::None,
                b: ButtonAction::None,
                x: ButtonAction::None,
                y: ButtonAction::None,
                start: ButtonAction::None,
                back: ButtonAction::None,
                encoder: EncoderAction::None,
                raw: RawButtons::default(),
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
                two_pos: [TwoPosSwitchPosition::Low; N2],
                three_pos: [ThreePosSwitchPosition::Low; N3],
            },
        }
    }
}
