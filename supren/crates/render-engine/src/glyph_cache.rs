/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A glyph *ink-coverage* cache — see `rendering_overhaul_design.md`
//! Section 22.1, adapted after actually building it (this module doc
//! records the adaptation, not just the original idea).
//!
//! Section 22.1 originally imagined caching a glyph's *rendered RGB444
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

use crate::Rgb444;
use embedded_graphics::geometry::Point;
use multi_mono_font::MultiMonoFontList;
use supren_no_panic::no_panic;

/// Printable ASCII (`' '..='~'`): the characters the cache stores.
const FIRST_CHAR: u32 = 0x20;
const CHAR_COUNT: usize = 95;
/// Measured ink coverage for the UI's Terminus 6x12, 8x16 and 10x20 bold
/// fonts (`crate::fonts`), excluding empty cell margins. Larger glyphs
/// retain uncached rendering fallback.
const MAX_ROWS: usize = 16;
const MAX_COLS: usize = 9;
const BITMAP_BYTES: usize = (MAX_ROWS * MAX_COLS).div_ceil(8);
/// Ink pixels one glyph decode may capture. Exhaustive tests over the UI
/// fonts measure a maximum of 71 (Terminus 10x20 bold).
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

    #[no_panic]
    #[inline]
    fn row(&self, row: usize) -> u16 {
        let bit = row * MAX_COLS;
        let byte = |index: usize| self.bitmap.get(index).copied().map_or(0, u16::from);
        let bytes = byte(bit / 8) | (byte(bit / 8 + 1) << 8);
        (bytes >> (bit % 8)) & ((1 << MAX_COLS) - 1)
    }

    #[no_panic]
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
            if let Some(byte) = glyph.bitmap.get_mut(bit / 8) {
                *byte |= 1 << (bit % 8);
            }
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
    #[no_panic]
    pub const fn new() -> Self {
        Self {
            glyphs: [[Glyph::EMPTY; CHAR_COUNT]; FONTS],
        }
    }

    #[no_panic]
    /// Returns the glyph's bitmap, decoding it on first use, or `None` if
    /// it can't be cached.
    fn glyph(&mut self, font: MultiMonoFontList<'static>, font_id: u8, ch: char) -> Option<&Glyph> {
        let index = (ch as u32).checked_sub(FIRST_CHAR)? as usize;
        let slot = self.glyphs.get_mut(usize::from(font_id))?.get_mut(index)?;
        if slot.state == GlyphState::Empty {
            *slot = match glyph_ink_offsets::<MAX_INK>(font, ch) {
                Some(offsets) => Glyph::from_offsets(&offsets),
                None => Glyph {
                    state: GlyphState::Uncacheable,
                    ..Glyph::EMPTY
                },
            };
        }
        (slot.state == GlyphState::Ready).then_some(&*slot)
    }

    #[no_panic]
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

    #[no_panic]
    /// The decoded bitmap for `(font_id, ch)`, without decoding on a miss.
    #[inline]
    fn ready(&self, font_id: u8, ch: char) -> Option<&Glyph> {
        let index = (ch as u32).checked_sub(FIRST_CHAR)? as usize;
        let glyph = self.glyphs.get(usize::from(font_id))?.get(index)?;
        (glyph.state == GlyphState::Ready).then_some(glyph)
    }

    #[no_panic]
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
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

#[no_panic]
/// Reads one glyph's ink pixels straight from the font's glyph sheet, as
/// offsets from the baseline-anchored draw origin (the same offsets drawing
/// the glyph with `Text` would produce; a test checks every UI glyph).
/// Returns `None` when the glyph has more than `N` ink pixels.
fn glyph_ink_offsets<const N: usize>(
    font: MultiMonoFontList<'static>,
    ch: char,
) -> Option<heapless::Vec<(i8, i8), N>> {
    use embedded_graphics::image::GetPixel;
    use embedded_graphics::pixelcolor::BinaryColor;
    use embedded_graphics::prelude::OriginDimensions;
    use multi_mono_font::GlyphData;

    let font = font.first()?;
    let GlyphData::ImgRaw(sheet) = &font.glyph_data;
    let (width, height) = (
        u32::from(font.character_size.width),
        u32::from(font.character_size.height),
    );
    let per_row = sheet.size().width.checked_div(width)?;
    let index = font.glyph_mapping.index(ch) as u32;
    let (row, column) = (index.checked_div(per_row)?, index.checked_rem(per_row)?);
    let (left, top) = (column * width, row * height);

    let mut offsets = heapless::Vec::new();
    for y in 0..height {
        for x in 0..width {
            let point = Point::new((left + x) as i32, (top + y) as i32);
            if sheet.pixel(point) == Some(BinaryColor::On) {
                let dy = y as i32 - i32::from(font.baseline);
                offsets.push((x as i8, dy as i8)).ok()?;
            }
        }
    }
    Some(offsets)
}

#[no_panic]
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
    color: Rgb444,
) where
    D: crate::raw_pixels::RawPixelBytes,
{
    let color_bytes = crate::strip::color_bytes(color);
    let strip_width = crate::raw_pixels::STRIP_WIDTH as i32;
    let rows = display.pixel_rows();
    let window_y1 = window_y0 + window_height;
    let mut put = |px: i32, py: i32| {
        if px < 0 || px >= strip_width || py < window_y0 || py >= window_y1 {
            return;
        }
        if let Some(row) = rows.get_mut((py - window_y0) as usize) {
            crate::raw_pixels::write_color_bytes(row, px as usize, color_bytes);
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
    use crate::fonts::{TER_6X12, TER_8X16, TER_8X16_BOLD, TER_10X20_BOLD};

    use super::*;
    use crate::command::DrawCommand;
    use crate::draw_target::CommandSink;
    use embedded_graphics::Drawable;
    use embedded_graphics::text::{Alignment, Text};
    use multi_mono_font::MultiMonoTextStyle;

    const FONT_SMALL: MultiMonoFontList<'static> = &[&TER_6X12];
    const FONT_LARGE: MultiMonoFontList<'static> = &[&TER_10X20_BOLD];

    #[test]
    fn every_printable_ui_glyph_keeps_exact_coverage_in_packed_bitmap() {
        let (mut width, mut height) = (0, 0);
        for font in [FONT_SMALL, &[&TER_8X16], &[&TER_8X16_BOLD], FONT_LARGE] {
            for code in FIRST_CHAR..FIRST_CHAR + CHAR_COUNT as u32 {
                let ch = char::from_u32(code).unwrap();
                let offsets = glyph_ink_offsets::<MAX_INK>(font, ch).unwrap();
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

    /// The embedded-graphics way to find a glyph's ink: draw it with `Text`
    /// at a reference anchor into a scratch sink and read back the pixels.
    fn drawn_ink_offsets(
        font: MultiMonoFontList<'static>,
        ch: char,
    ) -> heapless::Vec<(i8, i8), MAX_INK> {
        const ORIGIN: Point = Point::new(32, 32);
        let mut scratch: CommandSink<'_, MAX_INK> = CommandSink::new(64, 64);
        let mut buf = [0u8; 4];
        let style = MultiMonoTextStyle::new(font, Rgb444::new(15, 15, 15));
        Text::with_alignment(ch.encode_utf8(&mut buf), ORIGIN, style, Alignment::Left)
            .draw(&mut scratch)
            .ok();
        assert_eq!(scratch.dropped(), 0);
        let mut offsets = heapless::Vec::new();
        for cmd in &scratch.commands {
            if let DrawCommand::Pixel { x, y, .. } = *cmd {
                offsets
                    .push(((x as i32 - ORIGIN.x) as i8, (y as i32 - ORIGIN.y) as i8))
                    .unwrap();
            }
        }
        offsets
    }

    #[test]
    fn sheet_decoding_matches_drawn_glyphs_for_every_ui_glyph() {
        for font in [FONT_SMALL, &[&TER_8X16], &[&TER_8X16_BOLD], FONT_LARGE] {
            for code in FIRST_CHAR..FIRST_CHAR + CHAR_COUNT as u32 {
                let ch = char::from_u32(code).unwrap();
                let mut drawn = drawn_ink_offsets(font, ch);
                let mut read = glyph_ink_offsets::<MAX_INK>(font, ch).unwrap();
                drawn.sort_unstable();
                read.sort_unstable();
                assert_eq!(drawn, read, "glyph {ch:?}");
            }
        }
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

        const CANVAS_W: usize = crate::raw_pixels::STRIP_WIDTH;
        const FULL_H: usize = 40;
        const STRIP_H: usize = 8;
        const NUM_STRIPS: usize = FULL_H / STRIP_H;

        for font in [FONT_SMALL, FONT_LARGE] {
            for text in ["HELLO", "abc123", "M:9/9"] {
                let color = Rgb444::new(15, 15, 15);
                let start = Point::new(2, 15);
                let char_w = 10;

                let mut ground_truth: StripBuffer<CANVAS_W, FULL_H, { CANVAS_W * FULL_H / 2 * 3 }> =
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

                let mut stitched = [0u8; CANVAS_W * FULL_H / 2 * 3];
                let mut strip_cache: GlyphCache<1> = GlyphCache::new();
                strip_cache.warm(0, font);
                for s in 0..NUM_STRIPS {
                    let window_y0 = (s * STRIP_H) as i32;
                    let mut strip: StripBuffer<CANVAS_W, STRIP_H, { CANVAS_W * STRIP_H / 2 * 3 }> =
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
                    let dst_off = s * STRIP_H * CANVAS_W / 2 * 3;
                    stitched[dst_off..dst_off + STRIP_H * CANVAS_W / 2 * 3]
                        .copy_from_slice(strip.as_mut_rgb444_bytes());
                }

                assert_eq!(
                    ground_truth.as_mut_rgb444_bytes(),
                    &stitched[..],
                    "strip-windowed draw of {text:?} must match one full-height draw"
                );
            }
        }
    }
}
