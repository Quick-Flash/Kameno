/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! One finger on a screen of buttons: a tap when it lifts close to where
//! it went down, a drag once it moves further (which cancels the tap, so
//! sliding off a button does not press it).

/// How far a finger may move and still tap.
pub const SLOP: i32 = 18;

/// What the finger did since the last update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    None,
    /// It went down at [`Finger::start`].
    Down,
    /// It moved, past [`SLOP`]: [`Finger::delta`] from the start.
    Drag,
    /// It lifted without moving far.
    Tap,
    /// It lifted after a drag.
    DragEnd,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Finger {
    start: (i32, i32),
    at: (i32, i32),
    down: bool,
    dragging: bool,
}

impl Finger {
    pub const fn new() -> Self {
        Self { start: (0, 0), at: (0, 0), down: false, dragging: false }
    }

    /// The touch now: down at (x, y), or lifted (x and y ignored).
    pub fn update(&mut self, touching: bool, x: i32, y: i32) -> Event {
        match (self.down, touching) {
            (false, true) => {
                *self = Self { start: (x, y), at: (x, y), down: true, dragging: false };
                Event::Down
            }
            (true, true) => {
                self.at = (x, y);
                let (dx, dy) = self.delta();
                self.dragging |= dx.abs() > SLOP || dy.abs() > SLOP;
                if self.dragging { Event::Drag } else { Event::None }
            }
            (true, false) => {
                self.down = false;
                if self.dragging { Event::DragEnd } else { Event::Tap }
            }
            (false, false) => Event::None,
        }
    }

    /// Where the finger went down.
    pub fn start(&self) -> (i32, i32) {
        self.start
    }

    /// How far it has moved from there.
    pub fn delta(&self) -> (i32, i32) {
        (self.at.0 - self.start.0, self.at.1 - self.start.1)
    }
}

/// A first item, moved by a vertical drag of `dy` from `anchor` (one step
/// per `row_h` pixels of `per_row` items), kept within `0..=last`.
pub fn scrolled(anchor: usize, dy: i32, row_h: i32, per_row: usize, last: usize) -> usize {
    // Round to the nearest row; dragging up shows later items.
    let row_h = row_h.max(1);
    let rows = (row_h / 2 - dy).div_euclid(row_h);
    let moved = anchor as i64 + rows as i64 * per_row as i64;
    moved.clamp(0, last as i64) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tap_and_drag() {
        let mut f = Finger::new();
        assert_eq!(f.update(true, 100, 100), Event::Down);
        assert_eq!(f.update(true, 110, 105), Event::None);
        assert_eq!(f.update(false, 0, 0), Event::Tap);
        assert_eq!(f.update(true, 100, 100), Event::Down);
        assert_eq!(f.update(true, 100, 140), Event::Drag);
        // Back near the start: still a drag, not a tap.
        assert_eq!(f.update(true, 100, 102), Event::Drag);
        assert_eq!(f.update(false, 0, 0), Event::DragEnd);
        assert_eq!(f.update(false, 0, 0), Event::None);
    }

    #[test]
    fn scrolls_by_rows() {
        assert_eq!(scrolled(4, 0, 90, 2, 20), 4);
        assert_eq!(scrolled(4, -50, 90, 2, 20), 6);
        assert_eq!(scrolled(4, -40, 90, 2, 20), 4);
        assert_eq!(scrolled(4, 200, 90, 2, 20), 0);
        assert_eq!(scrolled(4, -2000, 90, 2, 20), 20);
    }
}
