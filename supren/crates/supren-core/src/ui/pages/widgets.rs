/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Shared themed widgets, matching the redesign mockups pixel for pixel
//! (`docs/ui-redesign/sim/ui_sim.py`). Coordinates are screen pixels; every
//! widget draws only the part inside the current strip window
//! (`window_y0`, `window_height`), so pages call them for every strip.

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use embedded_graphics::prelude::Point;
use supren_no_panic::no_panic;
use supren_render::Rgb444;

use multi_mono_font::MultiMonoFontList;

use super::common::{self, GlyphCache};
use crate::ui::display::RawPixelBytes;
use crate::ui::raster::fill_rect;
use crate::ui::theme::theme;

/// The current strip: screen rows `[y0, y0 + height)`.
#[derive(Clone, Copy)]
pub(super) struct Window {
    pub y0: i32,
    pub height: i32,
}

impl Window {
    #[no_panic]
    fn overlaps(self, top: i32, bottom: i32) -> bool {
        top < self.y0 + self.height && bottom > self.y0
    }
}

/// The UI fonts, with their glyph-cache ids.
#[derive(Clone, Copy)]
pub(super) enum Font {
    /// 6x12: labels.
    Small,
    /// 8x16: body rows.
    Body,
    /// 8x16 bold: headers.
    Bold,
    /// 10x20 bold: big values.
    Big,
}

impl Font {
    #[no_panic]
    fn parts(self) -> (u8, MultiMonoFontList<'static>) {
        match self {
            Font::Small => (common::FONT_SMALL_ID, common::FONT_SMALL),
            Font::Body => (
                super::settings_group::FONT_MED_ID,
                super::settings_group::FONT_MED,
            ),
            Font::Bold => (common::FONT_BOLD_ID, common::FONT_BOLD),
            Font::Big => (common::FONT_LARGE_ID, common::FONT_LARGE),
        }
    }

    #[no_panic]
    fn metrics(self) -> (i32, i32, i32) {
        let font = self.parts().1.first().map_or(&common::FONT_SMALL[0], |f| f);
        (
            i32::from(font.character_size.width),
            i32::from(font.character_size.height),
            i32::from(font.baseline),
        )
    }

    #[no_panic]
    pub fn char_width(self) -> i32 {
        self.metrics().0
    }

    #[no_panic]
    pub fn width(self, text: &str) -> i32 {
        self.metrics().0 * text.chars().count() as i32
    }
}

/// How far row `yy` of a `height`-tall rounded rect is inset at each side.
/// Same hard-edged test as the mockup simulator: a pixel is in when its
/// center lies within `r` of the corner circle's center.
#[no_panic]
fn corner_inset(r: i32, yy: i32, height: i32) -> i32 {
    // Doubled coordinates keep the half-pixel centers integral.
    let cy = (2 * yy).max(2 * r - 1).min(2 * height - 2 * r - 1);
    let dy = 2 * yy - cy;
    (0..r)
        .find(|&xx| {
            let dx = 2 * xx - (2 * r - 1);
            dx * dx + dy * dy <= 4 * r * r
        })
        .unwrap_or(r)
}

/// Filled rectangle with hard-edged corners of radius `r`.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub(super) fn rect<D: RawPixelBytes>(
    display: &mut D,
    win: Window,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    r: i32,
    color: Rgb444,
) {
    let r = r.min(w / 2).min(h / 2).max(0);
    let first = y.max(win.y0);
    let last = (y + h).min(win.y0 + win.height);
    for row in first..last {
        let inset = if r == 0 {
            0
        } else {
            corner_inset(r, row - y, h)
        };
        let local = row - win.y0;
        fill_rect(display, color, x + inset, x + w - inset, local, local + 1);
    }
}

/// Text whose character cell starts at `(x, top)`.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub(super) fn text<D: RawPixelBytes>(
    display: &mut D,
    cache: &GlyphCache,
    win: Window,
    font: Font,
    x: i32,
    top: i32,
    s: &str,
    color: Rgb444,
) {
    let (char_w, cell_h, baseline) = font.metrics();
    if !win.overlaps(top, top + cell_h) {
        return;
    }
    supren_render::draw_str_cached_direct(
        display,
        win.y0,
        win.height,
        cache,
        font.parts().0,
        s,
        Point::new(x, top + baseline),
        char_w,
        color,
    );
}

/// Text ending at column `right`.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub(super) fn text_right<D: RawPixelBytes>(
    display: &mut D,
    cache: &GlyphCache,
    win: Window,
    font: Font,
    right: i32,
    top: i32,
    s: &str,
    color: Rgb444,
) {
    text(
        display,
        cache,
        win,
        font,
        right - font.width(s),
        top,
        s,
        color,
    );
}

/// Page header: a card across the top with a back marker and the title.
#[no_panic]
pub(super) fn header<D: RawPixelBytes>(
    display: &mut D,
    cache: &GlyphCache,
    win: Window,
    title: &str,
) {
    list_header(display, cache, win, title, false);
}

/// [`header`] that is also a list's Back item: `back_selected` highlights
/// it like a selected row.
#[no_panic]
pub(super) fn list_header<D: RawPixelBytes>(
    display: &mut D,
    cache: &GlyphCache,
    win: Window,
    title: &str,
    back_selected: bool,
) {
    let t = theme();
    if !win.overlaps(7, 31) {
        return;
    }
    let (marker, ink) = if back_selected && pressed() {
        (t.on_accent, t.on_accent)
    } else if back_selected {
        (t.accent, t.text)
    } else {
        (t.muted, t.accent)
    };
    if back_selected {
        focus_box(display, win, 9, 7, 222, 24, t.radius);
    } else {
        rect(display, win, 9, 7, 222, 24, t.radius, t.surface);
    }
    text(display, cache, win, Font::Bold, 17, 12, "<", marker);
    text(display, cache, win, Font::Bold, 31, 12, title, ink);
}

/// [`header`] with `extra` right-aligned in small muted text.
#[no_panic]
pub(super) fn header_extra<D: RawPixelBytes>(
    display: &mut D,
    cache: &GlyphCache,
    win: Window,
    title: &str,
    extra: &str,
) {
    header(display, cache, win, title);
    text_right(
        display,
        cache,
        win,
        Font::Small,
        223,
        14,
        extra,
        theme().muted,
    );
}

/// Button hints along the bottom edge, `right` right-aligned.
#[no_panic]
pub(super) fn footer<D: RawPixelBytes>(
    display: &mut D,
    cache: &GlyphCache,
    win: Window,
    left: &str,
    right: &str,
) {
    let t = theme();
    text(display, cache, win, Font::Small, 12, 306, left, t.muted);
    text_right(display, cache, win, Font::Small, 228, 306, right, t.muted);
}

/// A rounded box with a one-pixel `border` around a `fill` inside.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub(super) fn outline<D: RawPixelBytes>(
    display: &mut D,
    win: Window,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    r: i32,
    border: Rgb444,
    fill: Rgb444,
) {
    rect(display, win, x, y, w, h, r, border);
    rect(
        display,
        win,
        x + 1,
        y + 1,
        w - 2,
        h - 2,
        (r - 1).max(0),
        fill,
    );
}

/// Center (or B) is held on the focused item: it is drawn pressed and
/// opens on release. Global like the theme: one page is on screen.
static PRESSED: AtomicBool = AtomicBool::new(false);

#[no_panic]
pub(crate) fn set_pressed(pressed: bool) {
    PRESSED.store(pressed, Ordering::Relaxed);
}

#[no_panic]
pub(super) fn pressed() -> bool {
    PRESSED.load(Ordering::Relaxed)
}

/// Scroll step (250 ms each) since the focused item gained focus, and
/// whether the last draw scrolled a name.
static SCROLL_STEP: AtomicU32 = AtomicU32::new(0);
static SCROLLED: AtomicBool = AtomicBool::new(false);

#[no_panic]
pub(crate) fn set_scroll_step(step: u32, first_strip: bool) {
    SCROLL_STEP.store(step, Ordering::Relaxed);
    if first_strip {
        SCROLLED.store(false, Ordering::Relaxed);
    }
}

#[no_panic]
pub(crate) fn scrolled() -> bool {
    SCROLLED.load(Ordering::Relaxed)
}

/// The `max` characters of `s` to show on a focused item: all of it when it
/// fits, else a window that holds 1 s, scrolls a character per step to the
/// end, holds 1 s and starts over.
#[no_panic]
pub(super) fn scroll_text(s: &str, max: usize) -> &str {
    let n = s.chars().count();
    if n <= max {
        return s;
    }
    SCROLLED.store(true, Ordering::Relaxed);
    let over = n - max;
    let step = SCROLL_STEP.load(Ordering::Relaxed) as usize;
    let off = (step % (over + 8)).saturating_sub(4).min(over);
    let start = s.char_indices().nth(off).map_or(s.len(), |(i, _)| i);
    let rest = s.get(start..).unwrap_or("");
    let end = rest.char_indices().nth(max).map_or(rest.len(), |(i, _)| i);
    rest.get(..end).unwrap_or("")
}

/// How much taller the focused row is than the others.
pub(super) const FOCUS_GROW: i32 = 0;

/// The focused item's box: an accent outline, or an accent fill while
/// pressed.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub(super) fn focus_box<D: RawPixelBytes>(
    display: &mut D,
    win: Window,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    r: i32,
) {
    let t = theme();
    if pressed() {
        rect(display, win, x, y, w, h, r, t.accent);
    } else {
        outline(display, win, x, y, w, h, r, t.accent, t.select);
    }
}

/// Top of the card that holds a page's list rows.
pub(super) const LIST_Y: i32 = 36;
pub(super) const LIST_ROW_H: i32 = 20;
/// List rows that fit between the header and the footer.
pub(super) const LIST_ROWS: usize = ((302 - LIST_Y - 6 - FOCUS_GROW) / LIST_ROW_H) as usize;

/// First list row on screen: the focus moves to the middle row, then
/// the list scrolls under it; at either end the focus moves again.
/// `selected` past the last row is the header's Back item: list at the top.
#[no_panic]
pub(super) fn list_first(selected: usize, total: usize) -> usize {
    if selected >= total {
        return 0;
    }
    selected
        .saturating_sub(LIST_ROWS / 2)
        .min(total.saturating_sub(LIST_ROWS))
}

/// Top of list row `i` when the list starts at row `first`; rows below the
/// focused one move down by [`FOCUS_GROW`].
#[no_panic]
pub(super) fn list_row_y(i: usize, first: usize, selected: usize) -> i32 {
    let grow = if i > selected && selected >= first {
        FOCUS_GROW
    } else {
        0
    };
    LIST_Y + 3 + i.saturating_sub(first) as i32 * LIST_ROW_H + grow
}

/// Height of list row `i`.
#[no_panic]
pub(super) fn list_row_h(i: usize, selected: usize) -> i32 {
    if i == selected {
        LIST_ROW_H + FOCUS_GROW
    } else {
        LIST_ROW_H
    }
}

/// Top of the text in a row at `y`, centred in a focused row too.
#[no_panic]
pub(super) fn row_text_top(y: i32, focused: bool) -> i32 {
    y + 2 + if focused { FOCUS_GROW / 2 } else { 0 }
}

/// The card behind rows `first..first + rows`, taller when it holds the
/// focused row.
#[no_panic]
pub(super) fn list_card<D: RawPixelBytes>(
    display: &mut D,
    win: Window,
    first: usize,
    rows: usize,
    selected: usize,
) {
    let grow = if (first..first + rows).contains(&selected) {
        FOCUS_GROW
    } else {
        0
    };
    card(
        display,
        win,
        9,
        LIST_Y,
        222,
        rows as i32 * LIST_ROW_H + 6 + grow,
    );
}

/// The focused list row's box at `y`, `h` tall.
#[no_panic]
pub(super) fn list_focus<D: RawPixelBytes>(display: &mut D, win: Window, y: i32, h: i32) {
    focus_box(display, win, 11, y, 218, h, theme().radius - 2);
}

/// Font, text colour and secondary colour for a list row.
#[no_panic]
pub(super) fn row_ink(focused: bool) -> (Font, Rgb444, Rgb444) {
    let t = theme();
    match (focused, pressed()) {
        (true, true) => (Font::Bold, t.on_accent, t.on_accent),
        (true, false) => (Font::Bold, t.text, t.accent),
        _ => (Font::Body, t.text, t.muted),
    }
}

/// A surface-coloured card.
#[no_panic]
pub(super) fn card<D: RawPixelBytes>(display: &mut D, win: Window, x: i32, y: i32, w: i32, h: i32) {
    let t = theme();
    rect(display, win, x, y, w, h, t.radius, t.surface);
}

/// Horizontal meter: a `line`-coloured track with `pct` (0-100) filled in
/// `color`.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub(super) fn meter<D: RawPixelBytes>(
    display: &mut D,
    win: Window,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    pct: u32,
    color: Rgb444,
) {
    if !win.overlaps(y, y + h) {
        return;
    }
    rect(display, win, x, y, w, h, 2, theme().line);
    let filled = (w * pct.min(100) as i32 + 50) / 100;
    if filled > 0 {
        rect(display, win, x, y, filled, h, 2, color);
    }
}

/// `good`, `warn` or `bad` for a load percentage.
#[no_panic]
pub(super) fn load_color(pct: u32) -> Rgb444 {
    let t = theme();
    match pct {
        0..75 => t.good,
        75..90 => t.warn,
        _ => t.bad,
    }
}

/// Renders a page strip by strip, like the display task, and writes it as
/// a PPM image to `$SUPREN_UI_DUMP/<name>-<theme>.ppm` for every theme.
#[cfg(test)]
pub(crate) fn dump_page(
    name: &str,
    mut render: impl FnMut(
        &mut supren_render::strip_buffer::StripBuffer<240, 32, { 240 * 32 / 2 * 3 }>,
        i32,
    ),
) {
    extern crate std;
    use crate::settings::UiTheme;
    use crate::ui::theme::set_theme;
    // The theme is global: one dump at a time.
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::var("SUPREN_UI_DUMP").expect("set SUPREN_UI_DUMP");
    for (theme, theme_name) in [
        (UiTheme::Nebula, "nebula"),
        (UiTheme::Tokyo, "tokyo"),
        (UiTheme::Paper, "paper"),
        (UiTheme::Oled, "oled"),
    ] {
        set_theme(theme);
        let mut ppm = std::format!("P6 240 320 255\n").into_bytes();
        for y0 in (0..320).step_by(32) {
            let mut strip = supren_render::strip_buffer::StripBuffer::new();
            render(&mut strip, y0);
            for row in strip.pixel_rows().iter() {
                for x in 0..240 {
                    let c = supren_render::raw_pixels::read_rgb444(row, x);
                    ppm.extend([
                        (c >> 8) as u8 * 17,
                        (c >> 4 & 15) as u8 * 17,
                        (c & 15) as u8 * 17,
                    ]);
                }
            }
        }
        std::fs::write(std::format!("{dir}/{name}-{theme_name}.ppm"), ppm).unwrap();
    }
    set_theme(UiTheme::Nebula);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The corner rows the mockup simulator draws for each radius.
    #[test]
    fn corner_insets_match_simulator() {
        // Radius 5 (Tokyo), 24 rows tall: insets from the top edge down.
        let insets: [i32; 6] = core::array::from_fn(|yy| corner_inset(5, yy as i32, 24));
        assert_eq!(insets, [3, 1, 1, 0, 0, 0]);
        // Symmetric at the bottom edge.
        assert_eq!(corner_inset(5, 23, 24), 3);
        assert_eq!(corner_inset(5, 22, 24), 1);
        // Radius 2 meter, 5 rows; radius 4 (Paper).
        let meter: [i32; 5] = core::array::from_fn(|yy| corner_inset(2, yy as i32, 5));
        assert_eq!(meter, [1, 0, 0, 0, 1]);
        let paper: [i32; 5] = core::array::from_fn(|yy| corner_inset(4, yy as i32, 24));
        assert_eq!(paper, [2, 1, 0, 0, 0]);
    }
}
