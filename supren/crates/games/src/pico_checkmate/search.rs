/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! PICO-8 `init_eval`, `evalpos`, `getbestmove`, and alpha-beta functions.

use embassy_time::{Duration, Instant};
use heapless::Vec;

use crate::pico8::math::Pico8Rng;

use super::engine::{
    self, MAX_MOVES, Mailbox, Move, Position, T_BISHOP, T_KING, T_KNIGHT, T_PAWN, T_QUEEN, T_ROOK,
    T_WHITE,
};

const MATE: i16 = 32_760;
const SEARCH_SLICE: Duration = Duration::from_millis(1);
const PVALUES: [i16; 6] = [100, 320, 330, 500, 900, 20_000];

const PAWN: [i16; 64] = [
    0, 0, 0, 0, 0, 0, 0, 0, 50, 50, 50, 50, 50, 50, 50, 50, 10, 10, 20, 30, 30, 20, 10, 10, 5, 5,
    10, 25, 25, 10, 5, 5, 0, 0, 0, 20, 20, 0, 0, 0, 5, -5, -10, 0, 0, -10, -5, 5, 5, 10, 10, -31,
    -31, 10, 10, 5, 0, 0, 0, 0, 0, 0, 0, 0,
];
const KNIGHT: [i16; 64] = [
    -50, -40, -30, -30, -30, -30, -40, -50, -40, -20, 0, 0, 0, 0, -20, -40, -30, 0, 10, 15, 15, 10,
    0, -30, -30, 5, 15, 20, 20, 15, 5, -30, -30, 0, 15, 20, 20, 15, 0, -30, -30, 5, 10, 15, 15, 10,
    5, -30, -40, -20, 0, 5, 5, 0, -20, -40, -50, -40, -30, -30, -30, -30, -40, -50,
];
const BISHOP: [i16; 64] = [
    -20, -10, -10, -10, -10, -10, -10, -20, -10, 0, 0, 0, 0, 0, 0, -10, -10, 0, 5, 10, 10, 5, 0,
    -10, -10, 5, 5, 10, 10, 5, 5, -10, -10, 0, 10, 10, 10, 10, 0, -10, -10, 10, 10, 10, 10, 10, 10,
    -10, -10, 5, 0, 0, 0, 0, 5, -10, -20, -10, -10, -10, -10, -10, -10, -20,
];
const ROOK: [i16; 64] = [
    0, 0, 0, 0, 0, 0, 0, 0, 5, 10, 10, 10, 10, 10, 10, 5, -5, 0, 0, 0, 0, 0, 0, -5, -5, 0, 0, 0, 0,
    0, 0, -5, -5, 0, 0, 0, 0, 0, 0, -5, -5, 0, 0, 0, 0, 0, 0, -5, -5, 0, 0, 0, 0, 0, 0, -5, 0, 0,
    0, 5, 5, 0, 0, 0,
];
const QUEEN: [i16; 64] = [
    -20, -10, -10, -5, -5, -10, -10, -20, -10, 0, 0, 0, 0, 0, 0, -10, -10, 0, 5, 5, 5, 5, 0, -10,
    -5, 0, 5, 5, 5, 5, 0, -5, 0, 0, 5, 5, 5, 5, 0, -5, -10, 5, 5, 5, 5, 5, 0, -10, -10, 0, 5, 0, 0,
    0, 0, -10, -20, -10, -10, -5, -5, -10, -10, -20,
];
const KING: [i16; 64] = [
    -30, -40, -40, -50, -50, -40, -40, -30, -30, -40, -40, -50, -50, -40, -40, -30, -30, -40, -40,
    -50, -50, -40, -40, -30, -30, -40, -40, -50, -50, -40, -40, -30, -20, -30, -30, -40, -40, -30,
    -30, -20, -10, -20, -20, -20, -20, -20, -20, -10, 20, 20, 0, 0, 0, 0, 20, 20, 20, 30, 10, 0, 0,
    10, 30, 20,
];
const KING_END: [i16; 64] = [
    -50, -40, -30, -20, -20, -30, -40, -50, -30, -20, -10, 0, 0, -10, -20, -30, -30, -10, 20, 30,
    30, 20, -10, -30, -30, -10, 30, 40, 40, 30, -10, -30, -30, -10, 30, 40, 40, 30, -10, -30, -30,
    -10, 20, 30, 30, 20, -10, -30, -30, -30, 0, 0, 0, 0, -30, -30, -50, -30, -30, -30, -30, -30,
    -30, -50,
];

fn table(piece: i8, endgame: bool) -> &'static [i16; 64] {
    match (piece, endgame) {
        (T_PAWN, _) => &PAWN,
        (T_KNIGHT, _) => &KNIGHT,
        (T_BISHOP, _) => &BISHOP,
        (T_ROOK, _) => &ROOK,
        (T_QUEEN, _) => &QUEEN,
        (T_KING, true) => &KING_END,
        (T_KING, false) => &KING,
        _ => &PAWN,
    }
}

/// Lua `evalpos()`.
pub fn evalpos(pos: &Position, mailbox: &Mailbox) -> i16 {
    if pos.piece120[pos.king_w] != T_KING {
        return -MATE;
    }
    if pos.piece120[pos.king_b] != T_KING {
        return MATE;
    }
    let mut score = 0;
    let mut white_queen = 0;
    let mut black_queen = 0;
    let mut white_minors = 0;
    let mut black_minors = 0;
    for x in 0..64 {
        let loc = mailbox.mailbox64[x];
        let piece = pos.piece120[loc];
        if piece > 0 && piece != T_KING {
            let side = pos.color120[loc];
            let mut value = PVALUES[(piece - 1) as usize];
            let is_black = side != T_WHITE;
            if is_black {
                value += table(piece, false)[mailbox.inv64[x]];
                value = -value;
            } else {
                value += table(piece, false)[x];
            }
            score += value;
            if piece == T_QUEEN {
                if is_black {
                    black_queen += 1;
                } else {
                    white_queen += 1;
                }
            }
            if piece == T_BISHOP || piece == T_KNIGHT {
                if is_black {
                    black_minors += 1;
                } else {
                    white_minors += 1;
                }
            }
        }
    }
    let end_white = white_queen == 0 || (white_queen > 0 && white_minors < 2);
    let end_black = black_queen == 0 || (black_queen > 0 && black_minors < 2);
    score += PVALUES[(T_KING - 1) as usize]
        + table(T_KING, end_white)[mailbox.mailbox120[pos.king_w] as usize];
    score -= PVALUES[(T_KING - 1) as usize]
        + table(T_KING, end_black)[mailbox.inv64[mailbox.mailbox120[pos.king_b] as usize]];
    score
}

#[derive(Clone, Copy)]
struct PvEntry {
    key: u32,
    mov: Move,
}

pub struct SearchState {
    pv: [Option<PvEntry>; 64],
    position: Option<Position>,
    depth: i8,
    depth_limit: i8,
    root_moves: Vec<Move, MAX_MOVES>,
    root_index: usize,
    root_initialized: bool,
    root_alpha: i16,
    root_best: Option<Move>,
    root_best_value: i16,
    root_ply: u16,
    avoid: Option<(usize, usize)>,
    repeated_positions: Vec<u32, 16>,
    rng: Pico8Rng,
    node_budget: u32,
    nodes_used: u32,
    deadline: Option<Instant>,
    pub leaf1: u32,
    pub leaf2: u32,
    pub bestmove: Option<Move>,
}

impl SearchState {
    pub const fn new() -> Self {
        Self {
            pv: [None; 64],
            position: None,
            depth: 0,
            depth_limit: 3,
            root_moves: Vec::new(),
            root_index: 0,
            root_initialized: false,
            root_alpha: -32_767,
            root_best: None,
            root_best_value: -32_767,
            root_ply: 0,
            avoid: None,
            repeated_positions: Vec::new(),
            rng: Pico8Rng::new(),
            node_budget: 4096,
            nodes_used: 0,
            deadline: None,
            leaf1: 0,
            leaf2: 0,
            bestmove: None,
        }
    }

    pub(super) unsafe fn init(destination: *mut Self) {
        // SAFETY: caller supplies aligned, uninitialized SearchState storage.
        unsafe {
            core::ptr::addr_of_mut!((*destination).pv).write([None; 64]);
            core::ptr::addr_of_mut!((*destination).position).write(None);
            core::ptr::addr_of_mut!((*destination).depth).write(0);
            core::ptr::addr_of_mut!((*destination).depth_limit).write(3);
            core::ptr::addr_of_mut!((*destination).root_moves).write(Vec::new());
            core::ptr::addr_of_mut!((*destination).root_index).write(0);
            core::ptr::addr_of_mut!((*destination).root_initialized).write(false);
            core::ptr::addr_of_mut!((*destination).root_alpha).write(-32_767);
            core::ptr::addr_of_mut!((*destination).root_best).write(None);
            core::ptr::addr_of_mut!((*destination).root_best_value).write(-32_767);
            core::ptr::addr_of_mut!((*destination).root_ply).write(0);
            core::ptr::addr_of_mut!((*destination).avoid).write(None);
            core::ptr::addr_of_mut!((*destination).repeated_positions).write(Vec::new());
            core::ptr::addr_of_mut!((*destination).rng).write(Pico8Rng::new());
            core::ptr::addr_of_mut!((*destination).node_budget).write(4096);
            core::ptr::addr_of_mut!((*destination).nodes_used).write(0);
            core::ptr::addr_of_mut!((*destination).deadline).write(None);
            core::ptr::addr_of_mut!((*destination).leaf1).write(0);
            core::ptr::addr_of_mut!((*destination).leaf2).write(0);
            core::ptr::addr_of_mut!((*destination).bestmove).write(None);
        }
    }

    fn addleaf(&mut self) {
        self.nodes_used = self.nodes_used.saturating_add(1);
        self.leaf1 += 1;
        if self.leaf1 >= 2000 {
            self.leaf2 += 1;
            self.leaf1 -= 2000;
        }
    }

    fn budget_exhausted(&self) -> bool {
        self.nodes_used >= self.node_budget
            || (self.nodes_used & 7 == 0
                && self
                    .deadline
                    .is_some_and(|deadline| Instant::now() >= deadline))
    }

    fn awardpv(&self, moves: &mut Vec<Move, MAX_MOVES>, key: u32) {
        if let Some(entry) = self.pv[(key as usize) % self.pv.len()]
            && entry.key == key
        {
            for mov in moves.iter_mut() {
                if mov.from == entry.mov.from
                    && mov.to == entry.mov.to
                    && mov.promo == entry.mov.promo
                {
                    mov.val = 32_000;
                }
            }
        }
    }

    fn store_pv(&mut self, key: u32, mov: Move) {
        self.pv[(key as usize) % self.pv.len()] = Some(PvEntry { key, mov });
    }

    /// Lua `picknextmove()`.
    fn picknextmove(&mut self, moves: &mut Vec<Move, MAX_MOVES>, index: usize) -> Move {
        let mut best = index;
        for j in index..moves.len() {
            if moves[j].val > moves[best].val
                || (moves[j].val == moves[best].val && self.rng.random(2) == 0)
            {
                best = j;
            }
        }
        moves.swap(index, best);
        moves[index]
    }

    fn quiescence(
        &mut self,
        pos: &mut Position,
        mailbox: &Mailbox,
        mut alpha: i16,
        beta: i16,
    ) -> i16 {
        let score = evalpos(pos, mailbox) * pos.side as i16;
        self.addleaf();
        if self.budget_exhausted() {
            return score;
        }
        if score >= beta {
            return beta;
        }
        if score > alpha {
            alpha = score;
        }
        let mut moves = Vec::new();
        engine::getallmoves(pos, mailbox, &mut moves, pos.side, true);
        engine::purgebadmoves(pos, mailbox, &mut moves);
        let oldalpha = alpha;
        self.awardpv(&mut moves, pos.poskey);
        let mut bestmove = None;
        for i in 0..moves.len() {
            let mov = self.picknextmove(&mut moves, i);
            engine::makemove(pos, mov);
            let value = -self.quiescence(pos, mailbox, -beta, -alpha);
            engine::takemove(pos);
            if value > alpha {
                if value >= beta {
                    return beta;
                }
                alpha = value;
                bestmove = Some(mov);
            }
        }
        if alpha != oldalpha
            && let Some(mov) = bestmove
        {
            self.store_pv(pos.poskey, mov);
        }
        alpha
    }

    #[inline(never)]
    fn alphabeta(
        &mut self,
        pos: &mut Position,
        mailbox: &Mailbox,
        depth: i8,
        mut alpha: i16,
        beta: i16,
    ) -> i16 {
        if self.budget_exhausted() {
            return evalpos(pos, mailbox) * pos.side as i16;
        }
        if pos.fiftymove >= 100 {
            return 0;
        }
        if depth <= 0 {
            return self.quiescence(pos, mailbox, alpha, beta);
        }
        let mut moves = Vec::new();
        engine::getallmoves(pos, mailbox, &mut moves, pos.side, false);
        engine::purgebadmoves(pos, mailbox, &mut moves);
        if moves.is_empty() {
            return if engine::ischeck(pos, pos.side) {
                -MATE
            } else {
                0
            };
        }
        let oldalpha = alpha;
        let mut bestmove = None;
        self.awardpv(&mut moves, pos.poskey);
        let avoid = self
            .avoid
            .filter(|_| pos.history.len() as u16 == self.root_ply);
        for i in 0..moves.len() {
            let mov = self.picknextmove(&mut moves, i);
            if moves.len() > 1 && avoid.is_some_and(|(from, to)| mov.from == from && mov.to == to) {
                continue;
            }
            engine::makemove(pos, mov);
            let value = -self.alphabeta(pos, mailbox, depth - 1, -beta, -alpha);
            engine::takemove(pos);
            if value > alpha {
                if value >= beta {
                    return beta;
                }
                alpha = value;
                bestmove = Some(mov);
            }
        }
        if alpha != oldalpha
            && let Some(mov) = bestmove
        {
            self.store_pv(pos.poskey, mov);
        }
        alpha
    }

    /// Lua `getbestmove()` at source depth 3.
    #[inline(never)]
    pub fn begin(
        &mut self,
        board: &Position,
        seed: u32,
        avoid: Option<(usize, usize)>,
        depth_limit: i8,
        repetitions: &[u32],
    ) {
        self.position = Some(board.clone_position());
        self.depth = 0;
        self.depth_limit = depth_limit;
        self.root_moves.clear();
        self.root_initialized = false;
        self.root_ply = board.history.len() as u16;
        self.avoid = avoid;
        self.repeated_positions.clear();
        for &key in repetitions {
            let _ = self.repeated_positions.push(key);
        }
        self.bestmove = None;
        self.leaf1 = 0;
        self.leaf2 = 0;
        self.rng.srand(seed);
    }

    #[inline(never)]
    fn depth_zero(&mut self, pos: &mut Position, mailbox: &Mailbox) -> bool {
        self.nodes_used = 0;
        let _ = self.alphabeta(pos, mailbox, 0, -32_767, 32_767);
        self.depth = 1;
        self.depth > self.depth_limit
    }

    #[inline(never)]
    fn initialize_root(&mut self, pos: &mut Position, mailbox: &Mailbox) {
        let mut root_moves = Vec::new();
        let side = pos.side;
        engine::getallmoves(pos, mailbox, &mut root_moves, side, false);
        engine::purgebadmoves(pos, mailbox, &mut root_moves);
        self.awardpv(&mut root_moves, pos.poskey);
        self.root_moves = root_moves;
        self.root_index = 0;
        self.root_alpha = -32_767;
        self.root_best = None;
        self.root_best_value = -32_767;
        self.root_initialized = true;
    }

    #[inline(never)]
    fn process_root_move(&mut self, pos: &mut Position, mailbox: &Mailbox) {
        let mut root_moves = core::mem::take(&mut self.root_moves);
        let root_len = root_moves.len();
        let mov = self.picknextmove(&mut root_moves, self.root_index);
        self.root_moves = root_moves;
        let avoid = self
            .avoid
            .filter(|_| pos.history.len() as u16 == self.root_ply);
        if !(root_len > 1 && avoid.is_some_and(|(from, to)| mov.from == from && mov.to == to)) {
            engine::makemove(pos, mov);
            let repeated = self.repeated_positions.contains(&pos.poskey);
            let value = if repeated {
                -MATE + 1
            } else {
                let value =
                    -self.alphabeta(pos, mailbox, self.depth - 1, -32_767, -self.root_alpha);
                engine::takemove(pos);
                value
            };
            if repeated {
                engine::takemove(pos);
            }
            if value > self.root_best_value {
                self.root_best_value = value;
                self.root_best = Some(mov);
            }
            if value > self.root_alpha {
                self.root_alpha = value;
            }
        }
        self.root_index += 1;
    }

    /// Runs one iterative-deepening pass. Returns true when search is done.
    #[inline(never)]
    pub fn step(&mut self, mailbox: &Mailbox) -> bool {
        self.deadline = Some(Instant::now() + SEARCH_SLICE);
        let Some(pos_ptr) = self.position.as_mut().map(|pos| pos as *mut Position) else {
            return true;
        };
        // Keep persistent position in its Option storage. Moving this ~6 KiB
        // value into a local inflated every poll's task-stack frame.
        let pos = unsafe {
            // SAFETY: position remains present until all uses finish below.
            &mut *pos_ptr
        };

        // Depth zero evaluates current position only. Root move expansion
        // starts at depth one, matching original iterative deepening.
        if self.depth == 0 {
            let done = self.depth_zero(pos, mailbox);
            if done {
                self.position = None;
            }
            return done;
        }

        self.nodes_used = 0;

        if !self.root_initialized {
            self.initialize_root(pos, mailbox);
        }

        while self.root_index < self.root_moves.len() && !self.budget_exhausted() {
            self.process_root_move(pos, mailbox);
        }

        if self.root_index < self.root_moves.len() {
            return false;
        }

        self.bestmove = self.root_best;
        if let Some(mov) = self.root_best {
            self.store_pv(pos.poskey, mov);
        }
        self.depth += 1;
        self.root_initialized = false;
        let done = self.depth > self.depth_limit;
        if done {
            self.position = None;
        }
        done
    }

    pub fn searching(&self) -> bool {
        self.position.is_some()
    }

    #[inline(never)]
    pub fn random_move(&mut self, board: &Position, mailbox: &Mailbox) -> Option<Move> {
        let pos = self.position.get_or_insert_with(|| board.clone());
        let mut moves = Vec::new();
        engine::getallmoves(pos, mailbox, &mut moves, board.side, false);
        engine::purgebadmoves(pos, mailbox, &mut moves);
        if moves.is_empty() {
            return None;
        }
        let result = moves
            .get(self.rng.random(moves.len() as u32) as usize)
            .copied();
        self.position = None;
        result
    }

    pub fn getbestmove(&mut self, board: &Position, mailbox: &Mailbox) -> Option<Move> {
        self.begin(board, board.poskey, None, 3, &[]);
        while !self.step(mailbox) {}
        self.bestmove
    }
}

impl Default for SearchState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starting_position_evaluates_neutral() {
        let mailbox = Mailbox::new();
        let mut pos = Position::new();
        engine::startboard_classic(&mut pos, &mailbox);
        assert_eq!(evalpos(&pos, &mailbox), 0);
    }

    #[test]
    fn search_returns_starting_move() {
        let mailbox = Mailbox::new();
        let mut pos = Position::new();
        engine::startboard_classic(&mut pos, &mailbox);
        let mov = SearchState::new().getbestmove(&pos, &mailbox);
        assert!(mov.is_some());
    }

    #[test]
    fn search_returns_move_after_one_played_move() {
        let mailbox = Mailbox::new();
        let mut pos = Position::new();
        engine::startboard_classic(&mut pos, &mailbox);
        let mut moves = Vec::new();
        let side = pos.side;
        engine::getallmoves(&mut pos, &mailbox, &mut moves, side, false);
        engine::purgebadmoves(&mut pos, &mailbox, &mut moves);
        engine::makemove(&mut pos, moves[0]);
        assert!(SearchState::new().getbestmove(&pos, &mailbox).is_some());
    }
}
