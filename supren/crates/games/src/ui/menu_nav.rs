/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Wrapping menu-cursor driven by buttons or rotary encoder.

use crate::input::GameControls;
use supren_no_panic::no_panic;

/// Single wrapping cursor for any fixed-size list.
///
/// Holds `sel` in `[0, count)`.  Call [`step`] each input frame; read
/// [`sel`] when dispatching actions or rendering.
///
/// [`step`]: MenuNav::step
/// [`sel`]: MenuNav::sel
#[derive(Copy, Clone, Default)]
pub struct MenuNav {
    pub sel: usize,
}

impl MenuNav {
    #[no_panic]
    pub const fn new() -> Self {
        Self { sel: 0 }
    }

    /// Reset cursor to 0 (call when entering a fresh menu page).
    #[no_panic]
    pub fn reset(&mut self) {
        self.sel = 0;
    }

    /// Advance cursor by up/down button or encoder detent, wrapping around.
    /// Returns `true` if the cursor moved.
    #[no_panic]
    pub fn step(&mut self, c: &GameControls, count: usize) -> bool {
        // `% count` below panics unconditionally on a zero divisor
        // (independent of `overflow-checks`), crashing the whole device
        // under panic = "immediate-abort". Every call site today passes a
        // nonzero constant, but this is shared cursor infra used across
        // several games — an empty list must be a no-op, not a landmine
        // for whichever future caller doesn't guarantee that.
        if count == 0 {
            return false;
        }
        if c.menu_previous() {
            self.sel = if self.sel == 0 {
                count - 1
            } else {
                self.sel - 1
            };
            true
        } else if c.menu_next() {
            self.sel = (self.sel + 1) % count;
            true
        } else {
            false
        }
    }
}
