/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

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
pub enum TrimButtonAction {
    None,
    Pressed,
    Released,
    Held,
    HeldRepeating,
}

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum EncoderAction {
    ClockwiseBetween,
    CounterClockwiseBetween,
    ClockwiseDetent,
    CounterClockwiseDetent,
    None,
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
