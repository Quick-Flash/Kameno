/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Uncle Worm player-chosen options, persisted by the firmware under their own
//! flash key.

use serde::{Deserialize, Serialize};

/// Uncle Worm speed presets (the original's Slow/Medium/Fast), mapped to the
/// worm's forward-step interval in milliseconds — smaller is faster.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WormSpeed {
    Slow,
    #[default]
    Medium,
    Fast,
}

impl WormSpeed {
    pub const COUNT: u8 = 3;

    /// Forward-step interval (ms) for this speed.
    pub fn step_ms(self) -> u64 {
        match self {
            Self::Slow => 55,
            Self::Medium => 38,
            Self::Fast => 26,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Slow => "SLOW",
            Self::Medium => "MEDIUM",
            Self::Fast => "FAST",
        }
    }

    fn from_index(i: u8) -> Self {
        match i % Self::COUNT {
            0 => Self::Slow,
            1 => Self::Medium,
            _ => Self::Fast,
        }
    }

    fn index(self) -> u8 {
        match self {
            Self::Slow => 0,
            Self::Medium => 1,
            Self::Fast => 2,
        }
    }

    /// Next preset, wrapping — for the options page's cycle-on-edit.
    pub fn next(self) -> Self {
        Self::from_index(self.index() + 1)
    }

    /// Previous preset, wrapping.
    pub fn prev(self) -> Self {
        Self::from_index(self.index() + Self::COUNT - 1)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UncleWormOptions {
    pub speed: WormSpeed,
}
