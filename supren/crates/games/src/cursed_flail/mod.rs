/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Cursed Flail — 1:1 PICO-8 port by Jusiv.
//!
//! `game` owns Lua update state. Rendering uses shared PICO-8 primitives but
//! draws mutable map RAM explicitly because the cart calls `mset`.

pub mod actors;
pub mod data;
pub mod game;

use crate::input::GameControls;
use crate::pico8::Pico8;
use crate::pico8::math::{p8_cos, p8_flr_i, p8_sin};
use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget, strip_screen_target};
use crate::plugin::{GameData, GamePlugin, GameRequest, SessionContext, StripBuf};
use supren_no_panic::no_panic;

use actors::{ActorKind, ParticleKind};
use game::CursedFlailGame;

const FRAME_MS: u64 = 33;

pub struct CursedFlailLive {
    game: CursedFlailGame,
    pico8: Pico8State,
    controls: GameControls,
    next_tick_ms: Option<u64>,
    stamp: u32,
}

impl CursedFlailLive {
    /// # Safety
    /// `destination` must be valid for writes and aligned, and hold no live
    /// value. Every field is written before this returns.
    #[no_panic]
    pub unsafe fn init_session(destination: *mut Self, seed: u64) {
        unsafe {
            CursedFlailGame::init_in_place(core::ptr::addr_of_mut!((*destination).game), seed);
            core::ptr::addr_of_mut!((*destination).pico8).write(Pico8State::new());
            core::ptr::addr_of_mut!((*destination).controls).write(GameControls::default());
            core::ptr::addr_of_mut!((*destination).next_tick_ms).write(None);
            core::ptr::addr_of_mut!((*destination).stamp).write(0);
        }
    }

    #[no_panic]
    pub fn new(seed: u64) -> Self {
        Self {
            game: CursedFlailGame::new(seed),
            pico8: Pico8State::new(),
            controls: GameControls::default(),
            next_tick_ms: None,
            stamp: 0,
        }
    }

    #[no_panic]
    fn draw(&mut self, target: ScreenTarget<'_>) {
        self.game.prepare_camera();
        let (shake_x, shake_y) = self.game.random_shake();
        let flail_jitter = if self.game.flail.launch <= 0 && self.game.flail.timer > 15 {
            (
                self.game.rng.random(2) as i32 - 1,
                self.game.rng.random(2) as i32 - 1,
            )
        } else {
            (0, 0)
        };
        let mut screen = Pico8Screen::with_target(&mut self.pico8, target)
            .with_gfx(data::GFX_DATA)
            .with_raw_cart_gfx();
        screen.camera(0, 0);
        screen.rectfill(0, 0, 127, 127, 0);
        screen.camera(
            self.game.camera_x as i32 + shake_x,
            self.game.camera_y as i32 + shake_y,
        );
        let game = &self.game;
        game.draw_room(&mut screen);
        Self::draw_chest(game, &mut screen);
        Self::draw_shadows(game, &mut screen);
        Self::draw_particles(game, &mut screen, false);
        Self::draw_flail(game, &mut screen, flail_jitter);
        Self::draw_actors(game, &mut screen);
        Self::draw_player(game, &mut screen);
        Self::draw_particles(game, &mut screen, true);
        screen.camera(0, 0);
        Self::draw_overlay(game, &mut screen);
    }

    #[no_panic]
    fn draw_particles<S: Pico8>(game: &CursedFlailGame, screen: &mut S, overlay: bool) {
        let particles = if overlay {
            &game.overparts
        } else {
            &game.parts
        };
        for particle in particles {
            match particle.kind {
                ParticleKind::Curse { .. } | ParticleKind::Puff => {
                    screen.circfill(
                        particle.x as i32,
                        particle.y as i32,
                        particle.radius as i32,
                        if matches!(particle.kind, ParticleKind::Puff) {
                            12
                        } else {
                            8
                        },
                    );
                }
                ParticleKind::Shard { sx, sy, .. } => {
                    screen.sspr(
                        sx,
                        sy,
                        4,
                        4,
                        particle.x as i32 - 2,
                        particle.y as i32 - 2,
                        4,
                        4,
                        false,
                        false,
                    );
                }
            }
        }
    }

    #[no_panic]
    fn draw_actors<S: Pico8>(game: &CursedFlailGame, screen: &mut S) {
        for actor in &game.actors {
            match actor.kind {
                ActorKind::Bullet => screen.spr(
                    48 + (actor.t.div_euclid(4).rem_euclid(2)),
                    actor.x as i32 - 4,
                    actor.y as i32 - 4,
                    1,
                    1,
                    false,
                    false,
                ),
                ActorKind::Enemy => {
                    let flip_y = game.idle % 4 >= 2;
                    screen.spr(
                        239,
                        actor.x as i32 - 8,
                        actor.y as i32 - 9,
                        1,
                        1,
                        false,
                        flip_y,
                    );
                    screen.spr(239, actor.x as i32, actor.y as i32 - 9, 1, 1, true, flip_y);
                    screen.spr(
                        255,
                        actor.x as i32 - 4,
                        actor.y as i32 - 9,
                        1,
                        1,
                        false,
                        false,
                    );
                    let eye_x = actor.x as i32 - 4 + if game.player.x > actor.x { 1 } else { 0 };
                    let eye_y = actor.y as i32 - 9 + if game.player.y > actor.y { 1 } else { 0 };
                    screen.pset(eye_x + 3, eye_y + 2, 0);
                }
                ActorKind::Boss => {
                    let flip_y = game.idle % 4 >= 2;
                    screen.spr(
                        253,
                        actor.x as i32 - 20,
                        actor.y as i32 - 28,
                        2,
                        1,
                        false,
                        flip_y,
                    );
                    screen.spr(
                        253,
                        actor.x as i32 + 2,
                        actor.y as i32 - 28,
                        2,
                        1,
                        true,
                        flip_y,
                    );
                    screen.spr(
                        205,
                        actor.x as i32 - 16,
                        actor.y as i32 - 24,
                        2,
                        3,
                        false,
                        false,
                    );
                    screen.spr(205, actor.x as i32, actor.y as i32 - 24, 2, 3, true, false);
                    let bob = 1.5 * p8_sin(game.idle as f32 / 20.0);
                    let head_y = p8_flr_i(actor.y - 32.0 + bob);
                    screen.spr(207, actor.x as i32 - 8, head_y, 1, 2, false, false);
                    screen.spr(207, actor.x as i32, head_y, 1, 2, true, false);
                    let lx = actor.x as i32 + p8_flr_i((game.player.x - actor.x) / 12.0).signum();
                    let ly = head_y + 10 + p8_flr_i((game.player.y - actor.y) / 12.0).signum();
                    let offset = if actor.inv { 1 } else { 0 };
                    screen.ovalfill(
                        lx - 2 + offset,
                        ly - 2 + offset,
                        lx + 1 - offset,
                        ly + 1 - offset,
                        0,
                    );
                }
            }
        }
    }

    #[no_panic]
    fn draw_shadows<S: Pico8>(game: &CursedFlailGame, screen: &mut S) {
        if !game.player_death {
            screen.ovalfill(
                game.player.x as i32 - 4,
                game.player.y as i32 - 2,
                game.player.x as i32 + 3,
                game.player.y as i32 + 1,
                1,
            );
        }
        for actor in &game.actors {
            match actor.kind {
                ActorKind::Enemy => screen.ovalfill(
                    actor.x as i32 - 4,
                    actor.y as i32 - 2,
                    actor.x as i32 + 3,
                    actor.y as i32 + 1,
                    1,
                ),
                ActorKind::Boss => screen.ovalfill(
                    actor.x as i32 - 7,
                    actor.y as i32 - 4,
                    actor.x as i32 + 6,
                    actor.y as i32 + 2,
                    1,
                ),
                ActorKind::Bullet => {}
            }
        }
    }

    #[no_panic]
    fn draw_player<S: Pico8>(game: &CursedFlailGame, screen: &mut S) {
        let frame = crate::pico8::math::p8_flr_i(game.player.frame);
        let mut sprite = game.player.sprite + frame;
        if game.player.dir % 2 == 1 {
            sprite = game.player.sprite + frame.rem_euclid(2);
        }
        let flip = game.player.dir == 2 || (game.player.dir != 0 && frame >= 3);
        let outline = if game.death_type == 2 { 8 } else { 0 };
        Self::draw_outlined_sprite(
            screen,
            sprite,
            game.player.x as i32 - 4,
            p8_flr_i(game.player.y - 8.0 - game.player.jump),
            1,
            1,
            flip,
            outline,
        );
    }

    #[no_panic]
    fn draw_flail<S: Pico8>(game: &CursedFlailGame, screen: &mut S, jitter: (i32, i32)) {
        if !game.show_flail {
            return;
        }
        let dx = game.flail.x - game.player.x;
        let dy = game.flail.y - game.player.y;
        if game.flail.distance > 38.0 {
            screen.pal(13, 14);
        }
        for i in 1..=5 {
            let f = i as f32 / 6.0;
            screen.spr(
                2,
                (game.player.x + dx * f - 4.0) as i32,
                (game.player.y + dy * f - 7.0 + 3.0 * f - game.player.jump * (1.0 - f)) as i32,
                1,
                1,
                false,
                false,
            );
        }
        screen.pal_reset();
        let fx = game.flail.x as i32 + jitter.0;
        let fy = game.flail.y as i32 + jitter.1;
        if game.flail.fall <= 0 {
            let mut lx = p8_flr_i((game.player.x - fx as f32) / 12.0).signum();
            let mut ly = p8_flr_i((game.player.y - fy as f32) / 12.0).signum().max(0);
            if game.flail.mood == 0 {
                lx = 0;
                ly = 0;
            }
            screen.pal(1, 0);
            screen.spr(3, fx + lx - 4, fy + ly - 4, 1, 1, false, false);
            if game.flail.launch <= 0 {
                screen.pal(8, 0);
            }
            screen.spr(0, fx - 8, fy - 8, 2, 2, false, false);
            screen.pal_reset();
            screen.rectfill(fx - 2, fy - 3, fx + 1, fy - 3 + game.flail.mood, 13);
        } else if game.flail.fall <= 2 {
            screen.spr(5 + game.flail.fall, fx - 4, fy - 4, 1, 1, false, false);
        }
    }

    #[no_panic]
    fn draw_overlay<S: Pico8>(game: &CursedFlailGame, screen: &mut S) {
        if game.room.id == 0 && game.show_controls {
            screen.rect(2, 119, 24, 119, 5);
            screen.rect(111, 119, 125, 119, 5);
            screen.print("move", 6, 113, 6);
            screen.print("jump", 111, 113, 7);
            screen.print("arrows", 2, 121, 13);
            screen.print("X", 118, 121, 13);
        }
        let c2 = if game.idle % 30 > 15 { 12 } else { 13 };
        if game.tip1_wait > 0 {
            Self::centered(screen, "jump to dodge", 19, c2);
        } else if game.tip2_wait > 0 {
            Self::centered(screen, "the flail can", 70, c2);
            Self::centered(screen, "break things", 77, c2);
        }
        if game.show_title {
            let float = 1.5 * p8_cos(game.idle as f32 / 60.0);
            Self::draw_outlined_sprite(screen, 4, 56, 23 + float as i32, 2, 2, false, 0);
            let curse = ((game.title_wait - 35) as f32 / 2.0).clamp(0.0, 7.0) as i32;
            screen.ovalfill(30, 55, 97, 79 + curse, 0);
            Self::centered(screen, "you got the", 60, 5);
            screen.sspr(
                0,
                119 - curse,
                40,
                9 + curse,
                44,
                67,
                40,
                9 + curse,
                false,
                false,
            );
            if game.title_wait >= 90 && game.idle >= 30 {
                screen.rectfill(31, 97, 95, 103, 0);
                Self::centered(screen, "press any button", 98, 6);
            }
        }
        if game.transition > 0 {
            Self::draw_transition(game, screen);
        }
        if game.logo_wait > 0 && (game.ending || game.logo_wait < 76) {
            Self::draw_logo(game, screen);
        }
    }

    #[no_panic]
    fn draw_chest<S: Pico8>(game: &CursedFlailGame, screen: &mut S) {
        if game.room.id != 0 {
            return;
        }
        let chest = if game.show_flail || game.show_title {
            19
        } else {
            18
        };
        screen.spr(chest, 56, 39, 1, 1, false, false);
        screen.spr(chest, 64, 39, 1, 1, true, false);
    }

    #[allow(clippy::too_many_arguments)]
    #[no_panic]
    fn draw_outlined_sprite<S: Pico8>(
        screen: &mut S,
        sprite: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        flip: bool,
        outline: i32,
    ) {
        for color in 0..16 {
            screen.pal(color, outline);
        }
        for ox in -1..=1 {
            for oy in -1..=1 {
                screen.spr(sprite, x + ox, y + oy, w, h, flip, false);
            }
        }
        screen.pal_reset();
        screen.spr(sprite, x, y, w, h, flip, false);
    }

    #[no_panic]
    fn centered<S: Pico8>(screen: &mut S, text: &str, y: i32, color: i32) {
        screen.print(text, 64 - 2 * text.len() as i32, y, color);
    }

    #[no_panic]
    fn draw_transition<S: Pico8>(game: &CursedFlailGame, screen: &mut S) {
        let color = if game.respawning { 8 } else { 0 };
        let tm = (game.transition as f32 - 30.0) / 15.0;
        let tpos = tm * tm;
        let tx = game.transition_x - game.camera_x;
        let ty = game.transition_y - game.camera_y;
        let curve = if game.transition <= 30 { -1.0 } else { 1.0 };
        for i in 0..8 {
            for j in 0..11 {
                let angle = i as f32 / 8.0 + j as f32 * tpos * curve / 120.0;
                let radius = 2.0 * j as f32 * j as f32 + 8.0 * tpos * j as f32 + 1.0;
                screen.circfill(
                    (tx + radius * p8_cos(angle)) as i32,
                    (ty + radius * p8_sin(angle)) as i32,
                    (10.0 * j as f32 - 15.0 * tpos) as i32,
                    color,
                );
            }
        }
    }

    #[no_panic]
    fn draw_logo<S: Pico8>(game: &CursedFlailGame, screen: &mut S) {
        let mut color = 13;
        let mut offset = 0;
        if game.logo_wait <= 2 || (!game.ending && game.logo_wait >= 74) {
            color = 1;
            offset = 2;
        } else if game.logo_wait <= 5 || (!game.ending && game.logo_wait >= 71) {
            color = 5;
            offset = 1;
        }
        if game.ending {
            Self::centered(screen, "thanks for playing!", 46 - offset, color);
            Self::centered(screen, "this was made in 48 hours", 62 - offset, color);
            Self::centered(screen, "by henry jusiv stadolnik", 70 - offset, color);
            Self::centered(screen, "for the 2021 gmtk game jam", 78 - offset, color);
            if game.logo_wait >= 80 && game.idle >= 30 {
                Self::centered(screen, "X", 122, 1);
            }
        } else {
            Self::centered(screen, "a game by", 47 - offset, color);
            Self::centered(screen, "jusiv", 73 - offset, color);
            screen.pal(13, color);
            screen.spr(229, 56, 55 - offset, 2, 2, false, false);
            screen.pal_reset();
        }
    }
}

impl Default for CursedFlailLive {
    #[no_panic]
    fn default() -> Self {
        Self::new(0)
    }
}

impl GamePlugin for CursedFlailLive {
    const DISPLAY_NAME: &'static str = "Cursed Flail";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"CURSED FLAIL",
        sub_unit: "",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];
    const RAM_CODE: Option<crate::ram_code::RamCode> = Some(crate::ram_code::RamCode::Pico8);

    type Options = ();
    type Scores = ();
    type Save = ();

    #[no_panic]
    fn new_session(ctx: SessionContext, _data: &GameData<Self>) -> Self {
        Self::new(ctx.seed)
    }

    #[no_panic]
    unsafe fn init_session(destination: *mut Self, ctx: SessionContext, _data: &GameData<Self>) {
        unsafe { CursedFlailLive::init_session(destination, ctx.seed) };
    }

    #[no_panic]
    fn handle_input(
        &mut self,
        c: &GameControls,
        _data: &mut GameData<Self>,
    ) -> (bool, GameRequest) {
        if c.cancel_pressed() {
            return (false, GameRequest::Quit);
        }
        let mut mapped = *c;
        mapped.raw = c.raw_for_menu(self.game.show_title);
        self.controls = mapped;
        (true, GameRequest::None)
    }

    #[no_panic]
    fn tick(&mut self, now_ms: u64, _data: &mut GameData<Self>) -> GameRequest {
        let (frames, deadline) =
            crate::frame_clock::due_frames(self.next_tick_ms, now_ms, FRAME_MS);
        for _ in 0..frames {
            self.game.update(&self.controls);
            self.stamp = self.stamp.wrapping_add(1);
            self.controls.clear_events();
        }
        self.next_tick_ms = Some(deadline);
        GameRequest::None
    }

    #[no_panic]
    fn take_audio_event(&mut self) -> Option<crate::plugin::GameAudioEvent> {
        self.game
            .pending_music
            .take()
            .map(crate::plugin::GameAudioEvent::CursedFlailMusic)
            .or_else(|| {
                self.game
                    .pending_sfx
                    .take()
                    .map(crate::plugin::GameAudioEvent::CursedFlailSfx)
            })
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        false
    }

    #[no_panic]
    fn visual_key(&self, _now_ms: u64) -> u64 {
        self.stamp as u64
    }

    #[no_panic]
    fn stamp(&self) -> u32 {
        self.stamp
    }

    #[no_panic]
    fn content_rows(&self, display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        let geo = crate::pico8::renderer::fit_geometry(display_w, display_h);
        Some((
            geo.origin_y.max(0),
            (geo.origin_y + geo.scaled_h).min(display_h),
        ))
    }

    // See arduventure/session.rs's `draw_raw` doc comment.
    #[inline(never)]
    #[no_panic]
    fn draw_raw(&mut self, buf: StripBuf<'_>, _data: &GameData<Self>) -> bool {
        self.draw(strip_screen_target(
            buf,
            Some(crate::pico8::renderer::NATIVE_H),
        ));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_room_renders_without_panicking() {
        let mut live = CursedFlailLive::new(1);
        live.game.logo_wait = 0;
        live.game.transition = 0;
        let mut buffer = [[[0u8; 3]; (240) / 2]; 128];
        live.draw(ScreenTarget {
            buf: &mut buffer,
            origin_x: 0,
            origin_y: 0,
            scale: 1,
            crop_x: 0,
            native_h: 128,
        });
        assert!(crate::plugin::test_rows::pixels(&buffer).any(|px| px != [0, 0]));
    }

    #[test]
    fn every_room_renders_without_panicking() {
        let mut live = CursedFlailLive::new(1);
        for room_id in 0..8 {
            live.game.logo_wait = 0;
            live.game.transition = 0;
            let mut buffer = [[[0u8; 3]; (240) / 2]; 128];
            live.draw(ScreenTarget {
                buf: &mut buffer,
                origin_x: 0,
                origin_y: 0,
                scale: 1,
                crop_x: 0,
                native_h: 128,
            });
            assert!(
                crate::plugin::test_rows::pixels(&buffer).any(|px| px != [0, 0]),
                "room {room_id}"
            );
            if room_id < 7 {
                live.game.load_room(true);
            }
        }
    }
}
