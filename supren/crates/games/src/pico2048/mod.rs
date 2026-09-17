/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Source-faithful board model for Steven Traversi's PICO-8 2048.
//!
//! This keeps moving tiles as separate objects with `loc` and `dest`, because
//! the original merge algorithm and renderer depend on that distinction.

pub mod data;
pub mod game;
pub mod live;
pub mod render;
pub mod settings;

use heapless::Vec;

use crate::pico8::math::Pico8Rng;

pub const BOARD_SIZE: i8 = 4;
pub const MAX_TILES: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: i8,
    pub y: i8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    pub val: u16,
    pub loc: Point,
    pub dest: Point,
    pub merged: bool,
    pub is_new: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Right,
    Down,
    Left,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurnResult {
    pub changed: bool,
    pub score: u32,
    pub spawned: Option<u16>,
}

pub struct Board {
    pub tiles: Vec<Tile, MAX_TILES>,
    pub rng: Pico8Rng,
}

impl Board {
    pub fn new(seed: u64) -> Self {
        let mut rng = Pico8Rng::new();
        rng.srand(seed as u32);
        Self {
            tiles: Vec::new(),
            rng,
        }
    }

    pub fn clear(&mut self) {
        self.tiles.clear();
    }

    pub fn reset(&mut self, seed: u64) {
        self.clear();
        self.rng.srand(seed as u32);
        self.add_2_or_4(Direction::Up);
        self.add_2_or_4(Direction::Up);
    }

    fn destination_indices(&self, x: i8, y: i8) -> Vec<usize, MAX_TILES> {
        let mut out = Vec::new();
        for (i, tile) in self.tiles.iter().enumerate() {
            if tile.dest == (Point { x, y }) {
                let _ = out.push(i);
            }
        }
        out
    }

    pub fn empty_cells(&self) -> Vec<Point, 16> {
        let mut out = Vec::new();
        for x in 1..=BOARD_SIZE {
            for y in 1..=BOARD_SIZE {
                if self.destination_indices(x, y).is_empty() {
                    let _ = out.push(Point { x, y });
                }
            }
        }
        out
    }

    pub fn any_changed(&self) -> bool {
        self.tiles.iter().any(|t| t.loc != t.dest)
    }

    pub fn add_2_or_4(&mut self, dir: Direction) -> Option<u16> {
        let empty = self.empty_cells();
        if empty.is_empty() {
            return None;
        }
        let cell = empty[self.rng.random(empty.len() as u32) as usize];
        let val = if self.rng.random(4) == 3 { 4 } else { 2 };
        let (lx, ly) = match dir {
            Direction::Right => (cell.x - 4, cell.y),
            Direction::Down => (cell.x, cell.y - 4),
            Direction::Left => (cell.x + 4, cell.y),
            Direction::Up => (cell.x, cell.y + 4),
        };
        let _ = self.tiles.push(Tile {
            val,
            loc: Point { x: lx, y: ly },
            dest: cell,
            merged: false,
            is_new: true,
        });
        Some(val)
    }

    pub fn reset_dest(&mut self) {
        for tile in &mut self.tiles {
            tile.dest = tile.loc;
            tile.merged = false;
        }
    }

    pub fn reset_loc(&mut self) {
        for tile in &mut self.tiles {
            tile.loc = tile.dest;
        }
    }

    pub fn remove_is_new(&mut self) {
        for tile in &mut self.tiles {
            tile.is_new = false;
        }
    }

    fn move_up(&mut self, x: i8) {
        for d in 2..=BOARD_SIZE {
            let tiles = self.destination_indices(x, d);
            let mut u = d - 1;
            loop {
                if let Some(target) = self.destination_indices(x, u).first().copied() {
                    for index in tiles.iter().copied() {
                        self.tiles[index].dest = Point { x, y: u + 1 };
                    }
                    let _ = target;
                    break;
                }
                if u == 1 {
                    for index in tiles.iter().copied() {
                        self.tiles[index].dest = Point { x, y: u };
                    }
                    break;
                }
                u -= 1;
            }
        }
    }

    fn join_up(&mut self, x: i8) {
        for d in 2..=BOARD_SIZE {
            let Some(index) = self.destination_indices(x, d).first().copied() else {
                continue;
            };
            let Some(target_index) = self.destination_indices(x, d - 1).first().copied() else {
                continue;
            };
            if self.tiles[index].val == self.tiles[target_index].val {
                let destination = self.tiles[target_index].dest;
                self.tiles[index].dest = destination;
                self.tiles[index].merged = true;
                self.tiles[target_index].merged = true;
            }
        }
    }

    pub fn merge_up(&mut self) {
        self.reset_dest();
        for x in 1..=BOARD_SIZE {
            self.move_up(x);
            self.join_up(x);
            self.move_up(x);
        }
    }

    // Called many times from one function (the rotate-move-rotate-back
    // trick for each of the four directions); without a real call boundary
    // each call site gets its own inlined copy. See docs/stack-budget.md.
    #[inline(never)]
    pub fn rotate_90(&mut self) {
        for tile in &mut self.tiles {
            tile.loc = Point {
                x: tile.loc.y,
                y: BOARD_SIZE + 1 - tile.loc.x,
            };
            tile.dest = Point {
                x: tile.dest.y,
                y: BOARD_SIZE + 1 - tile.dest.x,
            };
        }
    }

    pub fn remove_merged(&mut self) -> Vec<Tile, MAX_TILES> {
        let mut merged = Vec::new();
        let mut kept = Vec::new();
        for tile in self.tiles.iter().copied() {
            if tile.merged {
                let _ = merged.push(tile);
            } else {
                let _ = kept.push(tile);
            }
        }
        self.tiles = kept;
        merged
    }

    // Called from `finish_turn`, itself called from `end_turn`; without
    // real call boundaries these inline together. See docs/stack-budget.md.
    #[inline(never)]
    pub fn add_doubles(&mut self) {
        let mut doubles = Vec::<Tile, MAX_TILES>::new();
        for x in 1..=BOARD_SIZE {
            for y in 1..=BOARD_SIZE {
                let indices = self.destination_indices(x, y);
                if indices.len() > 1 {
                    let tile = self.tiles[indices[0]];
                    let _ = doubles.push(Tile {
                        val: tile.val * 2,
                        loc: tile.dest,
                        dest: tile.dest,
                        merged: false,
                        is_new: false,
                    });
                }
            }
        }
        self.tiles.extend(doubles);
    }

    pub fn no_moves_left(&self) -> bool {
        for x in 1..=BOARD_SIZE {
            for y in 1..=BOARD_SIZE {
                let Some(index) = self.destination_indices(x, y).first().copied() else {
                    return false;
                };
                let tile = self.tiles[index];
                if x < BOARD_SIZE
                    && (self.destination_indices(x + 1, y).is_empty()
                        || tile.val == self.tiles[self.destination_indices(x + 1, y)[0]].val)
                {
                    return false;
                }
                if y < BOARD_SIZE
                    && (self.destination_indices(x, y + 1).is_empty()
                        || tile.val == self.tiles[self.destination_indices(x, y + 1)[0]].val)
                {
                    return false;
                }
            }
        }
        true
    }

    pub fn make_move(&mut self, direction: Direction) -> bool {
        match direction {
            Direction::Up => self.merge_up(),
            Direction::Right => {
                self.rotate_90();
                self.merge_up();
                for _ in 0..3 {
                    self.rotate_90();
                }
            }
            Direction::Down => {
                for _ in 0..2 {
                    self.rotate_90();
                }
                self.merge_up();
                for _ in 0..2 {
                    self.rotate_90();
                }
            }
            Direction::Left => {
                for _ in 0..3 {
                    self.rotate_90();
                }
                self.merge_up();
                self.rotate_90();
            }
        }
        self.any_changed()
    }

    pub fn finish_turn(&mut self) -> (Vec<Tile, MAX_TILES>, u32) {
        self.add_doubles();
        let merged = self.remove_merged();
        self.reset_loc();
        let score = merged.iter().map(|tile| tile.val as u32).sum();
        self.remove_is_new();
        (merged, score)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settled(values: [[u16; 4]; 4]) -> Board {
        let mut board = Board::new(1);
        for (y, row) in values.into_iter().enumerate() {
            for (x, val) in row.into_iter().enumerate() {
                if val != 0 {
                    let p = Point {
                        x: x as i8 + 1,
                        y: y as i8 + 1,
                    };
                    let _ = board.tiles.push(Tile {
                        val,
                        loc: p,
                        dest: p,
                        merged: false,
                        is_new: false,
                    });
                }
            }
        }
        board
    }

    #[test]
    fn merge_up_matches_source_order_and_score() {
        let mut board = settled([[2, 0, 0, 0], [2, 0, 0, 0], [2, 0, 0, 0], [2, 0, 0, 0]]);
        assert!(board.make_move(Direction::Up));
        let (_, score) = board.finish_turn();
        assert_eq!(score, 8);
        assert_eq!(board.tiles.len(), 2);
        assert!(
            board
                .tiles
                .iter()
                .any(|t| t.dest == Point { x: 1, y: 1 } && t.val == 4)
        );
        assert!(
            board
                .tiles
                .iter()
                .any(|t| t.dest == Point { x: 1, y: 2 } && t.val == 4)
        );
    }

    #[test]
    fn rotations_restore_coordinates() {
        let mut board = settled([[2, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]]);
        for _ in 0..4 {
            board.rotate_90();
        }
        assert_eq!(board.tiles[0].loc, Point { x: 1, y: 1 });
        assert_eq!(board.tiles[0].dest, Point { x: 1, y: 1 });
    }

    #[test]
    fn no_move_detects_empty_and_equal_neighbors() {
        let board = settled([
            [2, 2, 4, 8],
            [16, 32, 64, 128],
            [256, 512, 1024, 2048],
            [4096, 8192, 16384, 32768],
        ]);
        assert!(!board.no_moves_left());
        let board = settled([
            [2, 4, 8, 16],
            [32, 64, 128, 256],
            [512, 1024, 2048, 4096],
            [8192, 16384, 32768, 32764],
        ]);
        assert!(board.no_moves_left());
    }
}
