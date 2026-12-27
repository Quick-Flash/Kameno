/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Moving over a screen with a game controller: the screen says where its
//! controls are as it draws ([`crate::Canvas::stops`]), and [`Focus`] goes
//! from one to the next. What it answers are touches, so the screens need
//! nothing else for it.

use crate::{Rect, widgets};

/// A control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stop {
    pub rect: Rect,
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Button,
    /// In the list of this number, which scrolls by dragging.
    Item(u8),
    /// Scrolls that list; there only while it has more that way.
    Scroll { list: u8, up: bool },
    /// Set by a touch on its track.
    Slider { track: Rect, percent: u8, upright: bool },
}

impl Stop {
    const NONE: Self = Self::button(Rect::new(0, 0, 0, 0));

    pub const fn button(rect: Rect) -> Self {
        Self { rect, kind: Kind::Button }
    }

    pub const fn item(rect: Rect, list: u8) -> Self {
        Self { rect, kind: Kind::Item(list) }
    }

    pub const fn scroll(rect: Rect, list: u8, up: bool) -> Self {
        Self { rect, kind: Kind::Scroll { list, up } }
    }

    /// Lies across, its track as wide as `rect`.
    pub const fn slider(rect: Rect, percent: u8) -> Self {
        Self { rect, kind: Kind::Slider { track: rect, percent, upright: false } }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// What a step in a direction asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Nothing is there.
    Stay,
    /// Another control has the focus: draw again.
    Moved,
    /// Touch here, for a slider.
    Touch((i32, i32)),
    /// Drag from here to there, for a list.
    Drag((i32, i32), (i32, i32)),
}

/// More than any screen has (writing a recipe: about 50).
const MAX: usize = 96;
/// One step of a slider, percent.
const SLIDE: u8 = 5;
/// More than lies between the rows of any list.
const GAP: i32 = 12;

pub struct Focus {
    stops: [Stop; MAX],
    len: usize,
    /// The control it is on.
    at: Option<Rect>,
}

fn distance(a: Rect, b: Rect) -> i32 {
    let ((ax, ay), (bx, by)) = (a.center(), b.center());
    (ax - bx).abs() + (ay - by).abs()
}

/// How far `to` is from `from` that way; `None`: it is not that way.
fn cost(from: Rect, to: Rect, direction: Direction) -> Option<i32> {
    // Turned and mirrored so that the way is to the right.
    let turn = |r: Rect| match direction {
        Direction::Right => r,
        Direction::Left => Rect::new(-r.right(), r.y, r.w, r.h),
        Direction::Down => Rect::new(r.y, r.x, r.h, r.w),
        Direction::Up => Rect::new(-r.bottom(), r.x, r.h, r.w),
    };
    let (from, to) = (turn(from), turn(to));
    let ((fx, fy), (tx, ty)) = (from.center(), to.center());
    if tx <= fx || (to.x < fx && tx < from.right()) {
        return None;
    }
    // Beside it, rather than nearer but aslant.
    let aslant = (to.y - from.bottom()).max(from.y - to.bottom()).max(0);
    Some(tx - fx + 4 * aslant + (ty - fy).abs() / 2)
}

impl Focus {
    pub const fn new() -> Self {
        Self { stops: [Stop::NONE; MAX], len: 0, at: None }
    }

    /// Another screen: start afresh.
    pub fn clear(&mut self) {
        (self.len, self.at) = (0, None);
    }

    fn stops(&self) -> &[Stop] {
        self.stops.get(..self.len).unwrap_or(&[])
    }

    /// The controls on screen now, those on top first. The focus stays, or
    /// goes to the control nearest to where it was. Returns where it is.
    pub fn set(&mut self, stops: &mut dyn Iterator<Item = Stop>) -> Option<Rect> {
        self.len = 0;
        for (slot, stop) in self.stops.iter_mut().zip(stops) {
            *slot = stop;
            self.len += 1;
        }
        self.at = match self.at {
            Some(at) => self.stops().iter().map(|s| s.rect).min_by_key(|&r| (r != at, distance(at, r))),
            None => self.stops().iter().map(|s| s.rect).min_by_key(|&r| r == widgets::BACK),
        };
        self.at
    }

    pub fn at(&self) -> Option<Rect> {
        self.at
    }

    fn index(&self) -> Option<usize> {
        self.stops().iter().position(|s| Some(s.rect) == self.at)
    }

    /// Where a touch presses the control in focus.
    pub fn point(&self) -> Option<(i32, i32)> {
        let i = self.index()?;
        let stop = self.stops().get(i)?;
        if let Kind::Slider { track, percent, upright } = stop.kind {
            return Some(on_track(track, percent, upright));
        }
        // Not on a smaller control that lies on it.
        let r = stop.rect;
        let (cx, cy) = r.center();
        [(cx, cy), (r.x + r.w / 4, cy), (r.x + r.w * 3 / 4, cy), (cx, r.y + r.h / 4), (cx, r.y + r.h * 3 / 4), (r.x + 12, r.y + 12)]
            .into_iter()
            .find(|&(x, y)| !self.stops().iter().take(i).any(|s| s.rect.contains(x, y)))
    }

    /// Where a touch goes back: on the back button, or on the answer that
    /// changes nothing.
    pub fn back(&self) -> Option<(i32, i32)> {
        [widgets::BACK, widgets::ASK_KEEP].into_iter().find(|&r| self.stops().iter().any(|s| s.rect == r)).map(|r| r.center())
    }

    pub fn go(&mut self, direction: Direction) -> Step {
        let Some(now) = self.index().and_then(|i| self.stops().get(i)).copied() else { return Step::Stay };
        let vertical = matches!(direction, Direction::Up | Direction::Down);
        let up = direction == Direction::Up;
        if let Kind::Slider { track, percent, upright } = now.kind
            && upright == vertical
        {
            let more = matches!(direction, Direction::Up | Direction::Right);
            let percent = if more { (percent + SLIDE).min(100) } else { percent.saturating_sub(SLIDE) };
            return Step::Touch(on_track(track, percent, upright));
        }
        let next = self
            .stops()
            .iter()
            .filter_map(|s| Some((cost(now.rect, s.rect, direction)?, *s)))
            .min_by_key(|&(cost, _)| cost)
            .map(|(_, s)| s);
        // Past the end of what is shown of a list, there is more of it first.
        if let Kind::Item(list) = now.kind
            && vertical
            && next.is_none_or(|n| n.kind != now.kind)
            && self.stops().iter().any(|s| s.kind == Kind::Scroll { list, up })
            && let Some((x, y)) = self.point()
        {
            let by = now.rect.h + GAP;
            return Step::Drag((x, y), (x, if up { y + by } else { y - by }));
        }
        match next {
            Some(next) => {
                self.at = Some(next.rect);
                Step::Moved
            }
            None => Step::Stay,
        }
    }
}

impl Default for Focus {
    fn default() -> Self {
        Self::new()
    }
}

/// Where `percent` is on a slider's track.
fn on_track(track: Rect, percent: u8, upright: bool) -> (i32, i32) {
    let (cx, cy) = track.center();
    let along = |length: i32| (length * i32::from(percent.min(100)) + 50) / 100;
    if upright { (cx, track.bottom() - along(track.h)) } else { (track.x + along(track.w), cy) }
}

/// For the tests of the screens.
#[cfg(test)]
pub(crate) mod reach {
    extern crate std;
    use super::*;
    use std::cell::RefCell;
    use std::vec::Vec;

    std::thread_local!(static STOPS: RefCell<Vec<Stop>> = const { RefCell::new(Vec::new()) });

    /// Every control of the screen that `draw` draws can be gone to from the
    /// first one, and pressed.
    pub fn all(name: &str, draw: impl FnOnce(&mut crate::Canvas<'_>)) {
        STOPS.take();
        let mut px = std::vec![0u16; 1024 * 600];
        draw(&mut crate::Canvas::new(&mut px, 1024, 600).with_stops(|stops| {
            STOPS.with_borrow_mut(|all| all.extend(stops));
            None
        }));
        let stops = STOPS.take();
        assert!((1..=MAX).contains(&stops.len()), "{name}: {} controls", stops.len());
        let mut f = Focus::new();
        let mut seen = std::vec![f.set(&mut stops.iter().copied()).unwrap()];
        let mut next = 0;
        while let Some(&from) = seen.get(next) {
            f.at = Some(from);
            let (x, y) = f.point().unwrap_or_else(|| panic!("{name}: {from:?} is covered"));
            assert!((0..1024).contains(&x) && (0..600).contains(&y));
            for direction in [Direction::Up, Direction::Down, Direction::Left, Direction::Right] {
                f.at = Some(from);
                f.go(direction);
                seen.extend(f.at.filter(|at| !seen.contains(at)));
            }
            next += 1;
        }
        let missed: Vec<_> = stops.iter().filter(|s| !seen.contains(&s.rect)).collect();
        assert!(missed.is_empty(), "{name}: no way to {missed:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn focus(stops: &[Stop]) -> Focus {
        let mut f = Focus::new();
        f.set(&mut stops.iter().copied());
        f
    }

    /// Two columns of a list, a back button above and scroll buttons beside.
    fn list(up: bool, down: bool) -> impl Iterator<Item = Stop> {
        [Stop::button(widgets::BACK)]
            .into_iter()
            .chain((0..6).map(|i| Stop::item(Rect::new(40 + i % 2 * 212, 112 + i / 2 * 92, 200, 80), 1)))
            .chain(up.then_some(Stop::scroll(Rect::new(904, 112, 80, 130), 1, true)))
            .chain(down.then_some(Stop::scroll(Rect::new(904, 250, 80, 130), 1, false)))
    }

    #[test]
    fn walks_a_grid() {
        let mut f = Focus::new();
        assert_eq!(f.go(Direction::Down), Step::Stay, "nothing drawn yet");
        assert_eq!(f.set(&mut list(false, false)), Some(Rect::new(40, 112, 200, 80)), "not the back button");
        assert_eq!(f.go(Direction::Right), Step::Moved);
        assert_eq!(f.go(Direction::Down), Step::Moved);
        assert_eq!(f.at(), Some(Rect::new(252, 204, 200, 80)));
        assert_eq!(f.go(Direction::Right), Step::Stay);
        f.go(Direction::Down);
        assert_eq!(f.go(Direction::Down), Step::Stay, "the end");
        (0..3).for_each(|_| assert_eq!(f.go(Direction::Up), Step::Moved));
        assert_eq!(f.at(), Some(widgets::BACK));
        assert_eq!(f.back(), Some(widgets::BACK.center()));
    }

    #[test]
    fn scrolls_a_list_before_leaving_it() {
        let mut f = Focus::new();
        f.set(&mut list(true, true));
        let top = Rect::new(40, 112, 200, 80).center();
        assert_eq!(f.go(Direction::Up), Step::Drag(top, (top.0, top.1 + 92)));
        f.go(Direction::Down);
        f.go(Direction::Down);
        let Step::Drag(from, to) = f.go(Direction::Down) else { panic!() };
        assert_eq!(crate::touch::scrolled(2, to.1 - from.1, 92, 2, 20), 4, "by one row");
        // The scroll button goes at the end: the focus finds a neighbour.
        f.go(Direction::Right);
        assert_eq!(f.go(Direction::Right), Step::Moved);
        assert_eq!(f.at(), Some(Rect::new(904, 250, 80, 130)));
        f.set(&mut list(false, false));
        assert!(f.at().is_some_and(|r| r.x == 252));
    }

    #[test]
    fn slides() {
        let track = Rect::new(500, 100, 330, 47);
        let mut f = focus(&[Stop::slider(track, 80), Stop::button(Rect::new(500, 160, 76, 47))]);
        let Step::Touch((x, _)) = f.go(Direction::Right) else { panic!() };
        assert_eq!((widgets::slider_value(track, x) * 100.0 + 0.5) as u8, 85);
        let Step::Touch((x, _)) = f.go(Direction::Left) else { panic!() };
        assert_eq!((widgets::slider_value(track, x) * 100.0 + 0.5) as u8, 75);
        assert_eq!(f.go(Direction::Down), Step::Moved);
        let track = Rect::new(962, 176, 8, 300);
        let kind = Kind::Slider { track, percent: 100, upright: true };
        let mut f = focus(&[Stop { rect: Rect::new(924, 136, 84, 420), kind }]);
        assert_eq!(f.go(Direction::Up), Step::Touch((966, 176)), "no further");
    }

    #[test]
    fn presses_beside_what_lies_on_it() {
        let (card, play) = (Rect::new(40, 452, 944, 116), Rect::new(472, 470, 80, 80));
        let mut f = focus(&[Stop::button(play), Stop::button(card)]);
        assert_eq!(f.point(), Some(play.center()));
        f.at = Some(card);
        let (x, y) = f.point().unwrap();
        assert!(card.contains(x, y) && !play.contains(x, y));
    }
}
