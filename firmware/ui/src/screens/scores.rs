/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Scores: a score keeper for board games. A setup screen (players, their
//! names from an on-screen keyboard, the turn timer), then scores per round
//! with totals (−/+, or typed on a number pad that goes from player to
//! player), a table of the rounds, undo, and whose turn it is with a turn
//! timer (counting up, or down from a limit).

use crate::focus::Stop;
use crate::fonts::{BODY, HUGE, LABEL, SMALL, TITLE};
use crate::widgets::{self, Kind, theme};
use crate::{Canvas, Color, Rect, rgb};

pub const MAX_PLAYERS: usize = 8;
pub const MAX_ROUNDS: usize = 40;
const HISTORY: usize = 64;
pub const NAME_MAX: usize = 12;
/// Points per tap.
pub const STEPS: [i16; 3] = [1, 5, 10];
/// Preset turn limits in seconds; 0 counts up instead.
pub const LIMITS: [u16; 4] = [0, 30, 60, 120];
/// The custom limit's step and most.
const LIMIT_STEP: u16 = 15;
const LIMIT_MAX: u16 = 30 * 60;
/// Rows the rounds table shows.
const SHOWN: usize = 5;
/// How long "New game" waits for the second tap.
const CONFIRM_MS: u32 = 3000;

const COLORS: [Color; MAX_PLAYERS] = [
    rgb(236, 88, 88),
    rgb(74, 144, 244),
    rgb(76, 204, 124),
    rgb(242, 200, 64),
    rgb(166, 108, 236),
    rgb(246, 142, 56),
    rgb(238, 106, 176),
    rgb(56, 200, 200),
];
const NAMES: [&str; MAX_PLAYERS] = ["Red", "Blue", "Green", "Yellow", "Purple", "Orange", "Pink", "Teal"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Board,
    Rounds,
}

/// Which screen of the app shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Who plays, and the timer.
    Setup,
    /// A player's name, on the keyboard.
    Name(u8),
    Play,
    /// One round's score of one player, on a number pad.
    Edit { round: u8, player: u8 },
}

/// The keyboard's keys, row by row (`KEY_ROWS` long).
const KEYS: &[u8] = b"1234567890QWERTYUIOPASDFGHJKLZXCVBNM";
const KEY_ROWS: [usize; 4] = [10, 10, 9, 7];

#[derive(Clone, Copy)]
enum Op {
    Add { player: u8, round: u8, delta: i16 },
    NextRound,
}

/// One game's state.
pub struct Game {
    phase: Phase,
    players: u8,
    /// Each player's colour (index into `COLORS`) and name.
    colors: [u8; MAX_PLAYERS],
    names: [[u8; NAME_MAX]; MAX_PLAYERS],
    name_len: [u8; MAX_PLAYERS],
    scores: [[i16; MAX_PLAYERS]; MAX_ROUNDS],
    round: u8,
    step: u8,
    turn: u8,
    turn_start_ms: u32,
    /// Turn limit in seconds; 0 counts up.
    limit: u16,
    /// Rounds in the game, all shown in the table; 0 is open-ended.
    rounds_total: u8,
    view: View,
    /// The first round the table shows; `None` follows the current one.
    rounds_top: Option<u8>,
    /// The number pad: its value, and whether the next digit starts over.
    entry: i32,
    entry_fresh: bool,
    history: [Op; HISTORY],
    history_len: usize,
    /// "New game" was tapped once, until this time.
    confirm_until: Option<u32>,
}

/// Something on the screen a tap can hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Back,
    NewGame,
    View(View),
    Limit(u8),
    NextTurn,
    /// The name on a player's card: their turn now.
    Player(u8),
    Minus(u8),
    Plus(u8),
    Step(u8),
    Undo,
    NextRound,
    /// From the game to the setup screen.
    Players,
    // Setup.
    Rename(u8),
    Remove(u8),
    AddPlayer,
    Start,
    // Keyboard.
    Key(u8),
    Space,
    Backspace,
    Done,
    // Custom turn limit.
    LimitLess,
    LimitMore,
    // Number of rounds.
    FewerRounds,
    MoreRounds,
    // Rounds table.
    Cell { round: u8, player: u8 },
    Earlier,
    Later,
    // Number pad.
    Digit(u8),
    Negate,
    Save,
    /// Save, then the next player's score of the same round.
    SaveNext,
}

impl Game {
    pub fn new() -> Self {
        let mut g = Game {
            phase: Phase::Setup,
            players: 0,
            colors: [0; MAX_PLAYERS],
            names: [[0; NAME_MAX]; MAX_PLAYERS],
            name_len: [0; MAX_PLAYERS],
            scores: [[0; MAX_PLAYERS]; MAX_ROUNDS],
            round: 0,
            step: 0,
            turn: 0,
            turn_start_ms: 0,
            limit: 0,
            rounds_total: 0,
            view: View::Board,
            rounds_top: None,
            entry: 0,
            entry_fresh: true,
            history: [Op::NextRound; HISTORY],
            history_len: 0,
            confirm_until: None,
        };
        g.add_player();
        g.add_player();
        g
    }

    pub fn players(&self) -> usize {
        usize::from(self.players)
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn name(&self, p: usize) -> &str {
        let len = self.name_len.get(p).map_or(0, |&l| usize::from(l));
        self.names.get(p).and_then(|n| core::str::from_utf8(n.get(..len)?).ok()).unwrap_or("")
    }

    pub fn color(&self, p: usize) -> Color {
        self.colors.get(p).and_then(|&c| COLORS.get(usize::from(c))).copied().unwrap_or(theme::ACCENT)
    }

    fn set_name(&mut self, p: usize, name: &[u8]) {
        let len = name.len().min(NAME_MAX);
        if let (Some(n), Some(l)) = (self.names.get_mut(p), self.name_len.get_mut(p)) {
            n.get_mut(..len).unwrap_or(&mut []).copy_from_slice(name.get(..len).unwrap_or(&[]));
            *l = len as u8;
        }
    }

    /// A new player with the first free colour, named after it.
    fn add_player(&mut self) {
        let p = self.players();
        if p >= MAX_PLAYERS {
            return;
        }
        let used = &self.colors[..p];
        let color = (0..MAX_PLAYERS as u8).find(|c| !used.contains(c)).unwrap_or(0);
        self.colors[p] = color;
        self.set_name(p, NAMES.get(usize::from(color)).copied().unwrap_or("").as_bytes());
        for round in &mut self.scores {
            round[p] = 0;
        }
        self.players += 1;
    }

    /// Takes player `p` out, with their scores; undo forgets what came before.
    fn remove_player(&mut self, p: usize) {
        let n = self.players();
        if n <= 2 || p >= n {
            return;
        }
        self.colors.copy_within(p + 1..n, p);
        self.names.copy_within(p + 1..n, p);
        self.name_len.copy_within(p + 1..n, p);
        for round in &mut self.scores {
            round.copy_within(p + 1..n, p);
        }
        self.players -= 1;
        self.history_len = 0;
        if usize::from(self.turn) > p || usize::from(self.turn) >= self.players() {
            self.turn = self.turn.saturating_sub(1);
        }
    }

    /// Typing into player `p`'s name: capitals start words.
    fn type_char(&mut self, p: usize, ch: u8) {
        let len = usize::from(self.name_len.get(p).copied().unwrap_or(0));
        if len >= NAME_MAX {
            return;
        }
        let word_start = len == 0 || self.names.get(p).and_then(|n| n.get(len - 1)) == Some(&b' ');
        if ch == b' ' && word_start {
            return;
        }
        let ch = if word_start { ch } else { ch.to_ascii_lowercase() };
        if let (Some(n), Some(l)) = (self.names.get_mut(p), self.name_len.get_mut(p)) {
            n[len] = ch;
            *l += 1;
        }
    }

    pub fn total(&self, player: usize) -> i32 {
        self.scores.iter().map(|r| i32::from(r.get(player).copied().unwrap_or(0))).sum()
    }

    fn round_score(&self, round: usize, player: usize) -> i16 {
        self.scores.get(round).and_then(|r| r.get(player)).copied().unwrap_or(0)
    }

    fn push(&mut self, op: Op) {
        if self.history_len == HISTORY {
            self.history.copy_within(1.., 0);
            self.history_len -= 1;
        }
        if let Some(slot) = self.history.get_mut(self.history_len) {
            *slot = op;
            self.history_len += 1;
        }
    }

    fn start_turn(&mut self, player: u8, now_ms: u32) {
        self.turn = player;
        self.turn_start_ms = now_ms;
    }

    /// Act on a tap. Returns true when the back button leaves the app.
    pub fn tap(&mut self, t: Target, now_ms: u32) -> bool {
        if t != Target::NewGame {
            self.confirm_until = None;
        }
        match t {
            Target::Back => match self.phase {
                Phase::Name(p) => self.finish_name(p),
                Phase::Edit { .. } => self.phase = Phase::Play,
                _ => return true,
            },
            Target::NewGame => {
                if self.confirming(now_ms) {
                    // Same players and settings, scores cleared, back to setup.
                    self.scores = [[0; MAX_PLAYERS]; MAX_ROUNDS];
                    (self.round, self.turn, self.history_len) = (0, 0, 0);
                    self.view = View::Board;
                    self.phase = Phase::Setup;
                } else {
                    self.confirm_until = Some(now_ms.wrapping_add(CONFIRM_MS));
                }
            }
            Target::View(v) => self.view = v,
            Target::Limit(i) => {
                self.limit = LIMITS.get(usize::from(i)).copied().unwrap_or(0);
                self.turn_start_ms = now_ms;
            }
            Target::LimitLess => {
                self.limit = self.limit.saturating_sub(LIMIT_STEP);
                self.turn_start_ms = now_ms;
            }
            Target::LimitMore => {
                self.limit = (self.limit + LIMIT_STEP).min(LIMIT_MAX);
                self.turn_start_ms = now_ms;
            }
            Target::Cell { round, player } => {
                if round <= self.last_row() && player < self.players {
                    self.edit(round, player);
                }
            }
            Target::Earlier => self.rounds_top = Some(self.first_shown().saturating_sub(SHOWN as u8)),
            Target::Later => self.rounds_top = Some(self.first_shown() + SHOWN as u8),
            Target::FewerRounds => {
                if self.rounds_total > self.used_rows() {
                    self.rounds_total -= 1;
                } else if self.rounds_total > 0 {
                    // Open-ended: the table runs to the last round scored.
                    self.round = self.used_rows() - 1;
                    self.rounds_total = 0;
                }
                self.rounds_top = None;
            }
            Target::MoreRounds => {
                self.rounds_total = if self.rounds_total == 0 { self.used_rows() } else { self.rounds_total + 1 }.min(MAX_ROUNDS as u8);
                self.rounds_top = None;
            }
            Target::Digit(d) => {
                let entry = if self.entry_fresh { 0 } else { self.entry };
                self.entry_fresh = false;
                let sign = if entry < 0 { -1 } else { 1 };
                let next = entry * 10 + sign * i32::from(d);
                if (-9999..=9999).contains(&next) {
                    self.entry = next;
                }
            }
            Target::Negate => {
                self.entry = -self.entry;
                self.entry_fresh = false;
            }
            Target::NextTurn => self.start_turn((self.turn + 1) % self.players.max(1), now_ms),
            Target::Player(p) => self.start_turn(p, now_ms),
            Target::Minus(p) | Target::Plus(p) => {
                let step = STEPS.get(usize::from(self.step)).copied().unwrap_or(1);
                let delta = if matches!(t, Target::Minus(_)) { -step } else { step };
                let round = self.round;
                if let Some(score) = self.scores.get_mut(usize::from(round)).and_then(|r| r.get_mut(usize::from(p))) {
                    *score = score.saturating_add(delta);
                    self.push(Op::Add { player: p, round, delta });
                }
            }
            Target::Step(i) => self.step = i.min(STEPS.len() as u8 - 1),
            Target::Undo => {
                if self.history_len > 0 {
                    self.history_len -= 1;
                    match self.history.get(self.history_len).copied() {
                        Some(Op::Add { player, round, delta }) => {
                            if let Some(score) = self.scores.get_mut(usize::from(round)).and_then(|r| r.get_mut(usize::from(player))) {
                                *score = score.saturating_sub(delta);
                            }
                        }
                        Some(Op::NextRound) => self.round = self.round.saturating_sub(1),
                        None => {}
                    }
                }
            }
            Target::Players => self.phase = Phase::Setup,
            Target::Rename(p) => self.phase = Phase::Name(p),
            Target::Remove(p) => self.remove_player(usize::from(p)),
            Target::AddPlayer => self.add_player(),
            Target::Start => {
                // A set number of rounds starts on the score sheet.
                if self.rounds_total > 0 && !self.in_progress() {
                    self.view = View::Rounds;
                }
                self.phase = Phase::Play;
                self.turn_start_ms = now_ms;
            }
            Target::Key(i) => {
                if let Phase::Name(p) = self.phase
                    && let Some(&ch) = KEYS.get(usize::from(i))
                {
                    self.type_char(usize::from(p), ch);
                }
            }
            Target::Space => {
                if let Phase::Name(p) = self.phase {
                    self.type_char(usize::from(p), b' ');
                }
            }
            Target::Backspace if matches!(self.phase, Phase::Edit { .. }) => {
                self.entry = if self.entry_fresh { 0 } else { self.entry / 10 };
                self.entry_fresh = false;
            }
            Target::Save | Target::SaveNext => {
                if let Phase::Edit { round, player } = self.phase {
                    let old = self.round_score(usize::from(round), usize::from(player));
                    let delta = (self.entry as i16).saturating_sub(old);
                    if let Some(score) = self.scores.get_mut(usize::from(round)).and_then(|r| r.get_mut(usize::from(player))) {
                        *score = self.entry as i16;
                        if delta != 0 {
                            self.push(Op::Add { player, round, delta });
                        }
                    }
                    if t == Target::SaveNext && player + 1 < self.players {
                        self.edit(round, player + 1);
                    } else {
                        self.phase = Phase::Play;
                    }
                }
            }
            Target::Backspace => {
                if let Phase::Name(p) = self.phase
                    && let Some(l) = self.name_len.get_mut(usize::from(p))
                {
                    *l = l.saturating_sub(1);
                }
            }
            Target::Done => {
                if let Phase::Name(p) = self.phase {
                    self.finish_name(p);
                }
            }
            Target::NextRound => {
                if self.round < self.final_round() {
                    self.round += 1;
                    self.rounds_top = None;
                    self.push(Op::NextRound);
                }
            }
        }
        false
    }

    /// Player `player`'s score of `round`, on the number pad.
    fn edit(&mut self, round: u8, player: u8) {
        self.entry = i32::from(self.round_score(usize::from(round), usize::from(player)));
        self.entry_fresh = true;
        self.phase = Phase::Edit { round, player };
    }

    /// The player whose score the number pad goes to next.
    fn after_edit(&self) -> Option<usize> {
        match self.phase {
            Phase::Edit { player, .. } => Some(usize::from(player) + 1).filter(|&p| p < self.players()),
            _ => None,
        }
    }

    /// A drag that started at `start` has moved `dy`: on the table, it
    /// scrolls it from `anchor`, the first round shown back then. True when
    /// that changed it.
    pub fn drag(&mut self, anchor: u8, start: (i32, i32), dy: i32) -> bool {
        if self.phase != Phase::Play || self.view != View::Rounds || !TABLE.contains(start.0, start.1) {
            return false;
        }
        let before = self.first_shown();
        let last = usize::from(self.last_page());
        self.rounds_top = Some(crate::touch::scrolled(usize::from(anchor), dy, ROW_H, 1, last) as u8);
        self.first_shown() != before
    }

    /// The first round of the table's last page.
    fn last_page(&self) -> u8 {
        (self.last_row() + 1).saturating_sub(SHOWN as u8)
    }

    /// The table's last row: the last round, or the current one if open-ended.
    fn last_row(&self) -> u8 {
        if self.rounds_total > 0 { self.rounds_total - 1 } else { self.round }
    }

    /// The round "Next round" stops at.
    fn final_round(&self) -> u8 {
        if self.rounds_total > 0 { self.rounds_total - 1 } else { MAX_ROUNDS as u8 - 1 }
    }

    /// Rounds reached or scored: the fewest the game can be set to.
    fn used_rows(&self) -> u8 {
        let scored = self.scores.iter().rposition(|row| row.iter().any(|&v| v != 0)).map_or(0, |i| i as u8 + 1);
        scored.max(self.round + 1)
    }

    /// The first round the table shows: by default a page ending at the
    /// current round.
    pub fn first_shown(&self) -> u8 {
        let top = self.rounds_top.unwrap_or((self.round + 1).saturating_sub(SHOWN as u8));
        top.min(self.last_page())
    }

    /// Back to setup; an empty name gets its colour's.
    fn finish_name(&mut self, p: u8) {
        let p = usize::from(p);
        while self.name(p).ends_with(' ') {
            self.name_len[p] -= 1;
        }
        if self.name(p).is_empty() {
            let color = usize::from(self.colors[p]);
            self.set_name(p, NAMES.get(color).copied().unwrap_or("").as_bytes());
        }
        self.phase = Phase::Setup;
    }

    /// Whether anything has been scored.
    fn in_progress(&self) -> bool {
        self.used_rows() > 1 || self.scores[0].iter().any(|&s| s != 0)
    }

    fn confirming(&self, now_ms: u32) -> bool {
        self.confirm_until.is_some_and(|until| until.wrapping_sub(now_ms) as i32 > 0)
    }

    /// Seconds into the turn; with a limit, seconds left (negative: over).
    pub fn clock(&self, now_ms: u32) -> i32 {
        let elapsed = (now_ms.wrapping_sub(self.turn_start_ms) / 1000) as i32;
        match self.limit {
            0 => elapsed,
            limit => i32::from(limit) - elapsed,
        }
    }
}

impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}

const NEW_GAME: Rect = Rect::new(500, 28, 188, 56);
const VIEWS: Rect = Rect::new(704, 28, 280, 56);
const TURN: Rect = Rect::new(40, 112, 944, 80);
const NEXT_TURN: Rect = Rect::new(772, 122, 200, 60);
const AREA: Rect = Rect::new(40, 208, 944, 300);
const GAP: i32 = 12;
const STEP_SEGMENTS: Rect = Rect::new(40, 524, 264, 64);
const UNDO: Rect = Rect::new(320, 524, 150, 64);
const PLAYERS: Rect = Rect::new(486, 524, 200, 64);
const NEXT_ROUND: Rect = Rect::new(770, 524, 214, 64);

// Setup: players in two columns of four, the timer and Start on the right.
const SLOTS: Rect = Rect::new(40, 116, 628, 460);
const SLOT_GAP: i32 = 12;
const TIMER: Rect = Rect::new(696, 160, 288, 60);
const START: Rect = Rect::new(696, 488, 288, 88);
/// The custom limit: − and + around its value.
const CUSTOM_Y: i32 = 266;
/// Rounds: − and + around "Open" or the count.
const ROUNDS_Y: i32 = 396;
const FEWER_ROUNDS: (i32, i32, i32) = (TIMER.x + 30, ROUNDS_Y, 28);
const MORE_ROUNDS: (i32, i32, i32) = (TIMER.x + TIMER.w - 30, ROUNDS_Y, 28);
const LIMIT_LESS: (i32, i32, i32) = (TIMER.x + 30, CUSTOM_Y, 28);
const LIMIT_MORE: (i32, i32, i32) = (TIMER.x + TIMER.w - 30, CUSTOM_Y, 28);

// Rounds table: round numbers, a column per player, page buttons beside it.
const TABLE: Rect = Rect::new(40, 112, 840, 396);
const FIRST_COL: i32 = 110;
const ROW_H: i32 = 58;
const ROWS_Y: i32 = TABLE.y + 52;
const EARLIER: Rect = Rect::new(904, 112, 80, 190);
const LATER: Rect = Rect::new(904, 318, 80, 190);

fn column(players: usize, p: usize) -> Rect {
    let w = (TABLE.w - FIRST_COL - 12) / players.max(1) as i32;
    Rect::new(TABLE.x + FIRST_COL + p as i32 * w, 0, w, 0)
}

fn cell(g: &Game, round: u8, player: u8) -> Rect {
    let row = i32::from(round) - i32::from(g.first_shown());
    let col = column(g.players(), usize::from(player));
    Rect::new(col.x, ROWS_Y + row * ROW_H, col.w, ROW_H - 2)
}

// Number pad: 1-9, then ±, 0, Delete.
const PAD_X: i32 = 492;
const PAD_KEY_W: i32 = 152;
const PAD_KEY_H: i32 = 104;
const PAD_GAP: i32 = 12;
const ENTRY: Rect = Rect::new(40, 116, 420, 460);
const SAVE: Rect = Rect::new(64, 404, 372, 72);
const SAVE_NEXT: Rect = Rect::new(64, 488, 372, 72);

fn pad_key(i: usize) -> Rect {
    let (col, row) = ((i % 3) as i32, (i / 3) as i32);
    Rect::new(PAD_X + col * (PAD_KEY_W + PAD_GAP), 116 + row * (PAD_KEY_H + PAD_GAP), PAD_KEY_W, PAD_KEY_H)
}

fn pad_target(i: usize) -> Target {
    match i {
        0..9 => Target::Digit(i as u8 + 1),
        9 => Target::Negate,
        10 => Target::Digit(0),
        _ => Target::Backspace,
    }
}

// Keyboard.
const FIELD: Rect = Rect::new(40, 116, 944, 84);
const KEY_W: i32 = 86;
const KEY_H: i32 = 64;
const KEY_GAP: i32 = 10;
const KEYS_Y: i32 = 216;

fn slot(i: usize) -> Rect {
    let w = (SLOTS.w - SLOT_GAP) / 2;
    let h = (SLOTS.h - 3 * SLOT_GAP) / 4;
    let (col, row) = ((i / 4) as i32, (i % 4) as i32);
    Rect::new(SLOTS.x + col * (w + SLOT_GAP), SLOTS.y + row * (h + SLOT_GAP), w, h)
}

fn remove_button(i: usize) -> (i32, i32, i32) {
    let r = slot(i);
    (r.right() - 44, r.y + r.h / 2, 26)
}

/// Key `i` of [`KEYS`]: rows are centred.
fn key(i: usize) -> Rect {
    let mut first = 0;
    for (row, &n) in KEY_ROWS.iter().enumerate() {
        if i < first + n {
            let width = n as i32 * KEY_W + (n as i32 - 1) * KEY_GAP;
            // The last row shares its line with Delete.
            let shift = if row == 3 { (KEY_GAP + BACKSPACE.w) / 2 } else { 0 };
            let x = 512 - width / 2 - shift + (i - first) as i32 * (KEY_W + KEY_GAP);
            return Rect::new(x, KEYS_Y + row as i32 * (KEY_H + KEY_GAP), KEY_W, KEY_H);
        }
        first += n;
    }
    Rect::new(0, 0, 0, 0)
}

const ROW4_Y: i32 = KEYS_Y + 4 * (KEY_H + KEY_GAP);
const SPACE: Rect = Rect::new(512 - 5 * KEY_W - 9 * KEY_GAP / 2, ROW4_Y, 6 * KEY_W + 5 * KEY_GAP, KEY_H);
const DONE: Rect = Rect::new(SPACE.x + SPACE.w + KEY_GAP, ROW4_Y, 4 * KEY_W + 3 * KEY_GAP, KEY_H);
/// Right of the last letter row.
const BACKSPACE: Rect = Rect::new(512 + (7 * KEY_W + 6 * KEY_GAP) / 2 - (3 * KEY_GAP + 2 * KEY_W) / 2 + KEY_GAP, KEYS_Y + 3 * (KEY_H + KEY_GAP), 2 * KEY_W + KEY_GAP, KEY_H);

fn card(players: usize, p: usize) -> Rect {
    let rows = if players > 4 { 2 } else { 1 };
    let cols = players.div_ceil(rows).max(1);
    let (col, row) = ((p % cols) as i32, (p / cols) as i32);
    let (cols, rows) = (cols as i32, rows as i32);
    let w = (AREA.w - (cols - 1) * GAP) / cols;
    let h = (AREA.h - (rows - 1) * GAP) / rows;
    Rect::new(AREA.x + col * (w + GAP), AREA.y + row * (h + GAP), w, h)
}

/// The −/+ buttons of a card: centre and radius.
fn card_buttons(players: usize, p: usize) -> [(i32, i32, i32); 2] {
    let r = card(players, p);
    if r.h > 200 {
        let y = r.bottom() - 48;
        [(r.x + r.w / 4, y, 34), (r.x + 3 * r.w / 4, y, 34)]
    } else {
        let y = r.y + r.h / 2 + 18;
        [(r.right() - 100, y, 28), (r.right() - 36, y, 28)]
    }
}

/// The name on a card.
fn card_name(players: usize, p: usize) -> Rect {
    let r = card(players, p);
    Rect::new(r.x, r.y, r.w, if r.h > 200 { 62 } else { 52 })
}

fn round_rect(center: (i32, i32, i32)) -> Rect {
    let (x, y, r) = center;
    Rect::new(x - r - 6, y - r - 6, 2 * r + 12, 2 * r + 12)
}

fn targets(g: &Game) -> alloc_free::Targets {
    let mut t = alloc_free::Targets::new();
    let n = g.players;
    match g.phase {
        Phase::Setup => {
            t.push(Target::Back);
            for p in 0..n {
                // The button before the slot it sits on.
                if n > 2 {
                    t.push(Target::Remove(p));
                }
                t.push(Target::Rename(p));
            }
            if g.players() < MAX_PLAYERS {
                t.push(Target::AddPlayer);
            }
            for i in 0..LIMITS.len() as u8 {
                t.push(Target::Limit(i));
            }
            for k in [Target::LimitLess, Target::LimitMore, Target::FewerRounds, Target::MoreRounds, Target::Start] {
                t.push(k);
            }
        }
        Phase::Name(_) => {
            for k in [Target::Back, Target::Space, Target::Backspace, Target::Done] {
                t.push(k);
            }
            for i in 0..KEYS.len() as u8 {
                t.push(Target::Key(i));
            }
        }
        Phase::Edit { .. } => {
            t.push(Target::Back);
            t.push(Target::Save);
            if g.after_edit().is_some() {
                t.push(Target::SaveNext);
            }
            for i in 0..12 {
                t.push(pad_target(i));
            }
        }
        Phase::Play => {
            for k in [Target::Back, Target::NewGame, Target::View(View::Board), Target::View(View::Rounds)] {
                t.push(k);
            }
            for k in [Target::Undo, Target::Players, Target::NextRound] {
                t.push(k);
            }
            if g.view == View::Rounds {
                let first = g.first_shown();
                if first > 0 {
                    t.push(Target::Earlier);
                }
                if first < g.last_page() {
                    t.push(Target::Later);
                }
                for round in first..=g.last_row().min(first + SHOWN as u8 - 1) {
                    for player in 0..n {
                        t.push(Target::Cell { round, player });
                    }
                }
            }
            if g.view == View::Board {
                t.push(Target::NextTurn);
                for i in 0..STEPS.len() as u8 {
                    t.push(Target::Step(i));
                }
                for p in 0..n {
                    // Buttons before the cards they sit on.
                    for k in [Target::Minus(p), Target::Plus(p), Target::Player(p), Target::Cell { round: g.round, player: p }] {
                        t.push(k);
                    }
                }
            }
        }
    }
    t
}

/// A fixed list of targets (the most any screen has).
mod alloc_free {
    use super::Target;

    pub struct Targets {
        items: [Target; 64],
        len: usize,
    }

    impl Targets {
        pub fn new() -> Self {
            Targets { items: [Target::Back; 64], len: 0 }
        }

        pub fn push(&mut self, t: Target) {
            if let Some(slot) = self.items.get_mut(self.len) {
                *slot = t;
                self.len += 1;
            }
        }

        pub fn iter(&self) -> impl Iterator<Item = Target> + '_ {
            self.items.iter().take(self.len).copied()
        }
    }
}

fn rect(g: &Game, t: Target) -> Rect {
    let n = g.players();
    match t {
        Target::Back => widgets::BACK,
        Target::NewGame => NEW_GAME,
        Target::Players => PLAYERS,
        Target::Rename(p) => slot(usize::from(p)),
        Target::Remove(p) => round_rect(remove_button(usize::from(p))),
        Target::AddPlayer => slot(n),
        Target::Start => START,
        Target::Key(i) => key(usize::from(i)),
        Target::Space => SPACE,
        Target::Backspace if matches!(g.phase, Phase::Edit { .. }) => pad_key(11),
        Target::Backspace => BACKSPACE,
        Target::Done => DONE,
        Target::View(View::Board) => widgets::segment(VIEWS, 2, 0),
        Target::View(View::Rounds) => widgets::segment(VIEWS, 2, 1),
        Target::Limit(i) => widgets::segment(TIMER, LIMITS.len() as i32, i32::from(i)),
        Target::NextTurn => NEXT_TURN,
        Target::Player(p) => card_name(n, usize::from(p)),
        Target::Minus(p) => round_rect(card_buttons(n, usize::from(p))[0]),
        Target::Plus(p) => round_rect(card_buttons(n, usize::from(p))[1]),
        Target::Step(i) => widgets::segment(STEP_SEGMENTS, STEPS.len() as i32, i32::from(i)),
        Target::Undo => UNDO,
        Target::NextRound => NEXT_ROUND,
        Target::LimitLess => round_rect(LIMIT_LESS),
        Target::LimitMore => round_rect(LIMIT_MORE),
        Target::FewerRounds => round_rect(FEWER_ROUNDS),
        Target::MoreRounds => round_rect(MORE_ROUNDS),
        Target::Cell { player, .. } if g.view == View::Board => card(n, usize::from(player)),
        Target::Cell { round, player } => cell(g, round, player),
        Target::Earlier => EARLIER,
        Target::Later => LATER,
        // Alone, it takes the main place.
        Target::Save => if g.after_edit().is_some() { SAVE } else { SAVE_NEXT },
        Target::SaveNext => SAVE_NEXT,
        Target::Digit(d) => pad_key(if d == 0 { 10 } else { usize::from(d) - 1 }),
        Target::Negate => pad_key(9),
    }
}

/// The control at (x, y).
pub fn target(g: &Game, x: i32, y: i32) -> Option<Target> {
    targets(g).iter().find(|&t| rect(g, t).contains(x, y))
}

/// `v` in decimal into `buf`; with `sign`, positive numbers get a "+".
pub(crate) fn number(buf: &mut [u8; 12], v: i32, sign: bool) -> &str {
    let mut digits = [0u8; 10];
    let mut n = 0;
    let mut u = v.unsigned_abs();
    loop {
        if let Some(d) = digits.get_mut(n) {
            *d = b'0' + (u % 10) as u8;
        }
        n += 1;
        u /= 10;
        if u == 0 || n == digits.len() {
            break;
        }
    }
    let mut len = 0;
    let mut put = |b: u8| {
        if let Some(slot) = buf.get_mut(len) {
            *slot = b;
            len += 1;
        }
    };
    if v < 0 {
        put(b'-');
    } else if sign && v > 0 {
        put(b'+');
    }
    for i in (0..n).rev() {
        put(digits.get(i).copied().unwrap_or(b'0'));
    }
    core::str::from_utf8(buf.get(..len).unwrap_or(&[])).unwrap_or("")
}

/// "m:ss", "-m:ss" when over.
fn clock_text(buf: &mut [u8; 12], secs: i32) -> &str {
    let s = secs.unsigned_abs();
    let mut len = 0;
    let mut put = |b: u8| {
        if let Some(slot) = buf.get_mut(len) {
            *slot = b;
            len += 1;
        }
    };
    if secs < 0 {
        put(b'-');
    }
    let minutes = (s / 60).min(99);
    if minutes >= 10 {
        put(b'0' + (minutes / 10) as u8);
    }
    put(b'0' + (minutes % 10) as u8);
    put(b':');
    put(b'0' + (s % 60 / 10) as u8);
    put(b'0' + (s % 10) as u8);
    core::str::from_utf8(buf.get(..len).unwrap_or(&[])).unwrap_or("")
}

mod draw;
pub use draw::draw;

/// Which preset `limit` is, if any (else past the end: nothing selected).
fn preset(limit: u16) -> usize {
    LIMITS.iter().position(|&l| l == limit).unwrap_or(LIMITS.len())
}

#[cfg(test)]
mod tests;
