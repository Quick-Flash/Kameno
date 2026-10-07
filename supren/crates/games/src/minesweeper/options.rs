/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Minesweeper player-chosen options, persisted by the firmware under their own
//! flash key.

use postcard::experimental::max_size::MaxSize;
use serde::{Deserialize, Serialize};
use supren_no_panic::no_panic;

/// Minesweeper difficulty preset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, MaxSize)]
pub enum MinesweeperPreset {
    #[default]
    Beginner,
    Intermediate,
    Expert,
    Custom,
}

impl MinesweeperPreset {
    const COUNT: u8 = 4;

    #[no_panic]
    pub fn label(self) -> &'static str {
        match self {
            Self::Beginner => "BEGINNER",
            Self::Intermediate => "INTERM.",
            Self::Expert => "EXPERT",
            Self::Custom => "CUSTOM",
        }
    }

    #[no_panic]
    fn from_index(i: u8) -> Self {
        match i % Self::COUNT {
            0 => Self::Beginner,
            1 => Self::Intermediate,
            2 => Self::Expert,
            _ => Self::Custom,
        }
    }

    #[no_panic]
    fn index(self) -> u8 {
        match self {
            Self::Beginner => 0,
            Self::Intermediate => 1,
            Self::Expert => 2,
            Self::Custom => 3,
        }
    }

    #[no_panic]
    pub fn next(self) -> Self {
        Self::from_index(self.index() + 1)
    }

    #[no_panic]
    pub fn prev(self) -> Self {
        Self::from_index(self.index() + Self::COUNT - 1)
    }
}

/// Options-page row indices.
pub const ITEM_COUNT: usize = 5;
pub const ITEM_PRESET: usize = 0;
pub const ITEM_COLS: usize = 1;
pub const ITEM_ROWS: usize = 2;
pub const ITEM_MINES: usize = 3;
pub const ITEM_BACK: usize = 4;

/// Minesweeper board configuration and cell zoom.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, MaxSize)]
pub struct MinesweeperOptions {
    pub preset: MinesweeperPreset,
    /// Custom board width (MIN_DIM..=MAX_DIM). Used only when `preset == Custom`.
    pub custom_cols: u8,
    /// Custom board height (MIN_DIM..=MAX_DIM). Used only when `preset == Custom`.
    pub custom_rows: u8,
    /// Mine density for Custom preset (MIN_MINE_PCT..=MAX_MINE_PCT percent).
    pub custom_mine_pct: u8,
    /// Cell pixel size (zoom). Saved between sessions; adjusted in-game via encoder.
    pub cell_px: u8,
}

impl Default for MinesweeperOptions {
    #[no_panic]
    fn default() -> Self {
        Self {
            preset: MinesweeperPreset::Beginner,
            custom_cols: 9,
            custom_rows: 9,
            custom_mine_pct: 15,
            cell_px: 24,
        }
    }
}

impl MinesweeperOptions {
    pub const MIN_DIM: u8 = 5;
    pub const MAX_DIM: u8 = 50;
    pub const MIN_MINE_PCT: u8 = 5;
    pub const MAX_MINE_PCT: u8 = 50;
    pub const MIN_CELL: u8 = 6;
    pub const MAX_CELL: u8 = 24;

    #[no_panic]
    pub fn cols(self) -> u8 {
        match self.preset {
            MinesweeperPreset::Beginner => 9,
            MinesweeperPreset::Intermediate => 16,
            MinesweeperPreset::Expert => 30,
            MinesweeperPreset::Custom => self.custom_cols.clamp(Self::MIN_DIM, Self::MAX_DIM),
        }
    }

    #[no_panic]
    pub fn rows(self) -> u8 {
        match self.preset {
            MinesweeperPreset::Beginner => 9,
            MinesweeperPreset::Intermediate => 16,
            MinesweeperPreset::Expert => 16,
            MinesweeperPreset::Custom => self.custom_rows.clamp(Self::MIN_DIM, Self::MAX_DIM),
        }
    }

    #[no_panic]
    pub fn mines(self) -> u16 {
        match self.preset {
            MinesweeperPreset::Beginner => 10,
            MinesweeperPreset::Intermediate => 40,
            MinesweeperPreset::Expert => 99,
            MinesweeperPreset::Custom => {
                let pct = self
                    .custom_mine_pct
                    .clamp(Self::MIN_MINE_PCT, Self::MAX_MINE_PCT);
                let cells = self.cols() as u16 * self.rows() as u16;
                let count = cells * pct as u16 / 100;
                count.max(1).min(cells.saturating_sub(9))
            }
        }
    }

    /// Display density: fixed labels for presets, actual pct for Custom.
    #[no_panic]
    pub fn mine_pct(self) -> u8 {
        match self.preset {
            MinesweeperPreset::Beginner => 12,
            MinesweeperPreset::Intermediate => 16,
            MinesweeperPreset::Expert => 21,
            MinesweeperPreset::Custom => self.custom_mine_pct,
        }
    }

    /// Adjusts the option at `item` one step. Editing COLS/ROWS/MINES
    /// switches the preset to Custom first, matching the options page's
    /// "editing a dimension always means Custom" behavior.
    #[no_panic]
    pub fn adjust(&mut self, item: usize, up: bool) {
        match item {
            ITEM_PRESET => {
                self.preset = if up {
                    self.preset.next()
                } else {
                    self.preset.prev()
                };
            }
            ITEM_COLS => {
                self.preset = MinesweeperPreset::Custom;
                if up && self.custom_cols < Self::MAX_DIM {
                    self.custom_cols += 1;
                } else if !up && self.custom_cols > Self::MIN_DIM {
                    self.custom_cols -= 1;
                }
            }
            ITEM_ROWS => {
                self.preset = MinesweeperPreset::Custom;
                if up && self.custom_rows < Self::MAX_DIM {
                    self.custom_rows += 1;
                } else if !up && self.custom_rows > Self::MIN_DIM {
                    self.custom_rows -= 1;
                }
            }
            ITEM_MINES => {
                self.preset = MinesweeperPreset::Custom;
                if up {
                    self.custom_mine_pct = (self.custom_mine_pct + 1).min(Self::MAX_MINE_PCT);
                } else {
                    self.custom_mine_pct = self
                        .custom_mine_pct
                        .saturating_sub(1)
                        .max(Self::MIN_MINE_PCT);
                }
            }
            _ => {}
        }
    }
}
