/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Snake player-chosen options, persisted by the firmware under their own
//! flash key.

use postcard::experimental::max_size::MaxSize;
use serde::{Deserialize, Serialize};
use supren_no_panic::no_panic;

/// Snake board-size presets. Each maps to a `width × height` that fits the
/// board region legibly; bigger = more room but smaller cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, MaxSize)]
pub enum SnakeSize {
    #[default]
    Small,
    Medium,
    Large,
}

impl SnakeSize {
    pub const COUNT: u8 = 3;

    /// `(width, height)` in cells — squarer than tetris so the playfield fills
    /// the screen with sizeable cells.
    #[no_panic]
    pub fn dims(self) -> (i8, i8) {
        match self {
            Self::Small => (12, 16),
            Self::Medium => (16, 22),
            Self::Large => (20, 28),
        }
    }

    #[no_panic]
    pub fn label(self) -> &'static str {
        match self {
            Self::Small => "SMALL",
            Self::Medium => "MEDIUM",
            Self::Large => "LARGE",
        }
    }

    #[no_panic]
    fn from_index(i: u8) -> Self {
        match i % Self::COUNT {
            0 => Self::Small,
            1 => Self::Medium,
            _ => Self::Large,
        }
    }

    #[no_panic]
    fn index(self) -> u8 {
        match self {
            Self::Small => 0,
            Self::Medium => 1,
            Self::Large => 2,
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

/// Options-page row indices — size, edge mode, then back.
pub const ITEM_COUNT: usize = 3;
pub const ITEM_SIZE: usize = 0;
pub const ITEM_EDGES: usize = 1;
pub const ITEM_BACK: usize = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, MaxSize)]
pub struct SnakeOptions {
    pub size: SnakeSize,
    /// Edge behavior: `false` = deadly walls, `true` = wrap around.
    pub wrap: bool,
}

impl SnakeOptions {
    /// Label for the edge mode, for the options page.
    #[no_panic]
    pub fn edge_label(self) -> &'static str {
        if self.wrap { "WRAP" } else { "WALLS" }
    }

    /// Adjusts the option at `item` one step. Edge mode ignores `up` — it's
    /// a plain toggle.
    #[no_panic]
    pub fn adjust(&mut self, item: usize, up: bool) {
        match item {
            ITEM_SIZE => {
                self.size = if up {
                    self.size.next()
                } else {
                    self.size.prev()
                };
            }
            ITEM_EDGES => self.wrap = !self.wrap,
            _ => {}
        }
    }
}
