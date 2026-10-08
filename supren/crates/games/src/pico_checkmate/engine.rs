/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! PICO-8 `pico checkmate.p8` functions `newpos` through `purgebadmoves`.

use heapless::Vec;
use supren_no_panic::no_panic;

use crate::pico8::math::Pico8Rng;

pub const T_OFFBOARD: i8 = -2;
pub const T_EMPTY: i8 = 0;
pub const T_WHITE: i8 = 1;
pub const T_BLACK: i8 = -1;
pub const T_PAWN: i8 = 1;
pub const T_KNIGHT: i8 = 2;
pub const T_BISHOP: i8 = 3;
pub const T_ROOK: i8 = 4;
pub const T_QUEEN: i8 = 5;
pub const T_KING: i8 = 6;

pub const WKCP: i8 = 0b0001;
pub const WQCP: i8 = 0b0010;
pub const BKCP: i8 = 0b0100;
pub const BQCP: i8 = 0b1000;

pub const MAX_MOVES: usize = 256;
pub const MAX_HISTORY: usize = 256;
const HASH_KEY_COUNT: usize = 12 * 119 + 1;
// Identical seed for every position; immutable table belongs in flash.
static PIECE_KEYS: [u32; HASH_KEY_COUNT] = genkeys();

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Move {
    pub from: u8,
    pub to: u8,
    pub prevenpas: i16,
    pub cap: bool,
    pub enpas: bool,
    /// `-1` means no castle, otherwise one of WKCP/WQCP/BKCP/BQCP.
    pub castle: i8,
    pub cappiece: i8,
    pub prevcastleperm: i8,
    pub prevcancastle: i8,
    pub promo: i8,
    pub prevfifty: u16,
    pub val: i16,
}

impl Move {
    #[no_panic]
    pub fn from(&self) -> usize {
        usize::from(self.from)
    }
    #[no_panic]
    pub fn to(&self) -> usize {
        usize::from(self.to)
    }
}

#[derive(Clone)]
pub struct Mailbox {
    pub mailbox64: [usize; 64],
    pub inv64: [usize; 64],
    pub mailbox120: [i8; 120],
    pub mailbox120x: [i8; 120],
    pub mailbox120y: [i8; 120],
}

impl Mailbox {
    #[no_panic]
    pub fn new() -> Self {
        let mut out = Self {
            mailbox64: [0; 64],
            inv64: [0; 64],
            mailbox120: [-1; 120],
            mailbox120x: [-1; 120],
            mailbox120y: [-1; 120],
        };
        for x in 0..8 {
            for y in 0..8 {
                let k = x + y * 8;
                let mb = 21 + 10 * y + x;
                out.mailbox64[k] = mb;
                out.inv64[k] = x + (7 - y) * 8;
                out.mailbox120x[mb] = x as i8;
                out.mailbox120y[mb] = y as i8;
                out.mailbox120[mb] = k as i8;
            }
        }
        out
    }

    /// 120-board square of 64-board index `i` (an off-board square outside 0..64).
    #[inline]
    #[no_panic]
    pub fn sq64(&self, i: usize) -> usize {
        self.mailbox64.get(i).copied().unwrap_or(0)
    }

    /// 64-board index of 120-board square `loc`, or -1 off the board.
    #[inline]
    #[no_panic]
    pub fn sq120(&self, loc: usize) -> i8 {
        self.mailbox120.get(loc).copied().unwrap_or(-1)
    }

    /// File of 120-board square `loc`, or -1 off the board.
    #[inline]
    #[no_panic]
    pub fn x120(&self, loc: usize) -> i8 {
        self.mailbox120x.get(loc).copied().unwrap_or(-1)
    }

    /// Rank of 120-board square `loc`, or -1 off the board.
    #[inline]
    #[no_panic]
    pub fn y120(&self, loc: usize) -> i8 {
        self.mailbox120y.get(loc).copied().unwrap_or(-1)
    }

    /// `inv64[i]` (0 outside 0..64).
    #[inline]
    #[no_panic]
    pub fn inv(&self, i: usize) -> usize {
        self.inv64.get(i).copied().unwrap_or(0)
    }
}

impl Default for Mailbox {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone)]
pub struct Position {
    pub king_w: usize,
    pub king_b: usize,
    pub piece120: [i8; 120],
    pub color120: [i8; 120],
    pub enpas: i16,
    pub castleperm: i8,
    pub cancastle: i8,
    pub fiftymove: u16,
    pub ply: u16,
    pub poskey: u32,
    pub side: i8,
    pub history: Vec<Move, MAX_HISTORY>,
}

impl Position {
    /// Piece on 120-board square `loc` (off-board outside the array).
    #[inline]
    #[no_panic]
    pub fn piece(&self, loc: usize) -> i8 {
        self.piece120.get(loc).copied().unwrap_or(T_OFFBOARD)
    }

    /// Color on 120-board square `loc` (off-board outside the array).
    #[inline]
    #[no_panic]
    pub fn color(&self, loc: usize) -> i8 {
        self.color120.get(loc).copied().unwrap_or(T_OFFBOARD)
    }

    #[inline]
    #[no_panic]
    pub fn set_piece(&mut self, loc: usize, piece: i8) {
        if let Some(slot) = self.piece120.get_mut(loc) {
            *slot = piece;
        }
    }

    #[inline]
    #[no_panic]
    pub fn set_color(&mut self, loc: usize, color: i8) {
        if let Some(slot) = self.color120.get_mut(loc) {
            *slot = color;
        }
    }

    /// Lua `newpos()`.
    #[no_panic]
    pub fn new() -> Self {
        let mut pos = Self {
            king_w: 0,
            king_b: 0,
            piece120: [T_OFFBOARD; 120],
            color120: [T_OFFBOARD; 120],
            enpas: -1,
            castleperm: WKCP | WQCP | BKCP | BQCP,
            cancastle: -1,
            fiftymove: 0,
            ply: 0,
            poskey: 0,
            side: T_WHITE,
            history: Vec::new(),
        };
        let mailbox = Mailbox::new();
        for &loc in &mailbox.mailbox64 {
            pos.set_piece(loc, T_EMPTY);
            pos.set_color(loc, T_EMPTY);
        }
        pos
    }

    #[no_panic]
    pub(super) unsafe fn init(destination: *mut Self) {
        // SAFETY: caller supplies aligned, uninitialized Position storage.
        // Every field is written before return; no field owns Drop resources.
        unsafe {
            core::ptr::addr_of_mut!((*destination).king_w).write(0);
            core::ptr::addr_of_mut!((*destination).king_b).write(0);
            core::ptr::addr_of_mut!((*destination).piece120).write([T_OFFBOARD; 120]);
            core::ptr::addr_of_mut!((*destination).color120).write([T_OFFBOARD; 120]);
            core::ptr::addr_of_mut!((*destination).enpas).write(-1);
            core::ptr::addr_of_mut!((*destination).castleperm).write(WKCP | WQCP | BKCP | BQCP);
            core::ptr::addr_of_mut!((*destination).cancastle).write(-1);
            core::ptr::addr_of_mut!((*destination).fiftymove).write(0);
            core::ptr::addr_of_mut!((*destination).ply).write(0);
            core::ptr::addr_of_mut!((*destination).poskey).write(0);
            core::ptr::addr_of_mut!((*destination).side).write(T_WHITE);
            core::ptr::addr_of_mut!((*destination).history).write(Vec::new());
            let mailbox = Mailbox::new();
            for &loc in &mailbox.mailbox64 {
                (*destination).set_piece(loc, T_EMPTY);
                (*destination).set_color(loc, T_EMPTY);
            }
        }
    }

    /// Reset existing storage without constructing a second full Position on
    /// the caller's stack.
    #[inline(never)]
    #[no_panic]
    pub fn reset(&mut self) {
        self.king_w = 0;
        self.king_b = 0;
        self.piece120 = [T_OFFBOARD; 120];
        self.color120 = [T_OFFBOARD; 120];
        self.enpas = -1;
        self.castleperm = WKCP | WQCP | BKCP | BQCP;
        self.cancastle = -1;
        self.fiftymove = 0;
        self.ply = 0;
        self.poskey = 0;
        self.side = T_WHITE;
        self.history.clear();
        let mailbox = Mailbox::new();
        for &loc in &mailbox.mailbox64 {
            self.set_piece(loc, T_EMPTY);
            self.set_color(loc, T_EMPTY);
        }
    }

    /// Lua `clonepos()`.
    #[no_panic]
    pub fn clone_position(&self) -> Self {
        self.clone()
    }
}

impl Default for Position {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

/// Lua `startboard_classic()`.
#[inline(never)]
#[no_panic]
pub fn startboard_classic(pos: &mut Position, mailbox: &Mailbox) {
    let backrow = [
        T_ROOK, T_KNIGHT, T_BISHOP, T_QUEEN, T_KING, T_BISHOP, T_KNIGHT, T_ROOK,
    ];
    for (i, &piece) in backrow.iter().enumerate() {
        restorepiece(pos, mailbox.sq64(i + 8), T_PAWN, T_BLACK);
        restorepiece(pos, mailbox.sq64(i + 48), T_PAWN, T_WHITE);
        restorepiece(pos, mailbox.sq64(i), piece, T_BLACK);
        restorepiece(pos, mailbox.sq64(i + 56), piece, T_WHITE);
    }
    pos.side = T_WHITE;
}

#[no_panic]
const fn genkeys() -> [u32; HASH_KEY_COUNT] {
    let mut keys = [0; HASH_KEY_COUNT];
    let mut rng = Pico8Rng::new();
    rng.srand(1);
    let mut index = 1;
    while index < HASH_KEY_COUNT {
        keys[index] = rng.random(u32::MAX);
        index += 1;
    }
    keys
}

#[no_panic]
fn add_hash(pos: &mut Position, piece: i8, side: i8, loc: usize) {
    let piece_index = if side == T_BLACK { piece + 6 } else { piece };
    pos.poskey ^= PIECE_KEYS
        .get(piece_index as usize * loc)
        .copied()
        .unwrap_or(0);
}

#[no_panic]
fn restorepiece(pos: &mut Position, loc120: usize, piece: i8, side: i8) {
    add_hash(pos, piece, side, loc120);
    pos.set_piece(loc120, piece);
    pos.set_color(loc120, side);
    if piece == T_KING {
        if side == T_WHITE {
            pos.king_w = loc120;
        } else {
            pos.king_b = loc120;
        }
    }
}

#[no_panic]
fn clearpiece(pos: &mut Position, loc120: usize) {
    if pos.piece(loc120) != T_EMPTY {
        add_hash(pos, pos.piece(loc120), pos.color(loc120), loc120);
        pos.set_piece(loc120, T_EMPTY);
        pos.set_color(loc120, T_EMPTY);
    }
}

#[no_panic]
fn movepiece(pos: &mut Position, from: usize, to: usize) {
    let piece = pos.piece(from);
    let side = pos.color(from);
    add_hash(pos, piece, side, from);
    add_hash(pos, piece, side, to);
    pos.set_piece(to, piece);
    pos.set_color(to, side);
    pos.set_piece(from, T_EMPTY);
    pos.set_color(from, T_EMPTY);
    if piece == T_KING {
        if side == T_WHITE {
            pos.king_w = to;
        } else {
            pos.king_b = to;
        }
    }
}

#[no_panic]
fn genmove(
    list: &mut Vec<Move, MAX_MOVES>,
    from: usize,
    to: usize,
    kind: i8,
    pos: &Position,
    promo: i8,
) {
    let (Ok(from_byte), Ok(to_byte)) = (u8::try_from(from), u8::try_from(to)) else {
        return;
    };
    let piece = pos.piece(from);
    let side = pos.color(from);
    let mut mov = Move {
        from: from_byte,
        to: to_byte,
        prevenpas: pos.enpas,
        cap: false,
        enpas: false,
        castle: -1,
        cappiece: T_EMPTY,
        prevcastleperm: pos.castleperm,
        prevcancastle: pos.cancastle,
        promo,
        prevfifty: pos.fiftymove,
        val: 0,
    };
    match kind {
        1 => {
            mov.cap = true;
            mov.cappiece = pos.piece(to);
        }
        2 => {
            mov.cap = true;
            mov.enpas = true;
            mov.cappiece = T_PAWN;
        }
        3 => mov.castle = if side == T_WHITE { WKCP } else { BKCP },
        4 => mov.castle = if side == T_WHITE { WQCP } else { BQCP },
        _ => {}
    }
    if mov.cap {
        mov.val = 1000 + mvvlva(piece, mov.cappiece);
    }
    if mov.castle != -1 {
        mov.val += 90;
    }
    if mov.promo == T_QUEEN {
        mov.val += 900;
    }
    let _ = list.push(mov);
}

#[no_panic]
fn mvvlva(attacker: i8, victim: i8) -> i16 {
    const VALUES: [i16; 6] = [100, 200, 300, 400, 500, 600];
    let value = |piece: i8| {
        VALUES
            .get(piece.saturating_sub(1) as usize)
            .copied()
            .unwrap_or(0)
    };
    value(victim) + 6 - value(attacker) / 100
}

// Only called on a pawn promotion, but without a real call boundary
// inlines unconditionally into `piecemoves`. See docs/stack-budget.md.
#[inline(never)]
#[no_panic]
fn addpromos(list: &mut Vec<Move, MAX_MOVES>, from: usize, to: usize, kind: i8, pos: &Position) {
    for promo in [T_QUEEN, T_ROOK, T_BISHOP, T_KNIGHT] {
        genmove(list, from, to, kind, pos, promo);
    }
}

/// Lua `piecemoves()`.
#[inline(never)]
#[no_panic]
pub fn piecemoves(
    pos: &mut Position,
    mailbox: &Mailbox,
    loc120: usize,
    list: &mut Vec<Move, MAX_MOVES>,
    attacks_only: bool,
) {
    let piece = pos.piece(loc120);
    let side = pos.color(loc120);
    if piece == T_EMPTY || piece == T_OFFBOARD {
        return;
    }
    let offsets: &[i32] = match piece {
        T_KNIGHT => &[-21, -19, -12, -8, 8, 12, 19, 21],
        T_BISHOP => &[-11, -9, 9, 11],
        T_ROOK => &[-10, -1, 1, 10],
        T_QUEEN | T_KING => &[-11, -10, -9, -1, 1, 9, 10, 11],
        _ => &[],
    };
    let one_move = piece == T_KNIGHT || piece == T_KING;
    if piece != T_PAWN {
        for &offset in offsets {
            let mut next = loc120 as i32;
            loop {
                next += offset;
                let n = next as usize;
                let color = pos.color(n);
                if color == T_EMPTY && !attacks_only {
                    genmove(list, loc120, n, 0, pos, T_EMPTY);
                } else if color == -side {
                    genmove(list, loc120, n, 1, pos, T_EMPTY);
                }
                if color != T_EMPTY || one_move {
                    break;
                }
            }
        }
        if piece == T_KING && !attacks_only {
            if pos.cancastle == -1 {
                checkcastle(pos);
            }
            let castle = pos.cancastle;
            if side == T_WHITE {
                if castle & WKCP == WKCP {
                    genmove(list, loc120, 97, 3, pos, T_EMPTY);
                }
                if castle & WQCP == WQCP {
                    genmove(list, loc120, 93, 4, pos, T_EMPTY);
                }
            } else {
                if castle & BKCP == BKCP {
                    genmove(list, loc120, 27, 3, pos, T_EMPTY);
                }
                if castle & BQCP == BQCP {
                    genmove(list, loc120, 23, 4, pos, T_EMPTY);
                }
            }
        }
        return;
    }

    let (n, n2, first, promo) = if side == T_WHITE {
        let n = loc120 - 10;
        (n, n - 10, mailbox.y120(loc120) == 6, mailbox.y120(n) == 0)
    } else {
        let n = loc120 + 10;
        (n, n + 10, mailbox.y120(loc120) == 1, mailbox.y120(n) == 7)
    };
    if pos.color(n) == T_EMPTY && !attacks_only {
        if promo {
            addpromos(list, loc120, n, 0, pos);
        } else {
            genmove(list, loc120, n, 0, pos, T_EMPTY);
        }
        if first && pos.color(n2) == T_EMPTY {
            genmove(list, loc120, n2, 0, pos, T_EMPTY);
        }
    }
    for capture in [n - 1, n + 1] {
        if pos.color(capture) == -side {
            if promo {
                addpromos(list, loc120, capture, 1, pos);
            } else {
                genmove(list, loc120, capture, 1, pos, T_EMPTY);
            }
        } else if capture as i16 == pos.enpas && !attacks_only {
            genmove(list, loc120, capture, 2, pos, T_EMPTY);
        }
    }
}

// Only called for a king piece with `cancastle == -1`, but without a real
// call boundary inlines unconditionally into `piecemoves`. See
// docs/stack-budget.md.
#[inline(never)]
#[no_panic]
fn checkcastle(pos: &mut Position) {
    let rights = [WKCP, WQCP, BKCP, BQCP];
    let masks = [0b1110, 0b1101, 0b1011, 0b0111];
    let free: [&[usize]; 4] = [&[96, 97], &[92, 93, 94], &[26, 27], &[22, 23, 24]];
    let attack: [&[usize]; 4] = [&[95, 96, 97], &[95, 93, 94], &[25, 26, 27], &[25, 23, 24]];
    let mut result = pos.castleperm;
    for i in 0..4 {
        if result & rights[i] == rights[i] && free[i].iter().any(|&loc| pos.piece(loc) != T_EMPTY) {
            result &= masks[i];
        }
    }
    pos.cancastle = result;
    // Attack checks use mailbox offsets and need no cart data.
    for i in 0..4 {
        if result & rights[i] == rights[i] {
            let attacker = if i < 2 { T_BLACK } else { T_WHITE };
            if attack[i].iter().any(|&loc| isattacked(pos, loc, attacker)) {
                result &= masks[i];
            }
        }
    }
    pos.cancastle = result;
}

#[no_panic]
pub fn makemove(pos: &mut Position, mov: Move) {
    let side = pos.color(mov.from());
    let piece = pos.piece(mov.from());
    if piece == T_PAWN && !mov.enpas && !mov.cap {
        let distance = mov.to() as i32 - mov.from() as i32;
        pos.enpas = if side == T_WHITE && distance == -20 {
            (mov.from() - 10) as i16
        } else if side == T_BLACK && distance == 20 {
            (mov.from() + 10) as i16
        } else {
            -1
        };
    } else {
        pos.enpas = -1;
    }
    if mov.cap {
        if mov.enpas {
            clearpiece(
                pos,
                if side == T_WHITE {
                    mov.to() + 10
                } else {
                    mov.to() - 10
                },
            );
        } else {
            clearpiece(pos, mov.to());
        }
    }
    match mov.castle {
        x if x == WKCP => movepiece(pos, 98, 96),
        x if x == WQCP => movepiece(pos, 91, 94),
        x if x == BKCP => movepiece(pos, 28, 26),
        x if x == BQCP => movepiece(pos, 21, 24),
        _ => {}
    }
    if piece == T_KING {
        pos.castleperm &= if side == T_WHITE { 0b1100 } else { 0b0011 };
    }
    for (rook, mask) in [(98, 0b1110), (91, 0b1101), (28, 0b1011), (21, 0b0111)] {
        if mov.from() == rook || mov.to() == rook {
            pos.castleperm &= mask;
        }
    }
    pos.cancastle = -1;
    movepiece(pos, mov.from(), mov.to());
    if mov.promo != T_EMPTY {
        clearpiece(pos, mov.to());
        restorepiece(pos, mov.to(), mov.promo, side);
    }
    pos.ply += 1;
    pos.fiftymove += 1;
    if mov.cap || piece == T_PAWN {
        pos.fiftymove = 0;
    }
    let _ = pos.history.push(mov);
    pos.side = -pos.side;
}

#[no_panic]
pub fn takemove(pos: &mut Position) {
    let Some(mov) = pos.history.pop() else {
        return;
    };
    pos.enpas = mov.prevenpas;
    let side = pos.color(mov.to());
    if mov.promo != T_EMPTY {
        clearpiece(pos, mov.to());
        restorepiece(pos, mov.to(), T_PAWN, side);
    }
    movepiece(pos, mov.to(), mov.from());
    if mov.cap {
        if mov.enpas {
            if pos.color(mov.from()) == T_WHITE {
                restorepiece(pos, mov.to() + 10, T_PAWN, T_BLACK);
            } else {
                restorepiece(pos, mov.to() - 10, T_PAWN, T_WHITE);
            }
        } else {
            restorepiece(pos, mov.to(), mov.cappiece, -pos.color(mov.from()));
        }
    }
    match mov.castle {
        x if x == WKCP => movepiece(pos, 96, 98),
        x if x == WQCP => movepiece(pos, 94, 91),
        x if x == BKCP => movepiece(pos, 26, 28),
        x if x == BQCP => movepiece(pos, 24, 21),
        _ => {}
    }
    pos.castleperm = mov.prevcastleperm;
    pos.cancastle = mov.prevcancastle;
    pos.fiftymove = mov.prevfifty;
    pos.side = -pos.side;
}

#[no_panic]
pub fn getallmoves(
    pos: &mut Position,
    mailbox: &Mailbox,
    moves: &mut Vec<Move, MAX_MOVES>,
    side: i8,
    attacks_only: bool,
) {
    for loc in 21..=98 {
        if pos.piece(loc) > 0 && pos.color(loc) == side {
            piecemoves(pos, mailbox, loc, moves, attacks_only);
        }
    }
}

#[no_panic]
pub fn ischeck(pos: &Position, side: i8) -> bool {
    isattacked(
        pos,
        if side == T_WHITE {
            pos.king_w
        } else {
            pos.king_b
        },
        -side,
    )
}

#[no_panic]
pub fn isattacked(pos: &Position, loc: usize, side: i8) -> bool {
    let (pawn1, pawn2) = if side == T_WHITE {
        (loc + 11, loc + 9)
    } else {
        (loc - 11, loc - 9)
    };
    if (pos.color(pawn1) == side && pos.piece(pawn1) == T_PAWN)
        || (pos.color(pawn2) == side && pos.piece(pawn2) == T_PAWN)
    {
        return true;
    }
    find_attacker(pos, loc, side, T_ROOK)
        || find_attacker(pos, loc, side, T_BISHOP)
        || find_attacker(pos, loc, side, T_KNIGHT)
        || find_attacker(pos, loc, side, T_KING)
}

#[no_panic]
fn find_attacker(pos: &Position, loc: usize, side: i8, piece: i8) -> bool {
    let offsets: &[i32] = match piece {
        T_KNIGHT => &[-21, -19, -12, -8, 8, 12, 19, 21],
        T_BISHOP => &[-11, -9, 9, 11],
        T_ROOK => &[-10, -1, 1, 10],
        T_KING => &[-11, -10, -9, -1, 1, 9, 10, 11],
        _ => &[],
    };
    let one_move = piece == T_KNIGHT || piece == T_KING;
    for &offset in offsets {
        let mut n = loc as i32;
        loop {
            n += offset;
            let pce = pos.piece(n as usize);
            let col = pos.color(n as usize);
            if col == side && (pce == piece || (pce == T_QUEEN && !one_move)) {
                return true;
            }
            if col != T_EMPTY || one_move {
                break;
            }
        }
    }
    false
}

#[no_panic]
pub fn ismate(pos: &mut Position, mailbox: &Mailbox) -> bool {
    let mut moves = Vec::new();
    getallmoves(pos, mailbox, &mut moves, pos.side, false);
    for mov in moves {
        makemove(pos, mov);
        let illegal = ischeck(pos, -pos.side);
        takemove(pos);
        if !illegal {
            return false;
        }
    }
    true
}

#[inline(never)]
#[no_panic]
pub fn purgebadmoves(pos: &mut Position, _mailbox: &Mailbox, moves: &mut Vec<Move, MAX_MOVES>) {
    // Stable in-place filter preserves source order without second 4 KiB list.
    let mut kept = 0;
    for index in 0..moves.len() {
        let Some(&mov) = moves.get(index) else {
            break;
        };
        makemove(pos, mov);
        let illegal = ischeck(pos, -pos.side);
        takemove(pos);
        if !illegal {
            // `kept <= index`, so this only ever moves entries forward.
            if let Some(slot) = moves.get_mut(kept) {
                *slot = mov;
            }
            kept += 1;
        }
    }
    moves.truncate(kept);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn starting_position() -> (Position, Mailbox) {
        let mailbox = Mailbox::new();
        let mut pos = Position::new();
        startboard_classic(&mut pos, &mailbox);
        (pos, mailbox)
    }

    #[test]
    fn flash_hash_keys_match_original_runtime_sequence() {
        let mut rng = Pico8Rng::new();
        rng.srand(1);
        assert_eq!(PIECE_KEYS[0], 0);
        for &key in PIECE_KEYS.iter().skip(1) {
            assert_eq!(key, rng.random(u32::MAX));
        }
    }

    #[test]
    fn classic_start_has_twenty_legal_moves() {
        let (mut pos, mailbox) = starting_position();
        let mut moves = Vec::new();
        getallmoves(&mut pos, &mailbox, &mut moves, T_WHITE, false);
        purgebadmoves(&mut pos, &mailbox, &mut moves);
        assert_eq!(moves.len(), 20);
        assert_eq!(pos.piece(pos.king_w), T_KING);
        assert_eq!(pos.piece(pos.king_b), T_KING);
    }

    #[test]
    fn pawn_double_step_sets_en_passant_and_undo_restores_position() {
        let (mut pos, mailbox) = starting_position();
        let from = mailbox.sq64(6 + 6 * 8);
        let to = mailbox.sq64(6 + 4 * 8);
        let mov = Move {
            from: from.try_into().unwrap(),
            to: to.try_into().unwrap(),
            prevenpas: pos.enpas,
            cap: false,
            enpas: false,
            castle: -1,
            cappiece: T_EMPTY,
            prevcastleperm: pos.castleperm,
            prevcancastle: pos.cancastle,
            promo: T_EMPTY,
            prevfifty: pos.fiftymove,
            val: 0,
        };
        makemove(&mut pos, mov);
        assert_eq!(pos.enpas, (from - 10) as i16);
        takemove(&mut pos);
        assert_eq!(pos.piece(from), T_PAWN);
        assert_eq!(pos.piece(to), T_EMPTY);
        assert_eq!(pos.side, T_WHITE);
    }

    #[test]
    fn pinned_piece_move_is_removed() {
        let mailbox = Mailbox::new();
        let mut pos = Position::new();
        restorepiece(&mut pos, mailbox.sq64(4), T_KING, T_WHITE);
        restorepiece(&mut pos, mailbox.sq64(12), T_ROOK, T_WHITE);
        restorepiece(&mut pos, mailbox.sq64(0), T_KING, T_BLACK);
        restorepiece(&mut pos, mailbox.sq64(4 + 7 * 8), T_ROOK, T_BLACK);
        pos.side = T_WHITE;
        let mut moves = Vec::new();
        getallmoves(&mut pos, &mailbox, &mut moves, T_WHITE, false);
        purgebadmoves(&mut pos, &mailbox, &mut moves);
        let e2 = mailbox.sq64(12);
        let d2 = mailbox.sq64(11);
        assert!(!moves.iter().any(|m| m.from() == e2 && m.to() == d2));
    }
}
