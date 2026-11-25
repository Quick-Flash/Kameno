/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The game library: the ROMs in `/ROMS`, one screen for NES games and one
//! for Game Boy games. Tapping a game starts it (the SD owner loads it,
//! `files::start_rom`); the emulator then shows it.

use core::cell::RefCell;

use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embedded_graphics::mono_font::MonoTextStyle;
use embedded_graphics::mono_font::ascii::FONT_10X20;
use embedded_graphics::pixelcolor::{Rgb565, RgbColor, WebColors};
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyle, Rectangle, RoundedRectangle};
use embedded_graphics::text::{Alignment, Text};
use platform_idf::board::FrameBuffer;
use supren_protocol::file_ops::{FILE_LIST_PAGE_MAX, FILE_PATH_MAX_LEN};

use crate::files::{Entry, Kind, ListRequest};

/// Which console's games are shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Nes,
    GameBoy,
}

/// What a tap did.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    None,
    /// Back to the settings screen.
    Back,
    /// A game was asked for; the emulator shows it once loaded.
    Started,
    /// Return to the game already running.
    Resume,
}

/// Most games listed (two listing pages).
const MAX_GAMES: usize = 2 * FILE_LIST_PAGE_MAX;
const ROWS: usize = 8;
const ROW_TOP: i32 = 140;
const ROW_HEIGHT: i32 = 50;

#[derive(Clone)]
struct State {
    tab: Tab,
    games: [Option<Entry>; MAX_GAMES],
    count: usize,
    /// First row shown, within the current tab.
    scroll: usize,
    loaded: bool,
    message: &'static str,
    /// A game was asked for and is loading: further taps on games are
    /// ignored (each would restart it), and the screen says so.
    starting: Option<Entry>,
}

static STATE: Mutex<CriticalSectionRawMutex, RefCell<State>> = Mutex::new(RefCell::new(State {
    tab: Tab::Nes,
    games: [None; MAX_GAMES],
    count: 0,
    scroll: 0,
    loaded: false,
    message: "",
    starting: None,
}));

fn kind_of(e: &Entry) -> Option<Kind> {
    Kind::of(e.name.get(..usize::from(e.name_len)).unwrap_or(&[]))
}

fn in_tab(e: &Entry, tab: Tab) -> bool {
    matches!((kind_of(e), tab), (Some(Kind::Nes), Tab::Nes) | (Some(Kind::GameBoy), Tab::GameBoy))
}

/// The `index`-th game of `tab`.
fn nth(state: &State, tab: Tab, index: usize) -> Option<Entry> {
    state.games.iter().take(state.count).flatten().filter(|e| in_tab(e, tab)).nth(index).copied()
}

fn tab_len(state: &State, tab: Tab) -> usize {
    state.games.iter().take(state.count).flatten().filter(|e| in_tab(e, tab)).count()
}

/// Read `/ROMS` again (on entering the screen). Opens on the tab of the
/// running console, else the first tab that has games.
pub async fn refresh() {
    let mut games = [None; MAX_GAMES];
    let mut count = 0;
    let mut start = 0u16;
    let mut ok = false;
    let mut path = [0u8; FILE_PATH_MAX_LEN];
    let dir = b"/ROMS";
    if let Some(d) = path.get_mut(..dir.len()) {
        d.copy_from_slice(dir);
    }
    for _ in 0..2 {
        let Some(reply) = crate::files::list(ListRequest { path, path_len: dir.len(), start_index: start }).await else { break };
        ok |= reply.ok;
        for e in reply.entries.iter().take(reply.count) {
            if !e.is_dir && matches!(kind_of(e), Some(Kind::Nes | Kind::GameBoy))
                && let Some(slot) = games.get_mut(count)
            {
                *slot = Some(*e);
                count += 1;
            }
        }
        if !reply.has_more {
            break;
        }
        start = reply.next_start_index;
    }
    STATE.lock(|s| {
        let mut s = s.borrow_mut();
        s.games = games;
        s.count = count;
        s.scroll = 0;
        s.loaded = true;
        s.starting = None;
        s.message = if !ok { "No SD card, or it is busy. Try again in a moment." } else { "" };
        let running = if crate::nes::RUNNING.load(core::sync::atomic::Ordering::Acquire) {
            Some(Tab::Nes)
        } else if crate::gameboy::RUNNING.load(core::sync::atomic::Ordering::Acquire) {
            Some(Tab::GameBoy)
        } else {
            None
        };
        s.tab = running.unwrap_or(if tab_len(&s, Tab::Nes) == 0 && tab_len(&s, Tab::GameBoy) > 0 { Tab::GameBoy } else { s.tab });
    });
}

#[derive(Clone, Copy)]
enum Button {
    Tab(Tab),
    Row(usize),
    Up,
    Down,
    Back,
    Resume,
}

fn rect(b: Button) -> Rectangle {
    let r = |x, y, w, h| Rectangle::new(Point::new(x, y), Size::new(w, h));
    match b {
        Button::Tab(Tab::Nes) => r(60, 60, 220, 56),
        Button::Tab(Tab::GameBoy) => r(300, 60, 220, 56),
        Button::Row(i) => r(60, ROW_TOP + i as i32 * ROW_HEIGHT, 760, ROW_HEIGHT as u32 - 6),
        Button::Up => r(850, ROW_TOP, 114, 120),
        Button::Down => r(850, ROW_TOP + 280, 114, 120),
        Button::Back => r(60, 532, 200, 56),
        Button::Resume => r(764, 532, 200, 56),
    }
}

fn buttons(state: &State) -> impl Iterator<Item = Button> + '_ {
    let rows = tab_len(state, state.tab).saturating_sub(state.scroll).min(ROWS);
    [Button::Tab(Tab::Nes), Button::Tab(Tab::GameBoy), Button::Back]
        .into_iter()
        .chain((0..rows).map(Button::Row))
        .chain((state.scroll > 0).then_some(Button::Up))
        .chain((state.scroll + ROWS < tab_len(state, state.tab)).then_some(Button::Down))
        .chain(crate::screen_demo::game_running().then_some(Button::Resume))
}

pub fn draw(fb: &mut FrameBuffer<'_>) {
    // Copy the state out: the lock is a critical section (interrupts off),
    // and drawing the whole screen inside it trips the interrupt watchdog.
    let s = STATE.lock(|s| s.borrow().clone());
    {
        fb.fill(Rgb565::new(2, 4, 6).into_storage());
        let white = MonoTextStyle::new(&FONT_10X20, Rgb565::WHITE);
        let grey = MonoTextStyle::new(&FONT_10X20, Rgb565::CSS_GRAY);
        let _ = Text::new("Games", Point::new(60, 40), white).draw(fb);
        let face = PrimitiveStyle::with_fill(Rgb565::new(4, 10, 12));
        let chosen = PrimitiveStyle::with_fill(Rgb565::new(6, 22, 14));
        for b in buttons(&s) {
            let r = rect(b);
            let style = match b {
                Button::Tab(t) if t == s.tab => chosen,
                _ => face,
            };
            let _ = RoundedRectangle::with_equal_corners(r, Size::new(12, 12)).into_styled(style).draw(fb);
            let mut name_buf = [0u8; 64];
            let caption: &str = match b {
                Button::Tab(Tab::Nes) => "NES",
                Button::Tab(Tab::GameBoy) => "Game Boy",
                Button::Up => "^",
                Button::Down => "v",
                Button::Back => "Back",
                Button::Resume => "Resume game",
                Button::Row(i) => {
                    let Some(e) = nth(&s, s.tab, s.scroll + i) else { continue };
                    display_name(&e, &mut name_buf)
                }
            };
            let (pos, align) = match b {
                Button::Row(_) => (r.top_left + Point::new(18, r.size.height as i32 / 2 + 7), Alignment::Left),
                _ => (r.center() + Point::new(0, 7), Alignment::Center),
            };
            let _ = Text::with_alignment(caption, pos, white, align).draw(fb);
        }
        let empty = s.loaded && tab_len(&s, s.tab) == 0;
        let mut starting_buf = [0u8; 64];
        let mut starting_line = Line { buf: [0; 96], len: 0 };
        if let Some(e) = s.starting.as_ref() {
            use core::fmt::Write;
            let _ = write!(starting_line, "Starting {}...", display_name(e, &mut starting_buf));
        }
        let note = if s.starting.is_some() {
            starting_line.as_str()
        } else if !s.message.is_empty() {
            s.message
        } else if !s.loaded {
            "Reading the SD card..."
        } else if empty {
            match s.tab {
                Tab::Nes => "No NES games yet: send .nes files with the Supren app.",
                Tab::GameBoy => "No Game Boy games yet: send .gb or .gbc files with the Supren app.",
            }
        } else {
            ""
        };
        let at = if s.starting.is_some() { Point::new(60, 522) } else { Point::new(60, ROW_TOP + 30) };
        let _ = Text::new(note, at, if s.starting.is_some() { white } else { grey }).draw(fb);
    }
}

/// The name without its extension, at most 60 characters.
fn display_name<'a>(e: &Entry, buf: &'a mut [u8; 64]) -> &'a str {
    let name = e.name.get(..usize::from(e.name_len)).unwrap_or(&[]);
    let stem = name.iter().rposition(|&c| c == b'.').map_or(name, |dot| name.get(..dot).unwrap_or(name));
    let n = stem.len().min(60);
    for (d, &c) in buf.iter_mut().zip(stem.iter().take(n)) {
        *d = if c.is_ascii_graphic() || c == b' ' { if c == b'_' { b' ' } else { c } } else { b'?' };
    }
    core::str::from_utf8(buf.get(..n).unwrap_or(&[])).unwrap_or("?")
}

pub async fn tap(x: i32, y: i32) -> Action {
    let p = Point::new(x, y);
    let (hit, game) = STATE.lock(|s| {
        let s = s.borrow();
        let hit = buttons(&s).find(|&b| rect(b).contains(p));
        let game = match hit {
            Some(Button::Row(i)) => nth(&s, s.tab, s.scroll + i),
            _ => None,
        };
        (hit, game)
    });
    let page = |delta: isize| {
        STATE.lock(|s| {
            let mut s = s.borrow_mut();
            let max = tab_len(&s, s.tab).saturating_sub(ROWS);
            s.scroll = (s.scroll as isize + delta).clamp(0, max as isize) as usize;
        })
    };
    match hit {
        Some(Button::Tab(t)) => {
            STATE.lock(|s| {
                let mut s = s.borrow_mut();
                s.tab = t;
                s.scroll = 0;
            });
            Action::None
        }
        Some(Button::Up) => {
            page(-(ROWS as isize));
            Action::None
        }
        Some(Button::Down) => {
            page(ROWS as isize);
            Action::None
        }
        Some(Button::Back) => Action::Back,
        Some(Button::Resume) => Action::Resume,
        Some(Button::Row(_)) if STATE.lock(|s| s.borrow().starting.is_some()) => Action::None,
        Some(Button::Row(_)) => match game {
            Some(e) if crate::files::start_rom(&e).await => {
                STATE.lock(|s| s.borrow_mut().starting = Some(e));
                Action::Started
            }
            _ => {
                STATE.lock(|s| s.borrow_mut().message = "Could not start that game.");
                Action::None
            }
        },
        None => Action::None,
    }
}

/// A line of text built with `write!`.
struct Line {
    buf: [u8; 96],
    len: usize,
}

impl core::fmt::Write for Line {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        let n = text.len().min(self.buf.len() - self.len);
        if let (Some(d), Some(src)) = (self.buf.get_mut(self.len..self.len + n), text.as_bytes().get(..n)) {
            d.copy_from_slice(src);
        }
        self.len += n;
        Ok(())
    }
}

impl Line {
    fn as_str(&self) -> &str {
        core::str::from_utf8(self.buf.get(..self.len).unwrap_or(&[])).unwrap_or("")
    }
}
