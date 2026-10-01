/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Minesweeper — cursor-based mine-clearing on a scrollable rectangular board.
//! Mines are placed after the first reveal (safe first click), then
//! cascade-reveals all contiguous empty cells. Viewport follows the cursor
//! with a one-cell scroll margin. All mines are revealed when the game ends
//! so the player can see the full board before leaving.

pub mod options;
pub mod plugin;

pub mod menu;
pub mod options_page;
pub mod render;
pub mod session;
pub mod theme;

use self::options::MinesweeperOptions;
use crate::rng::XorShift64;
use crate::tetris::RandomGenerator;

/// Maximum board dimension in either axis.
pub const MAX_DIM: usize = 50;

// One byte per cell: bit7=mine bit6=revealed bit5=flagged bits0-3=neighbors
#[derive(Clone, Copy, Default)]
pub struct Cell(u8);

impl Cell {
    pub fn is_mine(self) -> bool {
        self.0 & 0x80 != 0
    }
    pub fn is_revealed(self) -> bool {
        self.0 & 0x40 != 0
    }
    pub fn is_flagged(self) -> bool {
        self.0 & 0x20 != 0
    }
    pub fn neighbors(self) -> u8 {
        self.0 & 0x0F
    }
    fn set_mine(&mut self) {
        self.0 |= 0x80;
    }
    fn set_revealed(&mut self) {
        self.0 |= 0x40;
        self.0 &= !0x20; // clear flag on reveal
    }
    pub fn set_flagged(&mut self, f: bool) {
        if f {
            self.0 |= 0x20;
        } else {
            self.0 &= !0x20;
        }
    }
    fn set_neighbors(&mut self, n: u8) {
        self.0 = (self.0 & 0xF0) | (n & 0x0F);
    }
}

pub struct Minesweeper {
    board: [[Cell; MAX_DIM]; MAX_DIM],
    /// Board width in cells.
    pub cols: u8,
    /// Board height in cells (may differ from cols for Expert/Custom).
    pub rows: u8,
    pub mines: u16,
    /// Current cursor position (col, row).
    pub cursor: (u8, u8),
    /// Top-left cell of the visible viewport (col, row).
    pub viewport: (u8, u8),
    pub game_over: bool,
    pub won: bool,
    /// Flags currently placed.
    pub flags: u16,
    /// Non-mine cells revealed so far.
    pub revealed: u16,
    /// Total non-mine cells — win when `revealed == non_mine_cells`.
    pub non_mine_cells: u16,
    /// True until the first reveal (mines placed after the first click).
    pub first_move: bool,
    start_ms: u64,
    end_ms: u64,
    /// Bumped on board/viewport changes (reveal, zoom, scroll, win/loss) → full repaint.
    pub stamp: u32,
    /// Bumped on cursor-only moves that don't scroll the viewport → 2-cell repaint.
    pub cursor_stamp: u32,
    /// Bumped on flag toggles → 1-cell repaint; position in `last_flagged`.
    pub flag_stamp: u32,
    /// Board position of the most recent flag toggle.
    pub last_flagged: Option<(u8, u8)>,
    /// Cell render size in pixels (live zoom, in-game encoder adjustable).
    pub cell_px: u8,
    rng: XorShift64,
    /// Render-gating bookkeeping — framework concern, not game logic, but
    /// scoped to this session's lifetime like everything else here.
    pub needs_full: bool,
    pub post_game_moved: bool,
    pub prev_cursor: (u8, u8),
    pub prev_board_stamp: u32,
    pub prev_timer_s: u64,
    pub prev_flag_stamp: u32,
}

impl Minesweeper {
    pub fn new(now_ms: u64, opts: MinesweeperOptions) -> Self {
        let cols = opts.cols();
        let rows = opts.rows();
        let mines = opts.mines();
        let non_mine_cells = (cols as u16 * rows as u16).saturating_sub(mines);
        let mut game = Self {
            board: [[Cell::default(); MAX_DIM]; MAX_DIM],
            cols,
            rows,
            mines,
            cursor: (cols / 2, rows / 2),
            viewport: (0, 0),
            game_over: false,
            won: false,
            flags: 0,
            revealed: 0,
            non_mine_cells,
            first_move: true,
            start_ms: now_ms,
            end_ms: 0,
            stamp: 0,
            cursor_stamp: 0,
            flag_stamp: 0,
            last_flagged: None,
            cell_px: opts
                .cell_px
                .clamp(MinesweeperOptions::MIN_CELL, MinesweeperOptions::MAX_CELL),
            rng: XorShift64::new(now_ms),
            needs_full: true,
            post_game_moved: false,
            prev_cursor: (0, 0),
            prev_board_stamp: u32::MAX,
            prev_timer_s: u64::MAX,
            prev_flag_stamp: u32::MAX,
        };
        game.center_on_cursor();
        game
    }

    /// Cell at board position (col, row).
    pub fn cell(&self, col: u8, row: u8) -> Cell {
        self.board[row as usize][col as usize]
    }

    /// Elapsed ms: live while game runs, frozen at end time once done.
    pub fn elapsed_ms(&self, now_ms: u64) -> u64 {
        if self.end_ms > 0 {
            self.end_ms.saturating_sub(self.start_ms)
        } else {
            now_ms.saturating_sub(self.start_ms)
        }
    }

    /// Mines remaining = mines − flags placed.
    pub fn mines_remaining(&self) -> i16 {
        self.mines as i16 - self.flags as i16
    }

    pub fn stamp(&self) -> u32 {
        self.stamp
    }

    /// How many cells are visible in each axis given the play area and cell size.
    pub fn view_dims(&self) -> (u8, u8) {
        let cell = self.cell_px as u16;
        let vcols = ((240u16 / cell) as u8).min(self.cols);
        let vrows = ((296u16 / cell) as u8).min(self.rows);
        (vcols, vrows)
    }

    /// Move the cursor by (dx, dy), clamped to board. Cursor movement is
    /// always allowed so the player can browse the board after game ends.
    /// Bumps `cursor_stamp` when viewport stays still (renderer can do an
    /// incremental 2-cell repaint); bumps `stamp` when the viewport scrolls
    /// (renderer must do a full board repaint).
    pub fn move_cursor(&mut self, dx: i8, dy: i8) -> bool {
        let nx = (self.cursor.0 as i16 + dx as i16).clamp(0, self.cols as i16 - 1) as u8;
        let ny = (self.cursor.1 as i16 + dy as i16).clamp(0, self.rows as i16 - 1) as u8;
        if nx == self.cursor.0 && ny == self.cursor.1 {
            return false;
        }
        self.cursor = (nx, ny);
        let old_vp = self.viewport;
        self.scroll_viewport();
        if self.viewport != old_vp {
            self.stamp += 1;
        } else {
            self.cursor_stamp += 1;
        }
        true
    }

    /// Keep the cursor at least one cell from each viewport edge, scrolling
    /// as needed. Board/viewport boundaries limit the scroll.
    fn scroll_viewport(&mut self) {
        let (vcols, vrows) = self.view_dims();
        let cx = self.cursor.0 as i16;
        let cy = self.cursor.1 as i16;
        let mut vx = self.viewport.0 as i16;
        let mut vy = self.viewport.1 as i16;

        if cx - vx < 1 && vx > 0 {
            vx = (cx - 1).max(0);
        }
        if (vx + vcols as i16) - cx <= 1 && vx + (vcols as i16) < self.cols as i16 {
            vx = cx - vcols as i16 + 2;
        }
        vx = vx.clamp(0, (self.cols as i16 - vcols as i16).max(0));

        if cy - vy < 1 && vy > 0 {
            vy = (cy - 1).max(0);
        }
        if (vy + vrows as i16) - cy <= 1 && vy + (vrows as i16) < self.rows as i16 {
            vy = cy - vrows as i16 + 2;
        }
        vy = vy.clamp(0, (self.rows as i16 - vrows as i16).max(0));

        self.viewport = (vx as u8, vy as u8);
    }

    /// Reveal all mine cells — called when the game ends so the player can
    /// see the full board before leaving.
    fn reveal_all_mines(&mut self) {
        for r in 0..self.rows as usize {
            for c in 0..self.cols as usize {
                if self.board[r][c].is_mine() {
                    self.board[r][c].set_revealed();
                }
            }
        }
    }

    /// Zoom in (larger cells). Returns true if zoom changed.
    pub fn zoom_in(&mut self) -> bool {
        if self.cell_px < MinesweeperOptions::MAX_CELL {
            self.cell_px += 1;
            self.center_on_cursor();
            self.stamp += 1;
            true
        } else {
            false
        }
    }

    /// Zoom out (smaller cells). Returns true if zoom changed.
    pub fn zoom_out(&mut self) -> bool {
        if self.cell_px > MinesweeperOptions::MIN_CELL {
            self.cell_px -= 1;
            self.center_on_cursor();
            self.stamp += 1;
            true
        } else {
            false
        }
    }

    /// Set viewport so the cursor is centered in the visible area.
    fn center_on_cursor(&mut self) {
        let (vcols, vrows) = self.view_dims();
        let cx = self.cursor.0 as i16;
        let cy = self.cursor.1 as i16;
        let max_vx = (self.cols as i16 - vcols as i16).max(0);
        let max_vy = (self.rows as i16 - vrows as i16).max(0);
        let vx = (cx - vcols as i16 / 2).clamp(0, max_vx) as u8;
        let vy = (cy - vrows as i16 / 2).clamp(0, max_vy) as u8;
        self.viewport = (vx, vy);
    }

    /// Reveal the cell at (col, row). Returns true if state changed.
    pub fn reveal(&mut self, col: u8, row: u8, now_ms: u64) -> bool {
        if self.game_over || self.won {
            return false;
        }
        let cell = self.board[row as usize][col as usize];
        if cell.is_revealed() || cell.is_flagged() {
            return false;
        }
        if self.first_move {
            self.first_move = false;
            self.place_mines(col, row);
        }
        let cell = self.board[row as usize][col as usize];
        if cell.is_mine() {
            self.board[row as usize][col as usize].set_revealed();
            self.game_over = true;
            self.end_ms = now_ms;
            self.reveal_all_mines();
            self.stamp += 1;
            return true;
        }
        self.board[row as usize][col as usize].set_revealed();
        self.revealed += 1;
        if cell.neighbors() == 0 {
            self.cascade_reveal(col, row);
        }
        if self.revealed >= self.non_mine_cells {
            self.won = true;
            self.end_ms = now_ms;
            self.reveal_all_mines();
        }
        self.stamp += 1;
        true
    }

    /// Reveal completes atomically: only final cells/count are observable.
    /// Pending zero cells use one bit per coordinate instead of a 5 KB queue.
    fn cascade_reveal(&mut self, start_col: u8, start_row: u8) {
        const {
            assert!(MAX_DIM <= u64::BITS as usize);
        }
        let mut pending = [0u64; MAX_DIM];
        pending[start_row as usize] = 1u64 << start_col;
        let mut first_row = start_row as usize;
        while let Some(offset) = pending[first_row..self.rows as usize]
            .iter()
            .position(|bits| *bits != 0)
        {
            let r = first_row + offset;
            let c = pending[r].trailing_zeros();
            pending[r] &= pending[r] - 1;
            first_row = r;
            let c = c as i16;
            let r = r as i16;
            for dc in -1i16..=1 {
                for dr in -1i16..=1 {
                    if dc == 0 && dr == 0 {
                        continue;
                    }
                    let nc = c + dc;
                    let nr = r + dr;
                    if nc < 0 || nr < 0 || nc >= self.cols as i16 || nr >= self.rows as i16 {
                        continue;
                    }
                    let nc = nc as usize;
                    let nr = nr as usize;
                    let cell = self.board[nr][nc];
                    if cell.is_revealed() || cell.is_flagged() || cell.is_mine() {
                        continue;
                    }
                    self.board[nr][nc].set_revealed();
                    self.revealed += 1;
                    if cell.neighbors() == 0 {
                        pending[nr] |= 1u64 << nc;
                        first_row = first_row.min(nr);
                    }
                }
            }
        }
    }

    /// Toggle a flag on an unrevealed cell. Returns true if changed.
    pub fn toggle_flag(&mut self, col: u8, row: u8) -> bool {
        if self.game_over || self.won {
            return false;
        }
        let cell = &mut self.board[row as usize][col as usize];
        if cell.is_revealed() {
            return false;
        }
        if cell.is_flagged() {
            cell.set_flagged(false);
            self.flags = self.flags.saturating_sub(1);
        } else {
            cell.set_flagged(true);
            self.flags += 1;
        }
        self.flag_stamp += 1;
        self.last_flagged = Some((col, row));
        true
    }

    /// Chord reveal: if a revealed cell's neighbor count equals its adjacent
    /// flag count, reveal all adjacent unflagged cells. Returns true if changed.
    pub fn chord_reveal(&mut self, col: u8, row: u8, now_ms: u64) -> bool {
        if self.game_over || self.won {
            return false;
        }
        let cell = self.board[row as usize][col as usize];
        if !cell.is_revealed() || cell.is_mine() || cell.neighbors() == 0 {
            return false;
        }
        let mut adj_flags = 0u8;
        let c = col as i16;
        let r = row as i16;
        for dc in -1i16..=1 {
            for dr in -1i16..=1 {
                if dc == 0 && dr == 0 {
                    continue;
                }
                let nc = c + dc;
                let nr = r + dr;
                if nc < 0 || nr < 0 || nc >= self.cols as i16 || nr >= self.rows as i16 {
                    continue;
                }
                if self.board[nr as usize][nc as usize].is_flagged() {
                    adj_flags += 1;
                }
            }
        }
        if adj_flags != cell.neighbors() {
            return false;
        }
        let mut changed = false;
        for dc in -1i16..=1 {
            for dr in -1i16..=1 {
                if dc == 0 && dr == 0 {
                    continue;
                }
                let nc = c + dc;
                let nr = r + dr;
                if nc < 0 || nr < 0 || nc >= self.cols as i16 || nr >= self.rows as i16 {
                    continue;
                }
                let nb = self.board[nr as usize][nc as usize];
                if !nb.is_revealed() && !nb.is_flagged() {
                    changed |= self.reveal(nc as u8, nr as u8, now_ms);
                    if self.game_over || self.won {
                        return true;
                    }
                }
            }
        }
        changed
    }

    /// Place mines, avoiding `safe_col/safe_row` and its 8 neighbors.
    fn place_mines(&mut self, safe_col: u8, safe_row: u8) {
        let total = self.cols as usize * self.rows as usize;
        let mut placed = 0u16;
        let mut iters = 0usize;
        while placed < self.mines && iters < total * 200 {
            iters += 1;
            let idx = self.rng.bounded(total);
            let nc = idx % self.cols as usize;
            let nr = idx / self.cols as usize;
            let dc = (nc as i16 - safe_col as i16).abs();
            let dr = (nr as i16 - safe_row as i16).abs();
            if dc <= 1 && dr <= 1 {
                continue;
            }
            if self.board[nr][nc].is_mine() {
                continue;
            }
            self.board[nr][nc].set_mine();
            placed += 1;
        }
        for r in 0..self.rows as usize {
            for c in 0..self.cols as usize {
                if self.board[r][c].is_mine() {
                    continue;
                }
                let mut count = 0u8;
                let ci = c as i16;
                let ri = r as i16;
                for dc in -1i16..=1 {
                    for dr in -1i16..=1 {
                        if dc == 0 && dr == 0 {
                            continue;
                        }
                        let nc = ci + dc;
                        let nr = ri + dr;
                        if nc >= 0
                            && nr >= 0
                            && nc < self.cols as i16
                            && nr < self.rows as i16
                            && self.board[nr as usize][nc as usize].is_mine()
                        {
                            count += 1;
                        }
                    }
                }
                self.board[r][c].set_neighbors(count);
            }
        }
    }
}

#[cfg(test)]
mod compact_frontier_tests {
    use super::*;

    fn original_cascade(game: &mut Minesweeper, start_col: u8, start_row: u8) {
        let mut queue = [(0u8, 0u8); MAX_DIM * MAX_DIM];
        let mut head = 0usize;
        let mut tail = 0usize;

        queue[tail] = (start_col, start_row);
        tail += 1;

        while head < tail {
            let (c, r) = queue[head];
            head += 1;
            let c = c as i16;
            let r = r as i16;
            for dc in -1i16..=1 {
                for dr in -1i16..=1 {
                    if dc == 0 && dr == 0 {
                        continue;
                    }
                    let nc = c + dc;
                    let nr = r + dr;
                    if nc < 0 || nr < 0 || nc >= game.cols as i16 || nr >= game.rows as i16 {
                        continue;
                    }
                    let nc = nc as usize;
                    let nr = nr as usize;
                    let cell = game.board[nr][nc];
                    if cell.is_revealed() || cell.is_flagged() || cell.is_mine() {
                        continue;
                    }
                    game.board[nr][nc].set_revealed();
                    game.revealed += 1;
                    if cell.neighbors() == 0 && tail < queue.len() {
                        queue[tail] = (nc as u8, nr as u8);
                        tail += 1;
                    }
                }
            }
        }
    }

    #[test]
    fn bit_frontier_matches_bfs_for_full_board_and_seeded_mines_flags() {
        for seed in 0..64 {
            let opts = MinesweeperOptions::default();
            let mut actual = Minesweeper::new(seed, opts);
            let mut expected = Minesweeper::new(seed, opts);
            actual.cols = MAX_DIM as u8;
            actual.rows = MAX_DIM as u8;
            actual.mines = if seed == 0 { 0 } else { 100 + seed as u16 * 11 };
            actual.place_mines(25, 25);
            if seed != 0 {
                for r in 0..MAX_DIM {
                    for c in 0..MAX_DIM {
                        if (r * 73 + c * 19 + seed as usize) % 31 == 0 {
                            actual.board[r][c].set_flagged(true);
                        }
                    }
                }
            }
            expected.cols = actual.cols;
            expected.rows = actual.rows;
            expected.board = actual.board;
            // Each source call starts with its zero cell already revealed.
            for (c, r) in [(25, 25), (0, 0), (49, 49), (0, 49), (49, 0)] {
                if actual.board[r][c].is_mine()
                    || actual.board[r][c].neighbors() != 0
                    || actual.board[r][c].is_flagged()
                {
                    continue;
                }
                actual.board[r][c].set_revealed();
                expected.board[r][c].set_revealed();
                actual.cascade_reveal(c as u8, r as u8);
                original_cascade(&mut expected, c as u8, r as u8);
                assert_eq!(
                    actual.revealed, expected.revealed,
                    "seed={seed}, c={c}, r={r}"
                );
                for r in 0..MAX_DIM {
                    for c in 0..MAX_DIM {
                        assert_eq!(actual.board[r][c].0, expected.board[r][c].0);
                    }
                }
            }
            if seed == 0 {
                assert_eq!(actual.revealed, (MAX_DIM * MAX_DIM - 1) as u16);
            }
        }
    }
}
