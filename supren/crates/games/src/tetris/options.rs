/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Tetris player-chosen options, persisted by the firmware under their own
//! flash key.

use postcard::experimental::max_size::MaxSize;
use serde::{Deserialize, Serialize};
use supren_no_panic::no_panic;

/// Highest selectable starting level.
pub const MAX_START_LEVEL: u8 = 20;
/// Highest selectable garbage height (rows), keeping spawn room clear.
pub const MAX_GARBAGE_HEIGHT: u8 = 10;

/// Options-page row indices — level, garbage height, then back.
pub const ITEM_COUNT: usize = 3;
pub const ITEM_LEVEL: usize = 0;
pub const ITEM_HEIGHT: usize = 1;
pub const ITEM_BACK: usize = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, MaxSize)]
pub struct TetrisOptions {
    /// Level the game starts at — speed, scoring multiplier and palette all
    /// follow it, classic style.
    pub start_level: u8,
    /// Rows of random garbage pre-filled at the bottom of the board.
    pub garbage_height: u8,
}

impl TetrisOptions {
    /// Clamped copy — guards values loaded from flash.
    #[no_panic]
    pub fn sanitized(self) -> Self {
        Self {
            start_level: self.start_level.min(MAX_START_LEVEL),
            garbage_height: self.garbage_height.min(MAX_GARBAGE_HEIGHT),
        }
    }

    /// Adjusts the option at `item` one step, wrapping at its bounds.
    #[no_panic]
    pub fn adjust(&mut self, item: usize, up: bool) {
        let (v, max) = match item {
            ITEM_LEVEL => (&mut self.start_level, MAX_START_LEVEL),
            _ => (&mut self.garbage_height, MAX_GARBAGE_HEIGHT),
        };
        *v = if up {
            if *v >= max { 0 } else { *v + 1 }
        } else if *v == 0 {
            max
        } else {
            *v - 1
        };
    }
}
