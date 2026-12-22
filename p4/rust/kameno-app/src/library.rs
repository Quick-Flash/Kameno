/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The game library: the ROMs in `/ROMS`, one screen for NES games and one
//! for Game Boy games. Tapping a game starts it (the SD owner loads it,
//! `files::start_rom`); the emulator then shows it.

use core::cell::UnsafeCell;

use frame_ui::Canvas;
use frame_ui::screens::library::{self, Model, PAGE, Tab};
use kameno_protocol::file_ops::{FILE_LIST_PAGE_MAX, FILE_PATH_MAX_LEN};

use crate::files::{Entry, GameSystem, Kind, ListRequest};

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

/// The state, and the list `refresh` reads into: in PSRAM (5 KB each),
/// allocated on first use.
struct Library {
    state: State,
    loading: [Option<Entry>; MAX_GAMES],
}

struct RenderOnly(UnsafeCell<Option<&'static mut Library>>);
// SAFETY: only the render task uses this module (see `library`).
unsafe impl Sync for RenderOnly {}
static LIBRARY: RenderOnly = RenderOnly(UnsafeCell::new(None));

/// The library. Only the render task calls this module, one function at a
/// time, and each takes this once: so one reference is live at a time.
fn library() -> &'static mut Library {
    // SAFETY: as above, nothing else reads or writes LIBRARY meanwhile.
    let slot = unsafe { &mut *LIBRARY.0.get() };
    slot.get_or_insert_with(new_library)
}

#[inline(never)]
fn new_library() -> &'static mut Library {
    let mut b = alloc::boxed::Box::<Library>::new_uninit();
    let p = b.as_mut_ptr();
    // SAFETY: every field is written before `assume_init`, in place (5 KB
    // arrays never pass through the stack).
    unsafe {
        let games = (&raw mut (*p).state.games).cast::<Option<Entry>>();
        let loading = (&raw mut (*p).loading).cast::<Option<Entry>>();
        for i in 0..MAX_GAMES {
            games.add(i).write(None);
            loading.add(i).write(None);
        }
        (&raw mut (*p).state.tab).write(Tab::Nes);
        (&raw mut (*p).state.count).write(0);
        (&raw mut (*p).state.scroll).write(0);
        (&raw mut (*p).state.loaded).write(false);
        (&raw mut (*p).state.message).write("");
        (&raw mut (*p).state.starting).write(None);
        alloc::boxed::Box::leak(b.assume_init())
    }
}

fn kind_of(e: &Entry) -> Option<Kind> {
    Kind::of(e.name.get(..usize::from(e.name_len)).unwrap_or(&[]))
}

fn in_tab(e: &Entry, tab: Tab) -> bool {
    matches!(
        (kind_of(e).and_then(Kind::game), tab),
        (Some(GameSystem::Nes), Tab::Nes)
            | (Some(GameSystem::GameBoy), Tab::GameBoy)
            | (Some(GameSystem::Gba), Tab::Gba)
            | (Some(GameSystem::Pico8), Tab::Pico8)
    )
}

/// The `index`-th game of `tab`.
fn nth(state: &State, tab: Tab, index: usize) -> Option<Entry> {
    state
        .games
        .iter()
        .take(state.count)
        .flatten()
        .filter(|e| in_tab(e, tab))
        .nth(index)
        .copied()
}

fn tab_len(state: &State, tab: Tab) -> usize {
    state
        .games
        .iter()
        .take(state.count)
        .flatten()
        .filter(|e| in_tab(e, tab))
        .count()
}

/// Read `/ROMS` again (on entering the screen). Opens on the tab of the
/// running console, else the first tab that has games.
pub async fn refresh() {
    let lib = library();
    let games = &mut lib.loading;
    games.fill(None);
    let mut count = 0;
    let mut start = 0u16;
    let mut ok = false;
    let mut path = [0u8; FILE_PATH_MAX_LEN];
    let dir = b"/ROMS";
    if let Some(d) = path.get_mut(..dir.len()) {
        d.copy_from_slice(dir);
    }
    // The folder also holds saves: read on until every game is in.
    while count < MAX_GAMES {
        let Some(reply) = crate::files::list(ListRequest {
            path,
            path_len: dir.len(),
            start_index: start,
        })
        .await
        else {
            break;
        };
        ok |= reply.ok;
        for e in reply.entries.iter().take(reply.count) {
            if !e.is_dir
                && kind_of(e).and_then(Kind::game).is_some()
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
    {
        let s = &mut lib.state;
        s.games.copy_from_slice(&lib.loading);
        s.count = count;
        s.scroll = 0;
        s.loaded = true;
        s.starting = None;
        s.message = if !ok {
            "No SD card, or it is busy. Try again in a moment."
        } else {
            ""
        };
        let running = if crate::nes::RUNNING.load(core::sync::atomic::Ordering::Acquire) {
            Some(Tab::Nes)
        } else if crate::gameboy::RUNNING.load(core::sync::atomic::Ordering::Acquire) {
            Some(Tab::GameBoy)
        } else if crate::gba::RUNNING.load(core::sync::atomic::Ordering::Acquire) {
            Some(Tab::Gba)
        } else if crate::pico8::RUNNING.load(core::sync::atomic::Ordering::Acquire) {
            Some(Tab::Pico8)
        } else {
            None
        };
        let fallback = if tab_len(&s, Tab::Nes) == 0 {
            if tab_len(&s, Tab::GameBoy) > 0 {
                Tab::GameBoy
            } else if tab_len(&s, Tab::Gba) > 0 {
                Tab::Gba
            } else if tab_len(&s, Tab::Pico8) > 0 {
                Tab::Pico8
            } else {
                s.tab
            }
        } else {
            s.tab
        };
        s.tab = running.unwrap_or(fallback);
    }
}

fn with_model<R>(state: &State, use_model: impl FnOnce(&Model<'_>) -> R) -> R {
    let mut buffers = [[0; 64]; PAGE];
    let mut names = [""; PAGE];
    let games = state
        .games
        .iter()
        .take(state.count)
        .flatten()
        .filter(|e| in_tab(e, state.tab));
    let total = games.clone().count();
    let running_name = crate::games::running_rom();
    let running = running_name.and_then(|(system, name)| {
        let tab_system = match state.tab {
            Tab::Nes => GameSystem::Nes,
            Tab::GameBoy => GameSystem::GameBoy,
            Tab::Gba => GameSystem::Gba,
            Tab::Pico8 => GameSystem::Pico8,
        };
        if system != tab_system {
            return None;
        }
        games.clone().position(|e| {
            let file = e.name.get(..usize::from(e.name_len)).unwrap_or(&[]);
            crate::files::SaveName::for_game(file, system)
                .is_some_and(|file| file.as_str() == name.as_str())
        })
    });
    let mut shown = 0;
    for ((buffer, name), game) in buffers
        .iter_mut()
        .zip(&mut names)
        .zip(games.skip(state.scroll))
    {
        *name = display_name(game, buffer);
        shown += 1;
    }
    let message = if state.starting.is_some() {
        "Loading game..."
    } else if !state.loaded {
        "Reading the SD card..."
    } else {
        state.message
    };
    use_model(&Model {
        tab: state.tab,
        names: &names[..shown],
        total,
        scroll: state.scroll,
        running,
        can_resume: crate::games::running_system().is_some(),
        message,
        pressed: None,
    })
}

pub fn draw(canvas: &mut Canvas<'_>) {
    with_model(&library().state, |model| library::draw(canvas, model));
}

/// The name without its extension, at most 60 characters.
fn display_name<'a>(e: &Entry, buf: &'a mut [u8; 64]) -> &'a str {
    let name = e.name.get(..usize::from(e.name_len)).unwrap_or(&[]);
    let stem = name
        .iter()
        .rposition(|&c| c == b'.')
        .map_or(name, |dot| name.get(..dot).unwrap_or(name));
    let n = stem.len().min(60);
    for (d, &c) in buf.iter_mut().zip(stem.iter().take(n)) {
        *d = if c.is_ascii_graphic() || c == b' ' {
            if c == b'_' { b' ' } else { c }
        } else {
            b'?'
        };
    }
    core::str::from_utf8(buf.get(..n).unwrap_or(&[])).unwrap_or("?")
}

pub async fn tap(x: i32, y: i32) -> Action {
    use library::Action as Hit;

    let (hit, game) = {
        let state = &library().state;
        let hit = with_model(state, |model| library::hit(model, x, y));
        let game = match hit {
            Some(Hit::Open(i)) if state.starting.is_none() => nth(state, state.tab, i),
            _ => None,
        };
        (hit, game)
    };
    match (hit, game) {
        (Some(Hit::Tab(tab)), _) => {
            let s = &mut library().state;
            s.tab = tab;
            s.scroll = 0;
        }
        (Some(Hit::Scroll(scroll)), _) => library().state.scroll = scroll,
        (Some(Hit::Back), _) => return Action::Back,
        (Some(Hit::Resume), _) => return Action::Resume,
        (Some(Hit::Open(_)), Some(game)) => {
            if crate::files::start_rom(&game).await {
                library().state.starting = Some(game);
                return Action::Started;
            }
            library().state.message = "Could not start that game.";
        }
        _ => {}
    }
    Action::None
}
