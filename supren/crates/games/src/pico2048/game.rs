/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! PICO-8 2048 lifecycle. Timing and update ordering mirror `2048.p8`.

use super::{Board, Direction};
use heapless::Vec;
use supren_no_panic::no_panic;

const ANIM_FRAMES: u32 = 6;
const FREEZE_FRAMES: u32 = 24;
const MAX_EFFECTS: usize = 32;

#[derive(Clone, Copy, Debug)]
pub struct Ripple {
    pub x: i8,
    pub y: i8,
    pub size: f32,
    pub max_size: f32,
    pub color: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct FloatingScore {
    pub val: u32,
    pub x: i32,
    pub y: i32,
    pub timer: u32,
    pub color: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameState {
    Title,
    Game,
}

pub struct Pico2048Game {
    pub board: Board,
    pub state: GameState,
    /// PICO-8 global clock used by title animation and blinking text.
    pub clock: u32,
    pub frame: u32,
    pub anim: bool,
    pub anim_t: u32,
    pub direction: Direction,
    pub frozen: bool,
    pub freeze_t: u32,
    pub highest_seen: u16,
    pub score: u32,
    pub high_score: u32,
    pub game_over: bool,
    pub intensity: f32,
    pub ripples: Vec<Ripple, MAX_EFFECTS>,
    pub scores: Vec<FloatingScore, MAX_EFFECTS>,
    pending_sfx: Vec<u8, 2>,
}

impl Pico2048Game {
    #[no_panic]
    pub fn new(seed: u64, high_score: u32) -> Self {
        let mut board = Board::new(seed);
        board.reset(seed);
        Self {
            board,
            state: GameState::Title,
            clock: 0,
            frame: 0,
            anim: true,
            anim_t: 0,
            direction: Direction::Up,
            frozen: false,
            freeze_t: 0,
            highest_seen: 8,
            score: 0,
            high_score,
            game_over: false,
            intensity: 0.0,
            ripples: Vec::new(),
            scores: Vec::new(),
            pending_sfx: Vec::new(),
        }
    }

    #[no_panic]
    pub fn reset_game(&mut self) {
        self.anim = true;
        self.anim_t = 0;
        self.frozen = false;
        self.freeze_t = 0;
        self.direction = Direction::Up;
        self.frame = 0;
        self.score = 0;
        self.game_over = false;
        self.intensity = 0.0;
        self.ripples.clear();
        self.scores.clear();
        self.pending_sfx.clear();
        self.board.clear();
        self.board.add_2_or_4(Direction::Up);
        self.board.add_2_or_4(Direction::Up);
    }

    #[no_panic]
    fn pressed(held: u8, previous: u8, bit: u8) -> bool {
        held & bit != 0 && previous & bit == 0
    }

    #[no_panic]
    fn direction_pressed(held: u8, previous: u8) -> Option<Direction> {
        if Self::pressed(held, previous, 1 << 2) {
            Some(Direction::Up)
        } else if Self::pressed(held, previous, 1 << 1) {
            Some(Direction::Right)
        } else if Self::pressed(held, previous, 1 << 3) {
            Some(Direction::Down)
        } else if Self::pressed(held, previous, 1 << 0) {
            Some(Direction::Left)
        } else {
            None
        }
    }

    #[no_panic]
    fn end_turn(&mut self) {
        let (merged, turn_score) = self.board.finish_turn();
        self.score += turn_score;
        self.high_score = self.high_score.max(self.score);

        if !merged.is_empty() {
            self.intensity = 2.0;
        }
        for tile in &merged {
            let _ = self.ripples.push(Ripple {
                x: tile.dest.x,
                y: tile.dest.y,
                size: 24.0,
                max_size: 38.0,
                color: 7,
            });
            let _ = self.ripples.push(Ripple {
                x: tile.dest.x,
                y: tile.dest.y,
                size: 1.0,
                max_size: 38.0,
                color: super::data::ripple_color(tile.val),
            });
        }
        if turn_score > 0 {
            let _ = self.pending_sfx.push(34);
            let digits = self.score.max(1).to_string_digits();
            let _ = self.scores.push(FloatingScore {
                val: turn_score,
                x: 11 + digits as i32 * 4,
                y: 4,
                timer: 0,
                color: 12,
            });
        }

        for tile in merged.iter() {
            if tile.val.saturating_mul(2) > self.highest_seen {
                self.highest_seen = tile.val.saturating_mul(2);
                let _ = self.pending_sfx.push(33);
                self.frozen = true;
                self.freeze_t = 0;
            }
        }
        if self.board.no_moves_left() {
            self.game_over = true;
        }
    }

    #[no_panic]
    fn update_effects(&mut self) {
        for ripple in &mut self.ripples {
            let ratio = ripple.size / ripple.max_size;
            let denominator = ratio + 1.0;
            ripple.size += 10.0 / (denominator * denominator * denominator * denominator);
        }
        self.ripples.retain(|r| r.size <= r.max_size);

        for score in &mut self.scores {
            score.timer += 1;
            if score.timer.is_multiple_of(12) {
                score.y -= 1;
            }
            if score.timer == 8 {
                score.color = 6;
            }
            if score.timer == 16 {
                score.color = 5;
            }
        }
        self.scores.retain(|s| s.timer <= 25);
        if self.intensity > 0.0 {
            self.intensity *= 0.7;
            if self.intensity < 0.3 {
                self.intensity = 0.0;
            }
        }
    }

    #[no_panic]
    pub fn tick(&mut self, held: u8, previous: u8) {
        self.clock = self.clock.wrapping_add(1);
        match self.state {
            GameState::Title => {
                if Self::pressed(held, previous, 1 << 5) {
                    self.state = GameState::Game;
                }
            }
            GameState::Game => self.tick_game(held, previous),
        }
    }

    #[no_panic]
    pub fn take_sfx(&mut self) -> Option<u8> {
        if self.pending_sfx.is_empty() {
            None
        } else {
            Some(self.pending_sfx.remove(0))
        }
    }

    // Called from `tick`'s `match self.state`; without a real call
    // boundary it inlines into that function regardless. See docs/stack-budget.md.
    #[inline(never)]
    #[no_panic]
    fn tick_game(&mut self, held: u8, previous: u8) {
        self.frame = self.frame.wrapping_add(1);
        if self.frozen {
            self.freeze_t += 1;
            if self.freeze_t > FREEZE_FRAMES {
                self.frozen = false;
            } else {
                return;
            }
        }

        if let Some(direction) = Self::direction_pressed(held, previous) {
            if self.anim {
                self.end_turn();
            }
            self.board.make_move(direction);
            self.direction = direction;
        }

        if !self.anim && self.board.any_changed() {
            self.anim = true;
            self.anim_t = 0;
            self.board.add_2_or_4(self.direction);
        }

        if self.anim {
            self.anim_t += 1;
        }
        if self.anim && self.anim_t >= ANIM_FRAMES {
            self.end_turn();
            self.anim = false;
        }

        if self.game_over && Self::pressed(held, previous, 1 << 5) {
            self.reset_game();
        }
        self.update_effects();
    }
}

trait DigitCount {
    fn to_string_digits(self) -> usize;
}

impl DigitCount for u32 {
    #[no_panic]
    fn to_string_digits(self) -> usize {
        if self < 10 {
            1
        } else if self < 100 {
            2
        } else if self < 1_000 {
            3
        } else if self < 10_000 {
            4
        } else if self < 100_000 {
            5
        } else if self < 1_000_000 {
            6
        } else if self < 10_000_000 {
            7
        } else if self < 100_000_000 {
            8
        } else if self < 1_000_000_000 {
            9
        } else {
            10
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_requires_button_five_edge() {
        let mut game = Pico2048Game::new(1, 0);
        game.tick(1 << 5, 1 << 5);
        assert_eq!(game.state, GameState::Title);
        game.tick(1 << 5, 0);
        assert_eq!(game.state, GameState::Game);
    }

    #[test]
    fn changed_move_animates_and_finishes_after_six_frames() {
        let mut game = Pico2048Game::new(1, 0);
        game.state = GameState::Game;
        game.anim = false;
        game.board.clear();
        let _ = game.board.add_2_or_4(Direction::Left);
        game.board.reset_loc();
        game.board.tiles[0].loc.x = 4;
        game.board.tiles[0].dest.x = 4;

        game.tick(1 << 0, 0);
        assert!(game.anim);
        for _ in 0..5 {
            game.tick(0, 1 << 0);
        }
        assert!(!game.anim);
    }

    #[test]
    fn new_highest_tile_freezes_for_source_duration() {
        let mut game = Pico2048Game::new(1, 0);
        game.state = GameState::Game;
        game.frozen = true;
        game.freeze_t = 0;
        for _ in 0..24 {
            game.tick(0, 0);
            assert!(game.frozen);
        }
        game.tick(0, 0);
        assert!(!game.frozen);
    }
}
