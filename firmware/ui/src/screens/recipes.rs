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
//! `1.`) are dropped. A dish made of parts names each on a line of its own,
//! ending in a colon and without a list mark, above its ingredients and
//! again above its steps: `Dough:`, `Filling:`, `Frosting:` ([`parser::part`]).
//! Lines before the first heading are notes, shown above
//! the ingredients; a file without headings is all steps. A note
//! `Tags: dinner, quick` files the recipe under those tags: the list
//! filters by them (a recipe shows when it has every tag picked).
//!
//! Pictures of a recipe are JPEGs next to it in `/RECIPES`, named after
//! its file: `Lasagna.jpg`, `Lasagna_2.jpg`, `Lasagna 3.jpg` for
//! `Lasagna.txt` ([`picture_of`]). The first is the recipe's tile; a tap on
//! the quick look's picture, or Photos while cooking, shows them all.

mod book;
mod draw;
mod parser;
mod servings;
mod timers;

pub use draw::{Pictures, draw};
pub use parser::{Recipe, duration, picture_of, with_tag};
use parser::{Section, same_part, tags_line};
use servings::{amount, scaled};
use timers::{FREE, Timer, left};

pub(crate) mod edit;

use crate::focus::Stop;
use crate::fonts::{BODY, LABEL, SMALL, TITLE};
use super::shelf::{self, Look, Row as Side, Tile};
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
/// Longest name of a part (bytes).
const PART_MAX: usize = 48;

/// Tags known across the recipes (a bit each).
pub const MAX_TAGS: usize = 32;
/// Longest tag kept (bytes).
const TAG_MAX: usize = 24;

/// Recipes per page, beside the tags.
pub const PAGE: usize = COLUMNS * shelf::LINES;
const COLUMNS: usize = shelf::BESIDE;
const NEW: Rect = Rect::new(786, 30, 198, 56);
const CHANGE: Rect = Rect::new(640, 30, 130, 56);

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

/// A dish made of parts has a tab for each over the cards, which begin
/// lower ([`Book::cards`]).
const TABS_Y: i32 = 112;
const TAB_H: i32 = 48;
const TAB_W: i32 = 240;
const TAB_GAP: i32 = 8;
const TABS_H: i32 = 52;
/// Most tabs, with the one for all ingredients.
const MAX_TABS: usize = 7;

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
/// Beside a step too long for the card: scrolling, from the card's top.
const STEP_SCROLL: Rect = Rect::new(914, 12, 58, 58);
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
    /// On the left: all recipes, the tags, and "New tag".
    Tag(Side),
    /// Choose the recipes of the tag shown.
    Change,
    /// From the quick look: the recipe before or after, or cook this one.
    Before,
    After,
    Cook,
    /// Show the recipe's pictures.
    Pictures,
    StartOver,
    Edit,
    /// Show the ingredients of part `i` (0: all) and go to its steps.
    Part(usize),
    /// Tick ingredient `i` off (or back on).
    Ingredient(usize),
    Smaller,
    Bigger,
    MoreUp,
    MoreDown,
    /// Go to step `i`.
    Dot(usize),
    /// Scroll a long step.
    StepUp,
    StepDown,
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
    /// Choose the recipes of [`Book::tag_shown`], or of a new tag if none is.
    Tags,
    /// Write [`Book::saved`] to the card, then delete [`Book::replaced`].
    Save,
    /// Delete [`Book::cooking`], then [`Book::forget`] it.
    Delete,
    /// Show the pictures of [`Book::viewed`] ([`picture_of`]).
    Pictures,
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
    /// The tag picked, its bit; 0: all recipes are shown.
    filter: u32,
    /// The first row shown on the left.
    row: usize,
    /// A drag scrolls from here (the list's or the ingredients' first row).
    anchor: usize,
    /// And the left list's.
    row_anchor: usize,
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
    /// First line of the step shown.
    line: usize,
    /// The part whose ingredients are shown, from 1; 0: all.
    part: usize,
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

    /// What the step's card says.
    fn step_text(&self) -> &str {
        self.recipe().steps().nth(self.step).unwrap_or("Nothing to do: this recipe has no steps. Tap Change to add some.")
    }

    /// The step's part, when no tab says so.
    fn step_label(&self) -> Option<&str> {
        self.recipe().step_part(self.step).filter(|_| self.part == 0 || self.part_of(self.step) != self.part)
    }

    /// How the step is written, and the last line it scrolls to: large when
    /// all of it fits, else smaller, and beside the scroll buttons if need be.
    fn step_page(&self) -> (Page, usize) {
        let card = self.cards().1;
        let top = card.y + PAD + if self.step_label().is_some() { 36 } else { 0 };
        let room = LESS.y - 8 - top;
        let width = card.w - 2 * PAD - 40;
        let page = |font, line_h, width| Page { font, line_h, width, top, lines: (room / line_h) as usize };
        let count = |p: &Page| wrap(p.font, self.step_text(), p.width).count();
        let (big, small) = (page(&LABEL, 40, width), page(&BODY, 34, width));
        if let Some(p) = [big, small].into_iter().find(|p| count(p) <= p.lines) {
            return (p, 0);
        }
        let p = page(&BODY, 34, STEP_SCROLL.x - card.x - 2 * PAD);
        let last = count(&p).saturating_sub(p.lines);
        (p, last)
    }

    /// Go to `step`; when it is of another part, so are the ingredients.
    fn go(&mut self, step: usize) {
        let r = self.recipe();
        if r.step_part(step) != r.step_part(self.step) {
            self.show_part(self.part_of(step));
        }
        (self.step, self.line) = (step, 0);
    }

    fn show_part(&mut self, part: usize) {
        if self.part != part {
            (self.part, self.more) = (part, 0);
        }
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
            Target::Tag(Side::At(0)) => (self.filter, self.scroll) = (0, 0),
            Target::Tag(Side::At(i)) if i <= self.tag_count => (self.filter, self.scroll) = (1 << (i - 1), 0),
            Target::Tag(Side::At(_)) => {
                (self.filter, self.scroll) = (0, 0);
                return Action::Tags;
            }
            Target::Tag(t) => self.row = shelf::rows_paged(self.tag_rows(), self.row, t == Side::Down),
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
            Target::Change => return Action::Tags,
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
            Target::Part(i) => {
                self.show_part(i);
                let steps = self.recipe().steps().count();
                if i > 0
                    && self.part_of(self.step) != i
                    && let Some(step) = (0..steps).find(|&s| self.part_of(s) == i)
                {
                    (self.step, self.line) = (step, 0);
                }
            }
            Target::Ingredient(i) if i < TRACKED => self.got ^= 1 << i,
            Target::Ingredient(_) => {}
            Target::Smaller => self.scale = (self.scale - 1).max(-1),
            Target::Bigger => self.scale = (self.scale + 1).min(SCALES.len() as i8 - 2),
            Target::MoreUp => self.more = self.more.saturating_sub(self.fit() - 1),
            Target::MoreDown => self.more += self.fit() - 1,
            Target::StepUp => self.line = self.line.saturating_sub(self.step_page().0.lines - 1),
            Target::StepDown => {
                let (page, last) = self.step_page();
                self.line = (self.line + page.lines - 1).min(last);
            }
            Target::Dot(i) => self.go(i),
            Target::Prev => self.go(self.step.saturating_sub(1)),
            Target::Next => {
                self.go((self.step + 1).min(self.recipe().steps().count().saturating_sub(1)))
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
                    self.go(s);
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
                        self.go(step);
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

/// The first step number shown: the current step stays in view.
fn first_dot(step: usize, steps: usize) -> usize {
    step.saturating_sub(MAX_DOTS / 2)
        .min(steps.saturating_sub(MAX_DOTS))
}

fn tab(i: usize, tabs: usize) -> Rect {
    let n = tabs.max(1) as i32;
    let w = ((STEP.right() - INGREDIENTS.x + TAB_GAP) / n - TAB_GAP).min(TAB_W);
    Rect::new(INGREDIENTS.x + i as i32 * (w + TAB_GAP), TABS_Y, w, TAB_H)
}

/// The rects under the tabs are `lower`.
fn dot(i: usize, lower: i32) -> Rect {
    Rect::new(DOTS_X + i as i32 * (DOT + DOT_GAP), DOTS_Y + lower, DOT, DOT)
}

fn chip(i: usize) -> Rect {
    Rect::new(CHIP_X + i as i32 * (CHIP_W + 12), CHIP_Y, CHIP_W, CHIP_H)
}

/// How the step is written on its card.
struct Page {
    font: &'static Font,
    line_h: i32,
    width: i32,
    /// The top of the first line, and how many fit.
    top: i32,
    lines: usize,
}

/// One row of the ingredients card.
#[derive(Clone, Copy)]
struct Row<'a> {
    /// The ingredient it belongs to; `None` for a note or a part's name.
    item: Option<usize>,
    /// The name of a part.
    part: bool,
    /// The ingredient's first row (it has the tick box, and the amount).
    first: bool,
    text: &'a str,
}

/// Every row of the ingredients card: the notes, then the ingredients under
/// the names of their parts; or only the ingredients of part `only`, from 1.
fn rows<'a>(r: Recipe<'a>, only: usize) -> impl Iterator<Item = Row<'a>> + Clone + 'a {
    let width = INGREDIENTS.w - 2 * PAD;
    let notes = r.notes().filter(move |l| only == 0 && tags_line(l).is_none()).flat_map(move |l| {
        wrap(&BODY, l, width).map(|text| Row {
            item: None,
            part: false,
            first: false,
            text,
        })
    });
    let numbered = r.entries(Section::Ingredients).scan((0, 0), move |(next, of), (part, l)| {
        let i = *next;
        *next += usize::from(!part);
        *of += usize::from(part);
        Some((only == 0 || !part && *of == only).then_some((i, part, l)))
    });
    let numbered = numbered.flatten();
    let items = numbered.flat_map(move |(i, part, l)| {
        let width = if part { width } else { width - 36 - AMOUNT_ROOM };
        wrap(&BODY, l, width).enumerate().map(move |(k, text)| Row {
            item: (!part).then_some(i),
            part,
            first: k == 0,
            text,
        })
    });
    notes.chain(items)
}

fn row(i: usize, lower: i32) -> Rect {
    Rect::new(
        INGREDIENTS.x,
        ROWS_Y + lower + i as i32 * ROW_H,
        INGREDIENTS.w,
        ROW_H,
    )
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
    // A first recipe comes before any tag.
    let tags = shelf::rows(b.tag_rows(), b.row).filter(move |_| list && b.count > 0);
    let pictures = cook && b.cooking_pictures() > 0;
    let r = b.recipe();
    let steps = if cook { r.steps().count() } else { 0 };
    let row_count = if cook { rows(r, b.part).count() } else { 0 };
    let (tabs, lower, fit) = if cook { (b.tabs(), b.lower(), b.fit()) } else { (0, 0, 0) };
    let last_line = if cook { b.step_page().1 } else { 0 };
    let step_scroll = move |i: i32| {
        let r = STEP_SCROLL;
        Rect::new(r.x, STEP.y + lower + r.y + i * (r.h + 8), r.w, r.h)
    };
    let first = first_dot(b.step, steps);
    let running = b.timer_for(b.step).is_some();
    let free = b.timers.iter().any(|t| t.step == 0);
    let step_timer = steps > 0 && (running || (free && b.step_secs(b.step) > 0));
    let ingredient_rows = rows(r, b.part)
        .skip(b.more)
        .take(fit)
        .enumerate()
        .filter_map(move |(i, line)| Some((Target::Ingredient(line.item?), row(i, lower))));
    let has_ingredients = cook && r.ingredients().next().is_some();
    [(Target::Back, widgets::BACK)]
        .into_iter()
        .chain(list.then_some((Target::New, NEW)))
        .chain((list && b.filter != 0).then_some((Target::Change, CHANGE)))
        .chain(tags.map(|(t, r)| (Target::Tag(t), r)))
        .chain((0..shown).map(|i| (Target::Recipe(i), shelf::tile(i, COLUMNS))))
        .chain((list && b.scroll > 0).then_some((Target::Up, shelf::UP)))
        .chain((list && b.scroll < b.last_scroll()).then_some((Target::Down, shelf::DOWN)))
        .chain(look.map(|_| (Target::Cook, COOK)))
        .chain(look_pictures.then_some((Target::Pictures, LOOK)))
        .chain(b.beside(false).map(|_| (Target::Before, BEFORE)))
        .chain(b.beside(true).map(|_| (Target::After, AFTER)))
        .chain(pictures.then_some((Target::Pictures, PICTURES)))
        .chain(cook.then_some((Target::StartOver, START_OVER)))
        .chain(cook.then_some((Target::Edit, EDIT)))
        .chain((0..tabs).map(move |i| (Target::Part(i), tab(i, tabs))))
        .chain(ingredient_rows)
        .chain((has_ingredients && b.scale > -1).then_some((Target::Smaller, SMALLER)))
        .chain(
            (has_ingredients && b.scale + 2 < SCALES.len() as i8)
                .then_some((Target::Bigger, BIGGER)),
        )
        .chain((cook && b.more > 0).then_some((Target::MoreUp, MORE_UP)))
        .chain((cook && b.more + fit < row_count).then_some((Target::MoreDown, MORE_DOWN)))
        .chain((first..steps.min(first + MAX_DOTS)).map(move |s| (Target::Dot(s), dot(s - first, lower))))
        .chain((last_line > 0 && b.line > 0).then_some((Target::StepUp, step_scroll(0))))
        .chain((b.line < last_line).then_some((Target::StepDown, step_scroll(1))))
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
pub fn display_name<'a>(name: &[u8], buf: &'a mut [u8; NAME_MAX]) -> &'a str {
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

#[cfg(test)]
mod tests;
