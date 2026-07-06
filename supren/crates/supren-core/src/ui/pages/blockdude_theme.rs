/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Block Dude's look — the original Block Dude CE artwork (brick walls, wooden
//! crates, an exit door, and the dude), blitted as 16×16 tiles. Sprite pixel
//! data and attribution live in [`super::blockdude_art`]. This module adds the
//! blit helpers plus the menu title and a small decorative scene.

use embedded_graphics::image::{Image, ImageRawBE};
use embedded_graphics::prelude::*;
use embedded_graphics::text::{Alignment, Text};
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use matrix_gui::prelude::*;
use multi_mono_font::MultiMonoTextStyle;

use super::blockdude_art::{DUDE_L, DUDE_R, TILE_BLOCK, TILE_DOOR, TILE_W, TILE_WALL};
use crate::ui::display::TITLE_FONT;

use supren_games::blockdude::{BLOCK, DOOR, WALL};

/// Tile side in pixels (matches the sprite art).
pub(crate) const TILE: i32 = TILE_W as i32;
/// Empty-tile background (also baked behind every sprite's transparent pixels).
pub(crate) const SKY: Rgb565 = rgb565!(0x0E1626);
/// Menu accent (a warm brick gold).
pub(crate) const ACCENT: Rgb565 = rgb565!(0xE3D245);
/// Title drop-shadow.
const SHADOW: Rgb565 = rgb565!(0x4E282E);

/// Blits a raw 16×16 RGB565-BE sprite at `tl`.
fn blit<D>(ui: &mut Ui<'_, D, Rgb565>, tl: Point, data: &'static [u8])
where
    D: DrawTarget<Color = Rgb565>,
{
    let raw = ImageRawBE::<Rgb565>::new(data, TILE_W);
    ui.draw(&Image::new(&raw, tl)).ok();
}

/// Draws the map tile `t` at `tl`. `EMPTY` is left to the caller (SKY fill).
pub(crate) fn draw_tile<D>(ui: &mut Ui<'_, D, Rgb565>, tl: Point, t: u8)
where
    D: DrawTarget<Color = Rgb565>,
{
    match t {
        WALL => blit(ui, tl, TILE_WALL),
        BLOCK => blit(ui, tl, TILE_BLOCK),
        DOOR => blit(ui, tl, TILE_DOOR),
        _ => {}
    }
}

/// Draws the dude at `tl`, facing right if `facing_right`.
pub(crate) fn draw_dude<D>(ui: &mut Ui<'_, D, Rgb565>, tl: Point, facing_right: bool)
where
    D: DrawTarget<Color = Rgb565>,
{
    blit(ui, tl, if facing_right { DUDE_R } else { DUDE_L });
}

/// Draws the carried block at `tl` (reuses the crate tile).
pub(crate) fn draw_carried<D>(ui: &mut Ui<'_, D, Rgb565>, tl: Point)
where
    D: DrawTarget<Color = Rgb565>,
{
    blit(ui, tl, TILE_BLOCK);
}

/// The "BLOCK DUDE" title (real font, all letters) with a drop shadow,
/// centered on `center_x` with the first line's baseline at `baseline_y`.
pub(crate) fn draw_blockdude_title<D>(ui: &mut Ui<'_, D, Rgb565>, center_x: i32, baseline_y: i32)
where
    D: DrawTarget<Color = Rgb565>,
{
    let line = |ui: &mut Ui<'_, D, Rgb565>, text: &str, y: i32| {
        ui.draw(&Text::with_alignment(
            text,
            Point::new(center_x + 2, y + 2),
            MultiMonoTextStyle::new(TITLE_FONT, SHADOW),
            Alignment::Center,
        ))
        .ok();
        ui.draw(&Text::with_alignment(
            text,
            Point::new(center_x, y),
            MultiMonoTextStyle::new(TITLE_FONT, ACCENT),
            Alignment::Center,
        ))
        .ok();
    };
    line(ui, "BLOCK", baseline_y);
    line(ui, "DUDE", baseline_y + 22);
}

/// A little scene for the bottom of the menus: the dude beside a crate on a
/// brick floor, heading for the door. `top_left` is the scene's top-left.
pub(crate) fn draw_scene<D>(ui: &mut Ui<'_, D, Rgb565>, top_left: Point)
where
    D: DrawTarget<Color = Rgb565>,
{
    let tile = |c: i32, r: i32| top_left + Point::new(c * TILE, r * TILE);
    for c in 0..7 {
        blit(ui, tile(c, 1), TILE_WALL);
    }
    draw_dude(ui, tile(1, 0), true);
    blit(ui, tile(3, 0), TILE_BLOCK);
    blit(ui, tile(5, 0), TILE_DOOR);
}

/// A compact controls reference for the pause screen, drawn from `top_left`
/// (three centered lines that fit the bottom decoration strip).
pub(crate) fn draw_pause_controls<D>(ui: &mut Ui<'_, D, Rgb565>, top_left: Point)
where
    D: DrawTarget<Color = Rgb565>,
{
    use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TOKYO_FG};
    const LINES: [&str; 3] = [
        "L/R walk-climb    UP forward",
        "DOWN grab-drop    WHEEL undo/redo",
        "hold CTR pause",
    ];
    // Shifted up so the last line clears the screen bottom / page hint.
    ui.draw(&Text::with_alignment(
        "CONTROLS",
        Point::new(DISPLAY_WIDTH / 2, top_left.y - 10),
        MultiMonoTextStyle::new(BODY_FONT, ACCENT),
        Alignment::Center,
    ))
    .ok();
    for (i, line) in LINES.iter().enumerate() {
        ui.draw(&Text::with_alignment(
            line,
            Point::new(DISPLAY_WIDTH / 2, top_left.y + 2 + i as i32 * 11),
            MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG),
            Alignment::Center,
        ))
        .ok();
    }
}
