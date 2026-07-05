/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Player-chosen game options, persisted by the firmware under their own
//! flash key (game data, not settings — same handling as [`crate::scores`]).

use serde::{Deserialize, Serialize};

/// Snake board-size presets. Each maps to a `width × height` that fits the
/// board region legibly; bigger = more room but smaller cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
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
    pub fn dims(self) -> (i8, i8) {
        match self {
            Self::Small => (12, 16),
            Self::Medium => (16, 22),
            Self::Large => (20, 28),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Small => "SMALL",
            Self::Medium => "MEDIUM",
            Self::Large => "LARGE",
        }
    }

    fn from_index(i: u8) -> Self {
        match i % Self::COUNT {
            0 => Self::Small,
            1 => Self::Medium,
            _ => Self::Large,
        }
    }

    fn index(self) -> u8 {
        match self {
            Self::Small => 0,
            Self::Medium => 1,
            Self::Large => 2,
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
pub struct SnakeOptions {
    pub size: SnakeSize,
    /// Edge behavior: `false` = deadly walls, `true` = wrap around.
    pub wrap: bool,
}

impl SnakeOptions {
    /// Label for the edge mode, for the options page.
    pub fn edge_label(self) -> &'static str {
        if self.wrap { "WRAP" } else { "WALLS" }
    }
}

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

/// Highest selectable starting level.
pub const MAX_START_LEVEL: u8 = 20;
/// Highest selectable garbage height (rows), keeping spawn room clear.
pub const MAX_GARBAGE_HEIGHT: u8 = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TetrisOptions {
    /// Level the game starts at — speed, scoring multiplier and palette all
    /// follow it, classic style.
    pub start_level: u8,
    /// Rows of random garbage pre-filled at the bottom of the board.
    pub garbage_height: u8,
}

impl TetrisOptions {
    /// Clamped copy — guards values loaded from flash.
    pub fn sanitized(self) -> Self {
        Self {
            start_level: self.start_level.min(MAX_START_LEVEL),
            garbage_height: self.garbage_height.min(MAX_GARBAGE_HEIGHT),
        }
    }
}
