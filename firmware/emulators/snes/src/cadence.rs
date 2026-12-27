/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! When the pictures of a game go to the display.
//!
//! Frames take different times to emulate and draw. A picture that was shown as soon as it is ready would come a
//! refresh late after a long frame, and the next one early: both can be seen, though all pictures are shown. So all
//! come the same number of refreshes after their frame, as many as the late ones need.

/// Pictures in a row that all were ready a refresh earlier than needed, before they come that much earlier.
const PATIENCE: u32 = 1800;
/// After each time that this was wrong, it takes twice as many, up to these.
const MOST_PATIENCE: u32 = PATIENCE * 16;
/// With so many newer pictures that wait, there is no room for the next one.
const MOST_WAITING: u32 = 2;
/// No picture waits for more refreshes. The game was paused, or is another one.
const MOST_WAIT: i32 = 4;

#[derive(Clone, Debug)]
pub struct Cadence {
    /// The refresh for a frame, less its number.
    offset: Option<u32>,
    /// Pictures since one was not ready a refresh earlier.
    early: u32,
    patience: u32,
}

impl Default for Cadence {
    fn default() -> Self {
        Self::new()
    }
}

impl Cadence {
    #[must_use]
    pub const fn new() -> Self {
        Self { offset: None, early: 0, patience: PATIENCE }
    }

    /// The refresh for the picture of `frame`, which is ready at refresh `now`, when so many newer ones are `waiting`.
    /// Both numbers go on without end.
    pub fn refresh_for(&mut self, frame: u32, now: u32, waiting: u32) -> u32 {
        let first = now.wrapping_sub(frame);
        let offset = self.offset.unwrap_or(first);
        let wait = offset.wrapping_sub(first).cast_signed();
        if !(0..=MOST_WAIT).contains(&wait) {
            if self.early == 0 && wait == -1 {
                // It was just made earlier, or the time for it is short.
                self.patience = (self.patience * 2).min(MOST_PATIENCE);
            }
            self.offset = Some(first);
            self.early = 0;
            return now;
        }
        self.early = if wait == 0 { 0 } else { self.early + 1 };
        self.offset = Some(if self.early >= self.patience || wait > 0 && waiting >= MOST_WAITING {
            self.early = 0;
            offset.wrapping_sub(1)
        } else {
            offset
        });
        self.offset.unwrap_or(offset).wrapping_add(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_picture_makes_the_next_ones_wait() {
        let mut cadence = Cadence::new();
        assert_eq!(cadence.refresh_for(10, 100, 0), 100);
        assert_eq!(cadence.refresh_for(11, 101, 0), 101);
        // One refresh late.
        assert_eq!(cadence.refresh_for(12, 103, 0), 103);
        // The game has made up for it, but its pictures come evenly.
        for frame in 13..200 {
            assert_eq!(cadence.refresh_for(frame, frame + 90, 0), frame + 91);
        }
        // Now another late one is not seen.
        assert_eq!(cadence.refresh_for(200, 291, 0), 291);
        // A frame without a new picture changes nothing.
        assert_eq!(cadence.refresh_for(202, 292, 0), 293);
    }

    #[test]
    fn pictures_do_not_pile_up() {
        let mut cadence = Cadence::new();
        cadence.refresh_for(0, 0, 0);
        assert_eq!(cadence.refresh_for(1, 4, 0), 4);
        // Three refreshes behind, with the game in time again.
        assert_eq!(cadence.refresh_for(2, 4, 2), 4);
        assert_eq!(cadence.refresh_for(3, 4, 2), 4);
        assert_eq!(cadence.refresh_for(4, 4, 1), 5);
        assert_eq!(cadence.refresh_for(5, 5, 1), 6);
    }

    #[test]
    fn numbers_can_wrap() {
        let mut cadence = Cadence::new();
        assert_eq!(cadence.refresh_for(u32::MAX, 5, 0), 5);
        assert_eq!(cadence.refresh_for(0, 7, 0), 7);
        assert_eq!(cadence.refresh_for(1, 7, 0), 8);
    }

    #[test]
    fn it_gets_earlier_after_a_while() {
        let mut cadence = Cadence::new();
        cadence.refresh_for(0, 1, 0);
        for frame in 1..PATIENCE {
            assert_eq!(cadence.refresh_for(frame, frame, 0), frame + 1);
        }
        assert_eq!(cadence.refresh_for(PATIENCE, PATIENCE, 0), PATIENCE);
        // That was wrong: it takes longer the next time.
        let late = PATIENCE + 1;
        assert_eq!(cadence.refresh_for(late, late + 1, 0), late + 1);
        for frame in late + 1..late + 2 * PATIENCE {
            assert_eq!(cadence.refresh_for(frame, frame, 0), frame + 1);
        }
        assert_eq!(cadence.refresh_for(late + 2 * PATIENCE, late + 2 * PATIENCE, 0), late + 2 * PATIENCE);
    }

    #[test]
    fn another_game_or_a_pause_begins_anew() {
        let mut cadence = Cadence::new();
        cadence.refresh_for(1000, 1000, 0);
        assert_eq!(cadence.refresh_for(1001, 5000, 0), 5000);
        assert_eq!(cadence.refresh_for(1002, 5001, 0), 5001);
        assert_eq!(cadence.refresh_for(9000, 5002, 0), 5002);
    }
}
