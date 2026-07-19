/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Shared machinery for the "alt UI" page family — a full-screen
//! background image, a title, and (where applicable) borderless text
//! items with the focused one drawn larger and a smooth scrolling
//! grow/shrink animation as the selection moves. Toggled on via
//! `GlobalSettings::alt_main_menu`, replacing `nav_menu`/`settings`/
//! `games`/`about` for their respective `MenuState`s when enabled.
//!
//! Bypasses the matrix-gui `Ui`/widget system entirely (direct draw), the
//! same pattern `pages/startup.rs` and the raw-draw games use — neither
//! `Button` (always boxed, one style-wide font) nor `FocusState` (only an
//! index, no interpolated value) fit what these pages need. Selection
//! state is the hand-rolled `AltMenuAnim` type below rather than
//! matrix-gui's focus system.
//!
//! Per-page wrappers (`alt_nav_menu`, `alt_settings`, `alt_games`,
//! `alt_about`) hold only their own `LABELS`/`DESTINATIONS` and delegate
//! actual drawing to [`render_list`]/[`render_static`] here.

use embassy_time::Instant;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::text::{Alignment, Text};
use matrix_gui::prelude::*;
use multi_mono_font::MultiMonoTextStyle;
use multi_mono_font::ascii::{FONT_6X10, FONT_10X20};

use crate::ui::display::{DISPLAY_HEIGHT, DISPLAY_WIDTH, RawPixelBytes};

/// Brighter than the rest of the UI's `TOKYO_FG` (a soft lavender-blue) —
/// over a busy photographic background, pure white reads much more
/// clearly than the muted theme foreground does over a flat panel color.
pub(super) const TEXT_COLOR: Rgb565 = rgb565!(0xFFFFFF);

/// Background artwork — swap this file for different art with no code
/// changes. Must stay exactly `DISPLAY_WIDTH * DISPLAY_HEIGHT * 2` bytes,
/// RGB565 big-endian, row-major (same format `ImageRawBE` expects
/// elsewhere in this codebase, e.g. `crates/games/src/blockdude/theme.rs`).
static BACKGROUND: &[u8] = include_bytes!("../../../../../../assets/alt_menu_bg.raw");

pub(super) const FONT_SMALL: UiFont<'static> = &[&FONT_6X10];
pub(super) const FONT_LARGE: UiFont<'static> = &[&FONT_10X20];
pub(super) const FONT_LARGE_H: i32 = 20;
// `FONT_10X20`'s `baseline` field: how far the glyph bounding box's top
// sits above the `Point` a `Text` draws at (which is the baseline, not the
// box top) — see `draw_selection_bar`'s doc comment for why this matters.
pub(super) const FONT_LARGE_BASELINE: i32 = 15;

/// Plain "this row is selected" indicator, shared by every alt list page
/// (`render_list` here, plus `alt_settings_group`/`alt_profile_select`,
/// which have their own render loops for reasons specific to each). A
/// subtle darkening translucent bar under the selected row — darkens
/// rather than brightens (a white wash read as too strong/glary) — with
/// text drawn on top afterward, same direction `alt_settings_group`'s
/// heavier "now editing" bar darkens in, just at lower alpha.
pub(super) const SEL_BAR_TINT: Rgb565 = Rgb565::BLACK;
pub(super) const SEL_BAR_ALPHA_PCT: u32 = 22;

pub(super) const ROW_HEIGHT: i32 = 22;
pub(super) const CENTER_Y: i32 = DISPLAY_HEIGHT / 2;
pub(super) const LEFT_X: i32 = 14;
// The full glide duration. The size swap is instant (see `render_list`'s
// per-item loop) the moment a transition starts, so this is purely how
// long the list keeps easing into its resting position afterward — giving
// the scroll some weight instead of everything snapping together.
const TRANSITION_MS: u64 = 650;
pub(super) const BYTES_PER_PX: i32 = 2;
pub(super) const ROW_STRIDE: i32 = DISPLAY_WIDTH * BYTES_PER_PX;
// Margin around each item's baseline the background gets redrawn/text gets
// drawn within — needs to cover the tallest glyph's ascent/descent
// (`FONT_LARGE` is 20px tall) plus how far an item can move between this
// buffer's last render and now (two ping-ponged-buffer renders' worth of
// easing motion — a few px, well under a row). Deliberately NOT tied to
// `ROW_HEIGHT`: it only needs to cover glyph height + motion, not a full
// row's spacing, so keeping it fixed (rather than shrinking/growing with
// row spacing) keeps the per-frame redraw band as tight as it can be.
pub(super) const ITEM_MARGIN: i32 = 24;

pub(super) const TITLE_Y: i32 = 30;
// Covers TITLE_FONT's height (20px) plus a little breathing room — the
// title never moves, but it's still redrawn/reported dirty every frame
// (not just on `force_full`) since a tight per-item `occupied_band` can,
// for a long list, legitimately reach all the way up to row 0 and would
// otherwise paint over it without redrawing the text back on top.
pub(super) const TITLE_MARGIN: i32 = 20;

/// Renders a page's background + title + item list, positioned and sized
/// from `position_scaled`/`bounce_position_scaled` (the animated
/// selection position, in `ANIM_SCALE`-fixed-point item units — see
/// [`AltMenuAnim::positions_scaled`]). `position_scaled` places every
/// item except the current selection, which uses `bounce_position_scaled`
/// instead — that's what makes only the selected item's glide overshoot.
///
/// `force_full`: redraw (and report dirty) the whole screen — needed the
/// first time a given ping-ponged buffer shows this page (it may hold
/// stale pixels from whatever page was there before). Otherwise only the
/// band the items (plus the title, see `TITLE_MARGIN`) actually occupy
/// this frame is touched/reported, keeping both the background redraw and
/// the SPI retransmit cheap enough per animating frame that rapid input
/// doesn't get coalesced away by the single-slot input signal waiting on
/// this task — see the caller (`UiRenderer::render`)'s comment.
///
/// The background copy is a raw byte `copy_from_slice` per row rather than
/// `embedded_graphics::image::Image::draw` (which would go through
/// `DrawTarget::draw_iter`, i.e. one virtual-dispatched call per pixel) —
/// at up to 76,800 pixels for a full-screen redraw, that per-pixel path is
/// the dominant cost of an animating frame.
#[allow(clippy::too_many_arguments)]
pub fn render_list<D>(
    display: &mut D,
    title: &str,
    labels: &[&str],
    position_scaled: i32,
    bounce_position_scaled: i32,
    selected: usize,
    force_full: bool,
) -> (i32, i32)
where
    D: DrawTarget<Color = Rgb565> + RawPixelBytes,
{
    let (y0, y1) = if force_full {
        (0, DISPLAY_HEIGHT)
    } else {
        let (item_y0, item_y1) = occupied_band(
            labels.len(),
            selected,
            position_scaled,
            bounce_position_scaled,
        );
        let title_y0 = (TITLE_Y - TITLE_MARGIN).clamp(0, DISPLAY_HEIGHT);
        let title_y1 = (TITLE_Y + TITLE_MARGIN).clamp(0, DISPLAY_HEIGHT);
        (item_y0.min(title_y0), item_y1.max(title_y1))
    };

    blit_background_rows(display, y0, y1);
    draw_title(display, title);

    let selected_item_pos = selected as i32 * ANIM_SCALE;

    for (i, label) in labels.iter().enumerate() {
        let item_pos = i as i32 * ANIM_SCALE;
        let is_selected = item_pos == selected_item_pos;

        // Exactly one item is ever `FONT_LARGE` — the current selection,
        // full stop, no threshold/diff involved. Anything else is
        // `FONT_SMALL`, including an item still physically mid-glide (it
        // was the selection a moment ago, or a rapid repeated press swept
        // `position_scaled` near it in passing) — size swaps the instant
        // `selected` changes; only `y` below keeps easing afterward.
        //
        // This used to be diff/threshold-based (comparing each item's
        // distance from `position_scaled`), which briefly showed *two*
        // items as `FONT_LARGE` during rapid repeated presses: retargeting
        // mid-flight resumes from the current (fractional) interpolated
        // position rather than a settled item slot, so the outgoing item
        // no longer matched any exact threshold and fell through to a
        // diff-based check that could still read as "close enough" to
        // `FONT_LARGE` while the *new* selection was also forced large.
        // Tying it directly to `selected` (always exact, never
        // fractional) removes the ambiguity entirely.
        let font = if is_selected { FONT_LARGE } else { FONT_SMALL };

        // Only the selected item uses the overshoot/bounce position —
        // every other item glides in flat (see `render_list`'s doc
        // comment).
        let pos = if is_selected {
            bounce_position_scaled
        } else {
            position_scaled
        };
        let y = CENTER_Y + ((item_pos - pos) as i64 * ROW_HEIGHT as i64 / ANIM_SCALE as i64) as i32;

        if is_selected {
            draw_selection_bar(display, y, FONT_LARGE_BASELINE, FONT_LARGE_H);
        }

        // Text baseline (not vertical center) — larger fonts sit very
        // slightly lower relative to their own glyph box than smaller
        // ones as a result. Acceptable for now; a real vertical-center
        // would need each font's ascent, which `multi_mono_font` doesn't
        // expose.
        let style = MultiMonoTextStyle::new(font, TEXT_COLOR);
        Text::with_alignment(label, Point::new(LEFT_X, y), style, Alignment::Left)
            .draw(display)
            .ok();
    }

    (y0, y1)
}

/// Renders a page's background + title only, no item list — for pages
/// with nothing to select (currently just About). Never partial-redraws
/// (there's no animation driving it), so unlike `render_list` there's no
/// `force_full` parameter — always a full-screen redraw, which is fine
/// since this only runs on page entry/exit, not continuously.
pub fn render_static<D>(display: &mut D, title: &str) -> (i32, i32)
where
    D: DrawTarget<Color = Rgb565> + RawPixelBytes,
{
    blit_background_rows(display, 0, DISPLAY_HEIGHT);
    draw_title(display, title);
    (0, DISPLAY_HEIGHT)
}

pub(super) fn draw_title<D>(display: &mut D, title: &str)
where
    D: DrawTarget<Color = Rgb565>,
{
    let style = MultiMonoTextStyle::new(FONT_LARGE, TEXT_COLOR);
    Text::with_alignment(
        title,
        Point::new(DISPLAY_WIDTH / 2, TITLE_Y),
        style,
        Alignment::Center,
    )
    .draw(display)
    .ok();
}

/// The `[y0, y1)` row band all `item_count` items' glyphs fall within this
/// frame, padded by `ITEM_MARGIN` and clamped to the screen. Items far
/// enough from the focus position to be off-screen naturally fall outside
/// this range and don't widen it. `selected` uses `bounce_position_scaled`
/// (its overshoot can briefly reach a couple px further than the flat
/// motion would), matching `render_list`'s own per-item position choice.
pub(super) fn occupied_band(
    item_count: usize,
    selected: usize,
    position_scaled: i32,
    bounce_position_scaled: i32,
) -> (i32, i32) {
    let mut min_y = i32::MAX;
    let mut max_y = i32::MIN;
    for i in 0..item_count {
        let item_pos = i as i32 * ANIM_SCALE;
        let pos = if i == selected {
            bounce_position_scaled
        } else {
            position_scaled
        };
        let y = CENTER_Y + ((item_pos - pos) as i64 * ROW_HEIGHT as i64 / ANIM_SCALE as i64) as i32;
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    (
        (min_y - ITEM_MARGIN).clamp(0, DISPLAY_HEIGHT),
        (max_y + ITEM_MARGIN).clamp(0, DISPLAY_HEIGHT),
    )
}

/// Blends `tint` into whatever's already in the framebuffer for rows
/// `[y0, y1)` at `alpha_pct`% opacity, instead of a flat opaque fill — used
/// for row highlights (selection, `alt_settings_group`'s "now editing")
/// that still let the photo background show through rather than a hard
/// color swap. Callers should draw this after `blit_background_rows` but
/// before the row's text, so the text lands on top rather than needing a
/// redraw.
pub(super) fn draw_translucent_bar<D: RawPixelBytes>(
    display: &mut D,
    y0: i32,
    y1: i32,
    tint: Rgb565,
    alpha_pct: u32,
) {
    let y0 = y0.clamp(0, DISPLAY_HEIGHT);
    let y1 = y1.clamp(0, DISPLAY_HEIGHT);
    let stride = display.width_px() * BYTES_PER_PX as usize;
    let (tr, tg, tb) = (tint.r() as u32, tint.g() as u32, tint.b() as u32);
    let buf = display.as_mut_rgb565_bytes();
    for y in y0..y1 {
        let row_off = y as usize * stride;
        for x in 0..DISPLAY_WIDTH as usize {
            let off = row_off + x * BYTES_PER_PX as usize;
            let raw = u16::from_be_bytes([buf[off], buf[off + 1]]);
            let br = ((raw >> 11) & 0x1F) as u32;
            let bg = ((raw >> 5) & 0x3F) as u32;
            let bb = (raw & 0x1F) as u32;
            let nr = (br * (100 - alpha_pct) + tr * alpha_pct) / 100;
            let ng = (bg * (100 - alpha_pct) + tg * alpha_pct) / 100;
            let nb = (bb * (100 - alpha_pct) + tb * alpha_pct) / 100;
            let out = ((nr as u16) << 11) | ((ng as u16) << 5) | nb as u16;
            let bytes = out.to_be_bytes();
            buf[off] = bytes[0];
            buf[off + 1] = bytes[1];
        }
    }
}

/// Draws `SEL_BAR_TINT`/`SEL_BAR_ALPHA_PCT` behind a selected row, sized to
/// actually match the glyph box instead of guessing from the font's total
/// height alone: `Text`'s `Point` is the *baseline*, not the box top, so a
/// bar built from `glyph_h` centered on `y` sits too high (most of a
/// font's height is ascent, above the baseline, with only a few px of
/// descent below it) — it needs each font's `baseline` field (the ascent,
/// from `multi_mono_font`'s generated font tables, e.g. `FONT_LARGE_BASELINE`)
/// to place the box correctly: top at `y - baseline`, bottom at
/// `y - baseline + glyph_h`. A 1px margin is added on both sides. Must be
/// called before the row's own text is drawn.
pub(super) fn draw_selection_bar<D: RawPixelBytes>(
    display: &mut D,
    y: i32,
    baseline: i32,
    glyph_h: i32,
) {
    let top = y - baseline;
    draw_translucent_bar(
        display,
        top - 1,
        top + glyph_h + 1,
        SEL_BAR_TINT,
        SEL_BAR_ALPHA_PCT,
    );
}

/// Raw per-row byte copy of `BACKGROUND` into `display`'s framebuffer for
/// rows `[y0, y1)` — see `render_list`'s doc comment for why this isn't
/// `embedded_graphics::image::Image::draw`. `BACKGROUND` and the
/// framebuffer share the same RGB565-big-endian, `DISPLAY_WIDTH`-stride
/// layout, so each row is one `copy_from_slice`.
pub(super) fn blit_background_rows<D: RawPixelBytes>(display: &mut D, y0: i32, y1: i32) {
    let dst_stride = display.width_px() * BYTES_PER_PX as usize;
    let dst = display.as_mut_rgb565_bytes();
    let row_len = DISPLAY_WIDTH as usize * BYTES_PER_PX as usize;
    for y in y0..y1 {
        let src_off = (y * ROW_STRIDE) as usize;
        let dst_off = y as usize * dst_stride;
        dst[dst_off..dst_off + row_len].copy_from_slice(&BACKGROUND[src_off..src_off + row_len]);
    }
}

/// Selection + animation state shared by every alt page with an item
/// list. `selected` (and so which item is `FONT_LARGE`, see
/// `render_list`) updates the instant a transition starts; the "current
/// position" this drives separately scrolls smoothly (in
/// `ANIM_SCALE`-fixed-point item units, via matrix-gui's `Anim`) from the
/// old selection to the new one over `TRANSITION_MS`.
///
/// `item_count` is set at construction rather than baked in as a
/// constant — the same type serves the menu (6 items), settings (4), and
/// games (11) lists. Only one of these pages is ever active at once, so
/// `UiRenderer` keeps a single shared instance, reset (`new`) on fresh
/// entry to whichever page is next.
pub struct AltMenuAnim {
    selected: usize,
    item_count: usize,
    anim: Anim,
    anim_start: Instant,
    animating: bool,
}

impl AltMenuAnim {
    pub fn new(item_count: usize) -> Self {
        Self::new_at(item_count, 0)
    }

    pub fn new_at(item_count: usize, initial: usize) -> Self {
        let pos = initial as i32 * ANIM_SCALE;
        Self {
            selected: initial,
            item_count,
            anim: Anim::new(pos, pos, core::time::Duration::from_millis(TRANSITION_MS)),
            anim_start: Instant::now(),
            animating: false,
        }
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn focus_next(&mut self) {
        let new_selected = (self.selected + 1) % self.item_count;
        self.start_transition(new_selected);
    }

    pub fn focus_prev(&mut self) {
        let new_selected = if self.selected == 0 {
            self.item_count - 1
        } else {
            self.selected - 1
        };
        self.start_transition(new_selected);
    }

    /// Resumes from wherever the current animation actually is (not its
    /// old target) so rapid repeated presses re-target smoothly instead
    /// of jumping back to a stale start point.
    fn start_transition(&mut self, new_selected: usize) {
        let current = self.positions_scaled().0;
        self.anim = Anim::new(
            current,
            new_selected as i32 * ANIM_SCALE,
            core::time::Duration::from_millis(TRANSITION_MS),
        );
        self.selected = new_selected;
        self.anim_start = Instant::now();
        self.animating = true;
    }

    pub fn is_animating(&self) -> bool {
        self.animating
    }

    /// Current interpolated position(s), in `ANIM_SCALE`-fixed-point item
    /// units — `(flat, bounce)`. `flat` is a normal ease-out, used for
    /// every item except the current selection; `bounce` briefly
    /// overshoots past the target before settling back onto it (see
    /// `ease_bounce`) and is used only for the selected item, so only the
    /// item you just landed on visibly bounces — the rest of the list
    /// glides in flat. Settles (both values converge, and `is_animating`
    /// flips off) once the transition's duration has elapsed.
    pub fn positions_scaled(&mut self) -> (i32, i32) {
        if !self.animating {
            let p = self.selected as i32 * ANIM_SCALE;
            return (p, p);
        }

        let elapsed_us = self.anim_start.elapsed().as_micros();
        let duration_us = self.anim.duration.as_micros() as u64;

        if elapsed_us >= duration_us {
            self.animating = false;
            return (self.anim.end_value, self.anim.end_value);
        }

        let progress = ((elapsed_us as i64 * ANIM_SCALE as i64) / duration_us.max(1) as i64) as i32;
        let progress = progress.clamp(0, ANIM_SCALE);
        let range = (self.anim.end_value - self.anim.start_value) as i64;

        let flat = self.anim.start_value
            + (range * ease_out_quad(progress) as i64 / ANIM_SCALE as i64) as i32;
        let bounce = self.anim.start_value
            + (range * ease_bounce(progress) as i64 / ANIM_SCALE as i64) as i32;

        (flat, bounce)
    }
}

/// Standard quadratic ease-out (`1 - (1-t)^2`), fixed point, `t` and the
/// result both in `0..=ANIM_SCALE`. The "flat" motion every non-selected
/// item uses, and also the per-phase shaping curve `ease_bounce` below is
/// built from.
fn ease_out_quad(t: i32) -> i32 {
    let inv = ANIM_SCALE - t;
    ANIM_SCALE - (inv as i64 * inv as i64 / ANIM_SCALE as i64) as i32
}

// Two-phase overshoot-and-settle, used only for the selected item's
// position (see `positions_scaled`): a *quick* "launch" past the target
// during the first `BOUNCE_LAUNCH_FRACTION` of the duration, then a
// *slower* "settle" back down onto it over the remaining time — "starts
// the overshoot faster, corrects slower". A single continuous formula
// (e.g. Penner's easeOutBack) couples the overshoot's timing to its
// magnitude and can't be tuned this way independently; splitting into two
// explicit phases can.
const BOUNCE_LAUNCH_FRACTION: i32 = 3 * (ANIM_SCALE / 4); // how much of the duration is the fast launch phase
const BOUNCE_PEAK_OVERSHOOT: i32 = 0; // how far past ANIM_SCALE the launch phase peaks

fn ease_bounce(t: i32) -> i32 {
    let peak = ANIM_SCALE + BOUNCE_PEAK_OVERSHOOT;
    if t < BOUNCE_LAUNCH_FRACTION {
        // Launch: 0 -> peak, quickly.
        let launch_t = (t as i64 * ANIM_SCALE as i64 / BOUNCE_LAUNCH_FRACTION as i64) as i32;
        (peak as i64 * ease_out_quad(launch_t) as i64 / ANIM_SCALE as i64) as i32
    } else {
        // Settle: peak -> ANIM_SCALE, slowly.
        let settle_duration = ANIM_SCALE - BOUNCE_LAUNCH_FRACTION;
        let settle_t = ((t - BOUNCE_LAUNCH_FRACTION) as i64 * ANIM_SCALE as i64
            / settle_duration as i64) as i32;
        peak - ((peak - ANIM_SCALE) as i64 * ease_out_quad(settle_t) as i64 / ANIM_SCALE as i64)
            as i32
    }
}
