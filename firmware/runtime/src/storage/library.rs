/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The games in /ROMS: all, by console, and by group.

use alloc::vec::Vec;
use core::cell::UnsafeCell;

use frame_ui::Canvas;
use frame_ui::screens::library::{self, List, Model, PAGE, TABS, Tab};
use kameno_protocol::file_ops::FILE_PATH_MAX_LEN;

use crate::storage::files::{Entry, Folder, GameSystem, Kind, ListRequest, Path, ReadBlock};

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
    /// Choose the games of [`to_change`].
    Change,
}

/// A group came from the phone: list them again.
pub static GROUPS_CHANGED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

struct State {
    list: List,
    // One PSRAM-backed list per tab. Reuse capacity across refreshes.
    games: [Vec<Entry>; TABS.len()],
    groups: Vec<Folder>,
    /// The group whose games are to be chosen; `None`: a new one.
    change: Option<Folder>,
    /// The games listed, by name: their console, and place there.
    shown: Vec<(Tab, usize)>,
    /// To read a group's file into, in PSRAM.
    block: Option<&'static mut ReadBlock>,
    /// First game shown, and first row on the left.
    scroll: usize,
    row: usize,
    loaded: bool,
    message: &'static str,
    /// A game was asked for and is loading: further taps on games are
    /// ignored (each would restart it), and the screen says so.
    starting: bool,
    /// What the finger is on.
    pressed: Option<library::Target>,
    /// Where the lists were when the finger went down.
    anchor: (usize, usize),
}

struct RenderOnly(UnsafeCell<State>);
// SAFETY: only the render task uses this module (see `library`).
unsafe impl Sync for RenderOnly {}
static LIBRARY: RenderOnly = RenderOnly(UnsafeCell::new(State {
    list: List::All,
    games: [const { Vec::new() }; TABS.len()],
    groups: Vec::new(),
    change: None,
    shown: Vec::new(),
    block: None,
    scroll: 0,
    row: 0,
    loaded: false,
    message: "",
    starting: false,
    pressed: None,
    anchor: (0, 0),
}));

fn library() -> &'static mut State {
    // SAFETY: only the render task calls this module, one function at a time.
    unsafe { &mut *LIBRARY.0.get() }
}

pub fn tab_for(system: GameSystem) -> Tab {
    match system {
        GameSystem::Nes => Tab::Nes,
        GameSystem::GameBoy => Tab::GameBoy,
        GameSystem::Gba => Tab::Gba,
        GameSystem::Pico8 => Tab::Pico8,
        GameSystem::Snes => Tab::Snes,
        #[cfg(feature = "ps1")]
        GameSystem::Ps1 => Tab::Ps1,
        // No sheet is listed without the feature.
        #[cfg(not(feature = "ps1"))]
        GameSystem::Ps1 => Tab::Snes,
    }
}

/// Most games listed.
pub const MAX_GAMES: usize = 512;
/// Most groups.
pub const MAX_GROUPS: usize = 32;

/// Take the memory for groups, before a game takes its own: later, it
/// would lie in the space the largest ROMs need.
pub fn init() {
    let s = library();
    // SAFETY: all-zero bytes are a valid `ReadBlock`.
    s.block = Some(alloc::boxed::Box::leak(unsafe { alloc::boxed::Box::<ReadBlock>::new_zeroed().assume_init() }));
    s.groups.reserve_exact(MAX_GROUPS);
    s.shown.reserve_exact(MAX_GAMES);
}

fn file(e: &Entry) -> &[u8] {
    e.name.get(..usize::from(e.name_len)).unwrap_or(&[])
}

impl State {
    /// Game `i` of the list in front.
    fn game(&self, i: usize) -> Option<(Tab, &Entry)> {
        let (tab, at) = *self.shown.get(i)?;
        Some((tab, self.games[tab as usize].get(at)?))
    }

    /// List the games of `list` (all, when that group is gone), by name.
    async fn show(&mut self, list: List) {
        self.scroll = 0;
        self.shown.clear();
        self.list = match list {
            List::Group(i) if i >= self.groups.len() => List::All,
            list => list,
        };
        let (shown, games) = (&mut self.shown, &self.games);
        let mut put = |game| {
            if shown.len() < shown.capacity() && !shown.contains(&game) {
                shown.push(game);
            }
        };
        match self.list {
            List::All => TABS.into_iter().for_each(|tab| (0..games[tab as usize].len()).for_each(|i| put((tab, i)))),
            List::Console(tab) => (0..games[tab as usize].len()).for_each(|i| put((tab, i))),
            List::Group(i) => {
                let Some(path) = Path::join(&[Kind::Group.dir(), self.groups[i].as_str()]) else { return };
                let Some(block) = self.block.as_mut() else { return };
                let Ok((_, len)) = crate::storage::files::read_into(&path, 0, block).await else {
                    self.message = "Could not read that group.";
                    return;
                };
                for name in block.bytes().get(..len).unwrap_or(&[]).split(|&b| b == b'\n').filter_map(crate::storage::files::list_line) {
                    let place = |tab: Tab| Some((tab, games[tab as usize].iter().position(|e| file(e).eq_ignore_ascii_case(name))?));
                    if let Some(game) = TABS.into_iter().find_map(place) {
                        put(game);
                    }
                }
            }
        }
        let games = &self.games;
        self.shown.sort_unstable_by(|a, b| {
            let name = |&(tab, i): &(Tab, usize)| games[tab as usize].get(i).map_or(&[][..], file);
            let (mut x, mut y) = ([0; 64], [0; 64]);
            crate::storage::files::by_name(library::title(name(a), &mut x), library::title(name(b), &mut y)).then(a.0.cmp(&b.0))
        });
    }
}

/// Every game's file, by name, for choosing a group's.
pub async fn each_game(mut each: impl FnMut(&[u8])) {
    let s = library();
    s.show(List::All).await;
    (0..s.shown.len()).filter_map(|i| s.game(i)).for_each(|(_, e)| each(file(e)));
}

pub fn groups() -> &'static [Folder] {
    &library().groups
}

/// The group whose games are to be chosen; `None`: a new one.
pub fn to_change() -> Option<Folder> {
    library().change
}

/// The next [`refresh`] shows this group (all games, if there is none).
pub fn show_group(group: Folder) {
    let s = library();
    s.change = Some(group);
    s.list = List::All;
}

/// Read `/ROMS` again (on entering the screen). What was listed stays.
pub async fn refresh() {
    let s = library();
    for games in &mut s.games {
        games.clear();
    }
    let wanted = s.change.take();
    let group = match s.list {
        List::Group(i) => s.groups.get(i).copied(),
        _ => wanted,
    };
    s.groups.clear();
    let mut start = 0u16;
    let mut message = "No SD card, or it is busy. Try again in a moment.";
    let mut path = [0u8; FILE_PATH_MAX_LEN];
    let dir = b"/ROMS";
    if let Some(d) = path.get_mut(..dir.len()) {
        d.copy_from_slice(dir);
    }
    // The folder also holds saves: read on until every game is in.
    'pages: loop {
        let Some(reply) = crate::storage::files::list(ListRequest {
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
            if Kind::of(name) == Some(Kind::Group) {
                let group = Folder::from_name(name);
                if group.as_str().as_bytes() == name && s.groups.len() < s.groups.capacity() {
                    s.groups.push(group);
                }
            } else if let Some(system) = Kind::of(name).and_then(Kind::game) {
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
    s.loaded = true;
    s.starting = false;
    s.pressed = None;
    s.message = message;
    s.groups.sort_unstable_by(|a, b| crate::storage::files::by_name(a.as_str(), b.as_str()));
    let group = group.and_then(|g| s.groups.iter().position(|other| other.as_str().eq_ignore_ascii_case(g.as_str())));
    let list = match (group, s.list) {
        (Some(i), _) => List::Group(i),
        (None, List::Group(_)) => List::All,
        (None, list) => list,
    };
    let scroll = s.scroll;
    let same = list == s.list;
    s.show(list).await;
    if same && scroll < s.shown.len() {
        s.scroll = scroll;
    }
    // A group just made is in view on the left.
    if let List::Group(i) = list && !same {
        s.row = library::row_for(i, s.row, s.groups.len());
    }
    s.row = s.row.min(library::last_row_of(s.groups.len()));
}

/// Not inlined: its buffers would stay in the render task's frame.
#[inline(never)]
fn with_model<R>(state: &State, use_model: impl FnOnce(&Model<'_>) -> R) -> R {
    let mut buffers = [[0; 64]; PAGE];
    let mut names = [""; PAGE];
    let mut systems = [Tab::Nes; PAGE];
    let total = state.shown.len();
    let running_name = crate::games::running_rom();
    let running = running_name.and_then(|(system, name)| {
        (0..total).filter_map(|i| state.game(i)).position(|(tab, e)| {
            tab == tab_for(system) && crate::storage::files::SaveName::for_game(file(e), system)
                .is_some_and(|file| file.as_str() == name.as_str())
        })
    });
    let mut shown = 0;
    for ((buffer, name), (system, (tab, game))) in buffers
        .iter_mut()
        .zip(&mut names)
        .zip(systems.iter_mut().zip((state.scroll..total).filter_map(|i| state.game(i))))
    {
        *system = tab;
        *name = library::title(file(game), buffer);
        shown += 1;
    }
    let message = if state.starting {
        "Loading game..."
    } else if !state.loaded {
        "Reading the SD card..."
    } else {
        state.message
    };
    let mut groups = [""; MAX_GROUPS];
    groups.iter_mut().zip(&state.groups).for_each(|(name, g)| *name = g.title());
    let counts = TABS.map(|tab| state.games[tab as usize].len());
    use_model(&Model {
        list: state.list,
        groups: groups.get(..state.groups.len()).unwrap_or(&[]),
        all: counts.iter().sum(),
        counts,
        row: state.row,
        names: &names[..shown],
        systems: &systems[..shown],
        total,
        scroll: state.scroll,
        running,
        can_resume: crate::games::running_system().is_some(),
        message,
        pressed: state.pressed,
    })
}

/// A game was chosen here, and has not come up yet.
pub fn starting() -> bool {
    library().starting
}

/// Free the lists for a game, which may need all memory: they grow with the
/// card. [`refresh`] reads them again.
pub fn release() {
    let state = library();
    state.games = [const { Vec::new() }; TABS.len()];
    // At its most from the start (`init`): it only fills what it has.
    state.shown.clear();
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

/// A finger went down at (x, y).
pub fn press(x: i32, y: i32) {
    let state = library();
    state.pressed = with_model(state, |model| library::target(model, x, y));
    state.anchor = (state.scroll, state.row);
}

/// The finger that went down at `start` has moved `dy`: no longer a tap,
/// and on the list it scrolls it. True when the screen changed.
pub fn drag(start: (i32, i32), dy: i32) -> bool {
    let state = library();
    let released = state.pressed.take().is_some();
    let before = (state.scroll, state.row);
    match library::dragged(state.shown.len(), state.groups.len(), state.anchor, start, dy) {
        Some(library::Action::Scroll(first)) => state.scroll = first,
        Some(library::Action::Rows(row)) => state.row = row,
        _ => {}
    }
    before != (state.scroll, state.row) || released
}

/// The finger that went down at (x, y) lifted without moving.
pub async fn tap(x: i32, y: i32) -> Action {
    use library::Action as Hit;

    let (hit, game) = {
        let state = library();
        state.pressed = None;
        let hit = with_model(state, |model| library::hit(model, x, y));
        let game = match hit {
            Some(Hit::Open(i)) if !state.starting => state.game(i).map(|(_, game)| *game),
            _ => None,
        };
        (hit, game)
    };
    match (hit, game) {
        (Some(Hit::Show(list)), _) => library().show(list).await,
        (Some(Hit::Rows(row)), _) => library().row = row,
        // Without every game listed, some would drop out of the group.
        (Some(Hit::Change | Hit::NewGroup), _) if !library().message.is_empty() => {}
        (Some(Hit::Change), _) => {
            let s = library();
            s.change = if let List::Group(i) = s.list { s.groups.get(i).copied() } else { None };
            return Action::Change;
        }
        (Some(Hit::NewGroup), _) => {
            library().change = None;
            return Action::Change;
        }
        (Some(Hit::Scroll(scroll)), _) => library().scroll = scroll,
        (Some(Hit::Back), _) => return Action::Back,
        (Some(Hit::Resume), _) => return Action::Resume,
        (Some(Hit::Open(_)), Some(game)) => {
            if crate::storage::files::start_rom(&game).await {
                library().starting = true;
                return Action::Started;
            }
            library().message = "Could not start that game.";
        }
        _ => {}
    }
    Action::None
}
