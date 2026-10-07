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

use crate::time::InstantExt as _;
use embassy_time::Instant;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::text::Alignment;
use matrix_gui::prelude::*;
use multi_mono_font::ascii::{FONT_6X10, FONT_10X20};
use supren_no_panic::{no_panic, panic_unproven};

use crate::ui::display::{DISPLAY_HEIGHT, DISPLAY_WIDTH, RawPixelBytes};

/// Brighter than the rest of the UI's `TOKYO_FG` (a soft lavender-blue) —
/// over a busy photographic background, pure white reads much more
/// clearly than the muted theme foreground does over a flat panel color.
pub(super) const TEXT_COLOR: Rgb565 = rgb565!(0xFFFFFF);

/// Background artwork — swap this file for different art with no code
/// changes. Must stay exactly `DISPLAY_WIDTH * DISPLAY_HEIGHT * 2` bytes,
/// RGB565 big-endian, row-major (same format `ImageRawBE` expects
/// elsewhere in this codebase, e.g. `crates/games/src/blockdude/theme.rs`).
static BACKGROUND: &[u8] = include_bytes!("../../../../../../assets/menu_bg.raw");

pub(super) const FONT_SMALL: UiFont<'static> = &[&FONT_6X10];
pub(super) const FONT_LARGE: UiFont<'static> = &[&FONT_10X20];
pub(super) const FONT_LARGE_H: i32 = 20;
// Stable ids for the glyph cache (`supren_render::GlyphCache`'s key
// includes a caller-assigned font id, since this crate has no visibility
// into `multi_mono_font` font identity beyond the type itself). Every
// UI font gets one; `settings_group`'s own `FONT_MED` picks the
// next free id (2) rather than colliding with these.
pub(super) const FONT_SMALL_ID: u8 = 0;
pub(super) const FONT_LARGE_ID: u8 = 1;
/// Shared glyph bitmap cache for the three UI fonts (ids 0-2). Font
/// changes must pass the exhaustive cache/pixel-equivalence test.
pub type GlyphCache = supren_render::GlyphCache<3>;

/// Decodes every glyph of the three UI fonts, so drawing text never has to.
/// Call once before the first frame.
#[panic_unproven(reason = "decodes glyphs through embedded-graphics")]
pub fn warm_glyph_cache(cache: &mut GlyphCache) {
    use super::settings_group::{FONT_MED, FONT_MED_ID};
    cache.warm(FONT_SMALL_ID, FONT_SMALL);
    cache.warm(FONT_LARGE_ID, FONT_LARGE);
    cache.warm(FONT_MED_ID, FONT_MED);
}
// `FONT_10X20`'s fixed per-character advance — needed by
// `draw_monospace_via_commands` to place each character when a long
// `FONT_LARGE` string has to be split glyph-by-glyph (see that fn's doc
// comment).
pub(super) const FONT_LARGE_CHAR_W: i32 = 10;
// `FONT_6X10`'s fixed per-character advance — needed anywhere `FONT_SMALL`
// text is drawn through the glyph cache (`draw_str_cached` positions each
// character itself rather than relying on `Text`'s own layout).
pub(super) const FONT_SMALL_CHAR_W: i32 = 6;
// `FONT_10X20`'s `baseline` field: how far the glyph bounding box's top
// sits above the draw-point (the baseline, not the box top) — needed
// wherever selection/cursor highlights must align to actual glyph bounds.
pub(super) const FONT_LARGE_BASELINE: i32 = 15;

/// Plain "this row is selected" indicator, shared by every alt list page
/// (`render_list_strip`, `settings_group`, `profile_select` —
/// each has its own render loop for reasons specific to each page). A
/// subtle darkening translucent bar under the selected row — darkens
/// rather than brightens (a white wash read as too strong/glary) — with
/// text drawn on top afterward, same direction `settings_group`'s
/// heavier "now editing" bar darkens in, just at lower alpha.
pub(super) const SEL_BAR_TINT: Rgb565 = Rgb565::BLACK;
pub(super) const SEL_BAR_ALPHA_PCT: u32 = 22;

pub(super) const ROW_HEIGHT: i32 = 22;
pub(super) const CENTER_Y: i32 = DISPLAY_HEIGHT / 2;
pub(super) const LEFT_X: i32 = 14;
// The full glide duration. The font swap (large↔small) is instant the
// moment a transition starts; this is purely how long the list keeps
// easing into its resting position afterward — giving the scroll some
// weight instead of everything snapping together.
const TRANSITION_MS: u64 = 650;
const TRANSITION_US: u64 = TRANSITION_MS * 1000;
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

pub(crate) const TITLE_Y: i32 = 30;
// Covers TITLE_FONT's height (20px) plus a little breathing room. The title
// never moves, but it's still redrawn every frame because a tight per-item
// `occupied_band` can, for a long list, reach all the way up to row 0 and
// would otherwise paint over it without redrawing the text back on top.
pub(crate) const TITLE_MARGIN: i32 = 20;

/// Renders one window of a list page into a small strip buffer (rendering
/// overhaul's literal Phase 5 expansion). Same layout math as the former
/// full-frame `render_list` — same Y positions, same font choices, same
/// selection bar — just drawn via
/// `render_via_commands_windowed` and `draw_selection_bar_windowed` so each
/// call only rasterizes the pixels that fall within `[window_y0,
/// window_y0 + window_height)`. Items whose baseline ± `ITEM_MARGIN`
/// doesn't intersect the window are skipped entirely (cheap integer
/// check, same discipline as `render_static_strip`'s title check).
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub(super) fn render_list_strip<D>(
    display: &mut D,
    glyph_cache: &mut GlyphCache,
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
            font_id,
            label,
            Point::new(LEFT_X, y),
            char_w,
            TEXT_COLOR,
        );
    }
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

/// Draws a left-aligned, fixed-width (monospace) string one character at
/// a time, each through its own small `render_via_commands` call, rather
/// than one call for the whole string.
///
/// Why this exists: measuring `profile_select`'s selected-item line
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
#[no_panic]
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

/// Direct-to-buffer title draw for strip rendering — same text placement
/// as [`draw_title_cached`], just rasterized via [`supren_render::draw_str_cached_direct`]
/// instead of through a `CommandSink`.
#[no_panic]
pub(super) fn draw_title_direct<D: RawPixelBytes>(
    display: &mut D,
    cache: &mut GlyphCache,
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
#[no_panic]
pub(super) fn draw_monospace_via_commands_windowed<D>(
    display: &mut D,
    cache: &mut GlyphCache,
    font_id: u8,
    text: &str,
    anchor: Point,
    char_w: i32,
    alignment: Alignment,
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
/// motion would) — matching the per-item bounce position the render functions use.
#[no_panic]
pub(crate) fn occupied_band(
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
    #[no_panic]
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
    #[no_panic]
    fn blend_pixel(&self, raw: u16) -> u16 {
        let br = ((raw >> 11) & 0x1F) as usize;
        let bg = ((raw >> 5) & 0x3F) as usize;
        let bb = (raw & 0x1F) as usize;
        ((self.r[br] as u16) << 11) | ((self.g[bg] as u16) << 5) | self.b[bb] as u16
    }
}

/// Strip-local translucent-bar draw for a real DMA-window
/// renderer (rendering overhaul's literal Phase 5): `display` here is a
/// small window-sized buffer (e.g. a `StripBuffer`), not a full-screen one,
/// so its row 0 represents *screen* row `window_y0`. The bar's `y0`/`y1`
/// are still in global (screen) coordinates — this function clips them to
/// the current window and remaps to local rows before blending.
#[no_panic]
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
    let clamped_y0 = y0.max(window_y0).min(win_y1);
    let clamped_y1 = y1.max(window_y0).min(win_y1);
    if clamped_y0 >= clamped_y1 {
        return;
    }
    let stride = display.width_px() * BYTES_PER_PX as usize;
    let tables = BlendTables::build(tint, alpha_pct);
    let buf = display.as_mut_rgb565_bytes();
    let row_len = DISPLAY_WIDTH as usize * BYTES_PER_PX as usize;
    for y in clamped_y0..clamped_y1 {
        let row_off = (y - window_y0) as usize * stride;
        let Some(row) = buf.get_mut(row_off..row_off + row_len) else {
            return;
        };
        for pixel in row.as_chunks_mut::<{ BYTES_PER_PX as usize }>().0 {
            *pixel = tables.blend_pixel(u16::from_be_bytes(*pixel)).to_be_bytes();
        }
    }
}

/// Strip-local selection-bar draw — same bar appearance as the non-windowed
/// version, just remapped to a window-local buffer via [`draw_translucent_bar_windowed`].
#[no_panic]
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
    let dst_stride = display.width_px() * BYTES_PER_PX as usize;
    let row_len = DISPLAY_WIDTH as usize * BYTES_PER_PX as usize;
    let dst = display.as_mut_rgb565_bytes();

    let clip_y0 = window_y0.max(0);
    let clip_y1 = (window_y0 + window_height).min(DISPLAY_HEIGHT);
    if clip_y0 >= clip_y1 {
        return;
    }

    // Same contiguous-run optimization as the non-windowed blit: source and
    // destination rows are adjacent with no gaps, so the whole `[clip_y0,
    // clip_y1)` band is one `copy_from_slice` instead of one per row.
    // `clip_y0 - window_y0` accounts for a window clipped at the top
    // (real strip calls never actually clip, but this keeps the fast
    // path correct for any window shape).
    if dst_stride == row_len {
        let src_off = (clip_y0 * ROW_STRIDE) as usize;
        let dst_off = (clip_y0 - window_y0) as usize * dst_stride;
        let len = (clip_y1 - clip_y0) as usize * row_len;
        if let (Some(dst), Some(src)) = (
            dst.get_mut(dst_off..dst_off + len),
            BACKGROUND.get(src_off..src_off + len),
        ) {
            dst.copy_from_slice(src);
        }
    } else {
        for global_y in clip_y0..clip_y1 {
            let local_y = global_y - window_y0;
            let src_off = (global_y * ROW_STRIDE) as usize;
            let dst_off = local_y as usize * dst_stride;
            if let (Some(dst), Some(src)) = (
                dst.get_mut(dst_off..dst_off + row_len),
                BACKGROUND.get(src_off..src_off + row_len),
            ) {
                dst.copy_from_slice(src);
            }
        }
    }
}

/// Selection + animation state shared by every UI page with an item
/// list. `selected` (and so which item is `FONT_LARGE`) updates the instant
/// a transition starts; the animated position this drives separately scrolls
/// smoothly (in `ANIM_SCALE`-fixed-point item units, via matrix-gui's `Anim`)
/// from the old selection to the new one over `TRANSITION_MS`.
///
/// `item_count` is set at construction rather than baked in as a
/// constant — the same type serves the menu (6 items), settings (4), and
/// games (11) lists. Only one of these pages is ever active at once, so
/// `UiRenderer` keeps a single shared instance, reset (`new`) on fresh
/// entry to whichever page is next.
pub struct MenuAnim {
    selected: usize,
    item_count: usize,
    anim: Anim,
    anim_start: Instant,
    animating: bool,
}

impl MenuAnim {
    #[no_panic]
    pub fn new(item_count: usize) -> Self {
        Self::new_at(item_count, 0)
    }

    #[no_panic]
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

    #[no_panic]
    pub fn selected(&self) -> usize {
        self.selected
    }

    #[no_panic]
    pub fn item_count(&self) -> usize {
        self.item_count
    }

    #[no_panic]
    pub fn focus_next(&mut self) {
        // Wrap by comparison; no division.
        let next = self.selected + 1;
        let new_selected = if next >= self.item_count { 0 } else { next };
        self.start_transition(new_selected);
    }

    #[no_panic]
    pub fn focus_prev(&mut self) {
        let new_selected = if self.selected == 0 {
            self.item_count.saturating_sub(1)
        } else {
            self.selected - 1
        };
        self.start_transition(new_selected);
    }

    /// Resumes from wherever the current animation actually is (not its
    /// old target) so rapid repeated presses re-target smoothly instead
    /// of jumping back to a stale start point.
    #[no_panic]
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

    #[no_panic]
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
    #[no_panic]
    pub fn positions_scaled(&mut self) -> (i32, i32) {
        if !self.animating {
            let p = self.selected as i32 * ANIM_SCALE;
            return (p, p);
        }

        let elapsed_us = Instant::now()
            .wrapping_duration_since(self.anim_start)
            .as_micros();

        if elapsed_us >= TRANSITION_US {
            self.animating = false;
            return (self.anim.end_value, self.anim.end_value);
        }

        // Below TRANSITION_US, so `elapsed_us * ANIM_SCALE` fits in u32.
        let progress = (elapsed_us as u32 * ANIM_SCALE as u32 / TRANSITION_US as u32) as i32;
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
#[no_panic]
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

#[no_panic]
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
mod menu_anim_tests {
    use super::*;

    #[test]
    fn ease_out_quad_boundaries() {
        assert_eq!(ease_out_quad(0), 0);
        assert_eq!(ease_out_quad(ANIM_SCALE), ANIM_SCALE);
    }

    #[test]
    fn ease_out_quad_is_monotone_and_in_range() {
        let mut prev = 0i32;
        for t in 0..=ANIM_SCALE {
            let v = ease_out_quad(t);
            assert!(
                (0..=ANIM_SCALE).contains(&v),
                "ease_out_quad({t}) = {v} out of [0, {ANIM_SCALE}]"
            );
            assert!(
                v >= prev,
                "ease_out_quad not monotone at t={t}: {v} < {prev}"
            );
            prev = v;
        }
    }

    #[test]
    fn ease_bounce_boundaries() {
        assert_eq!(ease_bounce(0), 0);
        assert_eq!(ease_bounce(ANIM_SCALE), ANIM_SCALE);
    }

    #[test]
    fn ease_bounce_stays_within_overshoot_bounds() {
        let max = ANIM_SCALE + BOUNCE_PEAK_OVERSHOOT;
        for t in 0..=ANIM_SCALE {
            let v = ease_bounce(t);
            assert!(
                v >= 0 && v <= max,
                "ease_bounce({t}) = {v} outside [0, {max}]"
            );
        }
    }

    #[test]
    fn menu_anim_initial_state_is_settled_at_zero() {
        let mut anim = MenuAnim::new(5);
        assert_eq!(anim.selected(), 0);
        assert!(!anim.is_animating());
        let (flat, bounce) = anim.positions_scaled();
        assert_eq!(flat, 0);
        assert_eq!(bounce, 0);
    }

    #[test]
    fn menu_anim_new_at_is_settled_at_position() {
        let mut anim = MenuAnim::new_at(5, 3);
        assert_eq!(anim.selected(), 3);
        assert!(!anim.is_animating());
        let (flat, bounce) = anim.positions_scaled();
        let expected = 3 * ANIM_SCALE;
        assert_eq!(flat, expected);
        assert_eq!(bounce, expected);
    }

    #[test]
    fn focus_next_advances_selection_and_starts_animation() {
        let mut anim = MenuAnim::new_at(5, 2);
        anim.focus_next();
        assert_eq!(anim.selected(), 3);
        assert!(anim.is_animating());
    }

    #[test]
    fn focus_prev_retreats_selection_and_starts_animation() {
        let mut anim = MenuAnim::new_at(5, 2);
        anim.focus_prev();
        assert_eq!(anim.selected(), 1);
        assert!(anim.is_animating());
    }

    #[test]
    fn focus_next_wraps_at_last_item() {
        let mut anim = MenuAnim::new_at(4, 3);
        anim.focus_next();
        assert_eq!(anim.selected(), 0);
    }

    #[test]
    fn focus_prev_wraps_at_first_item() {
        let mut anim = MenuAnim::new(4); // starts at 0
        anim.focus_prev();
        assert_eq!(anim.selected(), 3);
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

        // 45 mirrors `settings_group::EDIT_BAR_ALPHA_PCT` — that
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

    #[test]
    fn render_via_commands_writes_into_an_existing_raw_byte_target() {
        use crate::ui::display::RawPixelBytes;
        use embedded_graphics::geometry::{Point, Size};
        use embedded_graphics::pixelcolor::Rgb565;
        use embedded_graphics::prelude::*;
        use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};
        use supren_render::render_via_commands;

        struct FakeFramebuf {
            bytes: [u8; 4 * 4 * 2],
            width: usize,
        }
        impl RawPixelBytes for FakeFramebuf {
            fn as_mut_rgb565_bytes(&mut self) -> &mut [u8] {
                &mut self.bytes
            }
            fn width_px(&self) -> usize {
                self.width
            }
        }

        let mut fb = FakeFramebuf {
            bytes: [0u8; 4 * 4 * 2],
            width: 4,
        };
        render_via_commands::<_, 8>(&mut fb, 4, 4, |sink| {
            Rectangle::new(Point::new(1, 1), Size::new(2, 2))
                .into_styled(PrimitiveStyle::with_fill(Rgb565::new(31, 0, 0)))
                .draw(sink)
                .unwrap();
        });
        let stride = 4 * 2;
        let off = stride + 2;
        let px = u16::from_be_bytes([fb.bytes[off], fb.bytes[off + 1]]);
        assert_eq!(
            px,
            (31u16) << 11,
            "the fill must have reached the raw bytes"
        );
    }
}

#[cfg(test)]
mod glyph_capacity_tests {
    use super::*;
    use embedded_graphics::text::Text;
    use multi_mono_font::MultiMonoTextStyle;
    use supren_render::CommandSink;

    #[test]
    fn every_ui_glyph_fits_cache_and_matches_uncached_pixels() {
        for (font_id, font) in [
            FONT_SMALL,
            FONT_LARGE,
            super::super::settings_group::FONT_MED,
        ]
        .into_iter()
        .enumerate()
        {
            let mut peak = 0;
            for ch in font[0].glyph_mapping.chars().chain(['é', '界', '🦀']) {
                let mut bytes = [0; 4];
                let text = ch.encode_utf8(&mut bytes);
                let origin = Point::new(32, 32);
                let mut reference = CommandSink::<512>::new(64, 64);
                Text::with_alignment(
                    text,
                    origin,
                    MultiMonoTextStyle::new(font, TEXT_COLOR),
                    Alignment::Left,
                )
                .draw(&mut reference)
                .unwrap();
                assert_eq!(reference.dropped(), 0);
                peak = peak.max(reference.commands.len());
                let mut cache = GlyphCache::new();
                // Verify both cache miss and hit retain every ink pixel.
                for _ in 0..2 {
                    let mut cached = CommandSink::<512>::new(64, 64);
                    supren_render::draw_str_cached(
                        &mut cached,
                        &mut cache,
                        font,
                        font_id as u8,
                        text,
                        origin,
                        font[0].character_size.width as i32,
                        TEXT_COLOR,
                    );
                    assert_eq!(
                        cache.is_cached(font_id as u8, ch),
                        ch.is_ascii_graphic() || ch == ' ',
                        "printable ASCII glyph {ch:?} in font {font_id} must be cached"
                    );
                    assert_eq!(cached.dropped(), 0);
                    assert_eq!(
                        cached.commands, reference.commands,
                        "glyph {ch:?} font {font_id}"
                    );
                }
            }
            assert!(peak > 0, "font {font_id} must contain visible glyphs");
        }
    }
}
