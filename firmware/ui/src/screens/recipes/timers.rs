/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// A kitchen timer; all-zero is a free one.
#[derive(Clone, Copy)]
pub(super) struct Timer {
    /// The step it was started from, plus one; 0: free.
    pub(super) step: u16,
    /// When it ends, ms (the caller's clock).
    pub(super) end: u32,
}

pub(super) const FREE: Timer = Timer { step: 0, end: 0 };

impl Timer {
    pub(super) fn step(self) -> Option<usize> {
        usize::from(self.step).checked_sub(1)
    }

    pub(super) fn rung(self, now_ms: u32) -> bool {
        self.step != 0 && now_ms.wrapping_sub(self.end) as i32 >= 0
    }
}


impl Book {
    /// A timer has run out and nobody has stopped it yet.
    pub fn ringing(&self, now_ms: u32) -> bool {
        self.timers.iter().any(|t| t.rung(now_ms))
    }

    /// The speaker should beep: a timer ran out in the last two minutes.
    pub fn sounding(&self, now_ms: u32) -> bool {
        self.timers
            .iter()
            .any(|t| t.rung(now_ms) && now_ms.wrapping_sub(t.end) < RING_MS)
    }

    /// Whether the screen changes each second (a timer runs).
    pub fn ticking(&self) -> bool {
        self.timers.iter().any(|t| t.step != 0)
    }

    pub(super) fn timer_for(&self, step: usize) -> Option<usize> {
        self.timers.iter().position(|t| t.step() == Some(step))
    }

    /// Step `s`'s timer, seconds (0: none): set by hand, else as written.
    pub(super) fn step_secs(&self, s: usize) -> u32 {
        match self.set.get(s).copied().unwrap_or(0) {
            0 => self.recipe().steps().nth(s).and_then(duration).unwrap_or(0),
            set => set - 1,
        }
    }

}

/// Seconds left on `t`.
pub(super) fn left(t: Timer, now_ms: u32) -> u32 {
    t.end.wrapping_sub(now_ms).div_ceil(1000)
}
