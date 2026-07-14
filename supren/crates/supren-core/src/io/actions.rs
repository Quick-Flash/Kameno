/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Canonical definitions live in `supren_games::input`; re-exported here so
// existing supren-core call-sites compile unchanged.
pub use supren_games::input::{ButtonAction, EncoderAction, RawButtons};

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum TrimButtonAction {
    None,
    Pressed,
    Released,
    Held,
    HeldRepeating,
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
