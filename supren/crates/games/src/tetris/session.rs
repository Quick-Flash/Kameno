/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::Tetris;
use super::options::TetrisOptions;
use crate::rng::XorShift64;
use crate::scores::ScoreEntry;
use supren_no_panic::no_panic;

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

/// Grace period after a piece touches down before it locks; successful
/// moves/rotations during it reset the timer (up to `MAX_LOCK_RESETS`).
const LOCK_DELAY_MS: u64 = 500;
const MAX_LOCK_RESETS: u8 = 10;

/// Sprint mode target: first to clear this many lines, lowest time wins.
pub const SPRINT_LINES: u32 = 40;

/// Tick-to-tick gaps larger than this are treated as pauses (nav/pause menu)
/// and excluded from the sprint clock.
const PAUSE_GAP_MS: u64 = 1000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GameMode {
    /// Endless, score-chasing classic.
    Marathon,
    /// 40-line race against the clock.
    Sprint,
}

/// A running Tetris game plus its wall-clock timing (gravity, lock delay,
/// the line-clear blink, and the sprint clock). Hardware-agnostic: the UI
/// feeds it `now_ms` ticks and control events, and renders from `self.game`'s
/// public state. All piece inputs route through the session so lock-delay
/// resets and the change stamp stay accurate.
pub struct TetrisSession {
    pub game: Tetris<XorShift64>,
    pub mode: GameMode,
    /// When the last gravity step ran. The next runs `drop_interval()` later,
    /// so toggling soft drop reshapes the deadline naturally in both
    /// directions (engage → soon, release → back to the slow cadence).
    last_drop_ms: u64,
    /// Down is held: gravity runs at `SOFT_DROP_MS` and each row scores.
    soft_drop: bool,
    /// Cleared by a hard drop; soft drop stays off until down is released,
    /// so the tail of the double-press doesn't fast-fall the next piece.
    soft_drop_armed: bool,
    /// Set when the game entered the line-clear phase; rows collapse
    /// `CLEAR_BLINK_TOTAL_MS` later.
    clear_started_ms: Option<u64>,
    /// Grounded-piece lock deadline, and how many times moves have reset it.
    lock_deadline_ms: Option<u64>,
    lock_resets: u8,
    /// Last `tick` time — lets input handlers reference "now" without taking
    /// a clock parameter (at most one frame stale).
    last_now_ms: u64,
    /// Active play time, excluding pauses (gaps > `PAUSE_GAP_MS`).
    elapsed_ms: u64,
    /// Sprint finished (reached `SPRINT_LINES`); the game freezes.
    sprint_done: bool,
    sprint_reported: bool,
    /// The final score has been reported via `take_game_over_score`.
    score_reported: bool,
    /// Bumped on every visible game-state change — the renderer skips
    /// re-rendering frames whose stamp (plus animation phases) is unchanged.
    stamp: u32,
}

impl TetrisSession {
    #[no_panic]
    pub fn new(now_ms: u64) -> Self {
        Self::with_options(now_ms, TetrisOptions::default(), GameMode::Marathon)
    }

    #[no_panic]
    pub fn with_options(now_ms: u64, opts: TetrisOptions, mode: GameMode) -> Self {
        Self::with_options_seeded(now_ms, now_ms, opts, mode)
    }

    /// Like `with_options` but allows the RNG seed to differ from the wall-clock
    /// start time — used by `GamePlugin::new_session` so a future "fixed seed"
    /// feature can override the seed without affecting timing.
    #[no_panic]
    pub fn with_options_seeded(
        now_ms: u64,
        seed: u64,
        opts: TetrisOptions,
        mode: GameMode,
    ) -> Self {
        let opts = opts.sanitized();
        Self {
            game: Tetris::with_options(
                XorShift64::new(seed),
                opts.start_level,
                opts.garbage_height,
            ),
            mode,
            last_drop_ms: now_ms,
            soft_drop: false,
            soft_drop_armed: true,
            clear_started_ms: None,
            lock_deadline_ms: None,
            lock_resets: 0,
            last_now_ms: now_ms,
            elapsed_ms: 0,
            sprint_done: false,
            sprint_reported: false,
            score_reported: false,
            stamp: 0,
        }
    }

    /// Monotonic change counter for render gating.
    #[no_panic]
    pub fn stamp(&self) -> u32 {
        self.stamp
    }

    /// Active play time in ms (pauses excluded).
    #[no_panic]
    pub fn elapsed_ms(&self) -> u64 {
        self.elapsed_ms
    }

    #[no_panic]
    pub fn is_sprint_done(&self) -> bool {
        self.sprint_done
    }

    /// A successful move/rotation while grounded earns more lock-delay time,
    /// up to the reset cap — classic "move reset" behavior.
    #[no_panic]
    fn reset_lock_delay(&mut self) {
        if self.lock_deadline_ms.is_some() && self.lock_resets < MAX_LOCK_RESETS {
            self.lock_resets += 1;
            self.lock_deadline_ms = Some(self.last_now_ms + LOCK_DELAY_MS);
        }
    }

    #[no_panic]
    fn frozen(&self) -> bool {
        self.game.is_game_over() || self.sprint_done
    }

    #[no_panic]
    pub fn move_left(&mut self) -> bool {
        if self.frozen() {
            return false;
        }
        let moved = self.game.move_left();
        if moved {
            self.reset_lock_delay();
            self.stamp += 1;
        }
        moved
    }

    #[no_panic]
    pub fn move_right(&mut self) -> bool {
        if self.frozen() {
            return false;
        }
        let moved = self.game.move_right();
        if moved {
            self.reset_lock_delay();
            self.stamp += 1;
        }
        moved
    }

    #[no_panic]
    pub fn rotate(&mut self, cw: bool) -> bool {
        if self.frozen() {
            return false;
        }
        let turned = self.game.rotate(cw);
        if turned {
            self.reset_lock_delay();
            self.stamp += 1;
        }
        turned
    }

    /// Instantly drops the piece to its landing spot and locks it (no lock
    /// delay), scoring 2×(level+1) per cell — the classic hard-drop bonus.
    #[no_panic]
    pub fn hard_drop(&mut self) {
        if self.frozen() || self.game.is_clearing() {
            return;
        }
        let d = self.game.drop_distance() as u32;
        self.game.score += 2 * d * (self.game.level() + 1);
        while !self.game.move_down() {}
        self.lock_deadline_ms = None;
        self.lock_resets = 0;
        self.last_drop_ms = self.last_now_ms;
        // The double-press's held tail must not fast-fall the next piece.
        self.soft_drop = false;
        self.soft_drop_armed = false;
        self.stamp += 1;
    }

    /// Tracks whether down is held. While active, gravity accelerates to
    /// `SOFT_DROP_MS` and each gravity row scores soft-drop points. Ignored
    /// (until a release re-arms it) right after a hard drop.
    #[no_panic]
    pub fn set_soft_drop(&mut self, active: bool) {
        if !active {
            self.soft_drop_armed = true;
        }
        self.soft_drop = active && self.soft_drop_armed;
    }

    #[no_panic]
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

    /// True while completed rows are blinking, with the current blink phase —
    /// `Some(true)` = rows drawn highlighted, `Some(false)` = rows hidden.
    #[no_panic]
    pub fn clear_blink(&self, now_ms: u64) -> Option<bool> {
        let start = self.clear_started_ms?;
        Some((now_ms.saturating_sub(start) / CLEAR_BLINK_PHASE_MS).is_multiple_of(2))
    }

    /// Advances time: the sprint clock, the line-clear blink window, the
    /// grounded-piece lock delay, and gravity. Returns whether the game state
    /// changed. Pause gaps (> `PAUSE_GAP_MS` between ticks) don't advance the
    /// sprint clock, and gravity resyncs instead of bursting.
    #[no_panic]
    pub fn tick(&mut self, now_ms: u64) -> bool {
        let delta = now_ms.saturating_sub(self.last_now_ms);
        self.last_now_ms = now_ms;
        if self.frozen() {
            return false;
        }
        if delta <= PAUSE_GAP_MS {
            self.elapsed_ms += delta;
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
            if self.mode == GameMode::Sprint && self.game.lines >= SPRINT_LINES {
                self.sprint_done = true;
            }
            self.stamp += 1;
            return true;
        }

        // Grounded: the lock delay owns the piece — gravity pauses while the
        // player can still slide/rotate, then the piece locks.
        if self.game.drop_distance() == 0 {
            let deadline = *self.lock_deadline_ms.get_or_insert(now_ms + LOCK_DELAY_MS);
            if now_ms < deadline {
                return false;
            }
            self.game.move_down(); // locks (and may enter the clear phase)
            self.lock_deadline_ms = None;
            self.lock_resets = 0;
            self.last_drop_ms = now_ms;
            self.stamp += 1;
            return true;
        }
        // Airborne again (slid off a ledge): the timer no longer applies.
        self.lock_deadline_ms = None;

        if now_ms.saturating_sub(self.last_drop_ms) < self.drop_interval() {
            return false;
        }
        if self.soft_drop {
            self.game.soft_drop();
        } else {
            self.game.move_down();
        }
        self.last_drop_ms = now_ms;
        self.stamp += 1;
        true
    }

    /// Returns the final result exactly once, the first time it's called
    /// after the game ends — the caller submits it to the high-score table.
    #[no_panic]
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

    /// Returns the sprint finish time exactly once when the race is won.
    #[no_panic]
    pub fn take_sprint_result(&mut self) -> Option<u32> {
        if !self.sprint_done || self.sprint_reported {
            return None;
        }
        self.sprint_reported = true;
        Some(self.elapsed_ms.min(u32::MAX as u64) as u32)
    }
}
