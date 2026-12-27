/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Moving around with a game controller: the D-pad or stick goes from
//! control to control, A presses the one in the ring, and B goes back. The
//! screens see touches ([`frame_ui::focus`]).

use alloc::boxed::Box;
use core::cell::Cell;
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use frame_ui::Rect;
use frame_ui::focus::{Direction, Focus, Step, Stop};
use hid_gamepad::map::{A, B, DOWN, LEFT, RIGHT, UP};

use crate::games::controller::{CONTROLS, PRESSED};

/// A direction held on repeats after this, and then each time after that, ms.
const REPEAT_MS: (u32, u32) = (400, 110);
/// Where a photo is touched to show its controls, or put them away.
const PHOTO: (i32, i32) = (512, 300);
const DIRECTIONS: [(usize, Direction); 4] = [(UP, Direction::Up), (DOWN, Direction::Down), (LEFT, Direction::Left), (RIGHT, Direction::Right)];

/// In PSRAM, and taken out while used: only the renderer does.
static FOCUS: Mutex<CriticalSectionRawMutex, Cell<Option<Box<Focus>>>> = Mutex::new(Cell::new(None));
/// The ring shows: a controller was used last, not a finger.
static RING: AtomicBool = AtomicBool::new(false);

/// Call once, early: this puts the focus on the stack for a moment.
#[inline(never)]
pub fn init() {
    let focus = Box::new(Focus::new());
    FOCUS.lock(|f| f.set(Some(focus)));
}

fn with<R>(f: impl FnOnce(&mut Focus) -> R) -> Option<R> {
    let mut focus = FOCUS.lock(Cell::take)?;
    let result = f(&mut focus);
    FOCUS.lock(|f| f.set(Some(focus)));
    Some(result)
}

/// The controls of the screen being drawn (`Canvas::with_stops`).
pub fn stops(stops: &mut dyn Iterator<Item = Stop>) -> Option<Rect> {
    if !RING.load(Relaxed) {
        return None;
    }
    with(|f| f.set(stops))?
}

/// Where the ring is.
pub fn ring() -> Option<Rect> {
    if !RING.load(Relaxed) {
        return None;
    }
    with(|f| f.at())?
}

/// Another screen comes up.
pub fn forget() {
    with(Focus::clear);
}

/// What a controller is on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum On {
    /// A screen of controls.
    Screen,
    /// A photo or video alone.
    Photo,
    /// One with its controls.
    PhotoControls,
    /// Something that uses the buttons itself.
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Does {
    Nothing,
    Touch((i32, i32)),
    /// To the next photo (1) or the one before (-1).
    Turn(i8),
    /// Away from the photos.
    Leave,
}

/// The touch under way.
#[derive(Clone, Copy)]
enum Touch {
    None,
    /// While this control is held.
    Hold((i32, i32), usize),
    /// Moves there, then lifts.
    Then((i32, i32)),
}

pub struct Nav {
    touch: Touch,
    /// It touched last time.
    down: bool,
    /// The direction held, and when it repeats.
    repeat: Option<(usize, u32)>,
}

impl Nav {
    pub const fn new() -> Self {
        Self { touch: Touch::None, down: false, repeat: None }
    }

    /// Call each time round. `finger`: one is on the panel, and goes first.
    pub fn update(&mut self, now_ms: u32, on: On, finger: bool, dirty: &mut bool) -> Does {
        let does = self.next(now_ms, on, finger, dirty);
        self.down = matches!(does, Does::Touch(_));
        does
    }

    fn next(&mut self, now_ms: u32, on: On, finger: bool, dirty: &mut bool) -> Does {
        let pressed = PRESSED.swap(0, Relaxed);
        let held = CONTROLS.load(Relaxed);
        if finger || on == On::Other {
            *self = Self::new();
            if finger {
                *dirty |= RING.swap(false, Relaxed);
            } else if pressed != 0 {
                RING.store(true, Relaxed);
            }
            return Does::Nothing;
        }
        match self.touch {
            Touch::Hold(at, control) if held & 1 << control != 0 => {
                PRESSED.fetch_or(pressed, Relaxed);
                return Does::Touch(at);
            }
            Touch::Then(at) => {
                self.touch = Touch::None;
                PRESSED.fetch_or(pressed, Relaxed);
                return Does::Touch(at);
            }
            _ => self.touch = Touch::None,
        }
        if self.down {
            // It lifts now; what was pressed meanwhile comes next.
            PRESSED.fetch_or(pressed, Relaxed);
            return Does::Nothing;
        }
        let went = |control: usize| pressed & 1 << control != 0;
        if on == On::Photo {
            RING.fetch_or(pressed != 0, Relaxed);
            return match () {
                _ if went(A) => Does::Touch(PHOTO),
                _ if went(B) => Does::Leave,
                _ if went(RIGHT) => Does::Turn(1),
                _ if went(LEFT) => Does::Turn(-1),
                _ => Does::Nothing,
            };
        }
        let direction = self.direction(now_ms, pressed, held);
        if !went(A) && !went(B) && direction.is_none() {
            return Does::Nothing;
        }
        // The first press only shows where the ring is.
        if !RING.swap(true, Relaxed) {
            *dirty = true;
            return Does::Nothing;
        }
        if went(A) || went(B) {
            let control = if went(A) { A } else { B };
            if control == B && on == On::PhotoControls {
                return Does::Touch(PHOTO);
            }
            let Some(at) = with(|f| if control == A { f.point() } else { f.back() }).flatten() else { return Does::Nothing };
            self.touch = Touch::Hold(at, control);
            return Does::Touch(at);
        }
        match direction.and_then(|d| with(|f| f.go(d))) {
            Some(Step::Moved) => {
                *dirty = true;
                Does::Nothing
            }
            Some(Step::Touch(at)) => Does::Touch(at),
            Some(Step::Drag(from, to)) => {
                self.touch = Touch::Then(to);
                Does::Touch(from)
            }
            Some(Step::Stay) | None => Does::Nothing,
        }
    }

    /// The direction to go now, if any.
    fn direction(&mut self, now_ms: u32, pressed: u16, held: u16) -> Option<Direction> {
        if let Some(&(control, direction)) = DIRECTIONS.iter().find(|(control, _)| pressed & 1 << control != 0) {
            self.repeat = Some((control, now_ms.wrapping_add(REPEAT_MS.0)));
            return Some(direction);
        }
        let (control, at) = self.repeat?;
        if held & 1 << control == 0 {
            self.repeat = None;
            return None;
        }
        if (now_ms.wrapping_sub(at) as i32) < 0 {
            return None;
        }
        self.repeat = Some((control, now_ms.wrapping_add(REPEAT_MS.1)));
        DIRECTIONS.iter().find(|(c, _)| *c == control).map(|&(_, direction)| direction)
    }
}
