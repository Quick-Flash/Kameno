/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Uncle Worm's look — a dark, high-contrast "aquarium": a bright aqua worm
//! and ripe orange apples on a deep teal field. Its own identity, distinct
//! from tetris's bevels, snake's grid of rounded green cells, and 2048's
//! tiles. Also the flat pixel-block title and a little worm for the menus.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{Circle, PrimitiveStyle, Rectangle, RoundedRectangle};
use embedded_graphics::text::Alignment;
use multi_mono_font::MultiMonoTextStyle;
use supren_no_panic::no_panic;
use supren_render::Rgb444;
use supren_render::text::draw_text;

use crate::ui::display::{TITLE_FONT, rgb444};

use crate::ui::game_theme::{DECOR_BLOCK, fill};

/// Deep midnight-teal playfield.
pub const FIELD: Rgb444 = rgb444(0x081319);
/// The wall that frames (and closes in on) the field, plus a lighter inner
/// edge that gives it a beveled, lit rim.
pub const WALL: Rgb444 = rgb444(0x1C3540);
pub const WALL_EDGE: Rgb444 = rgb444(0x2E5A6B);
/// The worm's flat body color and a brighter head.
pub const WORM: Rgb444 = rgb444(0x2FB894);
pub const WORM_HEAD: Rgb444 = rgb444(0x53E6BE);
/// Worm eye: a near-white sclera with a dark pupil, so the eyes read at any
/// heading (a bare dark dot vanished against the head at some angles).
pub const EYE_WHITE: Rgb444 = rgb444(0xF2FFFC);
pub const EYE: Rgb444 = rgb444(0x08201B);
/// Title text and its drop shadow.
const TITLE_SHADOW: Rgb444 = rgb444(0x0A2A22);
/// Apple body, a lighter inner sheen, a bright specular dot, leaf and stem.
pub const APPLE: Rgb444 = rgb444(0xE24A2C);
pub const APPLE_MID: Rgb444 = rgb444(0xF47A3C);
pub const APPLE_HI: Rgb444 = rgb444(0xFFD9A6);
pub const LEAF: Rgb444 = rgb444(0x66C24A);
pub const STEM: Rgb444 = rgb444(0x6B4A2A);

/// Height reserved for the bottom decoration on Uncle Worm's menus.
pub const DECOR_H: i32 = 3 * DECOR_BLOCK;

/// Draws a ripe, glossy apple of `radius` px centered at `c`: a shaded round
/// body (dark rim → lighter middle), a bright specular dot, a stem and a leaf.
/// Replaces the original's boxy notched apple — nicer and never invisible.
#[no_panic]
pub fn draw_apple<D>(target: &mut D, c: Point, radius: i16)
where
    D: DrawTarget<Color = Rgb444>,
{
    let d = (radius as i32 * 2).max(4);
    // Body: dark outer disc, lighter inner disc for a round, lit look.
    Circle::with_center(c, d as u32)
        .into_styled(PrimitiveStyle::with_fill(APPLE))
        .draw(target)
        .ok();
    let inner = (d * 3 / 4).max(3) as u32;
    Circle::with_center(c - Point::new(d / 12, d / 12), inner)
        .into_styled(PrimitiveStyle::with_fill(APPLE_MID))
        .draw(target)
        .ok();
    // Bright specular dot, upper-left.
    let hi = (d / 4).max(2) as u32;
    Circle::with_center(c - Point::new(d / 4, d / 4), hi)
        .into_styled(PrimitiveStyle::with_fill(APPLE_HI))
        .draw(target)
        .ok();
    // Stem + leaf poking out the top.
    let top = c.y - d / 2;
    let stem_w = (radius as i32 / 3).max(1) as u32;
    Rectangle::new(
        Point::new(c.x - stem_w as i32 / 2, top - 3),
        Size::new(stem_w, 5),
    )
    .into_styled(fill(STEM))
    .draw(target)
    .ok();
    let leaf = (radius as i32 / 2 + 1).max(2) as u32;
    Circle::new(Point::new(c.x + 1, top - 3), leaf)
        .into_styled(PrimitiveStyle::with_fill(LEAF))
        .draw(target)
        .ok();
}

/// One centered title line in the big font: a drop shadow, the bright word,
/// with `baseline_y` the text baseline.
#[no_panic]
fn title_line<D>(target: &mut D, text: &str, center_x: i32, baseline_y: i32)
where
    D: DrawTarget<Color = Rgb444>,
{
    draw_text(
        target,
        text,
        Point::new(center_x + 2, baseline_y + 2),
        MultiMonoTextStyle::new(TITLE_FONT, TITLE_SHADOW),
        Alignment::Center,
    );
    draw_text(
        target,
        text,
        Point::new(center_x, baseline_y),
        MultiMonoTextStyle::new(TITLE_FONT, WORM_HEAD),
        Alignment::Center,
    );
}

/// The "UNCLE WORM" logo: two clean lines of the big font (all letters, no
/// tetris blocks) with a drop shadow and a worm-green accent bar under it.
/// `baseline_y` is the baseline of the first line.
#[no_panic]
pub fn draw_uncle_title<D>(target: &mut D, center_x: i32, baseline_y: i32)
where
    D: DrawTarget<Color = Rgb444>,
{
    title_line(target, "UNCLE", center_x, baseline_y);
    title_line(target, "WORM", center_x, baseline_y + 22);
    // Accent bar under the word, echoing the worm's body color.
    RoundedRectangle::with_equal_corners(
        Rectangle::new(Point::new(center_x - 44, baseline_y + 30), Size::new(88, 4)),
        Size::new(2, 2),
    )
    .into_styled(PrimitiveStyle::with_fill(WORM))
    .draw(target)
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

#[no_panic]
pub fn draw_worm_decor<D>(target: &mut D, top_left: Point)
where
    D: DrawTarget<Color = Rgb444>,
{
    let blk = DECOR_BLOCK;
    let dot =
        |c: i8, r: i8| top_left + Point::new(c as i32 * blk + blk / 2, r as i32 * blk + blk / 2);
    let r = (blk / 2 + 1) as u32;
    for (i, &(c, r_)) in BODY.iter().enumerate() {
        let color = if i == BODY.len() - 1 { WORM_HEAD } else { WORM };
        let center = dot(c, r_);
        Circle::with_center(center, r)
            .into_styled(PrimitiveStyle::with_fill(color))
            .draw(target)
            .ok();
    }
    let ap = dot(DECOR_APPLE.0, DECOR_APPLE.1);
    draw_apple(target, ap, (blk / 2) as i16);
}
