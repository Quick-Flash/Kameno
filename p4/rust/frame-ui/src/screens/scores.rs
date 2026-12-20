/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Scores: a score keeper for board games. A setup screen (players, their
//! names from an on-screen keyboard, the turn timer), then scores per round
//! with totals, a table of the rounds, undo, and whose turn it is with a
//! turn timer (counting up, or down from a limit).

use crate::fonts::{BODY, HUGE, LABEL, SMALL, TITLE};
use crate::widgets::{self, Kind, theme};
use crate::{Canvas, Color, Rect, rgb};

pub const MAX_PLAYERS: usize = 8;
pub const MAX_ROUNDS: usize = 40;
const HISTORY: usize = 64;
pub const NAME_MAX: usize = 12;
/// Points per tap.
pub const STEPS: [i16; 3] = [1, 5, 10];
/// Turn limits in seconds; 0 counts up instead.
pub const LIMITS: [u32; 4] = [0, 30, 60, 120];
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
    limit: u8,
    view: View,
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
    /// A player's card: their turn now.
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
            view: View::Board,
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
        self.scores.iter().take(usize::from(self.round) + 1).map(|r| i32::from(r.get(player).copied().unwrap_or(0))).sum()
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
                self.limit = i.min(LIMITS.len() as u8 - 1);
                self.turn_start_ms = now_ms;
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
                if usize::from(self.round) + 1 < MAX_ROUNDS {
                    self.round += 1;
                    self.push(Op::NextRound);
                }
            }
        }
        false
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
        self.round > 0 || self.scores[0].iter().any(|&s| s != 0)
    }

    fn confirming(&self, now_ms: u32) -> bool {
        self.confirm_until.is_some_and(|until| until.wrapping_sub(now_ms) as i32 > 0)
    }

    /// Seconds into the turn; with a limit, seconds left (negative: over).
    pub fn clock(&self, now_ms: u32) -> i32 {
        let elapsed = (now_ms.wrapping_sub(self.turn_start_ms) / 1000) as i32;
        match LIMITS.get(usize::from(self.limit)).copied().unwrap_or(0) {
            0 => elapsed,
            limit => limit as i32 - elapsed,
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
const LIMIT_SEGMENTS: Rect = Rect::new(470, 124, 320, 56);
const NEXT_TURN: Rect = Rect::new(806, 122, 166, 60);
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
    let cols = players.min(4) as i32;
    let rows = if players > 4 { 2 } else { 1 };
    let w = (AREA.w - (cols - 1) * GAP) / cols;
    let h = (AREA.h - (rows - 1) * GAP) / rows;
    let (col, row) = ((p % 4) as i32, (p / 4) as i32);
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
            t.push(Target::Start);
        }
        Phase::Name(_) => {
            for k in [Target::Back, Target::Space, Target::Backspace, Target::Done] {
                t.push(k);
            }
            for i in 0..KEYS.len() as u8 {
                t.push(Target::Key(i));
            }
        }
        Phase::Play => {
            for k in [Target::Back, Target::NewGame, Target::View(View::Board), Target::View(View::Rounds), Target::NextTurn] {
                t.push(k);
            }
            for i in 0..LIMITS.len() as u8 {
                t.push(Target::Limit(i));
            }
            for i in 0..STEPS.len() as u8 {
                t.push(Target::Step(i));
            }
            for k in [Target::Undo, Target::Players, Target::NextRound] {
                t.push(k);
            }
            if g.view == View::Board {
                for p in 0..n {
                    // Buttons before the cards they sit on.
                    for k in [Target::Minus(p), Target::Plus(p), Target::Player(p)] {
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
        items: [Target; 48],
        len: usize,
    }

    impl Targets {
        pub fn new() -> Self {
            Targets { items: [Target::Back; 48], len: 0 }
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
        Target::Backspace => BACKSPACE,
        Target::Done => DONE,
        Target::View(View::Board) => widgets::segment(VIEWS, 2, 0),
        Target::View(View::Rounds) => widgets::segment(VIEWS, 2, 1),
        Target::Limit(i) => widgets::segment(if g.phase == Phase::Setup { TIMER } else { LIMIT_SEGMENTS }, LIMITS.len() as i32, i32::from(i)),
        Target::NextTurn => NEXT_TURN,
        Target::Player(p) => card(n, usize::from(p)),
        Target::Minus(p) => round_rect(card_buttons(n, usize::from(p))[0]),
        Target::Plus(p) => round_rect(card_buttons(n, usize::from(p))[1]),
        Target::Step(i) => widgets::segment(STEP_SEGMENTS, STEPS.len() as i32, i32::from(i)),
        Target::Undo => UNDO,
        Target::NextRound => NEXT_ROUND,
    }
}

/// The control at (x, y).
pub fn target(g: &Game, x: i32, y: i32) -> Option<Target> {
    targets(g).iter().find(|&t| rect(g, t).contains(x, y))
}

/// `v` in decimal into `buf`; with `sign`, positive numbers get a "+".
fn number(buf: &mut [u8; 12], v: i32, sign: bool) -> &str {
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
    }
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
    widgets::segments(c, TIMER, &["Off", "30s", "1m", "2m"], usize::from(g.limit));
    c.text(&SMALL, TIMER.x, TIMER.bottom() + 30, theme::MUTED, "Counts down each turn;");
    c.text(&SMALL, TIMER.x, TIMER.bottom() + 54, theme::MUTED, "Off counts up.");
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
    let mut buf = [0u8; 12];
    let mut sub = [0u8; 24];
    let round_label = {
        let prefix = b"Round ";
        let mut len = prefix.len();
        sub.get_mut(..len).unwrap_or(&mut []).copy_from_slice(prefix);
        for &b in number(&mut buf, i32::from(g.round) + 1, false).as_bytes() {
            if let Some(slot) = sub.get_mut(len) {
                *slot = b;
                len += 1;
            }
        }
        core::str::from_utf8(sub.get(..len).unwrap_or(&[])).unwrap_or("")
    };
    widgets::top_bar(c, "Scores", round_label, pressed == Some(Target::Back));
    let confirming = g.confirming(now_ms);
    widgets::button(c, NEW_GAME, if confirming { "Tap to clear" } else { "New game" }, if confirming { Kind::Normal } else { Kind::Quiet }, pressed == Some(Target::NewGame));
    if confirming {
        c.round_outline(NEW_GAME, NEW_GAME.h / 2, 2, theme::DANGER);
    }
    widgets::segments(c, VIEWS, &["Board", "Rounds"], if g.view == View::Board { 0 } else { 1 });

    // Whose turn, and the clock.
    widgets::card(c, TURN);
    let turn = usize::from(g.turn);
    c.circle(TURN.x + 34, TURN.y + 40, 14, g.color(turn), 255);
    c.text_fit(&LABEL, TURN.x + 60, TURN.y + 50, 220, theme::TEXT, g.name(turn));
    c.text(&SMALL, TURN.x + 60, TURN.y + 72, theme::MUTED, "to play");
    let secs = g.clock(now_ms);
    let over = LIMITS.get(usize::from(g.limit)).copied().unwrap_or(0) > 0 && secs <= 0;
    c.text(&TITLE, TURN.x + 296, TURN.y + 54, if over { theme::DANGER } else { theme::TEXT }, clock_text(&mut buf, secs));
    widgets::segments(c, LIMIT_SEGMENTS, &["Off", "30s", "1m", "2m"], usize::from(g.limit));
    widgets::button(c, NEXT_TURN, "Next turn", Kind::Primary, pressed == Some(Target::NextTurn));

    match g.view {
        View::Board => draw_board(c, g, pressed),
        View::Rounds => draw_rounds(c, g),
    }

    widgets::segments(c, STEP_SEGMENTS, &["+1", "+5", "+10"], usize::from(g.step));
    widgets::button(c, UNDO, "Undo", Kind::Quiet, pressed == Some(Target::Undo));
    widgets::button(c, PLAYERS, "Players", Kind::Quiet, pressed == Some(Target::Players));
    widgets::button(c, NEXT_ROUND, "Next round", Kind::Primary, pressed == Some(Target::NextRound));
}

fn draw_board(c: &mut Canvas<'_>, g: &Game, pressed: Option<Target>) {
    let n = g.players();
    let mut buf = [0u8; 12];
    for p in 0..n {
        let r = card(n, p);
        let color = g.color(p);
        let name = g.name(p);
        let turn = usize::from(g.turn) == p;
        c.round_rect(r, 22, if turn { theme::CARD_HI } else { theme::CARD }, 255);
        if turn {
            c.round_outline(r, 22, 3, color);
        }
        let total = number(&mut buf, g.total(p), false);
        let [minus, plus] = card_buttons(n, p);
        let this_round = g.round_score(usize::from(g.round), p);
        if r.h > 200 {
            c.circle(r.x + 30, r.y + 36, 10, color, 255);
            c.text_fit(&LABEL, r.x + 50, r.y + 45, r.w - 70, theme::TEXT, name);
            c.text_centered(&HUGE, Rect::new(r.x, r.y + 64, r.w, 100), theme::TEXT, total);
            if this_round != 0 {
                let mut b2 = [0u8; 12];
                c.text_centered(&LABEL, Rect::new(r.x, r.y + 158, r.w, 34), color, number(&mut b2, i32::from(this_round), true));
            }
        } else {
            c.circle(r.x + 26, r.y + 32, 9, color, 255);
            c.text_fit(&BODY, r.x + 44, r.y + 41, r.w - 64, theme::TEXT, name);
            c.text(&TITLE, r.x + 18, r.y + 100, theme::TEXT, total);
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

fn draw_rounds(c: &mut Canvas<'_>, g: &Game) {
    const SHOWN: usize = 5;
    let n = g.players();
    let mut buf = [0u8; 12];
    widgets::card(c, AREA);
    let first_col = 120;
    let col_w = (AREA.w - first_col - 20) / n.max(1) as i32;
    let col = |p: usize| Rect::new(AREA.x + first_col + p as i32 * col_w, 0, col_w, 0);
    // Names.
    c.text(&SMALL, AREA.x + 24, AREA.y + 34, theme::MUTED, "Round");
    for p in 0..n {
        let r = col(p);
        let w = LABEL.width(g.name(p)).min(r.w - 8);
        c.text_fit(&LABEL, r.x + (r.w - w) / 2, AREA.y + 36, r.w - 8, g.color(p), g.name(p));
    }
    c.fill_rect(Rect::new(AREA.x + 20, AREA.y + 48, AREA.w - 40, 1), theme::LINE);
    // The latest rounds.
    let current = usize::from(g.round);
    let first = (current + 1).saturating_sub(SHOWN);
    for (row, round) in (first..=current).enumerate() {
        let y = AREA.y + 52 + row as i32 * 40;
        if round == current {
            c.round_rect(Rect::new(AREA.x + 12, y, AREA.w - 24, 38), 10, theme::CARD_HI, 255);
        }
        c.text(&BODY, AREA.x + 30, y + 28, theme::MUTED, number(&mut buf, round as i32 + 1, false));
        for p in 0..n {
            let r = col(p);
            let v = g.round_score(round, p);
            c.text_centered(&BODY, Rect::new(r.x, y + 2, r.w, 36), if v == 0 { theme::MUTED } else { theme::TEXT }, number(&mut buf, i32::from(v), false));
        }
    }
    // Totals.
    let y = AREA.bottom() - 48;
    c.fill_rect(Rect::new(AREA.x + 20, y, AREA.w - 40, 1), theme::LINE);
    c.text(&LABEL, AREA.x + 24, y + 31, theme::TEXT, "Total");
    for p in 0..n {
        let r = col(p);
        c.text_centered(&LABEL, Rect::new(r.x, y + 4, r.w, 40), theme::TEXT, number(&mut buf, g.total(p), false));
    }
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
        draw(&mut Canvas::new(&mut px, 1024, 600), &g, 0, Some(Target::Rename(1)));
        crate::snapshot::save("scores-setup", &px, 1024, 600);
        g.tap(Target::Rename(1), 0);
        for _ in 0..4 {
            g.tap(Target::Backspace, 0);
        }
        for ch in b"SAM" {
            g.tap(Target::Key(KEYS.iter().position(|k| k == ch).unwrap() as u8), 0);
        }
        draw(&mut Canvas::new(&mut px, 1024, 600), &g, 0, Some(Target::Key(3)));
        crate::snapshot::save("scores-name", &px, 1024, 600);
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
        g.tap(Target::Players, 0);
        g.tap(Target::AddPlayer, 0);
        g.tap(Target::AddPlayer, 0);
        g.tap(Target::Limit(1), 0);
        g.tap(Target::Start, 0);
        draw(&mut Canvas::new(&mut px, 1024, 600), &g, 34_000, None);
        crate::snapshot::save("scores-six", &px, 1024, 600);
        g.tap(Target::View(View::Rounds), 0);
        draw(&mut Canvas::new(&mut px, 1024, 600), &g, 0, None);
        crate::snapshot::save("scores-rounds", &px, 1024, 600);
    }
}
