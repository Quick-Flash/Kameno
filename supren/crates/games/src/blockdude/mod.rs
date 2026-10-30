/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Block Dude — a Rust port of merthsoft's Block Dude CE (itself a remake of
//! the classic TI-83 PuzzPack puzzle). A tile puzzle: walk, turn, climb single
//! steps, and carry one block at a time to build a path to the exit door.
//!
//! Turn-based (like [`crate::game2048`]): nothing moves until an input, and
//! gravity resolves immediately after each move. The map is a row-major grid
//! of [`EMPTY`]/[`WALL`]/[`BLOCK`]/[`DOOR`] tiles. Levels, movement, gravity,
//! pickup/drop and undo mirror the original `game.c`.

use crate::vec_ext::remove_at;
use supren_no_panic::no_panic;
pub mod plugin;

pub mod art;
pub mod levels_page;
pub mod menu;
pub mod render;
pub mod session;
pub mod theme;

/// Tile values (as stored in the level maps and the live grid).
pub const EMPTY: u8 = 0;
pub const WALL: u8 = 1;
pub const BLOCK: u8 = 2;
pub const DOOR: u8 = 3;

pub const NUM_LEVELS: usize = 11;
/// Largest level is 29×19; the live grid is sized to fit any of them.
pub const MAX_W: usize = 29;
pub const MAX_H: usize = 19;
const MAX_CELLS: usize = MAX_W * MAX_H;

/// A built-in level: dimensions, the player's start cell, and the tile map.
pub struct LevelDef {
    pub w: u8,
    pub h: u8,
    pub start: (u8, u8),
    pub map: &'static [u8],
}

/// Persisted progress: the best (fewest) move count achieved on each level,
/// `0` meaning not yet solved. Saved to flash by the firmware.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
)]
pub struct BlockDudeProgress {
    pub best_moves: [u16; NUM_LEVELS],
}

impl Default for BlockDudeProgress {
    #[no_panic]
    fn default() -> Self {
        Self {
            best_moves: [0; NUM_LEVELS],
        }
    }
}

impl BlockDudeProgress {
    /// Records `moves` as the new best for `level` if it beats the stored
    /// one (or there was none). Returns whether it improved.
    #[no_panic]
    pub fn record_best(&mut self, level: usize, moves: u16) -> bool {
        if let Some(best) = self.best_moves.get_mut(level)
            && (*best == 0 || moves < *best)
        {
            *best = moves;
            true
        } else {
            false
        }
    }
}

include!("levels.rs");

/// A single input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Turn left, or step left if already facing left.
    Left,
    /// Turn right, or step right if already facing right.
    Right,
    /// Step/climb forward in the current facing direction.
    Up,
    /// Pick up the block ahead, or drop the carried block ahead.
    Grab,
    /// Undo the previous action (walks back through a deep history).
    Undo,
    /// Redo an undone action (step forward again after undoing too far).
    Redo,
}

/// How many actions the undo/redo history keeps (oldest dropped past this).
pub const UNDO_CAP: usize = 512;

/// The reversible part of the player's state at a point in the history.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Snapshot {
    x: i8,
    y: i8,
    facing_right: bool,
    holding: bool,
    moves: u16,
}

/// One history entry: the state before and after an action, plus the single
/// map cell it changed (a pickup or drop), if any, as `(index, before, after)`.
/// Storing both directions lets the same list drive undo and redo.
#[derive(Clone, Copy)]
struct Step {
    before: Snapshot,
    after: Snapshot,
    cell: Option<(u16, u8, u8)>,
}

pub struct BlockDude {
    grid: [u8; MAX_CELLS],
    w: i16,
    h: i16,
    /// Player cell.
    pub x: i16,
    pub y: i16,
    /// `true` = facing right, `false` = facing left.
    pub facing_right: bool,
    /// Carrying a block above the head.
    pub holding: bool,
    pub level: usize,
    pub moves: u16,
    /// Set when the player reaches the door; the caller advances the level.
    pub won: bool,
    /// Linear history with a cursor: `hist[..hist_cur]` are applied, and
    /// `hist[hist_cur..]` are undone steps available to redo. A new
    /// action truncates the redo tail.
    hist: heapless::Vec<Step, UNDO_CAP>,
    hist_cur: usize,
    /// The map edit made by the action currently being applied, as
    /// `(index, before, after)`.
    cell_change: Option<(u16, u8, u8)>,
    stamp: u32,
}

impl BlockDude {
    /// Starts a fresh game at `level` (clamped to the built-in range).
    #[no_panic]
    pub fn new(level: usize) -> Self {
        let mut g = Self::empty();
        g.load_level(level.min(NUM_LEVELS - 1));
        g
    }

    // Constant blank state can be written directly into live Option storage.
    #[no_panic]
    const fn empty() -> Self {
        Self {
            grid: [EMPTY; MAX_CELLS],
            w: 0,
            h: 0,
            x: 0,
            y: 0,
            facing_right: false,
            holding: false,
            level: 0,
            moves: 0,
            won: false,
            hist: heapless::Vec::new(),
            hist_cur: 0,
            cell_change: None,
            stamp: 0,
        }
    }

    /// Loads a level into the live grid and resets the player.
    #[no_panic]
    pub fn load_level(&mut self, level: usize) {
        let level = level.min(NUM_LEVELS - 1);
        let def = &LEVELS[level];
        self.w = def.w as i16;
        self.h = def.h as i16;
        let cells = def.map.len().min(MAX_CELLS);
        self.grid[..cells].copy_from_slice(&def.map[..cells]);
        self.x = def.start.0 as i16;
        self.y = def.start.1 as i16;
        self.facing_right = false;
        self.holding = false;
        self.level = level;
        self.moves = 0;
        self.won = false;
        self.hist.clear();
        self.hist_cur = 0;
        self.cell_change = None;
        self.stamp = self.stamp.wrapping_add(1);
    }

    /// Whether the player has taken any action on this level yet (used to show
    /// the controls hint until the first move).
    #[no_panic]
    pub fn started(&self) -> bool {
        !self.hist.is_empty()
    }

    /// Number of actions that can still be undone / redone.
    #[no_panic]
    pub fn undo_depth(&self) -> usize {
        self.hist_cur
    }
    #[no_panic]
    pub fn redo_depth(&self) -> usize {
        self.hist.len() - self.hist_cur
    }

    #[no_panic]
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            // Positions stay on the board, well inside `i8`.
            x: self.x as i8,
            y: self.y as i8,
            facing_right: self.facing_right,
            holding: self.holding,
            moves: self.moves,
        }
    }

    #[no_panic]
    fn restore(&mut self, s: Snapshot) {
        self.x = i16::from(s.x);
        self.y = i16::from(s.y);
        self.facing_right = s.facing_right;
        self.holding = s.holding;
        self.moves = s.moves;
    }

    /// Records a step, dropping any redo tail (and the oldest step if full).
    #[no_panic]
    fn push_step(&mut self, step: Step) {
        if self.hist_cur >= UNDO_CAP {
            remove_at(&mut self.hist, 0);
            self.hist_cur = UNDO_CAP - 1;
        }
        // Discard redo entries before appending; unused capacity needs no
        // initialized Step values, eliminating 9 KiB startup array temporary.
        self.hist.truncate(self.hist_cur);
        if self.hist.push(step).is_ok() {
            self.hist_cur += 1;
        }
    }

    /// Reverts the most recent applied action. Returns whether anything changed.
    #[no_panic]
    fn undo(&mut self) -> bool {
        if self.hist_cur == 0 {
            return false;
        }
        self.hist_cur -= 1;
        let Some(&s) = self.hist.get(self.hist_cur) else {
            return false;
        };
        self.restore(s.before);
        if let Some((idx, before, after)) = s.cell {
            if let Some(cell) = self.grid.get_mut(idx as usize) {
                *cell = before;
            }
            self.cell_change = Some((idx, after, before));
        }
        self.stamp = self.stamp.wrapping_add(1);
        true
    }

    /// Re-applies the next undone action. Returns whether anything changed.
    #[no_panic]
    fn redo(&mut self) -> bool {
        if self.hist_cur >= self.hist.len() {
            return false;
        }
        let Some(&s) = self.hist.get(self.hist_cur) else {
            return false;
        };
        self.restore(s.after);
        if let Some((idx, before, after)) = s.cell {
            if let Some(cell) = self.grid.get_mut(idx as usize) {
                *cell = after;
            }
            self.cell_change = Some((idx, before, after));
        }
        self.hist_cur += 1;
        self.stamp = self.stamp.wrapping_add(1);
        true
    }

    /// Advances to the next level; returns `false` if this was the last one
    /// (the campaign is complete).
    #[no_panic]
    pub fn advance_level(&mut self) -> bool {
        if self.level + 1 >= NUM_LEVELS {
            return false;
        }
        self.load_level(self.level + 1);
        true
    }

    #[no_panic]
    pub fn width(&self) -> i16 {
        self.w
    }
    #[no_panic]
    pub fn height(&self) -> i16 {
        self.h
    }

    /// Monotonic change counter for render gating.
    #[no_panic]
    pub fn stamp(&self) -> u32 {
        self.stamp
    }

    #[no_panic]
    pub fn changed_cell(&self) -> Option<(i16, i16)> {
        self.cell_change
            .map(|(idx, _, _)| (idx as i16 % self.w.max(1), idx as i16 / self.w.max(1)))
    }

    /// Tile at `(x, y)`; out-of-bounds reads as [`WALL`] so the player and
    /// gravity treat the level edges as solid.
    #[no_panic]
    pub fn tile(&self, x: i16, y: i16) -> u8 {
        if x < 0 || x >= self.w || y < 0 || y >= self.h {
            WALL
        } else {
            self.grid
                .get((y * self.w + x) as usize)
                .copied()
                .unwrap_or(WALL)
        }
    }

    #[no_panic]
    fn set(&mut self, x: i16, y: i16, t: u8) {
        if x >= 0
            && x < self.w
            && y >= 0
            && y < self.h
            && let Some(cell) = self.grid.get_mut((y * self.w + x) as usize)
        {
            *cell = t;
        }
    }

    /// A cell that blocks movement (a wall or a block, or out of bounds).
    #[no_panic]
    fn solid(&self, x: i16, y: i16) -> bool {
        matches!(self.tile(x, y), WALL | BLOCK)
    }

    #[no_panic]
    fn dir(&self) -> i16 {
        if self.facing_right { 1 } else { -1 }
    }

    /// Applies one input. Returns whether anything visible changed.
    #[no_panic]
    pub fn input(&mut self, a: Action) -> bool {
        if self.won {
            return false;
        }
        self.cell_change = None;
        match a {
            Action::Undo => return self.undo(),
            Action::Redo => return self.redo(),
            _ => {}
        }

        let (ox, oy) = (self.x, self.y);
        let of = self.facing_right;
        let oh = self.holding;
        let d = self.dir();
        let before = self.snapshot();
        match a {
            Action::Undo | Action::Redo => unreachable!(),
            Action::Left => {
                if !self.facing_right {
                    self.x -= 1;
                    // Climb a single step: blocked ahead, but the diagonal is clear.
                    if self.solid(self.x, self.y) && !self.solid(self.x + 1, self.y - 1) {
                        self.y -= 1;
                    }
                }
                self.facing_right = false;
            }
            Action::Right => {
                if self.facing_right {
                    self.x += 1;
                    if self.solid(self.x, self.y) && !self.solid(self.x - 1, self.y - 1) {
                        self.y -= 1;
                    }
                }
                self.facing_right = true;
            }
            Action::Up => {
                self.x += d;
                if self.solid(self.x, self.y) && !self.solid(self.x - d, self.y - 1) {
                    self.y -= 1;
                }
            }
            Action::Grab => self.grab(d),
        }

        // Revert an out-of-bounds or blocked move (y first, then x), and a
        // carry that wouldn't fit (the block above the head is blocked).
        if self.x < 0 || self.x >= self.w || self.y < 0 || self.y >= self.h {
            self.x = ox;
            self.y = oy;
        }
        if self.solid(self.x, self.y) {
            self.y = oy;
            if self.solid(self.x, self.y) {
                self.x = ox;
            }
        }
        if self.holding && self.solid(self.x, self.y - 1) {
            self.x = ox;
            self.y = oy;
        }

        if (self.x, self.y) != (ox, oy) {
            self.moves = self.moves.wrapping_add(1);
        }

        self.apply_gravity();

        if self.tile(self.x, self.y) == DOOR {
            self.won = true;
        }

        let changed = (self.x, self.y) != (ox, oy)
            || self.facing_right != of
            || self.holding != oh
            || self.cell_change.is_some();
        if changed {
            self.push_step(Step {
                before,
                after: self.snapshot(),
                cell: self.cell_change,
            });
            self.stamp = self.stamp.wrapping_add(1);
        }
        changed
    }

    /// Pick up the block directly ahead, or drop the carried block ahead (it
    /// then falls until it lands).
    #[no_panic]
    fn grab(&mut self, d: i16) {
        if self.holding {
            // Place on the tile ahead-and-up if it's clear, then let it fall.
            if !self.solid(self.x + d, self.y - 1) {
                let bx = self.x + d;
                let mut by = self.y - 1;
                self.holding = false;
                while !self.solid(bx, by + 1) {
                    by += 1;
                }
                // The landing cell was empty before the block dropped into it.
                self.cell_change = Some(((by * self.w + bx) as u16, EMPTY, BLOCK));
                self.set(bx, by, BLOCK);
            }
        } else {
            // Pick up a block ahead if the two tiles above (head + block) are clear.
            if self.tile(self.x + d, self.y) == BLOCK
                && !self.solid(self.x + d, self.y - 1)
                && !self.solid(self.x, self.y - 1)
            {
                self.cell_change = Some(((self.y * self.w + (self.x + d)) as u16, BLOCK, EMPTY));
                self.set(self.x + d, self.y, EMPTY);
                self.holding = true;
            }
        }
    }

    /// Falls while the tile below is passable (empty or the door).
    #[no_panic]
    fn apply_gravity(&mut self) {
        while self.y + 1 < self.h && matches!(self.tile(self.x, self.y + 1), EMPTY | DOOR) {
            self.y += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_history_rollover_redo_branch_and_level_reset_keep_512_steps() {
        let mut game = BlockDude::new(0);
        for index in 0..UNDO_CAP + 17 {
            let mut before = game.snapshot();
            before.moves = index as u16;
            let mut after = before;
            after.moves += 1;
            game.push_step(Step {
                before,
                after,
                cell: None,
            });
            game.restore(after);
        }
        assert_eq!(game.undo_depth(), 512);
        for _ in 0..512 {
            assert!(game.undo());
        }
        assert_eq!(game.moves, 17);
        assert!(!game.undo());
        assert_eq!(game.redo_depth(), 512);
        for _ in 0..512 {
            assert!(game.redo());
        }
        assert_eq!(game.moves, 529);
        assert!(!game.redo());
        for _ in 0..10 {
            assert!(game.undo());
        }
        let before = game.snapshot();
        let mut after = before;
        after.moves += 1;
        game.push_step(Step {
            before,
            after,
            cell: None,
        });
        game.restore(after);
        assert_eq!(game.undo_depth(), 503);
        assert_eq!(game.redo_depth(), 0);
        assert!(!game.redo());
        game.load_level(1);
        assert_eq!(game.undo_depth(), 0);
        assert_eq!(game.redo_depth(), 0);
        assert!(!game.undo());
        assert!(!game.redo());
    }

    #[test]
    fn all_levels_well_formed() {
        for (i, def) in LEVELS.iter().enumerate() {
            assert_eq!(
                def.map.len(),
                def.w as usize * def.h as usize,
                "level {i} map size mismatch"
            );
            assert!(def.w as usize <= MAX_W && def.h as usize <= MAX_H);
            // The start cell holds the player, so it must be passable.
            let g = BlockDude::new(i);
            assert!(!g.solid(g.x, g.y), "level {i} starts inside a wall/block");
        }
    }

    #[test]
    fn record_best_only_improves() {
        let mut p = BlockDudeProgress::default();
        assert!(p.record_best(0, 10), "first solve always records");
        assert_eq!(p.best_moves[0], 10);
        assert!(!p.record_best(0, 15), "worse move-count doesn't overwrite");
        assert_eq!(p.best_moves[0], 10);
        assert!(p.record_best(0, 7), "fewer moves improves the record");
        assert_eq!(p.best_moves[0], 7);
        assert!(!p.record_best(0, 7), "tying isn't an improvement");
    }

    #[test]
    fn turn_then_walk() {
        let mut g = BlockDude::new(0);
        // Level 0 starts facing left; a Left input while already facing left steps.
        let x0 = g.x;
        assert!(g.input(Action::Left));
        assert!(g.x < x0, "stepped left");
        // Facing right requires a turn first (no step on the turn frame).
        let x1 = g.x;
        assert!(g.input(Action::Right)); // turn to face right
        assert_eq!(g.x, x1, "turning doesn't move");
        assert!(g.facing_right);
    }

    #[test]
    fn falls_with_gravity() {
        // Place the player in mid-air and confirm a nudge makes them land.
        let mut g = BlockDude::new(0);
        // Walk left off a ledge; gravity should keep y on solid ground.
        for _ in 0..6 {
            g.input(Action::Left);
            // Never end a turn floating: the tile below is solid or the floor.
            assert!(g.solid(g.x, g.y + 1) || g.y + 1 >= g.h);
        }
    }

    #[test]
    fn pick_up_and_drop_block() {
        let mut g = BlockDude::new(0);
        // Rig a simple scene: clear a floor row and put one block ahead.
        g.w = 6;
        g.h = 4;
        g.grid[..24].fill(EMPTY);
        for x in 0..6 {
            g.set(x, 3, WALL); // floor
        }
        g.x = 2;
        g.y = 2;
        g.facing_right = true;
        g.set(3, 2, BLOCK); // block directly ahead
        assert!(g.input(Action::Grab));
        assert!(g.holding, "picked up the block");
        assert_eq!(g.tile(3, 2), EMPTY);
        // Drop it ahead — it falls to the floor at (3,2).
        assert!(g.input(Action::Grab));
        assert!(!g.holding, "dropped the block");
        assert_eq!(g.tile(3, 2), BLOCK, "block fell to the floor");
    }

    #[test]
    fn reaching_the_door_wins() {
        let mut g = BlockDude::new(0);
        g.w = 5;
        g.h = 3;
        g.grid[..15].fill(EMPTY);
        for x in 0..5 {
            g.set(x, 2, WALL);
        }
        g.set(1, 1, DOOR);
        g.x = 3;
        g.y = 1;
        g.facing_right = false;
        // Walk left onto the door.
        g.input(Action::Left); // step to x=2
        g.input(Action::Left); // step to x=1 (door)
        assert!(g.won);
    }

    #[test]
    fn undo_restores_position() {
        let mut g = BlockDude::new(0);
        let (x0, y0) = (g.x, g.y);
        g.input(Action::Left); // a real step
        assert_ne!((g.x, g.y), (x0, y0));
        g.input(Action::Undo);
        assert_eq!((g.x, g.y), (x0, y0), "undo returned to the start");
    }

    #[test]
    fn undo_walks_back_many_steps() {
        let mut g = BlockDude::new(0);
        assert!(!g.started());
        let start = (g.x, g.y);
        // Take several real steps, recording each resulting position.
        let mut trail = [(0i16, 0i16); 16];
        let mut n = 1;
        trail[0] = start;
        for _ in 0..5 {
            if g.input(Action::Left) {
                trail[n] = (g.x, g.y);
                n += 1;
            }
        }
        assert!(g.started());
        assert!(n >= 4, "need a few steps to test deep undo");
        assert_eq!(g.undo_depth(), n - 1);
        // Undo them all; each undo retraces the trail exactly.
        while g.undo_depth() > 0 {
            g.input(Action::Undo);
            n -= 1;
            assert_eq!((g.x, g.y), trail[n - 1]);
        }
        assert_eq!((g.x, g.y), start, "fully undone to the start");
        assert_eq!(g.moves, 0, "move count unwound too");
        assert!(!g.input(Action::Undo), "nothing left to undo");
    }

    #[test]
    fn redo_reapplies_after_undo() {
        let mut g = BlockDude::new(0);
        g.input(Action::Left);
        g.input(Action::Left);
        let (x2, y2) = (g.x, g.y);
        let m2 = g.moves;
        // Undo both, then redo both — should land back exactly.
        g.input(Action::Undo);
        g.input(Action::Undo);
        assert_eq!(g.undo_depth(), 0);
        assert_eq!(g.redo_depth(), 2);
        assert!(g.input(Action::Redo));
        assert!(g.input(Action::Redo));
        assert_eq!((g.x, g.y), (x2, y2), "redo restored the position");
        assert_eq!(g.moves, m2, "redo restored the move count");
        assert!(!g.input(Action::Redo), "nothing left to redo");
        // A fresh action after undoing truncates the redo tail.
        g.input(Action::Undo);
        assert_eq!(g.redo_depth(), 1);
        g.input(Action::Right); // turn — a new action
        assert_eq!(g.redo_depth(), 0, "new action dropped the redo tail");
    }
}
