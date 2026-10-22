/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! PICO-8 `draw_game`, `draw_menu`, and `draw_logo` primitives.

use crate::pico8::Pico8;
use supren_no_panic::no_panic;

use super::data;
use super::engine::{T_BISHOP, T_EMPTY, T_KING, T_KNIGHT, T_PAWN, T_QUEEN, T_ROOK, T_WHITE};
use super::game::{BigTextKind, CheckmateGame, GamePhase, UiMode};

const SPRITELIST: [i32; 7] = [0, 4, 8, 10, 6, 12, 14];
const BOARD_OFFSET: i32 = 16;
const PREVIOUS_ARROW_ALPHA: f32 = 0.6;
// PICO-8 palette table is 1-based: dpal[1]..dpal[15].
const DPAL: [i32; 16] = [0, 0, 1, 1, 2, 1, 13, 6, 4, 4, 9, 3, 13, 1, 13, 14];

#[no_panic]
fn palt_red<P: Pico8>(p: &mut P) {
    p.palt(0, false);
    p.palt(8, true);
}

#[no_panic]
fn pal_gb<P: Pico8>(p: &mut P) {
    p.pal(0, 2);
    p.pal(5, 13);
}

#[no_panic]
fn pal_blk2<P: Pico8>(p: &mut P) {
    p.pal(7, 2);
    p.pal(6, 13);
    p.pal(5, 13);
    p.pal(0, 7);
}

#[no_panic]
pub fn draw<P: Pico8>(game: &CheckmateGame, p: &mut P) {
    p.pal_reset();
    match game.phase {
        GamePhase::Logo => draw_logo(p),
        GamePhase::Menu => draw_menu(game, p),
        GamePhase::Game => draw_game(game, p),
    }
    if game.fade_perc > 0.0 {
        dofade(p, game.fade_perc);
    }
    if game.whiteout > 0 {
        for color in 0..=15 {
            p.pal(color, 7);
        }
    }
}

/// Cart `dofade()` palette reduction.
#[no_panic]
fn dofade<P: Pico8>(p: &mut P, fade_perc: f32) {
    let percent = (fade_perc.clamp(0.0, 1.0) * 100.0) as i32;
    for color in 1..=15 {
        let steps = ((percent as f32 + color as f32 * 1.46) / 22.0) as i32;
        let mut mapped = color;
        for _ in 0..steps {
            mapped = DPAL.get(mapped as usize).copied().unwrap_or(mapped);
        }
        p.pal(color, mapped);
    }
}

#[no_panic]
pub fn draw_logo<P: Pico8>(p: &mut P) {
    p.rectfill(0, 0, 127, 127, 12);
    p.sspr(78, 85, 50, 43, 39, 39, 50, 43, false, false);
}

#[no_panic]
pub fn draw_menu<P: Pico8>(game: &CheckmateGame, p: &mut P) {
    p.rectfill(0, 0, 127, 127, 6);
    for x in -3..=4 {
        for y in -3..=3 {
            if (x + y) % 2 == 0 {
                let px = x * 32 - y * 8 + game.menu_scroll_x as i32;
                let py = y * 32 + x * 8 + game.menu_scroll_y as i32;
                fill_polygon(
                    p,
                    [
                        px as f32,
                        py as f32,
                        (px + 31) as f32,
                        (py + 8) as f32,
                        (px + 23) as f32,
                        (py + 39) as f32,
                        (px - 8) as f32,
                        (py + 31) as f32,
                    ],
                    13,
                    false,
                );
            }
        }
    }
    // Cart `draw_menu()` uses the title region from the sprite sheet.
    let logo_y = game.logo_y as i32;
    p.sspr(32, 16, 96, 16, 16, logo_y, 96, 16, false, false);
    p.sspr(81, 32, 30, 11, 16, logo_y - 11, 30, 11, false, false);
    p.sspr(81, 43, 45, 11, 43, logo_y - 11, 45, 11, false, false);
    draw_menu_panel(game, p, 22, 34);
    p.print("v6", 2, 122, 2);
}

#[no_panic]
fn draw_menu_panel<P: Pico8>(game: &CheckmateGame, p: &mut P, x: i32, y: i32) {
    let row_count = 3 + game.white_cpu as i32 + game.black_cpu as i32;
    let panel_bottom = y + row_count * 16 + 3;
    p.rectfill(x, y, x + 83, panel_bottom, 2);
    p.rect(x, y, x + 83, panel_bottom, 7);

    let mut selected_row = 0;
    let mut row = 0;
    for index in 0..5 {
        let visible = match index {
            1 => game.white_cpu,
            3 => game.black_cpu,
            _ => true,
        };
        if visible {
            if index == game.game_menu_selection as i32 {
                selected_row = row;
            }
            row += 1;
        }
    }
    let (highlight_x, highlight_w) = if game.game_menu_selection == 4 {
        (x + 27, x + 69)
    } else {
        (x + 18, x + 80)
    };
    p.rectfill(
        highlight_x,
        y + 6 + selected_row * 16,
        highlight_w,
        y + 16 + selected_row * 16,
        7,
    );

    let mut row = 0;
    let white_status = if game.white_cpu { "computer" } else { "human" };
    let black_status = if game.black_cpu { "computer" } else { "human" };
    drawpiece(p, x + 4, y + row * 16 + 2, T_PAWN, T_WHITE, false, false);
    print_centered_outlined(p, white_status, x + 49, y + row * 16 + 9);
    row += 1;
    if game.white_cpu {
        print_centered_outlined(p, game.white_difficulty.label(), x + 49, y + row * 16 + 9);
        row += 1;
    }
    drawpiece(p, x + 4, y + row * 16 + 2, T_PAWN, -1, false, false);
    print_centered_outlined(p, black_status, x + 49, y + row * 16 + 9);
    row += 1;
    if game.black_cpu {
        print_centered_outlined(p, game.black_difficulty.label(), x + 49, y + row * 16 + 9);
        row += 1;
    }
    print_centered_outlined(p, "play", x + 49, y + row * 16 + 9);
    p.palt(8, true);
    if game.game_menu_selection != 4 {
        p.sspr(
            8,
            48,
            5,
            7,
            x + 23 - game.seloffset as i32,
            y + 8 + selected_row * 16,
            5,
            7,
            false,
            false,
        );
        p.sspr(
            8,
            48,
            5,
            7,
            x + 69 + game.seloffset as i32,
            y + 8 + selected_row * 16,
            5,
            7,
            true,
            false,
        );
    }
    p.palt(8, false);
    palt_red(p);
    pal_gb(p);
    p.spr(
        66,
        x - 11 + game.seloffset as i32 + if game.game_menu_selection == 4 { 24 } else { 0 },
        y + 7 + selected_row * 16,
        2,
        2,
        false,
        false,
    );
    p.pal_reset();
}

#[no_panic]
fn print_centered_outlined<P: Pico8>(p: &mut P, text: &str, center_x: i32, y: i32) {
    p.print_outlined(text, center_x - text.len() as i32 * 2, y, 7, 2);
}

#[no_panic]
pub fn draw_game<P: Pico8>(game: &CheckmateGame, p: &mut P) {
    p.rectfill(0, 0, 127, 127, 2);
    p.rectfill(0, BOARD_OFFSET, 127, 127, 13);
    for x in 0..8 {
        for y in 0..8 {
            let tx = x * 16;
            let ty = BOARD_OFFSET + y * 14;
            if (x + y) % 2 == 0 {
                p.rectfill(tx, ty, tx + 15, ty + 13, 6);
            }
        }
    }
    if game.ui_mode != UiMode::Animation {
        if let Some(mov) = game.last_move {
            let sx = game.mailbox.x120(mov.from()) as i32 * 16 + 8;
            let sy = BOARD_OFFSET + game.mailbox.y120(mov.from()) as i32 * 14 + 7;
            let dx = game.mailbox.x120(mov.to()) as i32 * 16 + 8;
            let dy = BOARD_OFFSET + game.mailbox.y120(mov.to()) as i32 * 14 + 7;
            draw_arrow(p, sx, sy, dx, dy, 5, true);
        }
    }
    for x in 0..8 {
        for y in 0..8 {
            let tx = x * 16;
            let ty = BOARD_OFFSET + y * 14;
            let loc = game.mailbox.sq64(x as usize + y as usize * 8);
            if game.movedot(loc) == 1 || game.movedot(loc) == 3 {
                palt_red(p);
                if game.board.color(
                    game.mailbox
                        .sq64(game.selected_x as usize + game.selected_y as usize * 8),
                ) == T_WHITE
                {
                    pal_gb(p);
                } else {
                    pal_blk2(p);
                }
                p.spr(
                    if game.movedot(loc) == 1 { 32 } else { 34 },
                    tx,
                    ty,
                    2,
                    2,
                    false,
                    false,
                );
                p.pal_reset();
            }
        }
    }
    if matches!(game.ui_mode, UiMode::Move | UiMode::Promo) {
        let target = game
            .mailbox
            .sq64(game.cursor_x as usize + game.cursor_y as usize * 8);
        if game.movedot(target) > 0 && game.movedot(target) <= 3 {
            let sx = game.selected_x as i32 * 16 + 8;
            let sy = BOARD_OFFSET + game.selected_y as i32 * 14 + 7;
            let dx = game.cursor_x as i32 * 16 + 8;
            let dy = BOARD_OFFSET + game.cursor_y as i32 * 14 + 7;
            draw_arrow(p, sx, sy + 1, dx, dy + 1, 2, false);
            draw_arrow(p, sx, sy, dx, dy, 8, false);
        }
    }
    for x in 0..8 {
        for y in 0..8 {
            let loc = game.mailbox.sq64(x as usize + y as usize * 8);
            let piece = game.board.piece(loc);
            if piece == T_EMPTY {
                continue;
            }
            let hover = x == game.selected_x as i32 && y == game.selected_y as i32;
            let selected = matches!(game.ui_mode, UiMode::Move | UiMode::Promo) && hover;
            let selected_loc = game
                .mailbox
                .sq64(game.selected_x as usize + game.selected_y as usize * 8);
            let capture_outline = (game.movedot(loc) == 2 || game.movedot(loc) == 4)
                && game.board.color(loc) != game.board.color(selected_loc);
            let outline = capture_outline
                || (game.check && piece == T_KING && game.board.side == game.board.color(loc));
            let y_offset = if hover { 4 } else { 3 };
            drawpiece(
                p,
                tx(x),
                BOARD_OFFSET + y * 14 - y_offset,
                piece,
                game.board.color(loc),
                outline,
                selected,
            );
        }
    }
    if game.ui_mode == UiMode::Animation {
        for animation in &game.animations {
            if animation.delay <= 0 {
                if animation.j.abs() > 0.5 {
                    palt_red(p);
                    p.spr(
                        0,
                        animation.x as i32 + 1,
                        animation.y as i32 + 1,
                        2,
                        2,
                        false,
                        false,
                    );
                    p.pal_reset();
                }
                drawpiece(
                    p,
                    animation.x as i32,
                    animation.y as i32 - animation.j as i32,
                    animation.piece,
                    animation.color,
                    false,
                    false,
                );
            }
        }
    }
    for text in &game.big_text {
        draw_big_text(p, text.kind, text.inverse, text.x as i32, text.y as i32);
    }
    draw_cursor(
        p,
        game.cursor_x as i32 * 16 + 9 - game.seloffset as i32,
        BOARD_OFFSET + game.cursor_y as i32 * 14 + 8 - game.seloffset as i32,
        game.board.side,
    );
    if !game.info_display.is_empty() {
        p.print(&game.info_display, 5, 5, 7);
    }
    if game.cputurn() && game.ui_mode != UiMode::Animation {
        let dots = match (game.frame / 8) % 4 {
            0 => ".",
            1 => "..",
            2 => "...",
            _ => "",
        };
        p.print(dots, 5 + game.info_display.len() as i32 * 4, 9, 7);
    }
    if game.ui_mode == UiMode::Promo {
        draw_promotion(game, p, game.promotion_height as i32);
    }
    if game.ui_mode == UiMode::GameMenu {
        draw_game_menu(game, p, game.game_menu_height as i32);
    }
    if game.ui_mode == UiMode::Over {
        p.print("press x to continue", 25, 118, 7);
    }
}

#[no_panic]
fn draw_big_text<P: Pico8>(p: &mut P, kind: BigTextKind, inverse: bool, x: i32, y: i32) {
    palt_red(p);
    let (sx, sy, sw, sh) = match kind {
        BigTextKind::Check => (32, 16, 53, 16),
        BigTextKind::Mate => (85, 16, 43, 16),
        BigTextKind::Draw => (32, 32, 49, 16),
    };
    for (dx, dy, color) in [(1, 1, 2), (13, 6, 4), (9, 3, 13)] {
        p.pal(7, if inverse && color == 2 { 1 } else { color });
        p.sspr(sx, sy, sw, sh, x + dx, y + dy, sw, sh, false, false);
    }
    p.pal(7, if inverse { 2 } else { 7 });
    p.sspr(sx, sy, sw, sh, x, y, sw, sh, false, false);
    p.pal_reset();
}

#[no_panic]
fn draw_arrow<P: Pico8>(
    p: &mut P,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: i32,
    blend_background: bool,
) {
    if x0 == x1 && y0 == y1 {
        return;
    }
    let geometry_x0 = x0;
    let geometry_x1 = x1;
    const FP: i64 = 1 << 16;
    let dx = (geometry_x1 - geometry_x0) as i64;
    let dy = (y1 - y0) as i64;
    let distance = (isqrt((dx * dx + dy * dy) as u64) as i64).max(1);
    let ux = dx * FP / distance;
    let uy = dy * FP / distance;
    let stem_x = geometry_x1 as i64 * FP - ux * 7;
    let stem_y = y1 as i64 * FP - uy * 7;
    let px = -uy;
    let py = ux;
    fill_polygon_fixed(
        p,
        [
            geometry_x0 as i64 * FP + px * 3,
            y0 as i64 * FP + py * 3,
            stem_x + px * 3,
            stem_y + py * 3,
            stem_x - px * 3,
            stem_y - py * 3,
            geometry_x0 as i64 * FP - px * 3,
            y0 as i64 * FP - py * 3,
        ],
        color,
        blend_background,
    );
    fill_polygon_fixed(
        p,
        [
            stem_x + px * 6,
            stem_y + py * 6,
            stem_x - px * 6,
            stem_y - py * 6,
            geometry_x1 as i64 * FP,
            y1 as i64 * FP,
            geometry_x1 as i64 * FP,
            y1 as i64 * FP,
        ],
        color,
        blend_background,
    );
    if blend_background {
        draw_blended_sprite64(p, x0, y0, color);
        p.pset_blended(
            geometry_x1,
            y1,
            color,
            arrow_background_color(geometry_x1, y1),
            PREVIOUS_ARROW_ALPHA,
        );
    } else {
        p.pal(8, color);
        p.spr(64, x0 - 8, y0 - 7, 2, 2, false, false);
        p.pal_reset();
        p.pset(geometry_x1, y1, color);
    }
}

#[no_panic]
fn draw_blended_sprite64<P: Pico8>(p: &mut P, x: i32, y: i32, color: i32) {
    // Sprite 64 occupies source pixels (0..15, 32..47). PICO-8's source
    // sprite uses color 0 as transparency and color 8 for the marker.
    for sy in 0..16 {
        for sx in 0..16 {
            let packed = data::GFX_DATA[(32 + sy) * 64 + sx / 2];
            let source = if sx % 2 == 0 {
                packed >> 4
            } else {
                packed & 0x0f
            };
            if source == 0 {
                continue;
            }
            let px = x - 8 + sx as i32;
            let py = y - 7 + sy as i32;
            p.pset_blended(
                px,
                py,
                color,
                arrow_background_color(px, py),
                PREVIOUS_ARROW_ALPHA,
            );
        }
    }
}

#[no_panic]
fn isqrt(value: u64) -> u64 {
    let mut result = 0;
    while (result + 1) * (result + 1) <= value {
        result += 1;
    }
    result
}

#[no_panic]
fn fill_polygon_fixed<P: Pico8>(p: &mut P, points: [i64; 8], color: i32, blend_background: bool) {
    const FP: i64 = 1 << 16;
    let mut quantized = [0i32; 8];
    for (index, point) in points.iter().enumerate() {
        quantized[index] = point.div_euclid(FP) as i32;
    }
    fill_polygon_quantized(p, quantized, color, blend_background);
}

#[no_panic]
fn fill_polygon<P: Pico8>(p: &mut P, points: [f32; 8], color: i32, blend_background: bool) {
    let mut quantized = [0i32; 8];
    for (index, point) in points.iter().enumerate() {
        quantized[index] = supren_math::floor(*point) as i32;
    }
    fill_polygon_quantized(p, quantized, color, blend_background);
}

#[no_panic]
fn fill_polygon_quantized<P: Pico8>(
    p: &mut P,
    quantized: [i32; 8],
    color: i32,
    blend_background: bool,
) {
    let mut left = [128i32; 128];
    let mut right = [-1i32; 128];
    let mut min_y = 128;
    let mut max_y = -1;
    for edge in 0..4 {
        let next = (edge + 1) % 4;
        let (mut x0, mut y0) = (quantized[edge * 2], quantized[edge * 2 + 1]);
        let (mut x1, mut y1) = (quantized[next * 2], quantized[next * 2 + 1]);
        if y0 > y1 {
            core::mem::swap(&mut x0, &mut x1);
            core::mem::swap(&mut y0, &mut y1);
        }
        if y0 == y1 || y1 < 0 || y0 > 127 {
            continue;
        }
        // `y0 < y1` here; `checked_div` just keeps the divisions panic-free.
        let step = |num: i32, den: i32| num.checked_div(den).unwrap_or(0);
        if y0 < 0 {
            x0 += step((0 - y0) * (x1 - x0), y1 - y0);
            y0 = 0;
        }
        if y1 > 127 {
            x1 = x0 + step((127 - y0) * (x1 - x0), y1 - y0);
            y1 = 127;
        }
        if y0 == y1 {
            continue;
        }
        for y in y0..=y1 {
            let x = x0 + step((y - y0) * (x1 - x0), y1 - y0);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
            if let Some(l) = left.get_mut(y as usize) {
                *l = (*l).min(x);
            }
            if let Some(r) = right.get_mut(y as usize) {
                *r = (*r).max(x);
            }
        }
    }
    for y in min_y..=max_y {
        let (Some(&l), Some(&r)) = (left.get(y as usize), right.get(y as usize)) else {
            continue;
        };
        let x0 = l.max(0);
        let x1 = r.min(127);
        if x0 > x1 {
            continue;
        }
        if blend_background {
            for x in x0..=x1 {
                p.pset_blended(
                    x,
                    y,
                    color,
                    arrow_background_color(x, y),
                    PREVIOUS_ARROW_ALPHA,
                );
            }
        } else {
            p.rectfill(x0, y, x1, y, color);
        }
    }
}

#[no_panic]
fn arrow_background_color(x: i32, y: i32) -> i32 {
    if y >= BOARD_OFFSET {
        let board_x = (x / 16).clamp(0, 7);
        let board_y = ((y - BOARD_OFFSET) / 14).clamp(0, 7);
        if (board_x + board_y) % 2 == 0 { 6 } else { 13 }
    } else {
        2
    }
}

#[no_panic]
fn draw_promotion<P: Pico8>(game: &CheckmateGame, p: &mut P, height: i32) {
    if height <= 0 {
        return;
    }
    p.clip(22, 65, 84, height);
    p.rectfill(22, 65, 105, 64 + height, 2);
    p.rect(22, 65, 105, 98, 7);
    p.print("promote pawn", 38, 67, 7);
    let pieces = [T_QUEEN, T_ROOK, T_BISHOP, T_KNIGHT];
    for (index, piece) in pieces.into_iter().enumerate() {
        let x = 27 + index as i32 * 20;
        let y = if index == game.promotion_selection as usize {
            78
        } else {
            79
        };
        drawpiece(p, x, y, piece, game.board.side, false, false);
    }
    draw_cursor(
        p,
        27 + game.promotion_selection as i32 * 20 + 8 + game.seloffset as i32,
        78 + game.seloffset as i32,
        game.board.side,
    );
    p.clip_reset();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pico_checkmate::data;
    use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};

    fn draw_frame(game: &CheckmateGame) {
        let mut state = Pico8State::new();
        let mut pixels = [[[0u8; 3]; (240) / 2]; 128];
        let target = ScreenTarget {
            buf: &mut pixels,
            origin_x: 0,
            origin_y: 0,
            scale: 1,
            crop_x: 0,
            native_h: 128,
        };
        let mut screen = Pico8Screen::with_target(&mut state, target).with_gfx(&data::GFX_DATA);
        draw(game, &mut screen);
    }

    #[test]
    fn logo_menu_and_board_render_without_panicking() {
        let mut game = CheckmateGame::new();
        draw_frame(&game);
        for _ in 0..60 {
            game.tick();
        }
        draw_frame(&game);
        game.start_game();
        for _ in 0..120 {
            game.tick();
        }
        draw_frame(&game);
    }
}

#[no_panic]
fn draw_game_menu<P: Pico8>(game: &CheckmateGame, p: &mut P, height: i32) {
    if height <= 0 {
        return;
    }
    let y = 102 - height / 2;
    p.clip(32, y, 64, height);
    p.rectfill(32, y, 95, y + height - 1, 2);
    p.rect(32, y, 95, y + height - 1, 7);
    for (index, text) in ["take back", "restart", "quit"].into_iter().enumerate() {
        let row_y = y + 5 + index as i32 * 10;
        if index == game.game_menu_selection as usize {
            p.rectfill(39, row_y - 1, 92, row_y + 8, 7);
        }
        p.print(
            text,
            42,
            row_y,
            if index == game.game_menu_selection as usize {
                2
            } else {
                7
            },
        );
    }
    p.clip_reset();
}

#[no_panic]
const fn tx(x: i32) -> i32 {
    x * 16
}

#[no_panic]
fn drawpiece<P: Pico8>(
    p: &mut P,
    x: i32,
    y: i32,
    piece: i8,
    side: i8,
    outline: bool,
    selected: bool,
) {
    let Some(&sprite) = SPRITELIST.get(piece as usize) else {
        debug_assert!(false, "drawpiece: no sprite for piece {piece}");
        return;
    };
    if selected {
        palt_red(p);
        p.pal(0, 8);
        p.pal(5, 8);
        p.pal(6, 8);
        p.pal(7, 8);
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            p.spr(sprite, x + dx, y + dy, 2, 2, false, false);
        }
        p.pal_reset();
    }
    if outline {
        p.pal(7, 8);
        p.pal(0, 8);
    }
    palt_red(p);
    if side == -1 {
        p.pal(7, 2);
        p.pal(6, 2);
        p.pal(0, 7);
    } else {
        pal_gb(p);
    }
    if outline {
        p.pal(7, 8);
        p.pal(0, 8);
    }
    p.spr(sprite, x, y, 2, 2, false, false);
    p.pal_reset();
}

#[no_panic]
fn draw_cursor<P: Pico8>(p: &mut P, x: i32, y: i32, side: i8) {
    palt_red(p);
    pal_gb(p);
    p.spr(if side == -1 { 101 } else { 2 }, x, y, 2, 2, false, false);
    p.pal_reset();
}
