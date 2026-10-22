/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! PICO-8 2048 draw path. Coordinates preserve the source's 128x128 canvas.

use crate::pico8::Pico8;
use crate::pico8::math::{p8_rnd, p8_sin};
use crate::scores::HighScores;
use supren_no_panic::no_panic;

use super::data;
use super::game::{GameState, Pico2048Game};

const TW: i32 = 27;
const OFS: i32 = -16;
const ANIM_FRAMES: f32 = 6.0;

#[no_panic]
fn sprite_for(value: u16) -> Option<(i32, i32, i32)> {
    Some(match value {
        2 => (67, 24, 32),
        4 => (70, 48, 32),
        8 => (73, 72, 32),
        16 => (76, 96, 32),
        32 => (128, 0, 64),
        64 => (131, 24, 64),
        128 => (134, 48, 64),
        256 => (137, 72, 64),
        512 => (140, 96, 64),
        1024 => (192, 0, 96),
        2048 => (195, 24, 96),
        4096 => (198, 48, 96),
        _ => return None,
    })
}

#[no_panic]
fn tween(a: f32, b: f32, t: u32) -> i32 {
    (a + (b - a) * (t as f32 / ANIM_FRAMES).min(1.0)) as i32
}

#[no_panic]
pub fn draw(game: &mut Pico2048Game, screen: &mut impl Pico8) {
    screen.rectfill(0, 0, 127, 127, 0);
    match game.state {
        GameState::Title => draw_title(game, screen),
        GameState::Game => draw_game(game, screen),
    }
}

#[no_panic]
pub fn draw_title(game: &Pico2048Game, screen: &mut impl Pico8) {
    let time = game.clock as f32 / 60.0;
    for (sx, dx, delta) in [(24, 10, 0.0), (0, 37, -0.1), (48, 64, -0.2), (72, 91, -0.3)] {
        let xd = (10.0 * p8_sin(time + delta) + 8.0).min(0.0);
        screen.sspr(sx, 32, 24, 24, dx - xd as i32, 46, 24, 24, false, false);
    }
    let blink = game.clock / 6 % 5;
    if blink > 0 {
        screen.print(
            "press ❎ to start",
            29,
            80,
            if blink == 1 || blink == 4 { 6 } else { 7 },
        );
    }
    screen.print("center: high scores", 26, 92, 5);
    screen.print("hi score: ", 3, 120, 5);
    print_number(screen, game.high_score, 39, 120, 5);
}

#[no_panic]
pub fn draw_game(game: &mut Pico2048Game, screen: &mut impl Pico8) {
    if game.frozen {
        if game.frame % 8 > 3 {
            for tile in &game.board.tiles {
                if tile.val == game.highest_seen
                    && let Some((sprite, _, _)) = sprite_for(tile.val)
                {
                    screen.spr(
                        sprite,
                        tile.dest.x as i32 * TW + OFS,
                        tile.dest.y as i32 * TW + OFS,
                        3,
                        3,
                        false,
                        false,
                    );
                }
            }
        }
        return;
    }

    for ripple in &game.ripples {
        let cx = ripple.x as i32 * TW + OFS + 12;
        let cy = ripple.y as i32 * TW + OFS + 12;
        let half = (ripple.size / 2.0) as i32;
        rounded_rect(
            screen,
            cx - half,
            cy - half,
            cx + half,
            cy + half,
            ripple.color as i32,
        );
    }
    for score in &game.scores {
        screen.print("+", score.x, score.y, score.color as i32);
        print_number(screen, score.val, score.x + 4, score.y, score.color as i32);
    }

    if game.intensity > 0.0 {
        let mut shake_x = p8_rnd(&mut game.board.rng, game.intensity) - game.intensity / 2.0;
        let mut shake_y = p8_rnd(&mut game.board.rng, game.intensity) - game.intensity / 2.0;
        match game.direction {
            super::Direction::Up => shake_y += 1.0,
            super::Direction::Right => shake_x -= 1.0,
            super::Direction::Down => shake_y -= 1.0,
            super::Direction::Left => shake_x += 1.0,
        }
        screen.camera(shake_x as i32, shake_y as i32);
    }

    for x in 1..=4 {
        for y in 1..=4 {
            let cx = x * TW + OFS;
            let cy = y * TW + OFS;
            screen.rect(cx + 10, cy + 10, cx + 13, cy + 13, 5);
        }
    }

    for tile in &game.board.tiles {
        let Some((sprite, sx, sy)) = sprite_for(tile.val) else {
            continue;
        };
        if tile.is_new {
            let x = tween(
                tile.loc.x as f32 * TW as f32 + OFS as f32 + 12.0,
                tile.dest.x as f32 * TW as f32 + OFS as f32,
                game.anim_t,
            );
            let y = tween(
                tile.loc.y as f32 * TW as f32 + OFS as f32 + 12.0,
                tile.dest.y as f32 * TW as f32 + OFS as f32,
                game.anim_t,
            );
            let size = tween(10.0, 24.0, game.anim_t);
            screen.sspr(sx, sy, 24, 24, x, y, size, size, false, false);
        } else {
            let x = tween(
                tile.loc.x as f32 * TW as f32 + OFS as f32,
                tile.dest.x as f32 * TW as f32 + OFS as f32,
                game.anim_t,
            );
            let y = tween(
                tile.loc.y as f32 * TW as f32 + OFS as f32,
                tile.dest.y as f32 * TW as f32 + OFS as f32,
                game.anim_t,
            );
            screen.spr(sprite, x, y, 3, 3, false, false);
        }
    }

    if game.game_over && (game.clock / 30).is_multiple_of(2) {
        screen.print("press ❎ to restart", 26, 119, 7);
    }
    print_number(screen, game.score, 11, 4, 7);
    screen.camera(0, 0);
}

#[no_panic]
fn rounded_rect(screen: &mut impl Pico8, x0: i32, y0: i32, x1: i32, y1: i32, color: i32) {
    screen.rect(x0 + 2, y0, x1 - 2, y0, color);
    screen.rect(x0 + 2, y1, x1 - 2, y1, color);
    screen.rect(x0, y0 + 2, x0, y1 - 2, color);
    screen.rect(x1, y0 + 2, x1, y1 - 2, color);
    screen.pset(x0 + 1, y0 + 1, color);
    screen.pset(x1 - 1, y0 + 1, color);
    screen.pset(x0 + 1, y1 - 1, color);
    screen.pset(x1 - 1, y1 - 1, color);
}

#[no_panic]
pub fn draw_settings_menu(screen: &mut impl Pico8, selection: u8, music_on: bool, sfx_on: bool) {
    screen.rectfill(14, 28, 113, 99, 0);
    screen.rect(14, 28, 113, 99, 7);
    screen.print("settings", 43, 36, 7);
    screen.print(
        if sfx_on { "sfx: on" } else { "sfx: off" },
        31,
        54,
        if selection == 0 { 10 } else { 7 },
    );
    screen.print(
        if music_on { "music: on" } else { "music: off" },
        31,
        68,
        if selection == 1 { 10 } else { 7 },
    );
    screen.print("resume", 43, 84, if selection == 2 { 10 } else { 7 });
}

#[no_panic]
pub fn draw_high_scores(screen: &mut impl Pico8, scores: &HighScores) {
    screen.rectfill(10, 20, 117, 108, 0);
    screen.rect(10, 20, 117, 108, 7);
    screen.print("high scores", 35, 28, 7);
    screen.print("rank", 18, 42, 5);
    screen.print("score", 68, 42, 5);
    for (rank, entry) in scores.entries.iter().enumerate() {
        let y = 54 + rank as i32 * 10;
        print_number(screen, (rank + 1) as u32, 20, y, 7);
        let initials = if entry.score == 0 {
            "---"
        } else {
            core::str::from_utf8(&entry.initials).unwrap_or("---")
        };
        screen.print(initials, 36, y, if entry.score == 0 { 5 } else { 7 });
        if entry.score == 0 {
            screen.print("---", 68, y, 5);
        } else {
            print_number(screen, entry.score, 68, y, 7);
        }
    }
    screen.print("back to return", 32, 102, 5);
}

#[no_panic]
pub fn draw_initials(screen: &mut impl Pico8, score: u32, initials: &[u8; 3], cursor: usize) {
    screen.rectfill(10, 20, 117, 108, 0);
    screen.rect(10, 20, 117, 108, 7);
    screen.print("new high score", 27, 28, 7);
    screen.print("score", 43, 42, 5);
    print_number(screen, score, 68, 42, 7);
    screen.print("enter initials", 30, 56, 5);
    for (index, &letter) in initials.iter().enumerate() {
        let x = 38 + index as i32 * 18;
        let color = if index == cursor { 10 } else { 7 };
        screen.rectfill(x - 2, 70, x + 8, 84, 1);
        screen.rect(x - 2, 70, x + 8, 84, color);
        let bytes = [letter];
        if let Ok(text) = core::str::from_utf8(&bytes) {
            screen.print(text, x + 1, 74, color);
        }
    }
    screen.print("up/down: letter", 26, 92, 5);
    screen.print("left/right: move", 24, 100, 5);
    screen.print("center: done", 34, 108, 5);
}

#[no_panic]
fn print_number(screen: &mut impl Pico8, value: u32, x: i32, y: i32, color: i32) {
    let mut buffer = [0u8; 10];
    let mut n = value;
    let mut len = 0;
    loop {
        buffer[buffer.len() - 1 - len] = b'0' + (n % 10) as u8;
        len += 1;
        n /= 10;
        if n == 0 || len == buffer.len() {
            break;
        }
    }
    if let Ok(text) = core::str::from_utf8(&buffer[buffer.len() - len..]) {
        screen.print(text, x, y, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};

    #[test]
    fn title_render_writes_pixels_inside_128_canvas() {
        let mut game = Pico2048Game::new(1, 0);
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
        let mut screen = Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
        draw(&mut game, &mut screen);
        assert!(crate::plugin::test_rows::pixels(&pixels).any(|pixel| pixel != [0, 0]));
    }

    #[test]
    fn high_scores_render_uses_pico_font_and_palette() {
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
        let mut screen = Pico8Screen::with_target(&mut state, target).with_gfx(data::GFX_DATA);
        draw_high_scores(&mut screen, &crate::scores::HighScores::default());
        assert!(crate::plugin::test_rows::pixels(&pixels).any(|pixel| pixel != [0, 0]));
    }
}

#[allow(dead_code)]
#[no_panic]
fn _asset_reference() -> &'static [u8; 8192] {
    data::GFX_DATA
}
