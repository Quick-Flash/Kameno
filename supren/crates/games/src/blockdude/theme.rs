/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Block Dude's look — the original Block Dude CE artwork (brick walls, wooden
//! crates, an exit door, and the dude), blitted as 16×16 tiles. Sprite pixel
//! data and attribution live in [`super::art`]. This module adds the
//! blit helpers plus the menu title and a small decorative scene.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::raw::RawU16;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::text::Alignment;
use multi_mono_font::MultiMonoTextStyle;
use supren_no_panic::no_panic;
use supren_render::Rgb444;
use supren_render::text::draw_text;

use super::art::{DUDE_L, DUDE_R, TILE_BLOCK, TILE_DOOR, TILE_W, TILE_WALL};
use crate::ui::display::{TITLE_FONT, rgb444};

use super::{BLOCK, DOOR, WALL};

/// Tile side in pixels (matches the sprite art).
pub const TILE: i32 = TILE_W as i32;
/// Empty-tile background (also baked behind every sprite's transparent pixels).
pub const SKY: Rgb444 = rgb444(0x0E1626);
/// Menu accent (a warm brick gold).
pub const ACCENT: Rgb444 = rgb444(0xE3D245);
/// Title drop-shadow.
const SHADOW: Rgb444 = rgb444(0x4E282E);

/// Blits a raw 16×16 packed RGB444 sprite at `tl`.
#[no_panic]
fn blit<D>(target: &mut D, tl: Point, data: &'static [u8])
where
    D: DrawTarget<Color = Rgb444>,
{
    let area = Rectangle::new(tl, Size::new(TILE_W, TILE_W));
    let pairs = data.as_chunks::<3>().0;
    let colors = (0..(TILE_W * TILE_W) as usize).map(|x| {
        Rgb444::from(RawU16::new(supren_render::raw_pixels::read_rgb444(
            pairs, x,
        )))
    });
    target.fill_contiguous(&area, colors).ok();
}

/// Draws the map tile `t` at `tl`. `EMPTY` is left to the caller (SKY fill).
#[no_panic]
pub fn draw_tile<D>(target: &mut D, tl: Point, t: u8)
where
    D: DrawTarget<Color = Rgb444>,
{
    match t {
        WALL => blit(target, tl, TILE_WALL),
        BLOCK => blit(target, tl, TILE_BLOCK),
        DOOR => blit(target, tl, TILE_DOOR),
        _ => {}
    }
}

/// Draws the dude at `tl`, facing right if `facing_right`.
#[no_panic]
pub fn draw_dude<D>(target: &mut D, tl: Point, facing_right: bool)
where
    D: DrawTarget<Color = Rgb444>,
{
    blit(target, tl, if facing_right { DUDE_R } else { DUDE_L });
}

/// Draws the carried block at `tl` (reuses the crate tile).
#[no_panic]
pub fn draw_carried<D>(target: &mut D, tl: Point)
where
    D: DrawTarget<Color = Rgb444>,
{
    blit(target, tl, TILE_BLOCK);
}

/// The "BLOCK DUDE" title (real font, all letters) with a drop shadow,
/// centered on `center_x` with the first line's baseline at `baseline_y`.
#[no_panic]
pub fn draw_blockdude_title<D>(target: &mut D, center_x: i32, baseline_y: i32)
where
    D: DrawTarget<Color = Rgb444>,
{
    let mut line = |text: &str, y: i32| {
        draw_text(
            &mut *target,
            text,
            Point::new(center_x + 2, y + 2),
            MultiMonoTextStyle::new(TITLE_FONT, SHADOW),
            Alignment::Center,
        );
        draw_text(
            &mut *target,
            text,
            Point::new(center_x, y),
            MultiMonoTextStyle::new(TITLE_FONT, ACCENT),
            Alignment::Center,
        );
    };
    line("BLOCK", baseline_y);
    line("DUDE", baseline_y + 22);
}

/// A little scene for the bottom of the menus: the dude beside a crate on a
/// brick floor, heading for the door. `top_left` is the scene's top-left.
#[no_panic]
pub fn draw_scene<D>(target: &mut D, top_left: Point)
where
    D: DrawTarget<Color = Rgb444>,
{
    let tile = |c: i32, r: i32| top_left + Point::new(c * TILE, r * TILE);
    for c in 0..7 {
        blit(target, tile(c, 1), TILE_WALL);
    }
    draw_dude(target, tile(1, 0), true);
    blit(target, tile(3, 0), TILE_BLOCK);
    blit(target, tile(5, 0), TILE_DOOR);
}

/// A compact controls reference for the pause screen, drawn from `top_left`
/// (three centered lines that fit the bottom decoration strip).
#[no_panic]
pub fn draw_pause_controls<D>(target: &mut D, top_left: Point)
where
    D: DrawTarget<Color = Rgb444>,
{
    use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TOKYO_FG};
    const LINES: [&str; 3] = [
        "L/R walk-climb    UP forward",
        "DOWN grab-drop    WHEEL undo/redo",
        "hold CTR pause",
    ];
    // Shifted up so the last line clears the screen bottom / page hint.
    draw_text(
        target,
        "CONTROLS",
        Point::new(DISPLAY_WIDTH / 2, top_left.y - 10),
        MultiMonoTextStyle::new(BODY_FONT, ACCENT),
        Alignment::Center,
    );
    for (i, line) in LINES.iter().enumerate() {
        draw_text(
            target,
            line,
            Point::new(DISPLAY_WIDTH / 2, top_left.y + 2 + i as i32 * 11),
            MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG),
            Alignment::Center,
        );
    }
}
