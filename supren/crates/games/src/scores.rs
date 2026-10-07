/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Persistent high-score table. Game state, not settings: the firmware
//! stores this under its own flash key (postcard-serialized), outside the
//! settings/protocol registry.

use postcard::experimental::max_size::MaxSize;
use serde::{Deserialize, Serialize};
use supren_no_panic::no_panic;

pub const NUM_SCORES: usize = 5;

/// One finished game's result. `score == 0` marks an empty slot.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, MaxSize)]
pub struct ScoreEntry {
    pub score: u32,
    pub level: u8,
    pub lines: u16,
    /// Player initials, classic arcade style (ASCII uppercase).
    pub initials: [u8; 3],
}

impl Default for ScoreEntry {
    #[no_panic]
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, MaxSize)]
pub struct HighScores {
    pub entries: [ScoreEntry; NUM_SCORES],
}

/// One finished sprint. `time_ms == 0` marks an empty slot.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, MaxSize)]
pub struct SprintEntry {
    pub time_ms: u32,
    pub level: u8,
    /// Player initials, classic arcade style (ASCII uppercase).
    pub initials: [u8; 3],
}

impl Default for SprintEntry {
    #[no_panic]
    fn default() -> Self {
        Self {
            time_ms: 0,
            level: 0,
            initials: *b"AAA",
        }
    }
}

/// Top-N sprint table for one game — sorted ascending by time (lower is
/// better), empty slots (0) last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, MaxSize)]
pub struct SprintScores {
    pub entries: [SprintEntry; NUM_SCORES],
}

impl SprintScores {
    /// Whether a finished sprint with `time_ms` would make the table.
    #[no_panic]
    pub fn would_place(&self, time_ms: u32) -> bool {
        time_ms > 0
            && self
                .entries
                .iter()
                .any(|e| e.time_ms == 0 || time_ms < e.time_ms)
    }

    /// Inserts `entry` at its rank if it beats an existing slot (or fills an
    /// empty one). Returns true if the table changed.
    #[no_panic]
    pub fn submit(&mut self, entry: SprintEntry) -> bool {
        if entry.time_ms == 0 {
            return false;
        }
        let Some(rank) = self
            .entries
            .iter()
            .position(|e| e.time_ms == 0 || entry.time_ms < e.time_ms)
        else {
            return false;
        };
        self.entries[rank..].rotate_right(1);
        self.entries[rank] = entry;
        true
    }
}

impl HighScores {
    /// Whether a game ending with `score` would make the table — checked
    /// before asking the player for initials.
    #[no_panic]
    pub fn would_place(&self, score: u32) -> bool {
        score > 0 && self.entries.iter().any(|e| score > e.score)
    }

    /// Inserts `entry` at its rank if it beats an existing slot. Returns true
    /// if the table changed. Zero scores never place.
    #[no_panic]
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
