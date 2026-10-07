/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A glyph *ink-coverage* cache — see `rendering_overhaul_design.md`
//! Section 22.1, adapted after actually building it (this module doc
//! records the adaptation, not just the original idea).
//!
//! Section 22.1 originally imagined caching a glyph's *rendered RGB565
//! pixels*, the same shape as [`crate::cache::PatchCache`]'s sprite/tile
//! patches. That doesn't work here: the alt UI's every page draws text
//! over a full-screen photographic background (`ui::pages::common::BACKGROUND`),
//! and `multi_mono_font`'s glyph rendering only ever draws *ink* pixels —
//! background pixels are left untouched (see
//! `MultiMonoFontDrawTarget::fill_contiguous`, which filters to
//! `color.is_on()` pixels only when no background color is set, which is
//! how every caller in this codebase constructs its text style). A row's
//! background varies by both X (busy photo) and Y (the row moves during
//! the scroll/selection animation), so a cached *fully rendered* glyph
//! patch would either bake in stale background from a previous position,
//! or require per-pixel alpha blending `DrawCommand::Blit` was never
//! designed for (it's an opaque row-major replace, Section 7).
//!
//! What's actually expensive and genuinely cacheable is figuring out
//! *which pixels within a glyph's cell are ink* — `multi_mono_font`
//! glyphs are run-length-encoded bitmaps (`glyph_reader.rs`'s
//! `GlyphReader`, doing real per-frame bit-level RLE decoding), decoded
//! from scratch on every single draw regardless of whether that exact
//! glyph was just decoded last frame. This cache stores the *coverage* —
//! each glyph's ink as row bitmasks relative to its baseline anchor —
//! indexed by `(font_id, char)`, with no color and no background at all:
//! color is applied uniformly at draw time, and background is never
//! touched (only ink pixels are written, same as the uncached path).
//!
//! It holds every printable ASCII glyph of every font (no eviction). An
//! earlier 32-slot round-robin version thrashed: the nav menu alone needs
//! 64 glyphs per frame while scrolling, so nearly every lookup missed and
//! paid the ~53 µs RLE decode.

use embedded_graphics::Drawable;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::Point;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::text::{Alignment, Text};
use multi_mono_font::{MultiMonoFontList, MultiMonoTextStyle};

use crate::command::DrawCommand;
use crate::draw_target::CommandSink;

/// The reference anchor a glyph is rendered at to capture its ink
/// offsets — chosen with enough clearance that no real font's ascent,
/// descent, or left bearing pushes an ink pixel negative (every font
/// actually used in this codebase is well under 32px in any direction).
const REF_ORIGIN: Point = Point::new(32, 32);
/// Scratch canvas size for the one-glyph decode — unrelated to the real
/// screen, just large enough to safely contain one glyph cell around
/// `REF_ORIGIN` with margin.
const SCRATCH_SIZE: u32 = 64;

/// Printable ASCII (`' '..='~'`): the characters the cache stores.
const FIRST_CHAR: u32 = 0x20;
const CHAR_COUNT: usize = 95;
/// Measured ink coverage for UI's 6x10, 9x15 and 10x20 fonts, excluding
/// empty cell margins. Larger glyphs retain uncached rendering fallback.
const MAX_ROWS: usize = 15;
const MAX_COLS: usize = 9;
const BITMAP_BYTES: usize = (MAX_ROWS * MAX_COLS).div_ceil(8);
/// Ink pixels one glyph decode may capture. Exhaustive tests over the UI
/// fonts measure a maximum of 68 ('M', 10x20).
const MAX_INK: usize = 72;

#[derive(Clone, Copy, PartialEq)]
enum GlyphState {
    Empty,
    Ready,
    /// Too big for the bitmap; decoded again on every draw.
    Uncacheable,
}

/// One glyph's ink as packed bits: bit `r * MAX_COLS + b` is ink at
/// `(origin.x + left + b, origin.y + top + r)`, relative to the glyph's
/// baseline-anchored draw origin.
#[derive(Clone, Copy)]
struct Glyph {
    state: GlyphState,
    left: i8,
    top: i8,
    bitmap: [u8; BITMAP_BYTES],
}

impl Glyph {
    const EMPTY: Self = Self {
        state: GlyphState::Empty,
        left: 0,
        top: 0,
        bitmap: [0; BITMAP_BYTES],
    };

    #[inline]
    fn row(&self, row: usize) -> u16 {
        let bit = row * MAX_COLS;
        let byte = |index: usize| self.bitmap.get(index).copied().map_or(0, u16::from);
        let bytes = byte(bit / 8) | (byte(bit / 8 + 1) << 8);
        (bytes >> (bit % 8)) & ((1 << MAX_COLS) - 1)
    }

    fn from_offsets(offsets: &[(i8, i8)]) -> Self {
        let mut glyph = Self::EMPTY;
        glyph.state = GlyphState::Ready;
        let Some(left) = offsets.iter().map(|o| o.0).min() else {
            return glyph;
        };
        let top = offsets.iter().map(|o| o.1).min().unwrap_or(0);
        glyph.left = left;
        glyph.top = top;
        for &(dx, dy) in offsets {
            let (col, row) = (i32::from(dx - left), (dy - top) as usize);
            if col >= MAX_COLS as i32 || row >= MAX_ROWS {
                glyph.state = GlyphState::Uncacheable;
                return glyph;
            }
            let bit = row * MAX_COLS + col as usize;
            glyph.bitmap[bit / 8] |= 1 << (bit % 8);
        }
        glyph
    }
}

/// Decoded glyph bitmaps for `FONTS` fonts, indexed directly by
/// `(font_id, char)`. Every printable ASCII glyph of every font fits, so
/// nothing is ever evicted: each glyph is decoded once, on first use.
/// Characters outside printable ASCII, font ids `>= FONTS`, and glyphs
/// too big for the bitmap are decoded on every draw instead.
pub struct GlyphCache<const FONTS: usize> {
    glyphs: [[Glyph; CHAR_COUNT]; FONTS],
}

impl<const FONTS: usize> GlyphCache<FONTS> {
    pub const fn new() -> Self {
        Self {
            glyphs: [[Glyph::EMPTY; CHAR_COUNT]; FONTS],
        }
    }

    /// Returns the glyph's bitmap, decoding it on first use, or `None` if
    /// it can't be cached.
    fn glyph(&mut self, font: MultiMonoFontList<'static>, font_id: u8, ch: char) -> Option<&Glyph> {
        let index = (ch as u32).checked_sub(FIRST_CHAR)? as usize;
        let slot = self.glyphs.get_mut(usize::from(font_id))?.get_mut(index)?;
        if slot.state == GlyphState::Empty {
            *slot = match glyph_ink_offsets::<MAX_INK, MAX_INK>(font, ch) {
                Some(offsets) => Glyph::from_offsets(&offsets),
                None => Glyph {
                    state: GlyphState::Uncacheable,
                    ..Glyph::EMPTY
                },
            };
        }
        (slot.state == GlyphState::Ready).then_some(&*slot)
    }

    /// Decodes every printable ASCII glyph of `font` under `font_id`, so
    /// [`draw_str_cached_direct`] never has to decode while drawing. Call once
    /// per font at startup.
    pub fn warm(&mut self, font_id: u8, font: MultiMonoFontList<'static>) {
        for code in FIRST_CHAR..FIRST_CHAR + CHAR_COUNT as u32 {
            if let Some(ch) = char::from_u32(code) {
                let _ = self.glyph(font, font_id, ch);
            }
        }
    }

    /// The decoded bitmap for `(font_id, ch)`, without decoding on a miss.
    #[inline]
    fn ready(&self, font_id: u8, ch: char) -> Option<&Glyph> {
        let index = (ch as u32).checked_sub(FIRST_CHAR)? as usize;
        let glyph = self.glyphs.get(usize::from(font_id))?.get(index)?;
        (glyph.state == GlyphState::Ready).then_some(glyph)
    }

    /// Whether `(font_id, ch)` has a decoded bitmap.
    pub fn is_cached(&self, font_id: u8, ch: char) -> bool {
        let Some(index) = (ch as u32).checked_sub(FIRST_CHAR) else {
            return false;
        };
        self.glyphs
            .get(usize::from(font_id))
            .and_then(|font| font.get(index as usize))
            .is_some_and(|glyph| glyph.state == GlyphState::Ready)
    }
}

impl<const FONTS: usize> Default for GlyphCache<FONTS> {
    fn default() -> Self {
        Self::new()
    }
}

/// Renders one glyph via the real `multi_mono_font` machinery into a
/// scratch, throwaway `CommandSink` anchored at [`REF_ORIGIN`], then
/// collects the resulting ink pixels' offsets from that anchor. This is
/// the actual RLE-decode cost this cache exists to avoid paying more
/// than once per distinct `(font, char)` — called only on a cache miss.
///
/// `N` bounds the scratch sink's capacity; must hold at least one
/// glyph's worst-case ink pixel count (a transient stack cost, cheap to
/// size generously — unrelated to any real per-frame `CommandSink`).
/// Returns `None` if the glyph produced more ink pixels than `N` (should
/// not happen for any real printable glyph at the font sizes this
/// codebase uses) or more than `MAX_OUT` offsets fit in the caller's
/// output buffer.
fn glyph_ink_offsets<const N: usize, const MAX_OUT: usize>(
    font: MultiMonoFontList<'static>,
    ch: char,
) -> Option<heapless::Vec<(i8, i8), MAX_OUT>> {
    let mut scratch: CommandSink<'_, N> = CommandSink::new(SCRATCH_SIZE, SCRATCH_SIZE);
    let mut buf = [0u8; 4];
    let s = ch.encode_utf8(&mut buf);
    let style = MultiMonoTextStyle::new(font, Rgb565::new(31, 63, 31));
    Text::with_alignment(s, REF_ORIGIN, style, Alignment::Left)
        .draw(&mut scratch)
        .ok();

    if scratch.dropped() > 0 {
        return None;
    }

    let mut offsets = heapless::Vec::new();
    for cmd in &scratch.commands {
        let DrawCommand::Pixel { x, y, .. } = *cmd else {
            // `Text`/`MultiMonoFontDrawTarget` only ever produce `Pixel`
            // commands with no background color set (this cache's whole
            // premise) — see this module's doc comment.
            continue;
        };
        let dx = (x as i32 - REF_ORIGIN.x) as i8;
        let dy = (y as i32 - REF_ORIGIN.y) as i8;
        if offsets.push((dx, dy)).is_err() {
            return None;
        }
    }
    Some(offsets)
}

/// Draws `text` (a fixed-advance, monospace string) into `sink`, one
/// glyph at a time, using `cache` to skip the font's RLE decode —
/// pixel-for-pixel identical to drawing the same string directly via
/// `Text::with_alignment`. `start` is the *already alignment-resolved*
/// baseline position of the first character (callers resolve
/// Center/Right themselves); this fn only draws left-to-right.
///
/// Uncacheable glyphs fall back to drawing that one character directly via
/// `Text::with_alignment`, so they are never dropped.
#[allow(clippy::too_many_arguments)]
pub fn draw_str_cached<D: DrawTarget<Color = Rgb565>, const FONTS: usize>(
    sink: &mut D,
    cache: &mut GlyphCache<FONTS>,
    font: MultiMonoFontList<'static>,
    font_id: u8,
    text: &str,
    start: Point,
    char_w: i32,
    color: Rgb565,
) {
    for (i, ch) in text.chars().enumerate() {
        let origin = Point::new(start.x + i as i32 * char_w, start.y);
        if let Some(glyph) = cache.glyph(font, font_id, ch) {
            for r in 0..MAX_ROWS {
                let mask = glyph.row(r);
                let y = origin.y + i32::from(glyph.top) + r as i32;
                let mut bits = mask;
                while bits != 0 {
                    let x = origin.x + i32::from(glyph.left) + bits.trailing_zeros() as i32;
                    bits &= bits - 1;
                    let _ = sink.draw_iter(core::iter::once(embedded_graphics::Pixel(
                        Point::new(x, y),
                        color,
                    )));
                }
            }
            continue;
        }
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        let style = MultiMonoTextStyle::new(font, color);
        Text::with_alignment(s, origin, style, Alignment::Left)
            .draw(sink)
            .ok();
    }
}

/// Draws `text` directly into a [`RawPixelBytes`] buffer, bypassing the
/// `CommandSink`/`render_strip` pipeline entirely. Each glyph's cached
/// bitmap rows that fall inside the window are written straight to the
/// buffer, visiting only ink bits.
///
/// For full-frame rendering, pass `window_y0 = 0` and
/// `window_height = screen_height`. For strip rendering, pass the
/// strip's own window parameters.
///
/// Reads only glyphs already decoded by [`GlyphCache::warm`], so it cannot
/// panic. A character with no decoded glyph (outside printable ASCII, or its
/// font was not warmed) draws as `?`, as the fonts' own fallback does, or not
/// at all if `?` is missing too.
// Called from ~20 sites across every UI page (main_menu, settings_group,
// profile_select, raw_inputs, music, common, stick_inputs), almost all
// sharing the same StripBuffer/FONTS monomorphization — without a real
// call boundary this body inlines into each of those call sites, same
// reasoning as GamesHost::draw_raw's own #[inline(never)]. See
// docs/stack-budget.md.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub fn draw_str_cached_direct<D, const FONTS: usize>(
    display: &mut D,
    window_y0: i32,
    window_height: i32,
    cache: &GlyphCache<FONTS>,
    font_id: u8,
    text: &str,
    start: Point,
    char_w: i32,
    color: Rgb565,
) where
    D: crate::raw_pixels::RawPixelBytes,
{
    let color_bytes = crate::strip::rgb565_bytes(color);
    let strip_width = display.width_px() as i32;
    let stride_bytes = strip_width as usize * 2;
    let buf = display.as_mut_rgb565_bytes();
    let window_y1 = window_y0 + window_height;
    let mut put = |px: i32, py: i32| {
        if px < 0 || px >= strip_width || py < window_y0 || py >= window_y1 {
            return;
        }
        let off = (py - window_y0) as usize * stride_bytes + px as usize * 2;
        if let Some(dst) = buf.get_mut(off..off + 2) {
            dst.copy_from_slice(&color_bytes);
        }
    };

    for (i, ch) in text.chars().enumerate() {
        let origin_x = start.x + i as i32 * char_w;
        let origin_y = start.y;

        let Some(glyph) = cache
            .ready(font_id, ch)
            .or_else(|| cache.ready(font_id, '?'))
        else {
            continue;
        };

        // Only the glyph rows inside this window.
        let top = origin_y + i32::from(glyph.top);
        let r0 = (window_y0 - top).clamp(0, MAX_ROWS as i32) as usize;
        let r1 = (window_y1 - top).clamp(0, MAX_ROWS as i32) as usize;
        let left = origin_x + i32::from(glyph.left);
        for r in r0..r1.max(r0) {
            let mut bits = glyph.row(r);
            while bits != 0 {
                put(left + bits.trailing_zeros() as i32, top + r as i32);
                bits &= bits - 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use embedded_graphics::pixelcolor::RgbColor;
    use multi_mono_font::ascii::{FONT_6X10, FONT_9X15, FONT_10X20};

    use super::*;

    const FONT_SMALL: MultiMonoFontList<'static> = &[&FONT_6X10];
    const FONT_LARGE: MultiMonoFontList<'static> = &[&FONT_10X20];

    #[test]
    fn every_printable_ui_glyph_keeps_exact_coverage_in_packed_bitmap() {
        let (mut width, mut height) = (0, 0);
        for font in [FONT_SMALL, &[&FONT_9X15], FONT_LARGE] {
            for code in FIRST_CHAR..FIRST_CHAR + CHAR_COUNT as u32 {
                let ch = char::from_u32(code).unwrap();
                let offsets = glyph_ink_offsets::<MAX_INK, MAX_INK>(font, ch).unwrap();
                let glyph = Glyph::from_offsets(&offsets);
                if !offsets.is_empty() {
                    width = width.max(offsets.iter().map(|o| o.0).max().unwrap() - glyph.left + 1);
                    height = height.max(offsets.iter().map(|o| o.1).max().unwrap() - glyph.top + 1);
                }
                assert!(glyph.state == GlyphState::Ready, "uncached {ch:?}");
                for row in 0..MAX_ROWS {
                    for col in 0..MAX_COLS {
                        let expected =
                            offsets.contains(&(glyph.left + col as i8, glyph.top + row as i8));
                        assert_eq!(
                            glyph.row(row) & (1 << col) != 0,
                            expected,
                            "glyph {ch:?} row {row} col {col}"
                        );
                    }
                }
            }
        }
        assert_eq!((width as usize, height as usize), (MAX_COLS, MAX_ROWS));
    }

    #[test]
    fn glyphs_decode_once_per_font_and_skip_non_ascii() {
        let mut cache: GlyphCache<2> = GlyphCache::new();
        assert!(!cache.is_cached(0, 'A'));
        assert!(cache.glyph(FONT_SMALL, 0, 'A').is_some());
        assert!(cache.is_cached(0, 'A'));
        assert!(!cache.is_cached(1, 'A'), "font ids are separate");
        assert!(cache.glyph(FONT_SMALL, 0, 'é').is_none());
        assert!(
            cache.glyph(FONT_SMALL, 2, 'A').is_none(),
            "font id out of range"
        );
    }

    /// The real correctness proof: drawing through the cache (miss then
    /// hit) must produce byte-identical output to drawing the same
    /// string directly via `Text::with_alignment`, for a representative
    /// mix of letters/digits/punctuation across both fonts actually used
    /// by the alt UI.
    #[test]
    fn cached_draw_matches_direct_draw_pixel_for_pixel() {
        const CANVAS: u32 = 128;

        for font in [FONT_SMALL, FONT_LARGE] {
            for text in ["HELLO", "abc123", "M:9/9  F:0", "< 42 >"] {
                let color = Rgb565::new(31, 63, 31);
                let start = Point::new(10, 60);
                let char_w = 10;

                let mut direct: CommandSink<'_, 4096> = CommandSink::new(CANVAS, CANVAS);
                let style = MultiMonoTextStyle::new(font, color);
                for (i, ch) in text.chars().enumerate() {
                    let mut buf = [0u8; 4];
                    let s = ch.encode_utf8(&mut buf);
                    let origin = Point::new(start.x + i as i32 * char_w, start.y);
                    Text::with_alignment(s, origin, style, Alignment::Left)
                        .draw(&mut direct)
                        .ok();
                }

                // Fresh cache each string so both a cold miss (first
                // string) and a warm hit (repeats, e.g. shared letters
                // across strings within the same font) get exercised
                // across the full test — but compare within one string's
                // own draw so the assertion stays meaningful per-case.
                let mut cache: GlyphCache<1> = GlyphCache::new();
                let mut cached: CommandSink<'_, 4096> = CommandSink::new(CANVAS, CANVAS);
                draw_str_cached(&mut cached, &mut cache, font, 0, text, start, char_w, color);
                // Draw again (now all cache hits) into a second sink —
                // must still match the direct path exactly.
                let mut cached_again: CommandSink<'_, 4096> = CommandSink::new(CANVAS, CANVAS);
                draw_str_cached(
                    &mut cached_again,
                    &mut cache,
                    font,
                    0,
                    text,
                    start,
                    char_w,
                    color,
                );

                let mut direct_bytes = [0u16; (CANVAS * CANVAS) as usize];
                let mut cached_bytes = [0u16; (CANVAS * CANVAS) as usize];
                let mut cached_again_bytes = [0u16; (CANVAS * CANVAS) as usize];
                for cmd in &direct.commands {
                    if let DrawCommand::Pixel { x, y, color } = *cmd {
                        direct_bytes[(y as u32 * CANVAS + x as u32) as usize] =
                            ((color.r() as u16) << 11)
                                | ((color.g() as u16) << 5)
                                | color.b() as u16;
                    }
                }
                for cmd in &cached.commands {
                    if let DrawCommand::Pixel { x, y, color } = *cmd {
                        cached_bytes[(y as u32 * CANVAS + x as u32) as usize] =
                            ((color.r() as u16) << 11)
                                | ((color.g() as u16) << 5)
                                | color.b() as u16;
                    }
                }
                for cmd in &cached_again.commands {
                    if let DrawCommand::Pixel { x, y, color } = *cmd {
                        cached_again_bytes[(y as u32 * CANVAS + x as u32) as usize] =
                            ((color.r() as u16) << 11)
                                | ((color.g() as u16) << 5)
                                | color.b() as u16;
                    }
                }

                assert_eq!(
                    direct_bytes, cached_bytes,
                    "cold-cache draw of {text:?} must match direct draw"
                );
                assert_eq!(
                    direct_bytes, cached_again_bytes,
                    "warm-cache draw of {text:?} must match direct draw"
                );
            }
        }
    }

    /// `draw_str_cached_direct` must produce the same output whether
    /// drawn once into a full-height buffer or via several narrow strip
    /// windows stitched back together — same "stitch windows, compare to
    /// one full-height render" pattern as `pipeline::tests::
    /// windowed_calls_stitched_together_match_one_full_height_call`.
    /// `FONT_LARGE` (10x20) into an 8px strip height guarantees most
    /// strips straddle the text, exercising the per-pixel window-clip
    /// check on real glyph shapes.
    #[test]
    fn strip_windowed_direct_draw_matches_full_height_direct_draw() {
        use crate::raw_pixels::RawPixelBytes;
        use crate::strip_buffer::StripBuffer;

        const CANVAS_W: usize = 64;
        const FULL_H: usize = 40;
        const STRIP_H: usize = 8;
        const NUM_STRIPS: usize = FULL_H / STRIP_H;

        for font in [FONT_SMALL, FONT_LARGE] {
            for text in ["HELLO", "abc123", "M:9/9"] {
                let color = Rgb565::new(31, 63, 31);
                let start = Point::new(2, 15);
                let char_w = 10;

                let mut ground_truth: StripBuffer<CANVAS_W, FULL_H, { CANVAS_W * FULL_H * 2 }> =
                    StripBuffer::new();
                let mut gt_cache: GlyphCache<1> = GlyphCache::new();
                gt_cache.warm(0, font);
                draw_str_cached_direct(
                    &mut ground_truth,
                    0,
                    FULL_H as i32,
                    &gt_cache,
                    0,
                    text,
                    start,
                    char_w,
                    color,
                );

                let mut stitched = [0u8; CANVAS_W * FULL_H * 2];
                let mut strip_cache: GlyphCache<1> = GlyphCache::new();
                strip_cache.warm(0, font);
                for s in 0..NUM_STRIPS {
                    let window_y0 = (s * STRIP_H) as i32;
                    let mut strip: StripBuffer<CANVAS_W, STRIP_H, { CANVAS_W * STRIP_H * 2 }> =
                        StripBuffer::new();
                    draw_str_cached_direct(
                        &mut strip,
                        window_y0,
                        STRIP_H as i32,
                        &strip_cache,
                        0,
                        text,
                        start,
                        char_w,
                        color,
                    );
                    let dst_off = s * STRIP_H * CANVAS_W * 2;
                    stitched[dst_off..dst_off + STRIP_H * CANVAS_W * 2]
                        .copy_from_slice(strip.as_mut_rgb565_bytes());
                }

                assert_eq!(
                    ground_truth.as_mut_rgb565_bytes(),
                    &stitched[..],
                    "strip-windowed draw of {text:?} must match one full-height draw"
                );
            }
        }
    }
}
