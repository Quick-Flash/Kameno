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
//! over a full-screen photographic background (`alt_common::BACKGROUND`),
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
//! a list of `(dx, dy)` ink-pixel offsets relative to a glyph's own
//! baseline-anchor — keyed by `(font_id, char)`, with no color and no
//! background in the key at all: color is applied uniformly at draw
//! time (any color can reuse the same coverage shape), and background
//! is never touched (only ink pixels are ever pushed as commands, same
//! as the uncached path). A cache hit skips the RLE decode entirely and
//! replaces it with iterating a short list of precomputed offsets.

use embedded_graphics::Drawable;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::Point;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::text::{Alignment, Text};
use multi_mono_font::{MultiMonoFontList, MultiMonoTextStyle};

use crate::command::DrawCommand;
use crate::draw_target::CommandSink;

/// Identifies one glyph shape: a caller-assigned small id for which font
/// list is in use (this crate has no visibility into `multi_mono_font`
/// font identity beyond the type itself, so callers pick their own
/// stable ids — e.g. `alt_common`'s `FONT_SMALL_ID`/`FONT_LARGE_ID`) plus
/// the character itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlyphKey {
    pub font_id: u8,
    pub ch: char,
}

/// The reference anchor a cache-miss glyph is rendered at to capture its
/// ink offsets — chosen with enough clearance that no real font's ascent,
/// descent, or left bearing pushes an ink pixel negative (every font
/// actually used in this codebase is well under 32px in any direction).
const REF_ORIGIN: Point = Point::new(32, 32);
/// Scratch canvas size for the one-glyph miss-resolution render —
/// unrelated to the real screen, just large enough to safely contain one
/// glyph cell around `REF_ORIGIN` with margin.
const SCRATCH_SIZE: u32 = 64;

/// A fixed-capacity, direct-mapped (linear-scan) cache of `SLOTS` glyph
/// coverage entries, each up to `MAX_INK` ink-pixel offsets. Eviction is
/// round-robin once full, same reasoning as `PatchCache` (Sections 8-9):
/// at this scale, true LRU bookkeeping isn't obviously worth its cost.
///
/// Sizing discipline (same as `PatchCache`'s own module doc, for the same
/// reason — Section 3's two crashes): start small, grow in small
/// verified increments. `MAX_INK` must be at least as large as the
/// largest font cell (`char_w * char_h`) any caller will ever cache —
/// [`GlyphCache::insert`] refuses (and does not partially store) an
/// oversized entry rather than risk silently truncating a glyph's shape.
type GlyphEntry<const MAX_INK: usize> = Option<(GlyphKey, [(i8, i8); MAX_INK], u16)>;

pub struct GlyphCache<const SLOTS: usize, const MAX_INK: usize> {
    entries: [GlyphEntry<MAX_INK>; SLOTS],
    next_evict: usize,
}

impl<const SLOTS: usize, const MAX_INK: usize> GlyphCache<SLOTS, MAX_INK> {
    pub const fn new() -> Self {
        Self {
            entries: [None; SLOTS],
            next_evict: 0,
        }
    }

    /// Looks up `key`; `None` on a cache miss. Never blocks/resolves the
    /// miss itself (same "never block rendering on a cache fill"
    /// discipline as `PatchCache`, Section 16) — callers resolve a miss
    /// via [`glyph_ink_offsets`] and then [`GlyphCache::insert`].
    pub fn get(&self, key: GlyphKey) -> Option<&[(i8, i8)]> {
        self.entries.iter().find_map(|entry| match entry {
            Some((k, offsets, count)) if *k == key => Some(&offsets[..*count as usize]),
            _ => None,
        })
    }

    /// Inserts (or overwrites) `key`'s coverage. Returns `false` (storing
    /// nothing) if `offsets.len()` exceeds `MAX_INK` — this should never
    /// happen if `MAX_INK` is sized correctly for the fonts in use (see
    /// this type's own doc comment), but refusing beats silently
    /// truncating a glyph's real ink shape.
    pub fn insert(&mut self, key: GlyphKey, offsets: &[(i8, i8)]) -> bool {
        if offsets.len() > MAX_INK {
            return false;
        }
        let mut arr = [(0i8, 0i8); MAX_INK];
        arr[..offsets.len()].copy_from_slice(offsets);
        let count = offsets.len() as u16;

        if let Some(slot) = self
            .entries
            .iter_mut()
            .find(|entry| matches!(entry, Some((k, _, _)) if *k == key))
        {
            *slot = Some((key, arr, count));
            return true;
        }
        if let Some(slot) = self.entries.iter_mut().find(|entry| entry.is_none()) {
            *slot = Some((key, arr, count));
            return true;
        }
        self.entries[self.next_evict] = Some((key, arr, count));
        self.next_evict = (self.next_evict + 1) % SLOTS;
        true
    }

    pub fn clear(&mut self) {
        self.entries = [None; SLOTS];
        self.next_evict = 0;
    }

    pub fn len(&self) -> usize {
        self.entries.iter().filter(|e| e.is_some()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub const fn capacity(&self) -> usize {
        SLOTS
    }
}

impl<const SLOTS: usize, const MAX_INK: usize> Default for GlyphCache<SLOTS, MAX_INK> {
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
/// glyph at a time, using `cache` to skip the font's RLE decode on a
/// repeat `(font_id, char)` — pixel-for-pixel identical to drawing the
/// same string directly via `Text::with_alignment`, just cheaper on a
/// cache hit. `start` is the *already alignment-resolved* baseline
/// position of the first character (callers resolve Center/Right
/// themselves, same contract as `alt_common::draw_monospace_via_commands`
/// — this fn only ever draws left-to-right from a known start column).
///
/// On a miss that can't be resolved (see [`glyph_ink_offsets`]'s doc
/// comment for when that happens — not expected in practice), falls back
/// to drawing that one character directly via `Text::with_alignment`
/// rather than dropping it, so a cache-sizing edge case degrades to
/// "uncached for this glyph," never "missing ink."
///
/// Generic over any `DrawTarget<Color = Rgb565>` (not hardcoded to
/// `CommandSink`) — every call in this codebase happens to pass a
/// `CommandSink` (inside a `render_via_commands` closure, same as every
/// other migrated page's text draws), but nothing here actually needs
/// that specific type; it only ever calls the trait's own `draw_iter`.
#[allow(clippy::too_many_arguments)]
pub fn draw_str_cached<D: DrawTarget<Color = Rgb565>, const SLOTS: usize, const MAX_INK: usize>(
    sink: &mut D,
    cache: &mut GlyphCache<SLOTS, MAX_INK>,
    font: MultiMonoFontList<'static>,
    font_id: u8,
    text: &str,
    start: Point,
    char_w: i32,
    color: Rgb565,
) {
    for (i, ch) in text.chars().enumerate() {
        let origin = Point::new(start.x + i as i32 * char_w, start.y);
        let key = GlyphKey { font_id, ch };

        if let Some(offsets) = cache.get(key) {
            for &(dx, dy) in offsets {
                let _ = sink.draw_iter(core::iter::once(embedded_graphics::Pixel(
                    Point::new(origin.x + dx as i32, origin.y + dy as i32),
                    color,
                )));
            }
            continue;
        }

        // Miss-resolution capacity: generous relative to any real font
        // cell this codebase uses (largest today is 10x20=200) — a
        // transient scratch-sink cost, paid at most once per distinct
        // `(font_id, char)` for the process's whole lifetime.
        match glyph_ink_offsets::<512, MAX_INK>(font, ch) {
            Some(offsets) => {
                cache.insert(key, &offsets);
                for &(dx, dy) in &offsets {
                    let _ = sink.draw_iter(core::iter::once(embedded_graphics::Pixel(
                        Point::new(origin.x + dx as i32, origin.y + dy as i32),
                        color,
                    )));
                }
            }
            None => {
                let mut buf = [0u8; 4];
                let s = ch.encode_utf8(&mut buf);
                let style = MultiMonoTextStyle::new(font, color);
                Text::with_alignment(s, origin, style, Alignment::Left)
                    .draw(sink)
                    .ok();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use embedded_graphics::pixelcolor::RgbColor;
    use multi_mono_font::ascii::{FONT_6X10, FONT_10X20};

    use super::*;

    const FONT_SMALL: MultiMonoFontList<'static> = &[&FONT_6X10];
    const FONT_LARGE: MultiMonoFontList<'static> = &[&FONT_10X20];

    #[test]
    fn miss_on_empty_cache() {
        let cache: GlyphCache<4, 8> = GlyphCache::new();
        assert!(
            cache
                .get(GlyphKey {
                    font_id: 0,
                    ch: 'A'
                })
                .is_none()
        );
        assert!(cache.is_empty());
        assert_eq!(cache.capacity(), 4);
    }

    #[test]
    fn insert_then_hit() {
        let mut cache: GlyphCache<4, 8> = GlyphCache::new();
        let key = GlyphKey {
            font_id: 0,
            ch: 'A',
        };
        assert!(cache.insert(key, &[(1, 2), (3, 4)]));
        assert_eq!(cache.get(key), Some(&[(1i8, 2i8), (3, 4)][..]));
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn different_font_id_is_a_different_key_even_for_the_same_char() {
        let mut cache: GlyphCache<4, 8> = GlyphCache::new();
        cache.insert(
            GlyphKey {
                font_id: 0,
                ch: 'A',
            },
            &[(1, 1)],
        );
        cache.insert(
            GlyphKey {
                font_id: 1,
                ch: 'A',
            },
            &[(2, 2)],
        );
        assert_eq!(
            cache.get(GlyphKey {
                font_id: 0,
                ch: 'A'
            }),
            Some(&[(1i8, 1i8)][..])
        );
        assert_eq!(
            cache.get(GlyphKey {
                font_id: 1,
                ch: 'A'
            }),
            Some(&[(2i8, 2i8)][..])
        );
    }

    #[test]
    fn insert_overwrites_existing_key_in_place() {
        let mut cache: GlyphCache<4, 8> = GlyphCache::new();
        let key = GlyphKey {
            font_id: 0,
            ch: 'A',
        };
        cache.insert(key, &[(1, 1)]);
        cache.insert(key, &[(2, 2), (3, 3)]);
        assert_eq!(cache.get(key), Some(&[(2i8, 2i8), (3, 3)][..]));
        assert_eq!(
            cache.len(),
            1,
            "must not grow when overwriting the same key"
        );
    }

    #[test]
    fn eviction_is_round_robin_once_full() {
        let mut cache: GlyphCache<2, 4> = GlyphCache::new();
        let a = GlyphKey {
            font_id: 0,
            ch: 'A',
        };
        let b = GlyphKey {
            font_id: 0,
            ch: 'B',
        };
        let c = GlyphKey {
            font_id: 0,
            ch: 'C',
        };
        cache.insert(a, &[(1, 1)]);
        cache.insert(b, &[(2, 2)]);
        cache.insert(c, &[(3, 3)]);
        assert!(cache.get(a).is_none(), "key A should have been evicted");
        assert_eq!(cache.get(b), Some(&[(2i8, 2i8)][..]));
        assert_eq!(cache.get(c), Some(&[(3i8, 3i8)][..]));
    }

    #[test]
    fn oversized_insert_is_refused_not_truncated() {
        let mut cache: GlyphCache<4, 2> = GlyphCache::new();
        let key = GlyphKey {
            font_id: 0,
            ch: 'A',
        };
        assert!(!cache.insert(key, &[(1, 1), (2, 2), (3, 3)]));
        assert!(
            cache.get(key).is_none(),
            "a refused insert must not leave a partial/wrong entry behind"
        );
    }

    #[test]
    fn clear_empties_every_slot() {
        let mut cache: GlyphCache<4, 8> = GlyphCache::new();
        cache.insert(
            GlyphKey {
                font_id: 0,
                ch: 'A',
            },
            &[(1, 1)],
        );
        cache.clear();
        assert!(cache.is_empty());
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
                let mut cache: GlyphCache<64, 200> = GlyphCache::new();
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
}
