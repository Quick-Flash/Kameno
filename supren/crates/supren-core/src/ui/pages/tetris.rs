/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write;

use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyle, PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use heapless::String;
use matrix_gui::prelude::*;
use supren_games::TetrisSession;
use supren_games::tetris::{BOARD_HEIGHT, BOARD_WIDTH, Tetromino};

use embedded_graphics::text::{Alignment, Text};
use multi_mono_font::MultiMonoTextStyle;

use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TITLE_FONT, TOKYO_BG, TOKYO_COMMENT, TOKYO_FG};
use crate::ui::pages::tetris_theme::{
    cell_shades, draw_block, draw_block_word, fill, fmt_time, level_variant, word_width,
};
use supren_games::{GameMode, SPRINT_LINES};

/// Faint playfield grid — just above `TOKYO_BG`, visible but unobtrusive.
const GRID_COLOR: Rgb565 = rgb565!(0x252838);

matrix_gui::free_form_region!(
    RegionId,
    (TITLE, 0, 4, 240, 28),
    (BOARD, 8, 44, 134, 264),
    (PANEL, 150, 44, 86, 264),
    (HINT, 0, 308, 240, 12),
);

/// Cell pitch in pixels; blocks are drawn 1px smaller for a grid gap.
const CELL: i32 = 13;
const BLOCK: u32 = 12;
/// Playfield origin — inside the BOARD frame's 1px border + 1px padding.
const ORIGIN: Point = Point::new(10, 46);

/// Next-piece preview: smaller cells, drawn inside the panel below the
/// "NEXT" label (fixed offsets within the PANEL region).
const PREVIEW_CELL: i32 = 8;
const PREVIEW_BLOCK: u32 = 7;
const PREVIEW_ORIGIN: Point = Point::new(166, 64);

/// Playfield/panel frame — the stroke takes the current level's color, so
/// the whole surface visibly shifts hue on level-up along with the pieces.
fn board_frame_style(accent: Rgb565) -> PrimitiveStyle<Rgb565> {
    PrimitiveStyleBuilder::new()
        .fill_color(TOKYO_BG)
        .stroke_color(accent)
        .stroke_width(1)
        .build()
}

/// Draws the next-piece preview in the panel (piece shapes fit a 4×2 box),
/// in the current level's palette.
fn draw_preview<D>(ui: &mut Ui<'_, D, Rgb565>, piece: &Tetromino, level: u32)
where
    D: DrawTarget<Color = Rgb565>,
{
    for &(dx, dy) in &piece.shape {
        let top_left =
            PREVIEW_ORIGIN + Point::new(dx as i32 * PREVIEW_CELL, dy as i32 * PREVIEW_CELL);
        draw_block(
            ui,
            top_left,
            PREVIEW_BLOCK,
            level_variant(piece.color, level),
        );
    }
}

/// Faint cell grid inside the playfield, drawn under the blocks — makes
/// column/row positions easier to judge.
fn draw_grid<D>(ui: &mut Ui<'_, D, Rgb565>)
where
    D: DrawTarget<Color = Rgb565>,
{
    let h = (BOARD_HEIGHT as i32 * CELL - 1) as u32;
    let w = (BOARD_WIDTH as i32 * CELL - 1) as u32;
    for i in 1..BOARD_WIDTH as i32 {
        ui.draw(
            &Rectangle::new(ORIGIN + Point::new(i * CELL - 1, 0), Size::new(1, h))
                .into_styled(fill(GRID_COLOR)),
        )
        .ok();
    }
    for j in 1..BOARD_HEIGHT as i32 {
        ui.draw(
            &Rectangle::new(ORIGIN + Point::new(0, j * CELL - 1), Size::new(w, 1))
                .into_styled(fill(GRID_COLOR)),
        )
        .ok();
    }
}

/// Level progress: 10 mini blocks along the panel bottom, one per line
/// toward the next level, in the current level's cycle color. Empty slots
/// are dark outlines.
fn draw_level_progress<D>(
    ui: &mut Ui<'_, D, Rgb565>,
    game: &supren_games::tetris::Tetris<supren_games::rng::XorShift64>,
) where
    D: DrawTarget<Color = Rgb565>,
{
    use crate::ui::pages::tetris_theme::level_color;

    const P_BLOCK: i32 = 8;
    let panel = PANEL.rectangle();
    let x0 = panel.top_left.x + (panel.size.width as i32 - 10 * P_BLOCK) / 2;
    let y = panel.top_left.y + panel.size.height as i32 - P_BLOCK - 5;
    let filled = (game.lines % 10) as i32;
    let color = level_color(game.level());
    for i in 0..10 {
        let p = Point::new(x0 + i * P_BLOCK, y);
        if i < filled {
            draw_block(ui, p, (P_BLOCK - 1) as u32, color);
        } else {
            ui.draw(
                &Rectangle::new(p, Size::new((P_BLOCK - 1) as u32, (P_BLOCK - 1) as u32))
                    .into_styled(
                        PrimitiveStyleBuilder::new()
                            .stroke_color(TOKYO_COMMENT)
                            .stroke_width(1)
                            .build(),
                    ),
            )
            .ok();
        }
    }
}

pub fn render<D>(
    ui: &mut Ui<'_, D, Rgb565>,
    session: Option<&TetrisSession>,
    now_ms: u64,
    best_score: u32,
    best_sprint_ms: u32,
) where
    D: DrawTarget<Color = Rgb565>,
{
    // Mini block-letter title, matching the start menu's logo. Raw draw each
    // frame — static pixels, and the page repaints continuously anyway.
    const TITLE_WORD: &[u8] = b"TETRIS";
    const TITLE_BLOCK: i32 = 5;
    let title_x = (DISPLAY_WIDTH - word_width(TITLE_WORD, TITLE_BLOCK)) / 2;
    draw_block_word(ui, TITLE_WORD, Point::new(title_x, 8), TITLE_BLOCK);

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
        let (_, red, red_dark) = cell_shades(supren_games::tetris::Color::Red);
        if (now_ms / 250).is_multiple_of(2) {
            red
        } else {
            red_dark
        }
    } else {
        cell_shades(crate::ui::pages::tetris_theme::level_color(level)).1
    };

    // Mini blocks flanking the title, in the level color — a little arcade
    // marquee that recolors on level-up.
    for (bx, by) in [(20, 10), (28, 18), (204, 10), (212, 18)] {
        draw_block(
            ui,
            Point::new(bx, by),
            7,
            crate::ui::pages::tetris_theme::level_color(level),
        );
    }

    // Playfield: frame + background, then every occupied cell (locked blocks
    // plus the falling piece). Repainted whole each frame — the page renders
    // continuously while active.
    ui.draw(
        &BOARD
            .rectangle()
            .into_styled(board_frame_style(level_accent)),
    )
    .ok();
    draw_grid(ui);

    // Ghost piece: outline at the landing position, under everything. Uses
    // the base shade — the dark shade is invisible against the board bg for
    // the dimmer hues (red/blue). Still reads as "ghost" vs the active
    // piece, which is filled with a light outline.
    let ghost_d = s.game.drop_distance();
    if !s.game.game_over && !s.game.is_clearing() && ghost_d > 0 {
        let (_, ghost, _) = cell_shades(level_variant(s.game.current_piece.color, level));
        for &(dx, dy) in &s.game.current_piece.shape {
            let gx = (s.game.piece_pos.0 + dx as i8) as i32;
            let gy = (s.game.piece_pos.1 + ghost_d + dy as i8) as i32;
            ui.draw(
                &Rectangle::new(
                    ORIGIN + Point::new(gx * CELL, gy * CELL),
                    Size::new(BLOCK, BLOCK),
                )
                .into_styled(
                    PrimitiveStyleBuilder::new()
                        .stroke_color(ghost)
                        .stroke_width(1)
                        .build(),
                ),
            )
            .ok();
        }
    }
    for y in 0..BOARD_HEIGHT {
        let row_clearing = clearing & (1 << y) != 0;
        for x in 0..BOARD_WIDTH {
            let top_left = ORIGIN + Point::new(x as i32 * CELL, y as i32 * CELL);
            if row_clearing {
                // Completed row: blink solid <-> empty before collapsing. The
                // empty phase is what makes it read as a blink — flashing
                // between two solid colors felt static.
                if blink_on {
                    ui.draw(
                        &Rectangle::new(top_left, Size::new(BLOCK, BLOCK))
                            .into_styled(fill(TOKYO_FG)),
                    )
                    .ok();
                }
                continue;
            }
            let mut color = s.game.board[y][x];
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
                draw_block(ui, top_left, BLOCK, lc);
                if active {
                    // Falling piece: full light outline so it pops against
                    // the locked stack.
                    let (light, _, _) = cell_shades(lc);
                    ui.draw(
                        &Rectangle::new(top_left, Size::new(BLOCK, BLOCK)).into_styled(
                            PrimitiveStyleBuilder::new()
                                .stroke_color(light)
                                .stroke_width(1)
                                .build(),
                        ),
                    )
                    .ok();
                }
            }
        }
    }

    // Sprint finished: FINISH box with the final time, arcade style.
    if s.is_sprint_done() {
        let board = BOARD.rectangle();
        let box_w: u32 = 110;
        let box_x = board.top_left.x + (board.size.width as i32 - box_w as i32) / 2;
        let go_box = Rectangle::new(Point::new(box_x, 98), Size::new(box_w, 92));
        let (_, green, green_dark) = cell_shades(supren_games::tetris::Color::Green);
        ui.draw(&go_box.into_styled(fill(TOKYO_BG))).ok();
        ui.draw(
            &go_box.into_styled(
                PrimitiveStyleBuilder::new()
                    .stroke_color(green)
                    .stroke_width(2)
                    .build(),
            ),
        )
        .ok();
        ui.draw(
            &Rectangle::new(
                go_box.top_left + Point::new(2, go_box.size.height as i32 - 4),
                Size::new(box_w - 4, 2),
            )
            .into_styled(fill(green_dark)),
        )
        .ok();
        const FIN_BLOCK: i32 = 6;
        let fx =
            board.top_left.x + (board.size.width as i32 - word_width(b"FINISH", FIN_BLOCK)) / 2;
        draw_block_word(ui, b"FINISH", Point::new(fx, 116), FIN_BLOCK);
        let mut t: String<16> = String::new();
        fmt_time(s.elapsed_ms().min(u32::MAX as u64) as u32, &mut t);
        ui.draw(&Text::with_alignment(
            &t,
            Point::new(box_x + box_w as i32 / 2, 168),
            MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG),
            Alignment::Center,
        ))
        .ok();
    }

    // Game over: spell it out in blocks over the board, arcade style — on a
    // solid framed box so it reads cleanly over the locked stack.
    if s.game.is_game_over() {
        const GO_BLOCK: i32 = 6;
        let board = BOARD.rectangle();
        let box_w: u32 = 110;
        let box_x = board.top_left.x + (board.size.width as i32 - box_w as i32) / 2;
        let go_box = Rectangle::new(Point::new(box_x, 98), Size::new(box_w, 92));
        let (_, red, red_dark) = cell_shades(supren_games::tetris::Color::Red);
        ui.draw(&go_box.into_styled(fill(TOKYO_BG))).ok();
        ui.draw(
            &go_box.into_styled(
                PrimitiveStyleBuilder::new()
                    .stroke_color(red)
                    .stroke_width(2)
                    .build(),
            ),
        )
        .ok();
        // Inner shadow line for the beveled-box look.
        ui.draw(
            &Rectangle::new(
                go_box.top_left + Point::new(2, go_box.size.height as i32 - 4),
                Size::new(box_w - 4, 2),
            )
            .into_styled(fill(red_dark)),
        )
        .ok();
        let center_word = |word: &[u8]| -> i32 {
            board.top_left.x + (board.size.width as i32 - word_width(word, GO_BLOCK)) / 2
        };
        draw_block_word(ui, b"GAME", Point::new(center_word(b"GAME"), 110), GO_BLOCK);
        draw_block_word(ui, b"OVER", Point::new(center_word(b"OVER"), 150), GO_BLOCK);
    }

    // Side panel: next-piece preview, then labeled stats — small dim labels
    // over big arcade values, the LEVEL value in the level's own color.
    // Framed like the playfield (and the same height) so the two read as
    // one surface.
    ui.draw(
        &PANEL
            .rectangle()
            .into_styled(board_frame_style(level_accent)),
    )
    .ok();
    let panel = PANEL.rectangle();
    let cx = panel.top_left.x + panel.size.width as i32 / 2;
    let label_style = MultiMonoTextStyle::new(BODY_FONT, TOKYO_COMMENT);
    let value_style = MultiMonoTextStyle::new(TITLE_FONT, TOKYO_FG);
    let level_style = MultiMonoTextStyle::new(
        TITLE_FONT,
        crate::ui::pages::tetris_theme::cell_shades(crate::ui::pages::tetris_theme::level_color(
            level,
        ))
        .1,
    );

    ui.draw(&Text::with_alignment(
        "NEXT",
        Point::new(cx, 58),
        label_style,
        Alignment::Center,
    ))
    .ok();
    if !s.game.is_game_over() {
        draw_preview(ui, &s.game.next_piece, level);
    }
    // Separator under the preview section.
    ui.draw(
        &Rectangle::new(
            Point::new(panel.top_left.x + 8, 90),
            Size::new(panel.size.width - 16, 1),
        )
        .into_styled(fill(TOKYO_COMMENT)),
    )
    .ok();

    // Marathon: score-chasing sections. Sprint: the race clock, lines
    // remaining out of the target, and the best time to beat.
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
        ui.draw(&Text::with_alignment(
            name,
            Point::new(cx, label_y),
            label_style,
            Alignment::Center,
        ))
        .ok();
        let style = if *name == "LEVEL" {
            level_style
        } else {
            value_style
        };
        ui.draw(&Text::with_alignment(
            value,
            Point::new(cx, label_y + 20),
            style,
            Alignment::Center,
        ))
        .ok();
    }

    if s.game.is_game_over() {
        for (j, hint) in ["ctr: retry", "<: menu"].iter().enumerate() {
            ui.draw(&Text::with_alignment(
                hint,
                Point::new(cx, 272 + j as i32 * 12),
                label_style,
                Alignment::Center,
            ))
            .ok();
        }
    }
    draw_level_progress(ui, &s.game);

    ui.lazy_draw(HINT.id(), |ui| {
        ui.add(
            Label::new(HINT, "<>: move  ^: rotate  v: drop")
                .with_font(BODY_FONT)
                .with_color(TOKYO_COMMENT)
                .with_align(HorizontalAlign::Center),
        )
    });
}
