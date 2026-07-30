/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Games subsystem — hardware-agnostic game logic playable on the radio's
//! display. Each game exposes plain state the UI layer renders; input and
//! timing are fed in by the caller, so everything here is host-testable.

#![no_std]

pub mod arduventure;
pub mod ardynia;
pub mod balmung;
pub mod blockdude;
pub mod blood_moon;
pub mod celeste;
pub mod celeste2;
    pub mod color;
pub mod cryomancer;
pub mod fissure_blade;
pub mod game2048;
pub mod host;
pub mod input;
pub mod just_one_boss;
pub mod mario;
pub mod minesweeper;
pub mod pico2048;
pub mod pico8;
pub mod picozelda;
pub mod plugin;
pub mod rng;
pub mod scores;
pub mod snake;
pub mod storage_size;
pub mod tetris;
pub mod ui;
pub mod uncleworm;

pub use arduventure::{ArduventureGame, ArduventureSaveData, ArduventureSaveSlots};
pub use blockdude::{BlockDude, BlockDudeProgress};
pub use celeste::{CelesteCheckpoint, CelesteGame, CelesteSaveSlots, SAVE_SLOTS};
pub use celeste2::{Celeste2Checkpoint, Celeste2Game, Celeste2SaveSlots};
pub use color::Color;
pub use cryomancer::{CryomancerSaveData, LevelDescriptor};
pub use game2048::Game2048;
pub use host::{GamesHost, Persisted, UpdateOutput};
pub use input::{ButtonAction, EncoderAction, RawButtons};
pub use minesweeper::Minesweeper;
pub use minesweeper::options::{MinesweeperOptions, MinesweeperPreset};
pub use plugin::{GameControls, GameFrame, GamePlugin, GameRequest, SaveUiMode, SessionContext};
pub use scores::{HighScores, NUM_SCORES, ScoreEntry, SprintEntry, SprintScores};
pub use snake::Snake;
pub use snake::options::{SnakeOptions, SnakeSize};
pub use tetris::options::{MAX_GARBAGE_HEIGHT, MAX_START_LEVEL, TetrisOptions};
pub use tetris::session::{GameMode, SPRINT_LINES, TetrisSession};
pub use uncleworm::UncleWorm;
pub use uncleworm::options::{UncleWormOptions, WormSpeed};

/// Which game — the UI routes its shared flow pages (start menu, gameplay,
/// pause, scores, initials) on this. Adding a game: add a variant, a core
/// module, its two pages, and a scores key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameId {
    Tetris,
    Snake,
    Game2048,
    UncleWorm,
    BlockDude,
    Celeste,
    Minesweeper,
    Arduventure,
    Celeste2,
    Ardynia,
    Balmung,
    JustOneBoss,
    PicoZelda,
    BloodMoon,
    FissureBlade,
    Mario,
    Cryomancer,
}

impl GameId {
    pub const COUNT: usize = 17;

    /// Every game, in a stable order — for boot-time flash loads and other
    /// generic per-game iteration that doesn't care which game is which.
    pub const ALL: [GameId; Self::COUNT] = [
        Self::Tetris,
        Self::Snake,
        Self::Game2048,
        Self::UncleWorm,
        Self::BlockDude,
        Self::Celeste,
        Self::Minesweeper,
        Self::Arduventure,
        Self::Celeste2,
        Self::Ardynia,
        Self::Balmung,
        Self::JustOneBoss,
        Self::PicoZelda,
        Self::BloodMoon,
        Self::FissureBlade,
        Self::Mario,
        Self::Cryomancer,
    ];

    pub fn index(self) -> usize {
        match self {
            Self::Tetris => 0,
            Self::Snake => 1,
            Self::Game2048 => 2,
            Self::UncleWorm => 3,
            Self::BlockDude => 4,
            Self::Celeste => 5,
            Self::Minesweeper => 6,
            Self::Arduventure => 7,
            Self::Celeste2 => 8,
            Self::Ardynia => 9,
            Self::Balmung => 10,
            Self::JustOneBoss => 11,
            Self::PicoZelda => 12,
            Self::BloodMoon => 13,
            Self::FissureBlade => 14,
            Self::Mario => 15,
            Self::Cryomancer => 16,
        }
    }

    /// Static display metadata for this game's `GameScores` page.
    pub fn scores_meta(self) -> ScoresMeta {
        match self {
            Self::Tetris => ScoresMeta {
                header: b"HIGH SCORES",
                sub_unit: "lines",
                show_level: true,
            },
            Self::Snake => ScoresMeta {
                header: b"SNAKE",
                sub_unit: "food",
                show_level: false,
            },
            Self::Game2048 => ScoresMeta {
                header: b"2048",
                sub_unit: "best",
                show_level: false,
            },
            Self::UncleWorm => ScoresMeta {
                header: b"UNCLE WORM",
                sub_unit: "lv",
                show_level: false,
            },
            Self::BlockDude => ScoresMeta {
                header: b"BLOCK DUDE",
                sub_unit: "",
                show_level: false,
            },
            Self::Celeste => ScoresMeta {
                header: b"CELESTE",
                sub_unit: "",
                show_level: false,
            },
            Self::Minesweeper => ScoresMeta {
                header: b"MINESWEEPER",
                sub_unit: "sec",
                show_level: false,
            },
            Self::Arduventure => ScoresMeta {
                header: b"ARDUVENTURE",
                sub_unit: "",
                show_level: false,
            },
            Self::Celeste2 => ScoresMeta {
                header: b"CELESTE 2",
                sub_unit: "",
                show_level: false,
            },
            Self::Ardynia => ScoresMeta {
                header: b"ARDYNIA",
                sub_unit: "",
                show_level: false,
            },
            Self::Balmung => ScoresMeta {
                header: b"BALMUNG",
                sub_unit: "",
                show_level: false,
            },
            Self::JustOneBoss => ScoresMeta {
                header: b"JUST ONE BOSS",
                sub_unit: "pts",
                show_level: false,
            },
            Self::PicoZelda => ScoresMeta {
                header: b"PICOZELDA",
                sub_unit: "",
                show_level: false,
            },
            Self::BloodMoon => ScoresMeta {
                header: b"BLOOD MOON",
                sub_unit: "",
                show_level: false,
            },
            Self::FissureBlade => ScoresMeta {
                header: b"FISSURE BLADE",
                sub_unit: "",
                show_level: false,
            },
            Self::Mario => ScoresMeta {
                header: b"SUPER MARIO BROS",
                sub_unit: "pts",
                show_level: false,
            },
            Self::Cryomancer => ScoresMeta {
                header: b"CRYOMANCER",
                sub_unit: "",
                show_level: false,
            },
        }
    }

    /// This game's start-menu rows, in order. The framework appends a BACK
    /// row itself, and already knows how to route each kind (reset + play,
    /// open options, open scores, ...) — see `renderer.rs`'s `GameMenu`
    /// `FocusTrigger` handling.
    pub fn menu_items(self) -> &'static [MenuItemKind] {
        use MenuItemKind::*;
        match self {
            Self::Tetris => &[Start, Sprint, Options, Scores],
            Self::Snake => &[Start, Options, Scores],
            Self::Game2048 => &[Start, Scores],
            Self::UncleWorm => &[Start, Options, Scores],
            Self::BlockDude => &[Start, Levels],
            Self::Minesweeper => &[Start, Options],
            // No start menu — these go straight to their own title screen
            // inside GamePlay (see the Games-list dispatch in renderer.rs).
            Self::Celeste
            | Self::Arduventure
            | Self::Celeste2
            | Self::Ardynia
            | Self::Balmung
            | Self::JustOneBoss
            | Self::PicoZelda
            | Self::BloodMoon
            | Self::FissureBlade
            | Self::Mario
            | Self::Cryomancer => &[],
        }
    }
}

/// `GameId::scores_meta` result: header text, the sub-line's "N of what"
/// unit label, and whether the sub-line is prefixed with the level.
pub struct ScoresMeta {
    pub header: &'static [u8],
    pub sub_unit: &'static str,
    pub show_level: bool,
}

/// A start-menu row's semantic action — see `GameId::menu_items`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MenuItemKind {
    /// Fresh marathon-mode session, straight to `GamePlay`.
    Start,
    /// Fresh sprint-mode session (Tetris only).
    Sprint,
    Options,
    Scores,
    /// Block Dude's level picker, which reuses the `GameScores` page slot.
    Levels,
}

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
        assert!(!game.rotate(true));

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
            assert!(game.rotate(true));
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
        assert!(game.rotate(true));
        let turned = cells(&game);
        assert_ne!(spawn, turned, "first rotation changes orientation");
        assert!(game.rotate(true));
        assert_eq!(cells(&game), spawn, "second rotation toggles back exactly");
        assert!(game.rotate(true));
        assert_eq!(cells(&game), turned, "and keeps alternating");
    }

    #[test]
    fn test_rotate_wall_kicks_at_edge() {
        let mut game = Tetris::new(FixedRng(0)); // I piece, horizontal
        game.rotate(true); // vertical, at column offset 2 within the 4-box
        // Slam against the left wall.
        for _ in 0..BOARD_WIDTH {
            game.move_left();
        }
        // Rotating back to horizontal doesn't fit flush against the wall —
        // a wall kick must shift the piece right instead of rejecting.
        assert!(
            game.rotate(true),
            "rotation at the wall should kick, not fail"
        );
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
    fn test_options_start_level_and_garbage() {
        let mut game = Tetris::with_options(FixedRng(3), 5, 4);
        assert_eq!(game.level(), 5, "starts at the chosen level");
        game.lines = 20;
        assert_eq!(game.level(), 7, "cleared lines add on top");
        game.lines = 500;
        assert_eq!(game.level(), 29, "still caps at 29");

        // Garbage: only within the bottom 4 rows, and no row may be full
        // (each keeps a gap) — nothing clears for free at spawn.
        let game = Tetris::with_options(FixedRng(3), 0, 4);
        for y in 0..BOARD_HEIGHT {
            let filled = game.board[y].iter().filter(|c| c.is_some()).count();
            if y < BOARD_HEIGHT - 4 {
                assert_eq!(filled, 0, "row {y} above the garbage must be empty");
            } else {
                assert!(filled < BOARD_WIDTH, "garbage row {y} must keep a gap");
            }
        }
        assert!(!game.is_clearing());

        // Sanitize clamps out-of-range stored values.
        let opts = TetrisOptions {
            start_level: 200,
            garbage_height: 200,
        }
        .sanitized();
        assert_eq!(opts.start_level, MAX_START_LEVEL);
        assert_eq!(opts.garbage_height, MAX_GARBAGE_HEIGHT);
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
    fn test_lock_delay_grace_and_move_reset() {
        let mut s = TetrisSession::new(0);
        s.game.current_piece = o_piece();
        s.game.piece_pos = (3, 16); // rows 17–18... land at 18–19
        s.set_soft_drop(true);
        let mut now = 0;
        // Drop until grounded (drop_distance == 0).
        while s.game.drop_distance() > 0 {
            now += 50;
            s.tick(now);
        }
        let pieces_y = s.game.piece_pos.1;
        // Grounded: ticks within the lock delay must NOT lock.
        s.set_soft_drop(false);
        s.tick(now + 100);
        assert_eq!(s.game.piece_pos.1, pieces_y, "still sliding, not locked");
        assert!(
            s.game.board[19][3].is_none(),
            "not locked into the board yet"
        );
        // A successful move resets the timer.
        s.tick(now + 200);
        assert!(s.move_left());
        // Past the original deadline but within the reset one: still unlocked.
        s.tick(now + 600);
        assert!(s.game.board[19].iter().all(|c| c.is_none()));
        // Let the reset deadline expire: locks.
        s.tick(now + 200 + 501);
        assert!(
            s.game.board[19].iter().any(|c| c.is_some()),
            "locked after the (reset) delay expired"
        );
    }

    #[test]
    fn test_hard_drop_locks_and_scores() {
        let mut s = TetrisSession::new(0);
        s.game.current_piece = o_piece();
        s.game.piece_pos = (3, 0);
        s.tick(1); // establish last_now
        let d = s.game.drop_distance() as u32;
        assert!(d > 0);
        s.hard_drop();
        // Locked at the bottom (+1 lock bonus at level 0), +2/cell dropped.
        assert!(s.game.board[19][3].is_some());
        assert_eq!(s.game.score, 2 * d + 1);
        // Soft drop is disarmed until a release.
        s.set_soft_drop(true);
        assert!(!s.tick(60), "soft drop must not engage while disarmed");
        s.set_soft_drop(false);
        s.set_soft_drop(true);
        assert!(s.tick(120), "re-armed after release");
    }

    #[test]
    fn test_sprint_finishes_at_target_lines() {
        let mut s = TetrisSession::with_options(0, TetrisOptions::default(), GameMode::Sprint);
        assert!(!s.is_sprint_done());
        // Cheat the line counter to the brink, then clear one more.
        s.game.lines = SPRINT_LINES - 1;
        rig_double_clear(&mut s.game);
        s.game.current_piece = o_piece();
        s.game.piece_pos = (3, 0);
        s.tick(1);
        s.hard_drop();
        assert!(s.game.is_clearing());
        // Blink window passes, rows collapse, target reached.
        let mut now = 1;
        while !s.is_sprint_done() {
            now += 100;
            s.tick(now);
            assert!(now < 5000, "sprint should have finished");
        }
        let t = s.take_sprint_result().expect("reports once");
        assert!(t > 0);
        assert!(s.take_sprint_result().is_none(), "exactly once");
        assert!(!s.tick(now + 100), "game frozen after the finish");
    }

    #[test]
    fn test_sprint_clock_excludes_pauses() {
        let mut s = TetrisSession::with_options(0, TetrisOptions::default(), GameMode::Sprint);
        s.tick(100);
        s.tick(200);
        assert_eq!(s.elapsed_ms(), 200);
        // A long gap (nav/pause menu) must not count.
        s.tick(10_000);
        assert_eq!(s.elapsed_ms(), 200);
        s.tick(10_100);
        assert_eq!(s.elapsed_ms(), 300);
    }

    #[test]
    fn test_sprint_scores_ascending_with_empty_slots() {
        let mut t = SprintScores::default();
        assert!(!t.would_place(0), "zero time never places");
        assert!(t.would_place(90_000), "empty table takes anything");
        for time in [90_000, 60_000, 75_000] {
            assert!(t.submit(SprintEntry {
                time_ms: time,
                level: 0,
                initials: *b"AAA",
            }));
        }
        let times: [u32; 5] = core::array::from_fn(|i| t.entries[i].time_ms);
        assert_eq!(
            times,
            [60_000, 75_000, 90_000, 0, 0],
            "ascending, empties last"
        );
        assert!(t.would_place(65_000));
        assert!(t.submit(SprintEntry {
            time_ms: 65_000,
            level: 0,
            initials: *b"BBB",
        }));
        let times: [u32; 5] = core::array::from_fn(|i| t.entries[i].time_ms);
        assert_eq!(times, [60_000, 65_000, 75_000, 90_000, 0]);
    }

    #[test]
    fn test_snake_moves_grows_and_dies() {
        use snake::{Direction, Snake};

        let mut s = Snake::new(0);
        assert_eq!(s.len, 3);
        let head0 = s.segment(0);
        // One step per interval, heading up.
        assert!(!s.tick(100), "before the step interval");
        assert!(s.tick(310));
        assert_eq!(s.segment(0), (head0.0, head0.1 - 1));

        // Reversal (down while heading up) is rejected at application time.
        s.set_direction(Direction::Down);
        let head1 = s.segment(0);
        assert!(s.tick(620));
        assert_eq!(s.segment(0), (head1.0, head1.1 - 1), "still heading up");

        // Eating: plant food directly above the head.
        let head2 = s.segment(0);
        s.food = (head2.0, head2.1 - 1);
        let (len0, score0) = (s.len, s.score);
        assert!(s.tick(930));
        assert_eq!(s.len, len0 + 1);
        assert_eq!(s.score, score0 + snake::FOOD_SCORE);
        assert_eq!(s.foods, 1);

        // Wall: drive up until the top kills it.
        let mut now = 930;
        while !s.game_over {
            now += 300;
            s.tick(now);
            assert!(now < 30_000, "should have hit the wall");
        }
        let e = s.take_game_over_score().expect("reports once");
        assert_eq!(e.score, s.score);
        assert!(s.take_game_over_score().is_none());
        // Default game is 10×20.
        assert_eq!((12, 16), (s.width(), s.height()));
    }

    #[test]
    fn test_snake_size_presets_and_bounds() {
        use snake::Snake;
        use snake::options::SnakeSize;
        assert_eq!(SnakeSize::Small.dims(), (12, 16));
        assert_eq!(SnakeSize::default(), SnakeSize::Small);
        assert_eq!(SnakeSize::Small.next(), SnakeSize::Medium);
        assert_eq!(SnakeSize::Large.next(), SnakeSize::Small);

        let (w, h) = SnakeSize::Large.dims();
        let mut s = Snake::with_size(0, w, h, false);
        assert_eq!((s.width(), s.height()), (w, h));
        // Play stays within the chosen bounds: drive right into the wall.
        let mut now = 0;
        while !s.game_over {
            s.set_direction(snake::Direction::Right);
            now += 300;
            s.tick(now);
            assert!(now < 30_000);
        }
        // The wall it hit is the chosen width, not the max.
        assert!(s.segment(0).0 < w);
    }

    #[test]
    fn test_snake_wrap_edges() {
        use snake::{Direction, Snake};
        // Wrap mode: driving off the left edge re-enters from the right.
        let mut s = Snake::with_size(0, 12, 16, true);
        s.food = (11, 15); // off the leftward path, so no growth
        assert_eq!(s.segment(0), (6, 8));
        s.set_direction(Direction::Left);
        let mut now = 0;
        // 6 steps reach column 0; the 7th wraps to column 11.
        for _ in 0..7 {
            now += 300;
            s.tick(now);
        }
        assert!(!s.game_over, "wrap mode never dies on a wall");
        assert_eq!(s.segment(0), (11, 8), "re-entered from the far edge");
    }

    #[test]
    fn test_snake_self_collision() {
        use snake::{Direction, Snake};

        let mut s = Snake::new(0);
        // Grow enough to be able to hit ourselves: feed 4 foods manually.
        let mut now = 0;
        for _ in 0..4 {
            let head = s.segment(0);
            s.food = (head.0, head.1 - 1);
            now += 300;
            assert!(s.tick(now));
        }
        assert_eq!(s.len, 7);
        // Tight left-down-right turn folds the head back into the body.
        s.set_direction(Direction::Left);
        now += 300;
        s.tick(now);
        s.set_direction(Direction::Down);
        now += 300;
        s.tick(now);
        s.set_direction(Direction::Right);
        now += 300;
        s.tick(now);
        assert!(s.game_over, "folded into own body");
    }

    #[test]
    fn test_2048_new_has_two_tiles() {
        use game2048::Game2048;
        let g = Game2048::new(7);
        let tiles = g.board.iter().flatten().filter(|&&v| v != 0).count();
        assert_eq!(tiles, 2);
        assert!(
            g.board
                .iter()
                .flatten()
                .all(|&v| v == 0 || v == 2 || v == 4)
        );
    }

    #[test]
    fn test_2048_slide_merge_and_score() {
        use game2048::{Game2048, Move};
        let mut g = Game2048::new(1);
        g.board = [[2, 2, 4, 4], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]];
        g.score = 0;
        assert!(g.make_move(Move::Left));
        assert_eq!(g.board[0][0], 4);
        assert_eq!(g.board[0][1], 8);
        assert_eq!(g.score, 12);
        g.board = [[2, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]];
        assert!(!g.make_move(Move::Left));
    }

    #[test]
    fn test_2048_merges_once_per_move() {
        use game2048::{Game2048, Move};
        let mut g = Game2048::new(1);
        g.board = [[2, 2, 2, 2], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]];
        g.score = 0;
        assert!(g.make_move(Move::Left));
        assert_eq!(g.board[0][0], 4);
        assert_eq!(g.board[0][1], 4);
        assert_eq!(g.board[0][2], 0);
        assert_eq!(g.score, 8);
    }

    #[test]
    fn test_2048_no_move_when_stuck() {
        use game2048::{Game2048, Move};
        let mut g = Game2048::new(1);
        g.board = [[2, 4, 2, 4], [4, 2, 4, 2], [2, 4, 2, 4], [4, 2, 4, 2]];
        assert!(
            !g.make_move(Move::Left),
            "no move possible on a checkerboard"
        );
        assert!(!g.game_over, "game_over is only set after a real move");
    }

    #[test]
    fn test_2048_up_merges_columns() {
        use game2048::{Game2048, Move};
        let mut g = Game2048::new(1);
        g.board = [[2, 0, 0, 0], [2, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]];
        assert!(g.make_move(Move::Up));
        assert_eq!(g.board[0][0], 4, "column merged upward");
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
