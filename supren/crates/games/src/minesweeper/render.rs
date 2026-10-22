/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Minesweeper gameplay — a scrollable grid with cursor, HUD (mines/flags/time),
//! and overlays for win and loss. The viewport follows the cursor with a
//! one-cell scroll margin so the player always sees one tile ahead.
//! When `show_overlay` is false (player dismissed the end-of-game panel by
//! moving the cursor), the full board is visible for inspection; the HUD
//! becomes a colored status bar and the overlay panel is hidden.

use supren_no_panic::no_panic;
use supren_render::Rgb444;
use supren_render::text::PutText as _;
use supren_render::text::draw_text;

use crate::Minesweeper;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::text::Alignment;
use heapless::String;
use multi_mono_font::MultiMonoTextStyle;
use supren_render::{RawPixelBytes, render_via_commands};

use super::theme::{CELL_MINE, draw_cell, number_color};
use crate::ui::display::{
    BODY_FONT, DISPLAY_HEIGHT, DISPLAY_WIDTH, TITLE_FONT, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG,
};
use crate::ui::game_theme::fill;

const HUD: Rectangle = Rectangle::new(Point::new(0, 0), Size::new(240, 22));
const BOARD: Rectangle = Rectangle::new(Point::new(0, 22), Size::new(240, 298));

// Rendering overhaul Phase 4: Minesweeper's `draw_cell` is entirely plain
// axis-aligned `Rectangle::fill_solid` calls (no `RoundedRectangle`/
// `Circle`/`Image`) — the same cheap category as Tetris's blocks, the
// only one of the six games that's cheap this way from the start. The
// board loop batches *per row* (up to 40 cells at `MinesweeperOptions::
// MIN_CELL` = 6px, the smallest/densest zoom), not per cell and not the
// whole board, same reasoning as `tetris/render.rs`'s board loop.
// `render_cells` (the partial-redraw path used after a reveal/cursor
// move) batches per cell instead, since its caller-provided list length
// isn't bounded the same way a screen row is (a flood-fill reveal could
// touch many cells). Real measured counts (host build, worst-case
// inputs — large score/flag values, a `Custom` preset board at
// `MIN_CELL` zoom for row width): hud=254, board_bg=1, row(40
// cells)=308, arrows(3 simultaneous — up+down can never both be
// active at once at this board's max vertical scroll range)=33,
// cell(single)=8, end-game overlay (3-digit revealed/total text)=826.
// Overlay header and details now use separate batches in same draw order.
// Command-count tests check every batch; other bounds retain headroom.
const HUD_MAX_COMMANDS: usize = 340;
const BOARD_BG_MAX_COMMANDS: usize = 10;
const ROW_MAX_COMMANDS: usize = 420;
const ARROWS_MAX_COMMANDS: usize = 45;
const CELL_MAX_COMMANDS: usize = 20;
const OVERLAY_MAX_COMMANDS: usize = 600;

/// Full repaint of the minesweeper game — called on entry, after a reveal, or
/// after a cursor move. `now_ms` drives the live timer in the HUD.
/// `show_overlay` controls whether the end-of-game panel is drawn; when false
/// the HUD becomes a colored status bar and the board is fully visible.
#[inline(never)]
#[no_panic]
pub fn render<D>(target: &mut D, m: &Minesweeper, now_ms: u64, show_overlay: bool)
where
    D: DrawTarget<Color = Rgb444> + RawPixelBytes,
{
    render_hud(target, m, now_ms, show_overlay);
    render_board(target, m);

    if show_overlay {
        if m.won {
            render_win_overlay(target, m, now_ms);
        } else if m.game_over {
            render_game_over_overlay(target, m);
        }
    }
}

#[inline(never)]
#[no_panic]
pub fn render_hud<D>(target: &mut D, m: &Minesweeper, now_ms: u64, show_overlay: bool)
where
    D: RawPixelBytes,
{
    render_via_commands::<_, HUD_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
        // Browse mode: solid colored bar shows game result, full board visible.
        if (m.game_over || m.won) && !show_overlay {
            let bc = if m.game_over {
                CELL_MINE
            } else {
                number_color(2)
            };
            HUD.into_styled(fill(bc)).draw(sink).ok();
            let label = if m.game_over { "GAME OVER" } else { "YOU WIN!" };
            draw_text(
                sink,
                label,
                Point::new(DISPLAY_WIDTH / 2, HUD.top_left.y + 14),
                MultiMonoTextStyle::new(BODY_FONT, TOKYO_BG),
                Alignment::Center,
            );
            return;
        }

        HUD.into_styled(fill(TOKYO_BG)).draw(sink).ok();

        let elapsed_s = m.elapsed_ms(now_ms) / 1000;
        let mins = elapsed_s / 60;
        let secs = elapsed_s % 60;

        let mut left: String<24> = String::new();
        left.put("M:")
            .put_i32(i32::from(m.mines_remaining()))
            .put("/")
            .put_u32(u32::from(m.mines))
            .put("  F:")
            .put_u32(u32::from(m.flags));

        let mut right: String<20> = String::new();
        right
            .put_u32_zero_padded(mins as u32, 2)
            .put(":")
            .put_u32_zero_padded(secs as u32, 2);

        let y = HUD.top_left.y + 15;
        draw_text(
            sink,
            &left,
            Point::new(6, y),
            MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG),
            Alignment::Left,
        );
        draw_text(
            sink,
            &right,
            Point::new(DISPLAY_WIDTH - 6, y),
            MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
            Alignment::Right,
        );
    });
}

#[inline(never)]
#[no_panic]
fn render_board<D>(target: &mut D, m: &Minesweeper)
where
    D: RawPixelBytes,
{
    render_via_commands::<_, BOARD_BG_MAX_COMMANDS>(
        target,
        DISPLAY_WIDTH,
        DISPLAY_HEIGHT,
        |sink| {
            BOARD.into_styled(fill(TOKYO_BG)).draw(sink).ok();
        },
    );

    let cell = i32::from(m.cell_px.get());
    let (vcols, vrows) = m.view_dims();
    let (vx, vy) = m.viewport;
    let (cx, cy) = m.cursor;

    // Center the visible grid in the board area.
    let content_w = vcols as i32 * cell;
    let content_h = vrows as i32 * cell;
    let ox = BOARD.top_left.x + (BOARD.size.width as i32 - content_w) / 2;
    let oy = BOARD.top_left.y + (BOARD.size.height as i32 - content_h) / 2;

    // One `render_via_commands` call per row (see this file's own
    // `ROW_MAX_COMMANDS` doc comment) — not per cell, not the whole board.
    for sr in 0..vrows as i32 {
        render_via_commands::<_, ROW_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
            for sc in 0..vcols as i32 {
                let bc = vx as i32 + sc;
                let br = vy as i32 + sr;
                if bc >= m.cols as i32 || br >= m.rows as i32 {
                    continue;
                }
                let cell_data = m.cell(bc as u8, br as u8);
                let p = Point::new(ox + sc * cell, oy + sr * cell);
                let sz = (cell - 1).max(1) as u32;
                let is_cursor = bc == cx as i32 && br == cy as i32;
                let is_mine_rev = cell_data.is_mine() && cell_data.is_revealed();

                draw_cell(
                    sink,
                    p,
                    sz,
                    !cell_data.is_revealed(),
                    cell_data.is_flagged(),
                    is_mine_rev,
                    is_mine_rev && bc == cx as i32 && br == cy as i32,
                    cell_data.neighbors(),
                    is_cursor,
                );
            }
        });
    }

    // Scroll indicators: small arrows when there's board outside the viewport.
    let total_cols = m.cols;
    let total_rows = m.rows;
    render_via_commands::<_, ARROWS_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
        let arrow_color = TOKYO_FG;
        const HALF: i32 = 5; // arrow half-size → 11px total, visible at any zoom
        if (vx as i32 + vcols as i32) < total_cols as i32 {
            // Right arrow
            let ax = BOARD.top_left.x + BOARD.size.width as i32 - HALF - 2;
            let ay = BOARD.top_left.y + BOARD.size.height as i32 / 2;
            for dy in -HALF..=HALF {
                let w = (HALF - dy.abs()) as u32 + 1;
                Rectangle::new(Point::new(ax + dy.abs(), ay + dy), Size::new(w, 1))
                    .into_styled(fill(arrow_color))
                    .draw(sink)
                    .ok();
            }
        }
        if vx > 0 {
            // Left arrow
            let ax = BOARD.top_left.x + 2;
            let ay = BOARD.top_left.y + BOARD.size.height as i32 / 2;
            for dy in -HALF..=HALF {
                let w = (HALF - dy.abs()) as u32 + 1;
                Rectangle::new(Point::new(ax, ay + dy), Size::new(w, 1))
                    .into_styled(fill(arrow_color))
                    .draw(sink)
                    .ok();
            }
        }
        if (vy as i32 + vrows as i32) < total_rows as i32 {
            // Down arrow
            let ax = BOARD.top_left.x + BOARD.size.width as i32 / 2;
            let ay = BOARD.top_left.y + BOARD.size.height as i32 - HALF - 2;
            for dx in -HALF..=HALF {
                let h = (HALF - dx.abs()) as u32 + 1;
                Rectangle::new(Point::new(ax + dx, ay + dx.abs()), Size::new(1, h))
                    .into_styled(fill(arrow_color))
                    .draw(sink)
                    .ok();
            }
        }
        if vy > 0 {
            // Up arrow
            let ax = BOARD.top_left.x + BOARD.size.width as i32 / 2;
            let ay = BOARD.top_left.y + 2;
            for dx in -HALF..=HALF {
                let h = (HALF - dx.abs()) as u32 + 1;
                Rectangle::new(Point::new(ax + dx, ay), Size::new(1, h))
                    .into_styled(fill(arrow_color))
                    .draw(sink)
                    .ok();
            }
        }
    });
}

/// Redraw a specific set of board cells at their current screen positions.
/// One `render_via_commands` call per cell — `cells` is caller-provided
/// and not bounded the way a screen row is (see this file's own
/// `ROW_MAX_COMMANDS`/`CELL_MAX_COMMANDS` doc comment).
#[no_panic]
pub fn render_cells<D>(target: &mut D, m: &Minesweeper, cells: &[(u8, u8)]) -> (i32, i32)
where
    D: RawPixelBytes,
{
    let cell_sz = i32::from(m.cell_px.get());
    let (vcols, vrows) = m.view_dims();
    let (vx, vy) = m.viewport;
    let content_w = vcols as i32 * cell_sz;
    let content_h = vrows as i32 * cell_sz;
    let ox = BOARD.top_left.x + (BOARD.size.width as i32 - content_w) / 2;
    let oy = BOARD.top_left.y + (BOARD.size.height as i32 - content_h) / 2;
    let sz = (cell_sz - 1).max(1) as u32;

    let mut y0 = DISPLAY_HEIGHT;
    let mut y1 = 0i32;

    for &pos in cells {
        let bc = pos.0 as i32;
        let br = pos.1 as i32;
        let sc = bc - vx as i32;
        let sr = br - vy as i32;
        if sc < 0 || sr < 0 || sc >= vcols as i32 || sr >= vrows as i32 {
            continue;
        }
        if bc >= m.cols as i32 || br >= m.rows as i32 {
            continue;
        }
        let p = Point::new(ox + sc * cell_sz, oy + sr * cell_sz);
        let cell_data = m.cell(bc as u8, br as u8);
        let is_cursor = pos == m.cursor;
        let is_mine_rev = cell_data.is_mine() && cell_data.is_revealed();
        render_via_commands::<_, CELL_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                draw_cell(
                    sink,
                    p,
                    sz,
                    !cell_data.is_revealed(),
                    cell_data.is_flagged(),
                    is_mine_rev,
                    is_mine_rev && is_cursor,
                    cell_data.neighbors(),
                    is_cursor,
                );
            },
        );
        y0 = y0.min(p.y);
        y1 = y1.max(p.y + cell_sz);
    }

    (y0, y1)
}

#[no_panic]
fn draw_overlay_header<D: DrawTarget<Color = Rgb444>>(target: &mut D, title: &str, color: Rgb444) {
    let panel_w: u32 = 160;
    let panel_h: u32 = 80;
    let px = BOARD.top_left.x + (BOARD.size.width as i32 - panel_w as i32) / 2;
    let py = BOARD.top_left.y + (BOARD.size.height as i32 - panel_h as i32) / 2;
    let panel = Rectangle::new(Point::new(px, py), Size::new(panel_w, panel_h));
    panel.into_styled(fill(TOKYO_BG)).draw(target).ok();
    panel
        .into_styled(
            PrimitiveStyleBuilder::new()
                .stroke_color(color)
                .stroke_width(2)
                .build(),
        )
        .draw(target)
        .ok();
    draw_text(
        target,
        title,
        Point::new(px + panel_w as i32 / 2, py + 28),
        MultiMonoTextStyle::new(TITLE_FONT, color),
        Alignment::Center,
    );
}

#[no_panic]
fn draw_overlay_details<D: DrawTarget<Color = Rgb444>>(target: &mut D, info: &str, color: Rgb444) {
    let panel_w: u32 = 160;
    let panel_h: u32 = 80;
    let px = BOARD.top_left.x + (BOARD.size.width as i32 - panel_w as i32) / 2;
    let py = BOARD.top_left.y + (BOARD.size.height as i32 - panel_h as i32) / 2;
    draw_text(
        target,
        info,
        Point::new(px + panel_w as i32 / 2, py + 50),
        MultiMonoTextStyle::new(BODY_FONT, color),
        Alignment::Center,
    );
    draw_text(
        target,
        "move: browse   ctr: new",
        Point::new(px + panel_w as i32 / 2, py + 68),
        MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
        Alignment::Center,
    );
}

#[no_panic]
fn render_game_over_overlay<D: RawPixelBytes>(target: &mut D, m: &Minesweeper) {
    render_via_commands::<_, OVERLAY_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
        draw_overlay_header(sink, "GAME OVER", CELL_MINE);
    });
    let mut info: String<24> = String::new();
    info.put_u32(u32::from(m.revealed))
        .put(" / ")
        .put_u32(u32::from(m.non_mine_cells))
        .put(" revealed");
    render_via_commands::<_, OVERLAY_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
        draw_overlay_details(sink, &info, TOKYO_COMMENT);
    });
}

#[no_panic]
fn render_win_overlay<D: RawPixelBytes>(target: &mut D, m: &Minesweeper, now_ms: u64) {
    render_via_commands::<_, OVERLAY_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
        draw_overlay_header(sink, "YOU WIN!", number_color(2));
    });
    let elapsed_s = m.elapsed_ms(now_ms) / 1000;
    let mut time_str: String<16> = String::new();
    time_str
        .put_u32((elapsed_s / 60) as u32)
        .put(":")
        .put_u32_zero_padded((elapsed_s % 60) as u32, 2);
    render_via_commands::<_, OVERLAY_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
        draw_overlay_details(sink, &time_str, TOKYO_FG);
    });
}

#[cfg(test)]
mod minesweeper_command_pipeline_tests {
    use core::convert::Infallible;
    use core::fmt::Write;

    use embedded_graphics::Pixel;
    use embedded_graphics::geometry::OriginDimensions;
    use supren_render::command_count_for;

    use super::*;
    use crate::minesweeper::options::{MinesweeperOptions, MinesweeperPreset};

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

    fn small_zoom_opts() -> MinesweeperOptions {
        // Worst case for row/arrow command counts: smallest cell (most
        // cells visible at once) on a board large enough to fill the
        // whole viewport (so scroll arrows are active on every side).
        MinesweeperOptions {
            preset: MinesweeperPreset::Custom,
            custom_cols: 50,
            custom_rows: 50,
            custom_mine_pct: 15,
            cell_px: MinesweeperOptions::MIN_CELL,
        }
    }

    /// Verbatim copy of the pre-migration render bodies.
    mod direct {
        use super::*;

        pub fn render_hud<D: DrawTarget<Color = Rgb444>>(
            target: &mut D,
            m: &Minesweeper,
            now_ms: u64,
            show_overlay: bool,
        ) {
            if (m.game_over || m.won) && !show_overlay {
                let bc = if m.game_over {
                    CELL_MINE
                } else {
                    number_color(2)
                };
                HUD.into_styled(fill(bc)).draw(target).ok();
                let label = if m.game_over { "GAME OVER" } else { "YOU WIN!" };
                draw_text(
                    target,
                    label,
                    Point::new(DISPLAY_WIDTH / 2, HUD.top_left.y + 14),
                    MultiMonoTextStyle::new(BODY_FONT, TOKYO_BG),
                    Alignment::Center,
                );
                return;
            }
            HUD.into_styled(fill(TOKYO_BG)).draw(target).ok();
            let elapsed_s = m.elapsed_ms(now_ms) / 1000;
            let mins = elapsed_s / 60;
            let secs = elapsed_s % 60;
            let mut left: String<24> = String::new();
            let _ = write!(left, "M:{}/{}  F:{}", m.mines_remaining(), m.mines, m.flags);
            let mut right: String<20> = String::new();
            let _ = write!(right, "{:02}:{:02}", mins, secs);
            let y = HUD.top_left.y + 15;
            draw_text(
                target,
                &left,
                Point::new(6, y),
                MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG),
                Alignment::Left,
            );
            draw_text(
                target,
                &right,
                Point::new(DISPLAY_WIDTH - 6, y),
                MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
                Alignment::Right,
            );
        }

        pub fn render_board<D: DrawTarget<Color = Rgb444>>(target: &mut D, m: &Minesweeper) {
            BOARD.into_styled(fill(TOKYO_BG)).draw(target).ok();
            let cell = i32::from(m.cell_px.get());
            let (vcols, vrows) = m.view_dims();
            let (vx, vy) = m.viewport;
            let (cx, cy) = m.cursor;
            let content_w = vcols as i32 * cell;
            let content_h = vrows as i32 * cell;
            let ox = BOARD.top_left.x + (BOARD.size.width as i32 - content_w) / 2;
            let oy = BOARD.top_left.y + (BOARD.size.height as i32 - content_h) / 2;
            for sr in 0..vrows as i32 {
                for sc in 0..vcols as i32 {
                    let bc = vx as i32 + sc;
                    let br = vy as i32 + sr;
                    if bc >= m.cols as i32 || br >= m.rows as i32 {
                        continue;
                    }
                    let cell_data = m.cell(bc as u8, br as u8);
                    let p = Point::new(ox + sc * cell, oy + sr * cell);
                    let sz = (cell - 1).max(1) as u32;
                    let is_cursor = bc == cx as i32 && br == cy as i32;
                    let is_mine_rev = cell_data.is_mine() && cell_data.is_revealed();
                    draw_cell(
                        target,
                        p,
                        sz,
                        !cell_data.is_revealed(),
                        cell_data.is_flagged(),
                        is_mine_rev,
                        is_mine_rev && bc == cx as i32 && br == cy as i32,
                        cell_data.neighbors(),
                        is_cursor,
                    );
                }
            }
            let total_cols = m.cols;
            let total_rows = m.rows;
            let arrow_color = TOKYO_FG;
            const HALF: i32 = 5;
            if (vx as i32 + vcols as i32) < total_cols as i32 {
                let ax = BOARD.top_left.x + BOARD.size.width as i32 - HALF - 2;
                let ay = BOARD.top_left.y + BOARD.size.height as i32 / 2;
                for dy in -HALF..=HALF {
                    let w = (HALF - dy.abs()) as u32 + 1;
                    Rectangle::new(Point::new(ax + dy.abs(), ay + dy), Size::new(w, 1))
                        .into_styled(fill(arrow_color))
                        .draw(target)
                        .ok();
                }
            }
            if vx > 0 {
                let ax = BOARD.top_left.x + 2;
                let ay = BOARD.top_left.y + BOARD.size.height as i32 / 2;
                for dy in -HALF..=HALF {
                    let w = (HALF - dy.abs()) as u32 + 1;
                    Rectangle::new(Point::new(ax, ay + dy), Size::new(w, 1))
                        .into_styled(fill(arrow_color))
                        .draw(target)
                        .ok();
                }
            }
            if (vy as i32 + vrows as i32) < total_rows as i32 {
                let ax = BOARD.top_left.x + BOARD.size.width as i32 / 2;
                let ay = BOARD.top_left.y + BOARD.size.height as i32 - HALF - 2;
                for dx in -HALF..=HALF {
                    let h = (HALF - dx.abs()) as u32 + 1;
                    Rectangle::new(Point::new(ax + dx, ay + dx.abs()), Size::new(1, h))
                        .into_styled(fill(arrow_color))
                        .draw(target)
                        .ok();
                }
            }
            if vy > 0 {
                let ax = BOARD.top_left.x + BOARD.size.width as i32 / 2;
                let ay = BOARD.top_left.y + 2;
                for dx in -HALF..=HALF {
                    let h = (HALF - dx.abs()) as u32 + 1;
                    Rectangle::new(Point::new(ax + dx, ay), Size::new(1, h))
                        .into_styled(fill(arrow_color))
                        .draw(target)
                        .ok();
                }
            }
        }

        pub fn render_game_over_overlay<D: DrawTarget<Color = Rgb444>>(
            target: &mut D,
            m: &Minesweeper,
        ) {
            let panel_w: u32 = 160;
            let panel_h: u32 = 80;
            let px = BOARD.top_left.x + (BOARD.size.width as i32 - panel_w as i32) / 2;
            let py = BOARD.top_left.y + (BOARD.size.height as i32 - panel_h as i32) / 2;
            let panel = Rectangle::new(Point::new(px, py), Size::new(panel_w, panel_h));
            panel.into_styled(fill(TOKYO_BG)).draw(target).ok();
            panel
                .into_styled(
                    PrimitiveStyleBuilder::new()
                        .stroke_color(CELL_MINE)
                        .stroke_width(2)
                        .build(),
                )
                .draw(target)
                .ok();
            draw_text(
                target,
                "GAME OVER",
                Point::new(px + panel_w as i32 / 2, py + 28),
                MultiMonoTextStyle::new(TITLE_FONT, CELL_MINE),
                Alignment::Center,
            );
            let mut info: String<24> = String::new();
            let _ = write!(info, "{} / {} revealed", m.revealed, m.non_mine_cells);
            draw_text(
                target,
                &info,
                Point::new(px + panel_w as i32 / 2, py + 50),
                MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
                Alignment::Center,
            );
            draw_text(
                target,
                "move: browse   ctr: new",
                Point::new(px + panel_w as i32 / 2, py + 68),
                MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
                Alignment::Center,
            );
        }

        pub fn render_win_overlay<D: DrawTarget<Color = Rgb444>>(
            target: &mut D,
            m: &Minesweeper,
            now_ms: u64,
        ) {
            let panel_w: u32 = 160;
            let panel_h: u32 = 80;
            let px = BOARD.top_left.x + (BOARD.size.width as i32 - panel_w as i32) / 2;
            let py = BOARD.top_left.y + (BOARD.size.height as i32 - panel_h as i32) / 2;
            let panel = Rectangle::new(Point::new(px, py), Size::new(panel_w, panel_h));
            let win_color = number_color(2);
            panel.into_styled(fill(TOKYO_BG)).draw(target).ok();
            panel
                .into_styled(
                    PrimitiveStyleBuilder::new()
                        .stroke_color(win_color)
                        .stroke_width(2)
                        .build(),
                )
                .draw(target)
                .ok();
            draw_text(
                target,
                "YOU WIN!",
                Point::new(px + panel_w as i32 / 2, py + 28),
                MultiMonoTextStyle::new(TITLE_FONT, win_color),
                Alignment::Center,
            );
            let elapsed_s = m.elapsed_ms(now_ms) / 1000;
            let mut time_str: String<16> = String::new();
            let _ = write!(time_str, "{}:{:02}", elapsed_s / 60, elapsed_s % 60);
            draw_text(
                target,
                &time_str,
                Point::new(px + panel_w as i32 / 2, py + 50),
                MultiMonoTextStyle::new(BODY_FONT, TOKYO_FG),
                Alignment::Center,
            );
            draw_text(
                target,
                "move: browse   ctr: new",
                Point::new(px + panel_w as i32 / 2, py + 68),
                MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
                Alignment::Center,
            );
        }

        pub fn render<D: DrawTarget<Color = Rgb444>>(
            target: &mut D,
            m: &Minesweeper,
            now_ms: u64,
            show_overlay: bool,
        ) {
            render_hud(target, m, now_ms, show_overlay);
            render_board(target, m);
            if show_overlay {
                if m.won {
                    render_win_overlay(target, m, now_ms);
                } else if m.game_over {
                    render_game_over_overlay(target, m);
                }
            }
        }
    }

    fn assert_matches_direct(m: &Minesweeper, now_ms: u64, show_overlay: bool) {
        let mut direct = FakeFramebuf::new();
        direct::render(&mut direct, m, now_ms, show_overlay);
        let mut via_commands = FakeFramebuf::new();
        render(&mut via_commands, m, now_ms, show_overlay);
        assert!(
            direct.bytes.iter().eq(via_commands.bytes.iter()),
            "command-pipeline Minesweeper render must match the direct-draw path exactly"
        );
    }

    #[test]
    fn fresh_beginner_board_matches_direct_draw_pixel_for_pixel() {
        let m = Minesweeper::new(0, MinesweeperOptions::default());
        assert_matches_direct(&m, 12_345, true);
    }

    #[test]
    fn max_zoom_full_viewport_matches_direct_draw_pixel_for_pixel() {
        // Smallest cells (most visible) + scroll arrows active on every side.
        let mut m = Minesweeper::new(1, small_zoom_opts());
        m.viewport = (5, 5);
        m.cursor = (25, 25);
        assert_matches_direct(&m, 999, true);
    }

    #[test]
    fn game_over_overlay_matches_direct_draw_pixel_for_pixel() {
        let mut m = Minesweeper::new(2, MinesweeperOptions::default());
        m.game_over = true;
        m.revealed = 12;
        assert_matches_direct(&m, 5000, true);
    }

    #[test]
    fn win_overlay_matches_direct_draw_pixel_for_pixel() {
        let mut m = Minesweeper::new(3, MinesweeperOptions::default());
        m.won = true;
        assert_matches_direct(&m, 65_000, true);
    }

    #[test]
    fn browse_mode_hud_matches_direct_draw_pixel_for_pixel() {
        let mut m = Minesweeper::new(4, MinesweeperOptions::default());
        m.game_over = true;
        assert_matches_direct(&m, 1000, false);
    }

    #[test]
    fn render_cells_matches_direct_draw_pixel_for_pixel() {
        let m = Minesweeper::new(5, MinesweeperOptions::default());
        let cells: [(u8, u8); 3] = [(0, 0), (1, 1), (2, 2)];

        let mut direct = FakeFramebuf::new();
        for &pos in &cells {
            let cell_sz = i32::from(m.cell_px.get());
            let (vcols, vrows) = m.view_dims();
            let (vx, vy) = m.viewport;
            let content_w = vcols as i32 * cell_sz;
            let content_h = vrows as i32 * cell_sz;
            let ox = BOARD.top_left.x + (BOARD.size.width as i32 - content_w) / 2;
            let oy = BOARD.top_left.y + (BOARD.size.height as i32 - content_h) / 2;
            let sz = (cell_sz - 1).max(1) as u32;
            let bc = pos.0 as i32;
            let br = pos.1 as i32;
            let sc = bc - vx as i32;
            let sr = br - vy as i32;
            let p = Point::new(ox + sc * cell_sz, oy + sr * cell_sz);
            let cell_data = m.cell(bc as u8, br as u8);
            let is_cursor = pos == m.cursor;
            let is_mine_rev = cell_data.is_mine() && cell_data.is_revealed();
            draw_cell(
                &mut direct,
                p,
                sz,
                !cell_data.is_revealed(),
                cell_data.is_flagged(),
                is_mine_rev,
                is_mine_rev && is_cursor,
                cell_data.neighbors(),
                is_cursor,
            );
        }

        let mut via_commands = FakeFramebuf::new();
        render_cells(&mut via_commands, &m, &cells);

        assert!(
            direct.bytes.iter().eq(via_commands.bytes.iter()),
            "command-pipeline render_cells must match the direct-draw path exactly"
        );
    }

    #[test]
    fn split_overlay_matches_direct_draw_across_strip_boundaries() {
        let mut game = Minesweeper::new(2, MinesweeperOptions::default());
        game.game_over = true;
        game.revealed = 999;
        game.non_mine_cells = 999;
        let mut expected = FakeFramebuf::new();
        direct::render(&mut expected, &game, 65_000, true);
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
                render(&mut target, &game, 65_000, true);
                assert_eq!(
                    &bytes[..height * stride],
                    &expected.bytes[y0 * stride..(y0 + height) * stride],
                    "strip y={y0}, height={height}"
                );
            }
        }
    }

    // ── Command-count measurements — never guess a *_MAX_COMMANDS bound ──

    const PROBE_CAPACITY: usize = 8192;

    #[test]
    fn hud_command_count_is_known_and_bounded() {
        let mut m = Minesweeper::new(0, MinesweeperOptions::default());
        m.flags = 999;
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            direct::render_hud(sink, &m, 359_999, true);
        });
        assert!(
            count <= HUD_MAX_COMMANDS,
            "Minesweeper HUD produced {count} commands — re-measure and update \
             HUD_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn board_bg_command_count_is_known_and_bounded() {
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            BOARD.into_styled(fill(TOKYO_BG)).draw(sink).ok();
        });
        assert!(
            count <= BOARD_BG_MAX_COMMANDS,
            "Minesweeper board background produced {count} commands — re-measure \
             and update BOARD_BG_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn row_command_count_is_known_and_bounded() {
        // Worst case: smallest cell size (most cells per row) at Custom's
        // max board width.
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            let cell = MinesweeperOptions::MIN_CELL as i32;
            for sc in 0..40 {
                let p = Point::new(sc * cell, 0);
                let sz = (cell - 1).max(1) as u32;
                draw_cell(sink, p, sz, true, false, false, false, 0, false);
            }
        });
        assert!(
            count <= ROW_MAX_COMMANDS,
            "a Minesweeper board row (worst-case cell count) produced {count} \
             commands — re-measure and update ROW_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn arrows_command_count_is_known_and_bounded() {
        // Isolated arrow-drawing logic (not the whole board — that's
        // measured separately by `row_command_count_is_known_and_bounded`,
        // and running the direct, unbatched full-board render through a
        // single `CommandSink` here would overflow `PROBE_CAPACITY` for
        // reasons that have nothing to do with the arrows themselves).
        let mut tiny = Minesweeper::new(0, small_zoom_opts());
        // At this board size/zoom (50x50 cells, view_dims 40x49), up and
        // down scroll conditions can never both be true at once (only 1
        // row of vertical scroll headroom exists) — the real worst case
        // is 3 simultaneous arrows (left+right+one vertical), not 4.
        tiny.viewport = (5, 1);
        let arrows_only = command_count_for::<PROBE_CAPACITY>(|sink| {
            let total_cols = tiny.cols;
            let total_rows = tiny.rows;
            let (vx, vy) = tiny.viewport;
            let (vcols, vrows) = tiny.view_dims();
            let arrow_color = TOKYO_FG;
            const HALF: i32 = 5;
            if (vx as i32 + vcols as i32) < total_cols as i32 {
                let ax = BOARD.top_left.x + BOARD.size.width as i32 - HALF - 2;
                let ay = BOARD.top_left.y + BOARD.size.height as i32 / 2;
                for dy in -HALF..=HALF {
                    let w = (HALF - dy.abs()) as u32 + 1;
                    Rectangle::new(Point::new(ax + dy.abs(), ay + dy), Size::new(w, 1))
                        .into_styled(fill(arrow_color))
                        .draw(sink)
                        .ok();
                }
            }
            if vx > 0 {
                let ax = BOARD.top_left.x + 2;
                let ay = BOARD.top_left.y + BOARD.size.height as i32 / 2;
                for dy in -HALF..=HALF {
                    let w = (HALF - dy.abs()) as u32 + 1;
                    Rectangle::new(Point::new(ax, ay + dy), Size::new(w, 1))
                        .into_styled(fill(arrow_color))
                        .draw(sink)
                        .ok();
                }
            }
            if (vy as i32 + vrows as i32) < total_rows as i32 {
                let ax = BOARD.top_left.x + BOARD.size.width as i32 / 2;
                let ay = BOARD.top_left.y + BOARD.size.height as i32 - HALF - 2;
                for dx in -HALF..=HALF {
                    let h = (HALF - dx.abs()) as u32 + 1;
                    Rectangle::new(Point::new(ax + dx, ay + dx.abs()), Size::new(1, h))
                        .into_styled(fill(arrow_color))
                        .draw(sink)
                        .ok();
                }
            }
            if vy > 0 {
                let ax = BOARD.top_left.x + BOARD.size.width as i32 / 2;
                let ay = BOARD.top_left.y + 2;
                for dx in -HALF..=HALF {
                    let h = (HALF - dx.abs()) as u32 + 1;
                    Rectangle::new(Point::new(ax + dx, ay), Size::new(1, h))
                        .into_styled(fill(arrow_color))
                        .draw(sink)
                        .ok();
                }
            }
        });
        assert!(
            arrows_only <= ARROWS_MAX_COMMANDS,
            "Minesweeper's 4 scroll arrows produced {arrows_only} commands — \
             re-measure and update ARROWS_MAX_COMMANDS if this genuinely grew"
        );
        assert!(arrows_only > 0);
    }

    #[test]
    fn cell_command_count_is_known_and_bounded() {
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            draw_cell(
                sink,
                Point::new(0, 0),
                23,
                true,
                false,
                false,
                false,
                0,
                true,
            );
        });
        assert!(
            count <= CELL_MAX_COMMANDS,
            "a single Minesweeper cell produced {count} commands — re-measure and \
             update CELL_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn overlay_command_count_is_known_and_bounded() {
        let mut m = Minesweeper::new(0, MinesweeperOptions::default());
        m.revealed = 999;
        m.non_mine_cells = 999;
        let go = command_count_for::<PROBE_CAPACITY>(|sink| {
            direct::render_game_over_overlay(sink, &m);
        });
        let win = command_count_for::<PROBE_CAPACITY>(|sink| {
            direct::render_win_overlay(sink, &m, 359_999);
        });
        let go_header = command_count_for::<PROBE_CAPACITY>(|sink| {
            draw_overlay_header(sink, "GAME OVER", CELL_MINE)
        });
        let win_header = command_count_for::<PROBE_CAPACITY>(|sink| {
            draw_overlay_header(sink, "YOU WIN!", number_color(2))
        });
        let go_details = command_count_for::<PROBE_CAPACITY>(|sink| {
            draw_overlay_details(sink, "999 / 999 revealed", TOKYO_COMMENT)
        });
        let elapsed_s = m.elapsed_ms(359_999) / 1000;
        let mut time_str: String<16> = String::new();
        let _ = write!(time_str, "{}:{:02}", elapsed_s / 60, elapsed_s % 60);
        let win_details = command_count_for::<PROBE_CAPACITY>(|sink| {
            draw_overlay_details(sink, &time_str, TOKYO_FG)
        });
        for count in [go_header, win_header, go_details, win_details] {
            assert!((1..=OVERLAY_MAX_COMMANDS).contains(&count));
        }
        assert_eq!(go_header + go_details, go);
        assert_eq!(win_header + win_details, win);
        let longest = command_count_for::<PROBE_CAPACITY>(|sink| {
            draw_overlay_details(sink, "65535 / 65535 revealed", TOKYO_COMMENT)
        });
        assert!(longest <= OVERLAY_MAX_COMMANDS);
    }
}
