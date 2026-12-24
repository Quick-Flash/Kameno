/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Console tabs for games in /ROMS.

use alloc::vec::Vec;
use core::cell::UnsafeCell;

use frame_ui::Canvas;
use frame_ui::screens::library::{self, Model, PAGE, Tab};
use kameno_protocol::file_ops::FILE_PATH_MAX_LEN;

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

struct State {
    tab: Tab,
    // One PSRAM-backed list per tab. Reuse capacity across refreshes.
    games: [Vec<Entry>; 4],
    /// First row shown, within the current tab.
    scroll: usize,
    loaded: bool,
    message: &'static str,
    /// A game was asked for and is loading: further taps on games are
    /// ignored (each would restart it), and the screen says so.
    starting: bool,
}

struct RenderOnly(UnsafeCell<State>);
// SAFETY: only the render task uses this module (see `library`).
unsafe impl Sync for RenderOnly {}
static LIBRARY: RenderOnly = RenderOnly(UnsafeCell::new(State {
    tab: Tab::Nes,
    games: [const { Vec::new() }; 4],
    scroll: 0,
    loaded: false,
    message: "",
    starting: false,
}));

fn library() -> &'static mut State {
    // SAFETY: only the render task calls this module, one function at a time.
    unsafe { &mut *LIBRARY.0.get() }
}

fn tab_for(system: GameSystem) -> Tab {
    match system {
        GameSystem::Nes => Tab::Nes,
        GameSystem::GameBoy => Tab::GameBoy,
        GameSystem::Gba => Tab::Gba,
        GameSystem::Pico8 => Tab::Pico8,
    }
}

/// Read `/ROMS` again (on entering the screen). Opens on the tab of the
/// running console, else the first tab that has games.
pub async fn refresh() {
    let s = library();
    for games in &mut s.games {
        games.clear();
    }
    let mut start = 0u16;
    let mut message = "No SD card, or it is busy. Try again in a moment.";
    let mut path = [0u8; FILE_PATH_MAX_LEN];
    let dir = b"/ROMS";
    if let Some(d) = path.get_mut(..dir.len()) {
        d.copy_from_slice(dir);
    }
    // The folder also holds saves: read on until every game is in.
    'pages: loop {
        let Some(reply) = crate::files::list(ListRequest {
            path,
            path_len: dir.len(),
            start_index: start,
        })
        .await
        else {
            break;
        };
        if !reply.ok {
            break;
        }
        for e in reply.entries.iter().take(reply.count).filter(|e| !e.is_dir) {
            let name = e.name.get(..usize::from(e.name_len)).unwrap_or(&[]);
            if let Some(system) = Kind::of(name).and_then(Kind::game) {
                let games = &mut s.games[tab_for(system) as usize];
                if games.try_reserve(1).is_err() {
                    message = "Not enough memory to list all games.";
                    break 'pages;
                }
                games.push(*e);
            }
        }
        if !reply.has_more {
            message = "";
            break;
        }
        if reply.next_start_index <= start {
            message = "Too many files to list all games.";
            break;
        }
        start = reply.next_start_index;
    }
    {
        s.scroll = 0;
        s.loaded = true;
        s.starting = false;
        s.message = message;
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
        let tabs = [Tab::Nes, Tab::GameBoy, Tab::Gba, Tab::Pico8];
        s.tab = running.or_else(|| tabs.into_iter().find(|tab| !s.games[*tab as usize].is_empty())).unwrap_or(s.tab);
    }
}

fn with_model<R>(state: &State, use_model: impl FnOnce(&Model<'_>) -> R) -> R {
    let mut buffers = [[0; 64]; PAGE];
    let mut names = [""; PAGE];
    let games = &state.games[state.tab as usize];
    let total = games.len();
    let running_name = crate::games::running_rom();
    let running = running_name.and_then(|(system, name)| {
        if tab_for(system) != state.tab {
            return None;
        }
        games.iter().position(|e| {
            let file = e.name.get(..usize::from(e.name_len)).unwrap_or(&[]);
            crate::files::SaveName::for_game(file, system)
                .is_some_and(|file| file.as_str() == name.as_str())
        })
    });
    let mut shown = 0;
    for ((buffer, name), game) in buffers
        .iter_mut()
        .zip(&mut names)
        .zip(games.iter().skip(state.scroll))
    {
        let file = game.name.get(..usize::from(game.name_len)).unwrap_or(&[]);
        *name = library::title(file, buffer);
        shown += 1;
    }
    let message = if state.starting {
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

/// The game that was loading did not start.
pub fn start_failed() {
    let state = library();
    state.starting = false;
    state.message = "Could not start that game.";
}

pub fn draw(canvas: &mut Canvas<'_>) {
    with_model(library(), |model| library::draw(canvas, model));
}

pub async fn tap(x: i32, y: i32) -> Action {
    use library::Action as Hit;

    let (hit, game) = {
        let state = library();
        let hit = with_model(state, |model| library::hit(model, x, y));
        let game = match hit {
            Some(Hit::Open(i)) if !state.starting => state.games[state.tab as usize].get(i).copied(),
            _ => None,
        };
        (hit, game)
    };
    match (hit, game) {
        (Some(Hit::Tab(tab)), _) => {
            let s = library();
            s.tab = tab;
            s.scroll = 0;
        }
        (Some(Hit::Scroll(scroll)), _) => library().scroll = scroll,
        (Some(Hit::Back), _) => return Action::Back,
        (Some(Hit::Resume), _) => return Action::Resume,
        (Some(Hit::Open(_)), Some(game)) => {
            if crate::files::start_rom(&game).await {
                library().starting = true;
                return Action::Started;
            }
            library().message = "Could not start that game.";
        }
        _ => {}
    }
    Action::None
}
