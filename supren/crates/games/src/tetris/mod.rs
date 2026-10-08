/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Tetris game core, originally adapted from `no_std_tetris` by Petr Gadorek
//! (<https://github.com/Hahihula/no_std_tetris>), Extended well beyond upstream with classic
//! Tetris mechanics: guideline piece colors, next-piece preview, NES-style
//! scoring (line clears × level multiplier, soft-drop points), levels every
//! 10 lines, and a two-phase line clear (full rows are held in a `clearing`
//! state so the UI can blink them before they collapse).

pub mod options;
pub mod plugin;
pub mod session;

pub mod lifecycle;
pub mod menu;
pub mod options_page;
pub mod render;
pub mod theme;

pub const BOARD_WIDTH: usize = 10;
pub const BOARD_HEIGHT: usize = 20;

pub use crate::color::Color;
use supren_no_panic::no_panic;

// Tetromino struct
#[derive(Clone, Copy)]
pub struct Tetromino {
    pub shape: [(u8, u8); 4],
    pub color: Color,
    /// Side of the rotation box the shape lives in. Rotation maps
    /// `(x, y) → (y, box - 1 - x)`, i.e. each piece spins in place around its
    /// own box (3 for J/L/S/T/Z, 4 for I, 2 for O) — the classic scheme.
    /// Rotating everything in a fixed 4-box instead makes 3-wide pieces
    /// visibly jump sideways/down on each rotation.
    pub rot_box: u8,
    /// S, Z and I have only two distinct orientations (NES-style): the
    /// second rotation reverses instead of continuing, so the piece toggles
    /// between exactly two cell sets and never drifts within its box.
    pub two_state: bool,
}

// Tetromino shapes, colored per the Tetris guideline.
const TETROMINOS: &[Tetromino; 7] = &[
    Tetromino {
        shape: [(0, 1), (1, 1), (2, 1), (3, 1)],
        color: Color::Cyan,
        two_state: true,
        rot_box: 4,
    }, // I
    Tetromino {
        shape: [(0, 0), (0, 1), (1, 0), (1, 1)],
        color: Color::Yellow,
        two_state: false,
        rot_box: 2,
    }, // O
    Tetromino {
        shape: [(0, 1), (1, 1), (2, 1), (1, 0)],
        color: Color::Purple,
        two_state: false,
        rot_box: 3,
    }, // T
    // L and J both keep their long bar on the middle row of the 3-box, so
    // they rotate around the bar's center — mirror images with an identical
    // rotation feel. (A bar on the box edge orbits instead of spinning.)
    Tetromino {
        shape: [(0, 1), (1, 1), (2, 1), (2, 0)],
        color: Color::Orange,
        two_state: false,
        rot_box: 3,
    }, // L — nub top-right
    Tetromino {
        shape: [(0, 1), (1, 1), (2, 1), (0, 0)],
        color: Color::Blue,
        two_state: false,
        rot_box: 3,
    }, // J — nub top-left
    Tetromino {
        shape: [(1, 0), (2, 0), (0, 1), (1, 1)],
        color: Color::Green,
        two_state: true,
        rot_box: 3,
    }, // S
    Tetromino {
        shape: [(0, 0), (1, 0), (1, 1), (2, 1)],
        color: Color::Red,
        two_state: true,
        rot_box: 3,
    }, // Z
];

/// NES-style base points for clearing 1..=4 lines at once, multiplied by
/// `level + 1`.
const LINE_SCORES: [u32; 5] = [0, 40, 100, 300, 1200];

// Game state
pub struct Tetris<R: RandomGenerator> {
    pub board: [[Option<Color>; BOARD_WIDTH]; BOARD_HEIGHT],
    pub current_piece: Tetromino,
    pub next_piece: Tetromino,
    pub piece_pos: (i8, i8),
    pub score: u32,
    /// Total lines cleared; the level is derived from this.
    pub lines: u32,
    pub game_over: bool,
    /// Bitmask of full rows awaiting collapse (bit y = row y). While non-zero
    /// the game is in the line-clear phase: no movement, no gravity, no new
    /// piece — the UI blinks these rows, then calls `finish_clear`.
    clearing: u32,
    /// True after an odd number of rotations of a `two_state` piece — the
    /// next rotation goes counter-clockwise, toggling back to the spawn
    /// orientation instead of drifting through the box.
    rot_flipped: bool,
    /// Level the game began at — added to the lines-derived level.
    start_level: u8,
    rng: R,
}

pub use crate::rng::RandomGenerator;

use crate::color::color_from_index;

impl<R: RandomGenerator> Tetris<R> {
    #[no_panic]
    pub fn new(mut rng: R) -> Self {
        let first = TETROMINOS[rng.bounded(7)];
        let next = TETROMINOS[rng.bounded(7)];
        let mut game = Tetris {
            board: [[None; BOARD_WIDTH]; BOARD_HEIGHT],
            current_piece: first,
            next_piece: next,
            piece_pos: (3, 0),
            score: 0,
            lines: 0,
            game_over: false,
            clearing: 0,
            rot_flipped: false,
            start_level: 0,
            rng,
        };
        // Check initial spawn
        if !game.can_place(&game.current_piece.shape, game.piece_pos) {
            game.game_over = true;
        }
        game
    }

    /// Like [`Self::new`], but starting at `start_level` (speed, scoring and
    /// palette follow it) with `garbage_rows` of random-colored garbage
    /// pre-filled at the bottom. Each garbage row keeps at least one gap, so
    /// nothing clears for free.
    #[no_panic]
    pub fn with_options(rng: R, start_level: u8, garbage_rows: u8) -> Self {
        let mut game = Self::new(rng);
        game.start_level = start_level.min(29);
        let rows = garbage_rows.min(BOARD_HEIGHT as u8 / 2) as usize;
        for y in (BOARD_HEIGHT - rows)..BOARD_HEIGHT {
            let gap = game.rng.bounded(BOARD_WIDTH);
            for x in 0..BOARD_WIDTH {
                if x != gap && game.rng.next_random().is_multiple_of(2) {
                    game.board[y][x] = Some(color_from_index(game.rng.next_random()));
                }
            }
        }
        game
    }

    #[no_panic]
    pub fn is_game_over(&self) -> bool {
        self.game_over
    }

    /// Current level — the starting level plus one per 10 lines cleared,
    /// capped so the speed table (and score multiplier) stops growing at 29
    /// like the NES original.
    #[no_panic]
    pub fn level(&self) -> u32 {
        (self.start_level as u32 + self.lines / 10).min(29)
    }

    /// Bitmask of rows currently held in the line-clear phase.
    #[no_panic]
    pub fn clearing_rows(&self) -> u32 {
        self.clearing
    }

    #[no_panic]
    pub fn is_clearing(&self) -> bool {
        self.clearing != 0
    }

    /// Rows the current piece can still fall before it would lock — the
    /// ghost-piece offset. 0 while resting, clearing, or game over.
    #[no_panic]
    pub fn drop_distance(&self) -> i8 {
        if self.game_over || self.is_clearing() {
            return 0;
        }
        let mut d = 0i8;
        while self.can_place(
            &self.current_piece.shape,
            (self.piece_pos.0, self.piece_pos.1 + d + 1),
        ) {
            d += 1;
        }
        d
    }

    // Control functions
    #[no_panic]
    pub fn move_left(&mut self) -> bool {
        self.try_move((-1, 0))
    }

    #[no_panic]
    pub fn move_right(&mut self) -> bool {
        self.try_move((1, 0))
    }

    /// Gravity/soft-drop step. Locks the piece when it can't move down;
    /// returns true if it locked. Every locked piece scores `level + 1`, so
    /// the score keeps moving between line clears and moves faster at higher
    /// levels.
    #[no_panic]
    pub fn move_down(&mut self) -> bool {
        if self.game_over || self.is_clearing() {
            return false;
        }
        if !self.try_move((0, 1)) {
            self.score += self.level() + 1;
            self.lock_piece();
            // If the lock completed lines, spawning waits for `finish_clear`.
            if !self.is_clearing() {
                self.spawn_new_piece();
            }
            true
        } else {
            false
        }
    }

    /// Player-initiated drop: like `move_down`, but each row dropped under
    /// player control scores an extra `level + 1` — dropping faster is worth
    /// more, and more so at higher levels.
    #[no_panic]
    pub fn soft_drop(&mut self) -> bool {
        if self.game_over || self.is_clearing() {
            return false;
        }
        let was_at = self.piece_pos.1;
        let locked = self.move_down();
        if !locked && self.piece_pos.1 > was_at {
            self.score += self.level() + 1;
        }
        locked
    }

    /// Rotates the piece in place (around its own rotation box, so the piece
    /// never drifts), with wall kicks: if the rotated shape doesn't fit, try
    /// shifting it 1–2 columns sideways (±2 is needed for the I piece
    /// against a wall). Two-state pieces (S/Z/I) only have two distinct
    /// visual orientations, so `cw` is ignored for them — they just toggle,
    /// like the NES — but J/L/T honor `cw` for real independent CW/CCW
    /// rotation.
    #[no_panic]
    pub fn rotate(&mut self, cw: bool) -> bool {
        if self.game_over || self.is_clearing() {
            return false;
        }
        let b = self.current_piece.rot_box;
        let ccw = if self.current_piece.two_state {
            self.rot_flipped
        } else {
            !cw
        };
        let mut rotated = [(0, 0); 4];
        for (dst, &(x, y)) in rotated.iter_mut().zip(&self.current_piece.shape) {
            *dst = if ccw { (b - 1 - y, x) } else { (y, b - 1 - x) };
        }

        for kick in [0i8, -1, 1, -2, 2] {
            let pos = (self.piece_pos.0 + kick, self.piece_pos.1);
            if self.can_place(&rotated, pos) {
                self.current_piece.shape = rotated;
                self.piece_pos = pos;
                self.rot_flipped = !self.rot_flipped;
                return true;
            }
        }
        false
    }

    /// Collapses the rows marked by the line-clear phase, applies NES scoring
    /// (base × (level + 1), using the level *before* these lines count), and
    /// spawns the next piece. No-op unless `is_clearing`.
    #[no_panic]
    pub fn finish_clear(&mut self) {
        if self.clearing == 0 {
            return;
        }
        let multiplier = self.level() + 1;
        let mut cleared = 0u32;
        for y in 0..BOARD_HEIGHT {
            if self.clearing & (1 << y) != 0 {
                // Shift rows 0..y down one, then clear the top row.
                if let Some(rows) = self.board.get_mut(..=y) {
                    rows.copy_within(..y, 1);
                }
                self.board[0] = [None; BOARD_WIDTH];
                cleared += 1;
            }
        }
        self.clearing = 0;
        self.lines += cleared;
        self.score += LINE_SCORES[(cleared as usize).min(4)] * multiplier;
        self.spawn_new_piece();
    }

    #[no_panic]
    fn try_move(&mut self, delta: (i8, i8)) -> bool {
        if self.game_over || self.is_clearing() {
            return false;
        }
        let new_pos = (self.piece_pos.0 + delta.0, self.piece_pos.1 + delta.1);
        if self.can_place(&self.current_piece.shape, new_pos) {
            self.piece_pos = new_pos;
            true
        } else {
            false
        }
    }

    #[no_panic]
    fn can_place(&self, piece: &[(u8, u8); 4], pos: (i8, i8)) -> bool {
        for &(dx, dy) in piece {
            let x = pos.0 + dx as i8;
            let y = pos.1 + dy as i8;
            if x < 0
                || x >= BOARD_WIDTH as i8
                || y >= BOARD_HEIGHT as i8
                || (y >= 0 && self.board[y as usize][x as usize].is_some())
            {
                return false;
            }
        }
        true
    }

    /// Locks the current piece into the board and marks any completed rows
    /// for the line-clear phase (they collapse later, in `finish_clear`).
    #[no_panic]
    fn lock_piece(&mut self) {
        if self.game_over {
            return;
        }
        for &(dx, dy) in &self.current_piece.shape {
            let x = (self.piece_pos.0 + dx as i8) as usize;
            let y = (self.piece_pos.1 + dy as i8) as usize;
            if let Some(cell) = self.board.get_mut(y).and_then(|row| row.get_mut(x)) {
                *cell = Some(self.current_piece.color);
            }
        }
        for y in 0..BOARD_HEIGHT {
            if self.board[y].iter().all(|&cell| cell.is_some()) {
                self.clearing |= 1 << y;
            }
        }
    }

    /// Promotes the previewed piece to current and draws a new preview.
    #[no_panic]
    fn spawn_new_piece(&mut self) {
        if self.game_over {
            return;
        }
        self.current_piece = self.next_piece;
        self.next_piece = TETROMINOS[self.rng.bounded(7)];
        self.piece_pos = (3, 0);
        self.rot_flipped = false;

        // Check if new piece can be placed, if not, game over
        if !self.can_place(&self.current_piece.shape, self.piece_pos) {
            self.game_over = true;
        }
    }
}
