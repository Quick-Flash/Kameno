/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `DrawCommand` — see `rendering_overhaul_design.md` Section 7. A game
//! or UI page emits these instead of writing pixels directly; a
//! [`crate::strip`] renderer later consumes the same list once per
//! strip, filtering by Y-intersection (Section 7's second, recommended
//! option: one full-frame list, not one re-derived list per strip).

use embedded_graphics::pixelcolor::Rgb565;
use supren_no_panic::no_panic;

/// A rectangular region in native (unscaled) screen space. `i16`/`u16`
/// are plenty for any display this pipeline targets (240x320 native,
/// Section 2.1) while keeping `DrawCommand` small and `Copy`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i16,
    pub y: i16,
    pub w: u16,
    pub h: u16,
}

impl Rect {
    #[no_panic]
    pub const fn new(x: i16, y: i16, w: u16, h: u16) -> Self {
        Self { x, y, w, h }
    }

    /// `[y0, y1)` — the row range this rect occupies, as `i32` so
    /// callers can compare against a strip's own (possibly negative,
    /// e.g. an off-screen-above rect) row range without overflow.
    #[no_panic]
    pub fn y_range(&self) -> (i32, i32) {
        let y0 = self.y as i32;
        (y0, y0 + self.h as i32)
    }

    /// `[x0, x1)`, same reasoning as [`Rect::y_range`].
    #[no_panic]
    pub fn x_range(&self) -> (i32, i32) {
        let x0 = self.x as i32;
        (x0, x0 + self.w as i32)
    }

    /// Whether this rect overlaps the row range `[y0, y1)` at all.
    #[no_panic]
    pub fn intersects_rows(&self, y0: i32, y1: i32) -> bool {
        let (ry0, ry1) = self.y_range();
        ry0 < y1 && y0 < ry1
    }
}

/// One thing to draw. Deliberately minimal for Phase 0 — no
/// game-specific `SpriteId`/`TileId`/`FontId` concepts (Rect/Pixel/Blit
/// are all any `embedded_graphics::DrawTarget` caller can ever produce
/// anyway, see [`crate::draw_target`]); a game's own platform-trait
/// implementation is what would resolve a sprite/tile id into a
/// `Blit`'s raw pixels in a later phase, not this crate.
///
/// `'a` is the lifetime of a `Blit`'s borrowed pixel data (see that
/// variant's doc comment) — measuring a real page (Phase 2's About
/// title, ~250 individual ink pixels from `Text::draw`) against an
/// earlier owned-`[u16; 64]` `Blit` design showed every command costing
/// ~138 bytes regardless of variant, since a Rust enum is sized to its
/// largest variant — 250 commands at that size is ~34KB, landing
/// squarely in the exact range that crashed real hardware twice before
/// (Section 3). Borrowing instead shrinks every variant to a couple
/// machine words, and matches how `PatchCache::get` already returns a
/// borrowed `&[u16; PATCH_LEN]` — a cache hit was always going to be
/// referenced, not copied, so this isn't a new constraint, just the
/// point where it started to matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawCommand<'a> {
    /// A flat-filled rectangle — what `DrawTarget::fill_solid` becomes,
    /// and what most UI borders/highlights/backgrounds are.
    Rect { rect: Rect, color: Rgb565 },
    /// A single pixel — what `DrawTarget::draw_iter` becomes for a
    /// caller that draws one pixel at a time (rare, but part of the
    /// trait's contract).
    Pixel { x: i16, y: i16, color: Rgb565 },
    /// A pre-resolved, already-in-RGB565 pixel patch, row-major,
    /// top-left origin — what a sprite/tile/glyph cache hit produces
    /// (Sections 8-9, 22.1-22.2). Borrowed, not owned (see this enum's
    /// own doc comment) — `pixels.len()` must equal `rect.w as usize *
    /// rect.h as usize`.
    Blit { rect: Rect, pixels: &'a [u16] },
}

impl DrawCommand<'_> {
    /// The row range `[y0, y1)` this command could possibly touch —
    /// used by [`crate::strip::render_strip`] to skip commands that
    /// don't intersect the strip being rendered.
    #[no_panic]
    pub fn y_range(&self) -> (i32, i32) {
        match self {
            DrawCommand::Rect { rect, .. } | DrawCommand::Blit { rect, .. } => rect.y_range(),
            DrawCommand::Pixel { y, .. } => (*y as i32, *y as i32 + 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_y_range_is_half_open() {
        let r = Rect::new(0, 10, 5, 20);
        assert_eq!(r.y_range(), (10, 30));
    }

    #[test]
    fn rect_x_range_is_half_open() {
        let r = Rect::new(3, 0, 7, 1);
        assert_eq!(r.x_range(), (3, 10));
    }

    #[test]
    fn rect_intersects_rows_true_for_overlap() {
        let r = Rect::new(0, 10, 5, 20); // rows 10..30
        assert!(r.intersects_rows(0, 11)); // overlaps at row 10
        assert!(r.intersects_rows(29, 40)); // overlaps at row 29
        assert!(r.intersects_rows(15, 16)); // fully inside
    }

    #[test]
    fn rect_intersects_rows_false_when_disjoint() {
        let r = Rect::new(0, 10, 5, 20); // rows 10..30
        assert!(!r.intersects_rows(0, 10)); // ends exactly where rect starts
        assert!(!r.intersects_rows(30, 40)); // starts exactly where rect ends
        assert!(!r.intersects_rows(31, 40));
    }

    #[test]
    fn draw_command_y_range_matches_variant() {
        let rect_cmd = DrawCommand::Rect {
            rect: Rect::new(0, 5, 1, 2),
            color: Rgb565::new(0, 0, 0),
        };
        assert_eq!(rect_cmd.y_range(), (5, 7));

        let pixel_cmd = DrawCommand::Pixel {
            x: 0,
            y: 42,
            color: Rgb565::new(0, 0, 0),
        };
        assert_eq!(pixel_cmd.y_range(), (42, 43));

        let blit_cmd = DrawCommand::Blit {
            rect: Rect::new(0, 8, 8, 8),
            pixels: &[0u16; 64],
        };
        assert_eq!(blit_cmd.y_range(), (8, 16));
    }

    #[test]
    fn draw_command_is_copy() {
        // A `DrawCommand` must stay cheap to store in a plain
        // `heapless::Vec` for a whole frame — this is a compile-time
        // check (would fail to compile if `Copy` were ever dropped),
        // exercised at runtime just so it's not dead code.
        let cmd = DrawCommand::Pixel {
            x: 0,
            y: 0,
            color: Rgb565::new(0, 0, 0),
        };
        let copy = cmd;
        assert_eq!(cmd, copy);
    }
}
