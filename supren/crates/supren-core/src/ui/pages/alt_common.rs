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
// Stable ids for the glyph cache (`supren_render::GlyphCache`'s key
// includes a caller-assigned font id, since this crate has no visibility
// into `multi_mono_font` font identity beyond the type itself). Every
// alt-UI font gets one; `alt_settings_group`'s own `FONT_MED` picks the
// next free id (2) rather than colliding with these.
pub const FONT_SMALL_ID: u8 = 0;
pub const FONT_LARGE_ID: u8 = 1;
/// Rendering overhaul Phase 5 (`rendering_overhaul_design.md` Section
/// 22.1, and Section 23 for how the original "cache rendered pixels"
/// idea had to be adapted to an ink-offset cache instead, given every
/// alt-UI page draws over a full-screen photo background): one shared
/// glyph cache instance, held by `UiRenderer` and threaded into every
/// page that draws text through [`draw_str_cached`]/
/// [`draw_monospace_via_commands`]. Sized for the largest font cell in
/// use today (`FONT_LARGE` at 10x20=200) — start small (32 slots),
/// verified on real hardware before growing, same discipline as every
/// other cache in this project (Section 3's two crashes).
pub type AltGlyphCache = supren_render::GlyphCache<32, 200>;
// `FONT_10X20`'s fixed per-character advance — needed by
// `draw_monospace_via_commands` to place each character when a long
// `FONT_LARGE` string has to be split glyph-by-glyph (see that fn's doc
// comment).
pub(super) const FONT_LARGE_CHAR_W: i32 = 10;
// `FONT_6X10`'s fixed per-character advance — needed anywhere `FONT_SMALL`
// text is drawn through the glyph cache (`draw_str_cached` positions each
// character itself rather than relying on `Text`'s own layout).
pub const FONT_SMALL_CHAR_W: i32 = 6;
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

pub const TITLE_Y: i32 = 30;
// Covers TITLE_FONT's height (20px) plus a little breathing room — the
// title never moves, but it's still redrawn/reported dirty every frame
// (not just on `force_full`) since a tight per-item `occupied_band` can,
// for a long list, legitimately reach all the way up to row 0 and would
// otherwise paint over it without redrawing the text back on top.
pub const TITLE_MARGIN: i32 = 20;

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
///
/// Rendering overhaul Phase 3 (`rendering_overhaul_design.md` Section 20):
/// migrated through `render_via_commands`, same split as `render_static`
/// (Phase 2) for the background blit and the one selection bar (there's
/// only ever one selected item, so only one bar draw, unlike
/// `alt_settings_group`'s per-editing-row bar) — those stay direct
/// raw-byte writes.
///
/// Unlike `render_static`, the title and every label are each routed
/// through their **own** `render_via_commands` call, not one call
/// batching the whole page. Measuring the batched version first (this
/// phase's own real finding) showed the full 12-item GAMES list costs
/// ~1666 commands — ~52KB at 32 bytes each, right back in the danger
/// zone this crate's own `Blit`-borrowing fix (Section 20, Phase 2) had
/// just gotten *out* of, just from having more total text on one page
/// rather than one oversized command. Calling `render_via_commands` once
/// per label instead bounds the transient stack cost to whatever the
/// single largest label needs, not the sum of every label on the page —
/// see `RENDER_LIST_MAX_COMMANDS` for that measured bound. Reordering
/// "bar, then all text, one item at a time" (instead of interleaved
/// per-item in the original draw order) is safe because the bar is
/// confined to the selected row's own band — no later text draw can
/// land inside it, and each label's own `render_via_commands` call
/// leaves every other row's already-rasterized pixels alone.
pub const RENDER_LIST_MAX_COMMANDS: usize = 520;

#[allow(clippy::too_many_arguments)]
pub fn render_list<D>(
    display: &mut D,
    glyph_cache: &mut AltGlyphCache,
    title: &str,
    labels: &[&str],
    position_scaled: i32,
    bounce_position_scaled: i32,
    selected: usize,
    force_full: bool,
) -> (i32, i32)
where
    D: RawPixelBytes,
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

    // The one selected item's row (see this fn's own doc comment for why
    // only one bar is ever drawn, and why it's safe to draw it before
    // any of the text below rather than interleaved).
    let selected_y = CENTER_Y
        + ((selected as i32 * ANIM_SCALE - bounce_position_scaled) as i64 * ROW_HEIGHT as i64
            / ANIM_SCALE as i64) as i32;
    draw_selection_bar(display, selected_y, FONT_LARGE_BASELINE, FONT_LARGE_H);

    crate::ui::command_pipeline::render_via_commands::<_, RENDER_LIST_MAX_COMMANDS>(
        display,
        DISPLAY_WIDTH,
        DISPLAY_HEIGHT,
        |sink| draw_title_cached(sink, glyph_cache, title),
    );

    let selected_item_pos = selected as i32 * ANIM_SCALE;

    for (i, label) in labels.iter().enumerate() {
        let item_pos = i as i32 * ANIM_SCALE;
        let is_selected = item_pos == selected_item_pos;

        // Exactly one item is ever `FONT_LARGE` — the current
        // selection, full stop, no threshold/diff involved.
        // Anything else is `FONT_SMALL`, including an item still
        // physically mid-glide (it was the selection a moment
        // ago, or a rapid repeated press swept `position_scaled`
        // near it in passing) — size swaps the instant `selected`
        // changes; only `y` below keeps easing afterward.
        //
        // This used to be diff/threshold-based (comparing each
        // item's distance from `position_scaled`), which briefly
        // showed *two* items as `FONT_LARGE` during rapid
        // repeated presses: retargeting mid-flight resumes from
        // the current (fractional) interpolated position rather
        // than a settled item slot, so the outgoing item no
        // longer matched any exact threshold and fell through to
        // a diff-based check that could still read as "close
        // enough" to `FONT_LARGE` while the *new* selection was
        // also forced large. Tying it directly to `selected`
        // (always exact, never fractional) removes the ambiguity
        // entirely.
        let font = if is_selected { FONT_LARGE } else { FONT_SMALL };

        // Only the selected item uses the overshoot/bounce
        // position — every other item glides in flat (see this
        // fn's doc comment).
        let pos = if is_selected {
            bounce_position_scaled
        } else {
            position_scaled
        };
        let y = CENTER_Y + ((item_pos - pos) as i64 * ROW_HEIGHT as i64 / ANIM_SCALE as i64) as i32;
        let (font_id, char_w) = if is_selected {
            (FONT_LARGE_ID, FONT_LARGE_CHAR_W)
        } else {
            (FONT_SMALL_ID, FONT_SMALL_CHAR_W)
        };

        // Text baseline (not vertical center) — larger fonts sit
        // very slightly lower relative to their own glyph box
        // than smaller ones as a result. Acceptable for now; a
        // real vertical-center would need each font's ascent,
        // which `multi_mono_font` doesn't expose.
        crate::ui::command_pipeline::render_via_commands::<_, RENDER_LIST_MAX_COMMANDS>(
            display,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                supren_render::draw_str_cached(
                    sink,
                    glyph_cache,
                    font,
                    font_id,
                    label,
                    Point::new(LEFT_X, y),
                    char_w,
                    TEXT_COLOR,
                );
            },
        );
    }

    (y0, y1)
}

/// Real strip/DMA-window variant of [`render_list`] (rendering overhaul's
/// literal Phase 5 expansion): renders one window of a list page into a
/// small strip buffer. Same layout math as `render_list` — same Y
/// positions, same font choices, same selection bar — just drawn via
/// `render_via_commands_windowed` and `draw_selection_bar_windowed` so each
/// call only rasterizes the pixels that fall within `[window_y0,
/// window_y0 + window_height)`. Items whose baseline ± `ITEM_MARGIN`
/// doesn't intersect the window are skipped entirely (cheap integer
/// check, same discipline as `render_static_strip`'s title check).
#[allow(clippy::too_many_arguments)]
pub fn render_list_strip<D>(
    display: &mut D,
    glyph_cache: &mut AltGlyphCache,
    title: &str,
    labels: &[&str],
    position_scaled: i32,
    bounce_position_scaled: i32,
    selected: usize,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    let window_y1 = window_y0 + window_height;

    blit_background_rows_windowed(display, window_y0, window_height);

    let selected_y = CENTER_Y
        + ((selected as i32 * ANIM_SCALE - bounce_position_scaled) as i64 * ROW_HEIGHT as i64
            / ANIM_SCALE as i64) as i32;
    let bar_top = selected_y - FONT_LARGE_BASELINE - 1;
    let bar_bot = selected_y - FONT_LARGE_BASELINE + FONT_LARGE_H + 1;
    if bar_bot > window_y0 && bar_top < window_y1 {
        draw_selection_bar_windowed(
            display,
            selected_y,
            FONT_LARGE_BASELINE,
            FONT_LARGE_H,
            window_y0,
            window_height,
        );
    }

    let title_y0 = TITLE_Y - TITLE_MARGIN;
    let title_y1 = TITLE_Y + TITLE_MARGIN;
    if title_y1 > window_y0 && title_y0 < window_y1 {
        draw_title_direct(display, glyph_cache, title, window_y0, window_height);
    }

    let selected_item_pos = selected as i32 * ANIM_SCALE;

    for (i, label) in labels.iter().enumerate() {
        let item_pos = i as i32 * ANIM_SCALE;
        let is_selected = item_pos == selected_item_pos;

        let pos = if is_selected {
            bounce_position_scaled
        } else {
            position_scaled
        };
        let y = CENTER_Y + ((item_pos - pos) as i64 * ROW_HEIGHT as i64 / ANIM_SCALE as i64) as i32;

        if y + ITEM_MARGIN <= window_y0 || y - ITEM_MARGIN >= window_y1 {
            continue;
        }

        let (font_id, char_w) = if is_selected {
            (FONT_LARGE_ID, FONT_LARGE_CHAR_W)
        } else {
            (FONT_SMALL_ID, FONT_SMALL_CHAR_W)
        };

        supren_render::draw_str_cached_direct(
            display,
            window_y0,
            window_height,
            glyph_cache,
            if is_selected { FONT_LARGE } else { FONT_SMALL },
            font_id,
            label,
            Point::new(LEFT_X, y),
            char_w,
            TEXT_COLOR,
        );
    }
}

/// Rendering overhaul Phase 2 (`rendering_overhaul_design.md` Section
/// 20): the one page migrated through the `DrawCommand`/`CommandSink`
/// pipeline (`crate::ui::command_pipeline`) so far — chosen because it's
/// the simplest, most static page (background + one title, no
/// animation, no item list). Sized against the real measured cost, not
/// a guess — see `command_pipeline`'s own module doc and
/// `about_title_command_count_is_known_and_bounded` (247 commands for
/// "ABOUT" at `FONT_LARGE`, 32 bytes each). 25% headroom over that,
/// rounded.
const TITLE_MAX_COMMANDS: usize = 320;

/// Renders a page's background + title only, no item list — for pages
/// with nothing to select (currently just About). Never partial-redraws
/// (there's no animation driving it), so unlike `render_list` there's no
/// `force_full` parameter — always a full-screen redraw, which is fine
/// since this only runs on page entry/exit, not continuously.
///
/// The background blit stays a direct raw-byte copy (unaffected by the
/// rendering overhaul — see `blit_background_rows`'s own doc comment for
/// why that path bypasses `DrawTarget` on purpose). Only the title text
/// routes through `render_via_commands`: it's collected into a command
/// list first, then rasterized into `display`'s existing framebuffer —
/// see `TITLE_MAX_COMMANDS`.
pub fn render_static<D>(display: &mut D, glyph_cache: &mut AltGlyphCache, title: &str) -> (i32, i32)
where
    D: DrawTarget<Color = Rgb565> + RawPixelBytes,
{
    blit_background_rows(display, 0, DISPLAY_HEIGHT);
    crate::ui::command_pipeline::render_via_commands::<_, TITLE_MAX_COMMANDS>(
        display,
        DISPLAY_WIDTH,
        DISPLAY_HEIGHT,
        |sink| draw_title_cached(sink, glyph_cache, title),
    );
    (0, DISPLAY_HEIGHT)
}

/// Real strip/DMA-window variant of [`render_static`] (rendering
/// overhaul's literal Phase 5, Sections 5-6) — the first (and, this
/// round, only) page wired through an actual per-window renderer, per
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
pub fn render_static_strip<D>(
    display: &mut D,
    glyph_cache: &mut AltGlyphCache,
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

/// Pre-migration direct-draw ground truth, kept only for byte-identical
/// regression tests to compare [`draw_title_cached`] against — no
/// production call site should use this uncached version anymore.
#[allow(dead_code)]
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

/// Rendering overhaul Phase 5: the production entry point every real
/// caller should use — pixel-identical to [`draw_title`], just resolving
/// each glyph through `cache` instead of `Text::draw`'s own RLE decode.
/// Same shape as `draw_title` (drop-in inside an existing
/// `render_via_commands` closure — `sink` here, not the outer raw
/// target) so callers just swap which function the closure calls.
/// `draw_title` itself is kept as-is (not folded into this) since it's
/// also the pre-migration "direct draw" ground truth every page's
/// byte-identical regression test compares against — those tests must
/// keep calling the uncached original, not this wrapper.
pub(super) fn draw_title_cached<D: DrawTarget<Color = Rgb565>>(
    sink: &mut D,
    cache: &mut AltGlyphCache,
    title: &str,
) {
    let start = resolve_monospace_left_start(
        Point::new(DISPLAY_WIDTH / 2, TITLE_Y),
        title,
        FONT_LARGE_CHAR_W,
        Alignment::Center,
    );
    supren_render::draw_str_cached(
        sink,
        cache,
        FONT_LARGE,
        FONT_LARGE_ID,
        title,
        start,
        FONT_LARGE_CHAR_W,
        TEXT_COLOR,
    );
}

/// Draws a left-aligned, fixed-width (monospace) string one character at
/// a time, each through its own small `render_via_commands` call, rather
/// than one call for the whole string.
///
/// Why this exists: measuring `alt_profile_select`'s selected-item line
/// (up to 20 characters — a `*NN ` prefix plus a full 16-byte profile
/// name — at `FONT_LARGE`) as one whole-string command batch found
/// ~988 commands, ~31KB at 32 bytes each — uncomfortably close to the
/// exact size that crashed real hardware twice before (Section 3),
/// despite being a *transient stack* cost rather than a static one.
/// Splitting per glyph instead bounds the transient cost to whatever
/// the single densest character needs (a couple hundred bytes, matching
/// this crate's other per-item calls), because `char_w` is the font's
/// fixed advance, not something that varies by content the way a
/// proportional font's would.
///
/// `alignment`/`anchor` mirror `Text::with_alignment`'s own contract —
/// `anchor` is where the *whole* (unsplit) string would have been
/// positioned; `Alignment::Right`/`Center` are resolved once up front
/// (from `text.chars().count() * char_w`) into an equivalent
/// `Alignment::Left` starting column, since only left-aligned
/// single-character draws are meaningful once split.
///
/// `embedded_graphics::text::Text::draw` computes Right/Center from
/// `metrics.next_position - Point::new(1, 0)` (`text.rs`, this crate's
/// own vendored copy at `embedded-graphics-0.8.2/src/text/text.rs:
/// 122-136`), i.e. `width - 1`, not `width` — measured and confirmed via
/// a byte-identical regression test after this exact off-by-one shifted
/// this page's title 1px left of the pre-migration direct-draw output.
/// Using plain `width` here would silently mis-align every Center/Right
/// call by a pixel. Shared by every caller that needs to resolve
/// Center/Right into a single left-aligned starting column itself
/// (required once a string is drawn glyph-by-glyph, cached or not, since
/// only left-aligned single-character draws are meaningful once split).
pub(super) fn resolve_monospace_left_start(
    anchor: Point,
    text: &str,
    char_w: i32,
    alignment: Alignment,
) -> Point {
    let total_w = text.chars().count() as i32 * char_w;
    let start_x = match alignment {
        Alignment::Left => anchor.x,
        Alignment::Right => anchor.x - (total_w - 1),
        Alignment::Center => anchor.x - (total_w - 1) / 2,
    };
    Point::new(start_x, anchor.y)
}

/// Rendering overhaul Phase 5 (Section 22.1/23): each glyph now draws
/// through `cache` (a miss pays the font's real RLE-decode cost once per
/// distinct `(font_id, char)`; a hit just replays cached ink offsets) —
/// see `supren_render::glyph_cache`'s module doc for why this caches
/// *coverage*, not rendered pixels (every alt-UI page draws over a
/// full-screen photo background, so a baked-pixel cache can't work
/// here). Still one `render_via_commands` call per character, same as
/// before caching existed — caching only changes how a glyph's ink
/// pixels are *found*, not how many `DrawCommand`s a frame produces, so
/// the existing per-glyph call granularity (needed for the *transient
/// stack size* reason described above, an orthogonal concern) is
/// unchanged.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_monospace_via_commands<D, const N: usize>(
    display: &mut D,
    cache: &mut AltGlyphCache,
    font_id: u8,
    text: &str,
    anchor: Point,
    char_w: i32,
    alignment: Alignment,
    font: UiFont<'static>,
) where
    D: RawPixelBytes,
{
    let start = resolve_monospace_left_start(anchor, text, char_w, alignment);
    let mut buf = [0u8; 4];
    for (i, ch) in text.chars().enumerate() {
        let s: &str = ch.encode_utf8(&mut buf);
        let x = start.x + i as i32 * char_w;
        crate::ui::command_pipeline::render_via_commands::<_, N>(
            display,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                supren_render::draw_str_cached(
                    sink,
                    cache,
                    font,
                    font_id,
                    s,
                    Point::new(x, anchor.y),
                    char_w,
                    TEXT_COLOR,
                );
            },
        );
    }
}

/// Direct-to-buffer title draw for strip rendering — same text placement
/// as [`draw_title_cached`], just rasterized via [`supren_render::draw_str_cached_direct`]
/// instead of through a `CommandSink`.
pub(super) fn draw_title_direct<D: RawPixelBytes>(
    display: &mut D,
    cache: &mut AltGlyphCache,
    title: &str,
    window_y0: i32,
    window_height: i32,
) {
    let start = resolve_monospace_left_start(
        Point::new(DISPLAY_WIDTH / 2, TITLE_Y),
        title,
        FONT_LARGE_CHAR_W,
        Alignment::Center,
    );
    supren_render::draw_str_cached_direct(
        display,
        window_y0,
        window_height,
        cache,
        FONT_LARGE,
        FONT_LARGE_ID,
        title,
        start,
        FONT_LARGE_CHAR_W,
        TEXT_COLOR,
    );
}

/// Strip-local variant of [`draw_monospace_via_commands`] — draws the
/// whole string in a single [`supren_render::draw_str_cached_direct`]
/// call, bypassing `CommandSink`/`render_strip` entirely.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_monospace_via_commands_windowed<D, const N: usize>(
    display: &mut D,
    cache: &mut AltGlyphCache,
    font_id: u8,
    text: &str,
    anchor: Point,
    char_w: i32,
    alignment: Alignment,
    font: UiFont<'static>,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    let start = resolve_monospace_left_start(anchor, text, char_w, alignment);
    supren_render::draw_str_cached_direct(
        display,
        window_y0,
        window_height,
        cache,
        font,
        font_id,
        text,
        start,
        char_w,
        TEXT_COLOR,
    );
}

/// The `[y0, y1)` row band all `item_count` items' glyphs fall within this
/// frame, padded by `ITEM_MARGIN` and clamped to the screen. Items far
/// enough from the focus position to be off-screen naturally fall outside
/// this range and don't widen it. `selected` uses `bounce_position_scaled`
/// (its overshoot can briefly reach a couple px further than the flat
/// motion would), matching `render_list`'s own per-item position choice.
pub fn occupied_band(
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

/// Precomputed per-channel blend results for one `(tint, alpha_pct)`
/// pair — built once per [`draw_translucent_bar`]/
/// [`draw_translucent_bar_windowed`] call instead of doing the blend
/// math (2 multiplies + a division, per channel) for every one of a
/// bar's pixels (up to ~5000+ for a full-width row). RGB565's channels
/// are only 5/6/5 bits wide, so the entire input domain is 32+64+32=128
/// values — cheap to precompute exhaustively via the *exact same*
/// formula the old per-pixel code used, which is what keeps this
/// bit-for-bit identical to it (a table lookup of a precomputed
/// division result, not an approximation of division).
struct BlendTables {
    r: [u8; 32],
    g: [u8; 64],
    b: [u8; 32],
}

impl BlendTables {
    fn build(tint: Rgb565, alpha_pct: u32) -> Self {
        let (tr, tg, tb) = (tint.r() as u32, tint.g() as u32, tint.b() as u32);
        let blend = |v: u32, t: u32| ((v * (100 - alpha_pct) + t * alpha_pct) / 100) as u8;
        let mut r = [0u8; 32];
        for (v, slot) in r.iter_mut().enumerate() {
            *slot = blend(v as u32, tr);
        }
        let mut g = [0u8; 64];
        for (v, slot) in g.iter_mut().enumerate() {
            *slot = blend(v as u32, tg);
        }
        let mut b = [0u8; 32];
        for (v, slot) in b.iter_mut().enumerate() {
            *slot = blend(v as u32, tb);
        }
        Self { r, g, b }
    }

    #[inline]
    fn blend_pixel(&self, raw: u16) -> u16 {
        let br = ((raw >> 11) & 0x1F) as usize;
        let bg = ((raw >> 5) & 0x3F) as usize;
        let bb = (raw & 0x1F) as usize;
        ((self.r[br] as u16) << 11) | ((self.g[bg] as u16) << 5) | self.b[bb] as u16
    }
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
    let tables = BlendTables::build(tint, alpha_pct);
    let buf = display.as_mut_rgb565_bytes();
    for y in y0..y1 {
        let row_off = y as usize * stride;
        for x in 0..DISPLAY_WIDTH as usize {
            let off = row_off + x * BYTES_PER_PX as usize;
            let raw = u16::from_be_bytes([buf[off], buf[off + 1]]);
            let bytes = tables.blend_pixel(raw).to_be_bytes();
            buf[off] = bytes[0];
            buf[off + 1] = bytes[1];
        }
    }
}

/// Strip-local variant of [`draw_translucent_bar`] for a real DMA-window
/// renderer (rendering overhaul's literal Phase 5): `display` here is a
/// small window-sized buffer (e.g. a `StripBuffer`), not a full-screen one,
/// so its row 0 represents *screen* row `window_y0`. The bar's `y0`/`y1`
/// are still in global (screen) coordinates — this function clips them to
/// the current window and remaps to local rows before blending.
pub(super) fn draw_translucent_bar_windowed<D: RawPixelBytes>(
    display: &mut D,
    y0: i32,
    y1: i32,
    tint: Rgb565,
    alpha_pct: u32,
    window_y0: i32,
    window_height: i32,
) {
    let win_y1 = window_y0 + window_height;
    let clamped_y0 = y0.clamp(window_y0, win_y1);
    let clamped_y1 = y1.clamp(window_y0, win_y1);
    if clamped_y0 >= clamped_y1 {
        return;
    }
    let stride = display.width_px() * BYTES_PER_PX as usize;
    let tables = BlendTables::build(tint, alpha_pct);
    let buf = display.as_mut_rgb565_bytes();
    for y in clamped_y0..clamped_y1 {
        let local_y = y - window_y0;
        let row_off = local_y as usize * stride;
        for x in 0..DISPLAY_WIDTH as usize {
            let off = row_off + x * BYTES_PER_PX as usize;
            let raw = u16::from_be_bytes([buf[off], buf[off + 1]]);
            let bytes = tables.blend_pixel(raw).to_be_bytes();
            buf[off] = bytes[0];
            buf[off + 1] = bytes[1];
        }
    }
}

/// Strip-local variant of [`draw_selection_bar`] — same bar appearance,
/// just remapped to a window-local buffer via [`draw_translucent_bar_windowed`].
pub(super) fn draw_selection_bar_windowed<D: RawPixelBytes>(
    display: &mut D,
    y: i32,
    baseline: i32,
    glyph_h: i32,
    window_y0: i32,
    window_height: i32,
) {
    let top = y - baseline;
    draw_translucent_bar_windowed(
        display,
        top - 1,
        top + glyph_h + 1,
        SEL_BAR_TINT,
        SEL_BAR_ALPHA_PCT,
        window_y0,
        window_height,
    );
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
    let row_len = DISPLAY_WIDTH as usize * BYTES_PER_PX as usize;
    let dst = display.as_mut_rgb565_bytes();
    if y0 >= y1 {
        return;
    }
    // `BACKGROUND` (source) and `dst` (destination, whenever its stride
    // equals one row's byte length — true for every real full-width
    // framebuffer/strip buffer in this codebase) are both laid out with
    // no gap between consecutive rows, so the whole `[y0, y1)` band is
    // one contiguous run on both sides — copy it in a single call
    // instead of one `copy_from_slice` per row. Real measured cost
    // (design doc Section 7.3/7.4): this blit is the dominant CPU cost
    // of a strip-render frame (~5300us/frame for the About page alone,
    // which is background+title only), so cutting the per-row call
    // overhead here is a real, not speculative, win. Falls back to the
    // row-by-row loop for any (hypothetical, not exercised by real
    // callers today) narrower destination buffer.
    if dst_stride == row_len {
        let src_off = (y0 * ROW_STRIDE) as usize;
        let dst_off = y0 as usize * dst_stride;
        let len = (y1 - y0) as usize * row_len;
        dst[dst_off..dst_off + len].copy_from_slice(&BACKGROUND[src_off..src_off + len]);
    } else {
        for y in y0..y1 {
            let src_off = (y * ROW_STRIDE) as usize;
            let dst_off = y as usize * dst_stride;
            dst[dst_off..dst_off + row_len]
                .copy_from_slice(&BACKGROUND[src_off..src_off + row_len]);
        }
    }
}

/// Strip-local variant of [`blit_background_rows`] for a real DMA-window
/// renderer (rendering overhaul's literal Phase 5, Sections 5-6):
/// `display` here is a small window-sized buffer (e.g. a `StripBuffer`),
/// not a full-screen one, so its row 0 represents *screen* row
/// `window_y0`, not screen row 0. Copies `BACKGROUND`'s rows
/// `[window_y0, window_y0 + window_height)` (global/screen coordinates)
/// into `display`'s *local* rows `[0, window_height)`.
pub(super) fn blit_background_rows_windowed<D: RawPixelBytes>(
    display: &mut D,
    window_y0: i32,
    window_height: i32,
) {
    let dst_stride = display.width_px() * BYTES_PER_PX as usize;
    let row_len = DISPLAY_WIDTH as usize * BYTES_PER_PX as usize;
    let dst = display.as_mut_rgb565_bytes();

    let clip_y0 = window_y0.max(0);
    let clip_y1 = (window_y0 + window_height).min(DISPLAY_HEIGHT);
    if clip_y0 >= clip_y1 {
        return;
    }

    // Same single-contiguous-copy optimization as `blit_background_rows`
    // — see that fn's doc comment. `clip_y0 - window_y0` accounts for a
    // window clipped at the top (real strip calls never actually clip,
    // since `NUM_STRIPS * STRIP_HEIGHT == DISPLAY_HEIGHT` exactly, but
    // this keeps the fast path correct for any window shape anyway).
    if dst_stride == row_len {
        let src_off = (clip_y0 * ROW_STRIDE) as usize;
        let dst_off = (clip_y0 - window_y0) as usize * dst_stride;
        let len = (clip_y1 - clip_y0) as usize * row_len;
        dst[dst_off..dst_off + len].copy_from_slice(&BACKGROUND[src_off..src_off + len]);
    } else {
        for global_y in clip_y0..clip_y1 {
            let local_y = global_y - window_y0;
            let src_off = (global_y * ROW_STRIDE) as usize;
            let dst_off = local_y as usize * dst_stride;
            dst[dst_off..dst_off + row_len]
                .copy_from_slice(&BACKGROUND[src_off..src_off + row_len]);
        }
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

    pub fn item_count(&self) -> usize {
        self.item_count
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

#[cfg(test)]
mod blend_tables_tests {
    use super::*;

    /// Rendering overhaul Phase 8 continued: `BlendTables` replaces a
    /// per-pixel division-based blend with a precomputed lookup table,
    /// built once per bar instead of once per pixel. This must be
    /// exactly the same computation, not an approximation — sweep the
    /// *entire* RGB565 input domain (32×64×32 = 65,536 combinations,
    /// trivial on host) against the original naive per-channel formula,
    /// for both alpha values this codebase actually uses
    /// (`SEL_BAR_ALPHA_PCT`/`EDIT_BAR_ALPHA_PCT`) and both a black tint
    /// (every real caller today) and a non-black one (so this doesn't
    /// silently depend on tint being black).
    #[test]
    fn blend_tables_match_naive_per_pixel_division_exhaustively() {
        fn naive_blend(raw: u16, tint: Rgb565, alpha_pct: u32) -> u16 {
            let (tr, tg, tb) = (tint.r() as u32, tint.g() as u32, tint.b() as u32);
            let br = ((raw >> 11) & 0x1F) as u32;
            let bg = ((raw >> 5) & 0x3F) as u32;
            let bb = (raw & 0x1F) as u32;
            let nr = (br * (100 - alpha_pct) + tr * alpha_pct) / 100;
            let ng = (bg * (100 - alpha_pct) + tg * alpha_pct) / 100;
            let nb = (bb * (100 - alpha_pct) + tb * alpha_pct) / 100;
            ((nr as u16) << 11) | ((ng as u16) << 5) | nb as u16
        }

        // 45 mirrors `alt_settings_group::EDIT_BAR_ALPHA_PCT` — that
        // module depends on this one, not the other way around, so it's
        // hardcoded here rather than imported.
        for tint in [SEL_BAR_TINT, Rgb565::new(17, 40, 9)] {
            for alpha_pct in [SEL_BAR_ALPHA_PCT, 45, 0, 100] {
                let tables = BlendTables::build(tint, alpha_pct);
                for br in 0u16..32 {
                    for bg in 0u16..64 {
                        for bb in 0u16..32 {
                            let raw = (br << 11) | (bg << 5) | bb;
                            assert_eq!(
                                tables.blend_pixel(raw),
                                naive_blend(raw, tint, alpha_pct),
                                "mismatch at raw={raw:#06x} tint={tint:?} alpha={alpha_pct}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod render_static_command_pipeline_tests {
    use lcd_async::raw_framebuf::RawFrameBuf;

    use super::*;

    const FB_BYTES: usize = DISPLAY_WIDTH as usize * DISPLAY_HEIGHT as usize * 2;

    /// Phase 2's actual correctness proof: `render_static` (About's real
    /// render fn, now routing its title through
    /// `crate::ui::command_pipeline::render_via_commands`) must produce
    /// byte-identical output to drawing the same background+title
    /// directly on the framebuffer, the way every other still-unmigrated
    /// page continues to do. If this ever diverges, the command pipeline
    /// changed what pixels land on screen, not just how they get there.
    #[test]
    fn render_static_matches_direct_draw_pixel_for_pixel() {
        let mut direct_bytes = [0u8; FB_BYTES];
        {
            let mut fbuf = RawFrameBuf::<Rgb565, _>::new(
                &mut direct_bytes[..],
                DISPLAY_WIDTH as usize,
                DISPLAY_HEIGHT as usize,
            );
            blit_background_rows(&mut fbuf, 0, DISPLAY_HEIGHT);
            draw_title(&mut fbuf, "ABOUT");
        }

        let mut command_bytes = [0u8; FB_BYTES];
        {
            let mut fbuf = RawFrameBuf::<Rgb565, _>::new(
                &mut command_bytes[..],
                DISPLAY_WIDTH as usize,
                DISPLAY_HEIGHT as usize,
            );
            let mut glyph_cache = AltGlyphCache::new();
            render_static(&mut fbuf, &mut glyph_cache, "ABOUT");
        }

        assert!(
            direct_bytes.iter().eq(command_bytes.iter()),
            "command-pipeline About render must match the direct-draw path exactly"
        );
    }

    /// Rendering overhaul's literal Phase 5 (Sections 5-6): the real
    /// correctness proof for the About page's strip/DMA-window path —
    /// rendering it as 20 real 16px `StripBuffer` windows (the exact
    /// `STRIP_HEIGHT` the display task uses) and assembling them back
    /// together in screen order must reproduce `render_static`'s
    /// whole-screen output exactly, byte for byte. This is the
    /// `supren-render`-level `windowed_calls_stitched_together_...` test
    /// (synthetic shapes) applied to the real About page (real
    /// background image, real title text, real glyph cache) — if this
    /// ever diverges, a real strip renderer would show visibly wrong
    /// pixels for this page despite `render_static_matches_direct_draw_
    /// pixel_for_pixel` above still passing (that test only ever
    /// exercises the whole-screen, W=1 case).
    #[test]
    fn strip_windows_stitched_together_match_render_static_exactly() {
        const STRIP_HEIGHT: i32 = 16;
        const STRIP_BYTES: usize = DISPLAY_WIDTH as usize * STRIP_HEIGHT as usize * 2;

        let mut whole_bytes = [0u8; FB_BYTES];
        {
            let mut fbuf = RawFrameBuf::<Rgb565, _>::new(
                &mut whole_bytes[..],
                DISPLAY_WIDTH as usize,
                DISPLAY_HEIGHT as usize,
            );
            let mut glyph_cache = AltGlyphCache::new();
            render_static(&mut fbuf, &mut glyph_cache, "ABOUT");
        }

        let mut assembled = [0u8; FB_BYTES];
        let mut glyph_cache = AltGlyphCache::new();
        let stride = DISPLAY_WIDTH as usize * BYTES_PER_PX as usize;
        let mut window_y0 = 0;
        while window_y0 < DISPLAY_HEIGHT {
            let window_height = STRIP_HEIGHT.min(DISPLAY_HEIGHT - window_y0);
            let mut strip: supren_render::StripBuffer<
                { DISPLAY_WIDTH as usize },
                { STRIP_HEIGHT as usize },
                STRIP_BYTES,
            > = supren_render::StripBuffer::new();
            render_static_strip(
                &mut strip,
                &mut glyph_cache,
                "ABOUT",
                window_y0,
                window_height,
            );
            let byte_len = window_height as usize * stride;
            let dst_off = window_y0 as usize * stride;
            assembled[dst_off..dst_off + byte_len].copy_from_slice(&strip.as_bytes()[..byte_len]);
            window_y0 += STRIP_HEIGHT;
        }

        assert!(
            whole_bytes.iter().eq(assembled.iter()),
            "stitching 16px strip-window renders of the About page must reproduce \
             render_static's whole-screen output exactly"
        );
    }
}

#[cfg(test)]
mod render_list_command_pipeline_tests {
    use lcd_async::raw_framebuf::RawFrameBuf;

    use super::*;
    use crate::ui::command_pipeline::command_count_for;

    const FB_BYTES: usize = DISPLAY_WIDTH as usize * DISPLAY_HEIGHT as usize * 2;

    // Real GAMES labels (the longest list among the three `render_list`
    // callers, 12 items) — worst case for total ink-pixel count.
    const GAMES_LABELS: [&str; 12] = [
        "Tetris",
        "Snake",
        "2048",
        "Uncle Worm",
        "Block Dude",
        "Celeste",
        "Celeste 2",
        "Minesweeper",
        "Arduventure",
        "Ardynia",
        "Balmung",
        "Back",
    ];

    // Generous probe capacity — a host-only `Vec`, not a static.
    const PROBE_CAPACITY: usize = 4096;

    /// `render_list` now flushes one `render_via_commands` call *per
    /// label* (see its own doc comment for why), so the relevant bound
    /// isn't the whole page's total — it's the single largest label any
    /// caller ever passes. Two candidates measured here: the longest
    /// `FONT_LARGE` label ("Minesweeper"/"Arduventure", 11 chars, from
    /// `alt_games`) and the longest realistic `FONT_SMALL` line
    /// ("Profile: " + a full 16-byte profile name, from `alt_settings`).
    #[test]
    fn render_list_command_count_is_known_and_bounded() {
        let longest_large = command_count_for::<PROBE_CAPACITY>(|sink| {
            let style = MultiMonoTextStyle::new(FONT_LARGE, TEXT_COLOR);
            Text::with_alignment(
                "Minesweeper",
                Point::new(LEFT_X, 100),
                style,
                Alignment::Left,
            )
            .draw(sink)
            .ok();
        });
        let longest_small = command_count_for::<PROBE_CAPACITY>(|sink| {
            let style = MultiMonoTextStyle::new(FONT_SMALL, TEXT_COLOR);
            Text::with_alignment(
                "Profile: AAAAAAAAAAAAAAAA",
                Point::new(LEFT_X, 100),
                style,
                Alignment::Left,
            )
            .draw(sink)
            .ok();
        });
        let count = longest_large.max(longest_small);
        assert!(
            count <= RENDER_LIST_MAX_COMMANDS,
            "longest single render_list item produced {count} commands — re-measure and \
             update RENDER_LIST_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0, "must have drawn something");
    }

    /// Same correctness proof as `render_static`'s (Phase 2) — the
    /// migrated `render_list` must produce byte-identical output to the
    /// pre-migration direct-draw sequence (background, then the one
    /// selection bar, then title + every label's text, all drawn
    /// straight onto the real framebuffer-backed `DrawTarget`).
    #[test]
    fn render_list_matches_direct_draw_pixel_for_pixel() {
        let labels = GAMES_LABELS;
        let selected = 7usize;
        let position_scaled = selected as i32 * ANIM_SCALE;
        let bounce_position_scaled = position_scaled;

        let mut direct_bytes = [0u8; FB_BYTES];
        {
            let mut fbuf = RawFrameBuf::<Rgb565, _>::new(
                &mut direct_bytes[..],
                DISPLAY_WIDTH as usize,
                DISPLAY_HEIGHT as usize,
            );
            blit_background_rows(&mut fbuf, 0, DISPLAY_HEIGHT);
            draw_title(&mut fbuf, "GAMES");
            let selected_item_pos = selected as i32 * ANIM_SCALE;
            for (i, label) in labels.iter().enumerate() {
                let item_pos = i as i32 * ANIM_SCALE;
                let is_selected = item_pos == selected_item_pos;
                let font = if is_selected { FONT_LARGE } else { FONT_SMALL };
                let pos = if is_selected {
                    bounce_position_scaled
                } else {
                    position_scaled
                };
                let y = CENTER_Y
                    + ((item_pos - pos) as i64 * ROW_HEIGHT as i64 / ANIM_SCALE as i64) as i32;
                if is_selected {
                    draw_selection_bar(&mut fbuf, y, FONT_LARGE_BASELINE, FONT_LARGE_H);
                }
                let style = MultiMonoTextStyle::new(font, TEXT_COLOR);
                Text::with_alignment(label, Point::new(LEFT_X, y), style, Alignment::Left)
                    .draw(&mut fbuf)
                    .ok();
            }
        }

        let mut command_bytes = [0u8; FB_BYTES];
        {
            let mut fbuf = RawFrameBuf::<Rgb565, _>::new(
                &mut command_bytes[..],
                DISPLAY_WIDTH as usize,
                DISPLAY_HEIGHT as usize,
            );
            let mut glyph_cache = AltGlyphCache::new();
            render_list(
                &mut fbuf,
                &mut glyph_cache,
                "GAMES",
                &labels,
                position_scaled,
                bounce_position_scaled,
                selected,
                true,
            );
        }

        assert!(
            direct_bytes.iter().eq(command_bytes.iter()),
            "command-pipeline render_list output must match the direct-draw path exactly"
        );
    }
}
