/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Snake — self-contained core + wall-clock timing (simple enough that it
//! doesn't warrant the game/session split tetris has). The grid size is
//! chosen per game (see [`options::SnakeSize`]); the body ring buffer
//! is sized to the largest preset and the live `width`/`height` bound play.

pub mod options;
pub mod plugin;

pub mod menu;
pub mod options_page;
pub mod render;
pub mod session;
pub mod theme;

use crate::plugin::IncrementalRedraw;
use crate::rng::XorShift64;
use crate::scores::ScoreEntry;
use crate::tetris::RandomGenerator;
use supren_no_panic::no_panic;

/// Largest supported grid, bounding the ring buffer. Must cover every
/// [`options::SnakeSize`] preset.
pub const MAX_W: i8 = 20;
pub const MAX_H: i8 = 28;
const MAX_LEN: usize = (MAX_W as usize) * (MAX_H as usize);

/// Step interval starts here and speeds up per food, floored below.
const BASE_STEP_MS: u64 = 300;
const STEP_DECREASE_MS: u64 = 12;
const MIN_STEP_MS: u64 = 90;
/// Points per food eaten.
pub const FOOD_SCORE: u32 = 10;
/// Foods per speed tier (shown as the "speed" on the panel).
const FOODS_PER_TIER: u32 = 5;

/// Gaps between ticks larger than this are pauses — the step timer resyncs.
const PAUSE_GAP_MS: u64 = 1000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    #[no_panic]
    fn delta(self) -> (i8, i8) {
        match self {
            Self::Up => (0, -1),
            Self::Down => (0, 1),
            Self::Left => (-1, 0),
            Self::Right => (1, 0),
        }
    }

    #[no_panic]
    fn opposite(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Down => Self::Up,
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// The snake body lives in a fixed ring buffer: `head` indexes the newest
/// segment, older segments trail behind it (wrapping), `len` of them total.
pub struct Snake {
    body: [(i8, i8); MAX_LEN],
    head: usize,
    pub len: usize,
    /// Live grid bounds (≤ MAX_W/MAX_H).
    width: i8,
    height: i8,
    /// When true, the snake wraps around edges instead of dying on them.
    wrap: bool,
    dir: Direction,
    /// Direction queued by input, applied at the next step (checked against
    /// the then-current heading so a quick double-tap can't reverse).
    queued_dir: Option<Direction>,
    pub food: (i8, i8),
    pub score: u32,
    pub foods: u32,
    pub game_over: bool,
    last_step_ms: u64,
    score_reported: bool,
    stamp: u32,
    rng: XorShift64,
    /// Render-gating bookkeeping for the incremental head/tail redraw —
    /// framework concern, not game logic, but scoped to this session's
    /// lifetime like everything else here.
    pub redraw: IncrementalRedraw<(i8, i8)>,
}

impl Snake {
    /// A default walled game — used by tests and as the base for sized games.
    #[no_panic]
    pub fn new(now_ms: u64) -> Self {
        Self::with_size(now_ms, 12, 16, false)
    }

    /// A game on a `width × height` grid (clamped to the ring-buffer max).
    /// `wrap` selects wrap-around edges instead of deadly walls.
    #[no_panic]
    pub fn with_size(now_ms: u64, width: i8, height: i8, wrap: bool) -> Self {
        let width = width.clamp(6, MAX_W);
        let height = height.clamp(8, MAX_H);
        let mut body = [(0i8, 0i8); MAX_LEN];
        // Three segments at mid-board, heading up (the long axis).
        body[2] = (width / 2, height / 2);
        body[1] = (width / 2, height / 2 + 1);
        body[0] = (width / 2, height / 2 + 2);
        let mut snake = Self {
            body,
            head: 2,
            len: 3,
            width,
            height,
            wrap,
            dir: Direction::Up,
            queued_dir: None,
            food: (0, 0),
            score: 0,
            foods: 0,
            game_over: false,
            last_step_ms: now_ms,
            score_reported: false,
            stamp: 0,
            rng: XorShift64::new(now_ms),
            redraw: IncrementalRedraw::default(),
        };
        snake.spawn_food();
        snake
    }

    #[no_panic]
    pub fn width(&self) -> i8 {
        self.width
    }
    #[no_panic]
    pub fn height(&self) -> i8 {
        self.height
    }
    /// Current heading — for drawing the head's eyes.
    #[no_panic]
    pub fn direction(&self) -> Direction {
        self.dir
    }

    /// Segment position by age: 0 = head, `len - 1` = tail.
    #[no_panic]
    pub fn segment(&self, i: usize) -> (i8, i8) {
        self.body[(self.head + MAX_LEN - i) % MAX_LEN]
    }

    #[no_panic]
    fn occupies(&self, cell: (i8, i8), segments: usize) -> bool {
        (0..segments).any(|i| self.segment(i) == cell)
    }

    #[no_panic]
    fn spawn_food(&mut self) {
        // Rejection-sample a free cell; the board has free cells whenever
        // the game isn't already won.
        loop {
            let cell = (
                (self.rng.bounded(self.width as usize)) as i8,
                (self.rng.bounded(self.height as usize)) as i8,
            );
            if !self.occupies(cell, self.len) {
                self.food = cell;
                return;
            }
        }
    }

    /// Queues a heading change for the next step. Reversals are rejected at
    /// application time, so two quick taps can't fold the snake onto itself.
    #[no_panic]
    pub fn set_direction(&mut self, d: Direction) {
        self.queued_dir = Some(d);
    }

    /// Monotonic change counter for render gating.
    #[no_panic]
    pub fn stamp(&self) -> u32 {
        self.stamp
    }

    /// Current speed tier (grows every `FOODS_PER_TIER` foods).
    #[no_panic]
    pub fn speed_tier(&self) -> u32 {
        self.foods / FOODS_PER_TIER
    }

    #[no_panic]
    fn step_interval(&self) -> u64 {
        (BASE_STEP_MS - (self.foods as u64 * STEP_DECREASE_MS).min(BASE_STEP_MS - MIN_STEP_MS))
            .max(MIN_STEP_MS)
    }

    #[no_panic]
    fn step(&mut self) {
        if let Some(d) = self.queued_dir.take()
            && d != self.dir.opposite()
        {
            self.dir = d;
        }
        let (dx, dy) = self.dir.delta();
        let head = self.segment(0);
        let mut new_head = (head.0 + dx, head.1 + dy);

        let off = new_head.0 < 0
            || new_head.0 >= self.width
            || new_head.1 < 0
            || new_head.1 >= self.height;
        if off {
            if self.wrap {
                // Wrap around: re-enter from the opposite edge.
                new_head.0 = new_head.0.rem_euclid(self.width.max(1));
                new_head.1 = new_head.1.rem_euclid(self.height.max(1));
            } else {
                self.game_over = true;
                return;
            }
        }
        let growing = new_head == self.food;
        // Self-collision — the tail cell is fair game when it moves away
        // this step (i.e. when not growing).
        let solid = if growing { self.len } else { self.len - 1 };
        if self.occupies(new_head, solid) {
            self.game_over = true;
            return;
        }

        self.head = (self.head + 1) % MAX_LEN;
        self.body[self.head] = new_head;
        if growing {
            self.len += 1;
            self.foods += 1;
            self.score += FOOD_SCORE;
            if self.len == self.width as usize * self.height as usize {
                // Board full — a win, but the game ends either way.
                self.game_over = true;
                return;
            }
            self.spawn_food();
        }
    }

    /// Advances time: one step per interval; long gaps (pause menus) resync
    /// instead of bursting. Returns whether the state changed.
    #[no_panic]
    pub fn tick(&mut self, now_ms: u64) -> bool {
        if self.game_over {
            return false;
        }
        let since = now_ms.saturating_sub(self.last_step_ms);
        if since < self.step_interval() {
            return false;
        }
        if since > PAUSE_GAP_MS {
            // Pause resync: don't step immediately on resume.
            self.last_step_ms = now_ms;
            return false;
        }
        self.step();
        self.last_step_ms = now_ms;
        self.stamp += 1;
        true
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
            level: self.speed_tier().min(u8::MAX as u32) as u8,
            lines: self.foods.min(u16::MAX as u32) as u16,
            ..Default::default()
        })
    }
}
