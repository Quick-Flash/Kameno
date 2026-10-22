/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Generic grid-board geometry. A game that renders a `cols × rows` grid uses
//! this to fit the largest square cell that fits its framed region and center
//! it — so no board size is hardcoded and different games (or the same game at
//! different sizes) all render correctly. Games that aren't grid-based ignore
//! this entirely.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use supren_no_panic::no_panic;
use supren_render::Rgb444;

use super::game_theme::fill;

/// Where a `cols × rows` grid lands inside its framed region: the cell pitch
/// (largest that fits) and the centered origin.
#[derive(Clone, Copy)]
pub struct BoardGeometry {
    pub origin: Point,
    pub cell: i32,
    pub cols: i32,
    pub rows: i32,
}

impl BoardGeometry {
    /// Fits a `cols × rows` grid inside `region`, insetting 2px for the 1px
    /// frame stroke + 1px padding, then centering. (For the canonical tetris
    /// region and 10×20 this yields cell=13, origin=(10,46) — pixel-identical
    /// to the pre-refactor hardcoded geometry.)
    #[no_panic]
    pub fn inside(region: Rectangle, cols: i32, rows: i32) -> Self {
        Self::fit(region, cols, rows, 2)
    }

    /// Like `inside`, but with a custom `inset` (frame width + padding) — a
    /// game with a thicker, more visible border passes a larger value.
    #[no_panic]
    pub fn fit(region: Rectangle, cols: i32, rows: i32, inset: i32) -> Self {
        let area_w = region.size.width as i32 - 2 * inset;
        let area_h = region.size.height as i32 - 2 * inset;
        let cell = (area_w / cols).min(area_h / rows).max(1);
        let content_w = cols * cell;
        let content_h = rows * cell;
        let ox = region.top_left.x + inset + (area_w - content_w) / 2;
        let oy = region.top_left.y + inset + (area_h - content_h) / 2;
        Self {
            origin: Point::new(ox, oy),
            cell,
            cols,
            rows,
        }
    }

    /// Fits a `cols × rows` grid, then returns the geometry together with the
    /// rectangle of a `border`-thick frame that hugs the grid *exactly* (so
    /// the drawn edge lines up with the cells — no centering gap between the
    /// border and the outermost cells). The grid + border box is centered in
    /// `region`.
    #[no_panic]
    pub fn framed(region: Rectangle, cols: i32, rows: i32, border: i32) -> (Self, Rectangle) {
        let avail_w = region.size.width as i32 - 2 * border;
        let avail_h = region.size.height as i32 - 2 * border;
        let cell = (avail_w / cols.max(1)).min(avail_h / rows.max(1)).max(1);
        let content_w = cols * cell;
        let content_h = rows * cell;
        let box_w = content_w + 2 * border;
        let box_h = content_h + 2 * border;
        let box_x = region.top_left.x + (region.size.width as i32 - box_w) / 2;
        let box_y = region.top_left.y + (region.size.height as i32 - box_h) / 2;
        let geo = Self {
            origin: Point::new(box_x + border, box_y + border),
            cell,
            cols,
            rows,
        };
        let frame = Rectangle::new(
            Point::new(box_x, box_y),
            Size::new(box_w as u32, box_h as u32),
        );
        (geo, frame)
    }

    /// The exact grid content rectangle (no border).
    #[no_panic]
    pub fn content_rect(&self) -> Rectangle {
        Rectangle::new(
            self.origin,
            Size::new(
                (self.cols * self.cell) as u32,
                (self.rows * self.cell) as u32,
            ),
        )
    }

    /// Beveled-block size for a cell — 1px smaller than the pitch, for the grid gap.
    #[no_panic]
    pub fn block(&self) -> u32 {
        (self.cell - 1).max(1) as u32
    }

    /// Top-left pixel of a grid cell.
    #[no_panic]
    pub fn cell_point(&self, col: i32, row: i32) -> Point {
        self.origin + Point::new(col * self.cell, row * self.cell)
    }
}

/// Faint cell grid inside a board, drawn under the blocks — makes cell
/// positions easier to judge. Shared by every grid game.
#[no_panic]
pub fn draw_grid<D>(target: &mut D, geo: &BoardGeometry, color: Rgb444)
where
    D: DrawTarget<Color = Rgb444>,
{
    let h = (geo.rows * geo.cell - 1) as u32;
    let w = (geo.cols * geo.cell - 1) as u32;
    for i in 1..geo.cols {
        Rectangle::new(
            geo.origin + Point::new(i * geo.cell - 1, 0),
            Size::new(1, h),
        )
        .into_styled(fill(color))
        .draw(target)
        .ok();
    }
    for j in 1..geo.rows {
        Rectangle::new(
            geo.origin + Point::new(0, j * geo.cell - 1),
            Size::new(w, 1),
        )
        .into_styled(fill(color))
        .draw(target)
        .ok();
    }
}
