/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Uncle Worm's look — a dark, high-contrast "aquarium": a bright aqua worm
//! and ripe orange apples on a deep teal field. Its own identity, distinct
//! from tetris's bevels, snake's grid of rounded green cells, and 2048's
//! tiles. Also the flat pixel-block title and a little worm for the menus.

use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{Circle, PrimitiveStyle, Rectangle, RoundedRectangle};
use embedded_graphics::text::{Alignment, Text};
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use matrix_gui::prelude::*;
use multi_mono_font::MultiMonoTextStyle;

use crate::ui::display::TITLE_FONT;

use super::game_theme::{DECOR_BLOCK, fill};

/// Deep midnight-teal playfield.
pub(crate) const FIELD: Rgb565 = rgb565!(0x081319);
/// The wall that frames (and closes in on) the field, plus a lighter inner
/// edge that gives it a beveled, lit rim.
pub(crate) const WALL: Rgb565 = rgb565!(0x1C3540);
pub(crate) const WALL_EDGE: Rgb565 = rgb565!(0x2E5A6B);
/// The worm's flat body color and a brighter head.
pub(crate) const WORM: Rgb565 = rgb565!(0x2FB894);
pub(crate) const WORM_HEAD: Rgb565 = rgb565!(0x53E6BE);
/// Worm eye: a near-white sclera with a dark pupil, so the eyes read at any
/// heading (a bare dark dot vanished against the head at some angles).
pub(crate) const EYE_WHITE: Rgb565 = rgb565!(0xF2FFFC);
pub(crate) const EYE: Rgb565 = rgb565!(0x08201B);
/// Title text and its drop shadow.
const TITLE_SHADOW: Rgb565 = rgb565!(0x0A2A22);
/// Apple body, a lighter inner sheen, a bright specular dot, leaf and stem.
pub(crate) const APPLE: Rgb565 = rgb565!(0xE24A2C);
pub(crate) const APPLE_MID: Rgb565 = rgb565!(0xF47A3C);
pub(crate) const APPLE_HI: Rgb565 = rgb565!(0xFFD9A6);
pub(crate) const LEAF: Rgb565 = rgb565!(0x66C24A);
pub(crate) const STEM: Rgb565 = rgb565!(0x6B4A2A);

/// Height reserved for the bottom decoration on Uncle Worm's menus.
pub(crate) const DECOR_H: i32 = 3 * DECOR_BLOCK;

/// Draws a ripe, glossy apple of `radius` px centered at `c`: a shaded round
/// body (dark rim → lighter middle), a bright specular dot, a stem and a leaf.
/// Replaces the original's boxy notched apple — nicer and never invisible.
pub(crate) fn draw_apple<D>(ui: &mut Ui<'_, D, Rgb565>, c: Point, radius: i16)
where
    D: DrawTarget<Color = Rgb565>,
{
    let d = (radius as i32 * 2).max(4);
    // Body: dark outer disc, lighter inner disc for a round, lit look.
    ui.draw(&Circle::with_center(c, d as u32).into_styled(PrimitiveStyle::with_fill(APPLE)))
        .ok();
    let inner = (d * 3 / 4).max(3) as u32;
    ui.draw(
        &Circle::with_center(c - Point::new(d / 12, d / 12), inner)
            .into_styled(PrimitiveStyle::with_fill(APPLE_MID)),
    )
    .ok();
    // Bright specular dot, upper-left.
    let hi = (d / 4).max(2) as u32;
    ui.draw(
        &Circle::with_center(c - Point::new(d / 4, d / 4), hi)
            .into_styled(PrimitiveStyle::with_fill(APPLE_HI)),
    )
    .ok();
    // Stem + leaf poking out the top.
    let top = c.y - d / 2;
    let stem_w = (radius as i32 / 3).max(1) as u32;
    ui.draw(
        &Rectangle::new(
            Point::new(c.x - stem_w as i32 / 2, top - 3),
            Size::new(stem_w, 5),
        )
        .into_styled(fill(STEM)),
    )
    .ok();
    let leaf = (radius as i32 / 2 + 1).max(2) as u32;
    ui.draw(
        &Circle::new(Point::new(c.x + 1, top - 3), leaf)
            .into_styled(PrimitiveStyle::with_fill(LEAF)),
    )
    .ok();
}

/// One centered title line in the big font: a drop shadow, the bright word,
/// with `baseline_y` the text baseline.
fn title_line<D>(ui: &mut Ui<'_, D, Rgb565>, text: &str, center_x: i32, baseline_y: i32)
where
    D: DrawTarget<Color = Rgb565>,
{
    ui.draw(&Text::with_alignment(
        text,
        Point::new(center_x + 2, baseline_y + 2),
        MultiMonoTextStyle::new(TITLE_FONT, TITLE_SHADOW),
        Alignment::Center,
    ))
    .ok();
    ui.draw(&Text::with_alignment(
        text,
        Point::new(center_x, baseline_y),
        MultiMonoTextStyle::new(TITLE_FONT, WORM_HEAD),
        Alignment::Center,
    ))
    .ok();
}

/// The "UNCLE WORM" logo: two clean lines of the big font (all letters, no
/// tetris blocks) with a drop shadow and a worm-green accent bar under it.
/// `baseline_y` is the baseline of the first line.
pub(crate) fn draw_uncle_title<D>(ui: &mut Ui<'_, D, Rgb565>, center_x: i32, baseline_y: i32)
where
    D: DrawTarget<Color = Rgb565>,
{
    title_line(ui, "UNCLE", center_x, baseline_y);
    title_line(ui, "WORM", center_x, baseline_y + 22);
    // Accent bar under the word, echoing the worm's body color.
    ui.draw(
        &RoundedRectangle::with_equal_corners(
            Rectangle::new(Point::new(center_x - 44, baseline_y + 30), Size::new(88, 4)),
            Size::new(2, 2),
        )
        .into_styled(PrimitiveStyle::with_fill(WORM)),
    )
    .ok();
}

/// A short winding worm (aqua body + a brighter head) creeping toward an
/// apple, for the bottom of Uncle Worm's menus. `(col,row)` on a 3-row grid,
/// head last.
const BODY: &[(i8, i8)] = &[
    (2, 2),
    (2, 1),
    (3, 1),
    (4, 1),
    (4, 2),
    (5, 2),
    (6, 2),
    (6, 1),
    (6, 0),
    (7, 0),
    (8, 0),
    (8, 1),
    (8, 2),
    (9, 2),
    (10, 2),
    (11, 2),
    (11, 1),
    (12, 1),
    (13, 1),
];
const DECOR_APPLE: (i8, i8) = (15, 1);

pub(crate) fn draw_worm_decor<D>(ui: &mut Ui<'_, D, Rgb565>, top_left: Point)
where
    D: DrawTarget<Color = Rgb565>,
{
    let blk = DECOR_BLOCK;
    let dot =
        |c: i8, r: i8| top_left + Point::new(c as i32 * blk + blk / 2, r as i32 * blk + blk / 2);
    let r = (blk / 2 + 1) as u32;
    for (i, &(c, r_)) in BODY.iter().enumerate() {
        let color = if i == BODY.len() - 1 { WORM_HEAD } else { WORM };
        let center = dot(c, r_);
        ui.draw(&Circle::with_center(center, r).into_styled(PrimitiveStyle::with_fill(color)))
            .ok();
    }
    let ap = dot(DECOR_APPLE.0, DECOR_APPLE.1);
    draw_apple(ui, ap, (blk / 2) as i16);
}
