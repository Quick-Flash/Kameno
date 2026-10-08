/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! PICO-8 `init_eval`, `evalpos`, `getbestmove`, and alpha-beta functions.

use embassy_time::{Duration, Instant};
use heapless::Vec;
use supren_no_panic::no_panic;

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

#[no_panic]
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
#[no_panic]
pub fn evalpos(pos: &Position, mailbox: &Mailbox) -> i16 {
    if pos.piece(pos.king_w) != T_KING {
        return -MATE;
    }
    if pos.piece(pos.king_b) != T_KING {
        return MATE;
    }
    let mut score = 0;
    let mut white_queen = 0;
    let mut black_queen = 0;
    let mut white_minors = 0;
    let mut black_minors = 0;
    for x in 0..64 {
        let loc = mailbox.sq64(x);
        let piece = pos.piece(loc);
        if piece > 0 && piece != T_KING {
            let side = pos.color(loc);
            let mut value = PVALUES.get((piece - 1) as usize).copied().unwrap_or(0);
            let is_black = side != T_WHITE;
            if is_black {
                value += table(piece, false)
                    .get(mailbox.inv(x))
                    .copied()
                    .unwrap_or(0);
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
    let king_square = |end: bool, i: usize| table(T_KING, end).get(i).copied().unwrap_or(0);
    score +=
        PVALUES[(T_KING - 1) as usize] + king_square(end_white, mailbox.sq120(pos.king_w) as usize);
    score -= PVALUES[(T_KING - 1) as usize]
        + king_square(end_black, mailbox.inv(mailbox.sq120(pos.king_b) as usize));
    score
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PvEntry {
    key: u32,
    mov: Move,
}

// Expert is deepest supported difficulty. Classic game starts with 32 pieces;
// promotions preserve piece count, and each quiescence move captures one piece.
const MAX_SEARCH_DEPTH: i8 = 5;
const MAX_SEARCH_FRAMES: usize = MAX_SEARCH_DEPTH as usize + 32 + 1;

#[derive(Debug)]
struct SearchFrame {
    order: [u8; MAX_MOVES],
    best: Option<Move>,
    pending: Option<Move>,
    pv_move: Option<(u8, u8, i8)>,
    alpha: i16,
    beta: i16,
    oldalpha: i16,
    index: u16,
    len: u16,
    depth: i8,
    generation_cancastle: i8,
    started: bool,
}

impl SearchFrame {
    #[no_panic]
    fn new(depth: i8, alpha: i16, beta: i16) -> Self {
        Self {
            order: [0; MAX_MOVES],
            best: None,
            pending: None,
            pv_move: None,
            alpha,
            beta,
            oldalpha: alpha,
            index: 0,
            len: 0,
            depth,
            generation_cancastle: -1,
            started: false,
        }
    }
}

pub struct SearchState {
    frames: Vec<SearchFrame, MAX_SEARCH_FRAMES>,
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
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            frames: Vec::new(),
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

    #[no_panic]
    pub(super) unsafe fn init(destination: *mut Self) {
        // SAFETY: caller supplies aligned, uninitialized SearchState storage.
        unsafe {
            core::ptr::addr_of_mut!((*destination).frames).write(Vec::new());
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

    #[no_panic]
    fn addleaf(&mut self) {
        self.nodes_used = self.nodes_used.saturating_add(1);
        self.leaf1 += 1;
        if self.leaf1 >= 2000 {
            self.leaf2 += 1;
            self.leaf1 -= 2000;
        }
    }

    #[no_panic]
    fn budget_exhausted(&self) -> bool {
        self.nodes_used >= self.node_budget
            || (self.nodes_used & 7 == 0
                && self
                    .deadline
                    .is_some_and(|deadline| Instant::now() >= deadline))
    }

    #[cfg(test)]
    fn awardpv(&self, moves: &mut Vec<Move, MAX_MOVES>, key: u32) {
        if let Some(entry) = self.pv[(key as usize) % self.pv.len()]
            && entry.key == key
        {
            for mov in moves.iter_mut() {
                if mov.from() == entry.mov.from()
                    && mov.to() == entry.mov.to()
                    && mov.promo == entry.mov.promo
                {
                    mov.val = 32_000;
                }
            }
        }
    }

    #[no_panic]
    fn store_pv(&mut self, key: u32, mov: Move) {
        self.pv[(key as usize) % self.pv.len()] = Some(PvEntry { key, mov });
    }

    /// Lua `picknextmove()`.
    #[no_panic]
    fn picknextmove(rng: &mut Pico8Rng, moves: &mut Vec<Move, MAX_MOVES>, index: usize) -> Move {
        let mut best = index;
        for j in index..moves.len() {
            let (Some(candidate), Some(current)) = (moves.get(j), moves.get(best)) else {
                break;
            };
            if candidate.val > current.val || (candidate.val == current.val && rng.random(2) == 0) {
                best = j;
            }
        }
        if index < moves.len() && best < moves.len() {
            moves.swap(index, best);
        }
        moves.get(index).copied().unwrap_or_default()
    }

    // One move buffer serves every node. Frames retain permutations rather than
    // 256 full Move records; restoring a parent regenerates its original list.
    #[inline(never)]
    #[no_panic]
    fn alphabeta(
        &mut self,
        pos: &mut Position,
        mailbox: &Mailbox,
        depth: i8,
        alpha: i16,
        beta: i16,
    ) -> i16 {
        debug_assert!(depth <= MAX_SEARCH_DEPTH);
        self.frames.clear();
        let _ = self.frames.push(SearchFrame::new(depth, alpha, beta));
        let mut moves = Vec::new();
        let mut returned: Option<i16> = None;
        loop {
            let level = self.frames.len().saturating_sub(1);
            if let Some(child_value) = returned.take() {
                engine::takemove(pos);
                let Some(frame) = self.frames.get_mut(level) else {
                    return child_value;
                };
                let value = -child_value;
                if value > frame.alpha {
                    if value >= frame.beta {
                        let beta = frame.beta;
                        returned = Some(beta);
                        self.frames.pop();
                        if self.frames.is_empty() {
                            return beta;
                        }
                        continue;
                    }
                    frame.alpha = value;
                    frame.best = frame.pending;
                }
                // Child overwrote shared move buffer. Rebuild only if parent
                // still has work, using its original castling/PV snapshot.
                if frame.index < frame.len {
                    let cancastle = pos.cancastle;
                    // Source undo does not decrement ply. Regeneration is not
                    // another search visit; discard these filter-only counts.
                    let ply = pos.ply;
                    pos.ply = 0;
                    pos.cancastle = frame.generation_cancastle;
                    moves.clear();
                    engine::getallmoves(pos, mailbox, &mut moves, pos.side, frame.depth <= 0);
                    engine::purgebadmoves(pos, mailbox, &mut moves);
                    pos.cancastle = cancastle;
                    pos.ply = ply;
                    Self::award_saved_pv(&mut moves, frame.pv_move);
                    debug_assert_eq!(moves.len(), usize::from(frame.len));
                }
            }

            let Some(&SearchFrame {
                started,
                depth,
                beta,
                ..
            }) = self.frames.get(level)
            else {
                return 0;
            };
            if !started {
                let mut result = None;
                if depth >= 0 && self.budget_exhausted() {
                    result = Some(evalpos(pos, mailbox) * pos.side as i16);
                } else if depth >= 0 && pos.fiftymove >= 100 {
                    result = Some(0);
                } else if depth <= 0 {
                    let score = evalpos(pos, mailbox) * pos.side as i16;
                    self.addleaf();
                    if self.budget_exhausted() {
                        result = Some(score);
                    } else if score >= beta {
                        result = Some(beta);
                    } else if let Some(frame) = self.frames.get_mut(level) {
                        frame.alpha = frame.alpha.max(score);
                    }
                }
                if let Some(value) = result {
                    self.frames.pop();
                    if self.frames.is_empty() {
                        return value;
                    }
                    returned = Some(value);
                    continue;
                }
                let generation_cancastle = pos.cancastle;
                moves.clear();
                engine::getallmoves(pos, mailbox, &mut moves, pos.side, depth <= 0);
                engine::purgebadmoves(pos, mailbox, &mut moves);
                if depth > 0 && moves.is_empty() {
                    let value = if engine::ischeck(pos, pos.side) {
                        -MATE
                    } else {
                        0
                    };
                    self.frames.pop();
                    if self.frames.is_empty() {
                        return value;
                    }
                    returned = Some(value);
                    continue;
                }
                let pv_move = self.pv[(pos.poskey as usize) % self.pv.len()]
                    .filter(|entry| entry.key == pos.poskey)
                    .map(|entry| (entry.mov.from, entry.mov.to, entry.mov.promo));
                Self::award_saved_pv(&mut moves, pv_move);
                let Some(frame) = self.frames.get_mut(level) else {
                    return 0;
                };
                frame.started = true;
                frame.oldalpha = frame.alpha;
                frame.generation_cancastle = generation_cancastle;
                frame.pv_move = pv_move;
                frame.len = moves.len() as u16;
                for (index, slot) in frame.order.iter_mut().take(moves.len()).enumerate() {
                    *slot = index as u8;
                }
            }

            let Some(frame) = self.frames.get_mut(level) else {
                return 0;
            };
            if frame.index == frame.len {
                let value = frame.alpha;
                let best = frame.best.filter(|_| value != frame.oldalpha);
                if let Some(mov) = best {
                    self.store_pv(pos.poskey, mov);
                }
                self.frames.pop();
                if self.frames.is_empty() {
                    return value;
                }
                returned = Some(value);
                continue;
            }
            let index = usize::from(frame.index);
            let mut best = index;
            let value_at = |order: &[u8], i: usize| {
                order
                    .get(i)
                    .and_then(|&m| moves.get(usize::from(m)))
                    .map(|m| m.val)
            };
            for j in index..usize::from(frame.len) {
                let (Some(candidate), Some(current)) =
                    (value_at(&frame.order, j), value_at(&frame.order, best))
                else {
                    break;
                };
                if candidate > current || (candidate == current && self.rng.random(2) == 0) {
                    best = j;
                }
            }
            if index < frame.order.len() && best < frame.order.len() {
                frame.order.swap(index, best);
            }
            let Some(&mov) = frame
                .order
                .get(index)
                .and_then(|&m| moves.get(usize::from(m)))
            else {
                return frame.alpha;
            };
            frame.index += 1;
            if frame.depth > 0
                && frame.len > 1
                && pos.history.len() as u16 == self.root_ply
                && self
                    .avoid
                    .is_some_and(|(from, to)| mov.from() == from && mov.to() == to)
            {
                continue;
            }
            frame.pending = Some(mov);
            // Negative depth marks quiescence descendants: unlike alpha-beta
            // entry, they must add a leaf before testing budget/fifty-move rules.
            let child = SearchFrame::new(frame.depth - 1, -frame.beta, -frame.alpha);
            engine::makemove(pos, mov);
            if self.frames.push(child).is_err() {
                // Deeper than the frame stack (a legal game never gets
                // here): score the child as a leaf instead.
                debug_assert!(false, "chess search exceeds legal-game depth bound");
                returned = Some(evalpos(pos, mailbox) * pos.side as i16);
            }
        }
    }

    #[no_panic]
    fn award_saved_pv(moves: &mut Vec<Move, MAX_MOVES>, pv_move: Option<(u8, u8, i8)>) {
        if let Some((from, to, promo)) = pv_move {
            for mov in moves.iter_mut() {
                if mov.from == from && mov.to == to && mov.promo == promo {
                    mov.val = 32_000;
                }
            }
        }
    }

    #[cfg(test)]
    fn quiescence_reference(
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
            let mov = Self::picknextmove(&mut self.rng, &mut moves, i);
            engine::makemove(pos, mov);
            let value = -self.quiescence_reference(pos, mailbox, -beta, -alpha);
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

    #[cfg(test)]
    fn alphabeta_reference(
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
            return self.quiescence_reference(pos, mailbox, alpha, beta);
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
            let mov = Self::picknextmove(&mut self.rng, &mut moves, i);
            if moves.len() > 1
                && avoid.is_some_and(|(from, to)| mov.from() == from && mov.to() == to)
            {
                continue;
            }
            engine::makemove(pos, mov);
            let value = -self.alphabeta_reference(pos, mailbox, depth - 1, -beta, -alpha);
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
    #[no_panic]
    pub fn begin(
        &mut self,
        board: &Position,
        seed: u32,
        avoid: Option<(usize, usize)>,
        depth_limit: i8,
        repetitions: &[u32],
    ) {
        assert!(depth_limit <= MAX_SEARCH_DEPTH);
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
    #[no_panic]
    fn depth_zero(&mut self, pos: &mut Position, mailbox: &Mailbox) -> bool {
        self.nodes_used = 0;
        let _ = self.alphabeta(pos, mailbox, 0, -32_767, 32_767);
        self.depth = 1;
        self.depth > self.depth_limit
    }

    #[inline(never)]
    #[no_panic]
    fn initialize_root(&mut self, pos: &mut Position, mailbox: &Mailbox) {
        self.root_moves.clear();
        engine::getallmoves(pos, mailbox, &mut self.root_moves, pos.side, false);
        engine::purgebadmoves(pos, mailbox, &mut self.root_moves);
        let pv_move = self.pv[(pos.poskey as usize) % self.pv.len()]
            .filter(|entry| entry.key == pos.poskey)
            .map(|entry| (entry.mov.from, entry.mov.to, entry.mov.promo));
        Self::award_saved_pv(&mut self.root_moves, pv_move);
        self.root_index = 0;
        self.root_alpha = -32_767;
        self.root_best = None;
        self.root_best_value = -32_767;
        self.root_initialized = true;
    }

    #[inline(never)]
    #[no_panic]
    fn process_root_move(&mut self, pos: &mut Position, mailbox: &Mailbox) {
        let root_len = self.root_moves.len();
        let mov = Self::picknextmove(&mut self.rng, &mut self.root_moves, self.root_index);
        let avoid = self
            .avoid
            .filter(|_| pos.history.len() as u16 == self.root_ply);
        if !(root_len > 1 && avoid.is_some_and(|(from, to)| mov.from() == from && mov.to() == to)) {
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
    #[no_panic]
    pub fn step(&mut self, mailbox: &Mailbox) -> bool {
        self.deadline = Instant::now().checked_add(SEARCH_SLICE);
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

    #[no_panic]
    pub fn searching(&self) -> bool {
        self.position.is_some()
    }

    #[inline(never)]
    #[no_panic]
    pub fn random_move(&mut self, board: &Position, mailbox: &Mailbox) -> Option<Move> {
        let pos = self.position.get_or_insert_with(|| board.clone());
        self.root_moves.clear();
        engine::getallmoves(pos, mailbox, &mut self.root_moves, board.side, false);
        engine::purgebadmoves(pos, mailbox, &mut self.root_moves);
        if self.root_moves.is_empty() {
            return None;
        }
        let result = self
            .root_moves
            .get(self.rng.random(self.root_moves.len() as u32) as usize)
            .copied();
        self.position = None;
        result
    }

    #[no_panic]
    pub fn getbestmove(&mut self, board: &Position, mailbox: &Mailbox) -> Option<Move> {
        self.begin(board, board.poskey, None, 3, &[]);
        while !self.step(mailbox) {}
        self.bestmove
    }
}

impl Default for SearchState {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_same_position(actual: &Position, expected: &Position) {
        assert_eq!(actual.piece120, expected.piece120);
        assert_eq!(actual.color120, expected.color120);
        assert_eq!(actual.history, expected.history);
        assert_eq!(actual.king_w, expected.king_w);
        assert_eq!(actual.king_b, expected.king_b);
        assert_eq!(actual.enpas, expected.enpas);
        assert_eq!(actual.castleperm, expected.castleperm);
        assert_eq!(actual.cancastle, expected.cancastle);
        assert_eq!(actual.fiftymove, expected.fiftymove);
        assert_eq!(actual.ply, expected.ply);
        assert_eq!(actual.poskey, expected.poskey);
        assert_eq!(actual.side, expected.side);
    }

    fn compare_recursive_search(board: &Position, mailbox: &Mailbox) {
        for depth in 0..=MAX_SEARCH_DEPTH {
            for budget in [0, 1, 8, 64, 512] {
                for (alpha, beta) in [(-32_767, 32_767), (-1, 1), (499, 500)] {
                    let mut actual = SearchState::new();
                    let mut expected = SearchState::new();
                    actual.node_budget = budget;
                    expected.node_budget = budget;
                    actual.root_ply = board.history.len() as u16;
                    expected.root_ply = actual.root_ply;
                    actual.rng.srand(19);
                    expected.rng.srand(19);
                    let mut candidates = Vec::new();
                    let mut source = board.clone();
                    engine::getallmoves(&mut source, mailbox, &mut candidates, board.side, false);
                    engine::purgebadmoves(&mut source, mailbox, &mut candidates);
                    if let Some(&mov) = candidates.first() {
                        actual.store_pv(board.poskey, mov);
                        expected.store_pv(board.poskey, mov);
                        actual.avoid = Some((mov.from(), mov.to()));
                        expected.avoid = actual.avoid;
                    }
                    let mut actual_board = board.clone();
                    let mut expected_board = board.clone();
                    assert_eq!(
                        actual.alphabeta(&mut actual_board, mailbox, depth, alpha, beta),
                        expected.alphabeta_reference(
                            &mut expected_board,
                            mailbox,
                            depth,
                            alpha,
                            beta
                        ),
                        "depth={depth} budget={budget} window={alpha},{beta}",
                    );
                    assert_same_position(&actual_board, &expected_board);
                    assert_eq!(actual.pv, expected.pv);
                    assert_eq!(actual.nodes_used, expected.nodes_used);
                    assert_eq!(
                        (actual.leaf1, actual.leaf2),
                        (expected.leaf1, expected.leaf2)
                    );
                    for _ in 0..16 {
                        assert_eq!(actual.rng.random(u32::MAX), expected.rng.random(u32::MAX));
                    }
                    assert!(actual.frames.is_empty());
                }
            }
        }
    }

    #[test]
    fn iterative_search_matches_recursive_scores_rng_pv_and_undo() {
        let mailbox = Mailbox::new();
        let mut board = Position::new();
        engine::startboard_classic(&mut board, &mailbox);
        let mut rng = Pico8Rng::new();
        rng.srand(47);
        for ply in 0..=80 {
            if [0, 12, 24, 48, 80].contains(&ply) {
                compare_recursive_search(&board, &mailbox);
            }
            let mut moves = Vec::new();
            let side = board.side;
            engine::getallmoves(&mut board, &mailbox, &mut moves, side, false);
            engine::purgebadmoves(&mut board, &mailbox, &mut moves);
            if moves.is_empty() {
                break;
            }
            engine::makemove(&mut board, moves[rng.random(moves.len() as u32) as usize]);
        }
    }

    #[test]
    fn iterative_capture_search_matches_recursive_promotions_and_fifty_move_rules() {
        let mailbox = Mailbox::new();
        let mut board = Position::new();
        for (square, piece, side) in [
            (91, T_KING, T_WHITE),
            (28, T_KING, -T_WHITE),
            (33, T_PAWN, T_WHITE),
            (24, T_ROOK, -T_WHITE),
            (43, T_QUEEN, -T_WHITE),
            (44, T_ROOK, T_WHITE),
            (53, T_ROOK, T_WHITE),
            (54, T_BISHOP, -T_WHITE),
            (63, T_QUEEN, -T_WHITE),
            (64, T_BISHOP, T_WHITE),
        ] {
            board.set_piece(square, piece);
            board.set_color(square, side);
        }
        board.king_w = 91;
        board.king_b = 28;
        board.castleperm = 0;
        compare_recursive_search(&board, &mailbox);
        board.fiftymove = 100;
        compare_recursive_search(&board, &mailbox);
    }

    #[test]
    fn random_move_reuses_resident_buffer_without_changing_sequence() {
        let mailbox = Mailbox::new();
        let mut board = Position::new();
        engine::startboard_classic(&mut board, &mailbox);
        let mut search = SearchState::new();
        let mut rng = search.rng;
        for _ in 0..64 {
            let mut position = board.clone();
            let mut moves = Vec::new();
            engine::getallmoves(&mut position, &mailbox, &mut moves, board.side, false);
            engine::purgebadmoves(&mut position, &mailbox, &mut moves);
            let expected = moves[rng.random(moves.len() as u32) as usize];
            assert_eq!(search.random_move(&board, &mailbox), Some(expected));
            assert!(!search.searching());
        }
        search.begin(&board, board.poskey, None, 2, &[]);
        while !search.step(&mailbox) {}
        assert!(search.bestmove.is_some());
    }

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
