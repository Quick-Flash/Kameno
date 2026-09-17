/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Core game logic — helpers, object movement/collision, lifecycle,
//! update loop, and draw loop.

use super::*;

// ── Free-standing helper functions ──────────────────────────────────────

pub(crate) fn tile_at(room: Vec2i, x: i32, y: i32, p8: &dyn Pico8) -> i32 {
    p8.mget(room.x * 16 + x, room.y * 16 + y)
}

pub(crate) fn tile_flag_at(
    room: Vec2i,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    flag: i32,
    p8: &dyn Pico8,
) -> bool {
    let x0 = p8_max(0.0, p8_flr(x as f32 / 8.0)) as i32;
    let x1 = p8_min(15.0, (x + w - 1) as f32 / 8.0) as i32;
    let y0 = p8_max(0.0, p8_flr(y as f32 / 8.0)) as i32;
    let y1 = p8_min(15.0, (y + h - 1) as f32 / 8.0) as i32;
    for i in x0..=x1 {
        for j in y0..=y1 {
            if p8.fget(tile_at(room, i, j, p8), flag) {
                return true;
            }
        }
    }
    false
}

pub(crate) fn solid_at(room: Vec2i, x: i32, y: i32, w: i32, h: i32, p8: &dyn Pico8) -> bool {
    tile_flag_at(room, x, y, w, h, 0, p8)
}

pub(crate) fn ice_at(room: Vec2i, x: i32, y: i32, w: i32, h: i32, p8: &dyn Pico8) -> bool {
    tile_flag_at(room, x, y, w, h, 4, p8)
}

pub(crate) fn spikes_at(room: Vec2i, x: f32, y: f32, w: i32, h: i32, xspd: f32, yspd: f32) -> bool {
    let x0 = p8_max(0.0, p8_flr(x / 8.0)) as i32;
    let x1 = p8_min(15.0, (x + w as f32 - 1.0) / 8.0) as i32;
    let y0 = p8_max(0.0, p8_flr(y / 8.0)) as i32;
    let y1 = p8_min(15.0, (y + h as f32 - 1.0) / 8.0) as i32;
    for i in x0..=x1 {
        for j in y0..=y1 {
            let tile = data::mget(room.x * 16 + i, room.y * 16 + j);
            let hit_top = tile == 17
                && (p8_modulo(y + h as f32 - 1.0, 8.0) >= 6.0
                    || (y + h as f32) == (j * 8 + 8) as f32)
                && yspd >= 0.0;
            let hit_bottom = tile == 27 && p8_modulo(y, 8.0) <= 2.0 && yspd <= 0.0;
            let hit_left = tile == 43 && p8_modulo(x, 8.0) <= 2.0 && xspd <= 0.0;
            let hit_right = tile == 59
                && (p8_modulo(x + w as f32 - 1.0, 8.0) >= 6.0
                    || (x + w as f32) == (i * 8 + 8) as f32)
                && xspd >= 0.0;
            if hit_top || hit_bottom || hit_left || hit_right {
                return true;
            }
        }
    }
    false
}

// ── CelesteGame methods ────────────────────────────────────────────────

impl CelesteGame {
    // ── Sfx helper ──────────────────────────────────────────────────

    pub(crate) fn psfx(&self, num: i32, p8: &mut dyn Pico8) {
        if self.sfx_timer <= 0 {
            p8.sfx(num);
        }
    }

    // ── Draw time ───────────────────────────────────────────────────

    pub(crate) fn draw_time(&self, x: f32, y: f32, p8: &mut dyn Pico8) {
        let s = self.seconds;
        let m = self.minutes;
        let mut buf = [0u8; 16];
        // format "M:SS"
        let mut pos = 0;
        // minutes
        {
            let mut tmp = [0u8; 10];
            let mut v = m;
            let mut n = 0;
            if v == 0 {
                buf[pos] = b'0';
                pos += 1;
            } else {
                while v > 0 {
                    tmp[n] = b'0' + (v % 10) as u8;
                    n += 1;
                    v /= 10;
                }
                for i in (0..n).rev() {
                    buf[pos] = tmp[i];
                    pos += 1;
                }
            }
        }
        buf[pos] = b':';
        pos += 1;
        // seconds (zero-padded to 2 digits)
        if s < 10 {
            buf[pos] = b'0';
            pos += 1;
        }
        {
            let mut tmp = [0u8; 10];
            let mut v = s;
            let mut n = 0;
            if v == 0 {
                buf[pos] = b'0';
                pos += 1;
            } else {
                while v > 0 {
                    tmp[n] = b'0' + (v % 10) as u8;
                    n += 1;
                    v /= 10;
                }
                for i in (0..n).rev() {
                    buf[pos] = tmp[i];
                    pos += 1;
                }
            }
        }
        let time_str = core::str::from_utf8(&buf[..pos]).unwrap_or("0:00");
        p8.print(time_str, x as i32, y as i32, 7);
    }

    // ── Object collision / movement ─────────────────────────────────

    pub(crate) fn obj_is_solid(&self, idx: usize, ox: f32, oy: f32) -> bool {
        let o = &self.objects[idx];
        if oy > 0.0
            && !self.obj_check(idx, ObjType::Platform, ox, 0.0)
            && self.obj_check(idx, ObjType::Platform, ox, oy)
        {
            return true;
        }
        let p8: &dyn Pico8 = &DummyP8; // tile checks don't need full p8
        solid_at(
            self.room,
            (o.x + o.hitbox.x as f32 + ox) as i32,
            (o.y + o.hitbox.y as f32 + oy) as i32,
            o.hitbox.w,
            o.hitbox.h,
            p8,
        ) || self.obj_check(idx, ObjType::FallFloor, ox, oy)
            || self.obj_check(idx, ObjType::FakeWall, ox, oy)
    }

    pub(crate) fn obj_is_ice(&self, idx: usize, ox: f32, oy: f32) -> bool {
        let o = &self.objects[idx];
        let p8: &dyn Pico8 = &DummyP8;
        ice_at(
            self.room,
            (o.x + o.hitbox.x as f32 + ox) as i32,
            (o.y + o.hitbox.y as f32 + oy) as i32,
            o.hitbox.w,
            o.hitbox.h,
            p8,
        )
    }

    pub(crate) fn obj_collide(
        &self,
        idx: usize,
        obj_type: ObjType,
        ox: f32,
        oy: f32,
    ) -> Option<usize> {
        let me = &self.objects[idx];
        for i in 0..MAX_OBJECTS {
            let other = &self.objects[i];
            if other.active
                && other.obj_type == obj_type
                && i != idx
                && other.collideable
                && other.x + (other.hitbox.x as f32) + (other.hitbox.w as f32)
                    > me.x + (me.hitbox.x as f32) + ox
                && other.y + (other.hitbox.y as f32) + (other.hitbox.h as f32)
                    > me.y + (me.hitbox.y as f32) + oy
                && other.x + (other.hitbox.x as f32)
                    < me.x + (me.hitbox.x as f32) + (me.hitbox.w as f32) + ox
                && other.y + (other.hitbox.y as f32)
                    < me.y + (me.hitbox.y as f32) + (me.hitbox.h as f32) + oy
            {
                return Some(i);
            }
        }
        None
    }

    pub(crate) fn obj_check(&self, idx: usize, obj_type: ObjType, ox: f32, oy: f32) -> bool {
        self.obj_collide(idx, obj_type, ox, oy).is_some()
    }

    pub(crate) fn obj_move(&mut self, idx: usize, ox: f32, oy: f32) {
        // x
        self.objects[idx].rem.x += ox;
        let amount = p8_flr(self.objects[idx].rem.x + 0.5);
        self.objects[idx].rem.x -= amount;
        self.obj_move_x(idx, amount, 0.0);
        // y
        self.objects[idx].rem.y += oy;
        let amount = p8_flr(self.objects[idx].rem.y + 0.5);
        self.objects[idx].rem.y -= amount;
        self.obj_move_y(idx, amount);
    }

    pub(crate) fn obj_move_x(&mut self, idx: usize, amount: f32, start: f32) {
        if self.objects[idx].solids {
            let step = sign(amount);
            let mut i = start;
            while i <= p8_abs(amount) {
                if !self.obj_is_solid(idx, step, 0.0) {
                    self.objects[idx].x += step;
                } else {
                    self.objects[idx].spd.x = 0.0;
                    self.objects[idx].rem.x = 0.0;
                    break;
                }
                i += 1.0;
            }
        } else {
            self.objects[idx].x += amount;
        }
    }

    fn obj_move_y(&mut self, idx: usize, amount: f32) {
        if self.objects[idx].solids {
            let step = sign(amount);
            let mut i = 0.0;
            while i <= p8_abs(amount) {
                if !self.obj_is_solid(idx, 0.0, step) {
                    self.objects[idx].y += step;
                } else {
                    self.objects[idx].spd.y = 0.0;
                    self.objects[idx].rem.y = 0.0;
                    break;
                }
                i += 1.0;
            }
        } else {
            self.objects[idx].y += amount;
        }
    }

    // ── Object lifecycle ────────────────────────────────────────────

    pub(crate) fn init_object(
        &mut self,
        obj_type: ObjType,
        x: f32,
        y: f32,
        p8: &mut dyn Pico8,
    ) -> Option<usize> {
        if obj_type.if_not_fruit() {
            let li = self.level_index() as usize;
            if li < FRUIT_COUNT && self.got_fruit[li] {
                return None;
            }
        }

        let idx = self.objects.iter().position(|o| !o.active)?;
        let obj = &mut self.objects[idx];
        *obj = Object::default();
        obj.active = true;
        obj.id = self.next_obj_id;
        self.next_obj_id = self.next_obj_id.wrapping_add(1);
        obj.obj_type = obj_type;
        obj.collideable = true;
        obj.solids = true;
        obj.spr = obj_type.tile() as f32;
        obj.x = x;
        obj.y = y;

        self.obj_type_init(idx, p8);
        Some(idx)
    }

    pub(crate) fn destroy_object(&mut self, idx: usize) {
        for i in idx..MAX_OBJECTS - 1 {
            self.objects[i] = self.objects[i + 1];
        }
        self.objects[MAX_OBJECTS - 1].active = false;
    }

    pub(crate) fn kill_player(&mut self, idx: usize, p8: &mut dyn Pico8) {
        self.sfx_timer = 12;
        p8.sfx(0);
        self.deaths += 1;
        self.shake = 10;
        for dir in 0..8 {
            let angle = dir as f32 / 8.0;
            let dp_idx = dir as usize;
            if dp_idx < 8 {
                self.dead_particles[dp_idx] = Particle {
                    active: true,
                    x: self.objects[idx].x + 4.0,
                    y: self.objects[idx].y + 4.0,
                    t: 10.0,
                    spd2: Vec2 {
                        x: p8_sin(angle) * 3.0,
                        y: p8_cos(angle) * 3.0,
                    },
                    ..Particle::default()
                };
            }
        }
        self.restart_room();
        self.destroy_object(idx);
    }

    // ── Room management ─────────────────────────────────────────────

    pub(crate) fn restart_room(&mut self) {
        self.will_restart = true;
        self.delay_restart = 15;
    }

    pub(crate) fn next_room(&mut self, p8: &mut dyn Pico8) {
        let room = (self.room.x, self.room.y);
        if room == (3, 1) {
            p8.music(20, 500, 7);
        } else if room == (2, 1) || room == (4, 2) || room == (5, 3) {
            p8.music(30, 500, 7);
        }

        if self.room.x == 7 {
            self.load_room(0, self.room.y + 1, p8);
        } else {
            self.load_room(self.room.x + 1, self.room.y, p8);
        }
    }

    pub(crate) fn load_room(&mut self, x: i32, y: i32, p8: &mut dyn Pico8) {
        self.has_dashed = false;
        self.has_key = false;
        self.room_just_loaded = true;
        for obj in &mut self.objects {
            obj.active = false;
        }
        self.room.x = x;
        self.room.y = y;

        for tx in 0..=15 {
            for ty in 0..=15 {
                let tile = p8.mget(self.room.x * 16 + tx, self.room.y * 16 + ty);
                if tile == 11 {
                    if let Some(obj) =
                        self.init_object(ObjType::Platform, (tx * 8) as f32, (ty * 8) as f32, p8)
                    {
                        self.objects[obj].dir = -1.0;
                    }
                } else if tile == 12 {
                    if let Some(obj) =
                        self.init_object(ObjType::Platform, (tx * 8) as f32, (ty * 8) as f32, p8)
                    {
                        self.objects[obj].dir = 1.0;
                    }
                } else {
                    for &obj_type in &ObjType::ALL {
                        if tile == obj_type.tile() {
                            self.init_object(obj_type, (tx * 8) as f32, (ty * 8) as f32, p8);
                        }
                    }
                }
            }
        }
        if !self.is_title() {
            self.init_object(ObjType::RoomTitle, 0.0, 0.0, p8);
        }
    }

    // ── Update loop ─────────────────────────────────────────────────

    pub fn update(&mut self, p8: &mut dyn Pico8) {
        self.total_frames = self.total_frames.wrapping_add(1);
        self.frames = (self.frames + 1) % 30;
        if self.frames == 0 && self.level_index() < 30 {
            self.seconds = (self.seconds + 1) % 60;
            if self.seconds == 0 {
                self.minutes += 1;
            }
        }

        if self.music_timer > 0 {
            self.music_timer -= 1;
            if self.music_timer <= 0 {
                p8.music(10, 0, 7);
            }
        }

        if self.sfx_timer > 0 {
            self.sfx_timer -= 1;
        }

        if self.freeze > 0 {
            self.freeze -= 1;
            return;
        }

        if self.shake > 0 {
            self.shake -= 1;
            p8.camera(0, 0);
            if self.shake > 0 {
                p8.camera(
                    (-2.0 + p8_rnd(&mut self.rng, 5.0)) as i32,
                    (-2.0 + p8_rnd(&mut self.rng, 5.0)) as i32,
                );
            }
        }

        if self.will_restart && self.delay_restart > 0 {
            self.delay_restart -= 1;
            if self.delay_restart <= 0 {
                self.will_restart = false;
                let (rx, ry) = (self.room.x, self.room.y);
                self.load_room(rx, ry, p8);
            }
        }

        self.room_just_loaded = false;
        let mut i = 0;
        while i < MAX_OBJECTS {
            if !self.objects[i].active {
                i += 1;
                continue;
            }
            let spd_x = self.objects[i].spd.x;
            let spd_y = self.objects[i].spd.y;
            self.obj_move(i, spd_x, spd_y);
            let this_id = self.objects[i].id;
            self.obj_type_update(i, p8);
            if self.room_just_loaded {
                self.room_just_loaded = false;
            }
            // loading jank: if object was destroyed/replaced, redo this slot
            if !self.objects[i].active || self.objects[i].id != this_id {
                continue; // redo same index
            }
            i += 1;
        }

        if self.is_title() {
            if !self.start_game && (p8.btn(4) || p8.btn(5)) {
                p8.music(-1, 0, 0);
                self.start_game_flash = 50;
                self.start_game = true;
                p8.sfx(38);
            }
            if self.start_game {
                self.start_game_flash -= 1;
                if self.start_game_flash <= -30 {
                    self.begin_game(p8);
                }
            }
        }
    }

    // ── Draw loop ───────────────────────────────────────────────────

    /// Advance per-frame draw-side-effect state (cloud drift, particle
    /// motion, dead-particle timers). Must be called exactly **once per
    /// frame**, before the first [`draw`] call. Strip rendering calls
    /// `draw()` multiple times per frame (once per strip); this method
    /// ensures the position updates happen only once.
    pub fn prepare_draw(&mut self) {
        self.draw_side_effects_done = false;
        if self.freeze > 0 {
            return;
        }
        // clouds (only advance when not on the title screen —
        // matches original where cloud draw+advance was inside
        // `if !self.is_title()`)
        if !self.is_title() {
            for i in 0..=16 {
                self.clouds[i].x += self.clouds[i].spd;
                if self.clouds[i].x > 128.0 {
                    self.clouds[i].x = -self.clouds[i].w;
                    self.clouds[i].y = p8_rnd(&mut self.rng, 120.0);
                }
            }
        }
        // particles (always advance, including on title screen)
        for i in 0..=24 {
            let p = &mut self.particles[i];
            p.x -= p.spd;
            p.y += p8_sin(p.off);
            p.off += p8_min(0.05, p.spd / 32.0);
            if p.x < -1.0 {
                p.x = 129.0;
                p.y = p8_rnd(&mut self.rng, 128.0);
            }
        }
        // dead particles
        for i in 0..=7 {
            let p = &mut self.dead_particles[i];
            if p.active {
                p.x += p.spd2.x;
                p.y += p.spd2.y;
                p.t -= 1.0;
                if p.t <= 0.0 {
                    p.active = false;
                }
            }
        }
        // hair position lerp — trails behind the player with a
        // spring-like approach. Running this 4× per strip makes the
        // hair snap to the head; must happen exactly once per frame.
        if let Some(idx) = self
            .objects
            .iter()
            .position(|o| o.active && o.obj_type == ObjType::Player)
        {
            let o = &self.objects[idx];
            let facing = if o.flip_x { -1 } else { 1 };
            let btn_down = self.buttons & (1 << 3) != 0;
            let mut last_x = o.x + 4.0 - facing as f32 * 2.0;
            let mut last_y = o.y + if btn_down { 4.0 } else { 3.0 };
            for i in 0..5 {
                let h = &mut self.player.hair[i];
                h.x += (last_x - h.x) / 1.5;
                h.y += (last_y + 0.5 - h.y) / 1.5;
                last_x = h.x;
                last_y = h.y;
                if h.is_last {
                    break;
                }
            }
        }
    }

    // `render_impl::draw` calls this unconditionally, then conditionally
    // calls one of render_pause_overlay/render_title_menu. Without a real
    // call boundary this large, always-run function's locals inline
    // together with whichever of those two also ran. See docs/stack-budget.md.
    #[inline(never)]
    pub fn draw(&mut self, p8: &mut dyn Pico8) {
        // NOTE: no `freeze > 0` early-return here. With strip rendering each
        // strip buffer must be painted every frame — skipping leaves stale
        // data from a different strip of the previous frame in the ping-pong
        // buffer, causing the "top shows bottom" glitch during dash/boost.
        // Game state doesn't advance during freeze (tick() returns early),
        // so rendering produces the same image — matching PICO-8 behavior.
        p8.pal_reset();

        // start_game flash palette effect
        if self.start_game {
            let c;
            if self.start_game_flash > 10 {
                c = if self.frames % 10 < 5 { 7 } else { 10 };
            } else if self.start_game_flash > 5 {
                c = 2;
            } else if self.start_game_flash > 0 {
                c = 1;
            } else {
                c = 0;
            }
            if c < 10 {
                p8.pal(6, c);
                p8.pal(12, c);
                p8.pal(13, c);
                p8.pal(5, c);
                p8.pal(1, c);
                p8.pal(7, c);
            }
        }

        // background color
        let bg_col = if self.flash_bg {
            self.frames / 5
        } else if self.new_bg {
            2
        } else {
            0
        };
        p8.rectfill(0, 0, 128, 128, bg_col);
        let (visible_y0, visible_y1) = p8.visible_y_range();
        const SHAKE_MARGIN: i32 = 3;

        // clouds (positions advanced by prepare_draw)
        if !self.is_title() {
            for i in 0..=16 {
                let c = &self.clouds[i];
                let col = if self.new_bg { 14 } else { 1 };
                let cloud_y0 = c.y as i32;
                let cloud_y1 = (c.y + 4.0 + (1.0 - c.w / 64.0) * 12.0) as i32;
                if cloud_y1 < visible_y0 - SHAKE_MARGIN || cloud_y0 >= visible_y1 + SHAKE_MARGIN {
                    continue;
                }
                p8.rectfill(c.x as i32, cloud_y0, (c.x + c.w) as i32, cloud_y1, col);
            }
        }

        // background terrain (flag 4)
        p8.map(self.room.x * 16, self.room.y * 16, 0, 0, 16, 16, 4);

        // draw platforms and big_chest first
        for i in 0..MAX_OBJECTS {
            if self.objects[i].active
                && (self.objects[i].obj_type == ObjType::Platform
                    || self.objects[i].obj_type == ObjType::BigChest)
            {
                self.draw_object(i, p8);
            }
        }

        // foreground terrain (flag 2)
        let off = if self.is_title() { -4 } else { 0 };
        p8.map(self.room.x * 16, self.room.y * 16, off, 0, 16, 16, 2);

        // draw remaining objects
        for i in 0..MAX_OBJECTS {
            if self.objects[i].active
                && self.objects[i].obj_type != ObjType::Platform
                && self.objects[i].obj_type != ObjType::BigChest
            {
                self.draw_object(i, p8);
            }
        }

        // foreground terrain (flag 8)
        p8.map(self.room.x * 16, self.room.y * 16, 0, 0, 16, 16, 8);

        // particles (positions advanced by prepare_draw)
        for i in 0..=24 {
            let p = &self.particles[i];
            let particle_y0 = p.y as i32;
            let particle_y1 = (p.y + p.s - 1.0) as i32;
            if particle_y1 < visible_y0 - SHAKE_MARGIN || particle_y0 >= visible_y1 + SHAKE_MARGIN {
                continue;
            }
            p8.rectfill(
                p.x as i32,
                particle_y0,
                (p.x + p.s - 1.0) as i32,
                particle_y1,
                p.c as i32,
            );
        }

        // dead particles (timers advanced by prepare_draw)
        for i in 0..=7 {
            let p = &self.dead_particles[i];
            if p.active {
                let r = p.t / 5.0;
                let particle_y0 = (p.y - r) as i32;
                let particle_y1 = (p.y + r) as i32;
                if particle_y1 < visible_y0 - SHAKE_MARGIN
                    || particle_y0 >= visible_y1 + SHAKE_MARGIN
                {
                    continue;
                }
                p8.rectfill(
                    (p.x - r) as i32,
                    particle_y0,
                    (p.x + r) as i32,
                    particle_y1,
                    14 + p8_modulo(p.t, 2.0) as i32,
                );
            }
        }

        // screen border (for shake)
        p8.rectfill(-5, -5, -1, 133, 0);
        p8.rectfill(-5, -5, 133, -1, 0);
        p8.rectfill(-5, 128, 133, 133, 0);
        p8.rectfill(128, -5, 133, 133, 0);

        // title screen credits. The original "x+c" prompt is gone — the UI
        // layer draws a real START/LOAD menu instead (see `ui/pages/
        // celeste.rs::render_title_menu`), which also replaces btn(4)/
        // btn(5) as the way to begin a game (see `confirm_start`). Sits
        // above that menu, with a gap left for it below.
        if self.is_title() {
            p8.print("matt thorson", 42, 66, 5);
            p8.print("noel berry", 46, 74, 5);
        }
        self.draw_side_effects_done = true;
    }
}

// ── Dummy Pico8 impl for tile lookups that only need mget/fget ──────────

struct DummyP8;

impl Pico8 for DummyP8 {
    fn btn(&self, _k: i32) -> bool {
        false
    }
    fn sfx(&mut self, _n: i32) {}
    fn music(&mut self, _n: i32, _fade: i32, _mask: i32) {}
    fn camera(&mut self, _x: i32, _y: i32) {}
    fn pal(&mut self, _a: i32, _b: i32) {}
    fn pal_reset(&mut self) {}
    fn spr(&mut self, _n: i32, _x: i32, _y: i32, _w: i32, _h: i32, _fx: bool, _fy: bool) {}
    fn map(&mut self, _cx: i32, _cy: i32, _sx: i32, _sy: i32, _cw: i32, _ch: i32, _layer: i32) {}
    fn rectfill(&mut self, _x0: i32, _y0: i32, _x1: i32, _y1: i32, _c: i32) {}
    fn circfill(&mut self, _x: i32, _y: i32, _r: i32, _c: i32) {}
    fn print(&mut self, _s: &str, _x: i32, _y: i32, _c: i32) {}
    fn line(&mut self, _x0: i32, _y0: i32, _x1: i32, _y1: i32, _c: i32) {}

    fn mget(&self, x: i32, y: i32) -> i32 {
        data::mget(x, y)
    }
    fn fget(&self, tile: i32, flag: i32) -> bool {
        data::fget(tile, flag)
    }
}

// ── Phase 9 tests ───────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    extern crate alloc;
    use crate::celeste::{MAX_OBJECTS, ObjType, Vec2i};
    use crate::pico8::renderer::{Pico8Screen, Pico8State, ScreenTarget};

    /// Native (scale=1, crop=0) RGB565 test buffer size: 128×128×2 bytes.
    const NATIVE_BYTES: usize = 128 * 128 * 2;

    /// Helper: create a game + screen, init, and return both. State and
    /// pixel buffer are heap-allocated and leaked (tests don't care) so the
    /// returned `Pico8Screen<'static>` can outlive this function.
    fn make_game(seed: u32) -> (CelesteGame, Pico8Screen<'static>) {
        let state: &'static mut Pico8State =
            alloc::boxed::Box::leak(alloc::boxed::Box::new(Pico8State::new()));
        let buf: &'static mut [u8; NATIVE_BYTES] =
            alloc::boxed::Box::leak(alloc::boxed::Box::new([0u8; NATIVE_BYTES]));
        let mut game = CelesteGame::new(seed);
        let mut screen = Pico8Screen::with_target(
            state,
            ScreenTarget {
                buf,
                stride_px: 128,
                origin_x: 0,
                origin_y: 0,
                scale: 1,
                crop_x: 0,
                native_h: 128,
            },
        )
        .with_gfx(crate::celeste::data::GFX_DATA)
        .with_map(
            crate::celeste::data::TILEMAP_DATA,
            crate::celeste::data::TILE_FLAGS,
            crate::celeste::data::MAP_W as i32,
            crate::celeste::data::MAP_H as i32,
        );
        game.init(&mut screen);
        (game, screen)
    }

    // ── Collision helpers ───────────────────────────────────────────

    #[test]
    fn solid_at_detects_walls() {
        let room = Vec2i { x: 0, y: 0 };
        let p8: &dyn Pico8 = &DummyP8;
        // Top-left corner of room 0,0: tile (0,0) in the tilemap.
        // Check a position inside the room — should be solid where wall tiles are.
        // The room edges (y<0 or y>=128) should be handled by tile_flag_at bounds.
        let result = solid_at(room, 0, 0, 1, 1, p8);
        // Whatever the result, it shouldn't panic. The actual value depends
        // on the tilemap data for room 0,0.
        let _ = result;
    }

    #[test]
    fn solid_at_boundary_checks() {
        let room = Vec2i { x: 0, y: 0 };
        let p8: &dyn Pico8 = &DummyP8;
        // Negative coords should be clamped, not panic
        let _ = solid_at(room, -10, -10, 4, 4, p8);
        // Large coords should be clamped
        let _ = solid_at(room, 200, 200, 4, 4, p8);
    }

    #[test]
    fn ice_at_no_panic() {
        let room = Vec2i { x: 0, y: 0 };
        let p8: &dyn Pico8 = &DummyP8;
        // Ice check on various positions shouldn't panic
        for x in (0..128).step_by(16) {
            for y in (0..128).step_by(16) {
                let _ = ice_at(room, x, y, 8, 8, p8);
            }
        }
    }

    #[test]
    fn spikes_at_directional() {
        let room = Vec2i { x: 0, y: 0 };
        // spikes_at checks spike tiles based on movement direction.
        // Ensure it doesn't panic for various directions.
        let _ = spikes_at(room, 64.0, 64.0, 8, 8, 1.0, 0.0); // moving right
        let _ = spikes_at(room, 64.0, 64.0, 8, 8, -1.0, 0.0); // moving left
        let _ = spikes_at(room, 64.0, 64.0, 8, 8, 0.0, 1.0); // moving down
        let _ = spikes_at(room, 64.0, 64.0, 8, 8, 0.0, -1.0); // moving up
    }

    #[test]
    fn tile_flag_at_checks_flag_bits() {
        let room = Vec2i { x: 0, y: 0 };
        let p8: &dyn Pico8 = &DummyP8;
        // Flag 0 = solid. Check the same tile for different flags.
        let solid = tile_flag_at(room, 0, 0, 8, 8, 0, p8);
        let flag4 = tile_flag_at(room, 0, 0, 8, 8, 4, p8);
        // Both calls should work without panic. Actual values depend on tilemap.
        let _ = (solid, flag4);
    }

    // ── Room loading ────────────────────────────────────────────────

    #[test]
    fn title_screen_loads_without_panic() {
        let (game, _) = make_game(42);
        assert!(game.is_title());
        assert_eq!(game.level_index(), 31);
    }

    #[test]
    fn room_0_0_has_player_spawn() {
        let (mut game, mut screen) = make_game(42);
        game.load_room(0, 0, &mut screen);
        assert_eq!(game.level_index(), 0);
        // Room 0 should have a PlayerSpawn object
        let has_spawn = game
            .objects
            .iter()
            .any(|o| o.active && o.obj_type == ObjType::PlayerSpawn);
        assert!(has_spawn, "Room 0,0 should contain a PlayerSpawn");
    }

    #[test]
    fn all_30_rooms_load_without_panic() {
        let (mut game, mut screen) = make_game(42);
        for level in 0..30 {
            let rx = level % 8;
            let ry = level / 8;
            game.load_room(rx, ry, &mut screen);
            assert_eq!(game.level_index(), level);
            // Every gameplay room should have at least one object (PlayerSpawn at minimum)
            let active_count = game.objects.iter().filter(|o| o.active).count();
            assert!(
                active_count > 0,
                "Room ({},{}) level {} has no objects",
                rx,
                ry,
                level
            );
            assert!(
                active_count <= MAX_OBJECTS,
                "Room ({},{}) exceeds MAX_OBJECTS",
                rx,
                ry
            );
        }
    }

    #[test]
    fn every_gameplay_room_has_player_spawn() {
        let (mut game, mut screen) = make_game(42);
        for level in 0..30 {
            let rx = level % 8;
            let ry = level / 8;
            game.load_room(rx, ry, &mut screen);
            let has_spawn = game
                .objects
                .iter()
                .any(|o| o.active && o.obj_type == ObjType::PlayerSpawn);
            assert!(
                has_spawn,
                "Room ({},{}) level {} missing PlayerSpawn",
                rx, ry, level
            );
        }
    }

    // ── Player physics ──────────────────────────────────────────────

    #[test]
    fn player_spawn_transitions_to_player() {
        let (mut game, mut screen) = make_game(42);
        game.load_room(0, 0, &mut screen);
        // Run several frames — PlayerSpawn should animate down and create a Player
        for _ in 0..30 {
            game.update(&mut screen);
            game.draw(&mut screen);
        }
        let has_player = game
            .objects
            .iter()
            .any(|o| o.active && o.obj_type == ObjType::Player);
        assert!(has_player, "After 30 frames, a Player object should exist");
    }

    #[test]
    fn stamp_increments_each_update() {
        let (mut game, mut screen) = make_game(42);
        let s0 = game.stamp();
        game.update(&mut screen);
        assert_eq!(game.stamp(), s0 + 1);
        game.update(&mut screen);
        assert_eq!(game.stamp(), s0 + 2);
    }

    #[test]
    fn deaths_start_at_zero() {
        let (game, _) = make_game(42);
        assert_eq!(game.deaths, 0);
    }

    #[test]
    fn timer_starts_at_zero() {
        let (game, _) = make_game(42);
        assert_eq!(game.seconds, 0);
        assert_eq!(game.minutes, 0);
    }

    // ── Integration: multi-frame stability ──────────────────────────

    #[test]
    fn title_screen_runs_100_frames_no_panic() {
        let (mut game, mut screen) = make_game(42);
        for _ in 0..100 {
            game.update(&mut screen);
            game.draw(&mut screen);
        }
    }

    #[test]
    fn room_0_runs_200_frames_no_panic() {
        let (mut game, mut screen) = make_game(42);
        game.load_room(0, 0, &mut screen);
        for _ in 0..200 {
            game.update(&mut screen);
            game.draw(&mut screen);
        }
    }

    #[test]
    fn gameplay_with_input_no_panic() {
        let (mut game, mut screen) = make_game(42);
        game.load_room(0, 0, &mut screen);
        // Let the player spawn
        for _ in 0..30 {
            game.update(&mut screen);
        }
        // Simulate pressing right + jump for a while
        screen.set_button(1, true); // right
        screen.set_button(4, true); // jump
        for _ in 0..60 {
            game.update(&mut screen);
            game.draw(&mut screen);
        }
        // Release and dash
        screen.set_button(1, false);
        screen.set_button(4, false);
        screen.set_button(5, true); // dash
        for _ in 0..30 {
            game.update(&mut screen);
            game.draw(&mut screen);
        }
    }

    #[test]
    fn all_rooms_survive_60_frames() {
        let (mut game, mut screen) = make_game(42);
        for level in 0..30 {
            let rx = level % 8;
            let ry = level / 8;
            game.load_room(rx, ry, &mut screen);
            for _ in 0..60 {
                game.update(&mut screen);
                game.draw(&mut screen);
            }
        }
    }

    #[test]
    fn framebuffer_has_nonzero_pixels_after_draw() {
        // `draw()` now writes RGB565 straight into the destination buffer
        // (no separate indexed-to-RGB565 conversion pass), so checking the
        // buffer directly covers what the old `render_to_rgb565_produces_
        // valid_output` test checked too. Uses locally-scoped (non-leaked)
        // state/buffer, unlike `make_game`, since nothing needs to outlive
        // this function.
        let mut state = Pico8State::new();
        let mut buf = [0u8; NATIVE_BYTES];
        let mut game = CelesteGame::new(42);
        let mut screen = Pico8Screen::with_target(
            &mut state,
            ScreenTarget {
                buf: &mut buf,
                stride_px: 128,
                origin_x: 0,
                origin_y: 0,
                scale: 1,
                crop_x: 0,
                native_h: 128,
            },
        )
        .with_gfx(crate::celeste::data::GFX_DATA)
        .with_map(
            crate::celeste::data::TILEMAP_DATA,
            crate::celeste::data::TILE_FLAGS,
            crate::celeste::data::MAP_W as i32,
            crate::celeste::data::MAP_H as i32,
        );
        game.init(&mut screen);
        game.load_room(0, 0, &mut screen);
        for _ in 0..30 {
            game.update(&mut screen);
        }
        game.draw(&mut screen);
        drop(screen);
        // The framebuffer should not be all-zero (draw fills with bg color + draws objects)
        let nonzero = buf.chunks_exact(2).filter(|px| *px != [0, 0]).count();
        assert!(
            nonzero > 0,
            "Framebuffer should have visible pixels after draw"
        );
    }
}
