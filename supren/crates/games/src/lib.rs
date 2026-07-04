/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Games subsystem — hardware-agnostic game logic playable on the radio's
//! display. Each game exposes plain state the UI layer renders; input and
//! timing are fed in by the caller, so everything here is host-testable.

#![no_std]

pub mod rng;
pub mod scores;
pub mod session;
pub mod tetris;

pub use scores::{HighScores, NUM_SCORES, ScoreEntry};
pub use session::TetrisSession;

#[cfg(test)]
mod tests {
    use super::*;
    use tetris::{BOARD_HEIGHT, BOARD_WIDTH, Color, RandomGenerator, Tetris};

    /// Deterministic RNG for tests.
    struct FixedRng(usize);
    impl RandomGenerator for FixedRng {
        fn next_random(&mut self) -> usize {
            self.0
        }
    }

    #[test]
    fn test_new_game_not_over_and_piece_in_bounds() {
        let game = Tetris::new(FixedRng(0));
        assert!(!game.is_game_over());
        for &(dx, dy) in &game.current_piece.shape {
            let x = game.piece_pos.0 + dx as i8;
            let y = game.piece_pos.1 + dy as i8;
            assert!((0..BOARD_WIDTH as i8).contains(&x));
            assert!(y < BOARD_HEIGHT as i8);
        }
    }

    #[test]
    fn test_move_left_stops_at_wall() {
        let mut game = Tetris::new(FixedRng(1)); // O piece at x=3
        for _ in 0..BOARD_WIDTH {
            game.move_left();
        }
        // One more must be rejected at the wall.
        assert!(!game.move_left());
        assert_eq!(game.piece_pos.0, 0);
    }

    /// Fills the bottom two rows except the two columns an O piece drops into.
    fn rig_double_clear<R: RandomGenerator>(game: &mut Tetris<R>) {
        let last = BOARD_HEIGHT - 1;
        for y in [last - 1, last] {
            for x in 0..BOARD_WIDTH {
                if x != 3 && x != 4 {
                    game.board[y][x] = Some(Color::Cyan);
                }
            }
        }
    }

    #[test]
    fn test_line_clear_blinks_then_scores_nes_style() {
        let mut game = Tetris::new(FixedRng(1)); // O piece: spawns at (3,0)
        rig_double_clear(&mut game);
        while !game.move_down() {}

        // Locked into full rows: clearing phase, nothing collapsed yet and
        // movement is frozen. The lock itself scored `level + 1` = 1.
        assert!(game.is_clearing());
        assert_eq!(game.clearing_rows().count_ones(), 2);
        assert_eq!(game.score, 1);
        assert!(!game.move_left());
        assert!(!game.rotate());

        game.finish_clear();
        assert!(!game.is_clearing());
        // NES scoring: double = 100 × (level 0 + 1), plus the lock point.
        assert_eq!(game.score, 101);
        assert_eq!(game.lines, 2);
        assert!(game.board[BOARD_HEIGHT - 1].iter().all(|c| c.is_none()));
    }

    #[test]
    fn test_soft_drop_scores_per_row() {
        let mut game = Tetris::new(FixedRng(1));
        assert!(!game.soft_drop());
        assert_eq!(game.score, 1, "each soft-dropped row scores a point");
    }

    #[test]
    fn test_level_advances_every_10_lines() {
        let mut game = Tetris::new(FixedRng(1));
        assert_eq!(game.level(), 0);
        game.lines = 9;
        assert_eq!(game.level(), 0);
        game.lines = 10;
        assert_eq!(game.level(), 1);
        game.lines = 500;
        assert_eq!(game.level(), 29, "level caps at 29");
    }

    #[test]
    fn test_next_piece_becomes_current() {
        let mut game = Tetris::new(FixedRng(0)); // FixedRng(0) → always I
        let previewed = game.next_piece.color;
        while !game.move_down() {}
        assert_eq!(game.current_piece.color, previewed);
    }

    #[test]
    fn test_session_gravity_tick_is_time_based() {
        let mut s = TetrisSession::new(1000);
        let y0 = s.game.piece_pos.1;
        assert!(!s.tick(1000), "no drop before the interval elapses");
        assert!(s.tick(1800), "drop once the interval elapses");
        assert_eq!(s.game.piece_pos.1, y0 + 1);
        // Long pause: exactly one catch-up drop, then resync.
        assert!(s.tick(60_000));
        assert_eq!(s.game.piece_pos.1, y0 + 2);
        assert!(!s.tick(60_100), "timer resynced — no burst");
    }

    #[test]
    fn test_session_soft_drop_accelerates_gravity() {
        let mut s = TetrisSession::new(1000);
        let y0 = s.game.piece_pos.1;
        s.set_soft_drop(true);
        assert!(s.tick(1050), "soft drop runs at the fast interval");
        assert!(s.tick(1100));
        assert_eq!(s.game.piece_pos.1, y0 + 2);
        assert_eq!(s.game.score, 2, "held soft drop scores per row");
        s.set_soft_drop(false);
        assert!(
            !s.tick(1150),
            "back to the slow interval once down is released"
        );
    }

    /// An O tetromino, for tests needing a deterministic current piece.
    fn o_piece() -> tetris::Tetromino {
        tetris::Tetromino {
            shape: [(0, 0), (0, 1), (1, 0), (1, 1)],
            color: Color::Yellow,
            rot_box: 2,
            two_state: false,
        }
    }

    #[test]
    fn test_rotation_spins_in_place() {
        let mut game = Tetris::new(FixedRng(2)); // T piece (3-box)
        let cells_before: [(i8, i8); 4] = core::array::from_fn(|i| {
            let (dx, dy) = game.current_piece.shape[i];
            (game.piece_pos.0 + dx as i8, game.piece_pos.1 + dy as i8)
        });
        // Four clockwise rotations must return to the exact starting cells —
        // the piece spins around its own box instead of drifting.
        for _ in 0..4 {
            assert!(game.rotate());
        }
        let mut cells_after: [(i8, i8); 4] = core::array::from_fn(|i| {
            let (dx, dy) = game.current_piece.shape[i];
            (game.piece_pos.0 + dx as i8, game.piece_pos.1 + dy as i8)
        });
        let mut cells_before = cells_before;
        cells_before.sort_unstable();
        cells_after.sort_unstable();
        assert_eq!(cells_before, cells_after);
    }

    #[test]
    fn test_drop_distance_tracks_remaining_fall() {
        let mut game = Tetris::new(FixedRng(1)); // O at (3,0), rows 0–1
        assert_eq!(game.drop_distance(), 18, "empty board: fall to the floor");
        game.move_down();
        assert_eq!(game.drop_distance(), 17, "one row closer");
        // Something in the landing column shortens the fall.
        game.board[BOARD_HEIGHT - 1][3] = Some(Color::Cyan);
        assert_eq!(game.drop_distance(), 16);
    }

    #[test]
    fn test_two_state_pieces_toggle_back() {
        // S (and Z, I) have two orientations: the second rotation must return
        // the piece to its exact spawn cells instead of drifting in its box.
        let mut game = Tetris::new(FixedRng(5)); // S piece
        let cells = |g: &Tetris<FixedRng>| -> [(i8, i8); 4] {
            let mut c: [(i8, i8); 4] = core::array::from_fn(|i| {
                let (dx, dy) = g.current_piece.shape[i];
                (g.piece_pos.0 + dx as i8, g.piece_pos.1 + dy as i8)
            });
            c.sort_unstable();
            c
        };
        let spawn = cells(&game);
        assert!(game.rotate());
        let turned = cells(&game);
        assert_ne!(spawn, turned, "first rotation changes orientation");
        assert!(game.rotate());
        assert_eq!(cells(&game), spawn, "second rotation toggles back exactly");
        assert!(game.rotate());
        assert_eq!(cells(&game), turned, "and keeps alternating");
    }

    #[test]
    fn test_rotate_wall_kicks_at_edge() {
        let mut game = Tetris::new(FixedRng(0)); // I piece, horizontal
        game.rotate(); // vertical, at column offset 2 within the 4-box
        // Slam against the left wall.
        for _ in 0..BOARD_WIDTH {
            game.move_left();
        }
        // Rotating back to horizontal doesn't fit flush against the wall —
        // a wall kick must shift the piece right instead of rejecting.
        assert!(game.rotate(), "rotation at the wall should kick, not fail");
        for &(dx, _) in &game.current_piece.shape {
            let x = game.piece_pos.0 + dx as i8;
            assert!((0..BOARD_WIDTH as i8).contains(&x));
        }
    }

    #[test]
    fn test_high_scores_submit_ranks_and_caps() {
        let mut hs = HighScores::default();
        assert!(!hs.submit(ScoreEntry::default()), "zero score never places");
        for score in [300, 100, 500, 200, 400] {
            assert!(hs.submit(ScoreEntry {
                score,
                level: 1,
                lines: 3,
                ..Default::default()
            }));
        }
        let ranked: [u32; 5] = core::array::from_fn(|i| hs.entries[i].score);
        assert_eq!(ranked, [500, 400, 300, 200, 100]);
        // Table full: a low score bounces, a mid score displaces the tail.
        assert!(!hs.submit(ScoreEntry {
            score: 50,
            level: 0,
            lines: 1,
            ..Default::default()
        }));
        assert!(hs.submit(ScoreEntry {
            score: 350,
            level: 2,
            lines: 12,
            ..Default::default()
        }));
        let ranked: [u32; 5] = core::array::from_fn(|i| hs.entries[i].score);
        assert_eq!(ranked, [500, 400, 350, 300, 200]);
    }

    #[test]
    fn test_game_over_score_reported_once() {
        let mut s = TetrisSession::new(0);
        assert!(s.take_game_over_score().is_none(), "not over yet");
        // Force a game over: fill the spawn area and lock a piece into it.
        s.game.score = 123;
        s.game.game_over = true;
        let entry = s.take_game_over_score().expect("first take reports");
        assert_eq!(entry.score, 123);
        assert!(s.take_game_over_score().is_none(), "reported exactly once");
    }

    #[test]
    fn test_session_clear_blink_window() {
        let mut s = TetrisSession::new(0);
        rig_double_clear(&mut s.game);
        // Force a known piece over the gap the rig left at columns 3–4.
        s.game.current_piece = o_piece();
        s.game.piece_pos = (3, 0);
        s.set_soft_drop(true);
        // Drive ticks until the piece locks into the full rows.
        let mut now = 0;
        while !s.game.is_clearing() {
            now += 50;
            s.tick(now);
        }
        // Blink phase: rows toggle, no collapse yet.
        s.tick(now + 10);
        assert!(s.game.is_clearing());
        assert_eq!(s.clear_blink(now + 10), Some(true));
        assert_eq!(s.clear_blink(now + 160), Some(false), "phase toggles");
        // Window elapsed: rows collapse and play resumes.
        assert!(s.tick(now + 700));
        assert!(!s.game.is_clearing());
        assert_eq!(s.clear_blink(now + 700), None);
        assert_eq!(s.game.lines, 2);
    }
}
