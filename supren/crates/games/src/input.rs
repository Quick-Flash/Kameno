/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Input primitives shared between the games crate and the UI framework.
//! These are the canonical definitions; `supren-core` re-exports them so
//! its existing call-sites continue to compile unchanged.

/// Edge-triggered button state fed to games each frame.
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

/// Rotary encoder state.
#[derive(Copy, Clone, PartialEq, Debug)]
pub enum EncoderAction {
    ClockwiseBetween,
    CounterClockwiseBetween,
    ClockwiseDetent,
    CounterClockwiseDetent,
    None,
}

/// Per-button "physically down this instant" snapshot.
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
