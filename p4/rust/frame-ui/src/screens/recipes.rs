/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Recipes: plain-text files from `/RECIPES`, read while cooking. Photo
//! tiles to pick from; a quick look at one (its picture, notes and
//! ingredients; swipe for the next); then cooking it: its ingredients on the left, to tick off as
//! they go in (and scale for more or fewer people); one step at a time on
//! the right, ticked off with Done; and kitchen timers, found in the steps
//! ("bake 25 minutes") or set by hand, that keep running while you move on
//! and ring until stopped. Recipes are written and changed here too
//! ([`edit`]).
//!
//! A recipe file: the title on the first line, then an `Ingredients`
//! heading and its lines, then a `Steps` (or `Method`, `Directions`,
//! `Instructions`) heading and one step per line. List marks (`-`, `*`,
//! `1.`) are dropped. Lines before the first heading are notes, shown above
//! the ingredients; a file without headings is all steps. A note
//! `Tags: dinner, quick` files the recipe under those tags: the list
//! filters by them (a recipe shows when it has every tag picked).
//!
//! Pictures of a recipe are JPEGs next to it in `/RECIPES`, named after
//! its file: `Lasagna.jpg`, `Lasagna_2.jpg`, `Lasagna 3.jpg` for
//! `Lasagna.txt` ([`picture_of`]). The first is the recipe's tile; a tap on
//! the quick look's picture, or Photos while cooking, shows them all.

pub(crate) mod edit;

use crate::fonts::{BODY, LABEL, SMALL, TITLE};
use crate::widgets::{self, Kind, theme};
use crate::{Canvas, Color, Font, Rect};

/// Most recipes listed.
pub const MAX_RECIPES: usize = 64;
/// Longest file name kept.
pub const NAME_MAX: usize = 64;
/// Longest recipe read (bytes).
pub const TEXT_MAX: usize = 16 * 1024;
/// Timers that run at once.
pub const TIMERS: usize = 3;
/// How long a timer that nobody stops sounds (it flashes on after).
const RING_MS: u32 = 2 * 60 * 1000;
/// Steps and ingredients tracked (ticks, timers set by hand).
const TRACKED: usize = 64;

/// Tags known across the recipes (a bit each).
pub const MAX_TAGS: usize = 32;
/// Longest tag kept (bytes).
const TAG_MAX: usize = 24;

/// Recipes per page: 3 columns x 2 rows.
pub const PAGE: usize = 6;
const COLUMNS: usize = 3;
/// The tags to filter by, over the list.
const CHIPS: Rect = Rect::new(40, 104, 944, 48);
const CHIP_GAP: i32 = 10;
const MORE_TAGS_W: i32 = 56;
const GRID: Rect = Rect::new(40, 166, 840, 414);
const TILE_H: i32 = 201;
const GAP: i32 = 12;
const UP: Rect = Rect::new(904, 166, 80, 201);
const DOWN: Rect = Rect::new(904, 379, 80, 201);
const NEW: Rect = Rect::new(786, 30, 198, 56);
/// The size of a tile's picture, set in from its edges.
pub const TILE_PICTURE: (u32, u32) = (256, 136);
const TILE_INSET: i32 = 8;

/// The quick look: Cook this, the picture, the ingredients, and under the
/// picture the notes between the recipe before and the next.
const COOK: Rect = NEW;
const LOOK: Rect = Rect::new(40, 120, 560, 328);
/// The size of the quick look's picture.
pub const LOOK_PICTURE: (u32, u32) = (LOOK.w as u32, LOOK.h as u32);
const LOOK_LIST: Rect = Rect::new(620, 120, 364, 460);
const LOOK_ROWS: usize = 11;
const BEFORE: Rect = Rect::new(40, 482, 80, 80);
const AFTER: Rect = Rect::new(520, 482, 80, 80);

/// In the recipe's top bar.
const PICTURES: Rect = Rect::new(538, 30, 138, 56);
const START_OVER: Rect = Rect::new(692, 30, 138, 56);
const EDIT: Rect = Rect::new(846, 30, 138, 56);
/// A sideways drag this long over the step goes to the next or last step.
const SWIPE: i32 = 80;

const INGREDIENTS: Rect = Rect::new(40, 120, 380, 460);
/// The first ingredient row and the rows' height; how many fit.
const ROWS_Y: i32 = 182;
const ROW_H: i32 = 36;
const ROWS: usize = 9;
/// Along the card's foot: servings, then scrolling.
const SMALLER: Rect = Rect::new(52, 514, 58, 58);
const BIGGER: Rect = Rect::new(188, 514, 58, 58);
const MORE_UP: Rect = Rect::new(290, 514, 58, 58);
const MORE_DOWN: Rect = Rect::new(354, 514, 58, 58);
/// Room kept at a line's end for a scaled amount wider than the written
/// one ("1" to "1 1/2"): the lines break the same at every scale.
const AMOUNT_ROOM: i32 = 12;

/// The step numbers, to see what is done and jump to a step.
const DOTS_X: i32 = 440;
const DOTS_Y: i32 = 120;
const DOT: i32 = 44;
const DOT_GAP: i32 = 10;
const MAX_DOTS: usize = 10;
const STEP: Rect = Rect::new(440, 176, 544, 324);
/// Along the step card's foot: the step's timer, and Done.
const LESS: Rect = Rect::new(456, 436, 52, 52);
const STEP_TIMER: Rect = Rect::new(516, 436, 216, 52);
const MORE: Rect = Rect::new(740, 436, 52, 52);
const DONE: Rect = Rect::new(840, 436, 128, 52);
/// Under the step: Back, the running timers, Next.
const PREV: Rect = Rect::new(440, 516, 110, 64);
const NEXT: Rect = Rect::new(874, 516, 110, 64);
const CHIP_X: i32 = 562;
const CHIP_W: i32 = 92;
const CHIP_Y: i32 = 516;
const CHIP_H: i32 = 64;
const PAD: i32 = 20;

/// Servings, as a fraction of the recipe: index 1 is as written.
const SCALES: [(u32, u32); 6] = [(1, 2), (1, 1), (3, 2), (2, 1), (3, 1), (4, 1)];
const SCALE_NAMES: [&str; 6] = ["Half", "As is", "x1.5", "Double", "x3", "x4"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Back,
    Recipe(usize),
    Up,
    Down,
    New,
    /// Show every recipe.
    All,
    /// Filter by tag `i` too (or not any more).
    Tag(usize),
    /// Show the next tags that did not fit.
    MoreTags,
    /// From the quick look: the recipe before or after, or cook this one.
    Before,
    After,
    Cook,
    /// Show the recipe's pictures.
    Pictures,
    StartOver,
    Edit,
    /// Tick ingredient `i` off (or back on).
    Ingredient(usize),
    Smaller,
    Bigger,
    MoreUp,
    MoreDown,
    /// Go to step `i`.
    Dot(usize),
    Prev,
    Next,
    /// Mark the step done and go to the next one left.
    Done,
    /// Start, stop or silence the step's timer.
    StepTimer,
    /// A minute less or more on the step's timer.
    Less,
    More,
    /// Timer `i`: silence it when it rings, else go to its step.
    Chip(usize),
    /// On the recipe being written.
    Draft(edit::Target),
}

/// What a tap asks of the firmware.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Home,
    /// Read recipe `i` (its name: [`Book::name`]) into
    /// [`Book::look_buffer`], then [`Book::look`] at it.
    Load(usize),
    /// Write [`Book::saved`] to the card, then delete [`Book::replaced`].
    Save,
    /// Delete [`Book::cooking`], then [`Book::forget`] it.
    Delete,
    /// Show the pictures of [`Book::viewed`] ([`picture_of`]).
    Pictures,
}

/// A kitchen timer; all-zero is a free one.
#[derive(Clone, Copy)]
struct Timer {
    /// The step it was started from, plus one; 0: free.
    step: u16,
    /// When it ends, ms (the caller's clock).
    end: u32,
}

const FREE: Timer = Timer { step: 0, end: 0 };

impl Timer {
    fn step(self) -> Option<usize> {
        usize::from(self.step).checked_sub(1)
    }

    fn rung(self, now_ms: u32) -> bool {
        self.step != 0 && now_ms.wrapping_sub(self.end) as i32 >= 0
    }
}

/// Asks twice before it acts.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Armed {
    Nothing = 0,
    StartOver,
    Delete,
    /// Cooking another recipe would stop the timers.
    Cook,
}

/// The recipes and the one being read; all-zero is valid (no recipes),
/// for allocating straight into PSRAM.
pub struct Book {
    names: [[u8; NAME_MAX]; MAX_RECIPES],
    name_lens: [u8; MAX_RECIPES],
    count: usize,
    /// Each recipe's tags, a bit per tag in `tags`.
    recipe_tags: [u32; MAX_RECIPES],
    /// How many pictures each recipe has.
    pictures: [u8; MAX_RECIPES],
    /// Every tag, sorted (case ignored).
    tags: [[u8; TAG_MAX]; MAX_TAGS],
    tag_lens: [u8; MAX_TAGS],
    tag_count: usize,
    /// The tags picked: a recipe shows when it has all of them.
    filter: u32,
    /// The first tag chip shown.
    first_tag: usize,
    /// A drag scrolls from here (the list's or the ingredients' first row).
    anchor: usize,
    dragging: bool,
    /// The recipe's text, kept when you go back to the list.
    text: [u8; TEXT_MAX],
    text_len: usize,
    /// Its file name: tapping it in the list again picks up where you were.
    loaded: [u8; NAME_MAX],
    loaded_len: usize,
    /// The name it had before a save renamed it.
    replaced: [u8; NAME_MAX],
    replaced_len: usize,
    open: bool,
    /// The recipe in the quick look, plus one; 0: none. Its text is apart
    /// from the one being cooked, whose ticks and timers stay.
    look: usize,
    look_text: [u8; TEXT_MAX],
    look_len: usize,
    editing: bool,
    draft: edit::Draft,
    armed: Armed,
    /// First recipe shown, counting only those the filter keeps.
    scroll: usize,
    step: usize,
    /// First ingredient row shown.
    more: usize,
    /// Servings: an index into [`SCALES`], less one (0 is as written).
    scale: i8,
    /// Ingredients ticked off and steps done, a bit each.
    got: u64,
    done: u64,
    /// A step's timer set by hand: seconds plus one; 0 is as written.
    set: [u32; TRACKED],
    timers: [Timer; TIMERS],
    /// Shown in the list (loading, no SD card).
    message: &'static str,
}

fn bit(mask: u64, i: usize) -> bool {
    i < TRACKED && mask & (1 << i) != 0
}

impl Book {
    /// Empty the list (on entering the screen); then [`Book::add`] each
    /// recipe. The recipe being cooked stays.
    pub fn clear(&mut self) {
        self.count = 0;
        self.scroll = 0;
        self.look = 0;
        self.tag_count = 0;
        self.filter = 0;
        self.first_tag = 0;
    }

    /// List a recipe by its file name; false once the list is full.
    pub fn add(&mut self, name: &[u8]) -> bool {
        let n = name.len().min(NAME_MAX);
        let (Some(slot), Some(len)) = (
            self.names.get_mut(self.count),
            self.name_lens.get_mut(self.count),
        ) else {
            return false;
        };
        slot[..n].copy_from_slice(&name[..n]);
        *len = n as u8;
        self.recipe_tags[self.count] = 0;
        self.pictures[self.count] = 0;
        self.count += 1;
        true
    }

    /// File recipe `i` under the tags its text names (the start of the
    /// file is enough: the tags are among the notes).
    pub fn set_tags(&mut self, i: usize, text: &[u8]) {
        let text = match core::str::from_utf8(text) {
            Ok(t) => t,
            Err(e) => core::str::from_utf8(&text[..e.valid_up_to()]).unwrap_or(""),
        };
        let mut mask = 0;
        for tag in Recipe::parse(text).tags() {
            if let Some(t) = self.intern(tag) {
                mask |= 1 << t;
            }
        }
        if let Some(m) = self.recipe_tags.get_mut(i) {
            *m |= mask;
        }
    }

    /// Recipe `i` has `n` pictures.
    pub fn set_pictures(&mut self, i: usize, n: usize) {
        if let Some(p) = self.pictures.get_mut(i) {
            *p = n.min(255) as u8;
        }
    }

    /// Tag `t`'s name.
    fn tag(&self, t: usize) -> &str {
        let len = usize::from(self.tag_lens.get(t).copied().unwrap_or(0));
        let bytes = self.tags.get(t).and_then(|n| n.get(..len)).unwrap_or(&[]);
        core::str::from_utf8(bytes).unwrap_or("")
    }

    /// The index of `tag` (case ignored), added in name order when new;
    /// `None` when the tags are full.
    fn intern(&mut self, tag: &str) -> Option<usize> {
        let mut n = tag.len().min(TAG_MAX);
        while !tag.is_char_boundary(n) {
            n -= 1;
        }
        let tag = &tag[..n];
        fn lower(s: &str) -> impl Iterator<Item = u8> + '_ {
            s.bytes().map(|c| c.to_ascii_lowercase())
        }
        let at = (0..self.tag_count).find(|&t| lower(self.tag(t)).cmp(lower(tag)).is_ge());
        if let Some(t) = at.filter(|&t| self.tag(t).eq_ignore_ascii_case(tag)) {
            return Some(t);
        }
        if self.tag_count == MAX_TAGS {
            return None;
        }
        let at = at.unwrap_or(self.tag_count);
        // Make room at `at`, in the names and in every recipe's bits.
        self.tags.copy_within(at..self.tag_count, at + 1);
        self.tag_lens.copy_within(at..self.tag_count, at + 1);
        self.tags[at][..n].copy_from_slice(tag.as_bytes());
        self.tag_lens[at] = n as u8;
        self.tag_count += 1;
        let low = (1u32 << at) - 1;
        let open = |m: u32| (m & low) | ((m & !low) << 1);
        for m in &mut self.recipe_tags[..self.count] {
            *m = open(*m);
        }
        self.filter = open(self.filter);
        Some(at)
    }

    /// The recipes the filter keeps, in list order.
    fn shown(&self) -> impl Iterator<Item = usize> + Clone + '_ {
        (0..self.count).filter(|&i| self.recipe_tags[i] & self.filter == self.filter)
    }

    /// The first recipe of the last page (a whole row, so columns stay).
    fn last_scroll(&self) -> usize {
        self.shown().count().saturating_sub(PAGE).next_multiple_of(COLUMNS)
    }

    /// A finger that went down at (x, y) has moved (dx, dy), further than a
    /// tap: it scrolls the list or the ingredients it started on.
    pub fn drag(&mut self, x: i32, y: i32, _dx: i32, dy: i32) {
        let (list, cook) = (self.listing(), self.open && !self.editing);
        if !self.dragging {
            self.dragging = true;
            self.anchor = if list { self.scroll } else { self.more };
        }
        if list && GRID.contains(x, y) {
            self.scroll = crate::touch::scrolled(self.anchor, dy, TILE_H + GAP, COLUMNS, self.last_scroll());
        } else if cook && INGREDIENTS.contains(x, y) {
            let last = rows(self.recipe()).count().saturating_sub(ROWS);
            self.more = crate::touch::scrolled(self.anchor, dy, ROW_H, 1, last);
        }
    }

    /// The finger lifted after a drag: a sideways swipe over the step goes
    /// to the next step (leftwards) or the one before; anywhere on the
    /// quick look, to the next recipe or the one before.
    pub fn drag_end(&mut self, x: i32, y: i32, dx: i32, dy: i32, now_ms: u32) -> Action {
        self.dragging = false;
        let next = dx < 0;
        if self.editing || dx.abs() <= SWIPE || dx.abs() <= dy.abs() {
            Action::None
        } else if self.open && STEP.contains(x, y) {
            self.tap(if next { Target::Next } else { Target::Prev }, now_ms)
        } else if !self.open && self.look > 0 {
            self.tap(if next { Target::After } else { Target::Before }, now_ms)
        } else {
            Action::None
        }
    }

    /// The list is on screen.
    fn listing(&self) -> bool {
        self.browsing() && self.look == 0
    }

    /// The list or the quick look is on screen: nothing being cooked or
    /// written.
    pub fn browsing(&self) -> bool {
        !self.open && !self.editing
    }

    /// The recipe in the quick look.
    pub fn looking(&self) -> Option<usize> {
        self.look.checked_sub(1).filter(|_| self.browsing())
    }

    /// The recipe on tile `i` of the list, when the list is on screen.
    pub fn on_tile(&self, i: usize) -> Option<usize> {
        self.shown().nth(self.scroll + i).filter(|_| self.listing() && i < PAGE)
    }

    /// The recipe before or after the one in the quick look, among those
    /// the filter keeps.
    fn beside(&self, after: bool) -> Option<usize> {
        let i = self.looking()?;
        if after {
            self.shown().find(|&s| s > i)
        } else {
            self.shown().take_while(|&s| s < i).last()
        }
    }

    /// The buffer to read a recipe into; then [`Book::look`] with its length.
    pub fn look_buffer(&mut self) -> &mut [u8; TEXT_MAX] {
        &mut self.look_text
    }

    /// Show recipe `i`, read into [`Book::look_buffer`], in the quick look.
    pub fn look(&mut self, i: usize, len: usize) {
        self.look_len = len.min(TEXT_MAX);
        // Back goes to the page it is on.
        let at = self.shown().position(|s| s == i);
        if let Some(at) = at
            && !(self.scroll..self.scroll + PAGE).contains(&at)
        {
            self.scroll = (at / COLUMNS * COLUMNS).min(self.last_scroll());
        }
        self.look = i + 1;
    }

    /// The file name of the recipe on screen: looked at or cooked.
    pub fn viewed(&self) -> &[u8] {
        match self.looking() {
            Some(i) => self.name(i),
            None => self.cooking(),
        }
    }

    fn looked_at(&self) -> Recipe<'_> {
        let text = self.look_text.get(..self.look_len).unwrap_or(&[]);
        // Up to the last whole character.
        let whole = core::str::from_utf8(text).map_or_else(|e| e.valid_up_to(), str::len);
        Recipe::parse(core::str::from_utf8(&text[..whole]).unwrap_or(""))
    }

    pub fn set_message(&mut self, message: &'static str) {
        self.message = message;
    }

    /// Recipe `i`'s file name.
    pub fn name(&self, i: usize) -> &[u8] {
        let len = usize::from(self.name_lens.get(i).copied().unwrap_or(0));
        self.names.get(i).and_then(|n| n.get(..len)).unwrap_or(&[])
    }

    /// Cook recipe `i`, whose text is in `text`, from the start.
    fn open(&mut self, i: usize, len: usize) {
        self.text_len = len.min(TEXT_MAX);
        // Cut at the last whole character.
        while core::str::from_utf8(&self.text[..self.text_len]).is_err() {
            self.text_len -= 1;
        }
        let mut loaded = [0; NAME_MAX];
        let name = self.name(i);
        loaded[..name.len()].copy_from_slice(name);
        (self.loaded, self.loaded_len) = (loaded, name.len());
        self.open = true;
        self.look = 0;
        self.start_over();
    }

    /// Clear the ticks, timers and servings.
    fn start_over(&mut self) {
        (self.step, self.more, self.scale, self.got, self.done) = (0, 0, 0, 0, 0);
        self.set = [0; TRACKED];
        self.timers = [FREE; TIMERS];
    }

    /// Show the recipe being cooked (a timer rang on another screen).
    pub fn show_recipe(&mut self) {
        self.open = self.loaded_len > 0;
        self.look = 0;
        self.editing = false;
    }

    /// Recipe `i` is the one being cooked.
    fn is_cooking(&self, i: usize) -> bool {
        self.loaded_len > 0 && self.name(i) == self.cooking()
    }

    /// How many pictures the recipe being cooked has.
    fn cooking_pictures(&self) -> usize {
        (0..self.count)
            .find(|&i| self.is_cooking(i))
            .map_or(0, |i| usize::from(self.pictures[i]))
    }

    /// The file name of the recipe being cooked (or just saved).
    pub fn cooking(&self) -> &[u8] {
        &self.loaded[..self.loaded_len]
    }

    /// After [`Action::Save`]: the file name and its text.
    pub fn saved(&self) -> (&[u8], &[u8]) {
        (self.cooking(), &self.text[..self.text_len])
    }

    /// After [`Action::Save`]: the recipe's old file name, when it changed.
    pub fn replaced(&self) -> Option<&[u8]> {
        (self.replaced_len > 0).then(|| &self.replaced[..self.replaced_len])
    }

    /// The recipe was deleted.
    pub fn forget(&mut self) {
        self.loaded_len = 0;
        self.text_len = 0;
        self.timers = [FREE; TIMERS];
    }

    fn recipe(&self) -> Recipe<'_> {
        Recipe::parse(
            core::str::from_utf8(self.text.get(..self.text_len).unwrap_or(&[])).unwrap_or(""),
        )
    }

    /// A timer has run out and nobody has stopped it yet.
    pub fn ringing(&self, now_ms: u32) -> bool {
        self.timers.iter().any(|t| t.rung(now_ms))
    }

    /// The speaker should beep: a timer ran out in the last two minutes.
    pub fn sounding(&self, now_ms: u32) -> bool {
        self.timers
            .iter()
            .any(|t| t.rung(now_ms) && now_ms.wrapping_sub(t.end) < RING_MS)
    }

    /// Whether the screen changes each second (a timer runs).
    pub fn ticking(&self) -> bool {
        self.timers.iter().any(|t| t.step != 0)
    }

    fn timer_for(&self, step: usize) -> Option<usize> {
        self.timers.iter().position(|t| t.step() == Some(step))
    }

    /// Step `s`'s timer, seconds (0: none): set by hand, else as written.
    fn step_secs(&self, s: usize) -> u32 {
        match self.set.get(s).copied().unwrap_or(0) {
            0 => self.recipe().steps().nth(s).and_then(duration).unwrap_or(0),
            set => set - 1,
        }
    }

    /// The servings fraction.
    fn scaling(&self) -> (u32, u32) {
        SCALES[(self.scale + 1) as usize]
    }

    /// The file name for the draft's title: not one another recipe has.
    fn file_name(&self) -> ([u8; NAME_MAX], usize) {
        let mut stem = [0u8; NAME_MAX];
        let mut n = 0;
        for c in self.draft.title().bytes() {
            let c = match c {
                b' ' => b'_',
                c if c.is_ascii_alphanumeric() || c == b'-' => c,
                _ => continue,
            };
            // Room for " 99" and ".txt".
            if n < NAME_MAX - 8 && !(c == b'_' && (n == 0 || stem[n - 1] == b'_')) {
                stem[n] = c;
                n += 1;
            }
        }
        while n > 0 && stem[n - 1] == b'_' {
            n -= 1;
        }
        if n == 0 {
            stem[..6].copy_from_slice(b"Recipe");
            n = 6;
        }
        let mut name = [0u8; NAME_MAX];
        for k in 1..100 {
            let len = {
                use core::fmt::Write;
                let mut w = Text {
                    buf: &mut name,
                    len: 0,
                };
                let stem = core::str::from_utf8(&stem[..n]).unwrap_or("Recipe");
                let _ = if k == 1 {
                    write!(w, "{stem}.txt")
                } else {
                    write!(w, "{stem}_{k}.txt")
                };
                w.len
            };
            let candidate = &name[..len];
            let mine = !self.draft.new && candidate.eq_ignore_ascii_case(self.cooking());
            if mine || !(0..self.count).any(|i| self.name(i).eq_ignore_ascii_case(candidate)) {
                return (name, len);
            }
        }
        (name, 0)
    }

    pub fn tap(&mut self, t: Target, now_ms: u32) -> Action {
        // Start over and Delete ask twice.
        let armed = core::mem::replace(&mut self.armed, Armed::Nothing);
        match t {
            Target::Back if self.editing && self.draft.typing() => {
                self.draft.tap(edit::Target::Done)
            }
            Target::Back if self.editing => self.editing = false,
            Target::Back if self.open => self.open = false,
            Target::Back if self.look > 0 => self.look = 0,
            Target::Back => return Action::Home,
            Target::Recipe(i) => {
                let Some(i) = self.shown().nth(self.scroll + i) else {
                    return Action::None;
                };
                if self.is_cooking(i) {
                    self.open = true;
                } else {
                    return Action::Load(i);
                }
            }
            Target::Up => self.scroll = self.scroll.saturating_sub(PAGE),
            Target::Down => self.scroll = (self.scroll + PAGE).min(self.last_scroll()),
            Target::All => (self.filter, self.scroll) = (0, 0),
            Target::Tag(t) if t < MAX_TAGS => (self.filter, self.scroll) = (self.filter ^ 1 << t, 0),
            Target::Tag(_) => {}
            Target::MoreTags => self.first_tag = chips(self).next,
            Target::Before | Target::After => {
                return self.beside(t == Target::After).map_or(Action::None, Action::Load);
            }
            Target::Cook => {
                let Some(i) = self.looking() else {
                    return Action::None;
                };
                if self.is_cooking(i) {
                    self.show_recipe();
                } else if self.ticking() && armed != Armed::Cook {
                    self.armed = Armed::Cook;
                } else {
                    self.text.copy_from_slice(&self.look_text);
                    self.open(i, self.look_len);
                }
            }
            Target::Pictures => return Action::Pictures,
            Target::New => {
                self.draft.clear();
                self.editing = true;
            }
            Target::Edit => {
                let text = core::str::from_utf8(self.text.get(..self.text_len).unwrap_or(&[]))
                    .unwrap_or("");
                self.draft.load(Recipe::parse(text));
                self.editing = true;
            }
            Target::StartOver if armed == Armed::StartOver => self.start_over(),
            Target::StartOver => self.armed = Armed::StartOver,
            Target::Ingredient(i) if i < TRACKED => self.got ^= 1 << i,
            Target::Ingredient(_) => {}
            Target::Smaller => self.scale = (self.scale - 1).max(-1),
            Target::Bigger => self.scale = (self.scale + 1).min(SCALES.len() as i8 - 2),
            Target::MoreUp => self.more = self.more.saturating_sub(ROWS - 1),
            Target::MoreDown => self.more += ROWS - 1,
            Target::Dot(i) => self.step = i,
            Target::Prev => self.step = self.step.saturating_sub(1),
            Target::Next => {
                self.step = (self.step + 1).min(self.recipe().steps().count().saturating_sub(1))
            }
            Target::Done if bit(self.done, self.step) => self.done &= !(1 << self.step),
            Target::Done => {
                if self.step < TRACKED {
                    self.done |= 1 << self.step;
                }
                // The next step not done yet, after this one or else before.
                let steps = self.recipe().steps().count();
                let left = |s: &usize| !bit(self.done, *s);
                if let Some(s) = (self.step + 1..steps)
                    .find(left)
                    .or_else(|| (0..self.step).find(left))
                {
                    self.step = s;
                }
            }
            Target::StepTimer => match self.timer_for(self.step) {
                Some(i) => self.timers[i] = FREE,
                None => {
                    let secs = self.step_secs(self.step);
                    let step = self.step as u16 + 1;
                    if let (true, Some(free)) =
                        (secs > 0, self.timers.iter_mut().find(|t| t.step == 0))
                    {
                        *free = Timer {
                            step,
                            end: now_ms.wrapping_add(secs * 1000),
                        };
                    }
                }
            },
            Target::Less | Target::More => {
                let more = t == Target::More;
                match self.timer_for(self.step) {
                    // A running timer: a minute either way.
                    Some(i) if !self.timers[i].rung(now_ms) => {
                        let end = &mut self.timers[i].end;
                        *end = if more {
                            end.wrapping_add(60_000)
                        } else {
                            end.wrapping_sub(60_000)
                        };
                    }
                    Some(_) => {}
                    None => {
                        let secs = self.step_secs(self.step);
                        let by = if secs < 600 || (secs == 600 && !more) {
                            60
                        } else {
                            300
                        };
                        let secs = if more {
                            (secs + by).min(24 * 3600)
                        } else {
                            secs.saturating_sub(by)
                        };
                        if let Some(set) = self.set.get_mut(self.step) {
                            *set = secs + 1;
                        }
                    }
                }
            }
            Target::Chip(i) => {
                if let Some(timer) = self.timers.get_mut(i) {
                    if timer.rung(now_ms) {
                        *timer = FREE;
                    } else if let Some(step) = timer.step() {
                        self.step = step;
                    }
                }
            }
            Target::Draft(edit::Target::Save) => return self.save(),
            Target::Draft(edit::Target::Delete) if armed == Armed::Delete => {
                (self.editing, self.open) = (false, false);
                return Action::Delete;
            }
            Target::Draft(edit::Target::Delete) => self.armed = Armed::Delete,
            Target::Draft(t) => self.draft.tap(t),
        }
        Action::None
    }

    /// The draft becomes the recipe being cooked; the firmware writes it.
    fn save(&mut self) -> Action {
        let (name, len) = self.file_name();
        if len == 0 {
            return Action::None;
        }
        let old = self.cooking();
        let renamed = !self.draft.new && !old.is_empty() && !old.eq_ignore_ascii_case(&name[..len]);
        let n = if renamed { old.len() } else { 0 };
        let mut replaced = [0; NAME_MAX];
        replaced[..n].copy_from_slice(&old[..n]);
        (self.replaced, self.replaced_len) = (replaced, n);
        self.text_len = self.draft.write(&mut self.text);
        (self.loaded, self.loaded_len) = (name, len);
        (self.editing, self.open) = (false, true);
        self.start_over();
        Action::Save
    }
}

/// A recipe's parts, borrowed from its text.
#[derive(Clone, Copy)]
pub struct Recipe<'a> {
    pub title: &'a str,
    text: &'a str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Notes,
    Ingredients,
    Steps,
}

fn heading(line: &str) -> Option<Section> {
    let word = line
        .trim()
        .trim_start_matches('#')
        .trim()
        .trim_end_matches(':')
        .trim();
    let is = |w: &str| word.eq_ignore_ascii_case(w);
    if is("ingredients") {
        Some(Section::Ingredients)
    } else if is("steps")
        || is("method")
        || is("directions")
        || is("instructions")
        || is("preparation")
    {
        Some(Section::Steps)
    } else {
        None
    }
}

/// A list line without its mark (`-`, `*`, `1.`, `2)`).
fn unmarked(line: &str) -> &str {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix(['-', '*']) {
        return rest.trim_start();
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    match line
        .get(digits..)
        .and_then(|rest| rest.strip_prefix(['.', ')']))
    {
        // Not the 1 of "1.5 cups".
        Some(rest) if digits > 0 && !rest.starts_with(|c: char| c.is_ascii_digit()) => rest.trim_start(),
        _ => line,
    }
}

/// The tags of a `Tags: a, b` note.
fn tags_line(line: &str) -> Option<&str> {
    let line = line.trim();
    line.get(..5)
        .filter(|head| head.eq_ignore_ascii_case("tags:"))
        .and_then(|_| line.get(5..))
}

/// Whether `picture` is one of the pictures of the recipe in file
/// `recipe`: its name, or its name with a number after `_`, ` ` or `-`,
/// as a JPEG (case ignored).
pub fn picture_of(recipe: &[u8], picture: &[u8]) -> bool {
    let stem = |n: &[u8]| -> (usize, usize) {
        let dot = n.iter().rposition(|&c| c == b'.').unwrap_or(n.len());
        (dot, n.len())
    };
    let (dot, _) = stem(recipe);
    let (pdot, plen) = stem(picture);
    let ext = &picture[pdot..plen];
    let jpeg = [b".jpg".as_slice(), b".jpeg"].iter().any(|e| ext.eq_ignore_ascii_case(e));
    let (Some(base), Some(name)) = (recipe.get(..dot), picture.get(..pdot)) else {
        return false;
    };
    if !jpeg || name.len() < base.len() || !name[..base.len()].eq_ignore_ascii_case(base) {
        return false;
    }
    match &name[base.len()..] {
        [] => true,
        [b'_' | b' ' | b'-', digits @ ..] => !digits.is_empty() && digits.iter().all(u8::is_ascii_digit),
        _ => false,
    }
}

impl<'a> Recipe<'a> {
    pub fn parse(text: &'a str) -> Self {
        let title = text
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("");
        let body = text.trim_start();
        let body = body
            .get(body.find(title).map_or(0, |i| i + title.len())..)
            .unwrap_or("");
        Recipe {
            title: title.trim_start_matches('#').trim(),
            text: body,
        }
    }

    /// The lines of `section`, without marks or blank lines.
    fn lines(self, want: Section) -> impl Iterator<Item = &'a str> + Clone {
        let any_heading = self.text.lines().any(|l| heading(l).is_some());
        self.text
            .lines()
            .scan(Section::Notes, move |section, line| {
                if let Some(s) = heading(line) {
                    *section = s;
                    return Some(None);
                }
                // A file without headings is all steps (but its tags).
                let here = if any_heading {
                    *section
                } else if tags_line(line).is_some() {
                    Section::Notes
                } else {
                    Section::Steps
                };
                Some((here == want).then(|| unmarked(line)))
            })
            .flatten()
            .filter(|l| !l.is_empty())
    }

    pub fn notes(self) -> impl Iterator<Item = &'a str> + Clone {
        self.lines(Section::Notes)
    }

    /// The tags of its `Tags:` note.
    pub fn tags(self) -> impl Iterator<Item = &'a str> + Clone {
        self.notes()
            .find_map(tags_line)
            .unwrap_or("")
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
    }

    pub fn ingredients(self) -> impl Iterator<Item = &'a str> + Clone {
        self.lines(Section::Ingredients)
    }

    pub fn steps(self) -> impl Iterator<Item = &'a str> + Clone {
        self.lines(Section::Steps)
    }
}

/// The time a step names, in seconds: the number before "min", "hour",
/// "hr" or "sec" ("bake 20-25 minutes" gives 25 minutes).
pub fn duration(step: &str) -> Option<u32> {
    let bytes = step.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        // Whole and tenths ("1.5 hours").
        let mut tenths = 0u32;
        while let Some(d) = bytes.get(i).filter(|d| d.is_ascii_digit()) {
            tenths = tenths
                .saturating_mul(10)
                .saturating_add(u32::from(d - b'0') * 10);
            i += 1;
        }
        if bytes.get(i) == Some(&b'.') && bytes.get(i + 1).is_some_and(u8::is_ascii_digit) {
            tenths += u32::from(bytes[i + 1] - b'0');
            i += 2;
            while bytes.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
        }
        let unit = step.get(i..)?.trim_start_matches([' ', '-']).as_bytes();
        let starts = |w: &[u8]| unit.len() >= w.len() && unit[..w.len()].eq_ignore_ascii_case(w);
        let scale = if starts(b"min") {
            60
        } else if starts(b"hour") || starts(b"hr") {
            3600
        } else if starts(b"sec") {
            1
        } else {
            continue;
        };
        return Some(tenths.saturating_mul(scale) / 10).filter(|&s| s > 0 && s <= 24 * 3600);
    }
    None
}

/// `text` broken into lines no wider than `width` (at spaces; a word wider
/// than the line is left whole).
fn wrap<'a>(
    font: &'a Font,
    text: &'a str,
    width: i32,
) -> impl Iterator<Item = &'a str> + Clone + 'a {
    let mut rest = text.trim();
    core::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let mut end = rest.len();
        if font.width(rest) > width {
            // The last space that keeps the line within the width.
            end = rest
                .match_indices(' ')
                .map(|(i, _)| i)
                .take_while(|&i| font.width(&rest[..i]) <= width)
                .last()
                .unwrap_or_else(|| rest.find(' ').unwrap_or(rest.len()));
        }
        let line = &rest[..end];
        rest = rest[end..].trim_start();
        Some(line)
    })
}

/// A number at the start of `s`, in 48ths: whole ("2"), a fraction
/// ("1/2") or a decimal ("1.5"); whether it was whole; and the rest.
fn number(s: &str) -> Option<(u32, bool, &str)> {
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let n = digits(s);
    if n == 0 || n > 4 {
        return None;
    }
    let whole: u32 = s[..n].parse().ok()?;
    let rest = &s[n..];
    if let Some(after) = rest.strip_prefix('/') {
        let d = digits(after);
        let den: u32 = after.get(..d)?.parse().ok().filter(|&d| d > 0 && d <= 48)?;
        return Some((whole * 48 / den, false, &after[d..]));
    }
    if let Some(after) = rest.strip_prefix('.') {
        let d = digits(after);
        if d > 0 {
            let frac: u32 = after[..d.min(2)].parse().ok()?;
            let scale = if d == 1 { 10 } else { 100 };
            return Some((whole * 48 + frac * 48 / scale, false, &after[d..]));
        }
    }
    Some((whole * 48, true, rest))
}

/// An amount at the start of an ingredient ("2", "1.5", "1/2", "1 3/4",
/// "2-3"), in 48ths (a range's top too), and the rest of the line.
fn amount(line: &str) -> Option<(u32, Option<u32>, &str)> {
    let (mut lo, whole, mut rest) = number(line)?;
    // "1 3/4".
    if whole
        && let Some((frac, false, after)) = rest.strip_prefix(' ').and_then(number)
        && frac < 48
        && rest[1..].split(' ').next().is_some_and(|w| w.contains('/'))
    {
        (lo, rest) = (lo + frac, after);
    }
    let (hi, rest) = match rest.strip_prefix('-').and_then(number) {
        Some((hi, _, after)) => (Some(hi), after),
        None => (None, rest),
    };
    Some((lo, hi, rest.trim_start()))
}

/// `v` 48ths as "2", "1 1/2", "3/4" or "0.4".
fn write_amount(w: &mut impl core::fmt::Write, v: u32) {
    const FRACTIONS: [(u32, &str); 12] = [
        (3, "1/16"),
        (6, "1/8"),
        (8, "1/6"),
        (12, "1/4"),
        (16, "1/3"),
        (18, "3/8"),
        (24, "1/2"),
        (30, "5/8"),
        (32, "2/3"),
        (36, "3/4"),
        (40, "5/6"),
        (42, "7/8"),
    ];
    let (whole, rest) = (v / 48, v % 48);
    let _ = match (whole, rest, FRACTIONS.iter().find(|(f, _)| *f == rest)) {
        (w0, 0, _) => write!(w, "{w0}"),
        (0, _, Some((_, f))) => write!(w, "{f}"),
        (w0, _, Some((_, f))) => write!(w, "{w0} {f}"),
        (w0, r, None) => write!(w, "{w0}.{}", (r * 10 + 24) / 48),
    };
}

/// An ingredient's amount times `scale`, into `buf` ("" when it has none).
fn scaled<'a>(line: &str, (num, den): (u32, u32), buf: &'a mut [u8; 24]) -> (&'a str, bool) {
    use core::fmt::Write;
    let Some((lo, hi, _)) = amount(line) else {
        return ("", false);
    };
    let mut w = Text { buf, len: 0 };
    write_amount(&mut w, (lo * num + den / 2) / den);
    if let Some(hi) = hi {
        let _ = w.write_str("-");
        write_amount(&mut w, (hi * num + den / 2) / den);
    }
    let Text { buf, len } = w;
    (core::str::from_utf8(&buf[..len]).unwrap_or(""), true)
}

fn tile(i: usize) -> Rect {
    let (col, row) = ((i % COLUMNS) as i32, (i / COLUMNS) as i32);
    let w = (GRID.w - GAP * (COLUMNS as i32 - 1)) / COLUMNS as i32;
    Rect::new(
        GRID.x + col * (w + GAP),
        GRID.y + row * (TILE_H + GAP),
        w,
        TILE_H,
    )
}

/// The first step number shown: the current step stays in view.
fn first_dot(step: usize, steps: usize) -> usize {
    step.saturating_sub(MAX_DOTS / 2)
        .min(steps.saturating_sub(MAX_DOTS))
}

fn dot(i: usize) -> Rect {
    Rect::new(DOTS_X + i as i32 * (DOT + DOT_GAP), DOTS_Y, DOT, DOT)
}

fn chip(i: usize) -> Rect {
    Rect::new(CHIP_X + i as i32 * (CHIP_W + 12), CHIP_Y, CHIP_W, CHIP_H)
}

/// One row of the ingredients card.
#[derive(Clone, Copy)]
struct Row<'a> {
    /// The ingredient it belongs to; `None` for a note.
    item: Option<usize>,
    /// The ingredient's first row (it has the tick box, and the amount).
    first: bool,
    text: &'a str,
}

/// Every row of the ingredients card: the notes, then the ingredients.
fn rows<'a>(r: Recipe<'a>) -> impl Iterator<Item = Row<'a>> + Clone + 'a {
    let width = INGREDIENTS.w - 2 * PAD;
    let notes = r.notes().filter(|l| tags_line(l).is_none()).flat_map(move |l| {
        wrap(&BODY, l, width).map(|text| Row {
            item: None,
            first: false,
            text,
        })
    });
    let items = r.ingredients().enumerate().flat_map(move |(i, l)| {
        wrap(&BODY, l, width - 36 - AMOUNT_ROOM).enumerate().map(move |(k, text)| Row {
            item: Some(i),
            first: k == 0,
            text,
        })
    });
    notes.chain(items)
}

fn row(i: usize) -> Rect {
    Rect::new(
        INGREDIENTS.x,
        ROWS_Y + i as i32 * ROW_H,
        INGREDIENTS.w,
        ROW_H,
    )
}

/// The tag chips over the list, and the first tag of the next lot (0
/// when the rest fit).
struct Chips {
    items: [(Target, Rect); MAX_TAGS + 2],
    len: usize,
    next: usize,
}

fn chip_width(label: &str) -> i32 {
    (BODY.width(label) + 36).clamp(72, 260)
}

fn chips(b: &Book) -> Chips {
    let mut c = Chips {
        items: [(Target::All, Rect::new(0, 0, 0, 0)); MAX_TAGS + 2],
        len: 0,
        next: 0,
    };
    if b.tag_count == 0 {
        return c;
    }
    let first = b.first_tag.min(b.tag_count - 1);
    let w = chip_width("All");
    c.items[0] = (Target::All, Rect::new(CHIPS.x, CHIPS.y, w, CHIPS.h));
    c.len = 1;
    let mut x = CHIPS.x + w + CHIP_GAP;
    for t in first..b.tag_count {
        let w = chip_width(b.tag(t));
        let room = CHIPS.right() - if t + 1 < b.tag_count { MORE_TAGS_W + CHIP_GAP } else { 0 };
        if x + w > room {
            c.next = t;
            break;
        }
        c.items[c.len] = (Target::Tag(t), Rect::new(x, CHIPS.y, w, CHIPS.h));
        c.len += 1;
        x += w + CHIP_GAP;
    }
    if c.next > 0 || first > 0 {
        let more = Rect::new(CHIPS.right() - MORE_TAGS_W, CHIPS.y, MORE_TAGS_W, CHIPS.h);
        c.items[c.len] = (Target::MoreTags, more);
        c.len += 1;
    }
    c
}

/// The controls on screen and where they are.
fn targets(b: &Book) -> impl Iterator<Item = (Target, Rect)> + '_ {
    let editing = b.editing;
    let list = b.listing();
    let look = b.looking();
    let look_pictures = look.is_some_and(|i| b.pictures[i] > 0);
    let cook = b.open && !editing;
    let shown = if list {
        b.shown().count().saturating_sub(b.scroll).min(PAGE)
    } else {
        0
    };
    let chips = chips(b);
    let chips = chips.items.into_iter().take(if list { chips.len } else { 0 });
    let pictures = cook && b.cooking_pictures() > 0;
    let r = b.recipe();
    let steps = if cook { r.steps().count() } else { 0 };
    let row_count = if cook { rows(r).count() } else { 0 };
    let first = first_dot(b.step, steps);
    let running = b.timer_for(b.step).is_some();
    let free = b.timers.iter().any(|t| t.step == 0);
    let step_timer = steps > 0 && (running || (free && b.step_secs(b.step) > 0));
    let ingredient_rows = rows(r)
        .skip(b.more)
        .take(if cook { ROWS } else { 0 })
        .enumerate()
        .filter_map(|(i, line)| Some((Target::Ingredient(line.item?), row(i))));
    let has_ingredients = cook && r.ingredients().next().is_some();
    [(Target::Back, widgets::BACK)]
        .into_iter()
        .chain(list.then_some((Target::New, NEW)))
        .chain(chips)
        .chain((0..shown).map(|i| (Target::Recipe(i), tile(i))))
        .chain((list && b.scroll > 0).then_some((Target::Up, UP)))
        .chain((list && b.scroll < b.last_scroll()).then_some((Target::Down, DOWN)))
        .chain(look.map(|_| (Target::Cook, COOK)))
        .chain(look_pictures.then_some((Target::Pictures, LOOK)))
        .chain(b.beside(false).map(|_| (Target::Before, BEFORE)))
        .chain(b.beside(true).map(|_| (Target::After, AFTER)))
        .chain(pictures.then_some((Target::Pictures, PICTURES)))
        .chain(cook.then_some((Target::StartOver, START_OVER)))
        .chain(cook.then_some((Target::Edit, EDIT)))
        .chain(ingredient_rows)
        .chain((has_ingredients && b.scale > -1).then_some((Target::Smaller, SMALLER)))
        .chain(
            (has_ingredients && b.scale + 2 < SCALES.len() as i8)
                .then_some((Target::Bigger, BIGGER)),
        )
        .chain((cook && b.more > 0).then_some((Target::MoreUp, MORE_UP)))
        .chain((cook && b.more + ROWS < row_count).then_some((Target::MoreDown, MORE_DOWN)))
        .chain((first..steps.min(first + MAX_DOTS)).map(move |s| (Target::Dot(s), dot(s - first))))
        .chain((steps > 0 && (running || free)).then_some((Target::Less, LESS)))
        .chain(step_timer.then_some((Target::StepTimer, STEP_TIMER)))
        .chain((steps > 0 && (running || free)).then_some((Target::More, MORE)))
        .chain((steps > 0).then_some((Target::Done, DONE)))
        .chain((b.step > 0 && steps > 0).then_some((Target::Prev, PREV)))
        .chain((b.step + 1 < steps).then_some((Target::Next, NEXT)))
        .chain(
            b.timers
                .iter()
                .enumerate()
                .filter(move |(_, t)| cook && t.step != 0)
                .map(|(i, _)| (Target::Chip(i), chip(i))),
        )
        .chain(
            b.draft
                .targets()
                .filter(move |_| editing)
                .map(|(t, r)| (Target::Draft(t), r)),
        )
}

/// The control at (x, y).
pub fn target(b: &Book, x: i32, y: i32) -> Option<Target> {
    targets(b).find(|(_, r)| r.contains(x, y)).map(|(t, _)| t)
}

/// A file name without its extension, `_` as spaces, into `buf`.
fn display_name<'a>(name: &[u8], buf: &'a mut [u8; NAME_MAX]) -> &'a str {
    let stem = name
        .iter()
        .rposition(|&c| c == b'.')
        .map_or(name, |dot| &name[..dot]);
    let n = stem.len().min(NAME_MAX);
    for (d, &c) in buf.iter_mut().zip(&stem[..n]) {
        *d = match c {
            b'_' => b' ',
            c if c.is_ascii_graphic() || c == b' ' => c,
            _ => b'?',
        };
    }
    core::str::from_utf8(&buf[..n]).unwrap_or("?")
}

fn arrow(c: &mut Canvas<'_>, r: Rect, up: bool, pressed: bool) {
    c.round_rect(
        r,
        14,
        if pressed { theme::CARD_HI } else { theme::CARD },
        255,
    );
    let (cx, cy) = r.center();
    let (x, y) = (cx as f32, cy as f32);
    let s = (r.w.min(r.h) as f32 / 6.0).min(14.0);
    let tri = if up {
        [(x, y - s), (x - s, y + s * 0.6), (x + s, y + s * 0.6)]
    } else {
        [(x, y + s), (x - s, y - s * 0.6), (x + s, y - s * 0.6)]
    };
    c.triangle(tri, theme::TEXT);
}

/// A round button with a minus or plus.
fn sign(c: &mut Canvas<'_>, r: Rect, plus: bool, pressed: bool) {
    let (cx, cy) = r.center();
    c.circle(
        cx,
        cy,
        r.w / 2,
        if pressed {
            theme::ACCENT
        } else {
            theme::CARD_HI
        },
        255,
    );
    let color = if pressed {
        theme::ON_ACCENT
    } else {
        theme::TEXT
    };
    c.fill_rect(Rect::new(cx - 10, cy - 2, 20, 4), color);
    if plus {
        c.fill_rect(Rect::new(cx - 2, cy - 10, 4, 20), color);
    }
}

/// A line `w` thick from `a` to `b` (two triangles).
fn stroke(c: &mut Canvas<'_>, a: (f32, f32), b: (f32, f32), w: f32, color: Color) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = crate::sqrt(dx * dx + dy * dy).max(1.0);
    let (nx, ny) = (-dy / len * w / 2.0, dx / len * w / 2.0);
    let (a0, a1) = ((a.0 + nx, a.1 + ny), (a.0 - nx, a.1 - ny));
    let (b0, b1) = ((b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny));
    c.triangle([a0, a1, b0], color);
    c.triangle([a1, b1, b0], color);
}

/// A tick mark `s` across, centred on (cx, cy).
fn tick(c: &mut Canvas<'_>, cx: i32, cy: i32, s: f32, color: Color) {
    let (x, y) = (cx as f32, cy as f32);
    let mid = (x - s * 0.12, y + s * 0.3);
    stroke(c, (x - s * 0.45, y), mid, s * 0.2, color);
    stroke(c, mid, (x + s * 0.45, y - s * 0.35), s * 0.2, color);
}

/// A round tick box: empty, or filled and ticked.
fn tick_box(c: &mut Canvas<'_>, cx: i32, cy: i32, radius: i32, ticked: bool) {
    if ticked {
        c.circle(cx, cy, radius, theme::ACCENT, 255);
        tick(c, cx, cy, radius as f32 * 1.3, theme::ON_ACCENT);
    } else {
        c.ring(cx, cy, radius, 2, theme::MUTED);
    }
}

/// Formats into a byte buffer (cut when full).
struct Text<'a> {
    buf: &'a mut [u8],
    len: usize,
}

impl core::fmt::Write for Text<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let room = self.buf.len() - self.len;
        let n = s.len().min(room);
        self.buf[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
        self.len += n;
        Ok(())
    }
}

/// `args` formatted into `buf`.
fn format<'a>(buf: &'a mut [u8], args: core::fmt::Arguments<'_>) -> &'a str {
    let mut w = Text { buf, len: 0 };
    let _ = core::fmt::Write::write_fmt(&mut w, args);
    let Text { buf, len } = w;
    core::str::from_utf8(&buf[..len]).unwrap_or("")
}

/// "mm:ss", or "h:mm:ss" from an hour.
fn clock(secs: u32, buf: &mut [u8; 16]) -> &str {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format(buf, format_args!("{h}:{m:02}:{s:02}"))
    } else {
        format(buf, format_args!("{m:02}:{s:02}"))
    }
}

/// "Start 25 min" (or "1 h 30", "45 s").
fn timer_label(secs: u32, buf: &mut [u8; 24]) -> &str {
    match (secs / 3600, secs / 60 % 60, secs % 60) {
        (0, 0, s) => format(buf, format_args!("Start {s} s")),
        (0, m, 0) => format(buf, format_args!("Start {m} min")),
        (0, m, s) => format(buf, format_args!("Start {m}:{s:02}")),
        (h, 0, _) => format(buf, format_args!("Start {h} h")),
        (h, m, _) => format(buf, format_args!("Start {h} h {m}")),
    }
}

/// Seconds left on `t`.
fn left(t: Timer, now_ms: u32) -> u32 {
    t.end.wrapping_sub(now_ms).div_ceil(1000)
}

/// The pictures loaded for what is on screen, upright RGB565, a row after
/// another.
#[derive(Default)]
pub struct Pictures<'a> {
    /// For each tile ([`Book::on_tile`]), [`TILE_PICTURE`] in size.
    pub tiles: [Option<&'a [u16]>; PAGE],
    /// For the quick look ([`Book::looking`]), [`LOOK_PICTURE`] in size.
    pub look: Option<&'a [u16]>,
}

pub fn draw(c: &mut Canvas<'_>, b: &Book, pictures: &Pictures<'_>, now_ms: u32, pressed: Option<Target>) {
    if b.editing {
        let draft = match pressed {
            Some(Target::Draft(t)) => Some(t),
            _ => None,
        };
        b.draft.draw(
            c,
            draft,
            pressed == Some(Target::Back),
            b.armed == Armed::Delete,
        );
    } else if b.open {
        draw_recipe(c, b, now_ms, pressed);
    } else if let Some(i) = b.looking() {
        draw_look(c, b, i, pictures.look, pressed);
    } else {
        draw_list(c, b, &pictures.tiles, pressed);
    }
}

/// A recipe's picture, or its first letter until there is one.
fn draw_picture(c: &mut Canvas<'_>, r: Rect, picture: Option<&[u16]>, title: &str) {
    match picture {
        Some(px) => c.image(r, 12, px),
        None => {
            c.round_rect(r, 12, theme::ACCENT_DIM, 255);
            c.text_centered(&TITLE, r, theme::TEXT, title.chars().next().map_or("?", |f| &title[..f.len_utf8()]));
        }
    }
}

/// What a recipe is, to decide on it: picture, notes, ingredients.
fn draw_look(c: &mut Canvas<'_>, b: &Book, i: usize, picture: Option<&[u16]>, pressed: Option<Target>) {
    let r = b.looked_at();
    let steps = r.steps().count();
    let minutes = r.steps().filter_map(duration).sum::<u32>().div_ceil(60);
    let at = b.shown().position(|s| s == i).unwrap_or(0) + 1;
    let mut buf = [0u8; 80];
    let mut w = Text { buf: &mut buf, len: 0 };
    {
        use core::fmt::Write;
        let _ = write!(w, "{at} of {}  -  {steps} step{}", b.shown().count(), if steps == 1 { "" } else { "s" });
        let _ = match (minutes / 60, minutes % 60) {
            (0, 0) => Ok(()),
            (0, m) => write!(w, "  -  timers {m} min"),
            (h, 0) => write!(w, "  -  timers {h} h"),
            (h, m) => write!(w, "  -  timers {h} h {m} min"),
        };
    }
    let Text { buf, len } = w;
    widgets::top_bar(c, "", core::str::from_utf8(&buf[..len]).unwrap_or(""), pressed == Some(Target::Back));
    c.text_fit(&TITLE, 116, 62, COOK.x - 132, theme::TEXT, r.title);
    draw_picture(c, LOOK, picture, r.title);

    let notes = r.notes().filter(|l| tags_line(l).is_none());
    let (x, width) = (BEFORE.right() + 16, AFTER.x - BEFORE.right() - 32);
    for (k, line) in notes.flat_map(|l| wrap(&BODY, l, width)).take(3).enumerate() {
        let w = BODY.width(line).min(width);
        c.text_fit(&BODY, x + (width - w) / 2, LOOK.bottom() + 44 + k as i32 * 34, width, theme::TEXT, line);
    }

    c.round_rect(LOOK_LIST, 20, theme::CARD, 255);
    let x = LOOK_LIST.x + PAD;
    c.text(&LABEL, x, LOOK_LIST.y + 40, theme::ACCENT, "Ingredients");
    // Each ingredient's first line has a dot.
    let lines = r.ingredients().flat_map(|l| {
        wrap(&BODY, l, LOOK_LIST.w - 2 * PAD - 20).enumerate().map(|(k, text)| (k == 0, text))
    });
    let count = lines.clone().count();
    let fit = if count > LOOK_ROWS { LOOK_ROWS - 1 } else { LOOK_ROWS };
    let base = |k: usize| LOOK_LIST.y + 82 + k as i32 * 35;
    for (k, (first, text)) in lines.clone().take(fit).enumerate() {
        if first {
            c.circle(x + 5, base(k) - 8, 4, theme::ACCENT, 255);
        }
        c.text_fit(&BODY, x + 20, base(k), LOOK_LIST.w - 2 * PAD - 20, theme::TEXT, text);
    }
    if count > fit {
        let more = lines.skip(fit).filter(|(first, _)| *first).count();
        let mut buf = [0; 24];
        let more = if more == 0 { "..." } else { format(&mut buf, format_args!("{more} more")) };
        c.text(&BODY, x + 20, base(fit), theme::MUTED, more);
    } else if count == 0 {
        c.text(&BODY, x, base(0), theme::MUTED, "None listed");
    }

    for (t, area) in targets(b) {
        let down = pressed == Some(t);
        match t {
            Target::Cook => {
                let label = if b.is_cooking(i) {
                    "Keep cooking"
                } else if b.armed == Armed::Cook {
                    "Stop timers?"
                } else {
                    "Cook this"
                };
                widgets::button(c, area, label, Kind::Primary, down);
            }
            Target::Before | Target::After => {
                let (cx, cy) = area.center();
                c.round_rect(area, 14, if down { theme::CARD_HI } else { theme::CARD }, 255);
                let s = if t == Target::After { 1.0 } else { -1.0 };
                let (x, y) = (cx as f32, cy as f32);
                c.triangle([(x + s * 12.0, y), (x - s * 8.0, y - 13.0), (x - s * 8.0, y + 13.0)], theme::TEXT);
            }
            _ => {}
        }
    }
}

fn draw_list(c: &mut Canvas<'_>, b: &Book, pictures: &[Option<&[u16]>; PAGE], pressed: Option<Target>) {
    let shown = b.shown().count();
    let mut sub = [0u8; 48];
    let subtitle = match (b.count, b.filter) {
        (0, _) => "Tap a recipe to look at it",
        (1, 0) => "1 recipe",
        (n, 0) => format(&mut sub, format_args!("{n} recipes")),
        (n, _) => format(&mut sub, format_args!("{shown} of {n} recipes")),
    };
    widgets::top_bar(c, "Recipes", subtitle, pressed == Some(Target::Back));
    if b.tag_count == 0 && b.count > 0 {
        c.text(
            &SMALL,
            CHIPS.x + 4,
            CHIPS.y + 30,
            theme::MUTED,
            "Add a note like \"Tags: dinner, quick\" to a recipe to sort recipes by tag.",
        );
    }
    for (t, r) in targets(b) {
        let down = pressed == Some(t);
        match t {
            Target::New => widgets::button(c, r, "New recipe", Kind::Primary, down),
            Target::All | Target::Tag(_) => {
                let (label, on) = match t {
                    Target::Tag(i) => (b.tag(i), b.filter & 1 << i != 0),
                    _ => ("All", b.filter == 0),
                };
                let face = match (on, down) {
                    (true, _) => theme::ACCENT,
                    (false, true) => theme::CARD_HI,
                    (false, false) => theme::CARD,
                };
                c.round_rect(r, r.h / 2, face, 255);
                let ink = if on { theme::ON_ACCENT } else { theme::TEXT };
                let w = BODY.width(label).min(r.w - 24);
                c.text_fit(&BODY, r.x + (r.w - w) / 2, r.y + 33, r.w - 24, ink, label);
            }
            Target::MoreTags => {
                c.round_rect(r, r.h / 2, if down { theme::CARD_HI } else { theme::CARD }, 255);
                let (cx, cy) = r.center();
                widgets::arrow_right(c, cx, cy, theme::TEXT);
            }
            Target::Recipe(i) => {
                c.round_rect(r, 16, if down { theme::CARD_HI } else { theme::CARD }, 255);
                let Some(index) = b.on_tile(i) else {
                    continue;
                };
                let mut buf = [0; NAME_MAX];
                let shown = display_name(b.name(index), &mut buf);
                let (pw, ph) = (TILE_PICTURE.0 as i32, TILE_PICTURE.1 as i32);
                let picture = Rect::new(r.x + TILE_INSET, r.y + TILE_INSET, pw, ph);
                draw_picture(c, picture, pictures[i], shown);
                let cooking = b.is_cooking(index);
                let mut detail = [0u8; 96];
                let detail = tile_detail(b, index, &mut detail);
                let two = cooking || !detail.is_empty();
                let (x, w) = (r.x + 14, r.w - 28);
                let font = if BODY.width(shown) <= w { &BODY } else { &SMALL };
                c.text_fit(font, x, picture.bottom() + if two { 25 } else { 36 }, w, theme::TEXT, shown);
                if cooking {
                    c.text(&SMALL, x, picture.bottom() + 48, theme::ACCENT, "Cooking now");
                } else if two {
                    c.text_fit(&SMALL, x, picture.bottom() + 48, w, theme::MUTED, detail);
                }
            }
            Target::Up => arrow(c, r, true, down),
            Target::Down => arrow(c, r, false, down),
            _ => {}
        }
    }
    let note = if !b.message.is_empty() {
        b.message
    } else if b.count == 0 {
        "No recipes yet: tap New recipe, or send some from the app."
    } else if shown == 0 {
        "No recipe has all of those tags."
    } else {
        ""
    };
    if !note.is_empty() {
        c.text(&BODY, 512 - BODY.width(note) / 2, 320, theme::MUTED, note);
    }
}

/// Under a recipe's name in the list: its tags.
fn tile_detail<'a>(b: &Book, i: usize, buf: &'a mut [u8; 96]) -> &'a str {
    use core::fmt::Write;
    let mut w = Text { buf, len: 0 };
    let mask = b.recipe_tags.get(i).copied().unwrap_or(0);
    for t in (0..b.tag_count).filter(|&t| mask & 1 << t != 0) {
        let _ = write!(w, "{}{}", if w.len > 0 { ", " } else { "" }, b.tag(t));
    }
    let Text { buf, len } = w;
    let text = &buf[..len];
    // Cut at the last whole character when it was full.
    let whole = core::str::from_utf8(text).map_or_else(|e| e.valid_up_to(), |_| len);
    core::str::from_utf8(&text[..whole]).unwrap_or("")
}

fn draw_recipe(c: &mut Canvas<'_>, b: &Book, now_ms: u32, pressed: Option<Target>) {
    let r = b.recipe();
    let steps = r.steps().count();
    let done = (0..steps).filter(|&s| bit(b.done, s)).count();
    let mut sub = [0u8; 40];
    let subtitle = match steps {
        0 => "No steps",
        n if done == n => format(&mut sub, format_args!("All {n} steps done")),
        n => format(
            &mut sub,
            format_args!("Step {} of {n}, {done} done", b.step + 1),
        ),
    };
    widgets::top_bar(c, "", subtitle, pressed == Some(Target::Back));
    let pictures = b.cooking_pictures();
    let title_end = if pictures > 0 { PICTURES.x } else { START_OVER.x };
    c.text_fit(&TITLE, 116, 62, title_end - 132, theme::TEXT, r.title);

    // Ingredients.
    c.round_rect(INGREDIENTS, 20, theme::CARD, 255);
    let total = r.ingredients().count();
    let got = (0..total).filter(|&i| bit(b.got, i)).count();
    let x = INGREDIENTS.x + PAD;
    let end = x + c.text(&LABEL, x, INGREDIENTS.y + 40, theme::ACCENT, "Ingredients");
    if total > 0 {
        let mut buf = [0; 16];
        c.text(
            &SMALL,
            end + 12,
            INGREDIENTS.y + 40,
            theme::MUTED,
            format(&mut buf, format_args!("{got} of {total}")),
        );
    }
    let scaling = b.scale != 0;
    for (i, line) in rows(r).skip(b.more).take(ROWS).enumerate() {
        let area = row(i);
        let base = area.y + 26;
        let Some(item) = line.item else {
            c.text(&BODY, x, base, theme::TEXT, line.text);
            continue;
        };
        if pressed == Some(Target::Ingredient(item)) {
            c.fill_rect(
                Rect::new(area.x + 8, area.y, area.w - 16, area.h),
                theme::CARD_HI,
            );
        }
        let ticked = bit(b.got, item);
        let color = if ticked { theme::MUTED } else { theme::TEXT };
        let tx = x + 36;
        // Scaled, the amount is swapped in where the written one was.
        let mut buf = [0; 24];
        let (amount, rest) = match amount(line.text).filter(|_| scaling && line.first) {
            Some((_, _, rest)) => (scaled(line.text, b.scaling(), &mut buf).0, rest),
            None => ("", line.text),
        };
        if line.first {
            tick_box(c, x + 12, area.y + ROW_H / 2, 12, ticked);
        }
        let mut w = 0;
        if !amount.is_empty() {
            w = c.text(&BODY, tx, base, if ticked { theme::MUTED } else { theme::ACCENT }, amount);
            w += BODY.width(" ");
        }
        w += c.text(&BODY, tx + w, base, color, rest);
        if ticked && w > 0 {
            c.fill_rect(Rect::new(tx, base - 9, w, 2), theme::MUTED);
        }
    }
    if rows(r).next().is_none() {
        c.text(&BODY, x, ROWS_Y + 26, theme::MUTED, "None listed");
    }
    if total > 0 {
        let label = SCALE_NAMES[(b.scale + 1) as usize];
        let between = Rect::new(
            SMALLER.right(),
            SMALLER.y,
            BIGGER.x - SMALLER.right(),
            SMALLER.h,
        );
        c.text_centered(
            &SMALL,
            between,
            if scaling { theme::ACCENT } else { theme::MUTED },
            label,
        );
    }

    // The step.
    c.round_rect(STEP, 20, theme::CARD, 255);
    let width = STEP.w - 2 * PAD - 40;
    let bottom = LESS.y - 8;
    let text = r
        .steps()
        .nth(b.step)
        .unwrap_or("Nothing to do: this recipe has no steps. Tap Change to add some.");
    let big = wrap(&LABEL, text, width).count() as i32 * 40 <= bottom - STEP.y - PAD;
    let (font, line_h) = if big { (&LABEL, 40) } else { (&BODY, 34) };
    let finished = bit(b.done, b.step);
    let mut y = STEP.y + PAD + font.ascent;
    for line in wrap(font, text, width) {
        if y > bottom {
            break;
        }
        c.text(
            font,
            STEP.x + PAD,
            y,
            if finished { theme::MUTED } else { theme::TEXT },
            line,
        );
        y += line_h;
    }
    if finished {
        tick_box(c, STEP.right() - 34, STEP.y + 34, 16, true);
    }
    let secs = b.step_secs(b.step);
    let has_timer = targets(b).any(|(t, _)| t == Target::StepTimer);
    if steps > 0 && !has_timer {
        let note = if b.timer_for(b.step).is_none() && secs > 0 {
            "3 timers running"
        } else {
            "No timer"
        };
        c.text_centered(&BODY, STEP_TIMER, theme::MUTED, note);
    }

    for (t, area) in targets(b) {
        let down = pressed == Some(t);
        match t {
            Target::StartOver => {
                let (label, kind) = if b.armed == Armed::StartOver {
                    ("Sure?", Kind::Primary)
                } else {
                    ("Start over", Kind::Quiet)
                };
                widgets::button(c, area, label, kind, down);
            }
            Target::Edit => widgets::button(c, area, "Change", Kind::Normal, down),
            Target::Pictures => {
                let mut buf = [0; 16];
                let label = format(&mut buf, format_args!("Photos {pictures}"));
                widgets::button(c, area, label, Kind::Normal, down);
            }
            Target::Smaller | Target::Less => sign(c, area, false, down),
            Target::Bigger | Target::More => sign(c, area, true, down),
            Target::MoreUp => arrow(c, area, true, down),
            Target::MoreDown => arrow(c, area, false, down),
            Target::Prev => widgets::button(c, area, "Back", Kind::Normal, down),
            Target::Next => widgets::button(c, area, "Next", Kind::Normal, down),
            Target::Dot(s) => {
                let (cx, cy) = area.center();
                if bit(b.done, s) {
                    c.circle(cx, cy, DOT / 2, theme::ACCENT_DIM, 255);
                    tick(c, cx, cy, 20.0, theme::ACCENT);
                } else {
                    c.circle(
                        cx,
                        cy,
                        DOT / 2,
                        if down { theme::CARD_HI } else { theme::CARD },
                        255,
                    );
                    let mut buf = [0; 8];
                    let n = format(&mut buf, format_args!("{}", s + 1));
                    c.text_centered(
                        &SMALL,
                        area,
                        if s == b.step {
                            theme::TEXT
                        } else {
                            theme::MUTED
                        },
                        n,
                    );
                }
                if s == b.step {
                    c.ring(cx, cy, DOT / 2, 3, theme::ACCENT);
                }
            }
            Target::Done => {
                let (label, kind) = if finished {
                    ("Undo", Kind::Normal)
                } else {
                    ("Done", Kind::Primary)
                };
                widgets::button(c, area, label, kind, down);
            }
            Target::StepTimer => match b.timer_for(b.step).map(|i| b.timers[i]) {
                Some(timer) if timer.rung(now_ms) => ringing(c, area, now_ms, "Stop"),
                Some(timer) => {
                    c.round_rect(
                        area,
                        area.h / 2,
                        if down {
                            theme::CARD_HI
                        } else {
                            theme::ACCENT_DIM
                        },
                        255,
                    );
                    let (mut buf, mut out) = ([0; 16], [0; 32]);
                    let label = format(
                        &mut out,
                        format_args!("{}  Stop", clock(left(timer, now_ms), &mut buf)),
                    );
                    c.text_centered(&LABEL, area, theme::TEXT, label);
                }
                None => {
                    let mut buf = [0; 24];
                    widgets::button(c, area, timer_label(secs, &mut buf), Kind::Normal, down);
                }
            },
            Target::Chip(i) => {
                let timer = b.timers[i];
                let mut buf = [0; 16];
                let name = format(&mut buf, format_args!("Step {}", timer.step));
                if timer.rung(now_ms) {
                    ringing(c, area, now_ms, name);
                    continue;
                }
                let here = timer.step() == Some(b.step);
                c.round_rect(
                    area,
                    16,
                    if down || here {
                        theme::CARD_HI
                    } else {
                        theme::CARD
                    },
                    255,
                );
                c.text(&SMALL, area.x + 12, area.y + 24, theme::MUTED, name);
                let mut buf = [0; 16];
                let time = clock(left(timer, now_ms), &mut buf);
                let font = if LABEL.width(time) <= area.w - 20 {
                    &LABEL
                } else {
                    &BODY
                };
                c.text(font, area.x + 12, area.y + 54, theme::TEXT, time);
            }
            _ => {}
        }
    }
}

/// A timer that has run out: flashes each half second until tapped.
fn ringing(c: &mut Canvas<'_>, r: Rect, now_ms: u32, label: &str) {
    let on = now_ms / 500 % 2 == 0;
    c.round_rect(r, 16, if on { theme::DANGER } else { theme::CARD_HI }, 255);
    c.text_centered(&LABEL, r, theme::TEXT, label);
}

#[cfg(test)]
mod tests;
