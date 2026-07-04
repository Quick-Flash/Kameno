/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Persistent high-score table. Game state, not settings: the firmware
//! stores this under its own flash key (postcard-serialized), outside the
//! settings/protocol registry.

use serde::{Deserialize, Serialize};

pub const NUM_SCORES: usize = 5;

/// One finished game's result. `score == 0` marks an empty slot.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScoreEntry {
    pub score: u32,
    pub level: u8,
    pub lines: u16,
    /// Player initials, classic arcade style (ASCII uppercase).
    pub initials: [u8; 3],
}

impl Default for ScoreEntry {
    fn default() -> Self {
        Self {
            score: 0,
            level: 0,
            lines: 0,
            initials: *b"AAA",
        }
    }
}

/// Top-N table for one game, kept sorted descending by score.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HighScores {
    pub entries: [ScoreEntry; NUM_SCORES],
}

impl HighScores {
    /// Whether a game ending with `score` would make the table — checked
    /// before asking the player for initials.
    pub fn would_place(&self, score: u32) -> bool {
        score > 0 && self.entries.iter().any(|e| score > e.score)
    }

    /// Inserts `entry` at its rank if it beats an existing slot. Returns true
    /// if the table changed. Zero scores never place.
    pub fn submit(&mut self, entry: ScoreEntry) -> bool {
        if entry.score == 0 {
            return false;
        }
        let Some(rank) = self.entries.iter().position(|e| entry.score > e.score) else {
            return false;
        };
        self.entries[rank..].rotate_right(1);
        self.entries[rank] = entry;
        true
    }
}
