/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Uncle Worm player-chosen options, persisted by the firmware under their own
//! flash key.

use postcard::experimental::max_size::MaxSize;
use serde::{Deserialize, Serialize};
use supren_no_panic::no_panic;

/// Uncle Worm speed presets (the original's Slow/Medium/Fast), mapped to the
/// worm's forward-step interval in milliseconds — smaller is faster.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, MaxSize)]
pub enum WormSpeed {
    Slow,
    #[default]
    Medium,
    Fast,
}

impl WormSpeed {
    pub const COUNT: u8 = 3;

    /// Forward-step interval (ms) for this speed.
    #[no_panic]
    pub fn step_ms(self) -> u64 {
        match self {
            Self::Slow => 55,
            Self::Medium => 38,
            Self::Fast => 26,
        }
    }

    #[no_panic]
    pub fn label(self) -> &'static str {
        match self {
            Self::Slow => "SLOW",
            Self::Medium => "MEDIUM",
            Self::Fast => "FAST",
        }
    }

    #[no_panic]
    fn from_index(i: u8) -> Self {
        match i % Self::COUNT {
            0 => Self::Slow,
            1 => Self::Medium,
            _ => Self::Fast,
        }
    }

    #[no_panic]
    fn index(self) -> u8 {
        match self {
            Self::Slow => 0,
            Self::Medium => 1,
            Self::Fast => 2,
        }
    }

    /// Next preset, wrapping — for the options page's cycle-on-edit.
    #[no_panic]
    pub fn next(self) -> Self {
        Self::from_index(self.index() + 1)
    }

    /// Previous preset, wrapping.
    #[no_panic]
    pub fn prev(self) -> Self {
        Self::from_index(self.index() + Self::COUNT - 1)
    }
}

/// Options-page row indices — speed, then back.
pub const ITEM_COUNT: usize = 2;
pub const ITEM_SPEED: usize = 0;
pub const ITEM_BACK: usize = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, MaxSize)]
pub struct UncleWormOptions {
    pub speed: WormSpeed,
}

impl UncleWormOptions {
    /// Adjusts the option at `item` one step.
    #[no_panic]
    pub fn adjust(&mut self, item: usize, up: bool) {
        if item == ITEM_SPEED {
            self.speed = if up {
                self.speed.next()
            } else {
                self.speed.prev()
            };
        }
    }
}
