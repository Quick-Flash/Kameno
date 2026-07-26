/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Core game logic — update loop, draw loop, object lifecycle, tile
//! queries, and camera. Direct port of `main.lua` + `gamestate.lua`.

use super::*;

// ── Object lifecycle ────────────────────────────────────────────────────

impl Celeste2Game {
    /// Allocate and initialize a new object at `(x, y)`.
    /// Returns the index, or `None` if the pool is full.
    pub(crate) fn create_object(
        &mut self,
        obj_type: ObjType,
        x: f32,
        y: f32,
        p8: &mut dyn Pico8,
    ) -> Option<usize> {
        let slot = self.objects.iter().position(|o| !o.active)?;
        let id = self.obj_id(p8_flr_i(x / 8.0), p8_flr_i(y / 8.0));
        self.objects[slot] = Object::const_default();
        let o = &mut self.objects[slot];
        o.active = true;
        o.obj_type = obj_type;
        o.x = x;
        o.y = y;
        o.spr = obj_type.default_spr() as i8;
        o.grapple_mode = obj_type.default_grapple_mode();
        o.solid = obj_type.is_solid();
        o.id = id as i16;
        self.obj_init(slot, p8);
        Some(slot)
    }

    /// Destroy an object by marking it inactive.
    #[allow(dead_code)]
    pub(crate) fn destroy_object(&mut self, idx: usize) {
        if idx < MAX_OBJECTS {
            self.objects[idx].active = false;
        }
    }

    // ── Collision helpers ────────────────────────────────────────────

    /// Check if an object at `(ox, oy)` offset collides with solid tiles
    /// or solid objects.
    pub(crate) fn check_solid(&self, idx: usize, ox: f32, oy: f32) -> bool {
        let o = &self.objects[idx];
        let hx = ox + o.x + o.hitbox.x as f32;
        let hy = oy + o.y + o.hitbox.y as f32;
        let hw = o.hitbox.w;
        let hh = o.hitbox.h;

        // check tiles
        if self.level().is_some() {
            let x0 = p8_flr_i(hx / 8.0);
            let x1 = p8_flr_i((hx + hw as f32 - 1.0) / 8.0);
            let y0 = self.tile_y(hy);
            let y1 = self.tile_y(hy + hh as f32 - 1.0);
            for i in x0..=x1 {
                for j in y0..=y1 {
                    if data::fget(self.tile_at(i, j), 1) {
                        return true;
                    }
                }
            }

            // check solid objects
            for k in 0..MAX_OBJECTS {
                let other = &self.objects[k];
                if other.active
                    && other.solid
                    && !other.destroyed
                    && k != idx
                    && self.overlaps(idx, k, ox, oy)
                {
                    return true;
                }
            }
        }
        false
    }

    /// Test if two objects' hitboxes overlap with offset `(ox, oy)` on `a`.
    pub(crate) fn overlaps(&self, a: usize, b: usize, ox: f32, oy: f32) -> bool {
        if a == b {
            return false;
        }
        let oa = &self.objects[a];
        let ob = &self.objects[b];
        ox + oa.x + (oa.hitbox.x as f32) + (oa.hitbox.w as f32) > ob.x + (ob.hitbox.x as f32)
            && oy + oa.y + (oa.hitbox.y as f32) + (oa.hitbox.h as f32) > ob.y + (ob.hitbox.y as f32)
            && ox + oa.x + (oa.hitbox.x as f32) < ob.x + (ob.hitbox.x as f32) + (ob.hitbox.w as f32)
            && oy + oa.y + (oa.hitbox.y as f32) < ob.y + (ob.hitbox.y as f32) + (ob.hitbox.h as f32)
    }

    /// Test if a point `(px, py)` is inside an object's hitbox.
    #[allow(dead_code)]
    pub(crate) fn contains(&self, idx: usize, px: f32, py: f32) -> bool {
        let o = &self.objects[idx];
        px >= o.x + o.hitbox.x as f32
            && px < o.x + o.hitbox.x as f32 + o.hitbox.w as f32
            && py >= o.y + o.hitbox.y as f32
            && py < o.y + o.hitbox.y as f32 + o.hitbox.h as f32
    }

    // ── Movement ────────────────────────────────────────────────────

    /// Move an object along X with subpixel remainder and collision.
    /// Returns `true` if a collision occurred.
    pub(crate) fn move_x(&mut self, idx: usize, dx: f32) -> bool {
        self.objects[idx].remainder_x += dx;
        let mx = p8_flr_i(self.objects[idx].remainder_x + 0.5);
        self.objects[idx].remainder_x -= mx as f32;

        let mxs = if mx > 0 { 1 } else { -1 };
        let mut remaining = mx;
        while remaining != 0 {
            if self.check_solid(idx, mxs as f32, 0.0) {
                self.objects[idx].remainder_x = 0.0;
                self.objects[idx].speed_x = 0.0;
                return true;
            }
            self.objects[idx].x += mxs as f32;
            remaining -= mxs;
        }
        false
    }

    /// Move an object along Y with subpixel remainder and collision.
    /// Returns `true` if a collision occurred.
    pub(crate) fn move_y(&mut self, idx: usize, dy: f32) -> bool {
        self.objects[idx].remainder_y += dy;
        let my = p8_flr_i(self.objects[idx].remainder_y + 0.5);
        self.objects[idx].remainder_y -= my as f32;

        let mys = if my > 0 { 1 } else { -1 };
        let mut remaining = my;
        while remaining != 0 {
            if self.check_solid(idx, 0.0, mys as f32) {
                self.objects[idx].remainder_y = 0.0;
                self.objects[idx].speed_y = 0.0;
                return true;
            }
            self.objects[idx].y += mys as f32;
            remaining -= mys;
        }
        false
    }

    /// Corner correction — nudge perpendicular when blocked.
    /// Port of `object.corner_correct` from `object.lua`.
    #[allow(dead_code)]
    pub(crate) fn corner_correct(
        &mut self,
        idx: usize,
        dir_x: i32,
        dir_y: i32,
        side_dist: i32,
        only_sign: i32,
    ) -> bool {
        self.corner_correct_inner(idx, dir_x, dir_y, side_dist, only_sign, false)
    }

    /// Corner correction that also checks the corrected position is hazard-free.
    /// Used by the player to avoid being nudged into spikes.
    pub(crate) fn corner_correct_with_hazard(
        &mut self,
        idx: usize,
        dir_x: i32,
        dir_y: i32,
        side_dist: i32,
        only_sign: i32,
    ) -> bool {
        self.corner_correct_inner(idx, dir_x, dir_y, side_dist, only_sign, true)
    }

    fn corner_correct_inner(
        &mut self,
        idx: usize,
        dir_x: i32,
        dir_y: i32,
        side_dist: i32,
        only_sign: i32,
        check_hazards: bool,
    ) -> bool {
        let vert = dir_y != 0;
        for i in 1..=side_dist {
            for &s in &[1, -1] {
                if s == -only_sign {
                    continue;
                }
                let sx = if vert { i * s } else { dir_x };
                let sy = if vert { dir_y } else { i * s };
                if !self.check_solid(idx, sx as f32, sy as f32)
                    && (!check_hazards || !self.check_hazards_at(idx, sx as f32, sy as f32))
                {
                    self.objects[idx].x += sx as f32;
                    self.objects[idx].y += sy as f32;
                    return true;
                }
            }
        }
        false
    }

    /// Check if the player at offset `(ox, oy)` overlaps any hazard object,
    /// respecting directional hazard rules.
    pub(crate) fn check_hazards_at(&self, idx: usize, ox: f32, oy: f32) -> bool {
        for k in 0..MAX_OBJECTS {
            if k == idx || !self.objects[k].active || self.objects[k].hazard == 0 {
                continue;
            }
            if !self.overlaps(idx, k, ox, oy) {
                continue;
            }
            let hazard = self.objects[k].hazard;
            let hit = match hazard {
                2 => self.objects[idx].speed_y >= 0.0,
                3 => self.objects[idx].speed_y <= 0.0,
                4 => self.objects[idx].speed_x <= 0.0,
                5 => self.objects[idx].speed_x >= 0.0,
                _ => true,
            };
            if hit {
                return true;
            }
        }
        false
    }

    /// Move player along X with corner correction on collision.
    /// Port of player.on_collide_x.
    pub(crate) fn move_x_player(&mut self, idx: usize, dx: f32) -> bool {
        self.objects[idx].remainder_x += dx;
        let mx = p8_flr_i(self.objects[idx].remainder_x + 0.5);
        self.objects[idx].remainder_x -= mx as f32;

        let mxs = if mx > 0 { 1 } else { -1 };
        let mut remaining = mx;
        while remaining != 0 {
            if self.check_solid(idx, mxs as f32, 0.0) {
                let state = self.player.state;
                let corrected = if state == 0 {
                    let input_x = self.input.input_x;
                    sign(mxs as f32) as i32 == input_x
                        && self.corner_correct_with_hazard(idx, input_x, 0, 2, -1)
                } else if state == 11 {
                    let gd = self.player.grapple_dir;
                    self.corner_correct_with_hazard(idx, gd, 0, 4, 0)
                } else {
                    false
                };
                if !corrected {
                    self.objects[idx].remainder_x = 0.0;
                    self.objects[idx].speed_x = 0.0;
                }
                return true;
            }
            self.objects[idx].x += mxs as f32;
            remaining -= mxs;
        }
        false
    }

    /// Move player along Y with corner correction on ceiling collision.
    /// Port of player.on_collide_y.
    pub(crate) fn move_y_player(&mut self, idx: usize, dy: f32) -> bool {
        self.objects[idx].remainder_y += dy;
        let my = p8_flr_i(self.objects[idx].remainder_y + 0.5);
        self.objects[idx].remainder_y -= my as f32;

        let mys = if my > 0 { 1 } else { -1 };
        let mut remaining = my;
        while remaining != 0 {
            if self.check_solid(idx, 0.0, mys as f32) {
                let corrected = if mys < 0 {
                    let input_x = self.input.input_x;
                    self.corner_correct_with_hazard(idx, 0, -1, 2, input_x)
                } else {
                    false
                };
                if !corrected {
                    self.player.t_var_jump = 0;
                    self.objects[idx].remainder_y = 0.0;
                    self.objects[idx].speed_y = 0.0;
                }
                return true;
            }
            self.objects[idx].y += mys as f32;
            remaining -= mys;
        }
        false
    }

    // ── Game lifecycle ──────────────────────────────────────────────

    /// Initialize game state — port of `game_start()`.
    pub(crate) fn game_start(&mut self, p8: &mut dyn Pico8) {
        // reset particles
        for i in 0..MAX_SNOW {
            self.snow[i] = Snow {
                x: p8_rnd(&mut self.rng, 132.0),
                y: p8_rnd(&mut self.rng, 132.0),
            };
        }
        for i in 0..MAX_CLOUDS {
            self.clouds[i] = Cloud {
                x: p8_rnd(&mut self.rng, 132.0),
                y: p8_rnd(&mut self.rng, 132.0),
                s: 16.0 + p8_rnd(&mut self.rng, 32.0),
            };
        }

        self.freeze_time = 0;
        self.frames = 0;
        self.seconds = 0;
        self.minutes = 0;
        self.shake = 0;
        self.sfx_timer = 0;
        self.berry_count = 0;
        self.death_count = 0;
        self.collected = [-1; MAX_BERRIES];
        self.collected_count = 0;
        self.camera_x = 0.0;
        self.camera_y = 0.0;
        self.show_score = 0;
        self.titlescreen_flash = -100;

        if self.level_index == 0 {
            self.current_music = 38;
            p8.music(38, 0, 7);
        } else {
            self.goto_level(self.level_index, p8);
        }
    }

    /// Load a level — port of `goto_level()`.
    pub(crate) fn goto_level(&mut self, index: i32, p8: &mut dyn Pico8) {
        self.level_index = index;
        self.level_checkpoint = -1;

        if let Some(lev) = self.level() {
            if lev.title.is_some() {
                self.level_intro = 60;
            }

            // Load tile data from embedded static data
            let map_data = data::level_map(index);
            let len = map_data.len().min(data::MAX_MAP_SIZE);
            self.level_map[..len].copy_from_slice(&map_data[..len]);
            self.level_map_len = len;

            // start music
            if self.current_music != lev.music {
                self.current_music = lev.music;
                p8.music(lev.music, 0, 7);
            }
        }

        self.restart_level(p8);
    }

    /// Restart the current level — port of `restart_level()`.
    pub(crate) fn restart_level(&mut self, p8: &mut dyn Pico8) {
        self.camera_x = 0.0;
        self.camera_y = 0.0;
        self.camera_target_x = 0.0;
        self.camera_target_y = 0.0;
        self.infade = 0;
        self.have_grapple = self.level_index > 2;
        self.sfx_timer = 0;

        // clear all objects
        for o in &mut self.objects {
            *o = Object::const_default();
        }

        // spawn objects from tile map
        if let Some(lev) = self.level() {
            let w = lev.width;
            let h = lev.height;
            for j in 0..h {
                for i in 0..w {
                    let tile = self.tile_at(i, j);
                    if let Some(obj_type) = ObjType::from_tile(tile) {
                        let berry_id = self.obj_id(i, j);
                        // skip collected berries
                        if self.is_collected(berry_id) {
                            continue;
                        }
                        // skip player spawn if checkpoint is set (checkpoint handles it)
                        if obj_type == ObjType::Player && self.level_checkpoint >= 0 {
                            continue;
                        }
                        self.create_object(obj_type, (i * 8) as f32, (j * 8) as f32, p8);
                    }
                }
            }
        }
    }

    /// Advance to the next level.
    pub(crate) fn next_level(&mut self, p8: &mut dyn Pico8) {
        self.level_index += 1;
        self.goto_level(self.level_index, p8);
    }

    // ── Update ──────────────────────────────────────────────────────

    /// One frame of game logic — port of `_update()`.
    pub(crate) fn update(&mut self, p8: &mut dyn Pico8) {
        // title screen
        if self.level_index == 0 {
            if self.titlescreen_flash != -100 {
                self.titlescreen_flash -= 1;
                if self.titlescreen_flash < -30 {
                    self.goto_level(1, p8);
                }
            } else if p8.btn(4) || p8.btn(5) {
                self.titlescreen_flash = 50;
                p8.sfx(22);
            }
            return;
        }

        // level intro card
        if self.level_intro > 0 {
            self.level_intro -= 1;
            if self.level_intro == 0 {
                self.psfx(17, p8);
            }
            return;
        }

        // timers
        self.sfx_timer = (self.sfx_timer - 1).max(0);
        self.shake = (self.shake - 1).max(0);
        self.infade = (self.infade + 1).min(60);
        if self.level_index != 8 {
            self.frames += 1;
        }
        if self.frames == 30 {
            self.seconds += 1;
            self.frames = 0;
        }
        if self.seconds == 60 {
            self.minutes += 1;
            self.seconds = 0;
        }

        self.input.update(p8);

        // freeze
        if self.freeze_time > 0 {
            self.freeze_time -= 1;
            return;
        }

        // update objects
        for idx in 0..MAX_OBJECTS {
            if !self.objects[idx].active {
                continue;
            }
            if self.objects[idx].freeze > 0 {
                self.objects[idx].freeze -= 1;
                continue;
            }
            self.obj_update(idx, p8);
        }

        // remove destroyed objects
        for idx in 0..MAX_OBJECTS {
            if self.objects[idx].active && self.objects[idx].destroyed {
                self.objects[idx].active = false;
            }
        }
    }

    // ── Draw ────────────────────────────────────────────────────────

    /// Advance per-frame draw-side-effect state (snow drift, cloud drift).
    /// Must be called exactly **once per frame**, before the first [`draw`]
    /// call. Strip rendering calls `draw()` multiple times per frame (once
    /// per strip); this method ensures position updates happen only once.
    pub fn prepare_draw(&mut self) {
        // snow
        let t = self.time();
        for i in 0..MAX_SNOW {
            let s = &mut self.snow[i];
            s.x += (4 - (i as i32 % 4)) as f32;
            s.y += p8_sin(t * 0.25 + i as f32 * 0.1);
        }
        // clouds (background + foreground fog share the same array)
        for i in 0..MAX_CLOUDS {
            self.clouds[i].x += (4 - (i as i32 % 4)) as f32 * 0.25;
        }
        // Cache camera-shake offsets so all strips see the same shake.
        // The RNG calls must happen exactly once per frame.
        if self.shake > 0 {
            self.shake_cam_x = (self.camera_x - 2.0 + p8_rnd(&mut self.rng, 5.0)) as i32;
            self.shake_cam_y = (self.camera_y - 2.0 + p8_rnd(&mut self.rng, 5.0)) as i32;
        } else {
            self.shake_cam_x = self.camera_x as i32;
            self.shake_cam_y = self.camera_y as i32;
        }
    }

    /// Draw the current frame — port of `_draw()`.
    pub fn draw(&mut self, p8: &mut dyn Pico8) {
        p8.pal_reset();

        // title screen
        if self.level_index == 0 {
            self.draw_title(p8);
            return;
        }

        // level intro card
        if self.level_intro > 0 {
            self.draw_level_intro(p8);
            return;
        }

        // camera shake (offsets cached by prepare_draw)
        let cam_x = self.camera_x;
        let cam_y = self.camera_y;
        p8.camera(self.shake_cam_x, self.shake_cam_y);
        // clear screen
        let bg = self.level().map_or(0, |l| l.bg);
        p8.rectfill(
            cam_x as i32,
            cam_y as i32,
            cam_x as i32 + 127,
            cam_y as i32 + 127,
            bg,
        );
        // draw background clouds
        let cloud_color = self.level().map_or(13, |l| l.clouds);
        if cloud_color >= 0 {
            self.draw_clouds(1.0, 0.0, 0.0, 1.0, 1.0, cloud_color, MAX_CLOUDS, p8);
        }
        // draw columns
        if let Some(lev) = self.level()
            && lev.columns
        {
            let col_color = lev.column_color;
            let mut x = 0;
            while x < lev.width {
                let tx = (x as f32 * 8.0 + cam_x * 0.1) as i32;
                let w = (x % 2) * 8 + 8;
                // Columns span the whole room. Skip columns outside the
                // camera viewport before rectfill performs per-row work.
                if tx + w >= cam_x as i32 && tx <= cam_x as i32 + 127 {
                    p8.rectfill(tx, 0, tx + w, lev.height * 8, col_color);
                }
                x += 1 + x % 7;
            }
        }
        // draw tileset
        if let Some(lev) = self.level() {
            let (visible_y0, visible_y1) = p8.visible_y_range();
            let x0 = p8_flr_i(cam_x / 8.0).max(0).min(lev.width - 1);
            let x1 = p8_flr_i((cam_x + 128.0 - 0.01) / 8.0)
                .max(0)
                .min(lev.width - 1);
            let draw_cam_y = self.shake_cam_y as f32;
            let y0 = p8_flr_i((draw_cam_y + visible_y0 as f32) / 8.0)
                .max(0)
                .min(lev.height - 1);
            let y1 = p8_flr_i((draw_cam_y + visible_y1 as f32 - 0.01) / 8.0)
                .max(0)
                .min(lev.height - 1);
            for x in x0..=x1 {
                for y in y0..=y1 {
                    let tile = self.tile_at(x, y);
                    if tile == 0 || !data::fget(tile, 0) {
                        continue;
                    }
                    // per-tile palette swap: only for tiles with flag 7
                    let palette_swapped = lev.pal_swap_count > 0 && data::fget(tile, 7);
                    if palette_swapped {
                        for i in 0..lev.pal_swap_count as usize {
                            let (from, to) = lev.pal_swaps[i];
                            p8.pal(from, to);
                        }
                    }
                    p8.spr(tile, x * 8, y * 8, 1, 1, false, false);
                    if palette_swapped {
                        p8.pal_reset();
                    }
                }
            }
        }
        // score display (level 8 ending)
        if self.show_score > 105 {
            p8.rectfill(34, 392, 98, 434, 1);
            p8.rectfill(32, 390, 96, 432, 0);
            p8.rect(32, 390, 96, 432, 7);
            // berry icon + count
            p8.spr(21, 44, 396, 1, 1, false, false);
            let mut buf = [0u8; 8];
            let len = write_score_line(self.berry_count, &mut buf);
            if let Ok(t) = core::str::from_utf8(&buf[..len]) {
                p8.print(t, 56, 398, 7);
            }
            // timer icon + time
            p8.spr(87, 44, 408, 1, 1, false, false);
            self.draw_time(56, 408, p8);
            // skull icon + death count
            p8.spr(71, 44, 420, 1, 1, false, false);
            let len2 = write_score_line(self.death_count, &mut buf);
            if let Ok(t) = core::str::from_utf8(&buf[..len2]) {
                p8.print(t, 56, 421, 7);
            }
        }

        // draw objects (player last)
        let mut player_idx: Option<usize> = None;
        // Object coordinates are world-space. PICO-8 would clip these draws
        // at the camera viewport, but invoking each off-screen draw still
        // performs sprite decode/palette work in our software target. Margin
        // covers custom 8px sprites plus checkpoint/berry effects.
        let visible_x0 = cam_x - 16.0;
        let visible_y0 = cam_y - 16.0;
        let visible_x1 = cam_x + 144.0;
        let visible_y1 = cam_y + 144.0;
        for idx in 0..MAX_OBJECTS {
            if !self.objects[idx].active {
                continue;
            }
            if self.objects[idx].obj_type == ObjType::Player {
                player_idx = Some(idx);
            } else if self.objects[idx].x >= visible_x0
                && self.objects[idx].x <= visible_x1
                && self.objects[idx].y >= visible_y0
                && self.objects[idx].y <= visible_y1
            {
                self.obj_draw(idx, p8);
            }
        }
        if let Some(pidx) = player_idx {
            self.obj_draw(pidx, p8);
        }
        // draw snow
        self.draw_snow(p8);

        // draw foreground fog
        if let Some(lev) = self.level()
            && lev.fogmode > 0
        {
            let fog_count = MAX_CLOUDS.saturating_sub(10);
            let fog_y = lev.height as f32 * 8.0 + 1.0;
            self.draw_clouds(1.25, 0.0, fog_y, 1.0, 0.0, 7, fog_count, p8);
        }

        // screen wipes
        if player_idx.is_some() && self.player.wipe_timer > 5 {
            let e = (self.player.wipe_timer - 5) as f32 / 12.0;
            let (vis_min, vis_max) = p8.visible_y_range();
            for i in 0..128 {
                // Each row is an independent `rectfill` (unlike a diagonal
                // line, rows don't span the whole screen height), so a row
                // entirely outside the current strip can be skipped before
                // computing `s` (a `p8_sin` call — real per-row cost, not
                // free) or calling `rectfill` at all, rather than relying
                // solely on `rectfill`'s own per-call row clipping. `row`
                // mirrors `rectfill`'s own `y0 - cam_y` subtraction (the
                // *active* shake-perturbed camera, not this frame's
                // not-yet-applied `self.camera_y`) so this is the exact
                // same row `rectfill` would itself end up clipping against.
                let row = cam_y as i32 + i - self.shake_cam_y;
                if row < vis_min || row >= vis_max {
                    continue;
                }
                let s = (127.0 + 64.0) * e - 32.0
                    + p8_sin(i as f32 * 0.2) * 16.0
                    + (127 - i) as f32 * 0.25;
                p8.rectfill(
                    cam_x as i32,
                    cam_y as i32 + i,
                    cam_x as i32 + s as i32,
                    cam_y as i32 + i,
                    0,
                );
            }
        }

        // fade-in wipe
        if self.infade < 15 {
            let e = self.infade as f32 / 12.0;
            let (vis_min, vis_max) = p8.visible_y_range();
            for i in 0..128 {
                // See the "screen wipes" block above for why this check
                // exists and how `row` is derived.
                let row = cam_y as i32 + i - self.shake_cam_y;
                if row < vis_min || row >= vis_max {
                    continue;
                }
                let s = (127.0 + 64.0) * e - 32.0
                    + p8_sin(i as f32 * 0.2) * 16.0
                    + (127 - i) as f32 * 0.25;
                p8.rectfill(
                    cam_x as i32 + s as i32,
                    cam_y as i32 + i,
                    cam_x as i32 + 128,
                    cam_y as i32 + i,
                    0,
                );
            }
        }

        // game timer (shown briefly after level load)
        if self.infade < 45 {
            self.draw_time(cam_x as i32 + 4, cam_y as i32 + 4, p8);
        }

        p8.camera(cam_x as i32, cam_y as i32);
    }

    // ── Camera ──────────────────────────────────────────────────────

    /// Update camera target based on current camera mode.
    /// Port of the 8 `camera_modes` closures in `gamestate.lua`.
    pub(crate) fn update_camera(&mut self, px: f32, py: f32) {
        let Some(lev) = self.level() else { return };
        let lw = lev.width as f32 * 8.0;
        let lh = lev.height as f32 * 8.0;

        match lev.camera_mode {
            1 => {
                if px < 42.0 {
                    self.camera_target_x = 0.0;
                } else {
                    self.camera_target_x = p8_max(40.0, p8_min(lw - 128.0, px - 48.0));
                }
            }
            2 => {
                if px < 120.0 {
                    self.camera_target_x = 0.0;
                } else if px > 136.0 {
                    self.camera_target_x = 128.0;
                } else {
                    self.camera_target_x = px - 64.0;
                }
                self.camera_target_y = p8_max(0.0, p8_min(lh - 128.0, py - 64.0));
            }
            3 => {
                self.camera_target_x = p8_max(0.0, p8_min(lw - 128.0, px - 56.0));
                for i in 0..lev.camera_barriers_x_count as usize {
                    self.camera_x_barrier(lev.camera_barriers_x[i], px);
                }
                if py < lev.camera_barrier_y as f32 * 8.0 + 3.0 {
                    self.camera_target_y = 0.0;
                } else {
                    self.camera_target_y = lev.camera_barrier_y as f32 * 8.0;
                }
            }
            4 => {
                let mut px2 = px;
                let mut py2 = py;
                let px_mod = p8_flr(px % 128.0) as i32;
                let py_mod = p8_flr(py % 128.0) as i32;
                if px_mod > 8 && px_mod < 120 {
                    px2 = p8_flr(px / 128.0) * 128.0 + 64.0;
                }
                if py_mod > 4 && py_mod < 124 {
                    py2 = p8_flr(py / 128.0) * 128.0 + 64.0;
                }
                self.camera_target_x = p8_max(0.0, p8_min(lw - 128.0, px2 - 64.0));
                self.camera_target_y = p8_max(0.0, p8_min(lh - 128.0, py2 - 64.0));
            }
            5 => {
                self.camera_target_x = p8_max(0.0, p8_min(lw - 128.0, px - 32.0));
            }
            6 => {
                if px > 848.0 {
                    self.c_offset = 48.0;
                } else if px < 704.0 {
                    self.c_flag = false;
                    self.c_offset = 32.0;
                } else if px > 808.0 {
                    self.c_flag = true;
                    self.c_offset = 96.0;
                }
                self.camera_target_x = p8_max(0.0, p8_min(lw - 128.0, px - self.c_offset));
                for i in 0..lev.camera_barriers_x_count as usize {
                    self.camera_x_barrier(lev.camera_barriers_x[i], px);
                }
                if self.c_flag {
                    self.camera_target_x = p8_max(self.camera_target_x, 672.0);
                }
            }
            7 => {
                if px > 420.0 {
                    if px < 436.0 {
                        self.c_offset = 32.0 + px - 420.0;
                    } else if px > 808.0 {
                        self.c_offset = 48.0 - p8_min(16.0, px - 808.0);
                    } else {
                        self.c_offset = 48.0;
                    }
                } else {
                    self.c_offset = 32.0;
                }
                self.camera_target_x = p8_max(0.0, p8_min(lw - 128.0, px - self.c_offset));
            }
            8 => {
                self.camera_target_y = p8_max(0.0, p8_min(lh - 128.0, py - 32.0));
            }
            _ => {}
        }

        // smooth camera follow
        self.camera_x += (self.camera_target_x - self.camera_x) / 4.0;
        self.camera_y += (self.camera_target_y - self.camera_y) / 4.0;
    }

    fn camera_x_barrier(&mut self, tile_x: i32, px: f32) {
        let bx = tile_x as f32 * 8.0;
        if px < bx - 8.0 {
            self.camera_target_x = p8_min(self.camera_target_x, bx - 128.0);
        } else if px > bx + 8.0 {
            self.camera_target_x = p8_max(self.camera_target_x, bx);
        }
    }

    #[allow(dead_code)]
    pub(crate) fn snap_camera(&mut self, p8: &mut dyn Pico8) {
        self.camera_x = self.camera_target_x;
        self.camera_y = self.camera_target_y;
        p8.camera(self.camera_x as i32, self.camera_y as i32);
    }

    // ── Drawing helpers ─────────────────────────────────────────────

    fn draw_title(&mut self, p8: &mut dyn Pico8) {
        p8.camera(0, 0);
        p8.rectfill(0, 0, 127, 127, 0);

        if self.titlescreen_flash != -100 {
            let c = if self.titlescreen_flash > 10 {
                if self.titlescreen_flash % 10 < 5 {
                    7
                } else {
                    10
                }
            } else if self.titlescreen_flash > 5 {
                2
            } else if self.titlescreen_flash > 0 {
                1
            } else {
                0
            };
            if c < 10 {
                for i in 1..=16 {
                    p8.pal(i, c);
                }
            }
        }

        // title screen art
        p8.sspr(64, 32, 64, 32, 36, 24, 64, 32, false, false);

        self.print_center("lANI'S tREK", 64, 60, 14, p8);
        self.print_center("a game by", 64, 72, 1, p8);
        self.print_center("maddy thorson", 64, 79, 5, p8);
        self.print_center("noel berry", 64, 86, 5, p8);
        self.print_center("lena raine", 64, 93, 5, p8);

        self.draw_snow(p8);
    }

    fn draw_level_intro(&mut self, p8: &mut dyn Pico8) {
        p8.camera(0, 0);
        p8.rectfill(0, 0, 127, 127, 0);
        self.draw_time(4, 4, p8);
        if let Some(lev) = self.level()
            && let Some(title) = lev.title
        {
            if self.level_index != 8 {
                let label_buf = &mut [0u8; 16];
                let label_len = write_level_label(self.level_index - 2, label_buf);
                if let Ok(label) = core::str::from_utf8(&label_buf[..label_len]) {
                    self.print_center(label, 64, 56, 7, p8);
                }
            }
            self.print_center(title, 64, 64, 7, p8);
        }
    }

    fn draw_time(&self, x: i32, y: i32, p8: &mut dyn Pico8) {
        let h = self.minutes / 60;
        let m = self.minutes % 60;
        let s = self.seconds;
        let mut buf = [0u8; 16];
        let mut pos = 0;
        // HH:MM:SS
        pos += write_zero_pad(h, 2, &mut buf[pos..]);
        buf[pos] = b':';
        pos += 1;
        pos += write_zero_pad(m, 2, &mut buf[pos..]);
        buf[pos] = b':';
        pos += 1;
        pos += write_zero_pad(s, 2, &mut buf[pos..]);
        p8.rectfill(x, y, x + 32, y + 6, 0);
        if let Ok(text) = core::str::from_utf8(&buf[..pos]) {
            p8.print(text, x + 1, y + 1, 7);
        }
    }

    fn draw_snow(&mut self, p8: &mut dyn Pico8) {
        let cx = self.camera_x;
        let cy = self.camera_y;
        for i in 0..MAX_SNOW {
            let s = &self.snow[i];
            // PICO-8's `%` on floats is floor-modulo (same sign as the
            // divisor, wrapping [0,132) as intended). Rust's `%` is a
            // truncated remainder — once `s.x - cx*0.5` (or the y
            // equivalent) goes negative, which the camera moving ahead
            // of a particle makes routine, it stayed negative instead of
            // wrapping, throwing that particle's on-screen position off.
            let sx = cx + p8_modulo(s.x - cx * 0.5, 132.0) - 2.0;
            let sy = cy + p8_modulo(s.y - cy * 0.5, 132.0);
            let r = (i % 2) as i32;
            p8.circfill(sx as i32, sy as i32, r, 7);
            // positions advanced by prepare_draw
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_clouds(
        &mut self,
        scale: f32,
        ox: f32,
        oy: f32,
        sx: f32,
        sy: f32,
        color: i32,
        count: usize,
        p8: &mut dyn Pico8,
    ) {
        let cam_x = self.camera_x;
        let cam_y = self.camera_y;
        let (visible_y0, visible_y1) = p8.visible_y_range();
        for i in 0..count.min(MAX_CLOUDS) {
            let c = &self.clouds[i];
            let s = c.s * scale;
            let x = ox + (cam_x + (c.x - cam_x * 0.9) % (128.0 + s) - s / 2.0) * sx;
            let y = oy + (cam_y + (c.y - cam_y * 0.9) % (128.0 + s / 2.0)) * sy;
            // clip region for this cloud
            let clip_x = (x - s / 2.0 - cam_x) as i32;
            let clip_y = (y - s / 2.0 - cam_y) as i32;
            let clip_w = s as i32;
            let clip_h = (s / 2.0) as i32;
            if clip_x + clip_w <= 0
                || clip_x >= 128
                || clip_y + clip_h <= visible_y0
                || clip_y >= visible_y1
            {
                continue;
            }
            p8.clip(clip_x, clip_y, clip_w, clip_h);
            p8.circfill(x as i32, y as i32, (s / 3.0) as i32, color);
            if i % 2 == 0 {
                p8.circfill((x - s / 3.0) as i32, y as i32, (s / 5.0) as i32, color);
                p8.circfill((x + s / 3.0) as i32, y as i32, (s / 6.0) as i32, color);
            }
            // positions advanced by prepare_draw
        }
        p8.clip_reset();
    }

    fn print_center(&self, text: &str, x: i32, y: i32, c: i32, p8: &mut dyn Pico8) {
        let offset = (text.len() as i32 * 4 - 1) / 2;
        p8.print(text, x - offset, y, c);
    }

    /// Start the title-screen flash sequence (UI layer calls this).
    pub fn confirm_start(&mut self, p8: &mut dyn Pico8) {
        if self.level_index != 0 || self.titlescreen_flash != -100 {
            return;
        }
        self.titlescreen_flash = 50;
        p8.sfx(22);
    }
}

// ── Formatting helpers (no_std) ─────────────────────────────────────────

/// Write `val` zero-padded to `width` digits into `buf`. Returns bytes written.
fn write_zero_pad(val: i32, width: usize, buf: &mut [u8]) -> usize {
    let mut tmp = [0u8; 10];
    let mut v = val.unsigned_abs();
    let mut n = 0;
    if v == 0 {
        tmp[0] = b'0';
        n = 1;
    } else {
        while v > 0 {
            tmp[n] = b'0' + (v % 10) as u8;
            n += 1;
            v /= 10;
        }
    }
    let pad = width.saturating_sub(n);
    let total = pad + n;
    if total > buf.len() {
        return 0;
    }
    for b in buf.iter_mut().take(pad) {
        *b = b'0';
    }
    for i in 0..n {
        buf[pad + i] = tmp[n - 1 - i];
    }
    total
}

/// Write "X " + number for score display. Returns bytes written.
fn write_score_line(val: i32, buf: &mut [u8]) -> usize {
    if buf.len() < 3 {
        return 0;
    }
    buf[0] = b'X';
    buf[1] = b' ';
    2 + write_zero_pad(val, 1, &mut buf[2..])
}

/// Write "level N" into `buf`. Returns bytes written.
fn write_level_label(num: i32, buf: &mut [u8]) -> usize {
    let prefix = b"level ";
    let plen = prefix.len();
    if plen >= buf.len() {
        return 0;
    }
    buf[..plen].copy_from_slice(prefix);
    plen + write_zero_pad(num, 1, &mut buf[plen..])
}
