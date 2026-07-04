/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::rng::XorShift64;
use crate::scores::ScoreEntry;
use crate::tetris::Tetris;

/// Gravity interval per level, ms per row — keeps accelerating all the way
/// to level 29 (the NES "kill screen" speed), then stays there.
#[rustfmt::skip]
const LEVEL_DROP_MS: [u64; 30] = [
    800, 700, 600, 500, 430, 360, 300, 240, 180, 120, // 0–9
    100, 100, 100,                                    // 10–12
    85, 85, 85,                                       // 13–15
    70, 70, 70,                                       // 16–18
    50, 50, 50, 50, 50, 50, 50, 50, 50, 50,           // 19–28
    33,                                               // 29
];

/// Gravity interval while soft drop (down held) is active.
const SOFT_DROP_MS: u64 = 50;

/// How long completed rows blink before collapsing.
const CLEAR_BLINK_TOTAL_MS: u64 = 600;
/// Blink half-period: rows toggle visible/hidden at this rate.
const CLEAR_BLINK_PHASE_MS: u64 = 150;

/// A running Tetris game plus its wall-clock timing (gravity and the
/// line-clear blink). Hardware-agnostic: the UI feeds it `now_ms` ticks and
/// control events, and renders from `self.game`'s public state.
pub struct TetrisSession {
    pub game: Tetris<XorShift64>,
    /// When the last gravity step ran. The next runs `drop_interval()` later,
    /// so toggling soft drop reshapes the deadline naturally in both
    /// directions (engage → soon, release → back to the slow cadence).
    last_drop_ms: u64,
    /// Down is held: gravity runs at `SOFT_DROP_MS` and each row scores.
    soft_drop: bool,
    /// Set when the game entered the line-clear phase; rows collapse
    /// `CLEAR_BLINK_TOTAL_MS` later.
    clear_started_ms: Option<u64>,
    /// The final score has been reported via `take_game_over_score`.
    score_reported: bool,
}

impl TetrisSession {
    pub fn new(now_ms: u64) -> Self {
        Self {
            game: Tetris::new(XorShift64::new(now_ms)),
            last_drop_ms: now_ms,
            soft_drop: false,
            clear_started_ms: None,
            score_reported: false,
        }
    }

    /// Returns the final result exactly once, the first time it's called
    /// after the game ends — the caller submits it to the high-score table.
    pub fn take_game_over_score(&mut self) -> Option<ScoreEntry> {
        if !self.game.is_game_over() || self.score_reported {
            return None;
        }
        self.score_reported = true;
        Some(ScoreEntry {
            score: self.game.score,
            level: self.game.level() as u8,
            lines: self.game.lines.min(u16::MAX as u32) as u16,
            ..Default::default()
        })
    }

    fn drop_interval(&self) -> u64 {
        let base = LEVEL_DROP_MS[(self.game.level() as usize).min(LEVEL_DROP_MS.len() - 1)];
        if self.soft_drop {
            // Soft drop can only speed gravity up, never slow it down (at
            // the top levels gravity is already faster than the soft drop).
            base.min(SOFT_DROP_MS)
        } else {
            base
        }
    }

    /// Tracks whether down is held. While active, gravity accelerates to
    /// `SOFT_DROP_MS` and each gravity row scores a soft-drop point.
    pub fn set_soft_drop(&mut self, active: bool) {
        self.soft_drop = active;
    }

    /// True while completed rows are blinking, with the current blink phase —
    /// `Some(true)` = rows drawn highlighted, `Some(false)` = rows hidden.
    pub fn clear_blink(&self, now_ms: u64) -> Option<bool> {
        let start = self.clear_started_ms?;
        Some((now_ms.saturating_sub(start) / CLEAR_BLINK_PHASE_MS).is_multiple_of(2))
    }

    /// Advances time: runs the line-clear blink window and gravity. Returns
    /// whether the game state changed. If `now_ms` is far past the gravity
    /// deadline (e.g. the game was paused behind the nav menu), a single drop
    /// is applied and the timer resyncs — no burst of catch-up drops.
    pub fn tick(&mut self, now_ms: u64) -> bool {
        if self.game.is_game_over() {
            return false;
        }

        // Line-clear phase: hold gravity while the rows blink, then collapse.
        if self.game.is_clearing() {
            let started = *self.clear_started_ms.get_or_insert(now_ms);
            if now_ms.saturating_sub(started) < CLEAR_BLINK_TOTAL_MS {
                return false;
            }
            self.game.finish_clear();
            self.clear_started_ms = None;
            self.last_drop_ms = now_ms;
            return true;
        }

        if now_ms.saturating_sub(self.last_drop_ms) < self.drop_interval() {
            return false;
        }
        if self.soft_drop {
            self.game.soft_drop();
        } else {
            self.game.move_down();
        }
        self.last_drop_ms = now_ms;
        true
    }
}
