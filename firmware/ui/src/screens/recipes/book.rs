/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

impl Book {
    /// Empty the list (on entering the screen); then [`Book::add`] each
    /// recipe. The recipe being cooked stays.
    pub fn clear(&mut self) {
        self.count = 0;
        self.scroll = 0;
        self.look = 0;
        self.tag_count = 0;
        self.filter = 0;
        self.row = 0;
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

    /// How many recipes there are.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Every tag's name.
    pub fn tags(&self) -> impl Iterator<Item = &str> {
        (0..self.tag_count).map(|t| self.tag(t))
    }

    /// Recipe `i` has the tag called `tag`.
    pub fn is_tagged(&self, i: usize, tag: &str) -> bool {
        let has = |t| self.recipe_tags.get(i).is_some_and(|m| m & 1u32 << t != 0);
        (0..self.tag_count).any(|t| self.tag(t).eq_ignore_ascii_case(tag) && has(t))
    }

    /// Show only the recipes with the tag called `tag` (all, if none has it).
    pub fn show_tagged(&mut self, tag: &str) {
        let t = (0..self.tag_count).find(|&t| self.tag(t).eq_ignore_ascii_case(tag));
        (self.filter, self.scroll) = (t.map_or(0, |t| 1u32 << t), 0);
        self.row = shelf::row_in_view(t.map_or(0, |t| t + 1), self.row, self.tag_rows());
    }

    /// The name of the tag shown.
    pub fn tag_shown(&self) -> Option<&str> {
        (self.filter != 0).then(|| self.tag(self.filter.trailing_zeros() as usize))
    }

    /// Rows on the left: all recipes, the tags, and "New tag".
    pub(super) fn tag_rows(&self) -> usize {
        self.tag_count + 2
    }

    /// The recipe file in [`Book::look_buffer`], `len` long, is recipe `i`'s
    /// new text. If it is being cooked, so is this: a later change on the
    /// frame would write the old one back.
    pub fn rewritten(&mut self, i: usize, len: usize) {
        if self.is_cooking(i) && len <= TEXT_MAX && core::str::from_utf8(&self.look_text[..len]).is_ok() {
            self.text.copy_from_slice(&self.look_text);
            self.text_len = len;
        }
    }

    /// Tag `t`'s name.
    pub(super) fn tag(&self, t: usize) -> &str {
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
        pub(super) fn lower(s: &str) -> impl Iterator<Item = u8> + '_ {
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
    pub(super) fn shown(&self) -> impl Iterator<Item = usize> + Clone + '_ {
        (0..self.count).filter(|&i| self.recipe_tags[i] & self.filter == self.filter)
    }

    /// The first recipe of the last page (a whole row, so columns stay).
    pub(super) fn last_scroll(&self) -> usize {
        shelf::last_tile(self.shown().count(), COLUMNS)
    }

    /// A finger that went down at (x, y) has moved (dx, dy), further than a
    /// tap: it scrolls the list or the ingredients it started on.
    pub fn drag(&mut self, x: i32, y: i32, _dx: i32, dy: i32) {
        let (list, cook) = (self.listing(), self.open && !self.editing);
        if !self.dragging {
            self.dragging = true;
            self.anchor = if list {
                self.scroll
            } else if self.cards().1.contains(x, y) {
                self.line
            } else {
                self.more
            };
            self.row_anchor = self.row;
            self.draft.grab();
        }
        if self.editing {
            return self.draft.drag(x, y, dy);
        }
        if list {
            let total = self.shown().count();
            self.scroll = shelf::tiles_dragged(total, COLUMNS, self.anchor, (x, y), dy).unwrap_or(self.scroll);
            self.row = shelf::rows_dragged(self.tag_rows(), self.row_anchor, (x, y), dy).unwrap_or(self.row);
        } else if cook && self.cards().0.contains(x, y) {
            let last = rows(self.recipe(), self.part).count().saturating_sub(self.fit());
            self.more = crate::touch::scrolled(self.anchor, dy, ROW_H, 1, last);
        } else if cook && self.cards().1.contains(x, y) {
            let (page, last) = self.step_page();
            self.line = crate::touch::scrolled(self.anchor, dy, page.line_h, 1, last);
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
        } else if self.open && self.cards().1.contains(x, y) {
            self.tap(if next { Target::Next } else { Target::Prev }, now_ms)
        } else if !self.open && self.look > 0 {
            self.tap(if next { Target::After } else { Target::Before }, now_ms)
        } else {
            Action::None
        }
    }

    /// The list is on screen.
    pub(super) fn listing(&self) -> bool {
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
    pub(super) fn beside(&self, after: bool) -> Option<usize> {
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

    pub fn look_text(&self) -> &[u8; TEXT_MAX] {
        &self.look_text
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

    pub(super) fn looked_at(&self) -> Recipe<'_> {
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
    pub(super) fn open(&mut self, i: usize, len: usize) {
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
    pub(super) fn start_over(&mut self) {
        (self.step, self.line, self.more, self.scale, self.got, self.done) = (0, 0, 0, 0, 0, 0);
        self.set = [0; TRACKED];
        self.timers = [FREE; TIMERS];
        self.part = self.part_of(0);
    }

    /// How many tabs there are over the cards.
    pub(super) fn tabs(&self) -> usize {
        match self.recipe().parts().count() {
            0 => 0,
            n => (n + 1).min(MAX_TABS),
        }
    }

    /// How much lower the cards begin, for the tabs.
    pub(super) fn lower(&self) -> i32 {
        if self.tabs() > 0 { TABS_H } else { 0 }
    }

    /// The ingredients' card and the step's.
    pub(super) fn cards(&self) -> (Rect, Rect) {
        let low = |r: Rect| Rect::new(r.x, r.y + self.lower(), r.w, r.h - self.lower());
        (low(INGREDIENTS), low(STEP))
    }

    /// Ingredient rows that fit.
    pub(super) fn fit(&self) -> usize {
        ROWS - (self.lower() as usize).div_ceil(ROW_H as usize)
    }

    /// The tab with step `step`'s ingredients; 0 (all) when it has no part,
    /// or one without ingredients of its own.
    pub(super) fn part_of(&self, step: usize) -> usize {
        let r = self.recipe();
        let at = r.step_part(step).and_then(|p| r.parts().position(|q| same_part(p, q)));
        at.map(|i| i + 1).filter(|&i| i < MAX_TABS).unwrap_or(0)
    }

    /// Show the recipe being cooked (a timer rang on another screen).
    pub fn show_recipe(&mut self) {
        self.open = self.loaded_len > 0;
        self.look = 0;
        self.editing = false;
    }

    /// Recipe `i` is the one being cooked.
    pub(super) fn is_cooking(&self, i: usize) -> bool {
        self.loaded_len > 0 && self.name(i) == self.cooking()
    }

    /// How many pictures the recipe being cooked has.
    pub(super) fn cooking_pictures(&self) -> usize {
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

    pub(super) fn recipe(&self) -> Recipe<'_> {
        Recipe::parse(
            core::str::from_utf8(self.text.get(..self.text_len).unwrap_or(&[])).unwrap_or(""),
        )
    }

}
