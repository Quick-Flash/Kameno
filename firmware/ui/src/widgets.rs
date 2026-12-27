/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The UI's look: one dark theme and the widgets every screen is built from.

use crate::fonts::{BODY, LABEL, SMALL, TITLE};
use crate::{Canvas, Color, Rect};

/// Colours.
pub mod theme {
    use crate::{Color, rgb};
    pub const BG_TOP: Color = rgb(20, 26, 42);
    pub const BG_BOTTOM: Color = rgb(6, 8, 14);
    pub const CARD: Color = rgb(26, 32, 46);
    pub const CARD_HI: Color = rgb(36, 44, 62);
    pub const LINE: Color = rgb(52, 62, 84);
    pub const TEXT: Color = rgb(238, 242, 250);
    pub const MUTED: Color = rgb(140, 152, 176);
    pub const ACCENT: Color = rgb(56, 214, 170);
    pub const ACCENT_DIM: Color = rgb(24, 92, 76);
    pub const ON_ACCENT: Color = rgb(6, 24, 20);
    pub const DANGER: Color = rgb(240, 98, 98);
}

pub const RADIUS: i32 = 18;

/// The screen's background.
pub fn background(c: &mut Canvas<'_>) {
    let (w, h) = (c.w, c.h);
    c.gradient(Rect::new(0, 0, w, h), theme::BG_TOP, theme::BG_BOTTOM);
}

/// A screen title with an optional subtitle, top left.
pub fn header(c: &mut Canvas<'_>, title: &str, subtitle: &str) {
    c.text(&TITLE, 40, 62, theme::TEXT, title);
    if !subtitle.is_empty() {
        c.text(&SMALL, 42, 92, theme::MUTED, subtitle);
    }
}

/// The back button every screen but Home has, top left.
pub const BACK: Rect = Rect::new(24, 22, 72, 72);

/// The background and a header with a back button (`pressed` while the
/// finger is on it) before the title.
pub fn top_bar(c: &mut Canvas<'_>, title: &str, subtitle: &str, pressed: bool) {
    background(c);
    let (cx, cy) = BACK.center();
    c.circle(cx, cy, 30, if pressed { theme::ACCENT } else { theme::CARD_HI }, 255);
    let color = if pressed { theme::ON_ACCENT } else { theme::TEXT };
    // A chevron: two strokes.
    let (x, y) = (cx as f32 - 3.0, cy as f32);
    c.triangle([(x - 8.0, y), (x + 6.0, y - 14.0), (x + 10.0, y - 10.0)], color);
    c.triangle([(x - 8.0, y), (x + 10.0, y - 10.0), (x - 4.0, y + 4.0)], color);
    c.triangle([(x - 8.0, y), (x + 6.0, y + 14.0), (x + 10.0, y + 10.0)], color);
    c.triangle([(x - 8.0, y), (x + 10.0, y + 10.0), (x - 4.0, y - 4.0)], color);
    c.text(&TITLE, 116, 62, theme::TEXT, title);
    if !subtitle.is_empty() {
        c.text(&SMALL, 118, 92, theme::MUTED, subtitle);
    }
}

pub fn card(c: &mut Canvas<'_>, r: Rect) {
    c.round_rect(r, RADIUS, theme::CARD, 255);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Filled with the accent colour: the main action.
    Primary,
    /// Raised card colour.
    Normal,
    /// Outline only.
    Quiet,
}

/// A button; `pressed` while the finger is on it.
pub fn button(c: &mut Canvas<'_>, r: Rect, label: &str, kind: Kind, pressed: bool) {
    let radius = r.h.min(RADIUS * 2) / 2;
    let (face, text) = match kind {
        Kind::Primary => (theme::ACCENT, theme::ON_ACCENT),
        Kind::Normal => (theme::CARD_HI, theme::TEXT),
        Kind::Quiet => (theme::CARD, theme::TEXT),
    };
    let face = if pressed { crate::mix(face, theme::TEXT, 60) } else { face };
    c.round_rect(r, radius, face, 255);
    if kind == Kind::Quiet {
        c.round_outline(r, radius, 2, theme::LINE);
    }
    c.text_centered(&LABEL, r, text, label);
}

/// A round icon button with a symbol drawn by `symbol`.
pub fn round_button(c: &mut Canvas<'_>, cx: i32, cy: i32, radius: i32, pressed: bool, symbol: impl FnOnce(&mut Canvas<'_>, i32, i32, Color)) {
    c.circle(cx, cy, radius, if pressed { theme::ACCENT } else { theme::CARD_HI }, 255);
    symbol(c, cx, cy, if pressed { theme::ON_ACCENT } else { theme::TEXT });
}

/// "<" chevron centred at (cx, cy).
pub fn arrow_left(c: &mut Canvas<'_>, cx: i32, cy: i32, color: Color) {
    let (x, y) = (cx as f32, cy as f32);
    c.triangle([(x - 9.0, y), (x + 7.0, y - 12.0), (x + 7.0, y + 12.0)], color);
}

pub fn arrow_right(c: &mut Canvas<'_>, cx: i32, cy: i32, color: Color) {
    let (x, y) = (cx as f32, cy as f32);
    c.triangle([(x + 9.0, y), (x - 7.0, y - 12.0), (x - 7.0, y + 12.0)], color);
}

/// Scrolls a list a page up or down. Shown only while there is more that
/// way; the list itself scrolls by dragging too ([`crate::touch::scrolled`]).
pub fn scroll_button(c: &mut Canvas<'_>, r: Rect, up: bool, pressed: bool) {
    c.round_rect(r, 16, if pressed { theme::LINE } else { theme::CARD_HI }, 255);
    let (cx, cy) = r.center();
    let (x, y) = (cx as f32, cy as f32);
    let s = (r.w.min(r.h) as f32 / 6.0).min(14.0);
    let d = if up { -s } else { s };
    c.triangle([(x, y + d), (x - s, y - d * 0.6), (x + s, y - d * 0.6)], theme::TEXT);
}

/// A row in a list card: title, optional detail on the right, chevron.
pub fn list_row(c: &mut Canvas<'_>, r: Rect, title: &str, detail: &str, pressed: bool, divider: bool) {
    if pressed {
        c.round_rect(r, 12, theme::CARD_HI, 255);
    }
    let base = r.y + r.h / 2 + 9;
    let detail_w = SMALL.width(detail);
    c.text_fit(&BODY, r.x + 22, base, r.w - detail_w - 90, theme::TEXT, title);
    c.text(&SMALL, r.right() - 50 - detail_w, base - 1, theme::MUTED, detail);
    arrow_right(c, r.right() - 26, r.y + r.h / 2, theme::MUTED);
    if divider {
        c.fill_rect(Rect::new(r.x + 22, r.bottom() - 1, r.w - 44, 1), theme::LINE);
    }
}

/// Segmented control: one segment per label, `selected` highlighted.
pub fn segments(c: &mut Canvas<'_>, r: Rect, labels: &[&str], selected: usize) {
    c.round_rect(r, r.h / 2, theme::CARD, 255);
    let n = labels.len().max(1) as i32;
    for (i, label) in labels.iter().enumerate() {
        let seg = segment(r, n, i as i32);
        if i == selected {
            c.round_rect(seg.inset(5), (seg.h - 10) / 2, theme::ACCENT, 255);
        }
        c.text_centered(&LABEL, seg, if i == selected { theme::ON_ACCENT } else { theme::MUTED }, label);
    }
}

/// The `i`-th of `n` equal segments of `r`.
pub fn segment(r: Rect, n: i32, i: i32) -> Rect {
    let w = r.w / n.max(1);
    Rect::new(r.x + i * w, r.y, w, r.h)
}

/// A horizontal slider showing `value` in 0.0..=1.0.
pub fn slider(c: &mut Canvas<'_>, r: Rect, value: f32) {
    let (_, cy) = r.center();
    let track = Rect::new(r.x, cy - 4, r.w, 8);
    c.round_rect(track, 4, theme::LINE, 255);
    let filled = ((r.w as f32) * value.clamp(0.0, 1.0)) as i32;
    c.round_rect(Rect::new(r.x, cy - 4, filled.max(8), 8), 4, theme::ACCENT, 255);
    c.circle(r.x + filled, cy, 15, theme::TEXT, 255);
    c.circle(r.x + filled, cy, 7, theme::ACCENT, 255);
}

/// Where a tap at `x` puts a slider spanning `r`, in 0.0..=1.0.
pub fn slider_value(r: Rect, x: i32) -> f32 {
    ((x - r.x) as f32 / r.w.max(1) as f32).clamp(0.0, 1.0)
}

/// An on/off switch.
pub fn toggle(c: &mut Canvas<'_>, r: Rect, on: bool) {
    c.round_rect(r, r.h / 2, if on { theme::ACCENT } else { theme::LINE }, 255);
    let knob = r.h / 2 - 5;
    let cx = if on { r.right() - r.h / 2 } else { r.x + r.h / 2 };
    c.circle(cx, r.y + r.h / 2, knob, theme::TEXT, 255);
}

/// A setting's row: name (and hint) on the left; the control is drawn by
/// the screen at [`setting_control`].
pub fn setting_label(c: &mut Canvas<'_>, r: Rect, name: &str, hint: &str) {
    let (_, cy) = r.center();
    if hint.is_empty() {
        c.text(&BODY, r.x + 24, cy + 9, theme::TEXT, name);
    } else {
        c.text(&BODY, r.x + 24, cy - 2, theme::TEXT, name);
        c.text(&SMALL, r.x + 24, cy + 24, theme::MUTED, hint);
    }
}

/// The area of a setting row that holds its control.
pub fn setting_control(r: Rect, width: i32) -> Rect {
    Rect::new(r.right() - 24 - width, r.y + 5, width, r.h - 10)
}

/// A tick box: a ring, or a filled disc with a check mark.
pub fn tick(c: &mut Canvas<'_>, cx: i32, cy: i32, on: bool) {
    if !on {
        return c.ring(cx, cy, 17, 2, theme::MUTED);
    }
    c.circle(cx, cy, 17, theme::ACCENT, 255);
    let (x, y) = (cx as f32, cy as f32);
    c.triangle([(x - 9.0, y), (x - 6.0, y - 3.0), (x - 1.0, y + 8.0)], theme::ON_ACCENT);
    c.triangle([(x - 6.0, y - 3.0), (x - 1.0, y + 2.0), (x - 1.0, y + 8.0)], theme::ON_ACCENT);
    c.triangle([(x - 1.0, y + 2.0), (x + 7.0, y - 7.0), (x - 1.0, y + 8.0)], theme::ON_ACCENT);
    c.triangle([(x + 7.0, y - 7.0), (x + 10.0, y - 4.0), (x - 1.0, y + 8.0)], theme::ON_ACCENT);
}

const ASK: Rect = Rect::new(212, 170, 600, 260);
/// The answers of [`ask_delete`].
pub const ASK_KEEP: Rect = Rect::new(244, 332, 260, 66);
pub const ASK_DELETE: Rect = Rect::new(520, 332, 260, 66);

/// "Delete it?" over the screen: the question, what stays, and the answers.
pub fn ask_delete(c: &mut Canvas<'_>, question: &str, stays: &str, keep: bool, delete: bool) {
    c.round_rect(ASK, 28, theme::CARD, 255);
    c.round_outline(ASK, 28, 2, theme::LINE);
    let w = LABEL.width(question).min(ASK.w - 48);
    c.text_fit(&LABEL, 512 - w / 2, ASK.y + 64, ASK.w - 48, theme::TEXT, question);
    c.text(&SMALL, 512 - SMALL.width(stays) / 2, ASK.y + 108, theme::MUTED, stays);
    button(c, ASK_KEEP, "Keep", Kind::Normal, keep);
    c.round_rect(ASK_DELETE, RADIUS, if delete { theme::TEXT } else { theme::DANGER }, 255);
    c.text_centered(&LABEL, ASK_DELETE, theme::ON_ACCENT, "Delete");
}

/// A pill-shaped label, e.g. "NES".
pub fn badge(c: &mut Canvas<'_>, x: i32, y: i32, label: &str, color: Color) -> i32 {
    let w = SMALL.width(label) + 22;
    c.round_rect(Rect::new(x, y, w, 30), 15, color, 255);
    c.text(&SMALL, x + 11, y + 22, theme::TEXT, label);
    w
}

