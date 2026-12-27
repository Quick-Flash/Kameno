/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Sorting games, songs, recipes and photos into groups on the frame
//! (`frame_ui::screens::groups` draws it). A game group, a playlist and an
//! album are list files (`files::LIST_EXT`); a recipe's tags are in its text.

use frame_ui::screens::groups::{self, Model, Name, PAGE, Page, Target, Tiles};
use frame_ui::screens::recipes::display_name;
use frame_ui::screens::shelf::{self, Row, THUMB};
use frame_ui::touch::Event;
use kameno_protocol::file_ops::FILE_PATH_MAX_LEN;
use platform::board::Display;
use platform::gfx::Image;

use super::{Input, Mode, recipes};
use crate::storage::card::Summary;
use crate::storage::files::{FileOp, Folder, Kind, ListRequest, Path, ReadBlock, TrackName};

/// What is sorted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    /// The games of [`crate::storage::library::to_change`].
    Games,
    Music,
    /// The recipes of [`frame_ui::screens::recipes::Book::tag_shown`].
    Recipes,
    /// Looking through the albums.
    Photos,
    /// The albums the photo in front is in.
    Photo,
}

impl Of {
    /// A list file's kind; a recipe's tags have none.
    fn list(self) -> Option<Kind> {
        match self {
            Of::Games => Some(Kind::Group),
            Of::Music => Some(Kind::Playlist),
            Of::Recipes => None,
            Of::Photos | Of::Photo => Some(Kind::Album),
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Of::Games => ".group",
            Of::Music => ".m3u",
            Of::Recipes => "",
            Of::Photos | Of::Photo => ".album",
        }
    }

    /// "New group", and what a group and its things are called.
    fn words(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Of::Games => ("New group", "group", "games"),
            Of::Music => ("New playlist", "playlist", "songs"),
            Of::Recipes => ("New tag", "tag", "recipes"),
            Of::Photos | Of::Photo => ("New album", "album", "photos"),
        }
    }

    /// The screen it is opened from.
    fn from(self) -> Mode {
        match self {
            Of::Games => Mode::Library,
            Of::Music => Mode::Music,
            Of::Recipes => Mode::Recipes,
            Of::Photos | Of::Photo => Mode::Photo,
        }
    }
}

/// Most things a group is chosen from, and most groups.
const MAX_ITEMS: usize = crate::storage::library::MAX_GAMES;
const MAX_GROUPS: usize = crate::storage::library::MAX_GROUPS;
/// Most pictures kept decoded (54 KB each).
const MAX_THUMBS: usize = 24;

/// An item's picture.
enum Thumb {
    Unread,
    /// It has none, or it could not be read.
    No,
    Is(Image),
}

/// In PSRAM; all-zero is valid (nothing listed).
struct Lists {
    block: ReadBlock,
    /// The things to tick: their paths. For a photo, the albums.
    items: [TrackName; MAX_ITEMS],
    ticked: [bool; MAX_ITEMS],
    /// As it is on the card.
    was: [bool; MAX_ITEMS],
    /// The groups: list files or folders, or recipe tags.
    groups: [TrackName; MAX_GROUPS],
    /// Those in the album picked, by their place in `items`.
    picked: [u16; MAX_ITEMS],
    /// The group being ticked for, asked about or picked.
    group: TrackName,
    /// The playlist on now, or the photo.
    current: TrackName,
    /// The list file being read or written, or the folder being listed.
    file: TrackName,
    /// The picture being read.
    path: Path,
    typed: Name,
}

pub struct Screen {
    lists: &'static mut Lists,
    /// Each item's.
    thumbs: &'static mut [Thumb],
    of: Of,
    page: Page,
    items: usize,
    groups: usize,
    /// The group being ticked for is on the card.
    exists: bool,
    scroll: usize,
    /// Browsing: the row picked on the left and how many photos it has, and
    /// the first row shown.
    row: usize,
    in_row: usize,
    rows_from: usize,
    /// Where the tiles and the rows were when the finger went down.
    anchor: (usize, usize),
    press: Option<Target>,
    asking: bool,
    /// Under the title, instead of what to do.
    message: &'static str,
    /// The page's lists are to be read.
    stale: bool,
}

impl Screen {
    /// In PSRAM, out of the render task's future, which takes from core 0's
    /// stack. Call before a game takes its memory.
    pub fn new() -> &'static mut Self {
        alloc::boxed::Box::leak(alloc::boxed::Box::new(Self {
            // SAFETY: all-zero bytes are valid `Lists` (integers, `false`).
            lists: alloc::boxed::Box::leak(unsafe { alloc::boxed::Box::<Lists>::new_zeroed().assume_init() }),
            thumbs: core::iter::repeat_with(|| Thumb::Unread).take(MAX_ITEMS).collect::<alloc::vec::Vec<_>>().leak(),
            of: Of::Games,
            page: Page::Choose,
            items: 0,
            groups: 0,
            exists: false,
            scroll: 0,
            row: 0,
            in_row: 0,
            rows_from: 0,
            anchor: (0, 0),
            press: None,
            asking: false,
            message: "",
            stale: false,
        }))
    }

    /// Free the pictures.
    pub fn close(&mut self) {
        self.thumbs.fill_with(|| Thumb::Unread);
    }

    pub fn open(&mut self, of: Of, recipes: &mut recipes::Screen) {
        (self.of, self.exists, self.asking, self.press, self.message) = (of, false, false, None, "");
        (self.items, self.groups, self.row, self.in_row, self.rows_from) = (0, 0, 0, 0, 0);
        self.lists.typed = Name::NEW;
        let group = match of {
            Of::Games => crate::storage::library::to_change().map(|g| named(g.as_str())),
            Of::Recipes => recipes.cook().book.tag_shown().map(named),
            Of::Photos => Some(crate::media::photo::showing(|_, album| named(album))),
            Of::Music | Of::Photo => None,
        };
        if let Some(group) = group {
            (self.lists.group, self.exists) = (group, true);
        }
        self.go(match of {
            Of::Games | Of::Recipes if !self.exists => Page::Name,
            Of::Games | Of::Recipes | Of::Photo => Page::Tick,
            Of::Music => Page::Choose,
            Of::Photos => Page::Browse,
        });
        self.lists.current = match of {
            Of::Music => crate::media::music::files_now(|_, _, playlist| named(playlist)),
            Of::Photos | Of::Photo => crate::media::photo::showing(|photo, _| named(photo)),
            Of::Games | Of::Recipes => TrackName::EMPTY,
        };
    }

    fn go(&mut self, page: Page) {
        (self.page, self.scroll) = (page, 0);
        self.stale = page != Page::Name;
    }

    fn total(&self) -> usize {
        match self.page {
            Page::Choose => self.groups,
            Page::Browse => self.in_row,
            Page::Tick | Page::Name => self.items,
        }
    }

    /// The items are shown by their pictures.
    fn has_pictures(&self) -> bool {
        matches!(self.of, Of::Recipes | Of::Photos)
    }

    fn tiles(&self) -> Tiles {
        Tiles::of(self.page, self.has_pictures())
    }

    /// The item on the page's tile `i`.
    fn item(&self, i: usize) -> Option<usize> {
        let at = self.scroll + i;
        match self.page {
            Page::Browse => self.lists.picked.get(..self.in_row)?.get(at).map(|&i| usize::from(i)),
            _ => Some(at).filter(|&at| at < self.items),
        }
    }

    /// The rows on the left: all photos, the albums, and "New album".
    fn rows(&self) -> usize {
        self.groups + 2
    }

    /// The album picked; `None`: all photos.
    fn album(&self) -> Option<&TrackName> {
        self.lists.groups.get(..self.groups)?.get(self.row.checked_sub(1)?)
    }

    fn add_group(&mut self, name: &str) {
        if let (Some(slot), Some(name)) = (self.lists.groups.get_mut(self.groups), TrackName::new(name.as_bytes())) {
            *slot = name;
            self.groups += 1;
        }
    }

    /// The name shown of a group.
    fn label<'a>(&self, name: &'a TrackName) -> &'a str {
        let (name, ext) = (name.as_str(), self.of.extension());
        let stem = name.len().saturating_sub(ext.len());
        match self.of {
            Of::Music if name.is_empty() => "Music",
            Of::Photos if name.is_empty() => "Photos",
            _ if name.get(stem..).is_some_and(|end| end.eq_ignore_ascii_case(ext)) => name.get(..stem).unwrap_or(name),
            _ => name,
        }
    }

    /// Whether group `i` can be changed: a folder is left alone.
    fn changes(&self, name: &TrackName) -> bool {
        self.of == Of::Recipes || Folder::from_name(name.as_str().as_bytes()).is_list()
    }

    /// Not inlined: its buffers would stay in the render task's frame.
    #[inline(never)]
    fn model<R>(&self, f: impl FnOnce(&Model<'_>) -> R) -> R {
        let of = self.of;
        let (new, group, things) = of.words();
        let choose = self.page == Page::Choose;
        let mut labels = [const { heapless::String::<64>::new() }; PAGE];
        let mut notes = [""; PAGE];
        let (mut on, mut change) = (0, 0);
        let browse = self.page == Page::Browse;
        let mut pictures = [None; PAGE];
        let mut shown = 0;
        for at in 0..if self.page == Page::Name { 0 } else { self.tiles().page() } {
            let i = if choose { self.scroll + at } else { self.item(at).unwrap_or(usize::MAX) };
            let all = if choose { self.lists.groups.get(..self.groups) } else { self.lists.items.get(..self.items) };
            let Some(name) = all.and_then(|all| all.get(i)) else { break };
            let (Some(label), Some(note), Some(picture)) = (labels.get_mut(at), notes.get_mut(at), pictures.get_mut(at)) else { break };
            if let (false, Some(Thumb::Is(image))) = (choose, self.thumbs.get(i)) {
                *picture = Some(image.pixels());
            }
            let mut buf = [0; 64];
            let _ = match of {
                _ if choose || of == Of::Photo => label.push_str(self.label(name)),
                Of::Games => label.push_str(frame_ui::screens::library::title(name.as_str().as_bytes(), &mut buf)),
                Of::Recipes => label.push_str(display_name(name.as_str().as_bytes(), &mut buf)),
                Of::Photos => label.push_str(display_name(file_name(name).as_bytes(), &mut buf)),
                _ => label.push_str(name.title()),
            };
            let ticked = if choose || browse {
                name.as_str().eq_ignore_ascii_case(self.lists.current.as_str())
            } else {
                self.lists.ticked.get(i).copied().unwrap_or(false)
            };
            *note = match of {
                Of::Games => Kind::of(name.as_str().as_bytes()).and_then(Kind::game).map_or("", |s| crate::storage::library::tab_for(s).name()),
                Of::Music if choose && ticked => "This one is on",
                Of::Photos if browse && ticked => "On the frame now",
                Of::Photos if Kind::of(name.as_str().as_bytes()) == Some(Kind::Video) => "Video",
                _ => "",
            };
            on |= u16::from(ticked) << shown;
            change |= u16::from(choose && self.changes(name)) << shown;
            shown += 1;
        }
        let names: [&str; PAGE] = core::array::from_fn(|i| labels.get(i).map_or("", |l| l.as_str()));
        let mut rows = [""; MAX_GROUPS + 2];
        let left = if browse { self.rows() } else { 0 };
        for (i, row) in rows.iter_mut().enumerate().take(left) {
            *row = match i.checked_sub(1).map(|g| self.lists.groups.get(..self.groups).and_then(|all| all.get(g))) {
                None => "All photos",
                Some(Some(group)) => self.label(group),
                Some(None) => "+ New album",
            };
        }
        let label = self.label(&self.lists.group);
        let mut question = Summary::new();
        question.set(format_args!("Delete the {group} {label}?"));
        let mut stays = Summary::new();
        stays.set(format_args!("Only the {group} goes. Its {things} stay."));
        let title = match (self.page, of) {
            (Page::Name, _) => new,
            (Page::Tick, Of::Photo) => "Albums of this photo",
            (Page::Tick, _) => label,
            (Page::Browse, _) => rows.get(self.row).copied().unwrap_or(""),
            (Page::Choose, _) => "Playlists",
        };
        let subtitle = match (self.page, of) {
            _ if self.stale => "Reading the SD card...",
            _ if !self.message.is_empty() => self.message,
            (Page::Name, _) => "Type a name, then Done",
            (Page::Tick, Of::Photo) => "Tap the albums it belongs in",
            (Page::Tick, _) => "Tap what belongs in it",
            (Page::Choose, _) => "Tap one to play it",
            (Page::Browse, _) => "Tap one to show it",
        };
        f(&Model {
            page: self.page,
            title,
            subtitle,
            names: names.get(..shown).unwrap_or(&[]),
            notes: &notes,
            on,
            change,
            pictures: self.has_pictures().then_some(&pictures[..]),
            rows: rows.get(..left).unwrap_or(&[]),
            picked: self.row,
            row: self.rows_from,
            show: self.in_row > 0 && self.album().is_some(),
            changes: self.album().is_some_and(|album| self.changes(album)),
            total: self.total(),
            scroll: self.scroll,
            // An album is made with a photo to put in it.
            new: match of {
                Of::Photo => new,
                Of::Music if choose => new,
                _ => "",
            },
            delete: self.exists && self.page == Page::Tick,
            typed: &self.lists.typed,
            ask: self.asking.then(|| (question.as_str(), stays.as_str())),
            empty: match (self.stale, of) {
                (true, _) => "",
                (_, Of::Photo) => "No albums yet: make one for this photo.",
                _ => "Nothing here yet.",
            },
            pressed: self.press,
        })
    }

    pub async fn touch(&mut self, input: &Input, dirty: &mut bool, recipes: &mut recipes::Screen) -> Option<Mode> {
        if self.stale {
            return None;
        }
        match input.event {
            Event::Down => {
                let (x, y) = input.at();
                self.press = self.model(|m| groups::target(m, x, y));
                self.anchor = (self.scroll, self.rows_from);
                // Keys act as the finger lands.
                if let Some(Target::Key(key)) = self.press {
                    self.lists.typed.key(key);
                    self.message = "";
                }
                *dirty = true;
            }
            Event::Drag => {
                *dirty |= self.press.take().is_some();
                if self.asking || self.page == Page::Name {
                    return None;
                }
                let before = (self.scroll, self.rows_from);
                self.scroll = self.tiles().dragged(self.total(), self.anchor.0, input.start, input.delta.1).unwrap_or(self.scroll);
                if self.page == Page::Browse {
                    self.rows_from = shelf::rows_dragged(self.rows(), self.anchor.1, input.start, input.delta.1).unwrap_or(self.rows_from);
                }
                *dirty |= before != (self.scroll, self.rows_from);
            }
            Event::Tap => {
                let target = self.press.take()?;
                *dirty = true;
                return self.tap(target, recipes).await;
            }
            Event::DragEnd | Event::None => {}
        }
        None
    }

    async fn tap(&mut self, target: Target, recipes: &mut recipes::Screen) -> Option<Mode> {
        let leave = self.of.from();
        self.message = "";
        match (target, self.page) {
            (Target::Up | Target::Down, _) => self.scroll = self.tiles().paged(self.total(), self.scroll, target == Target::Down),
            (Target::Item(i), Page::Tick) => {
                if let Some(t) = self.lists.ticked.get_mut(self.scroll + i) {
                    *t = !*t;
                }
            }
            (Target::Item(i), Page::Browse) => {
                let photo = self.lists.items.get(self.item(i)?)?.as_str();
                let list = self.album().map(|a| Folder::from_name(a.as_str().as_bytes())).filter(Folder::is_list);
                let shown = match list {
                    Some(album) => crate::media::photo::show_in(album, photo).await,
                    None => crate::media::photo::show(photo).await,
                };
                if shown {
                    return Some(leave);
                }
                self.message = "Could not show that one.";
            }
            (Target::Item(i), _) => {
                let name = *self.lists.groups.get(self.scroll + i)?;
                crate::media::music::play_playlist(Folder::from_name(name.as_str().as_bytes()));
                crate::media::music::save().await;
                return Some(leave);
            }
            (Target::Row(Row::At(i)), _) if i + 1 < self.rows() => {
                (self.row, self.scroll) = (i, 0);
                self.pick().await;
            }
            (Target::Row(t @ (Row::Up | Row::Down)), _) => self.rows_from = shelf::rows_paged(self.rows(), self.rows_from, t == Row::Down),
            (Target::Show, _) => {
                crate::media::photo::show_album(Folder::from_name(self.album()?.as_str().as_bytes()));
                return Some(leave);
            }
            (Target::ChangePicked, _) => {
                (self.lists.group, self.exists) = (*self.album()?, true);
                self.go(Page::Tick);
            }
            (Target::Change(i), _) => {
                self.lists.group = *self.lists.groups.get(self.scroll + i)?;
                self.exists = true;
                self.go(Page::Tick);
            }
            (Target::New | Target::Row(Row::At(_)), _) => {
                self.lists.typed = Name::NEW;
                // A photo's ticks stay as they are meanwhile.
                self.page = Page::Name;
            }
            (Target::Delete, _) => self.asking = true,
            (Target::Keep, _) => self.asking = false,
            (Target::Sure, _) => {
                self.asking = false;
                if !self.delete(recipes).await {
                    self.message = "Could not delete it. Try again in a moment.";
                    return None;
                }
                match self.of {
                    Of::Games | Of::Recipes => return Some(leave),
                    Of::Photos => {
                        self.exists = false;
                        self.go(Page::Browse);
                    }
                    _ => self.go(Page::Choose),
                }
            }
            (Target::Done, Page::Name) => self.name(recipes),
            (Target::Back, Page::Name) => match self.of {
                Of::Games | Of::Recipes => return Some(leave),
                Of::Photo => self.page = Page::Tick,
                Of::Photos => self.page = Page::Browse,
                _ => self.page = Page::Choose,
            },
            (Target::Back | Target::Done, Page::Tick) => {
                if crate::storage::files::uploading() {
                    self.message = "Wait: something is being sent to the frame.";
                    return None;
                }
                if !self.save(recipes).await {
                    self.message = "Could not save it. Try again in a moment.";
                    return None;
                }
                match self.of {
                    Of::Games => crate::storage::library::show_group(Folder::from_name(self.lists.group.as_str().as_bytes())),
                    Of::Recipes => recipes.show_tagged(self.lists.group),
                    Of::Photo => {}
                    Of::Photos => {
                        self.exists = true;
                        self.go(Page::Browse);
                        return None;
                    }
                    Of::Music => {
                        self.go(Page::Choose);
                        return None;
                    }
                }
                return Some(leave);
            }
            (Target::Back | Target::Done, Page::Choose | Page::Browse) => return Some(leave),
            (Target::Key(_), _) => {}
        }
        None
    }

    /// The name is typed: on to what belongs in it.
    fn name(&mut self, recipes: &mut recipes::Screen) {
        // As a list file, and as a tag: letters, digits, spaces, `-`, `_`, `.`.
        let typed = Folder::from_name(self.lists.typed.as_str().as_bytes());
        let mut file = heapless::String::<{ crate::storage::files::FOLDER_MAX }>::new();
        if typed.is_top() || file.push_str(typed.as_str()).and_then(|()| file.push_str(self.of.extension())).is_err() {
            self.message = "Use letters or numbers in the name.";
            return;
        }
        let same = |n: &TrackName| n.as_str().eq_ignore_ascii_case(&file);
        if self.of == Of::Photo {
            let known = self.lists.items.iter().take(self.items).position(same);
            let at = known.unwrap_or(self.items);
            if let (Some(item), Some(ticked), Some(was)) = (self.lists.items.get_mut(at), self.lists.ticked.get_mut(at), self.lists.was.get_mut(at)) {
                *ticked = true;
                if known.is_none() {
                    (*item, *was) = (named(&file), false);
                    self.items += 1;
                }
            }
            self.page = Page::Tick;
            self.scroll = self.tiles().paged(self.items, self.items, true);
            return;
        }
        match self.of {
            Of::Games => {
                self.groups = 0;
                crate::storage::library::groups().iter().for_each(|g| self.add_group(g.as_str()));
            }
            Of::Recipes => {
                self.groups = 0;
                recipes.cook().book.tags().for_each(|tag| self.add_group(tag));
            }
            _ => {}
        }
        // One that is there already is changed.
        let known = self.lists.groups.iter().take(self.groups).find(|n| same(n)).copied();
        self.exists = known.is_some();
        self.lists.group = known.unwrap_or(named(&file));
        self.go(Page::Tick);
    }

    pub async fn frame(&mut self, display: &mut Display, dirty: &mut bool, recipes: &mut recipes::Screen) {
        if !core::mem::take(dirty) && !self.stale {
            // One at a time: each shows as it comes, and touches get in.
            match self.load_thumb(recipes).await {
                true => *dirty = true,
                false => super::tick().await,
            }
            return;
        }
        self.model(|m| groups::draw(&mut super::canvas(&mut display.back_buffer()), m));
        super::present(display).await;
        if self.stale {
            self.load(recipes).await;
            self.stale = false;
            *dirty = true;
        }
    }

    /// Read what the page lists.
    async fn load(&mut self, recipes: &mut recipes::Screen) {
        if matches!(self.page, Page::Choose | Page::Browse) {
            self.groups = 0;
            self.lists.file = TrackName::EMPTY;
            self.scan(true).await;
            if self.page == Page::Choose {
                return;
            }
            if self.items == 0 {
                self.scan_all().await;
            }
            // The one it was on, if it is still there.
            let picked = self.lists.groups.iter().take(self.groups).position(|g| self.exists && g.as_str().eq_ignore_ascii_case(self.lists.group.as_str()));
            self.row = picked.map_or(0, |i| i + 1);
            self.rows_from = shelf::row_in_view(self.row, self.rows_from, self.rows());
            self.pick().await;
            return;
        }
        self.lists.ticked.fill(false);
        // The photos stay as they were listed to look through.
        if self.of != Of::Photos {
            self.items = 0;
        }
        match self.of {
            Of::Games => crate::storage::library::each_game(|file| self.add_item(file)).await,
            Of::Recipes => {
                let book = &recipes.cook().book;
                for i in 0..book.count() {
                    self.add_item(book.name(i));
                    if let Some(t) = self.lists.ticked.get_mut(i) {
                        *t = self.exists && book.is_tagged(i, self.lists.group.as_str());
                    }
                }
            }
            Of::Music => self.scan_all().await,
            Of::Photos => {}
            Of::Photo => {
                self.albums();
                for i in 0..self.groups {
                    self.lists.file = self.lists.groups[i];
                    // Written back unread, an album would lose its photos.
                    if self.changes(&self.lists.file)
                        && let Some(len) = self.read().await
                        && let Some(t) = self.lists.ticked.get_mut(self.items)
                    {
                        let photo = self.lists.current.as_str().as_bytes();
                        *t = lines(&self.lists.block, len).any(|line| line.eq_ignore_ascii_case(photo));
                        self.lists.items[self.items] = self.lists.file;
                        self.items += 1;
                    }
                }
            }
        }
        if self.exists && self.of.list().is_some() {
            self.lists.file = self.lists.group;
            let Some(len) = self.read().await else {
                // Nor may this one be.
                self.items = 0;
                self.message = "Could not read it.";
                return;
            };
            let Lists { block, items, ticked, .. } = &mut *self.lists;
            for line in lines(block, len) {
                if let Some((_, t)) = items.iter().zip(ticked.iter_mut()).take(self.items).find(|(n, _)| n.as_str().as_bytes().eq_ignore_ascii_case(line)) {
                    *t = true;
                }
            }
        }
        self.lists.was = self.lists.ticked;
    }

    /// List the photos of the album picked.
    async fn pick(&mut self) {
        self.in_row = 0;
        let Some(album) = self.album().copied() else {
            let n = self.items;
            self.lists.picked.iter_mut().zip(0..).take(n).for_each(|(slot, i)| *slot = i);
            self.in_row = n;
            return;
        };
        if !self.changes(&album) {
            let Lists { picked, items, .. } = &mut *self.lists;
            let inside = items.iter().take(self.items).enumerate().filter(|(_, n)| folder_of(n) == album.as_str());
            for (slot, (i, _)) in picked.iter_mut().zip(inside) {
                *slot = i as u16;
                self.in_row += 1;
            }
            return;
        }
        self.lists.file = album;
        let Some(len) = self.read().await else {
            self.message = "Could not read that album.";
            return;
        };
        let Lists { block, picked, items, .. } = &mut *self.lists;
        let place = |line: &[u8]| items.iter().take(self.items).position(|n| n.as_str().as_bytes().eq_ignore_ascii_case(line));
        for (slot, i) in picked.iter_mut().zip(lines(block, len).filter_map(place)) {
            *slot = i as u16;
            self.in_row += 1;
        }
    }

    /// Decode the next picture the page lacks; false when it has them all.
    async fn load_thumb(&mut self, recipes: &mut recipes::Screen) -> bool {
        if !self.has_pictures() || self.page == Page::Name || self.asking {
            return false;
        }
        let Some(i) = (0..self.tiles().page()).filter_map(|t| self.item(t)).find(|&i| matches!(self.thumbs.get(i), Some(Thumb::Unread))) else {
            return false;
        };
        if self.thumbs.iter().filter(|t| matches!(t, Thumb::Is(_))).count() >= MAX_THUMBS {
            for at in 0..self.thumbs.len() {
                let on_page = (0..self.tiles().page()).any(|t| self.item(t) == Some(at));
                if !on_page && matches!(self.thumbs.get(at), Some(Thumb::Is(_))) {
                    self.thumbs[at] = Thumb::Unread;
                }
            }
        }
        let name = match self.of {
            Of::Recipes => crate::recipes::first_picture(recipes.cook(), i).and_then(TrackName::new),
            _ => self.lists.items.get(i).copied(),
        };
        let dir = if self.of == Of::Recipes { crate::storage::files::RECIPES_DIR } else { crate::storage::files::PHOTOS_DIR };
        let image = match name.and_then(|name| Path::join(&[dir, name.as_str()])) {
            Some(path) => {
                self.lists.path = path;
                crate::storage::files::picture(&self.lists.path, THUMB).await
            }
            None => None,
        };
        if let Some(slot) = self.thumbs.get_mut(i) {
            *slot = image.map_or(Thumb::No, Thumb::Is);
        }
        true
    }

    /// The albums as groups.
    fn albums(&mut self) {
        self.groups = 0;
        crate::media::photo::ALBUMS.lock(|a| a.borrow().list.as_slice().iter().for_each(|a| self.add_group(a.as_str())));
    }

    fn add_item(&mut self, path: &[u8]) {
        if let (Some(slot), Some(name)) = (self.lists.items.get_mut(self.items), TrackName::new(path)) {
            *slot = name;
            self.items += 1;
        }
    }

    /// Every song or photo, by name, in the folders among the groups too.
    async fn scan_all(&mut self) {
        self.lists.file = TrackName::EMPTY;
        self.scan(false).await;
        for i in 0..self.groups {
            self.lists.file = self.lists.groups[i];
            if !self.lists.file.as_str().is_empty() && !self.changes(&self.lists.file) {
                self.scan(false).await;
            }
        }
        let n = self.items;
        self.lists.items.get_mut(..n).unwrap_or(&mut []).sort_unstable_by(|a, b| crate::storage::files::by_name(a.title(), b.title()));
    }

    /// The folder [`Lists::file`] of `/MUSIC` or `/PHOTOS` (empty: itself):
    /// its songs or photos, or the groups in it (with "" for its own).
    async fn scan(&mut self, groups: bool) {
        let Some(list) = self.of.list() else { return };
        let of = self.of;
        let item = |kind: Option<Kind>| match of {
            Of::Music => kind == Some(Kind::Music),
            _ => matches!(kind, Some(Kind::Photo | Kind::Video)),
        };
        let mut request = ListRequest { path: [0; FILE_PATH_MAX_LEN], path_len: 0, start_index: 0 };
        for part in ["/", list.dir(), if self.lists.file.as_str().is_empty() { "" } else { "/" }, self.lists.file.as_str()] {
            let end = request.path_len + part.len();
            let Some(slot) = request.path.get_mut(request.path_len..end) else { return };
            slot.copy_from_slice(part.as_bytes());
            request.path_len = end;
        }
        let mut own = false;
        loop {
            let Some(reply) = crate::storage::files::list(ListRequest { ..request }).await.filter(|r| r.ok) else {
                self.message = "No SD card, or it is busy. Try again in a moment.";
                return;
            };
            for e in reply.entries.iter().take(reply.count) {
                let name = e.name.get(..usize::from(e.name_len)).unwrap_or(&[]);
                let kind = Kind::of(name).filter(|_| !e.is_dir);
                own |= item(kind);
                if groups {
                    let folder = Folder::from_name(name);
                    if (e.is_dir || kind == Some(list)) && folder.as_str().as_bytes() == name {
                        self.add_group(folder.as_str());
                    }
                } else if item(kind)
                    && let Some(path) = core::str::from_utf8(name).ok().and_then(|name| Path::join(&[self.lists.file.as_str(), name]))
                {
                    self.add_item(path.as_str().unwrap_or("").as_bytes());
                }
            }
            if !reply.has_more || reply.next_start_index <= request.start_index {
                break;
            }
            request.start_index = reply.next_start_index;
        }
        if groups {
            if own {
                self.add_group("");
            }
            let n = self.groups;
            self.lists.groups.get_mut(..n).unwrap_or(&mut []).sort_unstable_by(|a, b| crate::storage::files::by_name(a.as_str(), b.as_str()));
        }
    }

    fn path(&self) -> Option<Path> {
        Path::join(&[self.of.list()?.dir(), self.lists.file.as_str()])
    }

    /// Read the list file into the block; its length, or `None` if it could
    /// not be read whole.
    async fn read(&mut self) -> Option<usize> {
        let path = self.path()?;
        let (total, len) = crate::storage::files::read_into(&path, 0, &mut self.lists.block).await.ok()?;
        (total as usize == len).then_some(len)
    }

    /// Write what was ticked and unticked. False: something was not.
    async fn save(&mut self, recipes: &mut recipes::Screen) -> bool {
        let n = self.items;
        let changed = |l: &Lists, i: usize| l.ticked.get(i) != l.was.get(i);
        if !(0..n).any(|i| changed(self.lists, i)) {
            return true;
        }
        match self.of {
            Of::Recipes => {
                for i in 0..n {
                    if changed(self.lists, i) {
                        let on = self.lists.ticked.get(i).copied().unwrap_or(false);
                        if !crate::recipes::retag(recipes.cook(), i, self.lists.group.as_str(), on).await {
                            return false;
                        }
                        self.lists.was[i] = on;
                    }
                }
                true
            }
            Of::Photo => {
                for i in 0..n {
                    if changed(self.lists, i) {
                        let on = self.lists.ticked.get(i).copied().unwrap_or(false);
                        self.lists.file = self.lists.items[i];
                        // One just made has no file yet.
                        let file = &self.lists.file;
                        let exists = crate::media::photo::ALBUMS.lock(|a| a.borrow().list.as_slice().iter().any(|f| f.as_str().eq_ignore_ascii_case(file.as_str())));
                        if !self.write(exists, Some(on)).await {
                            return false;
                        }
                        self.lists.was[i] = on;
                    }
                }
                true
            }
            _ => {
                self.lists.file = self.lists.group;
                self.write(self.exists, None).await
            }
        }
    }

    /// Write the list file again: its lines in their order, without those
    /// unticked, then those newly ticked; or only the photo put in or taken
    /// out. Paths the frame does not know stay. An empty one is
    /// deleted, as the app does.
    async fn write(&mut self, exists: bool, photo: Option<bool>) -> bool {
        let len = match exists {
            true => match self.read().await {
                Some(len) => len,
                None => return false,
            },
            false => 0,
        };
        let Lists { block, items, ticked, was, current, file, .. } = &*self.lists;
        let items = items.get(..self.items).unwrap_or(&[]);
        let keep = |line: &&[u8]| match photo {
            Some(_) => !current.as_str().as_bytes().eq_ignore_ascii_case(line),
            None => items.iter().zip(ticked).find(|(n, _)| n.as_str().as_bytes().eq_ignore_ascii_case(line)).is_none_or(|(_, t)| *t),
        };
        let new = || {
            let ticked = items.iter().zip(ticked.iter().zip(was)).filter(|_| photo.is_none()).filter(|(_, (t, was))| **t && !**was).map(|(n, _)| n);
            ticked.chain((photo == Some(true)).then_some(current))
        };
        if lines(block, len).filter(keep).next().is_none() && new().next().is_none() {
            return !exists || self.remove().await;
        }
        let Some(mut out) = crate::storage::files::upload(Folder::TOP, file.as_str()).await else { return false };
        for line in lines(block, len).filter(keep) {
            out.write(line).await;
            out.write(b"\n").await;
        }
        for name in new() {
            out.write(name.as_str().as_bytes()).await;
            out.write(b"\n").await;
        }
        out.finish().await
    }

    async fn remove(&self) -> bool {
        match self.path() {
            Some(path) => crate::storage::files::op(FileOp::Delete(path)).await.is_ok(),
            None => false,
        }
    }

    /// Delete the group; what is in it stays.
    async fn delete(&mut self, recipes: &mut recipes::Screen) -> bool {
        if self.of != Of::Recipes {
            self.lists.file = self.lists.group;
            return self.remove().await;
        }
        for i in 0..self.items {
            if self.lists.was.get(i) == Some(&true) && !crate::recipes::retag(recipes.cook(), i, self.lists.group.as_str(), false).await {
                return false;
            }
        }
        true
    }
}

fn named(name: &str) -> TrackName {
    TrackName::new(name.as_bytes()).unwrap_or(TrackName::EMPTY)
}

/// The folder a path is in ("": none).
fn folder_of(path: &TrackName) -> &str {
    path.as_str().rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn file_name(path: &TrackName) -> &str {
    path.as_str().rsplit_once('/').map_or(path.as_str(), |(_, name)| name)
}

/// The paths in a list file read into `block`.
fn lines(block: &ReadBlock, len: usize) -> impl Iterator<Item = &[u8]> {
    block.bytes().get(..len).unwrap_or(&[]).split(|&b| b == b'\n').filter_map(crate::storage::files::list_line)
}
