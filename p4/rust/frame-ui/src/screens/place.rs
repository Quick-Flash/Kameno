/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Typing the place the weather is for.

use super::recipes::edit::{self, Target as Key};
use crate::focus::Stop;
use crate::fonts::BODY;
use crate::widgets::{self, Kind, theme};
use crate::{Canvas, Rect};

/// Longest name (bytes), as the settings keep it.
pub const PLACE_MAX: usize = 32;

const FIELD: Rect = Rect::new(40, 110, 944, 60);
const SAVE: Rect = Rect::new(824, 180, 160, 54);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Back,
    Save,
    Key(Key),
}

/// The name being typed.
pub struct Entry {
    text: [u8; PLACE_MAX],
    len: usize,
    shift: bool,
}

impl Entry {
    /// Start from the saved name, padded with zeros.
    pub fn new(saved: &[u8; PLACE_MAX]) -> Self {
        let len = saved.iter().position(|&b| b == 0).unwrap_or(PLACE_MAX);
        // Set elsewhere, it may hold what cannot be typed or drawn here.
        let len = if saved.iter().take(len).all(|b| (b' '..=b'~').contains(b)) { len } else { 0 };
        let mut text = [0; PLACE_MAX];
        for (to, from) in text.iter_mut().zip(saved.iter().take(len)) {
            *to = *from;
        }
        Self { text, len, shift: len == 0 }
    }

    /// As the settings keep it.
    pub fn padded(&self) -> [u8; PLACE_MAX] {
        self.text
    }

    pub fn tap(&mut self, key: Key) {
        match key {
            Key::Key(k) => {
                let k = if core::mem::take(&mut self.shift) { k.to_ascii_uppercase() } else { k };
                // No space to begin with.
                if (k != b' ' || self.len > 0)
                    && let Some(slot) = self.text.get_mut(self.len)
                {
                    *slot = k;
                    self.len += 1;
                }
                self.shift = k == b' ';
            }
            Key::Shift => self.shift = !self.shift,
            Key::Backspace => {
                self.len = self.len.saturating_sub(1);
                if let Some(slot) = self.text.get_mut(self.len) {
                    *slot = 0;
                }
                self.shift = self.len == 0;
            }
            _ => {}
        }
    }

    pub fn draw(&self, c: &mut Canvas<'_>, pressed: Option<Target>) {
        widgets::top_bar(c, "Weather for", "Town or ZIP code, looked up at open-meteo.com", pressed == Some(Target::Back));
        c.round_rect(FIELD, 14, theme::CARD, 255);
        let text = core::str::from_utf8(self.text.get(..self.len).unwrap_or(&[])).unwrap_or("");
        let w = c.text(&BODY, FIELD.x + 20, FIELD.y + 40, theme::TEXT, text);
        c.fill_rect(Rect::new(FIELD.x + 22 + w, FIELD.y + 14, 3, 34), theme::ACCENT);
        widgets::button(c, SAVE, "Save", Kind::Primary, pressed == Some(Target::Save));
        for (key, r) in edit::keys() {
            edit::draw_key(c, key, r, self.shift, pressed == Some(Target::Key(key)));
        }
        c.stops(targets().map(|(_, r)| Stop::button(r)));
    }
}

fn targets() -> impl Iterator<Item = (Target, Rect)> {
    [(Target::Back, widgets::BACK), (Target::Save, SAVE)]
        .into_iter()
        .chain(edit::keys().map(|(key, r)| (Target::Key(key), r)))
}

pub fn target(x: i32, y: i32) -> Option<Target> {
    targets().find(|(_, r)| r.contains(x, y)).map(|(t, _)| t)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    #[test]
    fn typing() {
        let mut e = Entry::new(&[0; PLACE_MAX]);
        for k in b" salt lake city" {
            let r = edit::keys().find(|(t, _)| *t == Key::Key(*k)).unwrap().1;
            let (x, y) = r.center();
            let Some(Target::Key(key)) = target(x, y) else { panic!() };
            e.tap(key);
        }
        let saved = e.padded();
        assert!(saved.starts_with(b"Salt Lake City\0"));
        let mut e = Entry::new(&saved);
        let mut px = std::vec![0u16; 1024 * 600];
        e.draw(&mut Canvas::new(&mut px, 1024, 600), None);
        crate::snapshot::save("place", &px, 1024, 600);
        crate::focus::reach::all("place", |c| e.draw(c, None));
        e.tap(Key::Backspace);
        assert!(e.padded().starts_with(b"Salt Lake Cit\0"));
        // Full: the rest is dropped.
        (0..40).for_each(|_| e.tap(Key::Key(b'x')));
        assert_eq!(e.padded()[PLACE_MAX - 1], b'x');
        assert_eq!(Entry::new(&e.padded()).len, PLACE_MAX);
    }
}
