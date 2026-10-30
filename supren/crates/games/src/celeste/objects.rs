/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Object type implementations — init, update, draw for all 18 types.
//! Each is a method on [`CelesteGame`] taking the object index.

use super::game::spikes_at;
use super::*;
use core::f32::consts::FRAC_1_SQRT_2;
use supren_no_panic::no_panic;
use supren_render::text::PutText as _;

impl CelesteGame {
    // ── Dispatch ────────────────────────────────────────────────────────

    #[no_panic]
    pub(crate) fn obj_type_init(&mut self, idx: usize) {
        match self.objects[idx].obj_type {
            ObjType::Player => self.player_init(idx),
            ObjType::PlayerSpawn => self.player_spawn_init(idx),
            ObjType::Spring => self.spring_init(idx),
            ObjType::Balloon => self.balloon_init(idx),
            ObjType::Smoke => self.smoke_init(idx),
            ObjType::Platform => self.platform_init(idx),
            ObjType::FallFloor => self.fall_floor_init(idx),
            ObjType::Fruit => self.fruit_init(idx),
            ObjType::FlyFruit => self.fly_fruit_init(idx),
            ObjType::Lifeup => self.lifeup_init(idx),
            ObjType::BigChest => self.big_chest_init(idx),
            ObjType::Orb => self.orb_init(idx),
            ObjType::Flag => self.flag_init(idx),
            ObjType::RoomTitle => self.room_title_init(idx),
            ObjType::Chest => self.chest_init(idx),
            ObjType::FakeWall | ObjType::Key | ObjType::Message => {}
        }
    }

    #[no_panic]
    pub(crate) fn obj_type_update(&mut self, idx: usize, p8: &mut dyn Pico8) {
        match self.objects[idx].obj_type {
            ObjType::Player => self.player_update(idx, p8),
            ObjType::PlayerSpawn => self.player_spawn_update(idx, p8),
            ObjType::Spring => self.spring_update(idx, p8),
            ObjType::Balloon => self.balloon_update(idx, p8),
            ObjType::Smoke => self.smoke_update(idx),
            ObjType::Platform => self.platform_update(idx),
            ObjType::FallFloor => self.fall_floor_update(idx, p8),
            ObjType::Fruit => self.fruit_update(idx, p8),
            ObjType::FlyFruit => self.fly_fruit_update(idx, p8),
            ObjType::FakeWall => self.fake_wall_update(idx, p8),
            ObjType::Key => self.key_update(idx, p8),
            ObjType::Chest => self.chest_update(idx, p8),
            ObjType::Lifeup => self.lifeup_update(idx),
            ObjType::Message
            | ObjType::BigChest
            | ObjType::Orb
            | ObjType::Flag
            | ObjType::RoomTitle => {}
        }
    }

    #[no_panic]
    pub(crate) fn draw_object(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let obj = &self.objects[idx];
        let has_custom = match obj.obj_type {
            ObjType::Player => {
                self.player_draw(idx, p8);
                true
            }
            ObjType::PlayerSpawn => {
                self.player_spawn_draw(idx, p8);
                true
            }
            ObjType::Balloon => {
                self.balloon_draw(idx, p8);
                true
            }
            ObjType::Platform => {
                self.platform_draw(idx, p8);
                true
            }
            ObjType::FallFloor => {
                self.fall_floor_draw(idx, p8);
                true
            }
            ObjType::FlyFruit => {
                self.fly_fruit_draw(idx, p8);
                true
            }
            ObjType::FakeWall => {
                self.fake_wall_draw(idx, p8);
                true
            }
            ObjType::Lifeup => {
                self.lifeup_draw(idx, p8);
                true
            }
            ObjType::Message => {
                self.message_draw(idx, p8);
                true
            }
            ObjType::BigChest => {
                self.big_chest_draw(idx, p8);
                true
            }
            ObjType::Orb => {
                self.orb_draw(idx, p8);
                true
            }
            ObjType::Flag => {
                self.flag_draw(idx, p8);
                true
            }
            ObjType::RoomTitle => {
                self.room_title_draw(idx, p8);
                true
            }
            _ => false,
        };
        if !has_custom {
            let o = &self.objects[idx];
            if o.spr > 0.0 {
                p8.spr(
                    o.spr as i32,
                    o.x as i32,
                    o.y as i32,
                    1,
                    1,
                    o.flip_x,
                    o.flip_y,
                );
            }
        }
    }

    // ── Player ──────────────────────────────────────────────────────────

    #[no_panic]
    fn player_init(&mut self, idx: usize) {
        self.player.p_jump = false;
        self.player.p_dash = false;
        self.player.grace = 0;
        self.player.jbuffer = 0;
        self.player.djump = self.max_djump;
        self.player.dash_time = 0;
        self.player.dash_effect_time = 0;
        self.player.dash_target = Vec2::default();
        self.player.dash_accel = Vec2::default();
        self.objects[idx].hitbox = Hitbox {
            x: 1,
            y: 3,
            w: 6,
            h: 5,
        };
        self.player.spr_off = 0.0;
        self.player.was_on_ground = false;
        self.create_hair(idx);
    }

    #[no_panic]
    fn player_update(&mut self, idx: usize, p8: &mut dyn Pico8) {
        if self.pause_player {
            return;
        }

        let input = if p8.btn(1) {
            1
        } else if p8.btn(0) {
            -1
        } else {
            0
        };

        // spike / bottom death — switch to dummy copy
        let do_kill = {
            let o = &self.objects[idx];
            spikes_at(
                self.room,
                o.x + o.hitbox.x as f32,
                o.y + o.hitbox.y as f32,
                o.hitbox.w,
                o.hitbox.h,
                o.spd.x,
                o.spd.y,
            ) || o.y > 128.0
        };
        if do_kill {
            self.kill_player(idx, p8);
            return;
        }

        let on_ground = self.obj_is_solid(idx, 0.0, 1.0);
        let on_ice = self.obj_is_ice(idx, 0.0, 1.0);

        if on_ground && !self.player.was_on_ground {
            let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
            self.init_object(ObjType::Smoke, ox, oy + 4.0);
        }

        let jump = p8.btn(4) && !self.player.p_jump;
        self.player.p_jump = p8.btn(4);
        if jump {
            self.player.jbuffer = 4;
        } else if self.player.jbuffer > 0 {
            self.player.jbuffer -= 1;
        }

        let dash = p8.btn(5) && !self.player.p_dash;
        self.player.p_dash = p8.btn(5);

        if on_ground {
            self.player.grace = 6;
            if self.player.djump < self.max_djump {
                self.psfx(54, p8);
                self.player.djump = self.max_djump;
            }
        } else if self.player.grace > 0 {
            self.player.grace -= 1;
        }

        self.player.dash_effect_time -= 1;
        if self.player.dash_time > 0 {
            let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
            self.init_object(ObjType::Smoke, ox, oy);
            self.player.dash_time -= 1;
            let dt = self.player.dash_target;
            let da = self.player.dash_accel;
            self.objects[idx].spd.x = appr(self.objects[idx].spd.x, dt.x, da.x);
            self.objects[idx].spd.y = appr(self.objects[idx].spd.y, dt.y, da.y);
        } else {
            let maxrun = 1.0_f32;
            let mut accel = 0.6_f32;
            let deccel = 0.15_f32;

            if !on_ground {
                accel = 0.4;
            } else if on_ice {
                accel = 0.05;
            }

            if p8_abs(self.objects[idx].spd.x) > maxrun {
                self.objects[idx].spd.x = appr(
                    self.objects[idx].spd.x,
                    sign(self.objects[idx].spd.x) * maxrun,
                    deccel,
                );
            } else {
                self.objects[idx].spd.x =
                    appr(self.objects[idx].spd.x, input as f32 * maxrun, accel);
            }

            if self.objects[idx].spd.x != 0.0 {
                self.objects[idx].flip_x = self.objects[idx].spd.x < 0.0;
            }

            let mut maxfall = 2.0_f32;
            let mut gravity = 0.21_f32;
            if p8_abs(self.objects[idx].spd.y) <= 0.15 {
                gravity *= 0.5;
            }

            // wall slide
            if input != 0
                && self.obj_is_solid(idx, input as f32, 0.0)
                && !self.obj_is_ice(idx, input as f32, 0.0)
            {
                maxfall = 0.4;
                if p8_rnd(&mut self.rng, 10.0) < 2.0 {
                    let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
                    self.init_object(ObjType::Smoke, ox + input as f32 * 6.0, oy);
                }
            }

            if !on_ground {
                self.objects[idx].spd.y = appr(self.objects[idx].spd.y, maxfall, gravity);
            }

            // jump
            if self.player.jbuffer > 0 {
                if self.player.grace > 0 {
                    self.psfx(1, p8);
                    self.player.jbuffer = 0;
                    self.player.grace = 0;
                    self.objects[idx].spd.y = -2.0;
                    let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
                    self.init_object(ObjType::Smoke, ox, oy + 4.0);
                } else {
                    let wall_dir = if self.obj_is_solid(idx, -3.0, 0.0) {
                        -1
                    } else if self.obj_is_solid(idx, 3.0, 0.0) {
                        1
                    } else {
                        0
                    };
                    if wall_dir != 0 {
                        self.psfx(2, p8);
                        self.player.jbuffer = 0;
                        self.objects[idx].spd.y = -2.0;
                        self.objects[idx].spd.x = -wall_dir as f32 * (maxrun + 1.0);
                        if !self.obj_is_ice(idx, wall_dir as f32 * 3.0, 0.0) {
                            let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
                            self.init_object(ObjType::Smoke, ox + wall_dir as f32 * 6.0, oy);
                        }
                    }
                }
            }

            // dash
            let d_full = 5.0_f32;
            let d_half = d_full * FRAC_1_SQRT_2;
            if self.player.djump > 0 && dash {
                let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
                self.init_object(ObjType::Smoke, ox, oy);
                self.player.djump -= 1;
                self.player.dash_time = 4;
                self.has_dashed = true;
                self.player.dash_effect_time = 10;
                let v_input = if p8.btn(2) {
                    -1
                } else if p8.btn(3) {
                    1
                } else {
                    0
                };
                if input != 0 {
                    if v_input != 0 {
                        self.objects[idx].spd.x = input as f32 * d_half;
                        self.objects[idx].spd.y = v_input as f32 * d_half;
                    } else {
                        self.objects[idx].spd.x = input as f32 * d_full;
                        self.objects[idx].spd.y = 0.0;
                    }
                } else if v_input != 0 {
                    self.objects[idx].spd.x = 0.0;
                    self.objects[idx].spd.y = v_input as f32 * d_full;
                } else {
                    self.objects[idx].spd.x = if self.objects[idx].flip_x { -1.0 } else { 1.0 };
                    self.objects[idx].spd.y = 0.0;
                }
                self.psfx(3, p8);
                self.freeze = 2;
                self.shake = 6;
                self.player.dash_target.x = 2.0 * sign(self.objects[idx].spd.x);
                self.player.dash_target.y = 2.0 * sign(self.objects[idx].spd.y);
                self.player.dash_accel.x = 1.5;
                self.player.dash_accel.y = 1.5;
                if self.objects[idx].spd.y < 0.0 {
                    self.player.dash_target.y *= 0.75;
                }
                if self.objects[idx].spd.y != 0.0 {
                    self.player.dash_accel.x *= FRAC_1_SQRT_2;
                }
                if self.objects[idx].spd.x != 0.0 {
                    self.player.dash_accel.y *= FRAC_1_SQRT_2;
                }
            } else if dash && self.player.djump <= 0 {
                self.psfx(9, p8);
                let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
                self.init_object(ObjType::Smoke, ox, oy);
            }
        }

        // animation
        self.player.spr_off += 0.25;
        if !on_ground {
            self.objects[idx].spr = if self.obj_is_solid(idx, input as f32, 0.0) {
                5.0
            } else {
                3.0
            };
        } else if p8.btn(3) {
            self.objects[idx].spr = 6.0;
        } else if p8.btn(2) {
            self.objects[idx].spr = 7.0;
        } else if self.objects[idx].spd.x == 0.0 || (!p8.btn(0) && !p8.btn(1)) {
            self.objects[idx].spr = 1.0;
        } else {
            self.objects[idx].spr = 1.0 + (self.player.spr_off as i32 % 4) as f32;
        }

        // next level
        if self.objects[idx].y < -4.0 && self.level_index() < 30 {
            self.next_room(p8);
        }

        self.player.was_on_ground = on_ground;
    }

    #[no_panic]
    fn player_draw(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let o = &mut self.objects[idx];
        if o.x < -1.0 || o.x > 121.0 {
            o.x = clamp(o.x, -1.0, 121.0);
            o.spd.x = 0.0;
        }
        self.set_hair_color(self.player.djump, p8);
        let facing = if self.objects[idx].flip_x { -1 } else { 1 };
        self.draw_hair(idx, facing, p8);
        let o = &self.objects[idx];
        p8.spr(
            o.spr as i32,
            o.x as i32,
            o.y as i32,
            1,
            1,
            o.flip_x,
            o.flip_y,
        );
        Self::unset_hair_color(p8);
    }

    // ── Hair helpers ────────────────────────────────────────────────────

    #[no_panic]
    fn create_hair(&mut self, idx: usize) {
        let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
        for (i, hair) in self.player.hair.iter_mut().enumerate() {
            *hair = Hair {
                x: ox,
                y: oy,
                size: p8_max(1.0, p8_min(2.0, 3.0 - i as f32)),
                is_last: i == 4,
            };
        }
    }

    #[no_panic]
    fn set_hair_color(&self, djump: i32, p8: &mut dyn Pico8) {
        let c = if djump == 1 {
            8
        } else if djump == 2 {
            7 + (p8_flr_i(self.frames as f32 / 3.0) % 2) * 4
        } else {
            12
        };
        p8.pal(8, c);
    }

    #[no_panic]
    fn draw_hair(&self, idx: usize, _facing: i32, p8: &mut dyn Pico8) {
        // Hair positions are advanced once per frame in prepare_draw();
        // this method only renders them (safe to call per strip).
        let _o = &self.objects[idx];
        for h in &self.player.hair {
            p8.circfill(h.x as i32, h.y as i32, h.size as i32, 8);
            if h.is_last {
                break;
            }
        }
    }

    #[no_panic]
    fn unset_hair_color(p8: &mut dyn Pico8) {
        p8.pal(8, 8);
    }

    // ── PlayerSpawn ─────────────────────────────────────────────────────

    #[no_panic]
    fn player_spawn_init(&mut self, idx: usize) {
        let o = &mut self.objects[idx];
        o.spr = 3.0;
        o.target.x = o.x;
        o.target.y = o.y;
        o.y = 128.0;
        o.spd.y = -4.0;
        o.state = 0;
        // 1 = the spawn sound is still to play, on this object's first update.
        // `init_object` runs where `Pico8` is only a trait object, and a call
        // through it there is an indirect call; updates are devirtualized.
        o.delay = 1;
        o.solids = false;
        self.create_hair(idx);
    }

    #[no_panic]
    fn player_spawn_update(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let o = &mut self.objects[idx];
        if o.state == 0 {
            if o.delay == 1 {
                o.delay = 0;
                p8.sfx(4);
            }
            let o = &mut self.objects[idx];
            if o.y < o.target.y + 16.0 {
                o.state = 1;
                o.delay = 3;
            }
        } else if o.state == 1 {
            o.spd.y += 0.5;
            if o.spd.y > 0.0 && o.delay > 0 {
                o.spd.y = 0.0;
                o.delay -= 1;
            }
            if o.spd.y > 0.0 && o.y > o.target.y {
                o.y = o.target.y;
                o.spd.x = 0.0;
                o.spd.y = 0.0;
                o.state = 2;
                o.delay = 5;
                self.shake = 5;
                let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
                self.init_object(ObjType::Smoke, ox, oy + 4.0);
                p8.sfx(5);
            }
        } else if o.state == 2 {
            self.objects[idx].delay -= 1;
            self.objects[idx].spr = 6.0;
            if self.objects[idx].delay < 0 {
                let (x, y) = (self.objects[idx].x, self.objects[idx].y);
                self.destroy_object(idx);
                self.init_object(ObjType::Player, x, y);
            }
        }
    }

    #[no_panic]
    fn player_spawn_draw(&mut self, idx: usize, p8: &mut dyn Pico8) {
        self.set_hair_color(self.max_djump, p8);
        self.draw_hair(idx, 1, p8);
        let o = &self.objects[idx];
        p8.spr(
            o.spr as i32,
            o.x as i32,
            o.y as i32,
            1,
            1,
            o.flip_x,
            o.flip_y,
        );
        Self::unset_hair_color(p8);
    }

    // ── Spring ──────────────────────────────────────────────────────────

    #[no_panic]
    fn spring_init(&mut self, idx: usize) {
        let o = &mut self.objects[idx];
        o.hide_in = 0;
        o.hide_for = 0;
    }

    #[no_panic]
    fn spring_update(&mut self, idx: usize, p8: &mut dyn Pico8) {
        // PICO-8: a single if/elseif/elseif/elseif chain, checked in this
        // exact priority order (hide_in, then hide_for, then the active
        // bounce check, then the post-bounce delay) — only one branch
        // runs per frame. This used to be the hide_in countdown as a
        // separate, unconditional `if` after the rest, so a spring mid
        // hide_in (about to vanish, e.g. after a fall-floor lands on it —
        // see `break_spring`) would still also respond to the player
        // bouncing on it that same frame.
        if self.objects[idx].hide_in > 0 {
            self.objects[idx].hide_in -= 1;
            if self.objects[idx].hide_in <= 0 {
                self.objects[idx].hide_for = 60;
                self.objects[idx].spr = 0.0;
            }
        } else if self.objects[idx].hide_for > 0 {
            self.objects[idx].hide_for -= 1;
            if self.objects[idx].hide_for <= 0 {
                self.objects[idx].spr = 18.0;
                self.objects[idx].delay = 0;
            }
        } else if self.objects[idx].spr as i32 == 18 {
            if let Some(hit) = self.obj_collide(idx, ObjType::Player, 0.0, 0.0)
                && self.objects[hit].spd.y >= 0.0
            {
                self.objects[idx].spr = 19.0;
                // PICO-8's spring bounce is `freeze(1)` — a 1-frame
                // hitstop, same juice mechanism as the dash's `freeze(2)`
                // (see the dash's own `self.freeze = 2` a bit above).
                // Missing here, the bounce had no impact frame at all.
                self.freeze = 1;
                self.objects[hit].y = self.objects[idx].y - 4.0;
                self.objects[hit].spd.x *= 0.2;
                self.objects[hit].spd.y = -3.0;
                self.player.djump = self.max_djump;
                self.objects[idx].delay = 10;
                let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
                self.init_object(ObjType::Smoke, ox, oy);
                if let Some(below) = self.obj_collide(idx, ObjType::FallFloor, 0.0, 1.0) {
                    self.break_fall_floor(below, p8);
                }
                self.psfx(8, p8);
            }
        } else if self.objects[idx].delay > 0 {
            self.objects[idx].delay -= 1;
            if self.objects[idx].delay <= 0 {
                self.objects[idx].spr = 18.0;
            }
        }
    }

    #[no_panic]
    fn break_spring(&mut self, idx: usize) {
        self.objects[idx].hide_in = 15;
    }

    // ── Balloon ─────────────────────────────────────────────────────────

    #[no_panic]
    fn balloon_init(&mut self, idx: usize) {
        let o = &mut self.objects[idx];
        o.offset = p8_rnd(&mut self.rng, 1.0);
        o.start = o.y;
        o.timer = 0;
        o.hitbox = Hitbox {
            x: -1,
            y: -1,
            w: 10,
            h: 10,
        };
    }

    #[no_panic]
    fn balloon_update(&mut self, idx: usize, p8: &mut dyn Pico8) {
        if self.objects[idx].spr as i32 == 22 {
            self.objects[idx].offset += 0.01;
            let start = self.objects[idx].start;
            let offset = self.objects[idx].offset;
            self.objects[idx].y = start + p8_sin(offset) * 2.0;
            if let Some(_hit) = self.obj_collide(idx, ObjType::Player, 0.0, 0.0)
                && self.player.djump < self.max_djump
            {
                self.psfx(6, p8);
                let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
                self.init_object(ObjType::Smoke, ox, oy);
                self.player.djump = self.max_djump;
                self.objects[idx].spr = 0.0;
                self.objects[idx].timer = 60;
            }
        } else if self.objects[idx].timer > 0 {
            self.objects[idx].timer -= 1;
        } else {
            self.psfx(7, p8);
            let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
            self.init_object(ObjType::Smoke, ox, oy);
            self.objects[idx].spr = 22.0;
        }
    }

    #[no_panic]
    fn balloon_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        if o.spr as i32 == 22 {
            let string_spr = 13 + (o.offset * 8.0) as i32 % 3;
            p8.spr(string_spr, o.x as i32, o.y as i32 + 6, 1, 1, false, false);
            p8.spr(o.spr as i32, o.x as i32, o.y as i32, 1, 1, false, false);
        }
    }

    // ── Smoke ───────────────────────────────────────────────────────────

    #[no_panic]
    fn smoke_init(&mut self, idx: usize) {
        let o = &mut self.objects[idx];
        o.spr = 29.0;
        o.spd.y = -0.1;
        o.spd.x = 0.3 + p8_rnd(&mut self.rng, 0.2);
        o.x += -1.0 + p8_rnd(&mut self.rng, 2.0);
        o.y += -1.0 + p8_rnd(&mut self.rng, 2.0);
        o.flip_x = maybe(&mut self.rng);
        o.flip_y = maybe(&mut self.rng);
        o.solids = false;
    }

    #[no_panic]
    fn smoke_update(&mut self, idx: usize) {
        self.objects[idx].spr += 0.2;
        if self.objects[idx].spr >= 32.0 {
            self.destroy_object(idx);
        }
    }

    // ── FallFloor ───────────────────────────────────────────────────────

    #[no_panic]
    fn fall_floor_init(&mut self, idx: usize) {
        self.objects[idx].state = 0;
    }

    #[no_panic]
    fn fall_floor_update(&mut self, idx: usize, p8: &mut dyn Pico8) {
        if self.objects[idx].state == 0 {
            if self.obj_check(idx, ObjType::Player, 0.0, -1.0)
                || self.obj_check(idx, ObjType::Player, -1.0, 0.0)
                || self.obj_check(idx, ObjType::Player, 1.0, 0.0)
            {
                self.break_fall_floor(idx, p8);
            }
        } else if self.objects[idx].state == 1 {
            self.objects[idx].delay -= 1;
            if self.objects[idx].delay <= 0 {
                self.objects[idx].state = 2;
                self.objects[idx].delay = 60;
                self.objects[idx].collideable = false;
            }
        } else if self.objects[idx].state == 2 {
            // Only ever compared `<= 0` — floor instead of letting it
            // drift arbitrarily negative while a player camps on the
            // tile (blocking the `!obj_check` below indefinitely), so it
            // fits in i8.
            self.objects[idx].delay = (self.objects[idx].delay - 1).max(-1);
            if self.objects[idx].delay <= 0 && !self.obj_check(idx, ObjType::Player, 0.0, 0.0) {
                self.psfx(7, p8);
                self.objects[idx].state = 0;
                self.objects[idx].collideable = true;
                let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
                self.init_object(ObjType::Smoke, ox, oy);
            }
        }
    }

    #[no_panic]
    fn fall_floor_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        if o.state != 2 {
            let s = if o.state != 1 {
                23
            } else {
                23 + (15 - o.delay as i32) / 5
            };
            p8.spr(s, o.x as i32, o.y as i32, 1, 1, false, false);
        }
    }

    #[no_panic]
    fn break_fall_floor(&mut self, idx: usize, p8: &mut dyn Pico8) {
        if self.objects[idx].state == 0 {
            self.psfx(15, p8);
            self.objects[idx].state = 1;
            self.objects[idx].delay = 15;
            let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
            self.init_object(ObjType::Smoke, ox, oy);
            if let Some(hit) = self.obj_collide(idx, ObjType::Spring, 0.0, -1.0) {
                self.break_spring(hit);
            }
        }
    }

    // ── Fruit ───────────────────────────────────────────────────────────

    #[no_panic]
    fn fruit_init(&mut self, idx: usize) {
        let o = &mut self.objects[idx];
        o.start = o.y;
        o.off = 0.0;
    }

    #[no_panic]
    fn fruit_update(&mut self, idx: usize, p8: &mut dyn Pico8) {
        if let Some(_hit) = self.obj_collide(idx, ObjType::Player, 0.0, 0.0) {
            self.player.djump = self.max_djump;
            self.sfx_timer = 20;
            p8.sfx(13);
            let li = self.level_index() as usize;
            if let Some(got) = self.got_fruit.get_mut(li) {
                *got = true;
            }
            let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
            self.init_object(ObjType::Lifeup, ox, oy);
            self.destroy_object(idx);
            return;
        }
        self.objects[idx].off += 1.0;
        let off = self.objects[idx].off;
        let start = self.objects[idx].start;
        self.objects[idx].y = start + p8_sin(off / 40.0) * 2.5;
    }

    // ── FlyFruit ────────────────────────────────────────────────────────

    #[no_panic]
    fn fly_fruit_init(&mut self, idx: usize) {
        let o = &mut self.objects[idx];
        o.start = o.y;
        o.fly = false;
        o.step = 0.5;
        o.solids = false;
        o.sfx_delay = 8;
    }

    #[no_panic]
    fn fly_fruit_update(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let mut do_destroy = false;
        if self.objects[idx].fly {
            if self.objects[idx].sfx_delay > 0 {
                self.objects[idx].sfx_delay -= 1;
                if self.objects[idx].sfx_delay <= 0 {
                    self.sfx_timer = 20;
                    p8.sfx(14);
                }
            }
            self.objects[idx].spd.y = appr(self.objects[idx].spd.y, -3.5, 0.25);
            if self.objects[idx].y < -16.0 {
                do_destroy = true;
            }
        } else {
            if self.has_dashed {
                self.objects[idx].fly = true;
            }
            self.objects[idx].step += 0.05;
            let step = self.objects[idx].step;
            self.objects[idx].spd.y = p8_sin(step) * 0.5;
        }
        if let Some(_hit) = self.obj_collide(idx, ObjType::Player, 0.0, 0.0) {
            self.player.djump = self.max_djump;
            self.sfx_timer = 20;
            p8.sfx(13);
            let li = self.level_index() as usize;
            if let Some(got) = self.got_fruit.get_mut(li) {
                *got = true;
            }
            let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
            self.init_object(ObjType::Lifeup, ox, oy);
            do_destroy = true;
        }
        if do_destroy {
            self.destroy_object(idx);
        }
    }

    #[no_panic]
    fn fly_fruit_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        let mut off = 0.0_f32;
        if !o.fly {
            let dir = p8_sin(o.step);
            if dir < 0.0 {
                off = 1.0 + p8_max(0.0, sign(o.y - o.start));
            }
        } else {
            off = p8_modulo(off + 0.25, 3.0);
        }
        p8.spr(
            45 + off as i32,
            o.x as i32 - 6,
            o.y as i32 - 2,
            1,
            1,
            true,
            false,
        );
        p8.spr(o.spr as i32, o.x as i32, o.y as i32, 1, 1, false, false);
        p8.spr(
            45 + off as i32,
            o.x as i32 + 6,
            o.y as i32 - 2,
            1,
            1,
            false,
            false,
        );
    }

    // ── FakeWall ────────────────────────────────────────────────────────

    #[no_panic]
    fn fake_wall_update(&mut self, idx: usize, p8: &mut dyn Pico8) {
        self.objects[idx].hitbox = Hitbox {
            x: -1,
            y: -1,
            w: 18,
            h: 18,
        };
        if let Some(hit) = self.obj_collide(idx, ObjType::Player, 0.0, 0.0)
            && self.player.dash_effect_time > 0
        {
            self.objects[hit].spd.x = -sign(self.objects[hit].spd.x) * 1.5;
            self.objects[hit].spd.y = -1.5;
            self.player.dash_time = -1;
            self.sfx_timer = 20;
            p8.sfx(16);
            let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
            self.init_object(ObjType::Smoke, ox, oy);
            self.init_object(ObjType::Smoke, ox + 8.0, oy);
            self.init_object(ObjType::Smoke, ox, oy + 8.0);
            self.init_object(ObjType::Smoke, ox + 8.0, oy + 8.0);
            self.init_object(ObjType::Fruit, ox + 4.0, oy + 4.0);
            self.destroy_object(idx);
            return;
        }
        self.objects[idx].hitbox = Hitbox {
            x: 0,
            y: 0,
            w: 16,
            h: 16,
        };
    }

    #[no_panic]
    fn fake_wall_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        p8.spr(64, o.x as i32, o.y as i32, 1, 1, false, false);
        p8.spr(65, o.x as i32 + 8, o.y as i32, 1, 1, false, false);
        p8.spr(80, o.x as i32, o.y as i32 + 8, 1, 1, false, false);
        p8.spr(81, o.x as i32 + 8, o.y as i32 + 8, 1, 1, false, false);
    }

    // ── Key ─────────────────────────────────────────────────────────────

    #[no_panic]
    fn key_update(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let was = p8_flr_i(self.objects[idx].spr);
        self.objects[idx].spr = 9.0 + (p8_sin(self.frames as f32 / 30.0) + 0.5) * 1.0;
        let is = p8_flr_i(self.objects[idx].spr);
        if is == 10 && is != was {
            self.objects[idx].flip_x = !self.objects[idx].flip_x;
        }
        if self.obj_check(idx, ObjType::Player, 0.0, 0.0) {
            p8.sfx(23);
            self.sfx_timer = 10;
            self.destroy_object(idx);
            self.has_key = true;
        }
    }

    // ── Chest ───────────────────────────────────────────────────────────

    #[no_panic]
    fn chest_init(&mut self, idx: usize) {
        let o = &mut self.objects[idx];
        o.x -= 4.0;
        o.start = o.x;
        o.timer = 20;
    }

    #[no_panic]
    fn chest_update(&mut self, idx: usize, p8: &mut dyn Pico8) {
        if self.has_key {
            self.objects[idx].timer -= 1;
            let start = self.objects[idx].start;
            self.objects[idx].x = start - 1.0 + p8_rnd(&mut self.rng, 3.0);
            if self.objects[idx].timer <= 0 {
                self.sfx_timer = 20;
                p8.sfx(16);
                let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
                self.init_object(ObjType::Fruit, ox, oy - 4.0);
                self.destroy_object(idx);
            }
        }
    }

    // ── Lifeup ──────────────────────────────────────────────────────────

    #[no_panic]
    fn lifeup_init(&mut self, idx: usize) {
        let o = &mut self.objects[idx];
        o.spd.y = -0.25;
        o.duration = 30;
        o.x -= 2.0;
        o.y -= 4.0;
        o.flash = 0.0;
        o.solids = false;
    }

    #[no_panic]
    fn lifeup_update(&mut self, idx: usize) {
        self.objects[idx].duration -= 1;
        if self.objects[idx].duration <= 0 {
            self.destroy_object(idx);
        }
    }

    #[no_panic]
    fn lifeup_draw(&mut self, idx: usize, p8: &mut dyn Pico8) {
        if !self.draw_side_effects_done {
            self.objects[idx].flash += 0.5;
        }
        let o = &self.objects[idx];
        p8.print("1000", o.x as i32 - 2, o.y as i32, 7 + (o.flash as i32) % 2);
    }

    // ── Platform ────────────────────────────────────────────────────────

    #[no_panic]
    fn platform_init(&mut self, idx: usize) {
        let o = &mut self.objects[idx];
        o.x -= 4.0;
        o.solids = false;
        o.hitbox.w = 16;
        o.last = o.x;
    }

    #[no_panic]
    fn platform_update(&mut self, idx: usize) {
        self.objects[idx].spd.x = self.objects[idx].dir * 0.65;
        if self.objects[idx].x < -16.0 {
            self.objects[idx].x = 128.0;
        } else if self.objects[idx].x > 128.0 {
            self.objects[idx].x = -16.0;
        }
        if !self.obj_check(idx, ObjType::Player, 0.0, 0.0)
            && let Some(hit) = self.obj_collide(idx, ObjType::Player, 0.0, -1.0)
        {
            let move_amt = self.objects[idx].x - self.objects[idx].last;
            self.obj_move_x(hit, move_amt, 1.0);
        }
        self.objects[idx].last = self.objects[idx].x;
    }

    #[no_panic]
    fn platform_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        p8.spr(11, o.x as i32, o.y as i32 - 1, 1, 1, false, false);
        p8.spr(12, o.x as i32 + 8, o.y as i32 - 1, 1, 1, false, false);
    }

    // ── Message ─────────────────────────────────────────────────────────

    #[no_panic]
    fn message_draw(&mut self, idx: usize, p8: &mut dyn Pico8) {
        self.objects[idx].text =
            "-- celeste mountain --#this memorial to those# perished on the climb";
        if self.obj_check(idx, ObjType::Player, 4.0, 0.0) {
            let text_len = self.objects[idx].text.len() as f32;
            if self.objects[idx].index < text_len {
                self.objects[idx].index += 0.5;
                if self.objects[idx].index >= self.objects[idx].last + 1.0 {
                    self.objects[idx].last += 1.0;
                    p8.sfx(35);
                }
            }
            self.objects[idx].off2.x = 8;
            self.objects[idx].off2.y = 96;
            let index = self.objects[idx].index as usize;
            let text = self.objects[idx].text;
            for &ch in text.as_bytes().iter().take(index) {
                if ch != b'#' {
                    let ox = self.objects[idx].off2.x;
                    let oy = self.objects[idx].off2.y;
                    p8.rectfill(ox - 2, oy - 2, ox + 7, oy + 6, 7);
                    let mut buf = [0u8; 1];
                    buf[0] = ch;
                    if let Ok(s) = core::str::from_utf8(&buf) {
                        p8.print(s, ox, oy, 0);
                    }
                    self.objects[idx].off2.x += 5;
                } else {
                    self.objects[idx].off2.x = 8;
                    self.objects[idx].off2.y += 7;
                }
            }
        } else {
            self.objects[idx].index = 0.0;
            self.objects[idx].last = 0.0;
        }
    }

    // ── BigChest ────────────────────────────────────────────────────────

    #[no_panic]
    fn big_chest_init(&mut self, idx: usize) {
        self.objects[idx].state = 0;
        self.objects[idx].hitbox.w = 16;
    }

    #[no_panic]
    fn big_chest_draw(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let do_effects = !self.draw_side_effects_done;
        if self.objects[idx].state == 0 {
            if do_effects
                && let Some(hit) = self.obj_collide(idx, ObjType::Player, 0.0, 8.0)
                && self.obj_is_solid(hit, 0.0, 1.0)
            {
                p8.music(-1, 500, 7);
                p8.sfx(37);
                self.pause_player = true;
                self.objects[hit].spd.x = 0.0;
                self.objects[hit].spd.y = 0.0;
                self.objects[idx].state = 1;
                let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
                self.init_object(ObjType::Smoke, ox, oy);
                self.init_object(ObjType::Smoke, ox + 8.0, oy);
                self.objects[idx].timer = 60;
                self.objects[idx].particle_count = 0;
            }
            let o = &self.objects[idx];
            p8.spr(96, o.x as i32, o.y as i32, 1, 1, false, false);
            p8.spr(97, o.x as i32 + 8, o.y as i32, 1, 1, false, false);
        } else if self.objects[idx].state == 1 {
            if do_effects {
                self.objects[idx].timer -= 1;
                self.shake = 5;
                self.flash_bg = true;
                if self.objects[idx].timer <= 45 && self.objects[idx].particle_count < 50 {
                    let pc = self.objects[idx].particle_count as usize;
                    let particle = Particle {
                        x: 1.0 + p8_rnd(&mut self.rng, 14.0),
                        y: 0.0,
                        spd: 8.0 + p8_rnd(&mut self.rng, 8.0),
                        h: 32.0 + p8_rnd(&mut self.rng, 32.0),
                        ..Particle::default()
                    };
                    if let Some(slot) = self.chest_particles.get_mut(pc) {
                        *slot = particle;
                    }
                    self.objects[idx].particle_count += 1;
                }
                if self.objects[idx].timer < 0 {
                    self.objects[idx].state = 2;
                    self.objects[idx].particle_count = 0;
                    self.flash_bg = false;
                    self.new_bg = true;
                    let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
                    self.init_object(ObjType::Orb, ox + 4.0, oy + 4.0);
                    self.pause_player = false;
                }
            }
            let pc = self.objects[idx].particle_count as usize;
            let (ox, oy) = (self.objects[idx].x, self.objects[idx].y);
            for cp in self.chest_particles.iter_mut().take(pc) {
                if do_effects {
                    cp.y += cp.spd;
                }
                p8.line(
                    ox as i32 + cp.x as i32,
                    oy as i32 + 8 - cp.y as i32,
                    ox as i32 + cp.x as i32,
                    p8_min(oy + 8.0 - cp.y + cp.h, oy + 8.0) as i32,
                    7,
                );
            }
        }
        let o = &self.objects[idx];
        p8.spr(112, o.x as i32, o.y as i32 + 8, 1, 1, false, false);
        p8.spr(113, o.x as i32 + 8, o.y as i32 + 8, 1, 1, false, false);
    }

    // ── Orb ─────────────────────────────────────────────────────────────

    #[no_panic]
    fn orb_init(&mut self, idx: usize) {
        let o = &mut self.objects[idx];
        o.spd.y = -4.0;
        o.solids = false;
        o.particle_count = 0;
    }

    #[no_panic]
    fn orb_draw(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let do_effects = !self.draw_side_effects_done;
        if do_effects {
            self.objects[idx].spd.y = appr(self.objects[idx].spd.y, 0.0, 0.5);
        }
        let mut destroy_self = false;
        if do_effects
            && self.objects[idx].spd.y == 0.0
            && let Some(_hit) = self.obj_collide(idx, ObjType::Player, 0.0, 0.0)
        {
            self.music_timer = 45;
            p8.sfx(51);
            self.freeze = 10;
            self.shake = 10;
            destroy_self = true;
            self.max_djump = 2;
            self.player.djump = 2;
        }
        let o = &self.objects[idx];
        p8.spr(102, o.x as i32, o.y as i32, 1, 1, false, false);
        let off = self.frames as f32 / 30.0;
        for i in 0..=7 {
            let angle = off + i as f32 / 8.0;
            p8.circfill(
                o.x as i32 + 4 + (p8_cos(angle) * 8.0) as i32,
                o.y as i32 + 4 + (p8_sin(angle) * 8.0) as i32,
                1,
                7,
            );
        }
        if destroy_self {
            self.destroy_object(idx);
        }
    }

    // ── Flag ────────────────────────────────────────────────────────────

    #[no_panic]
    fn flag_init(&mut self, idx: usize) {
        let o = &mut self.objects[idx];
        o.x += 5.0;
        o.score = 0;
        o.show = false;
        for i in 0..FRUIT_COUNT {
            if self.got_fruit[i] {
                self.objects[idx].score += 1;
            }
        }
    }

    #[no_panic]
    fn flag_draw(&mut self, idx: usize, p8: &mut dyn Pico8) {
        self.objects[idx].spr = 118.0 + p8_modulo(self.frames as f32 / 5.0, 3.0);
        let o = &self.objects[idx];
        p8.spr(o.spr as i32, o.x as i32, o.y as i32, 1, 1, false, false);
        if o.show {
            p8.rectfill(32, 2, 96, 31, 0);
            p8.spr(26, 55, 6, 1, 1, false, false);
            let s = fmt_int("x", o.score as i32);
            p8.print(&s, 64, 9, 7);
            self.draw_time(49.0, 16.0, p8);
            let deaths = self.deaths;
            let s = fmt_int("deaths:", deaths);
            p8.print(&s, 48, 24, 7);
        } else if self.obj_check(idx, ObjType::Player, 0.0, 0.0) {
            p8.sfx(55);
            self.sfx_timer = 30;
            self.objects[idx].show = true;
        }
    }

    // ── RoomTitle ───────────────────────────────────────────────────────

    #[no_panic]
    fn room_title_init(&mut self, idx: usize) {
        self.objects[idx].delay = 5;
    }

    #[no_panic]
    fn room_title_draw(&mut self, idx: usize, p8: &mut dyn Pico8) {
        if !self.draw_side_effects_done {
            self.objects[idx].delay -= 1;
        }
        if self.objects[idx].delay < -30 {
            self.destroy_object(idx);
        } else if self.objects[idx].delay < 0 {
            p8.rectfill(24, 58, 104, 70, 0);
            if self.room.x == 3 && self.room.y == 1 {
                p8.print("old site", 48, 62, 7);
            } else if self.level_index() == 30 {
                p8.print("summit", 52, 62, 7);
            } else {
                let level = (1 + self.level_index()) * 100;
                let s = fmt_int_suffix(level, " m");
                let xoff = if level < 1000 { 2 } else { 0 };
                p8.print(&s, 52 + xoff, 62, 7);
            }
            self.draw_time(4.0, 4.0, p8);
        }
    }
}

// ── Formatting helpers (no alloc) ───────────────────────────────────────

/// `prefix` then `val` (negative values print nothing, like the original
/// digit loop).
#[no_panic]
fn fmt_int(prefix: &str, val: i32) -> heapless::String<16> {
    let mut out = heapless::String::new();
    out.put(prefix);
    if val >= 0 {
        out.put_i32(val);
    }
    out
}

/// `val` then `suffix` (negative values print nothing for `val`).
#[no_panic]
fn fmt_int_suffix(val: i32, suffix: &str) -> heapless::String<16> {
    let mut out = heapless::String::new();
    if val >= 0 {
        out.put_i32(val);
    }
    out.put(suffix);
    out
}
