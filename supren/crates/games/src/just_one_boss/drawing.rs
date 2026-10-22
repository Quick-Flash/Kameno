/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Rendering — `_draw()` port and per-entity draw dispatch.
//!
//! The main `draw()` method on [`JustOneBossGame`] mirrors PICO-8's `_draw()`:
//! clear, camera shake, background map, then iterate entities in render order
//! calling each entity's draw function followed by a palette reset.

use crate::pico8::Pico8;
use supren_no_panic::no_panic;

use super::entity::{BossData, EntityKind, EntityPool, PlayerData, PlayerHealthAnim};
use super::movement::{color_wash, draw_sprite, print_centered};
use super::{JustOneBossGame, data, format_timer};

// ── Entity draw_sprite helper ──────────────────────────────────────────

/// PICO-8 `entity:draw_sprite(dx, dy, sx, sy, sw, sh, flip_x, flip_y)`.
/// Combines entity position + draw_offset and delegates to the standalone
/// `draw_sprite`.
#[inline]
#[allow(clippy::too_many_arguments)]
#[no_panic]
fn entity_draw_sprite(
    p8: &mut dyn Pico8,
    ex: f32,
    ey: f32,
    dox: f32,
    doy: f32,
    dx: f32,
    dy: f32,
    sx: i32,
    sy: i32,
    sw: i32,
    sh: i32,
    flip_x: bool,
    flip_y: bool,
) {
    draw_sprite(
        p8,
        ex + dox - dx,
        ey + doy - dy,
        sx,
        sy,
        sw,
        sh,
        flip_x,
        flip_y,
    );
}

// ── Background map ─────────────────────────────────────────────────────

/// Draw the 16×16 tile background map using JOB's own map data and sprite
/// sheet (the `Pico8` trait's `map()` reads Celeste's map, not JOB's).
#[no_panic]
fn draw_map(p8: &mut dyn Pico8, tx: i32, ty: i32) {
    for cy in 0..16 {
        for cx in 0..16 {
            let tile = data::mget(cx, cy);
            if tile <= 0 {
                continue;
            }
            // spr(tile, tx + cx*8, ty + cy*8)
            let sprite_x = (tile % 16) * 8;
            let sprite_y = (tile / 16) * 8;
            p8.sspr(
                sprite_x,
                sprite_y,
                8,
                8,
                tx + cx * 8,
                ty + cy * 8,
                8,
                8,
                false,
                false,
            );
        }
    }
}

// ── Per-entity draw dispatch ───────────────────────────────────────────

/// Draw a single entity. Called after camera is set appropriately.
/// Mirrors PICO-8 `entity:draw(self.x, self.y, self.frames_alive, self.frames_to_death)`.
// Its `match kind` only ever runs one arm per call, but without a real call
// boundary all ~20 entity-kind handlers' locals inline together into
// whatever calls this. See docs/stack-budget.md.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
#[no_panic]
fn draw_entity(
    p8: &mut dyn Pico8,
    pool: &EntityPool,
    kind: &EntityKind,
    x: f32,
    y: f32,
    dox: f32,
    doy: f32,
    frames_alive: i32,
    frames_to_death: i32,
    default_counter: i32,
    invincibility_frames: i32,
    vx: f32,
    rainbow_color: i32,
    hard_mode: bool,
    boss_phase: i32,
    boss_health_rainbow: i32,
    score: i32,
    timer_seconds: i32,
    best_score: i32,
    best_time_seconds: i32,
) {
    match kind {
        // ── Entity 1: TopHat ────────────────────────────────────────
        EntityKind::TopHat { .. } => {
            entity_draw_sprite(p8, x, y, dox, doy, 7.0, 1.0, 100, 9, 15, 12, false, false);
        }

        // ── Entity 2: SpinningTopHat ────────────────────────────────
        EntityKind::SpinningTopHat { parent } => {
            if let Some(pe) = parent.and_then(|i| pool.get(i))
                && let EntityKind::MagicMirror(bd) | EntityKind::MagicMirrorReflection(bd) =
                    &pe.kind
            {
                color_wash(p8, bd.dark_color as i32);
                p8.pal(8, bd.light_color as i32);
                p8.pal(1, bd.light_color as i32);
            }
            entity_draw_sprite(p8, x, y, dox, doy, 7.0, 10.0, 100, 9, 15, 12, false, false);
        }

        // ── Entity 3: Bunny ─────────────────────────────────────────
        EntityKind::Bunny => {
            entity_draw_sprite(
                p8,
                x,
                y,
                dox,
                doy,
                7.0,
                7.0,
                91,
                45,
                14,
                12,
                vx > 0.0,
                false,
            );
        }

        // ── Entity 4: Curtains ──────────────────────────────────────
        EntityKind::Curtains { amount_closed, .. } => {
            draw_curtain(p8, 1, 1, *amount_closed);
            draw_curtain(p8, 125, -1, *amount_closed);
        }

        // ── Entity 5: Screen ────────────────────────────────────────
        EntityKind::Screen(_) => {
            // noop in PICO-8
        }

        // ── Entity 6: TitleScreen ───────────────────────────────────
        // Background art only — the source cart's blinking "press to
        // start / or for hard mode" prompt is replaced by an explicit,
        // always-legible menu (see `session::draw_title_menu`) rather
        // than a hidden, timing-gated blink prompt.
        EntityKind::TitleScreen(_) => {
            entity_draw_sprite(p8, x, y, dox, doy, 23.0, -29.0, 0, 71, 47, 16, false, false);
            entity_draw_sprite(p8, x, y, dox, doy, 23.0, -47.0, 0, 88, 47, 40, false, false);
        }

        // ── Entity 7: CreditScreen ──────────────────────────────────
        EntityKind::CreditScreen(sd) => {
            let xi = (x + 0.5) as i32;
            print_centered(p8, "thank you for playing!", xi, 26, rainbow_color);
            print_centered(p8, "created (with love) by bridgs", xi, 66, 6);
            p8.print("https://aylanonsen.se", xi - 41, 75, 12);
            let ssy = if hard_mode { 47 } else { 69 };
            entity_draw_sprite(
                p8, x, y, dox, doy, 11.0, -41.0, ssy, 79, 22, 16, false, false,
            );
            draw_prompt(p8, sd.is_active, frames_alive, "continue");
        }

        // ── Entity 8: VictoryScreen ─────────────────────────────────
        EntityKind::VictoryScreen(sd) => {
            entity_draw_sprite(
                p8, x, y, dox, doy, 39.0, -15.0, 48, 95, 79, 25, false, false,
            );
            let xi = (x + 0.5) as i32;
            if frames_alive >= 25 {
                let msg = if hard_mode {
                    "you really did it!!"
                } else {
                    "you did it!"
                };
                print_centered(p8, msg, xi, 51, 15);
            }
            if frames_alive >= 135 {
                draw_victory_score(p8, xi, 71, "score:", score, timer_seconds);
            }
            if frames_alive >= 170 {
                draw_victory_score(p8, xi, 79, "best:", best_score, best_time_seconds);
            }
            if frames_alive >= 215 {
                draw_prompt(p8, sd.is_active, frames_alive, "continue");
            }
        }

        // ── Entity 9: GameOverScreen ────────────────────────────────
        EntityKind::GameOverScreen(sd) => {
            if draw_prompt(p8, sd.is_active, frames_alive, "retry") {
                p8.pal(13, 5);
                print_centered(p8, "or    to return to menu", 63, 108, 13);
                // sprite 190: sx = (190 % 16) * 8 = 112, sy = (190 / 16) * 8 = 88
                p8.sspr(112, 88, 8, 8, 28, 107, 8, 8, true, false);
            }
        }

        // ── Entity 10: PlayerFigment ────────────────────────────────
        EntityKind::PlayerFigment { .. } => {
            let sy = if frames_alive < 190 { 13 } else { 5 };
            entity_draw_sprite(p8, x, y, dox, doy, 5.0, 6.0, 89, sy, 11, 8, false, false);
        }

        // ── Entity 11: Player ───────────────────────────────────────
        EntityKind::Player(pd) => {
            draw_player(
                p8,
                x,
                y,
                dox,
                doy,
                pd,
                invincibility_frames,
                default_counter,
            );
        }

        // ── Entity 12: PlayerHealth ─────────────────────────────────
        EntityKind::PlayerHealth {
            hearts,
            visible,
            anim,
        } => {
            if *visible {
                draw_player_health(p8, x, y, dox, doy, *hearts, *anim, default_counter);
            }
        }

        // ── Entity 13: BossHealth ───────────────────────────────────
        EntityKind::BossHealth {
            health,
            visible,
            rainbow_frames,
        } => {
            if *visible {
                let border_color = if *rainbow_frames > 0 {
                    rainbow_color
                } else if hard_mode {
                    8
                } else {
                    5
                };
                p8.rect(33, 2, 93, 8, border_color);
                let fill_end = 32 + *health;
                let fill_end = fill_end.clamp(33, 92);
                p8.rectfill(33, 2, fill_end, 8, border_color);
            }
        }

        // ── Entity 14: MagicTileSpawn ───────────────────────────────
        EntityKind::MagicTileSpawn => {
            let f2 = frames_to_death;
            if f2 <= 10 {
                let r = f2 + 3;
                let xi = (x + 0.5) as i32;
                let yi = (y + 0.5) as i32;
                let col = if frames_alive < 4 { 5 } else { 6 };
                p8.rect(xi - r - 1, yi - r, xi + r + 1, yi + r, col);
            }
        }

        // ── Entity 15: MagicTile ────────────────────────────────────
        EntityKind::MagicTile { .. } => {
            p8.pal(7, rainbow_color);
            entity_draw_sprite(p8, x, y, dox, doy, 4.0, 3.0, 55, 38, 9, 7, false, false);
        }

        // ── Entity 16: PlayerReflection ─────────────────────────────
        EntityKind::PlayerReflection(pd) => {
            draw_player(
                p8,
                x,
                y,
                dox,
                doy,
                pd,
                invincibility_frames,
                default_counter,
            );
        }

        // ── Entity 17: PlayingCard ──────────────────────────────────
        EntityKind::PlayingCard { sprite: is_red } => {
            let mut spr = (frames_alive / 4) % 4;
            if vx < 0.0 {
                spr = (6 - spr) % 4;
            }
            if *is_red != 0 {
                p8.pal(5, 8);
                p8.pal(6, 15);
            }
            entity_draw_sprite(
                p8,
                x,
                y,
                dox,
                doy,
                5.0,
                7.0,
                10 * spr + 77,
                21,
                10,
                10,
                false,
                false,
            );
        }

        // ── Entity 18: FlowerPatch ──────────────────────────────────
        EntityKind::FlowerPatch { parent } => {
            if let Some(pe) = parent.and_then(|i| pool.get(i))
                && let EntityKind::MagicMirror(bd) | EntityKind::MagicMirrorReflection(bd) =
                    &pe.kind
                && bd.is_reflection
                && hard_mode
            {
                p8.pal(8, bd.dark_color as i32);
                p8.pal(14, bd.light_color as i32);
            }
            let sx = if default_counter > 0 {
                119
            } else if frames_to_death > 0 {
                110
            } else {
                101
            };
            entity_draw_sprite(p8, x, y, dox, doy, 4.0, 4.0, sx, 71, 9, 8, false, false);
        }

        // ── Entity 19: Coin ─────────────────────────────────────────
        EntityKind::Coin {
            target_x,
            target_y,
            health,
            ..
        } => {
            let r = (frames_alive / 7).min(4);
            p8.circfill((*target_x + 0.5) as i32, (*target_y - 0.5) as i32, r, 2);
            let sx = if frames_alive >= 26 {
                9 * if *health < 3 { 5 } else { 4 }
            } else {
                9 * (if frames_alive > 10 { 2 } else { 0 } + (frames_alive / 3) % 2)
            };
            entity_draw_sprite(p8, x, y, dox, doy, 4.0, 5.0, sx, 37, 9, 9, false, false);
        }

        // ── Entity 20: CoinSlam ─────────────────────────────────────
        EntityKind::CoinSlam { dir } => {
            let (sx, sy, flip_x, flip_y) = if *dir > 1 {
                (47, 71, false, *dir == 2)
            } else {
                (58, 71, *dir == 0, false)
            };
            entity_draw_sprite(p8, x, y, dox, doy, 5.0, 3.0, sx, sy, 11, 7, flip_x, flip_y);
        }

        // ── Entity 21: Particle ─────────────────────────────────────
        EntityKind::Particle {
            color,
            prev_x,
            prev_y,
            ..
        } => {
            let c = if *color == 16 {
                rainbow_color
            } else {
                *color as i32
            };
            p8.line(
                (x + 0.5) as i32,
                (y + 0.5) as i32,
                (*prev_x + 0.5) as i32,
                (*prev_y + 0.5) as i32,
                c,
            );
        }

        // ── Entity 22/23: MagicMirror / MagicMirrorReflection ───────
        EntityKind::MagicMirror(bd) | EntityKind::MagicMirrorReflection(bd) => {
            draw_boss(
                p8,
                pool,
                x,
                y,
                dox,
                doy,
                frames_alive,
                default_counter,
                bd,
                rainbow_color,
                boss_phase,
                boss_health_rainbow,
            );
        }

        // ── Entity 24: MagicMirrorHand ──────────────────────────────
        EntityKind::MagicMirrorHand {
            visible,
            is_right_hand,
            is_holding_bouquet,
            is_reflection,
            is_holding_wand,
            dark_color,
            light_color,
            pose,
            ..
        } => {
            if *visible {
                draw_hand(
                    p8,
                    x,
                    y,
                    dox,
                    doy,
                    *is_right_hand,
                    *is_holding_bouquet,
                    *is_reflection,
                    *is_holding_wand,
                    *dark_color,
                    *light_color,
                    *pose,
                );
            }
        }

        // ── Entity 25: MirrorLaser ──────────────────────────────────
        EntityKind::MirrorLaser { parent, .. } => {
            if let Some(pe) = parent.and_then(|i| pool.get(i))
                && let EntityKind::MagicMirror(bd) | EntityKind::MagicMirrorReflection(bd) =
                    &pe.kind
            {
                p8.pal(14, bd.dark_color as i32);
                p8.pal(15, bd.light_color as i32);
            }
            // sspr(117,30,11,1, x-4.5, y+4.5, 11, 100) — stretch 1px tall to 100px.
            // PICO-8 floors fractional sspr coords; plain `as i32` truncates
            // toward zero instead, which was off by a pixel here.
            let dx = supren_math::floor(x - 4.5) as i32;
            let dy = supren_math::floor(y + 4.5) as i32;
            for row in 0..100 {
                p8.sspr(117, 30, 11, 1, dx, dy + row, 11, 1, false, false);
            }
        }

        // ── Entity 26: Heart ────────────────────────────────────────
        EntityKind::Heart { .. } => {
            let f2 = frames_to_death;
            if f2 > 30 || f2 % 4 > 1 {
                entity_draw_sprite(p8, x, y, dox, doy, 4.0, 5.0, 36, 30, 9, 7, false, false);
            }
        }

        // ── Entity 27: Poof ─────────────────────────────────────────
        EntityKind::Poof => {
            let sx = 64 + 16 * (frames_alive / 3);
            entity_draw_sprite(p8, x, y, dox, doy, 8.0, 8.0, sx, 31, 16, 14, false, false);
        }

        // ── Entity 28: Pain ─────────────────────────────────────────
        EntityKind::Pain { .. } => {
            entity_draw_sprite(
                p8, x, y, dox, doy, 11.0, 16.0, 105, 45, 23, 26, false, false,
            );
        }

        // ── Entity 29: Points ───────────────────────────────────────
        EntityKind::Points { value } => {
            let mut buf = [0u8; 8];
            let len = format_score_value(*value, &mut buf);
            let text = core::str::from_utf8(&buf[..len]).unwrap_or("");
            print_centered(p8, text, (x + 1.0) as i32, y as i32, rainbow_color);
        }
    }
}

// ── Sub-draw functions ─────────────────────────────────────────────────

/// Draw the "press O to <text>" prompt. Returns true if drawn.
#[no_panic]
fn draw_prompt(p8: &mut dyn Pico8, is_active: bool, frames_alive: i32, text: &str) -> bool {
    if frames_alive % 30 < 22 && is_active {
        let mut prompt = [0u8; 32];
        let prefix = b"press    to ";
        let plen = prefix.len();
        prompt[..plen].copy_from_slice(prefix);
        let tlen = text.len().min(prompt.len() - plen);
        prompt[plen..plen + tlen].copy_from_slice(&text.as_bytes()[..tlen]);
        let total = plen + tlen;
        if let Ok(s) = core::str::from_utf8(&prompt[..total]) {
            print_centered(p8, s, 63, 99, 13);
        }
        // Draw the O button sprite at appropriate position
        p8.sspr(
            // sprite 190 = column 190%16*8=48, row 190/16*8=88+48 .. actually
            // sprite index 190: sx = (190 % 16) * 8 = 14*8 = 112, sy = (190/16)*8 = 11*8 = 88
            112,
            88,
            8,
            8,
            63 - 2 * text.len() as i32,
            98,
            8,
            8,
            false,
            false,
        );
        return true;
    }
    false
}

/// Draw one side of the curtains.
#[no_panic]
fn draw_curtain(p8: &mut dyn Pico8, x: i32, dir: i32, amount_closed: f32) {
    let closed = (dir as f32 * amount_closed) as i32;
    p8.rectfill(x - 10 * dir, 0, x + closed, 127, 0);
    // Curtain strings
    let mut x2 = 10i32;
    while x2 <= 63 {
        let factor = 1.0 + amount_closed / 62.0;
        let x3 = x as f32 + 0.5 + dir as f32 * x2 as f32 * factor / 2.0;
        let x3i = (x3 + 0.5) as i32;
        let bottom = 60.0 + 40.0 * crate::pico8::math::p8_cos(x2 as f32 / 90.0 - 0.02);
        p8.line(x3i, 11, x3i, bottom as i32, 2);
        x2 += 14;
    }
}

/// Draw the player or player reflection sprite.
// See `draw_entity`'s doc comment above.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
#[no_panic]
fn draw_player(
    p8: &mut dyn Pico8,
    x: f32,
    y: f32,
    dox: f32,
    doy: f32,
    pd: &PlayerData,
    invincibility_frames: i32,
    default_counter: i32,
) {
    // Invisible during invincibility blink
    if invincibility_frames % 4 >= 2 && pd.stun_frames <= 0 {
        return;
    }

    let facing = pd.facing;
    let (mut sx, mut sy, mut sh, mut dx, mut dy, mut flipped): (i32, i32, i32, f32, f32, bool) =
        match facing {
            2 => (0, 8, 11, 5.0, 6.0, false),      // up
            3 => (0, 19, 11, 5.0, 9.0, false),     // down
            0 => (0, 0, 8, 3.0, 6.0, true),        // left (flipped)
            _ => (0, 0, 8, 3.0 + 4.0, 6.0, false), // right
        };

    // Moving between tiles
    if pd.step_frames > 0 {
        sx = 44 - 11 * pd.step_frames;
    }

    if pd.teeter_frames > 0 || default_counter > 0 {
        sx = 66;
        if default_counter <= 0 {
            let mask_color = if pd.teeter_frames % 4 < 2 { 8 } else { 9 };
            p8.palt(mask_color, true);
            p8.pal(17 - mask_color, pd.secondary_color as i32);
            sx = 44;
        }
        if facing > 1 {
            dy += (13 - 5 * facing as i32) as f32;
        } else {
            dx += (4 - facing as i32 * 8) as f32;
        }
        if pd.teeter_frames < 3 && default_counter < 3 {
            sx = 55;
        }
    }

    // Getting hurt
    if pd.stun_frames > 0 {
        sx = 78;
        sy = 11;
        sh = 10;
        dx = 5.0;
        dy = 8.0;
        flipped = pd.stun_frames % 6 > 2;
    }

    // Palette swaps
    p8.pal(12, pd.primary_color as i32);
    p8.pal(13, pd.secondary_color as i32);
    p8.pal(1, pd.tertiary_color as i32);
    entity_draw_sprite(p8, x, y, dox, doy, dx, dy, sx, sy, 11, sh, flipped, false);
}

/// Draw the player health bar (hearts).
// See `draw_entity`'s doc comment above.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
#[no_panic]
fn draw_player_health(
    p8: &mut dyn Pico8,
    x: f32,
    y: f32,
    dox: f32,
    doy: f32,
    hearts: i32,
    anim: PlayerHealthAnim,
    default_counter: i32,
) {
    for i in 1..=4 {
        let sprite = if anim == PlayerHealthAnim::Gain && i == hearts {
            (5 - default_counter / 2).clamp(1, 3)
        } else if anim == PlayerHealthAnim::Lose && i == hearts + 1 {
            if default_counter >= 15 || (default_counter + 1) % 4 < 2 {
                6
            } else {
                0
            }
        } else if i <= hearts {
            4
        } else {
            0
        };
        entity_draw_sprite(
            p8,
            x,
            y,
            dox,
            doy,
            24.0 - 8.0 * i as f32,
            3.0,
            9 * sprite,
            30,
            9,
            7,
            false,
            false,
        );
    }
}

/// Draw the magic mirror boss (entity 22 or 23).
// See `draw_entity`'s doc comment above.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
#[no_panic]
fn draw_boss(
    p8: &mut dyn Pico8,
    _pool: &EntityPool,
    x: f32,
    y: f32,
    dox: f32,
    doy: f32,
    frames_alive: i32,
    default_counter: i32,
    bd: &BossData,
    rainbow_color: i32,
    boss_phase: i32,
    boss_health_rainbow: i32,
) {
    if !bd.really_visible {
        return;
    }

    let mut expression = bd.expression;

    // Apply reflection colors
    #[no_panic]
    fn apply_boss_colors(p8: &mut dyn Pico8, bd: &BossData) {
        // show or hide crack
        p8.pal(2, if bd.is_cracked { 6 } else { 7 });
        if bd.is_reflection {
            color_wash(p8, bd.dark_color as i32);
            for &c in &[8, 7, 6, 2] {
                p8.pal(c, bd.light_color as i32);
            }
        }
    }

    apply_boss_colors(p8, bd);

    if bd.visible {
        // Draw mirror body
        entity_draw_sprite(p8, x, y, dox, doy, 6.0, 12.0, 115, 0, 13, 30, false, false);
    }

    if bd.visible || boss_health_rainbow > 0 {
        // Rainbowify face after player hits a tile
        if boss_health_rainbow > 0 {
            color_wash(p8, rainbow_color);
            if expression > 0 && expression != 5 && boss_phase > 0 {
                p8.pal(13, 5);
            }
            expression = 8;
        }
        // Draw face
        if expression > 0 {
            let flip_y = expression == 5 && frames_alive % 4 < 2;
            entity_draw_sprite(
                p8,
                x,
                y,
                dox,
                doy,
                5.0,
                7.0,
                11 * expression - 11,
                57,
                11,
                14,
                false,
                flip_y,
            );
        }
    }

    p8.pal_reset();
    apply_boss_colors(p8, bd);

    if bd.visible {
        // Draw top hat
        if bd.is_wearing_top_hat {
            entity_draw_sprite(p8, x, y, dox, doy, 6.0, 15.0, 102, 0, 13, 9, false, false);
        }
        // Draw laser charge preview.
        // Source: `line(x,y+7,x,60,14)` — no sub-pixel offset on x, +7 not
        // +7.5 on y.
        if default_counter % 2 > 0 {
            let xi = supren_math::floor(x) as i32;
            let yi = supren_math::floor(y + 7.0) as i32;
            p8.line(xi, yi, xi, 60, 14);
        }
    }
}

/// Draw a magic mirror hand (entity 24).
// See `draw_entity`'s doc comment above.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
#[no_panic]
fn draw_hand(
    p8: &mut dyn Pico8,
    x: f32,
    y: f32,
    dox: f32,
    doy: f32,
    is_right_hand: bool,
    is_holding_bouquet: bool,
    is_reflection: bool,
    is_holding_wand: bool,
    dark_color: u8,
    light_color: u8,
    pose: i32,
) {
    // Bouquet
    if is_holding_bouquet {
        entity_draw_sprite(p8, x, y, dox, doy, 1.0, 12.0, 110, 71, 9, 16, false, false);
    }

    // Reflection palette
    if is_reflection {
        color_wash(p8, dark_color as i32);
        p8.pal(7, light_color as i32);
        p8.pal(6, light_color as i32);
    }

    // Draw hand
    let hand_dx = if is_right_hand { 7.0 } else { 4.0 };
    entity_draw_sprite(
        p8,
        x,
        y,
        dox,
        doy,
        hand_dx,
        8.0,
        12 * pose - 12,
        46,
        12,
        11,
        is_right_hand,
        false,
    );

    // Wand
    if is_holding_wand {
        if pose == 1 {
            let wdx = if is_right_hand { 10.0 } else { -4.0 };
            entity_draw_sprite(
                p8,
                x,
                y,
                dox,
                doy,
                wdx,
                8.0,
                91,
                57,
                7,
                13,
                is_right_hand,
                false,
            );
        } else {
            let wdx = if is_right_hand { 3.0 } else { 2.0 };
            entity_draw_sprite(
                p8,
                x,
                y,
                dox,
                doy,
                wdx,
                16.0,
                98,
                57,
                7,
                13,
                is_right_hand,
                false,
            );
        }
    }
}

/// Format a score value as "N00" into a buffer. Returns bytes written.
#[no_panic]
fn format_score_value(value: i32, buf: &mut [u8; 8]) -> usize {
    let mut pos = 0;
    if value >= 10 {
        buf[pos] = b'0' + (value / 10) as u8;
        pos += 1;
    }
    buf[pos] = b'0' + (value % 10) as u8;
    pos += 1;
    buf[pos] = b'0';
    pos += 1;
    buf[pos] = b'0';
    pos += 1;
    pos
}

// ── Main draw ──────────────────────────────────────────────────────────

impl JustOneBossGame {
    /// Draw the current frame (equivalent to PICO-8 `_draw()`).
    #[no_panic]
    pub fn draw_frame(&self, p8: &mut dyn Pico8) {
        // Calculate screen shake
        let shake_x = if self.freeze_frames <= 0 && self.screen_shake_frames > 0 {
            let mag = if self.boss_phase == 5 {
                1
            } else {
                (self.screen_shake_frames + 2) / 3 // ceil(shake/3)
            };
            let sign = self.scene_frame % 2 * 2 - 1;
            mag * sign
        } else {
            0
        };

        // Clear screen
        p8.camera(0, 0);
        p8.rectfill(0, 0, 127, 127, 0);

        // Draw background map
        p8.camera(shake_x - 1, -1);
        draw_map(p8, 0, 0);

        // Draw entities in render order
        p8.camera(shake_x - 23, -65);

        // Get boss_health rainbow_frames for boss draw
        let boss_health_rainbow = self
            .boss_health
            .and_then(|i| self.entities.get(i))
            .map(|e| {
                if let EntityKind::BossHealth { rainbow_frames, .. } = &e.kind {
                    *rainbow_frames
                } else {
                    0
                }
            })
            .unwrap_or(0);

        for (_, entity) in self.entities.iter_render_order() {
            if entity.finished {
                continue;
            }

            // Switch camera for UI overlay entities
            if entity.render_layer >= 13 {
                p8.camera(shake_x, 0);
            }

            // Draw HUD elements before curtains
            if matches!(entity.kind, EntityKind::Curtains { .. }) {
                // Score multiplier
                if self.score_mult > 0 {
                    draw_sprite(p8, 6.0, 2.0, 69, 71, 11, 7, false, false);
                    let mut buf = [0u8; 4];
                    let len = format_int(self.score_mult, &mut buf);
                    if let Ok(s) = core::str::from_utf8(&buf[..len]) {
                        p8.print(s, 8, 3, 0);
                    }
                }
                // Timer
                if self.timer_seconds > 0 {
                    let mut tbuf = [0u8; 8];
                    let tlen = format_timer(self.timer_seconds, &mut tbuf);
                    if let Ok(s) = core::str::from_utf8(&tbuf[..tlen]) {
                        p8.print(s, 7, 120, 1);
                    }
                }
                // Score
                if self.score > 0 {
                    let mut sbuf = [0u8; 12];
                    let slen = format_score(self.score, &mut sbuf);
                    if let Ok(s) = core::str::from_utf8(&sbuf[..slen]) {
                        let text_w = 4 * slen as i32;
                        p8.print(s, 121 - text_w, 3, 1);
                    }
                }
            }

            // Draw entity (draw2: call draw then pal_reset)
            draw_entity(
                p8,
                &self.entities,
                &entity.kind,
                entity.x,
                entity.y,
                entity.draw_offset_x,
                entity.draw_offset_y,
                entity.frames_alive,
                entity.frames_to_death,
                entity.default_counter,
                entity.invincibility_frames,
                entity.vx,
                self.rainbow_color,
                self.hard_mode,
                self.boss_phase,
                boss_health_rainbow,
                self.score,
                self.timer_seconds,
                self.best_score,
                self.best_time_seconds,
            );
            p8.pal_reset();
        }
    }
}

/// Pause overlay — Supren's own addition (not part of the source cart, which
/// has no pause menu). Without this, pressing start freezes the game with no
/// visible feedback and no discoverable way back to the games list.
/// Mirrors Celeste's `render_pause_overlay` box styling.
#[no_panic]
pub fn draw_pause_overlay(p8: &mut dyn Pico8) {
    p8.camera(0, 0);
    p8.pal_reset();

    const X0: i32 = 20;
    const Y0: i32 = 48;
    const X1: i32 = 108;
    const Y1: i32 = 84;
    p8.rectfill(X0, Y0, X1, Y1, 7); // white border
    p8.rectfill(X0 + 1, Y0 + 1, X1 - 1, Y1 - 1, 0); // black interior

    print_centered(p8, "paused", 64, Y0 + 6, 7);
    print_centered(p8, "start: resume", 64, Y0 + 16, 6);
    print_centered(p8, "b: quit to menu", 64, Y0 + 24, 6);
}

#[no_panic]
fn draw_victory_score(
    p8: &mut dyn Pico8,
    center_x: i32,
    y: i32,
    label: &str,
    score: i32,
    timer_seconds: i32,
) {
    p8.print(label, center_x - 43, y, 7);
    let mut score_buf = [0u8; 12];
    let score_len = format_score(score, &mut score_buf);
    if let Ok(text) = core::str::from_utf8(&score_buf[..score_len]) {
        p8.print(text, center_x + 10 - 4 * score_len as i32, y, 7);
    }
    let mut time_buf = [0u8; 8];
    let time_len = format_timer(timer_seconds, &mut time_buf);
    if let Ok(text) = core::str::from_utf8(&time_buf[..time_len]) {
        p8.print(text, center_x + 46 - 4 * time_len as i32, y, 7);
    }
    p8.sspr(104, 80, 8, 8, center_x + 19, y, 8, 8, false, false);
}

// ── Formatting helpers ─────────────────────────────────────────────────

/// Format an integer into a buffer. Returns bytes written.
#[no_panic]
fn format_int(n: i32, buf: &mut [u8; 4]) -> usize {
    let mut pos = 0;
    let n = n.unsigned_abs();
    if n >= 1000 {
        buf[pos] = b'0' + (n / 1000 % 10) as u8;
        pos += 1;
    }
    if n >= 100 {
        buf[pos] = b'0' + (n / 100 % 10) as u8;
        pos += 1;
    }
    if n >= 10 {
        buf[pos] = b'0' + (n / 10 % 10) as u8;
        pos += 1;
    }
    buf[pos] = b'0' + (n % 10) as u8;
    pos += 1;
    pos
}

/// Format score as "N00" (PICO-8 displays score * 100).
#[no_panic]
fn format_score(score: i32, buf: &mut [u8; 12]) -> usize {
    let mut pos = 0;
    let n = score.unsigned_abs();
    if n >= 1000 {
        buf[pos] = b'0' + (n / 1000 % 10) as u8;
        pos += 1;
    }
    if n >= 100 {
        buf[pos] = b'0' + (n / 100 % 10) as u8;
        pos += 1;
    }
    if n >= 10 {
        buf[pos] = b'0' + (n / 10 % 10) as u8;
        pos += 1;
    }
    buf[pos] = b'0' + (n % 10) as u8;
    pos += 1;
    buf[pos] = b'0';
    pos += 1;
    buf[pos] = b'0';
    pos += 1;
    pos
}

// ── Tests ──────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_score_value_single_digit() {
        let mut buf = [0u8; 8];
        let len = format_score_value(3, &mut buf);
        assert_eq!(&buf[..len], b"300");
    }

    #[test]
    fn format_score_value_double_digit() {
        let mut buf = [0u8; 8];
        let len = format_score_value(42, &mut buf);
        assert_eq!(&buf[..len], b"4200");
    }

    #[test]
    fn format_score_basic() {
        let mut buf = [0u8; 12];
        let len = format_score(5, &mut buf);
        assert_eq!(&buf[..len], b"500");
    }

    #[test]
    fn format_score_large() {
        let mut buf = [0u8; 12];
        let len = format_score(1234, &mut buf);
        assert_eq!(&buf[..len], b"123400");
    }

    #[test]
    fn format_int_values() {
        let mut buf = [0u8; 4];
        assert_eq!(format_int(0, &mut buf), 1);
        assert_eq!(&buf[..1], b"0");
        assert_eq!(format_int(7, &mut buf), 1);
        assert_eq!(&buf[..1], b"7");
        assert_eq!(format_int(42, &mut buf), 2);
        assert_eq!(&buf[..2], b"42");
    }

    #[test]
    fn title_screen_covers_board_and_draws_title_art() {
        use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};

        let mut game = JustOneBossGame::new(42);
        game.game_init();
        let mut state = Pico8State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; 128];
        let mut screen = Pico8Screen::with_target(
            &mut state,
            ScreenTarget {
                buf: &mut buf,
                origin_x: 0,
                origin_y: 0,
                scale: 1,
                crop_x: 0,
                native_h: 128,
            },
        )
        .with_gfx(data::GFX_DATA);
        game.draw_frame(&mut screen);

        let pixel = |x: usize, y: usize| supren_render::raw_pixels::read_color_bytes(&buf[y], x);
        assert_eq!(pixel(120, 120), [0, 0]);
        assert_eq!(pixel(100, 10), [0, 0]);
        let title_pixels = (25..100)
            .flat_map(|y| (35..92).map(move |x| (x, y)))
            .filter(|&(x, y)| pixel(x, y) != [0, 0])
            .count();
        assert!(title_pixels > 200, "title pixel count: {title_pixels}");
    }
}
