/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::text_ext::PutField as _;
use supren_no_panic::no_panic;
use supren_render::Rgb444;
use supren_render::text::PutText as _;
use supren_render::text::draw_text;

use crate::tetris::session::TetrisSession;
use crate::tetris::{BOARD_HEIGHT, BOARD_WIDTH, Tetromino};
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyle, PrimitiveStyleBuilder, Rectangle};
use heapless::String;
use supren_render::{RawPixelBytes, render_via_commands};

use embedded_graphics::text::Alignment;
use multi_mono_font::MultiMonoTextStyle;

use super::theme::level_variant;
use crate::ui::board::{BoardGeometry, draw_grid};
use crate::ui::display::{
    BODY_FONT, DISPLAY_HEIGHT, DISPLAY_WIDTH, TITLE_FONT, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG, rgb444,
};
use crate::ui::game_theme::{
    cell_shades, draw_block, draw_block_word, fill, fmt_time, palette_color, word_width,
};
use crate::{GameMode, SPRINT_LINES};

/// Faint playfield grid — just above `TOKYO_BG`, visible but unobtrusive.
const GRID_COLOR: Rgb444 = rgb444(0x252838);

const BOARD: Rectangle = Rectangle::new(Point::new(8, 44), Size::new(134, 264));
const PANEL: Rectangle = Rectangle::new(Point::new(150, 44), Size::new(86, 264));
const HINT: Rectangle = Rectangle::new(Point::new(0, 308), Size::new(240, 12));

/// Next-piece preview: smaller cells, drawn inside the panel below the
/// "NEXT" label (fixed offsets within the PANEL region).
const PREVIEW_CELL: i32 = 8;
const PREVIEW_BLOCK: u32 = 7;
const PREVIEW_ORIGIN: Point = Point::new(166, 64);

// Rendering overhaul Phase 4: each of the `*_MAX_COMMANDS` constants below
// bounds its own `render_via_commands` call, one per logical visual chunk
// (title word, marquee, board frame + grid, one board row, one stat
// section, ...) rather than one call for the whole frame — see
// `common::render_list`'s doc comment (in `supren-core`) for why that
// distinction matters: a naive whole-frame batch multiplies transient
// stack cost by how much is on screen, not just by the size of any one
// thing. The board loop specifically batches *per row* (not per cell,
// not for the whole board): per-cell would mean ~200 tiny calls/frame,
// one-whole-board would risk the exact "batch too much into one
// `CommandSink`" mistake Phase 3 already hit once. Every value here is
// measured, not guessed — see `tetris_command_pipeline_tests`.
// Real measured counts (host build): title=250, marquee=20, board_frame=33,
// ghost=16, row(10 locked cells + 1 outline)=54, overlay(GAME OVER)=386,
// panel_top=85, section(6-digit value)=374, hints(2 lines)=218,
// progress=45, hint_strip=268. Each constant below keeps ~25-35%
// headroom over its measured number, not a round-number guess.
const TITLE_MAX_COMMANDS: usize = 330;
const MARQUEE_MAX_COMMANDS: usize = 40;
const BOARD_FRAME_MAX_COMMANDS: usize = 60;
const GHOST_MAX_COMMANDS: usize = 30;
const ROW_MAX_COMMANDS: usize = 90;
const OVERLAY_MAX_COMMANDS: usize = 500;
const PANEL_TOP_MAX_COMMANDS: usize = 120;
const SECTION_MAX_COMMANDS: usize = 490;
const HINTS_MAX_COMMANDS: usize = 300;
const PROGRESS_MAX_COMMANDS: usize = 60;
const HINT_STRIP_MAX_COMMANDS: usize = 350;

#[inline]
#[no_panic]
fn window_intersects<D: RawPixelBytes>(target: &D, y0: i32, y1: i32) -> bool {
    target
        .window_rows()
        .is_none_or(|(window_y0, height)| y0 < window_y0 + height && y1 > window_y0)
}

/// Playfield/panel frame — the stroke takes the current level's color, so
/// the whole surface visibly shifts hue on level-up along with the pieces.
#[no_panic]
fn board_frame_style(accent: Rgb444) -> PrimitiveStyle<Rgb444> {
    PrimitiveStyleBuilder::new()
        .fill_color(TOKYO_BG)
        .stroke_color(accent)
        .stroke_width(1)
        .build()
}

/// Draws the next-piece preview in the panel (piece shapes fit a 4×2 box),
/// in the current level's palette.
#[no_panic]
fn draw_preview<D>(target: &mut D, piece: &Tetromino, level: u32)
where
    D: DrawTarget<Color = Rgb444>,
{
    for &(dx, dy) in &piece.shape {
        let top_left =
            PREVIEW_ORIGIN + Point::new(dx as i32 * PREVIEW_CELL, dy as i32 * PREVIEW_CELL);
        draw_block(
            target,
            top_left,
            PREVIEW_BLOCK,
            level_variant(piece.color, level),
        );
    }
}

/// Level progress: 10 mini blocks along the panel bottom, one per line
/// toward the next level, in the current level's cycle color. Empty slots
/// are dark outlines.
#[no_panic]
fn draw_level_progress<D>(target: &mut D, game: &crate::tetris::Tetris<crate::rng::XorShift64>)
where
    D: DrawTarget<Color = Rgb444>,
{
    const P_BLOCK: i32 = 8;
    let x0 = PANEL.top_left.x + (PANEL.size.width as i32 - 10 * P_BLOCK) / 2;
    let y = PANEL.top_left.y + PANEL.size.height as i32 - P_BLOCK - 5;
    let filled = (game.lines % 10) as i32;
    let color = palette_color(game.level());
    for i in 0..10 {
        let p = Point::new(x0 + i * P_BLOCK, y);
        if i < filled {
            draw_block(target, p, (P_BLOCK - 1) as u32, color);
        } else {
            Rectangle::new(p, Size::new((P_BLOCK - 1) as u32, (P_BLOCK - 1) as u32))
                .into_styled(
                    PrimitiveStyleBuilder::new()
                        .stroke_color(TOKYO_COMMENT)
                        .stroke_width(1)
                        .build(),
                )
                .draw(target)
                .ok();
        }
    }
}

#[no_panic]
pub fn render<D>(
    target: &mut D,
    session: Option<&TetrisSession>,
    now_ms: u64,
    best_score: u32,
    best_sprint_ms: u32,
) where
    D: DrawTarget<Color = Rgb444> + RawPixelBytes,
{
    // Mini block-letter title, matching the start menu's logo. Raw draw each
    // frame — static pixels, and the page repaints continuously anyway.
    const TITLE_WORD: &[u8] = b"TETRIS";
    const TITLE_BLOCK: i32 = 5;
    let title_x = (DISPLAY_WIDTH - word_width(TITLE_WORD, TITLE_BLOCK)) / 2;
    if window_intersects(target, 8, 36) {
        render_via_commands::<_, TITLE_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                draw_block_word(sink, TITLE_WORD, Point::new(title_x, 8), TITLE_BLOCK);
            },
        );
    }

    let Some(s) = session else {
        return;
    };

    // Rows currently blinking out, and whether they're lit this phase.
    let clearing = s.game.clearing_rows();
    let blink_on = s.clear_blink(now_ms).unwrap_or(false);

    let level = s.game.level();
    // Danger: the stack reaches the top four rows — pulse the frames red.
    let danger = !s.game.is_game_over()
        && s.game.board[..4]
            .iter()
            .any(|row| row.iter().any(|c| c.is_some()));
    let level_accent = if danger {
        let (_, red, red_dark) = cell_shades(crate::Color::Red);
        if (now_ms / 250).is_multiple_of(2) {
            red
        } else {
            red_dark
        }
    } else {
        cell_shades(palette_color(level)).1
    };

    // Mini blocks flanking the title, in the level color — a little arcade
    // marquee that recolors on level-up.
    if window_intersects(target, 10, 25) {
        render_via_commands::<_, MARQUEE_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                for (bx, by) in [(20, 10), (28, 18), (204, 10), (212, 18)] {
                    draw_block(sink, Point::new(bx, by), 7, palette_color(level));
                }
            },
        );
    }

    // Playfield: frame + background, then every occupied cell (locked blocks
    // plus the falling piece). Repainted whole each frame — the page renders
    // continuously while active.
    let geo = BoardGeometry::inside(BOARD, BOARD_WIDTH as i32, BOARD_HEIGHT as i32);
    render_via_commands::<_, BOARD_FRAME_MAX_COMMANDS>(
        target,
        DISPLAY_WIDTH,
        DISPLAY_HEIGHT,
        |sink| {
            BOARD
                .into_styled(board_frame_style(level_accent))
                .draw(sink)
                .ok();
            draw_grid(sink, &geo, GRID_COLOR);
        },
    );

    // Ghost piece: outline at the landing position, under everything. Uses
    // the base shade — the dark shade is invisible against the board bg for
    // the dimmer hues (red/blue). Still reads as "ghost" vs the active
    // piece, which is filled with a light outline.
    let ghost_d = s.game.drop_distance();
    if !s.game.game_over && !s.game.is_clearing() && ghost_d > 0 {
        let (_, ghost, _) = cell_shades(level_variant(s.game.current_piece.color, level));
        render_via_commands::<_, GHOST_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                for &(dx, dy) in &s.game.current_piece.shape {
                    let gx = (s.game.piece_pos.0 + dx as i8) as i32;
                    let gy = (s.game.piece_pos.1 + ghost_d + dy as i8) as i32;
                    Rectangle::new(geo.cell_point(gx, gy), Size::new(geo.block(), geo.block()))
                        .into_styled(
                            PrimitiveStyleBuilder::new()
                                .stroke_color(ghost)
                                .stroke_width(1)
                                .build(),
                        )
                        .draw(sink)
                        .ok();
                }
            },
        );
    }

    // One `render_via_commands` call per row — bounds transient cost to a
    // single row's worth of cells (see this file's own `*_MAX_COMMANDS`
    // doc comment), not the whole board and not one call per cell.
    for (y, row) in s.game.board.iter().enumerate() {
        let row_y0 = geo.cell_point(0, y as i32).y;
        if !window_intersects(target, row_y0, row_y0 + geo.cell) {
            continue;
        }
        let row_clearing = clearing & (1 << y) != 0;
        render_via_commands::<_, ROW_MAX_COMMANDS>(target, DISPLAY_WIDTH, DISPLAY_HEIGHT, |sink| {
            for (x, &cell) in row.iter().enumerate() {
                let top_left = geo.cell_point(x as i32, y as i32);
                if row_clearing {
                    // Completed row: blink solid <-> empty before collapsing. The
                    // empty phase is what makes it read as a blink — flashing
                    // between two solid colors felt static.
                    if blink_on {
                        Rectangle::new(top_left, Size::new(geo.block(), geo.block()))
                            .into_styled(fill(TOKYO_FG))
                            .draw(sink)
                            .ok();
                    }
                    continue;
                }
                let mut color = cell;
                let mut active = false;
                if !s.game.game_over && !s.game.is_clearing() {
                    for &(dx, dy) in &s.game.current_piece.shape {
                        if (s.game.piece_pos.0 + dx as i8) as usize == x
                            && (s.game.piece_pos.1 + dy as i8) as usize == y
                        {
                            color = Some(s.game.current_piece.color);
                            active = true;
                        }
                    }
                }
                if let Some(c) = color {
                    // Everything recolors with the level — the whole board shifts
                    // palette on level-up, NES style.
                    let lc = level_variant(c, level);
                    draw_block(sink, top_left, geo.block(), lc);
                    if active {
                        // Falling piece: full light outline so it pops against
                        // the locked stack.
                        let (light, _, _) = cell_shades(lc);
                        Rectangle::new(top_left, Size::new(geo.block(), geo.block()))
                            .into_styled(
                                PrimitiveStyleBuilder::new()
                                    .stroke_color(light)
                                    .stroke_width(1)
                                    .build(),
                            )
                            .draw(sink)
                            .ok();
                    }
                }
            }
        });
    }

    // Sprint finished: FINISH box with the final time, arcade style.
    if s.is_sprint_done() {
        render_via_commands::<_, OVERLAY_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                let box_w: u32 = 110;
                let box_x = BOARD.top_left.x + (BOARD.size.width as i32 - box_w as i32) / 2;
                let go_box = Rectangle::new(Point::new(box_x, 98), Size::new(box_w, 92));
                let (_, green, green_dark) = cell_shades(crate::Color::Green);
                go_box.into_styled(fill(TOKYO_BG)).draw(sink).ok();
                go_box
                    .into_styled(
                        PrimitiveStyleBuilder::new()
                            .stroke_color(green)
                            .stroke_width(2)
                            .build(),
                    )
                    .draw(sink)
                    .ok();
                Rectangle::new(
                    go_box.top_left + Point::new(2, go_box.size.height as i32 - 4),
                    Size::new(box_w - 4, 2),
                )
                .into_styled(fill(green_dark))
                .draw(sink)
                .ok();
                const FIN_BLOCK: i32 = 6;
                let fx = BOARD.top_left.x
                    + (BOARD.size.width as i32 - word_width(b"FINISH", FIN_BLOCK)) / 2;
                draw_block_word(sink, b"FINISH", Point::new(fx, 116), FIN_BLOCK);
                let mut t: String<16> = String::new();
                fmt_time(s.elapsed_ms().min(u32::MAX as u64) as u32, &mut t);
                draw_text(
                    sink,
                    &t,
                    Point::new(box_x + box_w as i32 / 2, 168),
                    MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG),
                    Alignment::Center,
                );
            },
        );
    }

    // Game over: spell it out in blocks over the board, arcade style — on a
    // solid framed box so it reads cleanly over the locked stack.
    if s.game.is_game_over() {
        render_via_commands::<_, OVERLAY_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                const GO_BLOCK: i32 = 6;
                let box_w: u32 = 110;
                let box_x = BOARD.top_left.x + (BOARD.size.width as i32 - box_w as i32) / 2;
                let go_box = Rectangle::new(Point::new(box_x, 98), Size::new(box_w, 92));
                let (_, red, red_dark) = cell_shades(crate::Color::Red);
                go_box.into_styled(fill(TOKYO_BG)).draw(sink).ok();
                go_box
                    .into_styled(
                        PrimitiveStyleBuilder::new()
                            .stroke_color(red)
                            .stroke_width(2)
                            .build(),
                    )
                    .draw(sink)
                    .ok();
                // Inner shadow line for the beveled-box look.
                Rectangle::new(
                    go_box.top_left + Point::new(2, go_box.size.height as i32 - 4),
                    Size::new(box_w - 4, 2),
                )
                .into_styled(fill(red_dark))
                .draw(sink)
                .ok();
                let center_word = |word: &[u8]| -> i32 {
                    BOARD.top_left.x + (BOARD.size.width as i32 - word_width(word, GO_BLOCK)) / 2
                };
                draw_block_word(
                    sink,
                    b"GAME",
                    Point::new(center_word(b"GAME"), 110),
                    GO_BLOCK,
                );
                draw_block_word(
                    sink,
                    b"OVER",
                    Point::new(center_word(b"OVER"), 150),
                    GO_BLOCK,
                );
            },
        );
    }

    // Side panel: next-piece preview, then labeled stats — small dim labels
    // over big arcade values, the LEVEL value in the level's own color.
    // Framed like the playfield (and the same height) so the two read as
    // one surface.
    let cx = PANEL.top_left.x + PANEL.size.width as i32 / 2;
    let label_style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
    let value_style = MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG);
    let level_style = MultiMonoTextStyle::new(TITLE_FONT, cell_shades(palette_color(level)).1);

    render_via_commands::<_, PANEL_TOP_MAX_COMMANDS>(
        target,
        DISPLAY_WIDTH,
        DISPLAY_HEIGHT,
        |sink| {
            PANEL
                .into_styled(board_frame_style(level_accent))
                .draw(sink)
                .ok();
            draw_text(
                sink,
                "NEXT",
                Point::new(cx, 58),
                label_style,
                Alignment::Center,
            );
            if !s.game.is_game_over() {
                draw_preview(sink, &s.game.next_piece, level);
            }
            // Separator under the preview section.
            Rectangle::new(
                Point::new(PANEL.top_left.x + 8, 90),
                Size::new(PANEL.size.width - 16, 1),
            )
            .into_styled(fill(TOKYO_COMMENT))
            .draw(sink)
            .ok();
        },
    );

    // Marathon: score-chasing sections. Sprint: the race clock, lines
    // remaining out of the target, and the best time to beat.
    let mut sections: [(&str, String<16>); 4] = Default::default();
    match s.mode {
        GameMode::Marathon => {
            let mut v: String<16> = String::new();
            v.field(s.game.score);
            sections[0] = ("SCORE", v);
            let mut v: String<16> = String::new();
            v.field(level);
            sections[1] = ("LEVEL", v);
            let mut v: String<16> = String::new();
            v.field(s.game.lines);
            sections[2] = ("LINES", v);
            let mut v: String<16> = String::new();
            v.field(best_score.max(s.game.score));
            sections[3] = ("BEST", v);
        }
        GameMode::Sprint => {
            let mut v: String<16> = String::new();
            fmt_time(s.elapsed_ms().min(u32::MAX as u64) as u32, &mut v);
            sections[0] = ("TIME", v);
            let mut v: String<16> = String::new();
            v.field(level);
            sections[1] = ("LEVEL", v);
            let mut v: String<16> = String::new();
            v.field(s.game.lines.min(SPRINT_LINES))
                .put("/")
                .field(SPRINT_LINES);
            sections[2] = ("LINES", v);
            let mut v: String<16> = String::new();
            if best_sprint_ms > 0 {
                fmt_time(best_sprint_ms, &mut v);
            } else {
                v.put("-");
            }
            sections[3] = ("BEST", v);
        }
    }
    // One `render_via_commands` call per section (name + value pair) —
    // not one call for all four, matching this file's per-item discipline.
    for (i, (name, value)) in sections.iter().enumerate() {
        let label_y = 106 + i as i32 * 40;
        if !window_intersects(target, label_y - 12, label_y + 24) {
            continue;
        }
        let style = if *name == "LEVEL" {
            level_style
        } else {
            value_style
        };
        render_via_commands::<_, SECTION_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                draw_text(
                    sink,
                    name,
                    Point::new(cx, label_y),
                    label_style,
                    Alignment::Center,
                );
                draw_text(
                    sink,
                    value,
                    Point::new(cx, label_y + 20),
                    style,
                    Alignment::Center,
                );
            },
        );
    }

    if s.game.is_game_over() {
        render_via_commands::<_, HINTS_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                for (j, hint) in ["ctr: retry", "back: menu"].iter().enumerate() {
                    draw_text(
                        sink,
                        hint,
                        Point::new(cx, 272 + j as i32 * 12),
                        label_style,
                        Alignment::Center,
                    );
                }
            },
        );
    }
    if window_intersects(target, 295, 303) {
        render_via_commands::<_, PROGRESS_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                draw_level_progress(sink, &s.game);
            },
        );
    }

    if window_intersects(target, HINT.top_left.y, DISPLAY_HEIGHT) {
        render_via_commands::<_, HINT_STRIP_MAX_COMMANDS>(
            target,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            |sink| {
                HINT.into_styled(fill(TOKYO_BG)).draw(sink).ok();
                draw_text(
                    sink,
                    "<>: move  y/x: rotate  b: drop",
                    Point::new(DISPLAY_WIDTH / 2, 316),
                    MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
                    Alignment::Center,
                );
            },
        );
    }
}

#[cfg(test)]
mod tetris_command_pipeline_tests {
    use core::convert::Infallible;
    use core::fmt::Write;

    use embedded_graphics::Pixel;
    use embedded_graphics::geometry::OriginDimensions;
    use supren_render::command_count_for;

    use super::*;
    use crate::tetris::Color;

    const FB_BYTES: usize = DISPLAY_WIDTH as usize * DISPLAY_HEIGHT as usize / 2 * 3;

    /// A plain in-memory packed RGB444 framebuffer implementing both `DrawTarget`
    /// (the default, per-pixel `draw_iter` path — this is a test-only
    /// reference implementation, not meant to be fast) and `RawPixelBytes`
    /// (needed by `render_via_commands`). `supren-games` deliberately has
    /// no dependency on production framebuffer type (see this crate's
    /// `ui/display.rs` module doc), so tests build their own minimal
    /// stand-in rather than adding one.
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

    /// Verbatim copy of `render`'s pre-migration body (every draw call
    /// straight onto `target`, no `render_via_commands` batching) — the
    /// reference this module's regression tests compare the real, migrated
    /// `render` against.
    fn direct_render<D>(
        target: &mut D,
        session: Option<&TetrisSession>,
        now_ms: u64,
        best_score: u32,
        best_sprint_ms: u32,
    ) where
        D: DrawTarget<Color = Rgb444>,
    {
        const TITLE_WORD: &[u8] = b"TETRIS";
        const TITLE_BLOCK: i32 = 5;
        let title_x = (DISPLAY_WIDTH - word_width(TITLE_WORD, TITLE_BLOCK)) / 2;
        draw_block_word(target, TITLE_WORD, Point::new(title_x, 8), TITLE_BLOCK);

        let Some(s) = session else {
            return;
        };

        let clearing = s.game.clearing_rows();
        let blink_on = s.clear_blink(now_ms).unwrap_or(false);

        let level = s.game.level();
        let danger = !s.game.is_game_over()
            && s.game.board[..4]
                .iter()
                .any(|row| row.iter().any(|c| c.is_some()));
        let level_accent = if danger {
            let (_, red, red_dark) = cell_shades(crate::Color::Red);
            if (now_ms / 250).is_multiple_of(2) {
                red
            } else {
                red_dark
            }
        } else {
            cell_shades(palette_color(level)).1
        };

        for (bx, by) in [(20, 10), (28, 18), (204, 10), (212, 18)] {
            draw_block(target, Point::new(bx, by), 7, palette_color(level));
        }

        BOARD
            .into_styled(board_frame_style(level_accent))
            .draw(target)
            .ok();
        let geo = BoardGeometry::inside(BOARD, BOARD_WIDTH as i32, BOARD_HEIGHT as i32);
        draw_grid(target, &geo, GRID_COLOR);

        let ghost_d = s.game.drop_distance();
        if !s.game.game_over && !s.game.is_clearing() && ghost_d > 0 {
            let (_, ghost, _) = cell_shades(level_variant(s.game.current_piece.color, level));
            for &(dx, dy) in &s.game.current_piece.shape {
                let gx = (s.game.piece_pos.0 + dx as i8) as i32;
                let gy = (s.game.piece_pos.1 + ghost_d + dy as i8) as i32;
                Rectangle::new(geo.cell_point(gx, gy), Size::new(geo.block(), geo.block()))
                    .into_styled(
                        PrimitiveStyleBuilder::new()
                            .stroke_color(ghost)
                            .stroke_width(1)
                            .build(),
                    )
                    .draw(target)
                    .ok();
            }
        }
        for y in 0..BOARD_HEIGHT {
            let row_clearing = clearing & (1 << y) != 0;
            for x in 0..BOARD_WIDTH {
                let top_left = geo.cell_point(x as i32, y as i32);
                if row_clearing {
                    if blink_on {
                        Rectangle::new(top_left, Size::new(geo.block(), geo.block()))
                            .into_styled(fill(TOKYO_FG))
                            .draw(target)
                            .ok();
                    }
                    continue;
                }
                let mut color = s
                    .game
                    .board
                    .get(y)
                    .and_then(|row| row.get(x))
                    .copied()
                    .flatten();
                let mut active = false;
                if !s.game.game_over && !s.game.is_clearing() {
                    for &(dx, dy) in &s.game.current_piece.shape {
                        if (s.game.piece_pos.0 + dx as i8) as usize == x
                            && (s.game.piece_pos.1 + dy as i8) as usize == y
                        {
                            color = Some(s.game.current_piece.color);
                            active = true;
                        }
                    }
                }
                if let Some(c) = color {
                    let lc = level_variant(c, level);
                    draw_block(target, top_left, geo.block(), lc);
                    if active {
                        let (light, _, _) = cell_shades(lc);
                        Rectangle::new(top_left, Size::new(geo.block(), geo.block()))
                            .into_styled(
                                PrimitiveStyleBuilder::new()
                                    .stroke_color(light)
                                    .stroke_width(1)
                                    .build(),
                            )
                            .draw(target)
                            .ok();
                    }
                }
            }
        }

        if s.is_sprint_done() {
            let box_w: u32 = 110;
            let box_x = BOARD.top_left.x + (BOARD.size.width as i32 - box_w as i32) / 2;
            let go_box = Rectangle::new(Point::new(box_x, 98), Size::new(box_w, 92));
            let (_, green, green_dark) = cell_shades(crate::Color::Green);
            go_box.into_styled(fill(TOKYO_BG)).draw(target).ok();
            go_box
                .into_styled(
                    PrimitiveStyleBuilder::new()
                        .stroke_color(green)
                        .stroke_width(2)
                        .build(),
                )
                .draw(target)
                .ok();
            Rectangle::new(
                go_box.top_left + Point::new(2, go_box.size.height as i32 - 4),
                Size::new(box_w - 4, 2),
            )
            .into_styled(fill(green_dark))
            .draw(target)
            .ok();
            const FIN_BLOCK: i32 = 6;
            let fx =
                BOARD.top_left.x + (BOARD.size.width as i32 - word_width(b"FINISH", FIN_BLOCK)) / 2;
            draw_block_word(target, b"FINISH", Point::new(fx, 116), FIN_BLOCK);
            let mut t: String<16> = String::new();
            fmt_time(s.elapsed_ms().min(u32::MAX as u64) as u32, &mut t);
            draw_text(
                target,
                &t,
                Point::new(box_x + box_w as i32 / 2, 168),
                MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG),
                Alignment::Center,
            );
        }

        if s.game.is_game_over() {
            const GO_BLOCK: i32 = 6;
            let box_w: u32 = 110;
            let box_x = BOARD.top_left.x + (BOARD.size.width as i32 - box_w as i32) / 2;
            let go_box = Rectangle::new(Point::new(box_x, 98), Size::new(box_w, 92));
            let (_, red, red_dark) = cell_shades(crate::Color::Red);
            go_box.into_styled(fill(TOKYO_BG)).draw(target).ok();
            go_box
                .into_styled(
                    PrimitiveStyleBuilder::new()
                        .stroke_color(red)
                        .stroke_width(2)
                        .build(),
                )
                .draw(target)
                .ok();
            Rectangle::new(
                go_box.top_left + Point::new(2, go_box.size.height as i32 - 4),
                Size::new(box_w - 4, 2),
            )
            .into_styled(fill(red_dark))
            .draw(target)
            .ok();
            let center_word = |word: &[u8]| -> i32 {
                BOARD.top_left.x + (BOARD.size.width as i32 - word_width(word, GO_BLOCK)) / 2
            };
            draw_block_word(
                target,
                b"GAME",
                Point::new(center_word(b"GAME"), 110),
                GO_BLOCK,
            );
            draw_block_word(
                target,
                b"OVER",
                Point::new(center_word(b"OVER"), 150),
                GO_BLOCK,
            );
        }

        PANEL
            .into_styled(board_frame_style(level_accent))
            .draw(target)
            .ok();
        let cx = PANEL.top_left.x + PANEL.size.width as i32 / 2;
        let label_style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
        let value_style = MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG);
        let level_style = MultiMonoTextStyle::new(TITLE_FONT, cell_shades(palette_color(level)).1);

        draw_text(
            target,
            "NEXT",
            Point::new(cx, 58),
            label_style,
            Alignment::Center,
        );
        if !s.game.is_game_over() {
            draw_preview(target, &s.game.next_piece, level);
        }
        Rectangle::new(
            Point::new(PANEL.top_left.x + 8, 90),
            Size::new(PANEL.size.width - 16, 1),
        )
        .into_styled(fill(TOKYO_COMMENT))
        .draw(target)
        .ok();

        let mut sections: [(&str, String<16>); 4] = Default::default();
        match s.mode {
            GameMode::Marathon => {
                let mut v: String<16> = String::new();
                let _ = write!(v, "{}", s.game.score);
                sections[0] = ("SCORE", v);
                let mut v: String<16> = String::new();
                let _ = write!(v, "{level}");
                sections[1] = ("LEVEL", v);
                let mut v: String<16> = String::new();
                let _ = write!(v, "{}", s.game.lines);
                sections[2] = ("LINES", v);
                let mut v: String<16> = String::new();
                let _ = write!(v, "{}", best_score.max(s.game.score));
                sections[3] = ("BEST", v);
            }
            GameMode::Sprint => {
                let mut v: String<16> = String::new();
                fmt_time(s.elapsed_ms().min(u32::MAX as u64) as u32, &mut v);
                sections[0] = ("TIME", v);
                let mut v: String<16> = String::new();
                let _ = write!(v, "{level}");
                sections[1] = ("LEVEL", v);
                let mut v: String<16> = String::new();
                let _ = write!(v, "{}/{}", s.game.lines.min(SPRINT_LINES), SPRINT_LINES);
                sections[2] = ("LINES", v);
                let mut v: String<16> = String::new();
                if best_sprint_ms > 0 {
                    fmt_time(best_sprint_ms, &mut v);
                } else {
                    let _ = write!(v, "-");
                }
                sections[3] = ("BEST", v);
            }
        }
        for (i, (name, value)) in sections.iter().enumerate() {
            let label_y = 106 + i as i32 * 40;
            draw_text(
                target,
                name,
                Point::new(cx, label_y),
                label_style,
                Alignment::Center,
            );
            let style = if *name == "LEVEL" {
                level_style
            } else {
                value_style
            };
            draw_text(
                target,
                value,
                Point::new(cx, label_y + 20),
                style,
                Alignment::Center,
            );
        }

        if s.game.is_game_over() {
            for (j, hint) in ["ctr: retry", "back: menu"].iter().enumerate() {
                draw_text(
                    target,
                    hint,
                    Point::new(cx, 272 + j as i32 * 12),
                    label_style,
                    Alignment::Center,
                );
            }
        }
        draw_level_progress(target, &s.game);

        HINT.into_styled(fill(TOKYO_BG)).draw(target).ok();
        draw_text(
            target,
            "<>: move  y/x: rotate  b: drop",
            Point::new(DISPLAY_WIDTH / 2, 316),
            MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
            Alignment::Center,
        );
    }

    fn assert_matches_direct(
        session: Option<&TetrisSession>,
        now_ms: u64,
        best: u32,
        best_sprint: u32,
    ) {
        let mut direct = FakeFramebuf::new();
        direct_render(&mut direct, session, now_ms, best, best_sprint);

        let mut via_commands = FakeFramebuf::new();
        render(&mut via_commands, session, now_ms, best, best_sprint);

        assert!(
            direct.bytes.iter().eq(via_commands.bytes.iter()),
            "command-pipeline Tetris render must match the direct-draw path exactly"
        );
    }

    #[test]
    fn fresh_marathon_session_matches_direct_draw_pixel_for_pixel() {
        let session = TetrisSession::new(0);
        assert_matches_direct(Some(&session), 0, 12345, 0);
    }

    #[test]
    fn game_over_session_with_locked_cells_matches_direct_draw_pixel_for_pixel() {
        let mut session = TetrisSession::new(0);
        session.game.game_over = true;
        // Lock in a few cells across different rows/colors so the board
        // loop's "locked, non-active" branch is actually exercised.
        session.game.board[19][0] = Some(Color::Red);
        session.game.board[19][1] = Some(Color::Blue);
        session.game.board[18][9] = Some(Color::Green);
        assert_matches_direct(Some(&session), 5_000, 999_999, 65_432);
    }

    #[test]
    fn no_session_matches_direct_draw_pixel_for_pixel() {
        assert_matches_direct(None, 0, 0, 0);
    }

    // ── Command-count measurements — never guess a *_MAX_COMMANDS bound ──

    const PROBE_CAPACITY: usize = 4096;

    #[test]
    fn title_word_command_count_is_known_and_bounded() {
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            draw_block_word(sink, b"TETRIS", Point::new(10, 8), 5);
        });
        assert!(
            count <= TITLE_MAX_COMMANDS,
            "TETRIS title word produced {count} commands — re-measure and update \
             TITLE_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn board_row_command_count_is_known_and_bounded() {
        // Worst realistic row: every cell locked/filled (post game-over
        // stacks can be fully packed), one of them the "active" piece with
        // its extra outline stroke.
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            for x in 0..BOARD_WIDTH {
                let top_left = Point::new(x as i32 * 13, 0);
                draw_block(sink, top_left, 13, Color::Red);
                if x == 0 {
                    Rectangle::new(top_left, Size::new(13, 13))
                        .into_styled(
                            PrimitiveStyleBuilder::new()
                                .stroke_color(Rgb444::WHITE)
                                .stroke_width(1)
                                .build(),
                        )
                        .draw(sink)
                        .ok();
                }
            }
        });
        assert!(
            count <= ROW_MAX_COMMANDS,
            "a fully-locked board row produced {count} commands — re-measure and \
             update ROW_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn overlay_command_count_is_known_and_bounded() {
        // GAME OVER overlay: two 4-letter block words plus the framed box.
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            Rectangle::new(Point::new(0, 0), Size::new(110, 92))
                .into_styled(fill(TOKYO_BG))
                .draw(sink)
                .ok();
            draw_block_word(sink, b"GAME", Point::new(10, 20), 6);
            draw_block_word(sink, b"OVER", Point::new(10, 60), 6);
        });
        assert!(
            count <= OVERLAY_MAX_COMMANDS,
            "GAME OVER overlay produced {count} commands — re-measure and update \
             OVERLAY_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn section_command_count_is_known_and_bounded() {
        // Worst case: a 6-digit value at TITLE_FONT (the bigger font).
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            let label_style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
            let value_style = MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG);
            draw_text(
                sink,
                "SCORE",
                Point::new(50, 10),
                label_style,
                Alignment::Center,
            );
            draw_text(
                sink,
                "999999",
                Point::new(50, 30),
                value_style,
                Alignment::Center,
            );
        });
        assert!(
            count <= SECTION_MAX_COMMANDS,
            "a stat section produced {count} commands — re-measure and update \
             SECTION_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }

    #[test]
    fn hint_strip_command_count_is_known_and_bounded() {
        let count = command_count_for::<PROBE_CAPACITY>(|sink| {
            HINT.into_styled(fill(TOKYO_BG)).draw(sink).ok();
            draw_text(
                sink,
                "<>: move  y/x: rotate  b: drop",
                Point::new(120, 10),
                MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT),
                Alignment::Center,
            );
        });
        assert!(
            count <= HINT_STRIP_MAX_COMMANDS,
            "the control-hint strip produced {count} commands — re-measure and \
             update HINT_STRIP_MAX_COMMANDS if this genuinely grew"
        );
        assert!(count > 0);
    }
}
