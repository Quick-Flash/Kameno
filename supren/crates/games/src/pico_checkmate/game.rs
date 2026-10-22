/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! PICO-8 `pico checkmate.p8` update-side state.

use heapless::{String, Vec};
use supren_no_panic::no_panic;

use super::engine::{
    self, MAX_MOVES, Mailbox, Move, Position, T_BISHOP, T_EMPTY, T_KNIGHT, T_QUEEN, T_ROOK, T_WHITE,
};
use super::search::SearchState;
use crate::pico8::math::{Pico8Rng, p8_rnd, p8_sqrt};

const BOARD_CELLS: usize = 120;

#[derive(Clone, Copy)]
pub struct Animation {
    pub piece: i8,
    pub color: i8,
    pub x: f32,
    pub y: f32,
    pub fx: f32,
    pub fy: f32,
    pub dx: f32,
    pub dy: f32,
    pub j: f32,
    pub max_jump: f32,
    pub t: f32,
    pub t_speed: f32,
    pub delay: i16,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BigTextKind {
    Check,
    Mate,
    Draw,
}

#[derive(Clone, Copy)]
pub struct BigText {
    pub kind: BigTextKind,
    pub inverse: bool,
    pub x: f32,
    pub y: f32,
    pub sx: f32,
    pub sy: f32,
    pub dx: f32,
    pub dy: f32,
    pub timer: i16,
    pub moving: bool,
    pub music: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiMode {
    Select,
    Move,
    Promo,
    Animation,
    GameMenu,
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GamePhase {
    Logo,
    Menu,
    Game,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpuDifficulty {
    VeryEasy,
    Easy,
    Medium,
    MediumHard,
    Hard,
    Expert,
}

const VERY_EASY_RANDOM_PERCENT: u32 = 15;

impl CpuDifficulty {
    #[no_panic]
    pub const fn depth(self) -> i8 {
        match self {
            Self::VeryEasy | Self::Easy => 1,
            Self::Medium => 2,
            Self::MediumHard => 3,
            Self::Hard => 4,
            Self::Expert => 5,
        }
    }

    #[no_panic]
    pub const fn label(self) -> &'static str {
        match self {
            Self::VeryEasy => "very easy",
            Self::Easy => "easy",
            Self::Medium => "medium",
            Self::MediumHard => "med hard",
            Self::Hard => "hard",
            Self::Expert => "expert",
        }
    }

    #[no_panic]
    pub const fn sometimes_random(self) -> bool {
        matches!(self, Self::VeryEasy)
    }

    #[no_panic]
    fn next(self) -> Self {
        match self {
            Self::VeryEasy => Self::Easy,
            Self::Easy => Self::Medium,
            Self::Medium => Self::MediumHard,
            Self::MediumHard => Self::Hard,
            Self::Hard => Self::Expert,
            Self::Expert => Self::VeryEasy,
        }
    }

    #[no_panic]
    fn previous(self) -> Self {
        match self {
            Self::VeryEasy => Self::Expert,
            Self::Easy => Self::VeryEasy,
            Self::Medium => Self::Easy,
            Self::MediumHard => Self::Medium,
            Self::Hard => Self::MediumHard,
            Self::Expert => Self::Hard,
        }
    }
}

pub struct CheckmateGame {
    pub mailbox: Mailbox,
    pub board: Position,
    pub search: SearchState,
    animation_rng: Pico8Rng,
    pub phase: GamePhase,
    pub ui_mode: UiMode,
    pub white_cpu: bool,
    pub black_cpu: bool,
    pub white_difficulty: CpuDifficulty,
    pub black_difficulty: CpuDifficulty,
    pub held: u8,
    pub previous: u8,
    repeated: u8,
    pub frame: u32,
    pub fade_perc: f32,
    pub whiteout: u8,
    pub logo_y: i16,
    pub menu_scroll_x: i16,
    pub menu_scroll_y: i16,
    pub cursor_x: i8,
    pub cursor_y: i8,
    pub selected_x: i8,
    pub selected_y: i8,
    pub movedots: [u8; BOARD_CELLS],
    pub moves_dirty: bool,
    pub check: bool,
    pub info_text: String<32>,
    pub info_display: String<32>,
    pub cpu_move: Option<Move>,
    pub last_move: Option<Move>,
    cpu_target: Option<(i8, i8)>,
    cpu_target_destination: bool,
    cpu_in_promotion: bool,
    cpu_searching: bool,
    cpu_last_move: Option<(usize, usize)>,
    cpu_repeat_count: u8,
    recent_positions: Vec<u32, 16>,
    pub cpu_wait: u8,
    pub game_menu_selection: u8,
    pub game_menu_height: i16,
    pub promotion_selection: u8,
    pub promotion_height: i16,
    pub selani: u8,
    pub seloffset: i8,
    pub seloffset2: i8,
    /// Persistent scratch board for move/start animations. Keeping this
    /// resident avoids cloning a full Position onto the task stack.
    pub animation_board: Position,
    pub animations: Vec<Animation, 32>,
    animation_to: Option<(i8, i8)>,
    pub big_text: Vec<BigText, 4>,
    pending_music: Option<i16>,
}

impl CheckmateGame {
    /// Move-dot marker on 120-board square `loc` (0 outside the board).
    #[inline]
    #[no_panic]
    pub fn movedot(&self, loc: usize) -> u8 {
        self.movedots.get(loc).copied().unwrap_or(0)
    }

    #[inline]
    #[no_panic]
    fn set_movedot(&mut self, loc: usize, dot: u8) {
        if let Some(slot) = self.movedots.get_mut(loc) {
            *slot = dot;
        }
    }

    /// Cart `_init()` followed by `show_logo()`.
    #[no_panic]
    pub fn new() -> Self {
        let mailbox = Mailbox::new();
        let mut game = Self {
            mailbox,
            board: Position::new(),
            search: SearchState::new(),
            animation_rng: opening_animation_rng(),
            phase: GamePhase::Logo,
            ui_mode: UiMode::Select,
            white_cpu: false,
            black_cpu: true,
            white_difficulty: CpuDifficulty::Hard,
            black_difficulty: CpuDifficulty::Hard,
            held: 0,
            previous: 0,
            repeated: 0,
            frame: 0,
            fade_perc: 0.0,
            whiteout: 0,
            logo_y: -300,
            menu_scroll_x: 0,
            menu_scroll_y: 0,
            cursor_x: 3,
            cursor_y: 3,
            selected_x: 3,
            selected_y: 3,
            movedots: [0; BOARD_CELLS],
            moves_dirty: true,
            check: false,
            info_text: String::new(),
            info_display: String::new(),
            cpu_move: None,
            last_move: None,
            cpu_target: None,
            cpu_target_destination: false,
            cpu_in_promotion: false,
            cpu_searching: false,
            cpu_last_move: None,
            cpu_repeat_count: 0,
            recent_positions: Vec::new(),
            cpu_wait: 0,
            game_menu_selection: 0,
            game_menu_height: 0,
            promotion_selection: 1,
            promotion_height: 0,
            selani: 0,
            seloffset: 0,
            seloffset2: 0,
            animation_board: Position::new(),
            animations: Vec::new(),
            animation_to: None,
            big_text: Vec::new(),
            pending_music: None,
        };
        game.show_logo();
        game
    }

    #[no_panic]
    pub(super) unsafe fn init(destination: *mut Self) {
        // SAFETY: caller supplies aligned, uninitialized game storage.
        unsafe {
            core::ptr::addr_of_mut!((*destination).mailbox).write(Mailbox::new());
            Position::init(core::ptr::addr_of_mut!((*destination).board));
            SearchState::init(core::ptr::addr_of_mut!((*destination).search));
            core::ptr::addr_of_mut!((*destination).animation_rng).write(opening_animation_rng());
            core::ptr::addr_of_mut!((*destination).phase).write(GamePhase::Logo);
            core::ptr::addr_of_mut!((*destination).ui_mode).write(UiMode::Select);
            core::ptr::addr_of_mut!((*destination).white_cpu).write(false);
            core::ptr::addr_of_mut!((*destination).black_cpu).write(true);
            core::ptr::addr_of_mut!((*destination).white_difficulty).write(CpuDifficulty::Hard);
            core::ptr::addr_of_mut!((*destination).black_difficulty).write(CpuDifficulty::Hard);
            core::ptr::addr_of_mut!((*destination).held).write(0);
            core::ptr::addr_of_mut!((*destination).previous).write(0);
            core::ptr::addr_of_mut!((*destination).repeated).write(0);
            core::ptr::addr_of_mut!((*destination).frame).write(0);
            core::ptr::addr_of_mut!((*destination).fade_perc).write(0.0);
            core::ptr::addr_of_mut!((*destination).whiteout).write(0);
            core::ptr::addr_of_mut!((*destination).logo_y).write(-300);
            core::ptr::addr_of_mut!((*destination).menu_scroll_x).write(0);
            core::ptr::addr_of_mut!((*destination).menu_scroll_y).write(0);
            core::ptr::addr_of_mut!((*destination).cursor_x).write(3);
            core::ptr::addr_of_mut!((*destination).cursor_y).write(3);
            core::ptr::addr_of_mut!((*destination).selected_x).write(3);
            core::ptr::addr_of_mut!((*destination).selected_y).write(3);
            core::ptr::addr_of_mut!((*destination).movedots).write([0; BOARD_CELLS]);
            core::ptr::addr_of_mut!((*destination).moves_dirty).write(true);
            core::ptr::addr_of_mut!((*destination).check).write(false);
            core::ptr::addr_of_mut!((*destination).info_text).write(String::new());
            core::ptr::addr_of_mut!((*destination).info_display).write(String::new());
            core::ptr::addr_of_mut!((*destination).cpu_move).write(None);
            core::ptr::addr_of_mut!((*destination).last_move).write(None);
            core::ptr::addr_of_mut!((*destination).cpu_target).write(None);
            core::ptr::addr_of_mut!((*destination).cpu_target_destination).write(false);
            core::ptr::addr_of_mut!((*destination).cpu_in_promotion).write(false);
            core::ptr::addr_of_mut!((*destination).cpu_searching).write(false);
            core::ptr::addr_of_mut!((*destination).cpu_last_move).write(None);
            core::ptr::addr_of_mut!((*destination).cpu_repeat_count).write(0);
            core::ptr::addr_of_mut!((*destination).recent_positions).write(Vec::new());
            core::ptr::addr_of_mut!((*destination).cpu_wait).write(0);
            core::ptr::addr_of_mut!((*destination).game_menu_selection).write(0);
            core::ptr::addr_of_mut!((*destination).game_menu_height).write(0);
            core::ptr::addr_of_mut!((*destination).promotion_selection).write(1);
            core::ptr::addr_of_mut!((*destination).promotion_height).write(0);
            core::ptr::addr_of_mut!((*destination).selani).write(0);
            core::ptr::addr_of_mut!((*destination).seloffset).write(0);
            core::ptr::addr_of_mut!((*destination).seloffset2).write(0);
            Position::init(core::ptr::addr_of_mut!((*destination).animation_board));
            core::ptr::addr_of_mut!((*destination).animations).write(Vec::new());
            core::ptr::addr_of_mut!((*destination).animation_to).write(None);
            core::ptr::addr_of_mut!((*destination).big_text).write(Vec::new());
            core::ptr::addr_of_mut!((*destination).pending_music).write(None);
            (*destination).show_logo();
        }
    }

    #[no_panic]
    pub fn show_logo(&mut self) {
        self.phase = GamePhase::Logo;
        self.frame = 0;
        self.fade_perc = 0.0;
    }

    /// Cart `show_menu()`.
    #[no_panic]
    pub fn show_menu(&mut self) {
        self.phase = GamePhase::Menu;
        self.frame = 0;
        self.logo_y = -300;
        self.menu_scroll_x = 0;
        self.menu_scroll_y = 0;
        self.game_menu_selection = 4;
    }

    /// Cart `fadeout()` starts a palette fade before changing screens.
    #[no_panic]
    fn fadeout(&mut self) {
        self.fade_perc = 1.0;
    }

    /// Cart `start_game()`.
    #[no_panic]
    pub fn start_game(&mut self) {
        self.fadeout();
        self.phase = GamePhase::Game;
        self.ui_mode = UiMode::Select;
        self.board.reset();
        engine::startboard_classic(&mut self.board, &self.mailbox);
        self.cursor_x = 3;
        self.cursor_y = 3;
        self.selected_x = 3;
        self.selected_y = 3;
        self.moves_dirty = true;
        self.cpu_move = None;
        self.last_move = None;
        self.cpu_target = None;
        self.cpu_target_destination = false;
        self.cpu_in_promotion = false;
        self.cpu_searching = false;
        self.cpu_last_move = None;
        self.cpu_repeat_count = 0;
        self.recent_positions.clear();
        let _ = self.recent_positions.push(self.board.poskey);
        self.cpu_wait = 0;
        self.info_text.clear();
        self.clear_movedots();
        self.big_text.clear();
        self.game_menu_height = 0;
        self.promotion_height = 0;
        self.start_animation();
    }

    #[no_panic]
    fn button_pressed(&self, bit: u8) -> bool {
        self.held & (1 << bit) != 0 && self.previous & (1 << bit) == 0
    }

    #[no_panic]
    fn button_repeated(&self, bit: u8) -> bool {
        self.held & (1 << bit) != 0
            && (self.previous & (1 << bit) == 0 || self.repeated & (1 << bit) != 0)
    }

    /// Cart `update_itext()`.
    #[no_panic]
    fn update_info_text(&mut self) {
        if self.info_display == self.info_text {
            return;
        }
        if self.info_text.is_empty() {
            self.info_display.clear();
            return;
        }
        let next_len = (self.info_display.len() + 1).min(self.info_text.len());
        self.info_display.clear();
        let _ = self
            .info_display
            .push_str(self.info_text.get(..next_len).unwrap_or_default());
    }

    /// Cart `curani()`.
    #[no_panic]
    fn update_cursor_animation(&mut self) {
        self.selani += 1;
        if self.selani > 38 {
            self.selani = 0;
            self.seloffset = 0;
        } else if self.selani > 28 {
            self.seloffset = 1;
        }
        self.seloffset2 = if (self.selani / 8) % 2 == 1 { 1 } else { 0 };
    }

    #[no_panic]
    pub fn set_buttons(&mut self, held: u8, repeated: u8) {
        self.previous = self.held;
        self.held = held;
        self.repeated = repeated;
    }

    #[no_panic]
    pub fn cputurn(&self) -> bool {
        if self.board.side == T_WHITE {
            self.white_cpu
        } else {
            self.black_cpu
        }
    }

    #[no_panic]
    pub fn reseed(&mut self, seed: u32) {
        self.animation_rng.srand(seed);
    }

    /// Cart `makemovedots()`.
    #[no_panic]
    fn make_movedots(&mut self, moves: &Vec<Move, MAX_MOVES>) {
        self.clear_movedots();
        for mov in moves {
            let dot = if mov.cap {
                if mov.enpas { 3 } else { 2 }
            } else if mov.castle == -1 && mov.promo == T_EMPTY {
                1
            } else {
                3
            };
            self.set_movedot(mov.to(), dot);
            if mov.enpas {
                let target = if self.board.side == T_WHITE {
                    mov.to() + 10
                } else {
                    mov.to() - 10
                };
                self.set_movedot(target, 4);
            }
        }
    }

    #[no_panic]
    fn clear_movedots(&mut self) {
        self.movedots = [0; BOARD_CELLS];
    }

    #[no_panic]
    fn current_loc(&self) -> usize {
        self.mailbox
            .sq64(self.cursor_x as usize + self.cursor_y as usize * 8)
    }

    #[no_panic]
    fn regenerate_moves(&mut self) {
        if !self.moves_dirty {
            return;
        }
        self.moves_dirty = false;
        let loc = self
            .mailbox
            .sq64(self.selected_x as usize + self.selected_y as usize * 8);
        let mut moves = Vec::new();
        engine::piecemoves(&mut self.board, &self.mailbox, loc, &mut moves, false);
        if self.board.color(loc) == self.board.side {
            engine::purgebadmoves(&mut self.board, &self.mailbox, &mut moves);
        }
        self.make_movedots(&moves);
    }

    #[no_panic]
    fn apply_selected_move(&mut self, mov: Move) {
        self.begin_move_animation(mov);
    }

    #[no_panic]
    fn animation_xy(&self, loc: i16) -> (f32, f32) {
        match loc {
            -1 => (-1.0, -1.0),
            -3 => (8.0, -1.0),
            _ => {
                let loc = loc as usize;
                (self.mailbox.x120(loc) as f32, self.mailbox.y120(loc) as f32)
            }
        }
    }

    #[no_panic]
    fn new_animation(&self, piece: i8, color: i8, from: i16, to: i16) -> Animation {
        let (fx, fy) = self.animation_xy(from);
        let (dx, dy) = self.animation_xy(to);
        let distance = p8_sqrt((dx - fx) * (dx - fx) + (dy - fy) * (dy - fy));
        Animation {
            piece,
            color,
            x: fx * 16.0,
            y: 13.0 + fy * 14.0,
            fx: fx * 16.0,
            fy: 13.0 + fy * 14.0,
            dx: dx * 16.0,
            dy: 13.0 + dy * 14.0,
            j: 0.0,
            max_jump: distance * 4.0,
            t: 0.0,
            t_speed: if distance == 0.0 { 1.0 } else { 0.2 / distance },
            delay: 0,
        }
    }

    // `apply_selected_move` is a one-line wrapper around this; without a
    // real call boundary this function's full cost merges into its
    // caller's reported frame regardless. See docs/stack-budget.md.
    #[inline(never)]
    #[no_panic]
    fn begin_move_animation(&mut self, mov: Move) {
        self.ui_mode = UiMode::Animation;
        self.last_move = Some(mov);
        self.big_text.clear();
        self.animation_to = Some((self.mailbox.x120(mov.to()), self.mailbox.y120(mov.to())));
        self.copy_animation_board();
        engine::makemove(&mut self.animation_board, mov);
        self.animations.clear();
        let piece = self.board.piece(mov.from());
        let color = self.board.color(mov.from());
        let _ = self.animations.push(self.new_animation(
            piece,
            color,
            mov.from() as i16,
            mov.to() as i16,
        ));
        self.board.set_piece(mov.from(), T_EMPTY);
        self.board.set_color(mov.from(), T_EMPTY);
        if mov.cap {
            let taken = if mov.enpas {
                if color == T_WHITE {
                    mov.to() + 10
                } else {
                    mov.to() - 10
                }
            } else {
                mov.to()
            };
            let captured_piece = self.board.piece(taken);
            let captured_color = self.board.color(taken);
            let exit = captured_color as i16 - 2;
            let mut captured =
                self.new_animation(captured_piece, captured_color, taken as i16, exit);
            captured.delay = (1.0 / self.animations[0].t_speed) as i16 - 4;
            captured.t_speed *= 1.5;
            let _ = self.animations.push(captured);
            self.board.set_piece(taken, T_EMPTY);
            self.board.set_color(taken, T_EMPTY);
        }
        if mov.castle != -1 {
            let (rook_from, rook_to) = match mov.castle {
                engine::WKCP => (98, 96),
                engine::WQCP => (91, 94),
                engine::BKCP => (28, 26),
                _ => (21, 24),
            };
            let rook = self.board.piece(rook_from);
            let rook_color = self.board.color(rook_from);
            let _ = self.animations.push(self.new_animation(
                rook,
                rook_color,
                rook_from as i16,
                rook_to as i16,
            ));
            self.board.set_piece(rook_from, T_EMPTY);
            self.board.set_color(rook_from, T_EMPTY);
        }
        self.clear_movedots();
    }

    // Keep derived Clone's Position temporary out of animation/move frames.
    // Release LTO otherwise combines their scratch storage beyond 8 KiB.
    #[inline(never)]
    #[no_panic]
    fn copy_animation_board(&mut self) {
        self.animation_board.clone_from(&self.board);
    }

    #[inline(never)]
    #[no_panic]
    fn start_animation(&mut self) {
        self.ui_mode = UiMode::Animation;
        self.animation_to = Some((self.cursor_x, self.cursor_y));
        self.copy_animation_board();
        self.board.reset();
        self.animations.clear();
        let mut white = 0i16;
        let mut black = 0i16;
        {
            let source = &self.animation_board;
            for loc in 21..=98 {
                if source.piece(loc) <= 0 {
                    continue;
                }
                let side = source.color(loc);
                let count = if side == -1 {
                    black += 1;
                    black
                } else {
                    white += 1;
                    white
                };
                let from = if side == -1 { 21 } else { 91 };
                let mut animation = self.new_animation(source.piece(loc), side, from, loc as i16);
                let random_delay = p8_rnd(&mut self.animation_rng, 15.0) as i16;
                animation.delay = 20 + (count as f32 * 1.5) as i16 + random_delay;
                let _ = self.animations.push(animation);
                if self.animations.is_full() {
                    break;
                }
            }
        }
    }

    #[no_panic]
    fn update_animation(&mut self) {
        let mut finished = 0;
        for animation in self.animations.iter_mut() {
            if animation.delay > 0 {
                animation.delay -= 1;
                continue;
            }
            if animation.t < 1.0 {
                animation.t = (animation.t + animation.t_speed).min(1.0);
                let t = if animation.t < 0.5 {
                    2.0 * animation.t * animation.t
                } else {
                    -1.0 + (4.0 - 2.0 * animation.t) * animation.t
                };
                animation.x = animation.fx + (animation.dx - animation.fx) * t;
                animation.y = animation.fy + (animation.dy - animation.fy) * t;
                animation.j = supren_math::sin(animation.t * core::f32::consts::PI / 2.0)
                    * animation.max_jump;
            } else {
                finished += 1;
            }
        }
        if finished == self.animations.len() {
            self.finish_animation();
        }
    }

    #[no_panic]
    fn finish_animation(&mut self) {
        core::mem::swap(&mut self.board, &mut self.animation_board);
        if self.recent_positions.len() == 16 {
            self.recent_positions.remove(0);
        }
        let _ = self.recent_positions.push(self.board.poskey);
        if let Some((x, y)) = self.animation_to.take() {
            self.cursor_x = x;
            self.cursor_y = y;
        }
        self.selected_x = self.cursor_x;
        self.selected_y = self.cursor_y;
        self.ui_mode = UiMode::Select;
        self.moves_dirty = true;
        self.clear_movedots();
        self.animations.clear();
        self.round_start();
    }

    /// Cart `roundstart()`.
    #[no_panic]
    fn round_start(&mut self) {
        self.info_text.clear();
        let _ = self.info_text.push_str(if self.board.side == T_WHITE {
            "white to move"
        } else {
            "black to move"
        });
        self.winconditions();
    }

    #[inline(never)]
    #[no_panic]
    fn update_human(&mut self) {
        let mut next_x = self.cursor_x;
        let mut next_y = self.cursor_y;
        if self.button_repeated(0) {
            next_x -= 1;
        }
        if self.button_repeated(1) {
            next_x += 1;
        }
        if self.button_repeated(2) {
            next_y -= 1;
        }
        if self.button_repeated(3) {
            next_y += 1;
        }
        next_x = next_x.clamp(0, 7);
        next_y = next_y.clamp(0, 7);
        let moved = next_x != self.cursor_x || next_y != self.cursor_y;
        self.cursor_x = next_x;
        self.cursor_y = next_y;
        if moved {
            self.moves_dirty = true;
        }
        let loc = self.current_loc();
        match self.ui_mode {
            UiMode::Select => {
                self.selected_x = self.cursor_x;
                self.selected_y = self.cursor_y;
                if self.button_pressed(4) {
                    self.ui_mode = UiMode::GameMenu;
                    self.game_menu_selection = 0;
                    self.game_menu_height = 0;
                } else if self.button_pressed(5)
                    && self.board.piece(loc) != T_EMPTY
                    && self.board.color(loc) == self.board.side
                {
                    self.ui_mode = UiMode::Move;
                    self.moves_dirty = true;
                }
            }
            UiMode::Move => {
                if self.button_pressed(4) {
                    self.ui_mode = UiMode::Select;
                    self.selected_x = self.cursor_x;
                    self.selected_y = self.cursor_y;
                    self.moves_dirty = true;
                } else if self.button_pressed(5) {
                    let from = self
                        .mailbox
                        .sq64(self.selected_x as usize + self.selected_y as usize * 8);
                    if loc == from {
                        self.ui_mode = UiMode::Select;
                        self.selected_x = self.cursor_x;
                        self.selected_y = self.cursor_y;
                        self.moves_dirty = true;
                        return;
                    }
                    let mut moves = Vec::new();
                    engine::piecemoves(&mut self.board, &self.mailbox, from, &mut moves, false);
                    engine::purgebadmoves(&mut self.board, &self.mailbox, &mut moves);
                    if let Some(mov) = moves.iter().copied().find(|m| m.to() == loc) {
                        if mov.promo == T_EMPTY {
                            self.apply_selected_move(mov);
                        } else {
                            self.ui_mode = UiMode::Promo;
                            self.promotion_selection = 0;
                            self.promotion_height = 0;
                        }
                    }
                }
            }
            UiMode::Promo => {
                if self.button_pressed(4) {
                    self.ui_mode = UiMode::Select;
                    self.promotion_height = 0;
                    self.moves_dirty = true;
                } else {
                    if self.button_repeated(0) {
                        self.promotion_selection = self.promotion_selection.wrapping_add(3) % 4;
                    }
                    if self.button_repeated(1) {
                        self.promotion_selection = (self.promotion_selection + 1) % 4;
                    }
                    if self.button_pressed(5) {
                        let from = self
                            .mailbox
                            .sq64(self.selected_x as usize + self.selected_y as usize * 8);
                        let mut moves = Vec::new();
                        engine::piecemoves(&mut self.board, &self.mailbox, from, &mut moves, false);
                        engine::purgebadmoves(&mut self.board, &self.mailbox, &mut moves);
                        let promo = [T_QUEEN, T_ROOK, T_BISHOP, T_KNIGHT]
                            .get(self.promotion_selection as usize)
                            .copied()
                            .unwrap_or(T_QUEEN);
                        if let Some(mov) = moves
                            .iter()
                            .copied()
                            .find(|m| m.to() == loc && m.promo == promo)
                        {
                            self.apply_selected_move(mov);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    #[inline(never)]
    #[no_panic]
    fn update_cpu(&mut self) {
        if self.cpu_wait > 0 {
            self.cpu_wait -= 1;
            return;
        }
        if self.cpu_in_promotion {
            self.cpu_in_promotion = false;
            self.promotion_height = 0;
            if let Some(mov) = self.cpu_move.take() {
                self.apply_selected_move(mov);
            }
            self.cpu_wait = 10;
            return;
        }
        if self.cpu_move.is_none() {
            let difficulty = if self.board.side == T_WHITE {
                self.white_difficulty
            } else {
                self.black_difficulty
            };
            if !self.cpu_searching {
                self.search.begin(
                    &self.board,
                    self.animation_rng.random(u32::MAX),
                    (self.cpu_repeat_count >= 2)
                        .then_some(self.cpu_last_move)
                        .flatten(),
                    difficulty.depth(),
                    &self.recent_positions,
                );
                self.cpu_searching = true;
            }
            if !self.search.step(&self.mailbox) {
                return;
            }
            self.cpu_searching = false;
            self.cpu_move = self.search.bestmove;
            if difficulty.sometimes_random()
                && self.animation_rng.random(100) < VERY_EASY_RANDOM_PERCENT
            {
                self.cpu_move = self.search.random_move(&self.board, &self.mailbox);
            }
            if let Some(mov) = self.cpu_move {
                let move_key = (mov.from(), mov.to());
                if self.cpu_last_move == Some(move_key) {
                    self.cpu_repeat_count = self.cpu_repeat_count.saturating_add(1);
                } else {
                    self.cpu_repeat_count = 0;
                }
                self.cpu_last_move = Some(move_key);
                self.cpu_target =
                    Some((self.mailbox.x120(mov.from()), self.mailbox.y120(mov.from())));
                self.cpu_target_destination = false;
            }
        }
        if let Some((target_x, target_y)) = self.cpu_target {
            if self.cursor_y != target_y {
                self.cursor_y += (target_y - self.cursor_y).signum();
                return;
            }
            if self.cursor_x != target_x {
                self.cursor_x += (target_x - self.cursor_x).signum();
                return;
            }
            if !self.cpu_target_destination {
                self.selected_x = self.cursor_x;
                self.selected_y = self.cursor_y;
                if let Some(mov) = self.cpu_move {
                    self.cpu_target =
                        Some((self.mailbox.x120(mov.to()), self.mailbox.y120(mov.to())));
                    self.cpu_target_destination = true;
                    self.cpu_wait = 10;
                }
                return;
            }
        }
        if let Some(mov) = self.cpu_move {
            self.cpu_target = None;
            if mov.promo == T_EMPTY {
                self.cpu_move = None;
                self.apply_selected_move(mov);
            } else {
                self.ui_mode = UiMode::Promo;
                self.promotion_selection = [T_QUEEN, T_ROOK, T_BISHOP, T_KNIGHT]
                    .iter()
                    .position(|&piece| piece == mov.promo)
                    .unwrap_or(0) as u8;
                self.promotion_height = 0;
                self.cpu_in_promotion = true;
                self.cpu_wait = 10;
            }
        }
        self.cpu_wait = 10;
    }

    #[no_panic]
    fn update_menu(&mut self) {
        let old = self.game_menu_selection;
        if self.button_repeated(2) {
            self.move_menu_selection(-1);
        }
        if self.button_repeated(3) {
            self.move_menu_selection(1);
        }
        if self.button_pressed(0) {
            match self.game_menu_selection {
                0 => self.white_cpu = !self.white_cpu,
                1 if self.white_cpu => self.white_difficulty = self.white_difficulty.previous(),
                2 => self.black_cpu = !self.black_cpu,
                3 if self.black_cpu => self.black_difficulty = self.black_difficulty.previous(),
                4 => {
                    self.fadeout();
                    self.start_game();
                }
                _ => {}
            }
        } else if self.button_pressed(1) {
            match self.game_menu_selection {
                0 => self.white_cpu = !self.white_cpu,
                1 if self.white_cpu => self.white_difficulty = self.white_difficulty.next(),
                2 => self.black_cpu = !self.black_cpu,
                3 if self.black_cpu => self.black_difficulty = self.black_difficulty.next(),
                4 => {
                    self.fadeout();
                    self.start_game();
                }
                _ => {}
            }
        }
        if self.button_pressed(5) {
            if self.game_menu_selection == 4 {
                self.fadeout();
                self.start_game();
            } else if self.game_menu_selection == 0 {
                self.white_cpu = !self.white_cpu;
            } else if self.game_menu_selection == 1 {
                if self.white_cpu {
                    self.white_difficulty = self.white_difficulty.previous();
                }
            } else if self.game_menu_selection == 2 {
                self.black_cpu = !self.black_cpu;
            } else if self.black_cpu {
                self.black_difficulty = self.black_difficulty.previous();
            }
        }
        if old != self.game_menu_selection {
            self.moves_dirty = true;
        }
    }

    #[no_panic]
    fn move_menu_selection(&mut self, direction: i8) {
        loop {
            self.game_menu_selection = if direction < 0 {
                self.game_menu_selection.wrapping_add(4) % 5
            } else {
                (self.game_menu_selection + 1) % 5
            };
            let visible = match self.game_menu_selection {
                1 => self.white_cpu,
                3 => self.black_cpu,
                _ => true,
            };
            if visible {
                break;
            }
        }
    }

    #[no_panic]
    fn update_game_menu(&mut self) {
        if self.button_repeated(2) {
            self.game_menu_selection = self.game_menu_selection.wrapping_add(2) % 3;
        }
        if self.button_repeated(3) {
            self.game_menu_selection = (self.game_menu_selection + 1) % 3;
        }
        if self.button_pressed(4) {
            self.ui_mode = UiMode::Select;
            self.game_menu_height = 0;
        }
        if self.button_pressed(5) {
            match self.game_menu_selection {
                0 => {
                    self.fadeout();
                    engine::takemove(&mut self.board);
                    engine::takemove(&mut self.board);
                    self.ui_mode = UiMode::Select;
                    self.moves_dirty = true;
                    self.big_text.clear();
                    self.round_start();
                }
                1 => {
                    self.fadeout();
                    self.start_game();
                }
                _ => {
                    self.fadeout();
                    self.show_menu();
                }
            }
        }
    }

    #[no_panic]
    fn winconditions(&mut self) {
        self.check = false;
        if engine::ischeck(&self.board, -self.board.side) {
            self.ui_mode = UiMode::Over;
            self.info_text.clear();
            let _ = self.info_text.push_str(if self.board.side == T_WHITE {
                "white wins!"
            } else {
                "black wins!"
            });
            self.show_mate(self.board.side != T_WHITE);
            return;
        }
        if self.board.fiftymove >= 100 {
            self.ui_mode = UiMode::Over;
            self.info_text.clear();
            let _ = self.info_text.push_str("draw by fifty-move rule");
            self.show_draw();
            return;
        }
        self.check = engine::ischeck(&self.board, self.board.side);
        let mut moves = Vec::new();
        let side = self.board.side;
        engine::getallmoves(&mut self.board, &self.mailbox, &mut moves, side, false);
        engine::purgebadmoves(&mut self.board, &self.mailbox, &mut moves);
        if moves.is_empty() {
            self.ui_mode = UiMode::Over;
            self.info_text.clear();
            if self.check {
                let _ = self.info_text.push_str("checkmate");
                self.show_mate(self.board.side == T_WHITE);
            } else {
                let _ = self.info_text.push_str("stalemate");
                self.show_draw();
            }
        } else if self.check {
            self.info_text.clear();
            let _ = self.info_text.push_str("check");
            self.show_check(self.board.side == T_WHITE);
        }
    }

    #[no_panic]
    fn show_check(&mut self, inverse: bool) {
        let _ = self.big_text.push(BigText {
            kind: BigTextKind::Check,
            inverse,
            x: 37.0,
            y: -32.0,
            sx: 0.0,
            sy: 0.0,
            dx: 37.0,
            dy: 58.0,
            timer: 60,
            moving: true,
            music: 0,
        });
    }

    #[no_panic]
    fn show_mate(&mut self, inverse: bool) {
        let _ = self.big_text.push(BigText {
            kind: BigTextKind::Check,
            inverse,
            x: 130.0,
            y: 58.0,
            sx: 0.0,
            sy: 0.0,
            dx: 70.0,
            dy: 58.0,
            timer: 0,
            moving: true,
            music: 0,
        });
        let _ = self.big_text.push(BigText {
            kind: BigTextKind::Mate,
            inverse,
            x: 130.0,
            y: 58.0,
            sx: 0.0,
            sy: 0.0,
            dx: 70.0,
            dy: 58.0,
            timer: 70,
            moving: true,
            music: 1,
        });
    }

    #[no_panic]
    fn show_draw(&mut self) {
        let _ = self.big_text.push(BigText {
            kind: BigTextKind::Draw,
            inverse: false,
            x: 39.0,
            y: -32.0,
            sx: 0.0,
            sy: 0.0,
            dx: 39.0,
            dy: 58.0,
            timer: 0,
            moving: true,
            music: 0,
        });
    }

    #[no_panic]
    fn update_big_text(&mut self) {
        let mut index = 0;
        let mut open_menu = false;
        while index < self.big_text.len() {
            let mut remove = false;
            let mut started_music = None;
            {
                let text = &mut self.big_text[index];
                if text.moving {
                    if (text.y - text.dy).abs() > 0.5 {
                        text.y += text.sy;
                        text.sy += 0.5;
                        if text.y > text.dy && text.dy < 128.0 {
                            text.y = text.dy;
                            text.moving = false;
                        }
                    }
                    if (text.x - text.dx).abs() > 0.5 {
                        text.x += text.sx;
                        text.sx -= 0.5;
                        if text.x < text.dx {
                            text.x = text.dx;
                        }
                    }
                    if (text.x - text.dx).abs() <= 0.5
                        && (text.y - text.dy).abs() <= 0.5
                        && text.dy < 128.0
                    {
                        text.moving = false;
                        started_music = Some(text.music);
                    }
                    if matches!(text.kind, BigTextKind::Mate | BigTextKind::Draw) && !text.moving {
                        open_menu = true;
                    }
                    if text.y > 128.0 {
                        remove = true;
                    }
                } else if text.timer > 0 {
                    text.timer -= 1;
                    if text.timer == 0 {
                        text.moving = true;
                        if text.kind == BigTextKind::Check {
                            text.dy = 130.0;
                            text.sy = 0.0;
                        }
                    }
                } else {
                    text.moving = true;
                }
            }
            if let Some(music) = started_music {
                self.pending_music = Some(music);
            }
            if remove {
                self.big_text.remove(index);
            } else {
                index += 1;
            }
        }
        if open_menu && self.ui_mode == UiMode::Over {
            if self
                .big_text
                .iter()
                .any(|text| text.kind == BigTextKind::Draw)
            {
                self.whiteout = 4;
            }
            self.big_text.clear();
            self.ui_mode = UiMode::GameMenu;
        }
    }

    #[no_panic]
    pub fn take_music(&mut self) -> Option<i16> {
        self.pending_music.take()
    }

    /// Cart `update_game()` core dispatch.
    #[inline(never)]
    #[no_panic]
    pub fn update_game(&mut self) {
        if self.phase != GamePhase::Game {
            return;
        }
        if self.ui_mode == UiMode::Over {
            return;
        }
        if self.ui_mode == UiMode::Animation {
            self.update_animation();
            return;
        }
        if self.ui_mode == UiMode::GameMenu {
            self.game_menu_height += (37 - self.game_menu_height) / 4;
            if self.game_menu_height < 37 {
                self.game_menu_height += 1;
            }
            self.update_game_menu();
            return;
        }
        if self.ui_mode == UiMode::Promo {
            self.promotion_height += (34 - self.promotion_height) / 4;
            if self.promotion_height < 34 {
                self.promotion_height += 1;
            }
        }
        if self.cputurn() {
            self.update_cpu();
        } else {
            self.update_human();
        }
        self.regenerate_moves();
    }

    #[inline(never)]
    #[no_panic]
    pub fn tick(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        self.update_cursor_animation();
        self.update_info_text();
        self.update_big_text();
        if self.phase == GamePhase::Logo && self.frame >= 60 {
            self.fadeout();
            self.show_menu();
        }
        if self.phase == GamePhase::Menu {
            self.logo_y += (24 - self.logo_y) / 10;
            self.menu_scroll_x += 1;
            self.menu_scroll_y += 1;
            if self.menu_scroll_x > 64 {
                self.menu_scroll_x -= 64;
                self.menu_scroll_y -= 16;
            }
            if self.menu_scroll_y > 64 {
                self.menu_scroll_y -= 64;
                self.menu_scroll_x += 16;
            }
            self.update_menu();
        } else {
            self.update_game();
        }
        self.fade_perc = (self.fade_perc - 0.05).max(0.0);
        self.whiteout = self.whiteout.saturating_sub(1);
        self.previous = self.held;
    }
}

#[no_panic]
fn opening_animation_rng() -> Pico8Rng {
    // `genkeys()` consumes 12 * 119 values after `srand(1)`.
    let mut rng = Pico8Rng::new();
    rng.srand(1);
    for _ in 0..(12 * 119) {
        let _ = rng.random(u32::MAX);
    }
    rng
}

impl Default for CheckmateGame {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pico_checkmate::engine::T_KING;

    #[test]
    fn start_animation_commits_classic_board() {
        let mut game = CheckmateGame::new();
        game.start_game();
        assert_eq!(game.ui_mode, UiMode::Animation);
        for _ in 0..120 {
            game.tick();
        }
        assert_eq!(game.ui_mode, UiMode::Select);
        assert!(game.animations.is_empty());
        assert_eq!(game.board.piece(game.mailbox.sq64(4)), T_KING);
        assert_eq!(game.board.piece(game.mailbox.sq64(60)), T_KING);
    }

    #[test]
    fn menu_selection_starts_game_on_play() {
        let mut game = CheckmateGame::new();
        game.show_menu();
        game.game_menu_selection = 4;
        game.held = 1 << 5;
        game.tick();
        assert_eq!(game.phase, GamePhase::Game);
        assert_eq!(game.ui_mode, UiMode::Animation);
    }

    #[test]
    fn confirming_selected_square_cancels_move_mode() {
        let mut game = CheckmateGame::new();
        game.start_game();
        game.ui_mode = UiMode::Move;
        game.selected_x = game.cursor_x;
        game.selected_y = game.cursor_y;
        game.held = 1 << 5;
        game.tick();
        assert_eq!(game.ui_mode, UiMode::Select);
    }

    #[test]
    fn check_flag_and_turn_text_clear_after_check_ends() {
        let mut game = CheckmateGame::new();
        game.board = Position::new();
        engine::startboard_classic(&mut game.board, &game.mailbox);
        game.phase = GamePhase::Game;
        game.check = true;
        let _ = game.info_text.push_str("white to move");
        game.winconditions();
        assert!(!game.check);
        assert_eq!(game.info_text.as_str(), "white to move");
    }

    #[test]
    fn check_overlay_exits_and_is_removed() {
        let mut game = CheckmateGame::new();
        game.phase = GamePhase::Game;
        game.show_check(false);
        for _ in 0..360 {
            game.tick();
        }
        assert!(game.big_text.is_empty());
    }
}
