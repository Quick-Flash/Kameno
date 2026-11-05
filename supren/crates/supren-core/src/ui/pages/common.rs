/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Shared machinery for the "UI" page family — a full-screen
//! background image, a title, and (where applicable) borderless text
//! items with the focused one drawn larger and a smooth scrolling
//! grow/shrink animation as the selection moves.
//!
//! Bypasses the matrix-gui `Ui`/widget system entirely (direct draw), the
//! same pattern `pages/startup.rs` and the raw-draw games use — neither
//! `Button` (always boxed, one style-wide font) nor `FocusState` (only an
//! index, no interpolated value) fit what these pages need. Selection
//! state is the hand-rolled `MenuAnim` type below rather than
//! matrix-gui's focus system.
//!
//! Per-page wrappers (`nav_menu`, `settings`, `games`,
//! `about`) hold only their own `LABELS`/`DESTINATIONS` and delegate
//! actual drawing to `render_list_strip`/`render_static_strip` here.

use embedded_graphics::prelude::*;
use matrix_gui::prelude::*;
use supren_no_panic::no_panic;
use supren_render::fonts::{TER_6X12, TER_8X16_BOLD, TER_10X20_BOLD};

use crate::ui::display::{DISPLAY_HEIGHT, DISPLAY_WIDTH, RawPixelBytes};
use crate::ui::theme::theme;

/// Background artwork — swap this file for different art with no code
/// changes. Must stay exactly `DISPLAY_WIDTH * DISPLAY_HEIGHT / 2 * 3` bytes,
/// Packed RGB444, row-major (two pixels per three bytes).
static BACKGROUND: &[u8] = include_bytes!("../../../../../../assets/menu_bg.raw");

pub(super) const FONT_SMALL: UiFont<'static> = &[&TER_6X12];
pub(super) const FONT_LARGE: UiFont<'static> = &[&TER_10X20_BOLD];
pub(super) const FONT_SMALL_H: i32 = TER_6X12.character_size.height as i32;
// Stable ids for the glyph cache (`supren_render::GlyphCache`'s key
// includes a caller-assigned font id, since this crate has no visibility
// into `multi_mono_font` font identity beyond the type itself). Every
// UI font gets one; `settings_group`'s own `FONT_MED` picks the
// next free id (2) rather than colliding with these.
pub(super) const FONT_SMALL_ID: u8 = 0;
pub(super) const FONT_LARGE_ID: u8 = 1;
/// Bold body font for headers (id 3; `settings_group`'s `FONT_MED` is 2).
pub(super) const FONT_BOLD: UiFont<'static> = &[&TER_8X16_BOLD];
pub(super) const FONT_BOLD_ID: u8 = 3;
/// Shared glyph bitmap cache for the four UI fonts (ids 0-3). Font
/// changes must pass the exhaustive cache/pixel-equivalence test.
pub type GlyphCache = supren_render::GlyphCache<4>;

/// Decodes every glyph of the four UI fonts, so drawing text never has to.
/// Call once before the first frame.
#[no_panic]
pub fn warm_glyph_cache(cache: &mut GlyphCache) {
    use super::settings_group::{FONT_MED, FONT_MED_ID};
    cache.warm(FONT_SMALL_ID, FONT_SMALL);
    cache.warm(FONT_LARGE_ID, FONT_LARGE);
    cache.warm(FONT_MED_ID, FONT_MED);
    cache.warm(FONT_BOLD_ID, FONT_BOLD);
}
// `FONT_SMALL`'s fixed per-character advance — needed anywhere `FONT_SMALL`
// text is drawn through the glyph cache (`draw_str_cached` positions each
// character itself rather than relying on `Text`'s own layout).
pub(super) const FONT_SMALL_CHAR_W: i32 = TER_6X12.character_size.width as i32;

pub(crate) const TITLE_Y: i32 = 30;
// Covers TITLE_FONT's height (20px) plus a little breathing room. The title
// never moves, but it's still redrawn every frame because a tight per-item
// `occupied_band` can, for a long list, reach all the way up to row 0 and
// would otherwise paint over it without redrawing the text back on top.
pub(crate) const TITLE_MARGIN: i32 = 20;

/// One strip of a plain list page: header, then `labels` as rows in a
/// card. A last label of "Back" is the header's back marker, not a row.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub(super) fn render_list_strip<D>(
    display: &mut D,
    glyph_cache: &mut GlyphCache,
    title: &str,
    labels: &[&str],
    selected: usize,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    use super::widgets::{self, Window};
    let win = Window {
        y0: window_y0,
        height: window_height,
    };
    blit_background_rows_windowed(display, window_y0, window_height);
    let rows = match labels.split_last() {
        Some((&"Back", rest)) => rest,
        _ => labels,
    };
    widgets::list_header(display, glyph_cache, win, title, selected == rows.len());

    let visible = rows.len().min(widgets::LIST_ROWS);
    let first = widgets::list_first(selected, rows.len());
    widgets::list_card(display, win, first, visible, selected);
    for (i, label) in rows.iter().enumerate().skip(first).take(visible) {
        let y = widgets::list_row_y(i, first, selected);
        let h = widgets::list_row_h(i, selected);
        if y >= window_y0 + window_height || y + h <= window_y0 {
            continue;
        }
        let focused = i == selected;
        if focused {
            widgets::list_focus(display, win, y, h);
        }
        let (font, ink, dim) = widgets::row_ink(focused);
        let top = widgets::row_text_top(y, focused);
        widgets::text(display, glyph_cache, win, font, (17, top), label, ink);
        widgets::text_right(display, glyph_cache, win, font, (223, top), ">", dim);
    }
    widgets::footer(display, glyph_cache, win, "Up/Down: choose", "Center: open");
}

/// Renders one window of a static (background + title only) page into a
/// small strip buffer (rendering overhaul's literal Phase 5, Sections
/// 5-6) — the first page wired through an actual per-window renderer, per
/// Section 20's "adopted first by whichever migrated UI page ... is
/// simplest, not by Balmung." `display` is a small window-sized buffer
/// (a `StripBuffer`, not the full screen); `window_y0`/`window_height`
/// are this call's screen-space window (global coordinates — the title
/// itself still draws at its real, unchanged `TITLE_Y`).
///
/// Skips the title's `render_via_commands_windowed` call entirely when
/// the title's own Y-range can't intersect this window (a cheap integer
/// check, the same shape every page already uses for occupied-band
/// dirty-row logic) rather than persisting a full-frame command list —
/// see `glyph_cache.rs`'s module doc for the same
/// small-transient-`CommandSink`-over-a-big-persisted-list reasoning
/// applied to text caching; this is that same discipline applied to
/// strip windowing.
#[no_panic]
pub(super) fn render_static_strip<D>(
    display: &mut D,
    glyph_cache: &mut GlyphCache,
    title: &str,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    blit_background_rows_windowed(display, window_y0, window_height);

    let title_y0 = TITLE_Y - TITLE_MARGIN;
    let title_y1 = TITLE_Y + TITLE_MARGIN;
    let window_y1 = window_y0 + window_height;
    if title_y1 > window_y0 && title_y0 < window_y1 {
        draw_title_direct(display, glyph_cache, title, window_y0, window_height);
    }
}

/// First row of the battery readout, which sits in the bottom-right corner
/// of every page.
pub(crate) const BATTERY_Y0: i32 = DISPLAY_HEIGHT - 12;
/// "Batt N.NNV" in `FONT_SMALL`, one pixel from the right edge.
const BATTERY_X0: i32 = DISPLAY_WIDTH - 10 * FONT_SMALL_CHAR_W - 1;

/// Draws `centivolts` as "Batt N.NNV". Called after the page so it stays
/// on top; 0 means no reading and draws nothing.
#[no_panic]
pub(crate) fn render_battery_strip<D: RawPixelBytes>(
    display: &mut D,
    glyph_cache: &GlyphCache,
    centivolts: u16,
    window_y0: i32,
    window_height: i32,
) {
    if centivolts == 0 || window_y0 + window_height <= BATTERY_Y0 {
        return;
    }
    let v = centivolts.min(999);
    let mut text = *b"Batt 0.00V";
    text[5] = b'0' + (v / 100) as u8;
    text[7] = b'0' + (v / 10 % 10) as u8;
    text[8] = b'0' + (v % 10) as u8;
    supren_render::draw_str_cached_direct(
        display,
        window_y0,
        window_height,
        glyph_cache,
        FONT_SMALL_ID,
        // SAFETY: every byte is ASCII.
        unsafe { core::str::from_utf8_unchecked(&text) },
        Point::new(BATTERY_X0, DISPLAY_HEIGHT - 4),
        FONT_SMALL_CHAR_W,
        crate::ui::theme::theme().text,
    );
}

/// Page header (`widgets::header`): back marker and title in a card.
#[no_panic]
pub(super) fn draw_title_direct<D: RawPixelBytes>(
    display: &mut D,
    cache: &mut GlyphCache,
    title: &str,
    window_y0: i32,
    window_height: i32,
) {
    let win = super::widgets::Window {
        y0: window_y0,
        height: window_height,
    };
    super::widgets::header(display, cache, win, title);
}

/// Strip-local background blit for a real DMA-window
/// renderer (rendering overhaul's literal Phase 5, Sections 5-6):
/// `display` here is a small window-sized buffer (e.g. a `StripBuffer`),
/// not a full-screen one, so its row 0 represents *screen* row
/// `window_y0`, not screen row 0. Copies `BACKGROUND`'s rows
/// `[window_y0, window_y0 + window_height)` (global/screen coordinates)
/// into `display`'s *local* rows `[0, window_height)`.
#[no_panic]
pub(super) fn blit_background_rows_windowed<D: RawPixelBytes>(
    display: &mut D,
    window_y0: i32,
    window_height: i32,
) {
    let clip_y0 = window_y0.max(0);
    let clip_y1 = (window_y0 + window_height).min(DISPLAY_HEIGHT);
    if clip_y0 >= clip_y1 {
        return;
    }
    let theme = theme();
    if !theme.artwork {
        let rows = display.pixel_rows();
        let local = (clip_y0 - window_y0) as usize..(clip_y1 - window_y0) as usize;
        for row in rows.get_mut(local).unwrap_or_default() {
            supren_render::raw_pixels::fill_row(
                row,
                0,
                DISPLAY_WIDTH as usize,
                theme.canvas.raw().to_be_bytes(),
            );
        }
        return;
    }

    // Source and destination rows are adjacent with no gaps, so the whole
    // `[clip_y0, clip_y1)` band is one `copy_from_slice` instead of one per
    // row. `clip_y0 - window_y0` accounts for a window clipped at the top
    // (real strip calls never actually clip, but this keeps the copy
    // correct for any window shape). Rows the buffer or image lack are skipped.
    let src = BACKGROUND
        .as_chunks::<3>()
        .0
        .as_chunks::<{ DISPLAY_WIDTH as usize / 2 }>()
        .0
        .get(clip_y0 as usize..clip_y1 as usize)
        .unwrap_or_default();
    let dst = display
        .pixel_rows()
        .get_mut((clip_y0 - window_y0) as usize..)
        .unwrap_or_default();
    let len = src.len().min(dst.len());
    if let (Some(dst), Some(src)) = (dst.get_mut(..len), src.get(..len)) {
        dst.copy_from_slice(src);
    }
}

/// Selection state shared by every UI page with an item list.
///
/// `item_count` is set at construction rather than baked in as a
/// constant: the same type serves every list. Only one of these pages is
/// ever active at once, so `UiRenderer` keeps a single shared instance,
/// reset (`new`) on fresh entry to whichever page is next.
pub struct MenuAnim {
    selected: usize,
    item_count: usize,
    /// The selection moved since the page was last drawn.
    changed: bool,
}

impl MenuAnim {
    #[no_panic]
    pub fn new(item_count: usize) -> Self {
        Self::new_at(item_count, 0)
    }

    #[no_panic]
    pub fn new_at(item_count: usize, initial: usize) -> Self {
        Self {
            selected: initial,
            item_count,
            changed: false,
        }
    }

    #[no_panic]
    pub fn selected(&self) -> usize {
        self.selected
    }

    #[no_panic]
    pub fn item_count(&self) -> usize {
        self.item_count
    }

    /// Moves the selection straight to item `i` (ignored if out of range).
    #[no_panic]
    pub fn focus(&mut self, i: usize) {
        if i < self.item_count {
            self.select(i);
        }
    }

    #[no_panic]
    pub fn focus_next(&mut self) {
        // Wrap by comparison; no division.
        let next = self.selected + 1;
        self.select(if next >= self.item_count { 0 } else { next });
    }

    #[no_panic]
    pub fn focus_prev(&mut self) {
        let new_selected = if self.selected == 0 {
            self.item_count.saturating_sub(1)
        } else {
            self.selected - 1
        };
        self.select(new_selected);
    }

    #[no_panic]
    fn select(&mut self, i: usize) {
        self.selected = i;
        self.changed = true;
    }

    /// The selection moved and the page has not been redrawn since.
    #[no_panic]
    pub fn changed(&self) -> bool {
        self.changed
    }

    /// Call once the page has been drawn with the current selection.
    #[no_panic]
    pub fn mark_drawn(&mut self) {
        self.changed = false;
    }
}

#[cfg(test)]
mod menu_anim_tests {
    use super::*;

    #[test]
    fn moves_wrap_and_flag_a_redraw_until_drawn() {
        let mut anim = MenuAnim::new(3);
        assert!(!anim.changed());
        anim.focus_prev();
        assert_eq!(anim.selected(), 2);
        assert!(anim.changed());
        anim.mark_drawn();
        assert!(!anim.changed());
        anim.focus_next();
        assert_eq!(anim.selected(), 0);
        anim.focus(7);
        assert_eq!(anim.selected(), 0);
        anim.focus(1);
        assert_eq!(anim.selected(), 1);
        assert!(anim.changed());
    }
}

#[cfg(test)]
mod glyph_capacity_tests {
    use super::*;
    use embedded_graphics::text::Alignment;
    use embedded_graphics::text::Text;
    use multi_mono_font::MultiMonoTextStyle;
    use supren_render::CommandSink;

    #[test]
    fn every_ui_glyph_fits_cache() {
        for (font_id, font) in [
            FONT_SMALL,
            FONT_LARGE,
            super::super::settings_group::FONT_MED,
            FONT_BOLD,
        ]
        .into_iter()
        .enumerate()
        {
            let mut peak = 0;
            let mut cache = GlyphCache::new();
            cache.warm(font_id as u8, font);
            for ch in font[0].glyph_mapping.chars().chain(['é', '界', '🦀']) {
                let mut bytes = [0; 4];
                let text = ch.encode_utf8(&mut bytes);
                let origin = Point::new(32, 32);
                let mut reference = CommandSink::<512>::new(64, 64);
                Text::with_alignment(
                    text,
                    origin,
                    MultiMonoTextStyle::new(font, crate::ui::theme::theme().text),
                    Alignment::Left,
                )
                .draw(&mut reference)
                .unwrap();
                assert_eq!(reference.dropped(), 0);
                peak = peak.max(reference.commands.len());
                assert_eq!(
                    cache.is_cached(font_id as u8, ch),
                    ch.is_ascii_graphic() || ch == ' ',
                    "printable ASCII glyph {ch:?} in font {font_id} must be cached"
                );
            }
            assert!(peak > 0, "font {font_id} must contain visible glyphs");
        }
    }
}
