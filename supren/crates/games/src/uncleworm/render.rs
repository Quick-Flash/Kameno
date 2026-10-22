/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Uncle Worm gameplay — a bright aqua worm and glossy orange apples on a
//! deep-teal field, framed by a wall that closes in each level, with a gate
//! that opens at the top when the level is cleared.
//!
//! The worm is a trail of pixel-resolution points drawn as overlapping flat
//! discs of one color, so it reads as a single smooth tube (not stacked
//! circles). Two render paths, like Snake: [`render`] draws the whole page
//! (entry / new game / level change), and [`render_step`] applies just one
//! step's delta (a couple of discs) so per-frame work stays O(1) as the worm
//! grows. It runs single-buffered, so the persistent framebuffer makes the
//! delta valid.

use crate::text_ext::PutField as _;
use supren_no_panic::no_panic;
use supren_render::Rgb444;
use supren_render::text::PutText as _;
use supren_render::text::draw_text;

use crate::UncleWorm;
use crate::uncleworm::{Apple, BOARD_H, BOARD_W, WORM_R};
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{Circle, PrimitiveStyle, PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::text::Alignment;
use heapless::String;
use multi_mono_font::MultiMonoTextStyle;
use supren_render::{RawPixelBytes, render_via_commands};

use super::theme::{EYE, EYE_WHITE, FIELD, WALL, WALL_EDGE, WORM, WORM_HEAD, draw_apple};
use crate::ui::display::TITLE_FONT;
use crate::ui::display::{
    BODY_FONT, DISPLAY_HEIGHT, DISPLAY_WIDTH, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG,
};
use crate::ui::game_theme::fill;

// Compact HUD strip, then the board filling the rest (BOARD_W × BOARD_H px).
const HUD: Rectangle = Rectangle::new(Point::new(0, 2), Size::new(240, 18));
const BOARD: Rectangle = Rectangle::new(Point::new(0, 20), Size::new(240, 300));

/// The worm tube's diameter (px). The head is drawn the *same* size as the
/// body so that, when the head moves on and its cell is repainted as body,
/// nothing of the old head is left behind (no bright halo trail).
const DOT: u32 = (WORM_R * 2 + 1) as u32;

// Rendering overhaul Phase 4: Uncle Worm's discs/apple are `Circle` fills
// — same as Snake/Game2048, `embedded-graphics` draws these as one
// `fill_solid` call per row (see `snake/render.rs`'s doc comment for the
// full explanation and where this was confirmed against the library
// source), so they're cheap despite not hitting `CommandSink`'s
// `fill_solid` override at the whole-shape level. Every
// `render_via_commands` call here is scoped to one segment/one HUD
// line/one overlay, not the whole frame. Worst-case text (large
// score/level, not the fresh-game 0/0 default — an earlier pass here
// measured against the default and missed this) matters for
// HUD/game_over: real measured counts (host build): hud(large
// score/level/best)=455, board_frame(wall+edge+field+gate)=52,
// body_disc=16, head(disc+4 eye circles)=25, apple(5 shapes)=41,
// game_over_overlay(large score/level)=680. Header and score now use
// separate batches in same draw order; tests bound each part.
const HUD_MAX_COMMANDS: usize = 600;
const BOARD_FRAME_MAX_COMMANDS: usize = 80;
const SEGMENT_MAX_COMMANDS: usize = 40;
const APPLE_MAX_COMMANDS: usize = 60;
const CLEAR_MAX_COMMANDS: usize = 10;
const GAME_OVER_MAX_COMMANDS: usize = 600;

#[inline]
#[no_panic]
fn window_intersects<D: RawPixelBytes>(target: &D, y0: i32, y1: i32) -> bool {
    target
        .window_rows()
        .is_none_or(|(window_y0, height)| y0 < window_y0 + height && y1 > window_y0)
}

#[no_panic]
pub fn point_row_band(a: (i16, i16), b: (i16, i16)) -> (i32, i32) {
    const PAD: i32 = 8;
    let ay = BOARD.top_left.y + a.1 as i32;
    let by = BOARD.top_left.y + b.1 as i32;
    (
        (ay.min(by) - PAD).max(0),
        (ay.max(by) + PAD + 1).min(DISPLAY_HEIGHT),
    )
}

/// Board-space pixel point → screen point.
#[no_panic]
fn at(org: Point, p: (i16, i16)) -> Point {
    org + Point::new(p.0 as i32, p.1 as i32)
}

/// A single flat filled disc. Successive trail discs are ~3px apart but ~9px
/// wide, so they overlap into one continuous, smooth tube — and being one flat
/// color the overlaps are invisible (no "stacked circles" seams).
#[no_panic]
fn draw_disc<D>(target: &mut D, c: Point, dia: u32, color: Rgb444)
where
    D: DrawTarget<Color = Rgb444>,
{
    Circle::with_center(c, dia)
        .into_styled(PrimitiveStyle::with_fill(color))
        .draw(target)
        .ok();
}

/// A body segment at trail point `p`.
#[no_panic]
fn draw_body<D>(target: &mut D, org: Point, p: (i16, i16))
where
    D: DrawTarget<Color = Rgb444>,
{
    draw_disc(target, at(org, p), DOT, WORM);
}

/// The head at `p`, with two eyes oriented along `heading` (dx,dy ×256).
#[no_panic]
fn draw_head<D>(target: &mut D, org: Point, p: (i16, i16), heading: (i32, i32))
where
    D: DrawTarget<Color = Rgb444>,
{
    let c = at(org, p);
    draw_disc(target, c, DOT, WORM_HEAD);
    let (hx, hy) = heading;
    let rnd = |v: i32| {
        if v >= 0 {
            (v + 128) / 256
        } else {
            -((-v + 128) / 256)
        }
    };
    let along = |n: i32| Point::new(rnd(hx * n), rnd(hy * n));
    let (perp_x, perp_y) = (-hy, hx);
    for s in [1, -1] {
        let base = c + Point::new(rnd(perp_x * 2 * s), rnd(perp_y * 2 * s));
        Circle::with_center(base, 3)
            .into_styled(PrimitiveStyle::with_fill(EYE_WHITE))
            .draw(target)
            .ok();
        Circle::with_center(base + along(1), 2)
            .into_styled(PrimitiveStyle::with_fill(EYE))
            .draw(target)
            .ok();
    }
}

/// Whether the apple lies close enough to `p` that a disc-clear at `p` would
/// nick it (and it must be repainted).
#[no_panic]
fn near_apple(p: (i16, i16), a: Apple) -> bool {
    let dx = (p.0 - a.cx) as i32;
    let dy = (p.1 - a.cy) as i32;
    let thr = a.radius() as i32 + DOT as i32;
    dx * dx + dy * dy < thr * thr
}

/// Clears the box a vacated disc occupied back to the field color.
#[no_panic]
fn clear_dot<D>(target: &mut D, org: Point, p: (i16, i16))
where
    D: RawPixelBytes,
{
    let pad = DOT as i32 + 2;
    let c = at(org, p);
    render_via_commands::<_, CLEAR_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
        Rectangle::new(
            c - Point::new(pad / 2, pad / 2),
            Size::new(pad as u32, pad as u32),
        )
        .into_styled(fill(FIELD))
        .draw(sink)
        .ok();
    });
}

/// Erases the box the apple (body + stem + leaf) occupies back to the field,
/// clamped to the interior so it can never nick a wall (which wouldn't be
/// repainted in the incremental path).
#[no_panic]
fn clear_apple<D>(target: &mut D, org: Point, a: Apple, w: i32)
where
    D: RawPixelBytes,
{
    let r = a.radius() as i32;
    let x0 = (a.cx as i32 - r - 4).max(w);
    let y0 = (a.cy as i32 - r - 12).max(w);
    let x1 = (a.cx as i32 + r + 4).min(BOARD_W as i32 - w);
    let y1 = (a.cy as i32 + r + 6).min(BOARD_H as i32 - w);
    if x1 > x0 && y1 > y0 {
        render_via_commands::<_, CLEAR_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                Rectangle::new(
                    org + Point::new(x0, y0),
                    Size::new((x1 - x0) as u32, (y1 - y0) as u32),
                )
                .into_styled(fill(FIELD))
                .draw(sink)
                .ok();
            },
        );
    }
}

/// The HUD line: SCORE left, LEVEL center, BEST right.
#[no_panic]
fn draw_hud<D>(target: &mut D, g: &UncleWorm, best: u32)
where
    D: RawPixelBytes,
{
    render_via_commands::<_, HUD_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
        HUD.into_styled(fill(TOKYO_BG)).draw(sink).ok();
        let y = HUD.top_left.y + 13;
        let bright = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
        let mut txt: String<20> = String::new();
        txt.put("SCORE ").field(g.score);
        draw_text(sink, &txt, Point::new(6, y), bright, Alignment::Left);
    });
    render_via_commands::<_, HUD_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
        let y = HUD.top_left.y + 13;
        let dim = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
        let mut txt: String<16> = String::new();
        txt.put("LEVEL ").field(g.level);
        draw_text(
            sink,
            &txt,
            Point::new(DISPLAY_WIDTH / 2, y),
            dim,
            Alignment::Center,
        );
        let mut txt: String<16> = String::new();
        txt.put("BEST ").field(best.max(g.score));
        draw_text(
            sink,
            &txt,
            Point::new(DISPLAY_WIDTH - 6, y),
            dim,
            Alignment::Right,
        );
    });
}

/// Draws the top gate opening (field-colored gap through the top wall) when
/// the level is cleared.
#[no_panic]
fn draw_gate<D>(target: &mut D, g: &UncleWorm, org: Point)
where
    D: RawPixelBytes,
{
    if !g.lvl_complete {
        return;
    }
    let w = g.wall_px() as i32;
    let (glo, ghi) = g.gate();
    render_via_commands::<_, CLEAR_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
        Rectangle::new(
            org + Point::new(glo as i32, 0),
            Size::new((ghi - glo) as u32, w as u32),
        )
        .into_styled(fill(FIELD))
        .draw(sink)
        .ok();
    });
}

#[no_panic]
fn draw_apple_at<D>(target: &mut D, org: Point, a: Apple)
where
    D: RawPixelBytes,
{
    render_via_commands::<_, APPLE_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
        draw_apple(sink, at(org, (a.cx, a.cy)), a.radius());
    });
}

/// Draws the whole worm, one `render_via_commands` call per segment (body
/// disc or head+eyes) — not one call for the whole worm, which could grow
/// to fill much of the board — matching this file's own per-item
/// discipline (see the `*_MAX_COMMANDS` doc comment above).
#[no_panic]
fn draw_worm<D>(target: &mut D, g: &UncleWorm, org: Point)
where
    D: RawPixelBytes,
{
    // Body from tail to neck, then the head (with eyes) on top.
    for i in (1..g.len).rev() {
        let p = g.segment(i);
        let y = org.y + p.1 as i32;
        if !window_intersects(target, y - 8, y + 9) {
            continue;
        }
        render_via_commands::<_, SEGMENT_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                draw_body(sink, org, p);
            },
        );
    }
    if g.len >= 1 {
        let p = g.segment(0);
        let y = org.y + p.1 as i32;
        if !window_intersects(target, y - 8, y + 9) {
            return;
        }
        let heading = g.heading();
        render_via_commands::<_, SEGMENT_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                draw_head(sink, org, p, heading);
            },
        );
    }
}

#[no_panic]
fn draw_game_over_header<D: DrawTarget<Color = Rgb444>>(target: &mut D) {
    let (pw, ph): (u32, u32) = (150, 78);
    let px = BOARD.top_left.x + (BOARD.size.width as i32 - pw as i32) / 2;
    let py = BOARD.top_left.y + (BOARD.size.height as i32 - ph as i32) / 2;
    let panel = Rectangle::new(Point::new(px, py), Size::new(pw, ph));
    panel.into_styled(fill(TOKYO_BG)).draw(target).ok();
    panel
        .into_styled(
            PrimitiveStyleBuilder::new()
                .stroke_color(WORM)
                .stroke_width(2)
                .build(),
        )
        .draw(target)
        .ok();
    draw_text(
        target,
        "GAME OVER",
        Point::new(px + pw as i32 / 2, py + 34),
        MultiMonoTextStyle::new(TITLE_FONT, WORM_HEAD),
        Alignment::Center,
    );
}

#[no_panic]
fn draw_game_over_score<D: DrawTarget<Color = Rgb444>>(target: &mut D, g: &UncleWorm) {
    let (pw, ph): (u32, u32) = (150, 78);
    let px = BOARD.top_left.x + (BOARD.size.width as i32 - pw as i32) / 2;
    let py = BOARD.top_left.y + (BOARD.size.height as i32 - ph as i32) / 2;
    let mut sc: String<24> = String::new();
    sc.put("SCORE ").field(g.score).put("  LVL ").field(g.level);
    draw_text(
        target,
        &sc,
        Point::new(px + pw as i32 / 2, py + ph as i32 - 12),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    );
}

#[no_panic]
fn draw_game_over<D: RawPixelBytes>(target: &mut D, g: &UncleWorm) {
    render_via_commands::<_, GAME_OVER_MAX_COMMANDS>(
        target,
        DISPLAY_WIDTH,
        DISPLAY_HEIGHT,
        |sink| {
            draw_game_over_header(sink);
        },
    );
    render_via_commands::<_, GAME_OVER_MAX_COMMANDS>(
        target,
        DISPLAY_WIDTH,
        DISPLAY_HEIGHT,
        |sink| {
            draw_game_over_score(sink, g);
        },
    );
}

/// Full page draw — HUD, walls, field, gate, apple, and the whole worm. Used
/// on page entry, a new game, and level changes.
#[no_panic]
pub fn render<D>(target: &mut D, g: &UncleWorm, best: u32)
where
    D: DrawTarget<Color = Rgb444> + RawPixelBytes,
{
    if window_intersects(
        target,
        HUD.top_left.y,
        HUD.top_left.y + HUD.size.height as i32,
    ) {
        draw_hud(target, g, best);
    }

    let org = BOARD.top_left;
    let w = g.wall_px() as i32;
    let iw = (BOARD_W as i32 - 2 * w) as u32;
    let ih = (BOARD_H as i32 - 2 * w) as u32;
    let itl = org + Point::new(w, w);
    // Wall = border; a lit inner rim; then the field — all plain fill_solid
    // rects, cheap, one call.
    render_via_commands::<_, BOARD_FRAME_MAX_COMMANDS>(
        target,
        DISPLAY_WIDTH,
        DISPLAY_HEIGHT,
        |sink| {
            BOARD.into_styled(fill(WALL)).draw(sink).ok();
            Rectangle::new(itl - Point::new(2, 2), Size::new(iw + 4, ih + 4))
                .into_styled(fill(WALL_EDGE))
                .draw(sink)
                .ok();
            Rectangle::new(itl, Size::new(iw, ih))
                .into_styled(fill(FIELD))
                .draw(sink)
                .ok();
        },
    );
    draw_gate(target, g, org);

    if let Some(a) = g.apple() {
        let r = a.radius() as i32;
        let y = org.y + a.cy as i32;
        if window_intersects(target, y - r - 12, y + r + 7) {
            draw_apple_at(target, org, a);
        }
    }
    draw_worm(target, g, org);

    if g.game_over {
        draw_game_over(target, g);
    }
}

/// Applies a single step's delta to the persistent framebuffer.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub fn render_step<D>(
    target: &mut D,
    g: &UncleWorm,
    cleared: Option<(i16, i16)>,
    prev_apple: Option<Apple>,
    prev_complete: bool,
    best: u32,
) where
    D: DrawTarget<Color = Rgb444> + RawPixelBytes,
{
    if g.game_over {
        draw_game_over(target, g);
        return;
    }
    let org = BOARD.top_left;
    let apple = g.apple();

    let mut full = apple != prev_apple;
    if let Some(tail) = cleared
        && !g.occupied(tail)
    {
        clear_dot(target, org, tail);
        if apple.is_some_and(|a| near_apple(tail, a)) {
            full = true;
        }
    }

    if full {
        if apple != prev_apple
            && let Some(old) = prev_apple
        {
            clear_apple(target, org, old, g.wall_px() as i32);
        }
        if let Some(a) = apple {
            draw_apple_at(target, org, a);
        }
        draw_worm(target, g, org);
    } else {
        if let Some(tail) = cleared
            && !g.occupied(tail)
        {
            for k in 1..=3 {
                if g.len >= k {
                    let p = g.segment(g.len - k);
                    render_via_commands::<_, SEGMENT_MAX_COMMANDS>(
                        target,
                        DISPLAY_WIDTH,
                        DISPLAY_HEIGHT,
                        |sink| {
                            draw_body(sink, org, p);
                        },
                    );
                }
            }
        }
        if g.len >= 2 {
            let p = g.segment(1);
            render_via_commands::<_, SEGMENT_MAX_COMMANDS>(
                target,
                DISPLAY_WIDTH,
                DISPLAY_HEIGHT,
                |sink| {
                    draw_body(sink, org, p);
                },
            );
        }
        if g.len >= 1 {
            let p = g.segment(0);
            let heading = g.heading();
            render_via_commands::<_, SEGMENT_MAX_COMMANDS>(
                target,
                DISPLAY_WIDTH,
                DISPLAY_HEIGHT,
                |sink| {
                    draw_head(sink, org, p, heading);
                },
            );
        }
    }

    // Gate just opened.
    if g.lvl_complete && !prev_complete {
        draw_gate(target, g, org);
    }

    draw_hud(target, g, best);
}

#[cfg(test)]
mod uncleworm_command_pipeline_tests {
    use core::convert::Infallible;
    use core::fmt::Write;

    use embedded_graphics::Pixel;
    use embedded_graphics::geometry::OriginDimensions;
    use supren_render::command_count_for;

    use super::*;

    const FB_BYTES: usize = DISPLAY_WIDTH as usize * DISPLAY_HEIGHT as usize / 2 * 3;

    struct FakeFramebuf {
        bytes: [u8; FB_BYTES],
    }

    impl FakeFramebuf {
        fn new() -> Self {
            Self {
                bytes: [0u8; FB_BYTES],
            }
        }
    }

    impl DrawTarget for FakeFramebuf {
        type Color = Rgb444;
        type Error = Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Self::Color>>,
        {
            for Pixel(point, color) in pixels {
                if point.x < 0
                    || point.y < 0
                    || point.x >= DISPLAY_WIDTH
                    || point.y >= DISPLAY_HEIGHT
                {
                    continue;
                }
                let index = point.y as usize * DISPLAY_WIDTH as usize + point.x as usize;
                let off = index / 2 * 3;
                let r = color.r();
                let g = color.g();
                let b = color.b();
                if index & 1 == 0 {
                    self.bytes[off] = r << 4 | g;
                    self.bytes[off + 1] = (self.bytes[off + 1] & 15) | b << 4;
                } else {
                    self.bytes[off + 1] = (self.bytes[off + 1] & 0xf0) | r;
                    self.bytes[off + 2] = g << 4 | b;
                }
            }
            Ok(())
        }
    }

    impl OriginDimensions for FakeFramebuf {
        fn size(&self) -> Size {
            Size::new(DISPLAY_WIDTH as u32, DISPLAY_HEIGHT as u32)
        }
    }

    impl RawPixelBytes for FakeFramebuf {
        fn as_mut_rgb444_bytes(&mut self) -> &mut [u8] {
            &mut self.bytes
        }
        fn width_px(&self) -> usize {
            DISPLAY_WIDTH as usize
        }
    }

    /// Verbatim copy of the pre-migration `render`/`render_step` bodies.
    mod direct {
        use super::*;

        pub fn draw_hud<D: DrawTarget<Color = Rgb444>>(target: &mut D, g: &UncleWorm, best: u32) {
            HUD.into_styled(fill(TOKYO_BG)).draw(target).ok();
            let y = HUD.top_left.y + 13;
            let bright = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
            let dim = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
            let mut txt: String<20> = String::new();
            let _ = write!(txt, "SCORE {}", g.score);
            draw_text(target, &txt, Point::new(6, y), bright, Alignment::Left);
            let mut txt: String<16> = String::new();
            let _ = write!(txt, "LEVEL {}", g.level);
            draw_text(
                target,
                &txt,
                Point::new(DISPLAY_WIDTH / 2, y),
                dim,
                Alignment::Center,
            );
            let mut txt: String<16> = String::new();
            let _ = write!(txt, "BEST {}", best.max(g.score));
            draw_text(
                target,
                &txt,
                Point::new(DISPLAY_WIDTH - 6, y),
                dim,
                Alignment::Right,
            );
        }

        pub fn draw_gate<D: DrawTarget<Color = Rgb444>>(target: &mut D, g: &UncleWorm, org: Point) {
            if !g.lvl_complete {
                return;
            }
            let w = g.wall_px() as i32;
            let (glo, ghi) = g.gate();
            Rectangle::new(
                org + Point::new(glo as i32, 0),
                Size::new((ghi - glo) as u32, w as u32),
            )
            .into_styled(fill(FIELD))
            .draw(target)
            .ok();
        }

        pub fn draw_apple_at<D: DrawTarget<Color = Rgb444>>(target: &mut D, org: Point, a: Apple) {
            draw_apple(target, at(org, (a.cx, a.cy)), a.radius());
        }

        pub fn draw_worm<D: DrawTarget<Color = Rgb444>>(target: &mut D, g: &UncleWorm, org: Point) {
            for i in (1..g.len).rev() {
                draw_body(target, org, g.segment(i));
            }
            if g.len >= 1 {
                draw_head(target, org, g.segment(0), g.heading());
            }
        }

        pub fn draw_game_over<D: DrawTarget<Color = Rgb444>>(target: &mut D, g: &UncleWorm) {
            let (pw, ph): (u32, u32) = (150, 78);
            let px = BOARD.top_left.x + (BOARD.size.width as i32 - pw as i32) / 2;
            let py = BOARD.top_left.y + (BOARD.size.height as i32 - ph as i32) / 2;
            let panel = Rectangle::new(Point::new(px, py), Size::new(pw, ph));
            panel.into_styled(fill(TOKYO_BG)).draw(target).ok();
            panel
                .into_styled(
                    PrimitiveStyleBuilder::new()
                        .stroke_color(WORM)
                        .stroke_width(2)
                        .build(),
                )
                .draw(target)
                .ok();
            draw_text(
                target,
                "GAME OVER",
                Point::new(px + pw as i32 / 2, py + 34),
                MultiMonoTextStyle::new(TITLE_FONT, WORM_HEAD),
                Alignment::Center,
            );
            let mut sc: String<24> = String::new();
            let _ = write!(sc, "SCORE {}  LVL {}", g.score, g.level);
            draw_text(
                target,
                &sc,
                Point::new(px + pw as i32 / 2, py + ph as i32 - 12),
                MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
                Alignment::Center,
            );
        }

        pub fn render<D: DrawTarget<Color = Rgb444>>(target: &mut D, g: &UncleWorm, best: u32) {
            draw_hud(target, g, best);
            let org = BOARD.top_left;
            BOARD.into_styled(fill(WALL)).draw(target).ok();
            let w = g.wall_px() as i32;
            let iw = (BOARD_W as i32 - 2 * w) as u32;
            let ih = (BOARD_H as i32 - 2 * w) as u32;
            let itl = org + Point::new(w, w);
            Rectangle::new(itl - Point::new(2, 2), Size::new(iw + 4, ih + 4))
                .into_styled(fill(WALL_EDGE))
                .draw(target)
                .ok();
            Rectangle::new(itl, Size::new(iw, ih))
                .into_styled(fill(FIELD))
                .draw(target)
                .ok();
            draw_gate(target, g, org);
            if let Some(a) = g.apple() {
                draw_apple_at(target, org, a);
            }
            draw_worm(target, g, org);
            if g.game_over {
                draw_game_over(target, g);
            }
        }
    }

    fn assert_matches_direct(g: &UncleWorm, best: u32) {
        let mut direct = FakeFramebuf::new();
        direct::render(&mut direct, g, best);
        let mut via_commands = FakeFramebuf::new();
        render(&mut via_commands, g, best);
        assert!(
            direct.bytes.iter().eq(via_commands.bytes.iter()),
            "command-pipeline UncleWorm render must match the direct-draw path exactly"
        );
    }

    #[test]
    fn fresh_game_matches_direct_draw_pixel_for_pixel() {
        let g = UncleWorm::new(0);
        assert_matches_direct(&g, 999);
    }

    #[test]
    fn game_over_matches_direct_draw_pixel_for_pixel() {
        let mut g = UncleWorm::new(1);
        g.game_over = true;
        g.score = 12345;
        g.level = 9;
        assert_matches_direct(&g, 54321);
    }

    #[test]
    fn lvl_complete_gate_matches_direct_draw_pixel_for_pixel() {
        let mut g = UncleWorm::new(2);
        g.lvl_complete = true;
        assert_matches_direct(&g, 100);
    }

    #[test]
    fn split_overlay_matches_direct_draw_across_strip_boundaries() {
        let mut game = UncleWorm::new(1);
        game.game_over = true;
        game.score = 999_999;
        game.level = 9;
        let mut expected = FakeFramebuf::new();
        direct::render(&mut expected, &game, 54321);
        let stride = DISPLAY_WIDTH as usize / 2 * 3;
        for strip_height in [7, 32] {
            let mut bytes = [0u8; DISPLAY_WIDTH as usize * 32 / 2 * 3];
            for y0 in (0..DISPLAY_HEIGHT as usize).step_by(strip_height) {
                let height = strip_height.min(DISPLAY_HEIGHT as usize - y0);
                bytes.fill(0);
                let mut target = supren_render::WindowedTarget::new(
                    &mut bytes[..height * stride],
                    DISPLAY_WIDTH as usize,
                    height,
                    y0 as i32,
                    DISPLAY_WIDTH,
                    DISPLAY_HEIGHT,
                );
                render(&mut target, &game, 54321);
                assert_eq!(
                    &bytes[..height * stride],
                    &expected.bytes[y0 * stride..(y0 + height) * stride],
                    "strip y={y0}, height={height}"
                );
            }
        }
    }

    // ── Command-count measurements — never guess a *_MAX_COMMANDS bound ──

    const PROBE_CAPACITY: usize = 4096;

    #[test]
    fn split_hud_batches_cover_full_counter_ranges_and_match_pixels() {
        for digit in b'0'..=b'9' {
            let text = |prefix: &str, digits: usize| {
                let mut value: String<20> = String::new();
                value.push_str(prefix).unwrap();
                for _ in 0..digits {
                    value.push(digit as char).unwrap();
                }
                value
            };
            let score = text("SCORE ", 10);
            let level = text("LEVEL ", 5);
            let best = text("BEST ", 10);
            let style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
            let first = 1 + command_count_for::<PROBE_CAPACITY>(|sink| {
                draw_text(sink, &score, Point::new(6, 15), style, Alignment::Left);
            });
            let second = command_count_for::<PROBE_CAPACITY>(|sink| {
                draw_text(sink, &level, Point::new(120, 15), style, Alignment::Center);
                draw_text(sink, &best, Point::new(234, 15), style, Alignment::Right);
            });
            assert!(
                first <= HUD_MAX_COMMANDS,
                "score digit={digit} count={first}"
            );
            assert!(
                second <= HUD_MAX_COMMANDS,
                "level/best digit={digit} count={second}"
            );
        }
        for score in [0, 999_999, u32::MAX] {
            let mut game = UncleWorm::new(0);
            game.score = score;
            game.level = u16::MAX;
            let mut expected = FakeFramebuf::new();
            let mut actual = FakeFramebuf::new();
            direct::draw_hud(&mut expected, &game, u32::MAX);
            draw_hud(&mut actual, &game, u32::MAX);
            assert_eq!(actual.bytes, expected.bytes);
        }
    }

    #[test]
    fn hud_command_count_is_known_and_bounded() {
        let mut g = UncleWorm::new(0);
        g.score = 999_999;
        g.level = 9999;
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            direct::draw_hud(sink, &g, 999999);
        });
        assert!(
            count <= HUD_MAX_COMMANDS,
            "Uncle Worm HUD produced {count} commands — re-measure and update \
             HUD_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn board_frame_command_count_is_known_and_bounded() {
        let g = UncleWorm::new(0);
        let org = BOARD.top_left;
        let w = g.wall_px() as i32;
        let iw = (BOARD_W as i32 - 2 * w) as u32;
        let ih = (BOARD_H as i32 - 2 * w) as u32;
        let itl = org + Point::new(w, w);
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            BOARD.into_styled(fill(WALL)).draw(sink).ok();
            Rectangle::new(itl - Point::new(2, 2), Size::new(iw + 4, ih + 4))
                .into_styled(fill(WALL_EDGE))
                .draw(sink)
                .ok();
            Rectangle::new(itl, Size::new(iw, ih))
                .into_styled(fill(FIELD))
                .draw(sink)
                .ok();
        });
        assert!(
            count <= BOARD_FRAME_MAX_COMMANDS,
            "Uncle Worm board frame produced {count} commands — re-measure and \
             update BOARD_FRAME_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn segment_command_count_is_known_and_bounded() {
        let body = command_count_for::<PROBE_CAPACITY>(|sink| {
            draw_body(sink, Point::new(0, 0), (0, 0));
        });
        let head = command_count_for::<PROBE_CAPACITY>(|sink| {
            draw_head(sink, Point::new(0, 0), (0, 0), (256, 0));
        });
        let count = body.max(head);
        assert!(
            count <= SEGMENT_MAX_COMMANDS,
            "an Uncle Worm segment produced {count} commands — re-measure and \
             update SEGMENT_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn apple_command_count_is_known_and_bounded() {
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            draw_apple(sink, Point::new(0, 0), 12);
        });
        assert!(
            count <= APPLE_MAX_COMMANDS,
            "Uncle Worm's apple produced {count} commands — re-measure and \
             update APPLE_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn game_over_command_count_is_known_and_bounded() {
        // Worst-case score/level text, not the fresh-game default (0/0) —
        // a short "SCORE 0  LVL 0" undersells the real cost.
        let mut g = UncleWorm::new(0);
        g.score = 999_999;
        g.level = 9999;
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            direct::draw_game_over(sink, &g);
        });
        let header = command_count_for::<PROBE_CAPACITY>(|sink| draw_game_over_header(sink));
        let score = command_count_for::<PROBE_CAPACITY>(|sink| draw_game_over_score(sink, &g));
        assert!((1..=GAME_OVER_MAX_COMMANDS).contains(&header));
        assert!((1..=GAME_OVER_MAX_COMMANDS).contains(&score));
        assert_eq!(header + score, count);
        g.score = u32::MAX;
        g.level = u16::MAX;
        let score = command_count_for::<PROBE_CAPACITY>(|sink| draw_game_over_score(sink, &g));
        assert!(score <= GAME_OVER_MAX_COMMANDS);
    }
}
