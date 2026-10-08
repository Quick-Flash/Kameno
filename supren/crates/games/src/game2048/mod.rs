/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! 2048 — slide the 4×4 board; equal tiles merge and their values add to the
//! score. A new 2 (or occasionally 4) appears after every move that changed
//! the board. The game ends when the board is full with no possible merges.

pub mod plugin;

pub mod menu;
pub mod render;
pub mod session;
pub mod theme;

use crate::rng::XorShift64;
use crate::scores::ScoreEntry;
use crate::tetris::RandomGenerator;
use supren_no_panic::no_panic;

pub const SIZE: usize = 4;

/// Slide direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Left,
    Right,
    Up,
    Down,
}

pub struct Game2048 {
    /// Tile values; 0 = empty. Values are powers of two (2..=32768).
    pub board: [[u16; SIZE]; SIZE],
    pub score: u32,
    pub game_over: bool,
    /// A 2048 tile has appeared (play continues).
    pub won: bool,
    score_reported: bool,
    stamp: u32,
    rng: XorShift64,
}

impl Game2048 {
    #[no_panic]
    pub fn new(now_ms: u64) -> Self {
        let mut g = Self {
            board: [[0; SIZE]; SIZE],
            score: 0,
            game_over: false,
            won: false,
            score_reported: false,
            stamp: 0,
            rng: XorShift64::new(now_ms),
        };
        g.spawn();
        g.spawn();
        g
    }

    /// Monotonic change counter for render gating.
    #[no_panic]
    pub fn stamp(&self) -> u32 {
        self.stamp
    }

    /// The largest tile on the board.
    #[no_panic]
    pub fn highest(&self) -> u16 {
        self.board.iter().flatten().copied().max().unwrap_or(0)
    }

    /// Places a 2 (90%) or 4 (10%) in a random empty cell.
    #[no_panic]
    fn spawn(&mut self) {
        let mut empty = [(0usize, 0usize); SIZE * SIZE];
        let mut n = 0;
        for (r, row) in self.board.iter().enumerate() {
            for (c, &v) in row.iter().enumerate() {
                if v == 0 {
                    empty[n] = (r, c);
                    n += 1;
                }
            }
        }
        if n == 0 {
            return;
        }
        let (r, c) = empty[self.rng.bounded(n)];
        self.board[r][c] = if self.rng.next_random().is_multiple_of(10) {
            4
        } else {
            2
        };
    }

    /// Slides one line toward index 0, merging equal neighbours once each.
    /// Returns the new line, the score gained, and whether it changed.
    #[no_panic]
    fn slide_left(line: [u16; SIZE]) -> ([u16; SIZE], u32, bool) {
        let mut vals = [0u16; SIZE];
        let mut n = 0;
        for v in line {
            if v != 0 {
                vals[n] = v;
                n += 1;
            }
        }
        let mut out = [0u16; SIZE];
        let mut oi = 0;
        let mut score = 0u32;
        let mut i = 0;
        while i < n {
            if i + 1 < n && vals[i] == vals[i + 1] {
                let merged = vals[i].saturating_mul(2);
                out[oi] = merged;
                score += merged as u32;
                oi += 1;
                i += 2;
            } else {
                out[oi] = vals[i];
                oi += 1;
                i += 1;
            }
        }
        (out, score, out != line)
    }

    /// The `i`-th line for `mv`, oriented so a left-slide is the move.
    #[no_panic]
    fn get_line(&self, mv: Move, i: usize) -> [u16; SIZE] {
        let mut l = [0u16; SIZE];
        for (k, cell) in l.iter_mut().enumerate() {
            *cell = match mv {
                Move::Left => self.board[i][k],
                Move::Right => self.board[i][SIZE - 1 - k],
                Move::Up => self.board[k][i],
                Move::Down => self.board[SIZE - 1 - k][i],
            };
        }
        l
    }

    #[no_panic]
    fn set_line(&mut self, mv: Move, i: usize, l: [u16; SIZE]) {
        for (k, &v) in l.iter().enumerate() {
            match mv {
                Move::Left => self.board[i][k] = v,
                Move::Right => self.board[i][SIZE - 1 - k] = v,
                Move::Up => self.board[k][i] = v,
                Move::Down => self.board[SIZE - 1 - k][i] = v,
            }
        }
    }

    /// True when the board is full with no adjacent equal tiles left to merge.
    #[no_panic]
    fn is_stuck(&self) -> bool {
        for r in 0..SIZE {
            for c in 0..SIZE {
                if self.board[r][c] == 0 {
                    return false;
                }
                if c + 1 < SIZE && self.board[r][c] == self.board[r][c + 1] {
                    return false;
                }
                if r + 1 < SIZE && self.board[r][c] == self.board[r + 1][c] {
                    return false;
                }
            }
        }
        true
    }

    /// Applies a move. Returns whether the board changed (a no-op move spawns
    /// nothing and doesn't count).
    #[no_panic]
    pub fn make_move(&mut self, mv: Move) -> bool {
        if self.game_over {
            return false;
        }
        let mut changed = false;
        let mut gained = 0u32;
        for i in 0..SIZE {
            let (new, sc, ch) = Self::slide_left(self.get_line(mv, i));
            changed |= ch;
            gained += sc;
            self.set_line(mv, i, new);
        }
        if changed {
            self.score += gained;
            if self.highest() >= 2048 {
                self.won = true;
            }
            self.spawn();
            if self.is_stuck() {
                self.game_over = true;
            }
            self.stamp += 1;
        }
        changed
    }

    /// Returns the final result exactly once after the game ends.
    #[no_panic]
    pub fn take_game_over_score(&mut self) -> Option<ScoreEntry> {
        if !self.game_over || self.score_reported {
            return None;
        }
        self.score_reported = true;
        Some(ScoreEntry {
            score: self.score,
            level: 0,
            lines: self.highest(),
            ..Default::default()
        })
    }
}
