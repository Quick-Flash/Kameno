/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Recipes: plain-text files from `/RECIPES`, read while cooking. A list of
//! recipes, then one recipe: its ingredients on the left, one step at a time
//! on the right, and a kitchen timer a step can start ("bake 25 minutes").
//!
//! A recipe file: the title on the first line, then an `Ingredients`
//! heading and its lines, then a `Steps` (or `Method`, `Directions`,
//! `Instructions`) heading and one step per line. List marks (`-`, `*`,
//! `1.`) are dropped. Lines before the first heading are notes, shown above
//! the ingredients; a file without headings is all steps.

use crate::fonts::{BODY, LABEL, SMALL, TITLE};
use crate::widgets::{self, Kind, theme};
use crate::{Canvas, Font, Rect};

/// Most recipes listed.
pub const MAX_RECIPES: usize = 64;
/// Longest file name kept.
pub const NAME_MAX: usize = 64;
/// Longest recipe read (bytes).
pub const TEXT_MAX: usize = 16 * 1024;

/// Recipes per page: 2 columns x 4 rows.
const PAGE: usize = 8;
const GRID: Rect = Rect::new(40, 128, 840, 360);
const TILE_H: i32 = 82;
const GAP: i32 = 12;
const UP: Rect = Rect::new(904, 128, 80, 172);
const DOWN: Rect = Rect::new(904, 316, 80, 172);

const INGREDIENTS: Rect = Rect::new(40, 120, 400, 460);
const STEP: Rect = Rect::new(460, 120, 524, 376);
const PREV: Rect = Rect::new(460, 516, 150, 64);
const TIMER: Rect = Rect::new(626, 516, 192, 64);
const NEXT: Rect = Rect::new(834, 516, 150, 64);
/// Scroll the ingredients, at the bottom of their card.
const MORE_UP: Rect = Rect::new(330, 516, 50, 50);
const MORE_DOWN: Rect = Rect::new(386, 516, 50, 50);
const PAD: i32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Back,
    Recipe(usize),
    Up,
    Down,
    Prev,
    Next,
    Timer,
    MoreUp,
    MoreDown,
}

/// What a tap asks of the firmware.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Home,
    /// Read recipe `i` (its name: [`Book::name`]) into [`Book::open`].
    Load(usize),
}

/// The recipes and the one being read; all-zero is valid (no recipes),
/// for allocating straight into PSRAM.
pub struct Book {
    names: [[u8; NAME_MAX]; MAX_RECIPES],
    name_lens: [u8; MAX_RECIPES],
    count: usize,
    /// The recipe's text, when one is open.
    text: [u8; TEXT_MAX],
    text_len: usize,
    open: bool,
    /// First recipe shown in the list.
    scroll: usize,
    step: usize,
    /// First ingredient line shown.
    more: usize,
    /// When the timer ends, ms (the caller's clock).
    timer_end: Option<u32>,
    /// Shown in the list (loading, no SD card).
    message: &'static str,
}

impl Book {
    /// Empty the list (on entering the screen), back to the list view;
    /// then [`Book::add`] each recipe.
    pub fn clear(&mut self) {
        self.count = 0;
        self.open = false;
        self.scroll = 0;
    }

    /// List a recipe by its file name; false once the list is full.
    pub fn add(&mut self, name: &[u8]) -> bool {
        let n = name.len().min(NAME_MAX);
        let (Some(slot), Some(len)) = (self.names.get_mut(self.count), self.name_lens.get_mut(self.count)) else {
            return false;
        };
        slot[..n].copy_from_slice(&name[..n]);
        *len = n as u8;
        self.count += 1;
        true
    }

    pub fn set_message(&mut self, message: &'static str) {
        self.message = message;
    }

    /// Recipe `i`'s file name.
    pub fn name(&self, i: usize) -> &[u8] {
        let len = usize::from(self.name_lens.get(i).copied().unwrap_or(0));
        self.names.get(i).and_then(|n| n.get(..len)).unwrap_or(&[])
    }

    /// The buffer to read a recipe into; then [`Book::open`] with its length.
    pub fn text_buffer(&mut self) -> &mut [u8; TEXT_MAX] {
        &mut self.text
    }

    /// Show the recipe read into [`Book::text_buffer`], at its first step.
    pub fn open(&mut self, len: usize) {
        self.text_len = len.min(TEXT_MAX);
        // Cut at the last whole character.
        while core::str::from_utf8(&self.text[..self.text_len]).is_err() {
            self.text_len -= 1;
        }
        self.open = true;
        self.step = 0;
        self.more = 0;
    }

    fn recipe(&self) -> Recipe<'_> {
        Recipe::parse(core::str::from_utf8(self.text.get(..self.text_len).unwrap_or(&[])).unwrap_or(""))
    }

    /// The timer rang and nobody has stopped it yet.
    pub fn ringing(&self, now_ms: u32) -> bool {
        self.timer_end.is_some_and(|end| now_ms.wrapping_sub(end) as i32 >= 0)
    }

    /// Whether the screen changes each second (a timer runs).
    pub fn ticking(&self) -> bool {
        self.timer_end.is_some()
    }

    pub fn tap(&mut self, t: Target, now_ms: u32) -> Action {
        match t {
            Target::Back if self.open => self.open = false,
            Target::Back => return Action::Home,
            Target::Recipe(i) => return Action::Load(self.scroll + i),
            Target::Up => self.scroll = self.scroll.saturating_sub(PAGE),
            Target::Down => self.scroll += PAGE,
            Target::Prev => self.step = self.step.saturating_sub(1),
            Target::Next => self.step = (self.step + 1).min(self.recipe().steps().count().saturating_sub(1)),
            Target::MoreUp => self.more = self.more.saturating_sub(MORE_STEP),
            Target::MoreDown => self.more += MORE_STEP,
            Target::Timer => {
                let secs = self.recipe().steps().nth(self.step).and_then(duration);
                self.timer_end = match (self.timer_end, secs) {
                    (Some(_), _) | (None, None) => None,
                    (None, Some(secs)) => Some(now_ms.wrapping_add(secs * 1000)),
                };
            }
        }
        Action::None
    }
}

/// Ingredient lines one scroll moves.
const MORE_STEP: usize = 6;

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
    let word = line.trim().trim_start_matches('#').trim().trim_end_matches(':').trim();
    let is = |w: &str| word.eq_ignore_ascii_case(w);
    if is("ingredients") {
        Some(Section::Ingredients)
    } else if is("steps") || is("method") || is("directions") || is("instructions") || is("preparation") {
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
    match line.get(digits..).and_then(|rest| rest.strip_prefix(['.', ')'])) {
        Some(rest) if digits > 0 => rest.trim_start(),
        _ => line,
    }
}

impl<'a> Recipe<'a> {
    pub fn parse(text: &'a str) -> Self {
        let title = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
        let body = text.trim_start();
        let body = body.get(body.find(title).map_or(0, |i| i + title.len())..).unwrap_or("");
        Recipe { title: title.trim_start_matches('#').trim(), text: body }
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
                // A file without headings is all steps.
                let here = if any_heading { *section } else { Section::Steps };
                Some((here == want).then(|| unmarked(line)))
            })
            .flatten()
            .filter(|l| !l.is_empty())
    }

    pub fn notes(self) -> impl Iterator<Item = &'a str> + Clone {
        self.lines(Section::Notes)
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
            tenths = tenths.saturating_mul(10).saturating_add(u32::from(d - b'0') * 10);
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
fn wrap<'a>(font: &'a Font, text: &'a str, width: i32) -> impl Iterator<Item = &'a str> + Clone + 'a {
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

fn tile(i: usize) -> Rect {
    let (col, row) = ((i % 2) as i32, (i / 2) as i32);
    let w = (GRID.w - GAP) / 2;
    Rect::new(GRID.x + col * (w + GAP), GRID.y + row * (TILE_H + GAP), w, TILE_H)
}

fn rect(t: Target) -> Rect {
    match t {
        Target::Back => widgets::BACK,
        Target::Recipe(i) => tile(i),
        Target::Up => UP,
        Target::Down => DOWN,
        Target::Prev => PREV,
        Target::Next => NEXT,
        Target::Timer => TIMER,
        Target::MoreUp => MORE_UP,
        Target::MoreDown => MORE_DOWN,
    }
}

/// Ingredient (and note) lines that fit in their card.
const INGREDIENT_ROWS: usize = 12;

/// Every wrapped line of the ingredients card: (a note?, an ingredient's
/// first line?, the line).
fn ingredient_lines<'a>(r: Recipe<'a>) -> impl Iterator<Item = (bool, bool, &'a str)> + Clone + 'a {
    let width = INGREDIENTS.w - 2 * PAD;
    r.notes()
        .flat_map(move |l| wrap(&SMALL, l, width).map(|w| (true, false, w)))
        .chain(r.ingredients().flat_map(move |l| wrap(&BODY, l, width - 18).enumerate().map(|(i, w)| (false, i == 0, w))))
}

fn targets(b: &Book) -> impl Iterator<Item = Target> + '_ {
    let list = (!b.open).then_some(());
    let shown = b.count.saturating_sub(b.scroll).min(PAGE);
    let r = b.recipe();
    let steps = if b.open { r.steps().count() } else { 0 };
    let lines = if b.open { ingredient_lines(r).count() } else { 0 };
    let timer = b.open && (b.timer_end.is_some() || r.steps().nth(b.step).and_then(duration).is_some());
    [Target::Back]
        .into_iter()
        .chain(list.into_iter().flat_map(move |()| (0..shown).map(Target::Recipe)))
        .chain((list.is_some() && b.scroll > 0).then_some(Target::Up))
        .chain((list.is_some() && b.scroll + PAGE < b.count).then_some(Target::Down))
        .chain((b.open && b.step > 0).then_some(Target::Prev))
        .chain((b.open && b.step + 1 < steps).then_some(Target::Next))
        .chain(timer.then_some(Target::Timer))
        .chain((b.open && b.more > 0).then_some(Target::MoreUp))
        .chain((b.open && b.more + INGREDIENT_ROWS < lines).then_some(Target::MoreDown))
}

/// The control at (x, y).
pub fn target(b: &Book, x: i32, y: i32) -> Option<Target> {
    targets(b).find(|&t| rect(t).contains(x, y))
}

/// A file name without its extension, `_` as spaces, into `buf`.
fn display_name<'a>(name: &[u8], buf: &'a mut [u8; NAME_MAX]) -> &'a str {
    let stem = name.iter().rposition(|&c| c == b'.').map_or(name, |dot| &name[..dot]);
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
    c.round_rect(r, 14, if pressed { theme::CARD_HI } else { theme::CARD }, 255);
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

/// Formats into a byte buffer (cut when full).
struct Text<'a> {
    buf: &'a mut [u8],
    len: usize,
}

impl<'a> Text<'a> {
    fn new(buf: &'a mut [u8]) -> Self {
        Text { buf, len: 0 }
    }

    fn into_str(self) -> &'a str {
        let Text { buf, len } = self;
        core::str::from_utf8(&buf[..len]).unwrap_or("")
    }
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

/// "mm:ss", or "h:mm:ss" from an hour.
fn clock(secs: u32, buf: &mut [u8; 8]) -> &str {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    let digits = |d: u32| b'0' + (d % 10) as u8;
    let len = if h > 0 {
        *buf = [digits(h), b':', digits(m / 10), digits(m), b':', digits(s / 10), digits(s), 0];
        7
    } else {
        *buf = [digits(m / 10), digits(m), b':', digits(s / 10), digits(s), 0, 0, 0];
        5
    };
    core::str::from_utf8(&buf[..len]).unwrap_or("")
}

/// "Start 25 min" (or "1 h 30 min", "45 s").
fn timer_label(secs: u32, buf: &mut [u8; 24]) -> &str {
    use core::fmt::Write;
    let mut w = Text::new(buf);
    let _ = match (secs / 3600, secs / 60 % 60, secs % 60) {
        (0, 0, s) => write!(w, "Start {s} s"),
        (0, m, _) => write!(w, "Start {m} min"),
        (h, 0, _) => write!(w, "Start {h} h"),
        (h, m, _) => write!(w, "Start {h} h {m}"),
    };
    w.into_str()
}

pub fn draw(c: &mut Canvas<'_>, b: &Book, now_ms: u32, pressed: Option<Target>) {
    if b.open {
        draw_recipe(c, b, now_ms, pressed);
    } else {
        draw_list(c, b, pressed);
    }
}

fn draw_list(c: &mut Canvas<'_>, b: &Book, pressed: Option<Target>) {
    widgets::top_bar(c, "Recipes", "Tap a recipe to cook it", pressed == Some(Target::Back));
    let accent = crate::rgb(96, 196, 112);
    for t in targets(b) {
        let down = pressed == Some(t);
        match t {
            Target::Recipe(i) => {
                let r = tile(i);
                c.round_rect(r, 16, if down { theme::CARD_HI } else { theme::CARD }, 255);
                let mut buf = [0; NAME_MAX];
                let name = display_name(b.name(b.scroll + i), &mut buf);
                let mark = Rect::new(r.x + 14, r.y + 14, r.h - 28, r.h - 28);
                c.round_rect(mark, 12, accent, 255);
                c.text_centered(&LABEL, mark, theme::ON_ACCENT, name.get(..1).unwrap_or("?"));
                c.text_fit(&BODY, mark.right() + 16, r.y + 50, r.right() - mark.right() - 34, theme::TEXT, name);
            }
            Target::Up => arrow(c, UP, true, down),
            Target::Down => arrow(c, DOWN, false, down),
            _ => {}
        }
    }
    let note = if !b.message.is_empty() {
        b.message
    } else if b.count == 0 {
        "No recipes yet: send .txt recipes with the Kameno app."
    } else {
        ""
    };
    if !note.is_empty() {
        c.text(&BODY, 512 - BODY.width(note) / 2, 300, theme::MUTED, note);
    }
}

fn draw_recipe(c: &mut Canvas<'_>, b: &Book, now_ms: u32, pressed: Option<Target>) {
    let r = b.recipe();
    let steps = r.steps().count();
    let mut sub = [0u8; 24];
    let subtitle = {
        use core::fmt::Write;
        let mut w = Text::new(&mut sub);
        let _ = if steps == 0 { write!(w, "No steps") } else { write!(w, "Step {} of {}", b.step + 1, steps) };
        w.into_str()
    };
    widgets::top_bar(c, "", subtitle, pressed == Some(Target::Back));
    c.text_fit(&TITLE, 116, 62, 868, theme::TEXT, r.title);

    // Ingredients.
    c.round_rect(INGREDIENTS, 20, theme::CARD, 255);
    c.text(&LABEL, INGREDIENTS.x + PAD, INGREDIENTS.y + 40, theme::ACCENT, "Ingredients");
    let mut y = INGREDIENTS.y + 80;
    let lines = ingredient_lines(r);
    for (note, first, line) in lines.clone().skip(b.more).take(INGREDIENT_ROWS) {
        if note {
            c.text(&SMALL, INGREDIENTS.x + PAD, y, theme::MUTED, line);
        } else {
            if first {
                c.circle(INGREDIENTS.x + PAD + 4, y - 8, 4, theme::ACCENT, 255);
            }
            c.text(&BODY, INGREDIENTS.x + PAD + 18, y, theme::TEXT, line);
        }
        y += 34;
    }
    if lines.clone().next().is_none() {
        c.text(&BODY, INGREDIENTS.x + PAD, y, theme::MUTED, "None listed");
    }

    // The step.
    c.round_rect(STEP, 20, theme::CARD, 255);
    let width = STEP.w - 2 * PAD;
    let text = r.steps().nth(b.step).unwrap_or("");
    let big = wrap(&LABEL, text, width).count() as i32 * 40 <= STEP.h - 2 * PAD;
    let (font, line_h) = if big { (&LABEL, 40) } else { (&BODY, 34) };
    let mut y = STEP.y + PAD + font.ascent;
    for line in wrap(font, text, width) {
        if y > STEP.bottom() - PAD {
            break;
        }
        c.text(font, STEP.x + PAD, y, theme::TEXT, line);
        y += line_h;
    }

    for t in targets(b) {
        let down = pressed == Some(t);
        match t {
            Target::Prev => widgets::button(c, PREV, "Back", Kind::Normal, down),
            Target::Next => widgets::button(c, NEXT, "Next", Kind::Primary, down),
            Target::MoreUp => arrow(c, MORE_UP, true, down),
            Target::MoreDown => arrow(c, MORE_DOWN, false, down),
            Target::Timer => match b.timer_end {
                Some(_) if b.ringing(now_ms) => {
                    // Flashes each second until tapped.
                    let on = now_ms / 500 % 2 == 0;
                    c.round_rect(TIMER, 18, if on { theme::DANGER } else { theme::CARD_HI }, 255);
                    c.text_centered(&LABEL, TIMER, theme::TEXT, "Time's up");
                }
                Some(end) => {
                    let left = end.wrapping_sub(now_ms).div_ceil(1000);
                    let mut buf = [0; 8];
                    c.round_rect(TIMER, 18, if down { theme::CARD_HI } else { theme::ACCENT_DIM }, 255);
                    c.text_centered(&TITLE, TIMER, theme::TEXT, clock(left, &mut buf));
                }
                None => {
                    let secs = r.steps().nth(b.step).and_then(duration).unwrap_or(0);
                    let mut buf = [0; 24];
                    widgets::button(c, TIMER, timer_label(secs, &mut buf), Kind::Normal, down);
                }
            },
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::boxed::Box;

    const PANCAKES: &str = "# Fluffy pancakes\r\nServes 4. From Grandma's card.\r\n\r\nIngredients:\r\n- 2 cups flour\r\n- 2 tbsp sugar\r\n- 1 tbsp baking powder\r\n- 1/2 tsp salt\r\n- 1 3/4 cups milk, warmed a little so the butter does not set again\r\n- 2 eggs\r\n- 3 tbsp melted butter\r\n\r\nSteps\r\n1. Whisk the flour, sugar, baking powder and salt in a large bowl.\r\n2. In another bowl beat the milk, eggs and melted butter together, then pour into the dry mix and stir until just combined; a few lumps are fine.\r\n3. Rest the batter 10 minutes.\r\n4) Heat a pan over medium heat and cook 1/4 cup of batter at a time, 2-3 minutes a side.\r\n";

    fn book(text: &str) -> Box<Book> {
        // SAFETY: all-zero is a valid Book.
        let mut b: Box<Book> = unsafe { Box::new_zeroed().assume_init() };
        for name in [b"Fluffy_pancakes.txt".as_slice(), b"Chili.txt", b"Bread.TXT"] {
            b.add(name);
        }
        b.text_buffer()[..text.len()].copy_from_slice(text.as_bytes());
        b
    }

    #[test]
    fn parses_a_recipe() {
        let r = Recipe::parse(PANCAKES);
        assert_eq!(r.title, "Fluffy pancakes");
        assert_eq!(r.notes().collect::<std::vec::Vec<_>>(), ["Serves 4. From Grandma's card."]);
        assert_eq!(r.ingredients().count(), 7);
        assert_eq!(r.ingredients().next(), Some("2 cups flour"));
        assert_eq!(r.steps().count(), 4);
        assert_eq!(r.steps().nth(3), Some("Heat a pan over medium heat and cook 1/4 cup of batter at a time, 2-3 minutes a side."));
        let plain = Recipe::parse("Toast\nPut bread in the toaster.\nWait 2 min.\n");
        assert_eq!(plain.title, "Toast");
        assert_eq!(plain.ingredients().count(), 0);
        assert_eq!(plain.steps().count(), 2);
    }

    #[test]
    fn durations() {
        assert_eq!(duration("Rest the batter 10 minutes."), Some(600));
        assert_eq!(duration("cook 2-3 minutes a side"), Some(180));
        assert_eq!(duration("Bake 1 hour"), Some(3600));
        assert_eq!(duration("Simmer 1.5 hrs"), Some(5400));
        assert_eq!(duration("Boil 30 sec"), Some(30));
        assert_eq!(duration("Add 2 eggs"), None);
        assert_eq!(duration("Heat to 180 C for 25 min"), Some(1500));
    }

    #[test]
    fn cooking() {
        let mut b = book(PANCAKES);
        assert_eq!(b.tap(Target::Recipe(0), 0), Action::Load(0));
        assert_eq!(b.name(0), b"Fluffy_pancakes.txt");
        b.open(PANCAKES.len());
        assert_eq!(target(&b, PREV.x + 5, PREV.y + 5), None);
        assert_eq!(target(&b, TIMER.x + 5, TIMER.y + 5), None, "step 1 names no time");
        b.tap(Target::Next, 0);
        b.tap(Target::Next, 0);
        assert_eq!(target(&b, TIMER.x + 5, TIMER.y + 5), Some(Target::Timer));
        b.tap(Target::Timer, 1000);
        assert!(!b.ringing(600_999));
        assert!(b.ringing(601_000));
        b.tap(Target::Timer, 601_500);
        assert!(!b.ticking());
        b.tap(Target::Next, 0);
        b.tap(Target::Next, 0);
        assert_eq!(b.step, 3, "stops at the last step");
        assert_eq!(b.tap(Target::Back, 0), Action::None);
        assert_eq!(b.tap(Target::Back, 0), Action::Home);
    }

    #[test]
    fn wraps() {
        let lines: std::vec::Vec<_> = wrap(&BODY, "one two three four five six seven eight nine ten", 200).collect();
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|l| BODY.width(l) <= 200));
        assert_eq!(lines.join(" "), "one two three four five six seven eight nine ten");
    }

    #[test]
    fn snapshot() {
        let mut px = std::vec![0u16; 1024 * 600];
        let mut b = book(PANCAKES);
        draw(&mut Canvas::new(&mut px, 1024, 600), &b, 0, None);
        crate::snapshot::save("recipes", &px, 1024, 600);
        b.open(PANCAKES.len());
        b.tap(Target::Next, 0);
        draw(&mut Canvas::new(&mut px, 1024, 600), &b, 0, None);
        crate::snapshot::save("recipes-step", &px, 1024, 600);
        b.tap(Target::Next, 0);
        b.tap(Target::Timer, 0);
        draw(&mut Canvas::new(&mut px, 1024, 600), &b, 61_000, None);
        crate::snapshot::save("recipes-timer", &px, 1024, 600);
        b.clear();
        draw(&mut Canvas::new(&mut px, 1024, 600), &b, 0, None);
        crate::snapshot::save("recipes-empty", &px, 1024, 600);
    }
}
