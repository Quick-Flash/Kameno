/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Player logic — state machine, grapple mechanics, scarf rendering.
//! Port of `player.lua`.
//!
//! Player states:
//!   0  = Normal (walk, run, jump, wall-slide, gravity)
//!   1  = Lift (riding moving platform)
//!   2  = Springboard bounce
//!   10 = Grapple throw
//!   11 = Grapple attached (pulling self to solid)
//!   12 = Grapple pull (pulling holdable to self)
//!   50 = Grapple pickup collection
//!   99 = Dead
//!   100 = Level finished

use super::*;
use libm::sqrtf;

impl Celeste2Game {
    // ── Init ────────────────────────────────────────────────────────

    pub(crate) fn player_init(&mut self, idx: usize) {
        let o = &mut self.objects[idx];
        // Lua: self.x += 4; self.y += 8
        o.x += 4.0;
        o.y += 8.0;
        // Lua: hit_x=-3, hit_y=-6, hit_w=6, hit_h=6
        o.hitbox = Hitbox { x: -3, y: -6, w: 6, h: 6 };
        o.state = 0;
        o.facing = 1;
        o.t_jump_grace = 0;
        o.t_var_jump = 0;
        o.var_jump_speed = 0.0;
        o.auto_var_jump = false;
        o.grapple_x = 0.0;
        o.grapple_y = 0.0;
        o.grapple_dir = 0;
        o.grapple_hit = -1;
        o.grapple_wave = 0.0;
        o.grapple_boost = false;
        o.t_grapple_cooldown = 0;
        o.grapple_retract = false;
        o.holding = -1;
        o.wipe_timer = 0;
        o.finished = false;
        o.t_grapple_jump_grace = 0;
        o.t_grapple_pickup = 0;
        o.last_berry = -1;
        o.spr_anim = 0.0;
        o.springboard = -1;

        // init scarf
        for i in 0..SCARF_LEN {
            o.scarf[i] = Vec2 { x: o.x, y: o.y };
        }

        // snap camera
        let px = o.x;
        let py = o.y;
        self.update_camera(px, py);
        self.camera_x = self.camera_target_x;
        self.camera_y = self.camera_target_y;
    }

    // ── Update ──────────────────────────────────────────────────────

    pub(crate) fn player_update(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let on_ground = self.check_solid(idx, 0.0, 1.0);

        // jump grace (shared across states)
        if on_ground {
            self.objects[idx].t_jump_grace = 4;
            self.objects[idx].jump_grace_y = self.objects[idx].y;
        } else {
            self.objects[idx].t_jump_grace =
                (self.objects[idx].t_jump_grace - 1).max(0);
        }

        // grapple jump grace (shared)
        self.objects[idx].t_grapple_jump_grace -= 1;

        // grapple cooldown (only decrement in normal-ish states)
        if self.objects[idx].t_grapple_cooldown > 0 && self.objects[idx].state < 1 {
            self.objects[idx].t_grapple_cooldown -= 1;
        }

        // grapple retract animation (shared)
        if self.objects[idx].grapple_retract {
            let px = self.objects[idx].x;
            let py = self.objects[idx].y - 3.0;
            self.objects[idx].grapple_x = appr(self.objects[idx].grapple_x, px, 12.0);
            self.objects[idx].grapple_y = appr(self.objects[idx].grapple_y, py, 6.0);
            if self.objects[idx].grapple_x == px && self.objects[idx].grapple_y == py {
                self.objects[idx].grapple_retract = false;
            }
        }

        // ── State dispatch ──────────────────────────────────────────
        let state = self.objects[idx].state;
        match state {
            0 => self.player_state_normal(idx, on_ground, p8),
            1 => self.player_state_lift(idx),
            2 => self.player_state_springboard(idx),
            10 => self.player_state_grapple_throw(idx, p8),
            11 => self.player_state_grapple_attached(idx, p8),
            12 => self.player_state_grapple_pull(idx, p8),
            50 => self.player_state_grapple_pickup(idx, on_ground, p8),
            99 | 100 => {
                self.player_state_dead_or_finished(idx, p8);
                // early return — skip shared post-processing
                return;
            }
            _ => {}
        }

        // ── Shared: apply movement ──────────────────────────────────
        let sx = self.objects[idx].speed_x;
        let sy = self.objects[idx].speed_y;
        self.move_x_player(idx, sx);
        self.move_y_player(idx, sy);

        // ── Shared: holding position ────────────────────────────────
        let hold_idx = self.objects[idx].holding;
        if hold_idx >= 0 {
            let hi = hold_idx as usize;
            if hi < MAX_OBJECTS && self.objects[hi].active {
                self.objects[hi].x = self.objects[idx].x - 4.0;
                self.objects[hi].y = self.objects[idx].y - 14.0;
            }
        }

        // ── Shared: sprite animation ────────────────────────────────
        let on_ground = self.check_solid(idx, 0.0, 1.0);
        let input_x = self.input.input_x;
        let st = self.objects[idx].state;
        if st == 50 && self.objects[idx].t_grapple_pickup > 0 {
            self.objects[idx].spr = 5;
        } else if st != 11 {
            if !on_ground {
                self.objects[idx].spr = 3;
            } else if input_x != 0 {
                self.objects[idx].spr_anim += 0.25;
                self.objects[idx].spr = 2 + (self.objects[idx].spr_anim as i32 % 2);
            } else {
                self.objects[idx].spr = 2;
            }
        }

        // ── Shared: object interactions ─────────────────────────────
        self.player_object_interactions(idx, on_ground, p8);

        // ── Shared: death check ─────────────────────────────────────
        if self.objects[idx].state < 99 {
            let fell = if let Some(lev) = self.level() {
                self.objects[idx].y > lev.height as f32 * 8.0 + 16.0
            } else {
                false
            };
            let hazard = self.check_hazards_at(idx, 0.0, 0.0);
            if fell || hazard {
                // level 1 special: walking off right edge into "death" → finish
                if self.level_index == 1
                    && let Some(lev) = self.level()
                    && self.objects[idx].x > lev.width as f32 * 8.0 - 64.0
                {
                    self.objects[idx].state = 100;
                    self.objects[idx].wipe_timer = -15;
                    return;
                }
                self.kill_player(idx, p8);
                return;
            }
        }

        // ── Shared: bounds ──────────────────────────────────────────
        if self.objects[idx].y < -16.0 {
            self.objects[idx].y = -16.0;
            self.objects[idx].speed_y = 0.0;
        }
        if self.objects[idx].x < 3.0 {
            self.objects[idx].x = 3.0;
            self.objects[idx].speed_x = 0.0;
        } else if let Some(lev) = self.level() {
            let rbound = lev.width as f32 * 8.0 - 3.0;
            if self.objects[idx].x > rbound {
                if lev.right_edge {
                    self.objects[idx].x = rbound;
                    self.objects[idx].speed_x = 0.0;
                } else {
                    self.objects[idx].state = 100;
                }
            }
        }

        // ── Shared: music triggers ────────────────────────────────
        // level 1 bridge music
        if self.current_music == 38
            && self.objects[idx].x > 61.0 * 8.0
        {
            self.current_music = 37;
            p8.music(37, 0, 7);
            self.psfx(17, p8);
        }
        // level 8 ending
        if self.level_index == 8 {
            if self.current_music != 40 && self.objects[idx].y > 40.0 {
                self.current_music = 40;
                p8.music(40, 0, 7);
            }
            if self.objects[idx].y > 376.0 {
                self.show_score += 1;
            }
            if self.show_score == 120 {
                p8.music(38, 0, 7);
            }
        }

        // ── Shared: camera ──────────────────────────────────────────
        let px = self.objects[idx].x;
        let py = self.objects[idx].y;
        self.update_camera(px, py);
        self.camera_x = appr(self.camera_x, self.camera_target_x, 5.0);
        self.camera_y = appr(self.camera_y, self.camera_target_y, 5.0);

        // ── Shared: scarf update ────────────────────────────────────
        self.update_scarf(idx);
    }

    // ── State 0: Normal ─────────────────────────────────────────────

    fn player_state_normal(&mut self, idx: usize, on_ground: bool, p8: &mut dyn Pico8) {
        let input_x = self.input.input_x;

        // facing
        if input_x != 0 {
            self.objects[idx].facing = input_x;
        }

        // running
        let (target, accel) = if p8_abs(self.objects[idx].speed_x) > 2.0
            && input_x == sign(self.objects[idx].speed_x) as i32
        {
            (2.0_f32, 0.1_f32)
        } else if on_ground {
            (2.0, 0.8)
        } else if input_x != 0 {
            (2.0, 0.4)
        } else {
            (0.0, 0.2)
        };
        self.objects[idx].speed_x =
            appr(self.objects[idx].speed_x, input_x as f32 * target, accel);

        // gravity
        if !on_ground {
            let max_fall = if p8.btn(3) { 5.2 } else { 4.4 };
            if p8_abs(self.objects[idx].speed_y) < 0.2 && self.input.input_jump {
                self.objects[idx].speed_y =
                    p8_min(self.objects[idx].speed_y + 0.4, max_fall);
            } else {
                self.objects[idx].speed_y =
                    p8_min(self.objects[idx].speed_y + 0.8, max_fall);
            }
        }

        // variable jumping
        if self.objects[idx].t_var_jump > 0 {
            if self.input.input_jump || self.objects[idx].auto_var_jump {
                self.objects[idx].speed_y = self.objects[idx].var_jump_speed;
                self.objects[idx].t_var_jump -= 1;
            } else {
                self.objects[idx].t_var_jump = 0;
            }
        }

        // jumping
        if self.input.input_jump_pressed > 0 {
            if self.objects[idx].t_jump_grace > 0 {
                self.player_jump(idx, p8);
            } else if self.check_solid(idx, 2.0, 0.0) {
                self.player_wall_jump(idx, -1, p8);
            } else if self.check_solid(idx, -2.0, 0.0) {
                self.player_wall_jump(idx, 1, p8);
            } else if self.objects[idx].t_grapple_jump_grace > 0 {
                self.player_grapple_jump(idx, p8);
            }
        }

        // throw holding
        let hold_idx = self.objects[idx].holding;
        if hold_idx >= 0 && !self.input.input_grapple {
            let hi = hold_idx as usize;
            if hi < MAX_OBJECTS && self.objects[hi].active
                && !self.check_solid(hi, 0.0, -2.0)
            {
                self.objects[hi].y -= 2.0;
                let facing = self.objects[idx].facing;
                if p8.btn(3) {
                    self.player_release_holding(idx, 2.0 * facing as f32, 0.0, false, p8);
                } else {
                    self.player_release_holding(idx, 4.0 * facing as f32, -1.0, true, p8);
                }
            }
        }

        // throw grapple
        if self.have_grapple
            && self.objects[idx].holding < 0
            && self.objects[idx].t_grapple_cooldown <= 0
            && self.input.consume_grapple_press()
        {
            self.start_grapple(idx, p8);
        }
    }

    // ── State 1: Lift ───────────────────────────────────────────────

    fn player_state_lift(&mut self, idx: usize) {
        let grapple_hit = self.objects[idx].grapple_hit;
        if grapple_hit < 0 {
            self.objects[idx].state = 0;
            return;
        }
        let hi = grapple_hit as usize;
        if hi >= MAX_OBJECTS || !self.objects[hi].active {
            self.objects[idx].state = 0;
            return;
        }

        let target_x = self.objects[idx].x - 4.0;
        let target_y = self.objects[idx].y - 14.0;
        self.objects[hi].x = appr(self.objects[hi].x, target_x, 4.0);
        self.objects[hi].y = appr(self.objects[hi].y, target_y, 4.0);

        if self.objects[hi].x == target_x && self.objects[hi].y == target_y {
            self.objects[idx].state = 0;
            self.objects[idx].holding = grapple_hit;
        }
    }

    // ── State 2: Springboard bounce ─────────────────────────────────

    fn player_state_springboard(&mut self, idx: usize) {
        let sb_idx = self.objects[idx].springboard;
        if sb_idx < 0 {
            self.objects[idx].state = 0;
            return;
        }
        let si = sb_idx as usize;
        if si >= MAX_OBJECTS || !self.objects[si].active {
            self.objects[idx].state = 0;
            return;
        }

        // approach springboard center
        let at_x = appr(self.objects[idx].x, self.objects[si].x + 4.0, 0.5);
        let dx = at_x - self.objects[idx].x;
        self.move_x(idx, dx);

        let at_y = appr(self.objects[idx].y, self.objects[si].y + 4.0, 0.2);
        let dy = at_y - self.objects[idx].y;
        self.move_y(idx, dy);

        // compress springboard sprite
        if self.objects[si].spr == 11 && self.objects[idx].y >= self.objects[si].y + 2.0 {
            self.objects[si].spr = 12;
        } else if self.objects[idx].y == self.objects[si].y + 4.0 {
            // spring!
            self.player_spring(idx, si, self.objects[si].y + 4.0);
            self.objects[si].spr = 11;
        }
    }

    // ── State 10: Grapple throw ─────────────────────────────────────

    fn player_state_grapple_throw(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let gdir = self.objects[idx].grapple_dir;
        let px = self.objects[idx].x;

        // grapple movement: up to 6 pixels per frame, max 64 range
        let amount = p8_min(64.0 - p8_abs(self.objects[idx].grapple_x - px), 6.0) as i32;
        let mut grabbed = false;

        for _ in 0..amount.max(0) {
            let gx = self.objects[idx].grapple_x + gdir as f32;
            let gy = self.objects[idx].grapple_y;

            // check 3 rows: center, -1, +1
            let mut hit = self.grapple_check(idx, gx, gy);
            if hit == 0 {
                hit = self.grapple_check(idx, gx, gy - 1.0);
            }
            if hit == 0 {
                hit = self.grapple_check(idx, gx, gy + 1.0);
            }

            let mode = {
                let gh = self.objects[idx].grapple_hit;
                if gh >= 0 && (gh as usize) < MAX_OBJECTS {
                    self.objects[gh as usize].grapple_mode
                } else {
                    0
                }
            };

            if hit == 0 {
                self.objects[idx].grapple_x += gdir as f32 * 2.0;
            } else if hit == 1 {
                // hit something grappable
                if mode == 2 {
                    // centered grapple target
                    let gh = self.objects[idx].grapple_hit as usize;
                    self.objects[idx].grapple_x = self.objects[gh].x + 4.0;
                    self.objects[idx].grapple_y = self.objects[gh].y + 4.0;
                } else if mode == 3 {
                    // holdable
                    let gh = self.objects[idx].grapple_hit as usize;
                    self.objects[gh].held = true;
                    grabbed = true;
                }

                self.objects[idx].state = if mode == 3 { 12 } else { 11 };
                self.objects[idx].grapple_wave = 2.0;
                self.objects[idx].grapple_boost = false;
                self.objects[idx].freeze = 2;
                self.psfx(14, p8);
                break;
            }

            // fail: hit ice tile or max range
            if hit == 2
                || (hit == 0
                    && p8_abs(self.objects[idx].grapple_x - px) >= 64.0)
            {
                self.psfx(if hit == 2 { 7 } else { 14 }, p8);
                self.objects[idx].grapple_retract = true;
                self.objects[idx].freeze = 2;
                self.objects[idx].state = 0;
                break;
            }
        }

        // grapple wave animation
        self.objects[idx].grapple_wave =
            appr(self.objects[idx].grapple_wave, 1.0, 0.2);
        self.objects[idx].spr = 3;

        // release if player lets go or grapple is too far vertically
        if !grabbed
            && (!self.input.input_grapple
                || p8_abs(self.objects[idx].y - self.objects[idx].grapple_y) > 8.0)
        {
            self.objects[idx].state = 0;
            self.objects[idx].grapple_retract = true;
        }
    }

    // ── State 11: Grapple attached ──────────────────────────────────

    fn player_state_grapple_attached(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let gdir = self.objects[idx].grapple_dir;

        // start boost (first frame only)
        if !self.objects[idx].grapple_boost {
            self.objects[idx].grapple_boost = true;
            self.objects[idx].speed_x = gdir as f32 * 8.0;
        }

        // acceleration
        self.objects[idx].speed_x =
            appr(self.objects[idx].speed_x, gdir as f32 * 5.0, 0.25);
        self.objects[idx].speed_y =
            appr(self.objects[idx].speed_y, 0.0, 0.4);

        // y-correction: align to grapple height
        if self.objects[idx].speed_y == 0.0 {
            let gy = self.objects[idx].grapple_y;
            if self.objects[idx].y - 3.0 > gy {
                self.move_y(idx, -0.5);
            } else if self.objects[idx].y - 3.0 < gy {
                self.move_y(idx, 0.5);
            }
        }

        // wall pose
        if self.objects[idx].spr != 4 && self.check_solid(idx, gdir as f32, 0.0) {
            self.objects[idx].spr = 4;
            self.psfx(14, p8);
        }

        // jumps
        if self.input.consume_jump_press() {
            if self.check_solid(idx, gdir as f32 * 2.0, 0.0) {
                self.player_wall_jump(idx, -gdir, p8);
            } else {
                self.objects[idx].grapple_jump_grace_y = self.objects[idx].y;
                self.player_grapple_jump(idx, p8);
            }
        }

        // grapple wave
        self.objects[idx].grapple_wave =
            appr(self.objects[idx].grapple_wave, 0.0, 0.6);

        // release: button released or grapple target destroyed
        let gh = self.objects[idx].grapple_hit;
        let target_destroyed = gh >= 0
            && (gh as usize) < MAX_OBJECTS
            && self.objects[gh as usize].destroyed;
        if !self.input.input_grapple || target_destroyed {
            self.objects[idx].state = 0;
            self.objects[idx].t_grapple_jump_grace = 4;
            self.objects[idx].grapple_jump_grace_y = self.objects[idx].y;
            self.objects[idx].grapple_retract = true;
            self.objects[idx].facing *= -1;
            if p8_abs(self.objects[idx].speed_x) > 5.0 {
                self.objects[idx].speed_x =
                    sign(self.objects[idx].speed_x) * 5.0;
            } else if p8_abs(self.objects[idx].speed_x) <= 0.5 {
                self.objects[idx].speed_x = 0.0;
            }
        }

        // release if player passed grapple point
        let gx = self.objects[idx].grapple_x;
        if sign(self.objects[idx].x - gx) as i32 == gdir {
            self.objects[idx].state = 0;
            let gh = self.objects[idx].grapple_hit;
            if gh >= 0
                && (gh as usize) < MAX_OBJECTS
                && self.objects[gh as usize].grapple_mode == 2
            {
                self.objects[idx].t_grapple_jump_grace = 4;
                self.objects[idx].grapple_jump_grace_y = self.objects[idx].y;
            }
            if p8_abs(self.objects[idx].speed_x) > 5.0 {
                self.objects[idx].speed_x =
                    sign(self.objects[idx].speed_x) * 5.0;
            }
        }
    }

    // ── State 12: Grapple pull ──────────────────────────────────────

    fn player_state_grapple_pull(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let gdir = self.objects[idx].grapple_dir;
        let gh = self.objects[idx].grapple_hit;
        if gh < 0 || (gh as usize) >= MAX_OBJECTS || !self.objects[gh as usize].active {
            self.objects[idx].state = 0;
            self.objects[idx].grapple_retract = true;
            return;
        }
        let hi = gh as usize;

        // pull object toward player
        let pull_dx = -gdir as f32 * 6.0;
        // use move_x with pull collision (corner_correct, 4 px, no hazard check)
        let pull_collided = self.move_x_pull(hi, pull_dx, gdir);

        if pull_collided {
            // hit a wall — release
            self.objects[idx].state = 0;
            self.objects[idx].grapple_retract = true;
            self.objects[hi].held = false;
            self.objects[hi].speed_x = -gdir as f32;
            return;
        } else {
            self.objects[idx].grapple_x =
                appr(self.objects[idx].grapple_x, self.objects[idx].x, 6.0);
        }

        // y-correct
        let target_y = self.objects[idx].y - 7.0;
        if self.objects[hi].y != target_y {
            let sy = sign(self.objects[idx].y - self.objects[hi].y - 7.0) * 0.5;
            self.move_y(hi, sy);
        }

        // grapple wave
        self.objects[idx].grapple_wave =
            appr(self.objects[idx].grapple_wave, 0.0, 0.6);

        // hold — object reached player
        if self.overlaps(idx, hi, 0.0, 0.0) {
            self.objects[idx].state = 1;
            self.psfx(7, p8);
        }

        // release conditions
        let obj_x = self.objects[hi].x;
        let py = self.objects[idx].y;
        let obj_y = self.objects[hi].y;
        if !self.input.input_grapple
            || p8_abs(obj_y - py + 7.0) > 8.0
            || sign(obj_x + 4.0 - self.objects[idx].x) as i32 == -gdir
        {
            self.objects[idx].state = 0;
            self.objects[idx].grapple_retract = true;
            self.player_release_holding_obj(idx, hi, -gdir as f32 * 5.0, 0.0, true, p8);
        }
    }

    // ── State 50: Grapple pickup ────────────────────────────────────

    fn player_state_grapple_pickup(&mut self, idx: usize, on_ground: bool, p8: &mut dyn Pico8) {
        self.objects[idx].speed_y = p8_min(self.objects[idx].speed_y + 0.8, 4.5);
        self.objects[idx].speed_x = appr(self.objects[idx].speed_x, 0.0, 0.2);

        if on_ground {
            let t = self.objects[idx].t_grapple_pickup;
            if t == 0 {
                p8.music(39, 0, 7);
            }
            if t == 61 {
                p8.music(-1, 0, 0);
            }
            if t == 70 {
                p8.music(22, 0, 7);
            }
            if t > 80 {
                self.objects[idx].state = 0;
            }
            self.objects[idx].t_grapple_pickup += 1;
        }
    }

    // ── States 99/100: Dead / Finished ──────────────────────────────

    fn player_state_dead_or_finished(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let state = self.objects[idx].state;

        if state == 100 {
            self.objects[idx].x += 1.0;
            if self.objects[idx].wipe_timer == 5 && self.level_index > 1 {
                self.psfx(17, p8);
            }
        }

        self.objects[idx].wipe_timer += 1;
        if self.objects[idx].wipe_timer > 20 {
            if state == 99 {
                self.restart_level(p8);
            } else {
                self.next_level(p8);
            }
        }
    }

    // ── Helper: start grapple ───────────────────────────────────────

    fn start_grapple(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let input_x = self.input.input_x;
        self.objects[idx].state = 10;
        self.objects[idx].speed_x = 0.0;
        self.objects[idx].speed_y = 0.0;
        self.objects[idx].remainder_x = 0.0;
        self.objects[idx].remainder_y = 0.0;
        self.objects[idx].grapple_x = self.objects[idx].x;
        self.objects[idx].grapple_y = self.objects[idx].y - 3.0;
        self.objects[idx].grapple_wave = 0.0;
        self.objects[idx].grapple_retract = false;
        self.objects[idx].t_grapple_cooldown = 6;
        self.objects[idx].t_var_jump = 0;

        if input_x != 0 {
            self.objects[idx].grapple_dir = input_x;
        } else {
            self.objects[idx].grapple_dir = self.objects[idx].facing;
        }
        self.objects[idx].facing = self.objects[idx].grapple_dir;
        self.psfx(8, p8);
    }

    // ── Helper: grapple check ───────────────────────────────────────
    // Returns 0=nothing, 1=hit, 2=fail (ice tile)

    fn grapple_check(&mut self, idx: usize, gx: f32, gy: f32) -> i32 {
        let tx = p8_flr_i(gx / 8.0);
        let ty = self.tile_y(gy);
        let tile = self.tile_at(tx, ty);

        if data::fget(tile, 1) {
            // solid tile
            self.objects[idx].grapple_hit = -1;
            return if data::fget(tile, 2) { 2 } else { 1 };
        }

        // check grapple-mode objects
        for k in 0..MAX_OBJECTS {
            if k == idx || !self.objects[k].active || self.objects[k].grapple_mode == 0 {
                continue;
            }
            if self.contains(k, gx, gy) {
                self.objects[idx].grapple_hit = k as i16;
                return 1;
            }
        }

        0
    }

    // ── Helper: jump ────────────────────────────────────────────────

    fn player_jump(&mut self, idx: usize, p8: &mut dyn Pico8) {
        self.input.consume_jump_press();
        self.objects[idx].state = 0;
        self.objects[idx].speed_y = -4.0;
        self.objects[idx].var_jump_speed = -4.0;
        let input_x = self.input.input_x;
        self.objects[idx].speed_x += input_x as f32 * 0.2;
        self.objects[idx].t_var_jump = 4;
        self.objects[idx].t_jump_grace = 0;
        self.objects[idx].auto_var_jump = false;
        let dy = self.objects[idx].jump_grace_y - self.objects[idx].y;
        self.move_y_player(idx, dy);
        self.psfx(7, p8);
    }

    // ── Helper: wall jump ───────────────────────────────────────────

    fn player_wall_jump(&mut self, idx: usize, dir: i32, p8: &mut dyn Pico8) {
        self.input.consume_jump_press();
        self.objects[idx].state = 0;
        self.objects[idx].speed_y = -3.0;
        self.objects[idx].var_jump_speed = -3.0;
        self.objects[idx].speed_x = 3.0 * dir as f32;
        self.objects[idx].t_var_jump = 4;
        self.objects[idx].auto_var_jump = false;
        self.objects[idx].facing = dir;
        self.move_x(idx, -dir as f32 * 3.0);
        self.psfx(7, p8);
    }

    // ── Helper: grapple jump ────────────────────────────────────────

    fn player_grapple_jump(&mut self, idx: usize, p8: &mut dyn Pico8) {
        self.input.consume_jump_press();
        self.psfx(17, p8);
        self.objects[idx].state = 0;
        self.objects[idx].t_grapple_jump_grace = 0;
        self.objects[idx].speed_y = -3.0;
        self.objects[idx].var_jump_speed = -3.0;
        self.objects[idx].t_var_jump = 4;
        self.objects[idx].auto_var_jump = false;
        self.objects[idx].grapple_retract = true;
        if p8_abs(self.objects[idx].speed_x) > 4.0 {
            self.objects[idx].speed_x =
                sign(self.objects[idx].speed_x) * 4.0;
        }
        let dy = self.objects[idx].grapple_jump_grace_y - self.objects[idx].y;
        self.move_y(idx, dy);
    }

    // ── Helper: bounce (off snowball) ───────────────────────────────

    #[allow(dead_code)]
    fn player_bounce(&mut self, idx: usize, obj_x: f32, obj_y: f32) {
        self.objects[idx].state = 0;
        self.objects[idx].speed_y = -4.0;
        self.objects[idx].var_jump_speed = -4.0;
        self.objects[idx].t_var_jump = 4;
        self.objects[idx].t_jump_grace = 0;
        self.objects[idx].auto_var_jump = true;
        self.objects[idx].speed_x +=
            sign(self.objects[idx].x - obj_x) * 0.5;
        let dy = obj_y - self.objects[idx].y;
        self.move_y_player(idx, dy);
    }

    // ── Helper: spring (from springboard) ───────────────────────────

    fn player_spring(&mut self, idx: usize, sb_idx: usize, _y: f32) {
        self.input.consume_jump_press();
        self.objects[idx].state = 0;
        self.objects[idx].speed_y = -5.0;
        self.objects[idx].var_jump_speed = -5.0;
        self.objects[idx].t_var_jump = 6;
        self.objects[idx].t_jump_grace = 0;
        self.objects[idx].remainder_y = 0.0;
        self.objects[idx].auto_var_jump = false;
        self.objects[sb_idx].sb_player = -1;

        // break crumble blocks under springboard
        for k in 0..MAX_OBJECTS {
            if self.objects[k].active
                && self.objects[k].obj_type == ObjType::Crumble
                && !self.objects[k].destroyed
                && !self.objects[k].breaking
                && self.overlaps(sb_idx, k, 0.0, 4.0)
            {
                self.objects[k].breaking = true;
            }
        }
    }

    // ── Helper: bounce check ────────────────────────────────────────

    #[allow(dead_code)]
    fn bounce_check(&self, player_idx: usize, obj_idx: usize) -> bool {
        self.objects[player_idx].speed_y >= 0.0
            && self.objects[player_idx].y - self.objects[player_idx].speed_y
                < self.objects[obj_idx].y + self.objects[obj_idx].speed_y + 4.0
    }

    // ── Kill ────────────────────────────────────────────────────────

    pub(crate) fn kill_player(&mut self, idx: usize, p8: &mut dyn Pico8) {
        if self.objects[idx].state == 99 {
            return;
        }
        self.objects[idx].state = 99;
        self.objects[idx].wipe_timer = 0;
        self.freeze_time = 2;
        self.shake = 5;
        self.death_count += 1;
        self.psfx(14, p8);
    }

    // ── Helper: release holding ─────────────────────────────────────

    fn player_release_holding(
        &mut self,
        idx: usize,
        speed_x: f32,
        speed_y: f32,
        thrown: bool,
        p8: &mut dyn Pico8,
    ) {
        let hold_idx = self.objects[idx].holding;
        if hold_idx < 0 {
            return;
        }
        let hi = hold_idx as usize;
        self.player_release_holding_obj(idx, hi, speed_x, speed_y, thrown, p8);
    }

    fn player_release_holding_obj(
        &mut self,
        idx: usize,
        hi: usize,
        speed_x: f32,
        speed_y: f32,
        _thrown: bool,
        p8: &mut dyn Pico8,
    ) {
        if hi < MAX_OBJECTS && self.objects[hi].active {
            self.objects[hi].held = false;
            self.objects[hi].speed_x = speed_x;
            self.objects[hi].speed_y = speed_y;
        }
        self.psfx(7, p8);
        self.objects[idx].holding = -1;
    }

    // ── Move X with pull collision ──────────────────────────────────

    fn move_x_pull(&mut self, idx: usize, dx: f32, _gdir: i32) -> bool {
        self.objects[idx].remainder_x += dx;
        let mx = p8_flr_i(self.objects[idx].remainder_x + 0.5);
        self.objects[idx].remainder_x -= mx as f32;

        let mxs = if mx > 0 { 1 } else { -1 };
        let mut remaining = mx;
        while remaining != 0 {
            if self.check_solid(idx, mxs as f32, 0.0) {
                let dir = sign(mxs as f32) as i32;
                let corrected = self.corner_correct(idx, dir, 0, 4, 0);
                if !corrected {
                    self.objects[idx].remainder_x = 0.0;
                    self.objects[idx].speed_x = 0.0;
                    return true;
                }
                return false;
            }
            self.objects[idx].x += mxs as f32;
            remaining -= mxs;
        }
        false
    }

    // ── Object interactions ─────────────────────────────────────────

    fn player_object_interactions(
        &mut self,
        idx: usize,
        _on_ground: bool,
        p8: &mut dyn Pico8,
    ) {
        let state = self.objects[idx].state;

        for k in 0..MAX_OBJECTS {
            if k == idx || !self.objects[k].active || self.objects[k].destroyed {
                continue;
            }
            let ot = self.objects[k].obj_type;

            if ot == ObjType::GrapplePickup && self.overlaps(idx, k, 0.0, 0.0) {
                // grapple pickup
                self.objects[k].destroyed = true;
                self.have_grapple = true;
                self.psfx(7, p8);
                self.objects[idx].state = 50;
            } else if ot == ObjType::Bridge && !self.objects[k].falling
                && self.overlaps(idx, k, 0.0, 0.0)
            {
                // falling bridge tile
                self.objects[k].falling = true;
                self.objects[idx].freeze = 1;
                self.shake = 2;
                self.psfx(8, p8);
            } else if ot == ObjType::Snowball && !self.objects[k].held {
                // snowball
                if self.bounce_check(idx, k) && self.overlaps(idx, k, 0.0, 0.0) {
                    let ox = self.objects[k].x + 4.0;
                    let oy = self.objects[k].y;
                    self.player_bounce(idx, ox, oy);
                    self.psfx(17, p8);
                    self.objects[k].freeze = 1;
                    self.objects[k].speed_y = -1.0;
                    self.objects[k].hp -= 1;
                    if self.objects[k].hp <= 0 {
                        self.objects[k].destroyed = true;
                    }
                } else if self.objects[k].speed_x != 0.0
                    && self.objects[k].thrown_timer <= 0
                    && self.overlaps(idx, k, 0.0, 0.0)
                {
                    self.kill_player(idx, p8);
                    return;
                }
            } else if ot == ObjType::Springboard
                && state != 2
                && !self.objects[k].held
                && self.overlaps(idx, k, 0.0, 0.0)
                && self.bounce_check(idx, k)
            {
                // springboard
                self.objects[idx].state = 2;
                self.objects[idx].speed_x = 0.0;
                self.objects[idx].speed_y = 0.0;
                self.objects[idx].t_jump_grace = 0;
                self.objects[idx].springboard = k as i16;
                self.objects[idx].remainder_y = 0.0;
                self.objects[k].sb_player = idx as i16;
                let dy = self.objects[k].y + 4.0 - self.objects[idx].y;
                self.move_y(idx, dy);
            } else if ot == ObjType::Berry && self.overlaps(idx, k, 0.0, 0.0) {
                // berry collection
                if !self.objects[k].collected {
                    self.objects[k].collected = true;
                    self.objects[k].timer = 0;
                    self.berry_count += 1;
                    let berry_id = self.objects[k].id;
                    self.mark_collected(berry_id);
                    self.psfx(14, p8);
                }
            } else if ot == ObjType::Crumble && !self.objects[k].breaking {
                // crumble
                if state == 0 && self.overlaps(idx, k, 0.0, 1.0) {
                    self.objects[k].breaking = true;
                    self.psfx(8, p8);
                } else if state == 11 {
                    let gdir = self.objects[idx].grapple_dir;
                    if self.overlaps(idx, k, gdir as f32, 0.0)
                        || self.overlaps(idx, k, gdir as f32, 3.0)
                        || self.overlaps(idx, k, gdir as f32, -2.0)
                    {
                        self.objects[k].breaking = true;
                        self.psfx(8, p8);
                    }
                }
            } else if ot == ObjType::Checkpoint
                && self.level_checkpoint != self.objects[k].id
                && self.overlaps(idx, k, 0.0, 0.0)
            {
                self.level_checkpoint = self.objects[k].id;
                self.psfx(8, p8);
            }
        }
    }

    // ── Draw ────────────────────────────────────────────────────────

    pub(crate) fn player_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];

        // death FX
        if o.state == 99 {
            let e = o.wipe_timer as f32 / 10.0;
            let dx = clamp(o.x, self.camera_x, self.camera_x + 128.0);
            let dy = clamp(o.y - 4.0, self.camera_y, self.camera_y + 128.0);
            if e <= 1.0 {
                for i in 0..8 {
                    let angle = i as f32 / 8.0;
                    let cx = (dx + p8_cos(angle) * 32.0 * e) as i32;
                    let cy = (dy + p8_sin(angle) * 32.0 * e) as i32;
                    let r = ((1.0 - e) * 8.0) as i32;
                    p8.circfill(cx, cy, r, 10);
                }
            }
            return;
        }

        // scarf
        self.draw_scarf(idx, p8);

        // grapple line (states 10-12)
        if o.state >= 10 && o.state <= 12 {
            self.draw_sine_h(
                o.x,
                o.grapple_x,
                o.y - 3.0,
                7,
                2.0 * o.grapple_wave,
                6.0,
                0.08,
                6.0,
                p8,
            );
        }

        // retracting grapple
        if o.grapple_retract {
            p8.line(
                o.x as i32,
                (o.y - 2.0) as i32,
                o.grapple_x as i32,
                (o.grapple_y + 1.0) as i32,
                1,
            );
            p8.line(
                o.x as i32,
                (o.y - 3.0) as i32,
                o.grapple_x as i32,
                o.grapple_y as i32,
                7,
            );
        }

        // player sprite — Lua: spr(self.spr, self.x - 4, self.y - 8, 1, 1, self.facing ~= 1)
        let flip = o.facing != 1;
        p8.spr(o.spr, o.x as i32 - 4, o.y as i32 - 8, 1, 1, flip, false);

        // grapple pickup animation (state 50)
        if o.state == 50 && o.t_grapple_pickup > 0 {
            p8.spr(20, o.x as i32 - 4, o.y as i32 - 18, 1, 1, false, false);
            let time = self.time();
            for i in 0..16 {
                let angle = time * 4.0 + i as f32 / 16.0;
                let s = p8_sin(angle);
                let c = p8_cos(angle);
                let ty = o.y - 14.0;
                p8.line(
                    (o.x + s * 16.0) as i32,
                    (ty + c * 16.0) as i32,
                    (o.x + s * 40.0) as i32,
                    (ty + c * 40.0) as i32,
                    7,
                );
            }
        }
    }

    // ── Scarf ───────────────────────────────────────────────────────

    fn update_scarf(&mut self, idx: usize) {
        let o = &self.objects[idx];
        let facing = o.facing as f32;
        let mut last_x = o.x - facing;
        let mut last_y = o.y - 3.0;
        let time = self.time();

        for i in 0..SCARF_LEN {
            let mut sx = self.objects[idx].scarf[i].x;
            let mut sy = self.objects[idx].scarf[i].y;

            // approach last pos with offset
            sx += (last_x - sx - facing) / 1.5;
            sy += ((last_y - sy)
                + p8_sin((i + 1) as f32 * 0.25 + time) * (i + 1) as f32 * 0.25)
                / 2.0;

            // clamp distance
            let dx = sx - last_x;
            let dy = sy - last_y;
            let dist = sqrtf(dx * dx + dy * dy);
            if dist > 1.5 {
                let nx = dx / dist;
                let ny = dy / dist;
                sx = last_x + nx * 1.5;
                sy = last_y + ny * 1.5;
            }

            self.objects[idx].scarf[i].x = sx;
            self.objects[idx].scarf[i].y = sy;
            last_x = sx;
            last_y = sy;
        }
    }

    fn draw_scarf(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        let facing = o.facing as f32;
        let mut last_x = o.x - facing;
        let mut last_y = o.y - 3.0;

        for i in 0..SCARF_LEN {
            let sx = o.scarf[i].x;
            let sy = o.scarf[i].y;
            // fill dot + midpoint dot
            p8.pset(sx as i32, sy as i32, 10);
            let mx = ((sx + last_x) / 2.0) as i32;
            let my = ((sy + last_y) / 2.0) as i32;
            p8.pset(mx, my, 10);
            last_x = sx;
            last_y = sy;
        }
    }

    // ── Grapple line rendering ──────────────────────────────────────

    #[allow(clippy::too_many_arguments)]
    fn draw_sine_h(
        &self,
        x0: f32,
        x1: f32,
        y: f32,
        col: i32,
        amplitude: f32,
        time_freq: f32,
        x_freq: f32,
        fade_x_dist: f32,
        p8: &mut dyn Pico8,
    ) {
        let ix0 = x0 as i32;
        let ix1 = x1 as i32;
        let iy = y as i32;
        p8.pset(ix0, iy, col);
        p8.pset(ix1, iy, col);

        let x_sign = sign(x1 - x0);
        let x_max = p8_abs(x1 - x0) - 1.0;
        if x_max <= 0.0 {
            return;
        }
        let time = self.time();
        let mut last_y = y;

        let imax = x_max as i32;
        for i in 1..=imax {
            let fi = i as f32;
            let fade = if fi <= fade_x_dist {
                fi / (fade_x_dist + 1.0)
            } else if fi > x_max - fade_x_dist + 1.0 {
                (x_max + 1.0 - fi) / (fade_x_dist + 1.0)
            } else {
                1.0
            };

            let ax = x0 + fi * x_sign;
            let ay = y + p8_sin(time * time_freq + fi * x_freq) * amplitude * fade;
            p8.pset(ax as i32, ay as i32 + 1, 1);
            p8.pset(ax as i32, ay as i32, col);

            // fill vertical gaps
            let mut fill_y = ay;
            while p8_abs(fill_y - last_y) > 1.0 {
                fill_y -= sign(ay - last_y);
                p8.pset(ax as i32 - x_sign as i32, fill_y as i32 + 1, 1);
                p8.pset(ax as i32 - x_sign as i32, fill_y as i32, col);
            }
            last_y = ay;
        }
    }
}
