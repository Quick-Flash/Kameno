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

use core::fmt::Write;

use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{Circle, PrimitiveStyle, PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::text::{Alignment, Text};
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use heapless::String;
use matrix_gui::prelude::*;
use multi_mono_font::MultiMonoTextStyle;
use supren_games::UncleWorm;
use supren_games::uncleworm::{Apple, BOARD_H, BOARD_W, WORM_R};

use crate::ui::display::TITLE_FONT;
use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG};
use crate::ui::pages::game_theme::fill;
use crate::ui::pages::uncleworm_theme::{
    EYE, EYE_WHITE, FIELD, WALL, WALL_EDGE, WORM, WORM_HEAD, draw_apple,
};

// Compact HUD strip, then the board filling the rest (BOARD_W × BOARD_H px).
matrix_gui::free_form_region!(RegionId, (HUD, 0, 2, 240, 18), (BOARD, 0, 20, 240, 300),);

/// The worm tube's diameter (px). The head is drawn the *same* size as the
/// body so that, when the head moves on and its cell is repainted as body,
/// nothing of the old head is left behind (no bright halo trail).
const DOT: u32 = (WORM_R * 2 + 1) as u32;

/// Board-space pixel point → screen point.
fn at(org: Point, p: (i16, i16)) -> Point {
    org + Point::new(p.0 as i32, p.1 as i32)
}

/// A single flat filled disc. Successive trail discs are ~3px apart but ~9px
/// wide, so they overlap into one continuous, smooth tube — and being one flat
/// color the overlaps are invisible (no "stacked circles" seams).
fn draw_disc<D>(ui: &mut Ui<'_, D, Rgb565>, c: Point, dia: u32, color: Rgb565)
where
    D: DrawTarget<Color = Rgb565>,
{
    ui.draw(&Circle::with_center(c, dia).into_styled(PrimitiveStyle::with_fill(color)))
        .ok();
}

/// A body segment at trail point `p`.
fn draw_body<D>(ui: &mut Ui<'_, D, Rgb565>, org: Point, p: (i16, i16))
where
    D: DrawTarget<Color = Rgb565>,
{
    draw_disc(ui, at(org, p), DOT, WORM);
}

/// The head at `p`, with two eyes oriented along `heading` (dx,dy ×256).
fn draw_head<D>(ui: &mut Ui<'_, D, Rgb565>, org: Point, p: (i16, i16), heading: (i32, i32))
where
    D: DrawTarget<Color = Rgb565>,
{
    let c = at(org, p);
    draw_disc(ui, c, DOT, WORM_HEAD);
    // Two eyes near the front: a white sclera outlining a dark pupil, so the
    // eyes read at *any* heading (a bare dark dot vanished against the head).
    // Offsets are computed from the unit heading with proper rounding — plain
    // integer division truncated toward zero, which made the two eyes land
    // asymmetrically (or on top of each other) at off-axis angles. They're
    // kept fully inside the head disc so that, when the head is later
    // repainted as a same-size body disc, no eye pixels are stranded beside
    // the tube.
    let (hx, hy) = heading; // unit heading × 256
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
        // 2px out to each side (perpendicular), pupil nudged 1px forward.
        let base = c + Point::new(rnd(perp_x * 2 * s), rnd(perp_y * 2 * s));
        ui.draw(&Circle::with_center(base, 3).into_styled(PrimitiveStyle::with_fill(EYE_WHITE)))
            .ok();
        ui.draw(
            &Circle::with_center(base + along(1), 2).into_styled(PrimitiveStyle::with_fill(EYE)),
        )
        .ok();
    }
}

/// Whether the apple lies close enough to `p` that a disc-clear at `p` would
/// nick it (and it must be repainted).
fn near_apple(p: (i16, i16), a: Apple) -> bool {
    let dx = (p.0 - a.cx) as i32;
    let dy = (p.1 - a.cy) as i32;
    let thr = a.radius() as i32 + DOT as i32;
    dx * dx + dy * dy < thr * thr
}

/// Clears the box a vacated disc occupied back to the field color.
fn clear_dot<D>(ui: &mut Ui<'_, D, Rgb565>, org: Point, p: (i16, i16))
where
    D: DrawTarget<Color = Rgb565>,
{
    let pad = DOT as i32 + 2;
    let c = at(org, p);
    ui.draw(
        &Rectangle::new(
            c - Point::new(pad / 2, pad / 2),
            Size::new(pad as u32, pad as u32),
        )
        .into_styled(fill(FIELD)),
    )
    .ok();
}

/// Erases the box the apple (body + stem + leaf) occupies back to the field,
/// clamped to the interior so it can never nick a wall (which wouldn't be
/// repainted in the incremental path).
fn clear_apple<D>(ui: &mut Ui<'_, D, Rgb565>, org: Point, a: Apple, w: i32)
where
    D: DrawTarget<Color = Rgb565>,
{
    let r = a.radius() as i32;
    let x0 = (a.cx as i32 - r - 4).max(w);
    let y0 = (a.cy as i32 - r - 12).max(w);
    let x1 = (a.cx as i32 + r + 4).min(BOARD_W as i32 - w);
    let y1 = (a.cy as i32 + r + 6).min(BOARD_H as i32 - w);
    if x1 > x0 && y1 > y0 {
        ui.draw(
            &Rectangle::new(
                org + Point::new(x0, y0),
                Size::new((x1 - x0) as u32, (y1 - y0) as u32),
            )
            .into_styled(fill(FIELD)),
        )
        .ok();
    }
}

/// The HUD line: SCORE left, LEVEL center, BEST right.
fn draw_hud<D>(ui: &mut Ui<'_, D, Rgb565>, g: &UncleWorm, best: u32)
where
    D: DrawTarget<Color = Rgb565>,
{
    let hud = HUD.rectangle();
    ui.draw(&hud.into_styled(fill(TOKYO_BG))).ok();
    let y = hud.top_left.y + 13;
    let bright = MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG);
    let dim = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
    let mut txt: String<20> = String::new();
    let _ = write!(txt, "SCORE {}", g.score);
    ui.draw(&Text::with_alignment(
        &txt,
        Point::new(6, y),
        bright,
        Alignment::Left,
    ))
    .ok();
    let mut txt: String<16> = String::new();
    let _ = write!(txt, "LEVEL {}", g.level);
    ui.draw(&Text::with_alignment(
        &txt,
        Point::new(DISPLAY_WIDTH / 2, y),
        dim,
        Alignment::Center,
    ))
    .ok();
    let mut txt: String<16> = String::new();
    let _ = write!(txt, "BEST {}", best.max(g.score));
    ui.draw(&Text::with_alignment(
        &txt,
        Point::new(DISPLAY_WIDTH - 6, y),
        dim,
        Alignment::Right,
    ))
    .ok();
}

/// Draws the top gate opening (field-colored gap through the top wall) when
/// the level is cleared.
fn draw_gate<D>(ui: &mut Ui<'_, D, Rgb565>, g: &UncleWorm, org: Point)
where
    D: DrawTarget<Color = Rgb565>,
{
    if !g.lvl_complete {
        return;
    }
    let w = g.wall_px() as i32;
    let (glo, ghi) = g.gate();
    ui.draw(
        &Rectangle::new(
            org + Point::new(glo as i32, 0),
            Size::new((ghi - glo) as u32, w as u32),
        )
        .into_styled(fill(FIELD)),
    )
    .ok();
}

fn draw_apple_at<D>(ui: &mut Ui<'_, D, Rgb565>, org: Point, a: Apple)
where
    D: DrawTarget<Color = Rgb565>,
{
    draw_apple(ui, at(org, (a.cx, a.cy)), a.radius());
}

fn draw_worm<D>(ui: &mut Ui<'_, D, Rgb565>, g: &UncleWorm, org: Point)
where
    D: DrawTarget<Color = Rgb565>,
{
    // Body from tail to neck, then the head (with eyes) on top.
    for i in (1..g.len).rev() {
        draw_body(ui, org, g.segment(i));
    }
    if g.len >= 1 {
        draw_head(ui, org, g.segment(0), g.heading());
    }
}

fn draw_game_over<D>(ui: &mut Ui<'_, D, Rgb565>, g: &UncleWorm)
where
    D: DrawTarget<Color = Rgb565>,
{
    let board = BOARD.rectangle();
    let (pw, ph): (u32, u32) = (150, 78);
    let px = board.top_left.x + (board.size.width as i32 - pw as i32) / 2;
    let py = board.top_left.y + (board.size.height as i32 - ph as i32) / 2;
    let panel = Rectangle::new(Point::new(px, py), Size::new(pw, ph));
    ui.draw(&panel.into_styled(fill(TOKYO_BG))).ok();
    ui.draw(
        &panel.into_styled(
            PrimitiveStyleBuilder::new()
                .stroke_color(WORM)
                .stroke_width(2)
                .build(),
        ),
    )
    .ok();
    ui.draw(&Text::with_alignment(
        "GAME OVER",
        Point::new(px + pw as i32 / 2, py + 34),
        MultiMonoTextStyle::new(TITLE_FONT, WORM_HEAD),
        Alignment::Center,
    ))
    .ok();
    let mut sc: String<24> = String::new();
    let _ = write!(sc, "SCORE {}  LVL {}", g.score, g.level);
    ui.draw(&Text::with_alignment(
        &sc,
        Point::new(px + pw as i32 / 2, py + ph as i32 - 12),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    ))
    .ok();
}

/// Full page draw — HUD, walls, field, gate, apple, and the whole worm. Used
/// on page entry, a new game, and level changes.
pub fn render<D>(ui: &mut Ui<'_, D, Rgb565>, g: &UncleWorm, best: u32)
where
    D: DrawTarget<Color = Rgb565>,
{
    draw_hud(ui, g, best);

    let board = BOARD.rectangle();
    let org = board.top_left;
    // Wall = border; a lit inner rim; then the field.
    ui.draw(&board.into_styled(fill(WALL))).ok();
    let w = g.wall_px() as i32;
    let iw = (BOARD_W as i32 - 2 * w) as u32;
    let ih = (BOARD_H as i32 - 2 * w) as u32;
    let itl = org + Point::new(w, w);
    ui.draw(
        &Rectangle::new(itl - Point::new(2, 2), Size::new(iw + 4, ih + 4))
            .into_styled(fill(WALL_EDGE)),
    )
    .ok();
    ui.draw(&Rectangle::new(itl, Size::new(iw, ih)).into_styled(fill(FIELD)))
        .ok();
    draw_gate(ui, g, org);

    if let Some(a) = g.apple() {
        draw_apple_at(ui, org, a);
    }
    draw_worm(ui, g, org);

    if g.game_over {
        draw_game_over(ui, g);
    }
}

/// Applies a single step's delta to the persistent framebuffer: clear the
/// vacated tail (if the worm didn't grow), repair the trailing discs the clear
/// may have clipped, repaint the old head as body, draw the new head, refresh
/// the apple, keep the gate open, and redraw the HUD. O(1) per step (the
/// O(len) worm repaint only runs on the rare step an apple is eaten).
#[allow(clippy::too_many_arguments)]
pub fn render_step<D>(
    ui: &mut Ui<'_, D, Rgb565>,
    g: &UncleWorm,
    cleared: Option<(i16, i16)>,
    prev_apple: Option<Apple>,
    prev_complete: bool,
    best: u32,
) where
    D: DrawTarget<Color = Rgb565>,
{
    if g.game_over {
        draw_game_over(ui, g);
        return;
    }
    let board = BOARD.rectangle();
    let org = board.top_left;
    let apple = g.apple();

    // A full local rebuild (apple, then the whole worm on top) is needed when
    // the apple changed — or when the vacated tail was covering the apple, so
    // clearing it punched a hole we must refill *under* the crossing body.
    let mut full = apple != prev_apple;
    if let Some(tail) = cleared
        && !g.occupied(tail)
    {
        clear_dot(ui, org, tail);
        if apple.is_some_and(|a| near_apple(tail, a)) {
            full = true;
        }
    }

    if full {
        if apple != prev_apple
            && let Some(old) = prev_apple
        {
            clear_apple(ui, org, old, g.wall_px() as i32);
        }
        // Apple first (underneath), then the whole worm over it — so an apple
        // that spawns beneath the body sits behind it, as it should.
        if let Some(a) = apple {
            draw_apple_at(ui, org, a);
        }
        draw_worm(ui, g, org);
    } else {
        // Incremental: repair the trailing discs the tail-clear may have
        // nicked, repaint the old head as body, and draw the new head.
        if let Some(tail) = cleared
            && !g.occupied(tail)
        {
            for k in 1..=3 {
                if g.len >= k {
                    draw_body(ui, org, g.segment(g.len - k));
                }
            }
        }
        if g.len >= 2 {
            draw_body(ui, org, g.segment(1));
        }
        if g.len >= 1 {
            draw_head(ui, org, g.segment(0), g.heading());
        }
    }

    // Gate just opened.
    if g.lvl_complete && !prev_complete {
        draw_gate(ui, g, org);
    }

    draw_hud(ui, g, best);
}
