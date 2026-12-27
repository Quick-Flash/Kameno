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

pub fn draw(c: &mut Canvas<'_>, g: &Game, now_ms: u32, pressed: Option<Target>) {
    match g.phase {
        Phase::Setup => draw_setup(c, g, pressed),
        Phase::Name(p) => draw_keyboard(c, g, usize::from(p), pressed),
        Phase::Play => draw_play(c, g, now_ms, pressed),
        Phase::Edit { round, player } => draw_pad(c, g, round, usize::from(player), pressed),
    }
    c.stops(targets(g).iter().map(|t| match t {
        Target::Cell { .. } if g.view == View::Rounds => Stop::item(rect(g, t), 1),
        Target::Earlier | Target::Later => Stop::scroll(rect(g, t), 1, t == Target::Earlier),
        _ => Stop::button(rect(g, t)),
    }));
}

fn draw_pad(c: &mut Canvas<'_>, g: &Game, round: u8, p: usize, pressed: Option<Target>) {
    let mut buf = [0u8; 12];
    let mut sub = [0u8; 24];
    widgets::top_bar(c, "Score", round_label(&mut sub, round, 0), pressed == Some(Target::Back));
    widgets::card(c, ENTRY);
    c.circle(ENTRY.x + 40, ENTRY.y + 46, 14, g.color(p), 255);
    c.text_fit(&LABEL, ENTRY.x + 68, ENTRY.y + 56, ENTRY.w - 90, theme::TEXT, g.name(p));
    c.text_centered(&HUGE, Rect::new(ENTRY.x, ENTRY.y + 84, ENTRY.w, 110), if g.entry_fresh { theme::MUTED } else { theme::TEXT }, number(&mut buf, g.entry, false));
    let total = g.total(p) - i32::from(g.round_score(usize::from(round), p)) + g.entry;
    let mut line = [0u8; 24];
    c.text_centered(&BODY, Rect::new(ENTRY.x, ENTRY.y + 206, ENTRY.w, 40), theme::MUTED, join(&mut line, "Total ", number(&mut buf, total, false)));
    let next = g.after_edit();
    let kind = if next.is_some() { Kind::Quiet } else { Kind::Primary };
    widgets::button(c, rect(g, Target::Save), "Done", kind, pressed == Some(Target::Save));
    if let Some(next) = next {
        widgets::button(c, SAVE_NEXT, join(&mut line, "Next: ", g.name(next)), Kind::Primary, pressed == Some(Target::SaveNext));
    }
    for i in 0..12 {
        let r = pad_key(i);
        let t = pad_target(i);
        let down = pressed == Some(t);
        c.round_rect(r, 16, if down { theme::ACCENT } else if i < 9 || i == 10 { theme::CARD_HI } else { theme::CARD }, 255);
        let label = match t {
            Target::Digit(d) => core::str::from_utf8(core::slice::from_ref(&KEYS[if d == 0 { 9 } else { usize::from(d) - 1 }])).unwrap_or(""),
            Target::Negate => "+/-",
            _ => "Delete",
        };
        c.text_centered(if i < 9 || i == 10 { &TITLE } else { &LABEL }, r, theme::TEXT, label);
    }
}

/// `a` then `b` into `buf`.
fn join<'a>(buf: &'a mut [u8; 24], a: &str, b: &str) -> &'a str {
    let mut len = 0;
    for &byte in a.as_bytes().iter().chain(b.as_bytes()) {
        if let Some(slot) = buf.get_mut(len) {
            *slot = byte;
            len += 1;
        }
    }
    core::str::from_utf8(buf.get(..len).unwrap_or(&[])).unwrap_or("")
}

/// "Round n" (1-based) into `buf`, with " of `of`" unless it is 0.
fn round_label(buf: &mut [u8; 24], round: u8, of: u8) -> &str {
    let mut n = [0u8; 12];
    let mut first = [0u8; 24];
    let head = join(&mut first, "Round ", number(&mut n, i32::from(round) + 1, false));
    if of == 0 {
        return join(buf, head, "");
    }
    let mut second = [0u8; 24];
    let head = join(&mut second, head, " of ");
    join(buf, head, number(&mut n, i32::from(of), false))
}

fn draw_setup(c: &mut Canvas<'_>, g: &Game, pressed: Option<Target>) {
    widgets::top_bar(c, "Players", "Tap a name to change it", pressed == Some(Target::Back));
    let n = g.players();
    for p in 0..n {
        let r = slot(p);
        let down = pressed == Some(Target::Rename(p as u8));
        c.round_rect(r, 20, if down { theme::CARD_HI } else { theme::CARD }, 255);
        let color = g.color(p);
        c.circle(r.x + 36, r.y + r.h / 2, 14, color, 255);
        let right = if n > 2 { remove_button(p).0 - 36 } else { r.right() - 20 };
        c.text_fit(&LABEL, r.x + 66, r.y + r.h / 2 + 10, right - r.x - 66, theme::TEXT, g.name(p));
        if n > 2 {
            let (x, y, radius) = remove_button(p);
            let down = pressed == Some(Target::Remove(p as u8));
            c.circle(x, y, radius, if down { theme::DANGER } else { theme::LINE }, 255);
            sign(c, (x, y), 10, false, theme::TEXT);
        }
    }
    if n < MAX_PLAYERS {
        let r = slot(n);
        let down = pressed == Some(Target::AddPlayer);
        c.round_rect(r, 20, if down { theme::CARD_HI } else { theme::BG_BOTTOM }, if down { 255 } else { 120 });
        c.round_outline(r, 20, 2, theme::LINE);
        c.circle(r.x + 36, r.y + r.h / 2, 16, theme::ACCENT, 255);
        sign(c, (r.x + 36, r.y + r.h / 2), 8, true, theme::TEXT);
        c.text(&LABEL, r.x + 66, r.y + r.h / 2 + 10, theme::MUTED, "Add player");
    }
    c.text(&LABEL, TIMER.x, TIMER.y - 16, theme::TEXT, "Turn timer");
    widgets::segments(c, TIMER, &["Off", "30s", "1m", "2m"], preset(g.limit));
    // Any time, in 15 s steps.
    for ((x, y, radius), plus, t) in [
        (LIMIT_LESS, false, Target::LimitLess),
        (LIMIT_MORE, true, Target::LimitMore),
        (FEWER_ROUNDS, false, Target::FewerRounds),
        (MORE_ROUNDS, true, Target::MoreRounds),
    ] {
        c.circle(x, y, radius, if pressed == Some(t) { theme::ACCENT } else { theme::CARD_HI }, 255);
        sign(c, (x, y), 11, plus, theme::TEXT);
    }
    let mut buf = [0u8; 12];
    let value = if g.limit == 0 { "Off" } else { clock_text(&mut buf, i32::from(g.limit)) };
    let between = Rect::new(LIMIT_LESS.0 + LIMIT_LESS.2, CUSTOM_Y - 30, LIMIT_MORE.0 - LIMIT_MORE.2 - LIMIT_LESS.0 - LIMIT_LESS.2, 60);
    c.text_centered(&TITLE, between, theme::TEXT, value);
    c.text(&LABEL, TIMER.x, ROUNDS_Y - 50, theme::TEXT, "Rounds");
    let value = if g.rounds_total == 0 { "Open" } else { number(&mut buf, i32::from(g.rounds_total), false) };
    c.text_centered(&TITLE, Rect::new(between.x, ROUNDS_Y - 30, between.w, 60), theme::TEXT, value);
    widgets::button(c, START, if g.in_progress() { "Back to game" } else { "Start" }, Kind::Primary, pressed == Some(Target::Start));
}

fn draw_keyboard(c: &mut Canvas<'_>, g: &Game, p: usize, pressed: Option<Target>) {
    widgets::top_bar(c, "Name", "Up to 12 letters", pressed == Some(Target::Back));
    widgets::card(c, FIELD);
    c.circle(FIELD.x + 40, FIELD.y + FIELD.h / 2, 14, g.color(p), 255);
    let w = c.text(&TITLE, FIELD.x + 72, FIELD.y + 56, theme::TEXT, g.name(p));
    // The cursor.
    c.fill_rect(Rect::new(FIELD.x + 76 + w, FIELD.y + 18, 3, 48), theme::ACCENT);
    for i in 0..KEYS.len() {
        let r = key(i);
        let down = pressed == Some(Target::Key(i as u8));
        c.round_rect(r, 12, if down { theme::ACCENT } else { theme::CARD_HI }, 255);
        let label = core::str::from_utf8(KEYS.get(i..i + 1).unwrap_or(&[])).unwrap_or("");
        c.text_centered(&LABEL, r, theme::TEXT, label);
    }
    for (r, label, t) in [(SPACE, "Space", Target::Space), (BACKSPACE, "Delete", Target::Backspace)] {
        c.round_rect(r, 12, if pressed == Some(t) { theme::ACCENT } else { theme::CARD }, 255);
        c.text_centered(&BODY, r, theme::TEXT, label);
    }
    widgets::button(c, DONE, "Done", Kind::Primary, pressed == Some(Target::Done));
}

fn draw_play(c: &mut Canvas<'_>, g: &Game, now_ms: u32, pressed: Option<Target>) {
    let mut sub = [0u8; 24];
    widgets::top_bar(c, "Scores", round_label(&mut sub, g.round, g.rounds_total), pressed == Some(Target::Back));
    let confirming = g.confirming(now_ms);
    widgets::button(c, NEW_GAME, if confirming { "Tap to clear" } else { "New game" }, if confirming { Kind::Normal } else { Kind::Quiet }, pressed == Some(Target::NewGame));
    if confirming {
        c.round_outline(NEW_GAME, NEW_GAME.h / 2, 2, theme::DANGER);
    }
    widgets::segments(c, VIEWS, &["Board", "Rounds"], if g.view == View::Board { 0 } else { 1 });

    match g.view {
        View::Board => {
            draw_turn(c, g, now_ms, pressed);
            draw_board(c, g, pressed);
            widgets::segments(c, STEP_SEGMENTS, &["+1", "+5", "+10"], usize::from(g.step));
        }
        View::Rounds => draw_rounds(c, g, pressed),
    }

    widgets::button(c, UNDO, "Undo", Kind::Quiet, pressed == Some(Target::Undo));
    widgets::button(c, PLAYERS, "Players", Kind::Quiet, pressed == Some(Target::Players));
    if g.round < g.final_round() {
        widgets::button(c, NEXT_ROUND, "Next round", Kind::Primary, pressed == Some(Target::NextRound));
    } else {
        widgets::button(c, NEXT_ROUND, "Last round", Kind::Quiet, false);
    }
}

/// Whose turn, and the clock.
fn draw_turn(c: &mut Canvas<'_>, g: &Game, now_ms: u32, pressed: Option<Target>) {
    let mut buf = [0u8; 12];
    widgets::card(c, TURN);
    let turn = usize::from(g.turn);
    c.circle(TURN.x + 34, TURN.y + 40, 14, g.color(turn), 255);
    let w = LABEL.width(g.name(turn)).min(300);
    c.text_fit(&LABEL, TURN.x + 60, TURN.y + 50, 300, theme::TEXT, g.name(turn));
    c.text(&BODY, TURN.x + 72 + w, TURN.y + 50, theme::MUTED, "to play");
    let secs = g.clock(now_ms);
    let over = g.limit > 0 && secs <= 0;
    let clock = clock_text(&mut buf, secs);
    c.text(&TITLE, NEXT_TURN.x - 32 - TITLE.width(clock), TURN.y + 54, if over { theme::DANGER } else { theme::TEXT }, clock);
    widgets::button(c, NEXT_TURN, "Next turn", Kind::Primary, pressed == Some(Target::NextTurn));
}

fn draw_board(c: &mut Canvas<'_>, g: &Game, pressed: Option<Target>) {
    let n = g.players();
    let mut buf = [0u8; 12];
    let best = (0..n).map(|p| g.total(p)).max().unwrap_or(0);
    for p in 0..n {
        let r = card(n, p);
        let color = g.color(p);
        let name = g.name(p);
        let turn = usize::from(g.turn) == p;
        let down = pressed == Some(Target::Player(p as u8)) || pressed == Some(Target::Cell { round: g.round, player: p as u8 });
        c.round_rect(r, 22, if down { theme::LINE } else if turn { theme::CARD_HI } else { theme::CARD }, 255);
        if turn {
            c.round_outline(r, 22, 3, color);
        }
        let total = number(&mut buf, g.total(p), false);
        // The leader's total in their colour, as in the table.
        let ink = if g.in_progress() && g.total(p) == best { color } else { theme::TEXT };
        let [minus, plus] = card_buttons(n, p);
        let this_round = g.round_score(usize::from(g.round), p);
        if r.h > 200 {
            c.circle(r.x + 30, r.y + 36, 10, color, 255);
            c.text_fit(&LABEL, r.x + 50, r.y + 45, r.w - 70, theme::TEXT, name);
            c.text_centered(&HUGE, Rect::new(r.x, r.y + 64, r.w, 100), ink, total);
            if this_round != 0 {
                let mut b2 = [0u8; 12];
                c.text_centered(&LABEL, Rect::new(r.x, r.y + 158, r.w, 34), color, number(&mut b2, i32::from(this_round), true));
            }
        } else {
            c.circle(r.x + 26, r.y + 32, 9, color, 255);
            c.text_fit(&BODY, r.x + 44, r.y + 41, r.w - 64, theme::TEXT, name);
            c.text(&TITLE, r.x + 18, r.y + 100, ink, total);
            if this_round != 0 {
                let mut b2 = [0u8; 12];
                c.text(&SMALL, r.x + 18, r.y + 128, color, number(&mut b2, i32::from(this_round), true));
            }
        }
        for ((x, y, radius), is_plus, t) in [(minus, false, Target::Minus(p as u8)), (plus, true, Target::Plus(p as u8))] {
            let down = pressed == Some(t);
            c.circle(x, y, radius, if down { color } else { theme::LINE }, 255);
            sign(c, (x, y), radius * 2 / 5, is_plus, theme::TEXT);
        }
    }
}

/// A "-" or "+" `size` from the centre to each end.
fn sign(c: &mut Canvas<'_>, (cx, cy): (i32, i32), size: i32, plus: bool, color: Color) {
    let t = (size / 3).max(3);
    c.round_rect(Rect::new(cx - size, cy - t / 2 - t % 2, 2 * size, t + t % 2), t / 2, color, 255);
    if plus {
        c.round_rect(Rect::new(cx - t / 2 - t % 2, cy - size, t + t % 2, 2 * size), t / 2, color, 255);
    }
}

fn draw_rounds(c: &mut Canvas<'_>, g: &Game, pressed: Option<Target>) {
    let n = g.players();
    let mut buf = [0u8; 12];
    widgets::card(c, TABLE);
    // Names.
    c.text(&SMALL, TABLE.x + 24, TABLE.y + 34, theme::MUTED, "Round");
    for p in 0..n {
        let r = column(n, p);
        let w = LABEL.width(g.name(p)).min(r.w - 8);
        c.text_fit(&LABEL, r.x + (r.w - w) / 2, TABLE.y + 36, r.w - 8, g.color(p), g.name(p));
    }
    c.fill_rect(Rect::new(TABLE.x + 20, TABLE.y + 48, TABLE.w - 40, 1), theme::LINE);
    // A page of rounds; tap a score to change it.
    let current = g.round;
    let first = g.first_shown();
    let last = g.last_row();
    for round in first..=last.min(first + SHOWN as u8 - 1) {
        let y = cell(g, round, 0).y;
        if round == current {
            c.round_rect(Rect::new(TABLE.x + 12, y, TABLE.w - 24, ROW_H - 2), 10, theme::CARD_HI, 255);
        }
        c.text(&BODY, TABLE.x + 30, y + 37, theme::MUTED, number(&mut buf, i32::from(round) + 1, false));
        for p in 0..n {
            let r = cell(g, round, p as u8);
            if pressed == Some(Target::Cell { round, player: p as u8 }) {
                c.round_rect(r.inset(2), 8, theme::ACCENT, 255);
            }
            let v = g.round_score(usize::from(round), p);
            // Rounds still to come are empty, not zero.
            let text = if round >= g.used_rows() { "-" } else { number(&mut buf, i32::from(v), false) };
            c.text_centered(&LABEL, r, if v == 0 { theme::MUTED } else { theme::TEXT }, text);
        }
    }
    for (r, up, t) in [(EARLIER, true, Target::Earlier), (LATER, false, Target::Later)] {
        if if up { first > 0 } else { first < g.last_page() } {
            widgets::scroll_button(c, r, up, pressed == Some(t));
        }
    }
    // Totals.
    let y = TABLE.bottom() - 48;
    c.fill_rect(Rect::new(TABLE.x + 20, y, TABLE.w - 40, 1), theme::LINE);
    c.text(&LABEL, TABLE.x + 24, y + 31, theme::TEXT, "Total");
    // The leader's total in their colour.
    let best = (0..n).map(|p| g.total(p)).max().unwrap_or(0);
    for p in 0..n {
        let r = column(n, p);
        let lead = g.in_progress() && g.total(p) == best;
        c.text_centered(&LABEL, Rect::new(r.x, y + 4, r.w, 40), if lead { g.color(p) } else { theme::TEXT }, number(&mut buf, g.total(p), false));
    }
}

/// Which preset `limit` is, if any (else past the end: nothing selected).
fn preset(limit: u16) -> usize {
    LIMITS.iter().position(|&l| l == limit).unwrap_or(LIMITS.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap(g: &mut Game, t: Target) {
        assert_eq!(target(g, rect(g, t).center().0, rect(g, t).center().1), Some(t), "{t:?} is where it is drawn");
        g.tap(t, 0);
    }

    /// A game of `n` players, started.
    fn playing(n: usize) -> Game {
        let mut g = Game::new();
        while g.players() < n {
            tap(&mut g, Target::AddPlayer);
        }
        tap(&mut g, Target::Start);
        g
    }

    #[test]
    fn setup_names_and_removing() {
        let mut g = Game::new();
        assert_eq!((g.phase(), g.players(), g.name(1)), (Phase::Setup, 2, "Blue"));
        tap(&mut g, Target::Rename(1));
        for _ in 0..4 {
            tap(&mut g, Target::Backspace);
        }
        // "ANN LEE": capitals start words, double spaces are dropped.
        for ch in b"ANN" {
            let i = KEYS.iter().position(|k| k == ch).unwrap() as u8;
            tap(&mut g, Target::Key(i));
        }
        tap(&mut g, Target::Space);
        tap(&mut g, Target::Space);
        for ch in b"LEE" {
            let i = KEYS.iter().position(|k| k == ch).unwrap() as u8;
            tap(&mut g, Target::Key(i));
        }
        tap(&mut g, Target::Done);
        assert_eq!((g.phase(), g.name(1)), (Phase::Setup, "Ann Lee"));
        // An emptied name gets its colour back.
        tap(&mut g, Target::Rename(0));
        for _ in 0..3 {
            tap(&mut g, Target::Backspace);
        }
        tap(&mut g, Target::Back);
        assert_eq!(g.name(0), "Red");
        tap(&mut g, Target::AddPlayer);
        tap(&mut g, Target::Start);
        tap(&mut g, Target::Plus(1));
        tap(&mut g, Target::Plus(2));
        tap(&mut g, Target::Plus(2));
        tap(&mut g, Target::Players);
        tap(&mut g, Target::Remove(1));
        assert_eq!((g.players(), g.name(1), g.total(1)), (2, "Green", 2), "scores follow their player");
        assert!(target(&g, remove_button(0).0, remove_button(0).1) != Some(Target::Remove(0)), "two players stay");
        // A new player takes the free colour.
        tap(&mut g, Target::AddPlayer);
        assert_eq!((g.name(2), g.total(2)), ("Blue", 0));
    }

    #[test]
    fn scoring_rounds_and_undo() {
        let mut g = playing(4);
        tap(&mut g, Target::Plus(0));
        tap(&mut g, Target::Step(1));
        tap(&mut g, Target::Plus(1));
        tap(&mut g, Target::Minus(2));
        assert_eq!((g.total(0), g.total(1), g.total(2)), (1, 5, -5));
        tap(&mut g, Target::NextRound);
        tap(&mut g, Target::Plus(0));
        assert_eq!(g.total(0), 6);
        assert_eq!(g.round_score(1, 0), 5);
        tap(&mut g, Target::Undo);
        tap(&mut g, Target::Undo);
        assert_eq!((g.round, g.total(0)), (0, 1));
        tap(&mut g, Target::Undo);
        assert_eq!(g.total(2), 0);
    }

    #[test]
    fn turns_players_and_new_game() {
        let mut g = playing(4);
        tap(&mut g, Target::NextTurn);
        tap(&mut g, Target::NextTurn);
        assert_eq!(g.turn, 2);
        tap(&mut g, Target::Player(0));
        assert_eq!(g.turn, 0);
        tap(&mut g, Target::Players);
        tap(&mut g, Target::AddPlayer);
        tap(&mut g, Target::Start);
        assert_eq!(g.players(), 5);
        // Cards move to two rows: Plus(4) is on the second row.
        tap(&mut g, Target::Plus(4));
        assert_eq!(g.total(4), 1);
        g.tap(Target::NewGame, 0);
        assert_eq!(g.total(4), 1, "one tap only asks");
        g.tap(Target::NewGame, 1000);
        assert_eq!((g.total(4), g.players(), g.phase()), (0, 5, Phase::Setup));
        tap(&mut g, Target::Start);
        g.tap(Target::NewGame, 0);
        g.tap(Target::NewGame, 5000);
        assert!(g.confirm_until.is_some(), "a late second tap asks again");
    }

    #[test]
    fn custom_limit() {
        let mut g = Game::new();
        tap(&mut g, Target::Limit(2));
        tap(&mut g, Target::LimitMore);
        tap(&mut g, Target::LimitMore);
        assert_eq!((g.limit, preset(g.limit)), (90, LIMITS.len()));
        for _ in 0..8 {
            tap(&mut g, Target::LimitLess);
        }
        assert_eq!(g.limit, 0, "down to Off and no further");
        for _ in 0..200 {
            g.tap(Target::LimitMore, 0);
        }
        assert_eq!(g.limit, LIMIT_MAX);
    }

    #[test]
    fn edit_an_old_round() {
        let mut g = playing(3);
        for _ in 0..7 {
            tap(&mut g, Target::Plus(1));
            tap(&mut g, Target::NextRound);
        }
        tap(&mut g, Target::View(View::Rounds));
        // Rounds 4-8 show; page back to round 1.
        assert_eq!(g.first_shown(), 3);
        tap(&mut g, Target::Earlier);
        assert_eq!(g.first_shown(), 0);
        tap(&mut g, Target::Cell { round: 1, player: 1 });
        assert_eq!(g.entry, 1);
        // The first digit replaces the old value.
        tap(&mut g, Target::Digit(1));
        tap(&mut g, Target::Digit(2));
        tap(&mut g, Target::Negate);
        tap(&mut g, Target::Save);
        assert_eq!((g.phase(), g.round_score(1, 1), g.total(1)), (Phase::Play, -12, 7 - 1 - 12));
        tap(&mut g, Target::Undo);
        assert_eq!(g.round_score(1, 1), 1, "undo puts it back");
        // Back without saving changes nothing.
        tap(&mut g, Target::Cell { round: 0, player: 0 });
        tap(&mut g, Target::Digit(9));
        tap(&mut g, Target::Back);
        assert_eq!(g.round_score(0, 0), 0);
        tap(&mut g, Target::Later);
        assert_eq!(g.first_shown(), 3, "back to following the current round");
    }

    #[test]
    fn types_everyones_score() {
        let mut g = playing(3);
        // The card itself opens the pad; its name gives the turn.
        tap(&mut g, Target::Cell { round: 0, player: 0 });
        for (digits, last) in [([2u8, 5], false), ([0, 7], false), ([4, 0], true)] {
            for d in digits {
                tap(&mut g, Target::Digit(d));
            }
            assert_eq!(targets(&g).iter().any(|t| t == Target::SaveNext), !last);
            tap(&mut g, if last { Target::Save } else { Target::SaveNext });
        }
        assert_eq!((g.phase(), g.total(0), g.total(1), g.total(2)), (Phase::Play, 25, 7, 40));
    }

    #[test]
    fn drags_the_table() {
        let mut g = playing(2);
        for _ in 0..19 {
            tap(&mut g, Target::NextRound);
        }
        let on = TABLE.center();
        assert!(!g.drag(0, on, ROW_H), "the board does not scroll");
        tap(&mut g, Target::View(View::Rounds));
        let anchor = g.first_shown();
        assert_eq!(anchor, 15);
        assert!(g.drag(anchor, on, 2 * ROW_H));
        assert_eq!(g.first_shown(), 13);
        assert!(!g.drag(anchor, on, 2 * ROW_H + 5), "nothing new to draw");
        g.drag(anchor, on, 5000);
        assert_eq!(g.first_shown(), 0);
        g.drag(anchor, on, -5000);
        assert_eq!(g.first_shown(), 15);
        assert!(!g.drag(anchor, UNDO.center(), 5000));
    }

    #[test]
    fn set_number_of_rounds() {
        let mut g = Game::new();
        tap(&mut g, Target::FewerRounds);
        assert_eq!(g.rounds_total, 0, "stays open");
        for _ in 0..6 {
            tap(&mut g, Target::MoreRounds);
        }
        assert_eq!(g.rounds_total, 6);
        tap(&mut g, Target::Start);
        assert_eq!(g.view, View::Rounds, "starts on the score sheet");
        // Every round is there to fill in, in any order.
        tap(&mut g, Target::Later);
        tap(&mut g, Target::Cell { round: 5, player: 1 });
        tap(&mut g, Target::Digit(7));
        tap(&mut g, Target::Save);
        assert_eq!((g.total(1), g.round), (7, 0));
        for _ in 0..10 {
            g.tap(Target::NextRound, 0);
        }
        assert_eq!(g.round, 5, "stops at the last round");
        let mut buf = [0u8; 24];
        assert_eq!(round_label(&mut buf, g.round, g.rounds_total), "Round 6 of 6");
        // Can't drop below what is used; then it opens up.
        tap(&mut g, Target::Players);
        tap(&mut g, Target::FewerRounds);
        assert_eq!((g.rounds_total, g.round), (0, 5));
    }

    #[test]
    fn clock_counts_up_or_down() {
        let mut g = playing(2);
        assert_eq!(g.clock(65_000), 65);
        g.tap(Target::Limit(1), 1000);
        assert_eq!(g.clock(11_000), 20);
        assert_eq!(g.clock(41_000), -10);
        let mut buf = [0u8; 12];
        assert_eq!(clock_text(&mut buf, 65), "1:05");
        assert_eq!(clock_text(&mut buf, -10), "-0:10");
    }

    #[test]
    fn snapshot() {
        let mut g = Game::new();
        let mut px = [0u16; 1024 * 600];
        g.tap(Target::AddPlayer, 0);
        g.tap(Target::AddPlayer, 0);
        g.tap(Target::Limit(2), 0);
        g.tap(Target::LimitMore, 0);
        g.tap(Target::LimitMore, 0);
        draw(&mut Canvas::new(&mut px, 1024, 600), &g, 0, Some(Target::Rename(1)));
        crate::snapshot::save("scores-setup", &px, 1024, 600);
        crate::focus::reach::all("scores-setup", |c| draw(c, &g, 0, Some(Target::Rename(1))));
        g.tap(Target::Rename(1), 0);
        for _ in 0..4 {
            g.tap(Target::Backspace, 0);
        }
        for ch in b"SAM" {
            g.tap(Target::Key(KEYS.iter().position(|k| k == ch).unwrap() as u8), 0);
        }
        draw(&mut Canvas::new(&mut px, 1024, 600), &g, 0, Some(Target::Key(3)));
        crate::snapshot::save("scores-name", &px, 1024, 600);
        crate::focus::reach::all("scores-name", |c| draw(c, &g, 0, Some(Target::Key(3))));
        g.tap(Target::Done, 0);
        g.tap(Target::Limit(0), 0);
        g.tap(Target::Start, 0);
        for (t, times) in [(Target::Plus(0), 12), (Target::Plus(1), 7), (Target::Plus(3), 3), (Target::Minus(2), 2)] {
            for _ in 0..times {
                g.tap(t, 0);
            }
        }
        g.tap(Target::NextRound, 0);
        g.tap(Target::Plus(1), 0);
        g.tap(Target::NextTurn, 0);
        draw(&mut Canvas::new(&mut px, 1024, 600), &g, 42_000, Some(Target::Plus(1)));
        crate::snapshot::save("scores", &px, 1024, 600);
        crate::focus::reach::all("scores", |c| draw(c, &g, 42_000, Some(Target::Plus(1))));
        g.tap(Target::Players, 0);
        g.tap(Target::AddPlayer, 0);
        g.tap(Target::AddPlayer, 0);
        g.tap(Target::Limit(1), 0);
        g.tap(Target::Start, 0);
        draw(&mut Canvas::new(&mut px, 1024, 600), &g, 34_000, None);
        crate::snapshot::save("scores-six", &px, 1024, 600);
        crate::focus::reach::all("scores-six", |c| draw(c, &g, 34_000, None));
        for _ in 0..6 {
            g.tap(Target::Plus(2), 0);
            g.tap(Target::NextRound, 0);
        }
        g.tap(Target::View(View::Rounds), 0);
        draw(&mut Canvas::new(&mut px, 1024, 600), &g, 0, Some(Target::Cell { round: 5, player: 2 }));
        crate::snapshot::save("scores-rounds", &px, 1024, 600);
        crate::focus::reach::all("scores-rounds", |c| draw(c, &g, 0, Some(Target::Cell { round: 5, player: 2 })));
        g.tap(Target::Cell { round: 5, player: 2 }, 0);
        g.tap(Target::Digit(1), 0);
        g.tap(Target::Digit(5), 0);
        draw(&mut Canvas::new(&mut px, 1024, 600), &g, 0, Some(Target::Digit(5)));
        crate::snapshot::save("scores-edit", &px, 1024, 600);
        crate::focus::reach::all("scores-edit", |c| draw(c, &g, 0, Some(Target::Digit(5))));

        let mut g = Game::new();
        for _ in 0..10 {
            g.tap(Target::MoreRounds, 0);
        }
        draw(&mut Canvas::new(&mut px, 1024, 600), &g, 0, None);
        crate::snapshot::save("scores-setup-rounds", &px, 1024, 600);
        crate::focus::reach::all("scores-setup-rounds", |c| draw(c, &g, 0, None));
        g.tap(Target::Start, 0);
        for (round, a, b) in [(0u8, 12, 8), (1, 5, 9), (2, 0, 3)] {
            for (player, v) in [(0u8, a), (1, b)] {
                g.tap(Target::Cell { round, player }, 0);
                for d in [v / 10, v % 10] {
                    g.tap(Target::Digit(d as u8), 0);
                }
                g.tap(Target::Save, 0);
            }
        }
        draw(&mut Canvas::new(&mut px, 1024, 600), &g, 0, None);
        crate::snapshot::save("scores-sheet", &px, 1024, 600);
        crate::focus::reach::all("scores-sheet", |c| draw(c, &g, 0, None));
    }
}
