/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Object init / update / draw dispatch — routes to per-type methods.
//! Port of `objects.lua` type definitions and callbacks.

use super::*;

impl Celeste2Game {
    // ── Init dispatch ───────────────────────────────────────────────

    pub(crate) fn obj_init(&mut self, idx: usize, p8: &mut dyn Pico8) {
        match self.objects[idx].obj_type {
            ObjType::Player => self.player_init(idx),
            ObjType::SpikeV => self.spike_v_init(idx),
            ObjType::SpikeH => self.spike_h_init(idx),
            ObjType::Crumble => self.crumble_init(idx),
            ObjType::Checkpoint => self.checkpoint_init(idx, p8),
            ObjType::SpawnerR => self.spawner_init(idx, 1),
            ObjType::SpawnerL => self.spawner_init(idx, -1),
            ObjType::Grappler => self.grappler_init(idx),
            _ => {}
        }
    }

    // ── Update dispatch ─────────────────────────────────────────────

    pub(crate) fn obj_update(&mut self, idx: usize, p8: &mut dyn Pico8) {
        match self.objects[idx].obj_type {
            ObjType::Player => self.player_update(idx, p8),
            ObjType::Snowball => self.snowball_update(idx, p8),
            ObjType::Springboard => self.springboard_update(idx, p8),
            ObjType::Bridge => self.bridge_update(idx),
            ObjType::Berry => self.berry_update(idx, p8),
            ObjType::Crumble => self.crumble_update(idx, p8),
            ObjType::SpawnerR | ObjType::SpawnerL => self.spawner_update(idx, p8),
            _ => {}
        }
    }

    // ── Draw dispatch ───────────────────────────────────────────────

    pub(crate) fn obj_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        match o.obj_type {
            ObjType::Player => self.player_draw(idx, p8),
            ObjType::Snowball => self.snowball_draw(idx, p8),
            ObjType::Springboard => self.springboard_draw(idx, p8),
            ObjType::Checkpoint => self.checkpoint_draw(idx, p8),
            ObjType::Berry => self.berry_draw(idx, p8),
            ObjType::Crumble => self.crumble_draw(idx, p8),
            ObjType::GrapplePickup => self.grapple_pickup_draw(idx, p8),
            _ => {
                // default: draw sprite if valid
                if o.spr >= 0 {
                    p8.spr(o.spr, o.x as i32, o.y as i32, 1, 1, o.flip_x, o.flip_y);
                }
            }
        }
    }

    // ── Spike init ──────────────────────────────────────────────────

    fn spike_v_init(&mut self, idx: usize) {
        let grounded = self.check_solid(idx, 0.0, 1.0);
        if !grounded {
            self.objects[idx].flip_y = true;
            self.objects[idx].hazard = 3; // down
        } else {
            self.objects[idx].hitbox.y = 5;
            self.objects[idx].hazard = 2; // up
        }
        self.objects[idx].hitbox.h = 3;
    }

    fn spike_h_init(&mut self, idx: usize) {
        let has_wall = self.check_solid(idx, -1.0, 0.0);
        if has_wall {
            self.objects[idx].flip_x = true;
            self.objects[idx].hazard = 4; // right
        } else {
            self.objects[idx].hitbox.x = 5;
            self.objects[idx].hazard = 5; // left
        }
        self.objects[idx].hitbox.w = 3;
    }

    // ── Grappler init ───────────────────────────────────────────────

    fn grappler_init(&mut self, idx: usize) {
        let o = &mut self.objects[idx];
        o.hitbox = Hitbox {
            x: -1,
            y: -1,
            w: 10,
            h: 10,
        };
    }

    // ── Crumble ─────────────────────────────────────────────────────

    fn crumble_init(&mut self, idx: usize) {
        let o = &mut self.objects[idx];
        o.timer = 0;
        o.breaking = false;
        o.ox = o.x;
        o.oy = o.y;
    }

    fn crumble_update(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let o = &mut self.objects[idx];
        if o.breaking {
            o.timer += 1;
            if o.timer > 10 {
                o.x = -32.0;
                o.y = -32.0;
            }
            if o.timer > 90 {
                let ox = o.ox;
                let oy = o.oy;
                o.x = ox;
                o.y = oy;

                let mut can_respawn = true;
                for k in 0..MAX_OBJECTS {
                    if k != idx && self.objects[k].active && self.overlaps(idx, k, 0.0, 0.0) {
                        can_respawn = false;
                        break;
                    }
                }

                if can_respawn {
                    let o = &mut self.objects[idx];
                    o.breaking = false;
                    o.timer = 0;
                    self.psfx(17, p8);
                } else {
                    let o = &mut self.objects[idx];
                    o.x = -32.0;
                    o.y = -32.0;
                }
            }
        }
    }

    fn crumble_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        if o.spr < 0 {
            return;
        }
        // Sprites 19/27/28 are patched from C1 fall_floor art (23/24/25).
        let s = if !o.breaking {
            19
        } else {
            // Animated break: 19 → 27 → 28 over the 10-frame break window
            match o.timer.min(10) {
                0..4 => 19,
                4..8 => 27,
                _ => 28,
            }
        };
        p8.spr(s, o.x as i32, o.y as i32, 1, 1, false, false);
    }

    // ── Springboard draw ──────────────────────────────────────────

    fn springboard_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        // Sprites 11/12 are patched from C1 spring art (18/19).
        // shadow
        p8.pal(7, 1);
        p8.spr(o.spr, o.x as i32, o.y as i32 + 1, 1, 1, o.flip_x, o.flip_y);
        p8.pal_reset();
        // main
        p8.spr(o.spr, o.x as i32, o.y as i32, 1, 1, o.flip_x, o.flip_y);
    }

    // ── Checkpoint ──────────────────────────────────────────────────

    fn checkpoint_init(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let cp_id = self.objects[idx].id;
        if self.level_checkpoint == cp_id {
            let x = self.objects[idx].x;
            let y = self.objects[idx].y;
            self.create_object(ObjType::Player, x, y, p8);
        }
    }

    fn checkpoint_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        if self.level_checkpoint == o.id {
            // TODO: animated checkpoint flag (needs sspr)
            p8.spr(o.spr, o.x as i32, o.y as i32, 1, 1, false, false);
        } else {
            p8.spr(o.spr, o.x as i32, o.y as i32, 1, 1, o.flip_x, o.flip_y);
        }
    }

    // ── Spawner ─────────────────────────────────────────────────────

    fn spawner_init(&mut self, idx: usize, dir: i32) {
        let o = &mut self.objects[idx];
        o.timer = ((o.x as i32 / 8) % 32).max(0);
        o.dir = dir;
        o.spr = -1;
    }

    fn spawner_update(&mut self, idx: usize, p8: &mut dyn Pico8) {
        self.objects[idx].timer += 1;
        let o = &self.objects[idx];
        if o.timer >= 32 && p8_abs(o.x - 64.0 - self.camera_x) < 128.0 {
            self.objects[idx].timer = 0;
            let x = self.objects[idx].x;
            let y = self.objects[idx].y - 8.0;
            let dir = self.objects[idx].dir;
            if let Some(si) = self.create_object(ObjType::Snowball, x, y, p8) {
                self.objects[si].speed_x = dir as f32 * 2.0;
                self.objects[si].speed_y = 4.0;
            }
            self.psfx(17, p8);
        }
    }

    // ── Snowball ────────────────────────────────────────────────────

    fn snowball_update(&mut self, idx: usize, _p8: &mut dyn Pico8) {
        if self.objects[idx].held {
            return;
        }
        self.objects[idx].thrown_timer -= 1;

        // speed
        if self.objects[idx].stop {
            self.objects[idx].speed_x = appr(self.objects[idx].speed_x, 0.0, 0.25);
            if self.objects[idx].speed_x == 0.0 {
                self.objects[idx].stop = false;
            }
        } else if self.objects[idx].speed_x != 0.0 {
            let target = sign(self.objects[idx].speed_x) * 2.0;
            self.objects[idx].speed_x = appr(self.objects[idx].speed_x, target, 0.1);
        }

        // gravity
        if !self.check_solid(idx, 0.0, 1.0) {
            self.objects[idx].speed_y = appr(self.objects[idx].speed_y, 4.0, 0.4);
        }

        // apply movement
        let sx = self.objects[idx].speed_x;
        let sy = self.objects[idx].speed_y;
        self.move_x(idx, sx);
        self.move_y(idx, sy);

        // out of bounds
        if let Some(lev) = self.level()
            && self.objects[idx].y > lev.height as f32 * 8.0 + 24.0
        {
            self.objects[idx].destroyed = true;
        }
    }

    fn snowball_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        // shadow
        p8.pal(7, 1);
        p8.spr(o.spr, o.x as i32, o.y as i32 + 1, 1, 1, false, false);
        p8.pal_reset();
        // main
        p8.spr(o.spr, o.x as i32, o.y as i32, 1, 1, false, false);
    }

    // ── Springboard ─────────────────────────────────────────────────

    fn springboard_update(&mut self, idx: usize, _p8: &mut dyn Pico8) {
        if self.objects[idx].held {
            return;
        }
        self.objects[idx].thrown_timer -= 1;

        // friction and gravity
        if self.check_solid(idx, 0.0, 1.0) {
            self.objects[idx].speed_x = appr(self.objects[idx].speed_x, 0.0, 1.0);
        } else {
            self.objects[idx].speed_x = appr(self.objects[idx].speed_x, 0.0, 0.2);
            self.objects[idx].speed_y = appr(self.objects[idx].speed_y, 4.0, 0.4);
        }

        let sx = self.objects[idx].speed_x;
        let sy = self.objects[idx].speed_y;
        self.move_x(idx, sx);
        self.move_y(idx, sy);

        if let Some(lev) = self.level()
            && self.objects[idx].y > lev.height as f32 * 8.0 + 24.0
        {
            self.objects[idx].destroyed = true;
        }
    }

    // ── Bridge ──────────────────────────────────────────────────────

    fn bridge_update(&mut self, idx: usize) {
        if self.objects[idx].falling {
            self.objects[idx].y += 3.0;
        }
    }

    // ── Berry ───────────────────────────────────────────────────────

    fn berry_update(&mut self, idx: usize, _p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        if o.collected {
            self.objects[idx].timer += 1;
            if self.objects[idx].timer > 5 {
                self.objects[idx].y -= 0.2;
            }
            if self.objects[idx].timer > 30 {
                self.objects[idx].destroyed = true;
            }
        }
        // TODO: berry following player, collection logic
    }

    fn berry_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        if o.timer < 5 {
            self.grapple_pickup_draw(idx, p8);
        } else {
            p8.print("1000", o.x as i32 - 4, o.y as i32, 7);
        }
    }

    // ── Grapple Pickup ──────────────────────────────────────────────

    fn grapple_pickup_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        let bob = p8_sin(self.time()) * 2.0;
        p8.spr(
            o.spr,
            o.x as i32,
            (o.y + bob) as i32,
            1,
            1,
            o.flip_x,
            o.flip_y,
        );
    }
}
