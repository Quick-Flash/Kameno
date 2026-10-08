/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Object init / update / draw dispatch — routes to per-type methods.
//! Port of `objects.lua` type definitions and callbacks.

use super::*;
use supren_no_panic::no_panic;

impl Celeste2Game {
    // ── Init dispatch ───────────────────────────────────────────────

    // This dispatcher (and obj_update/obj_draw below) runs exactly one
    // per-type handler per call, but without a real call boundary they all
    // inline together into it regardless — each is marked
    // `#[inline(never)]` at its definition. See docs/stack-budget.md.
    #[no_panic]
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
            ObjType::Snowball => self.snowball_init(idx),
            _ => {}
        }
    }

    // ── Update dispatch ─────────────────────────────────────────────

    #[no_panic]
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

    #[no_panic]
    pub(crate) fn obj_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        match o.obj_type {
            ObjType::Player => self.player_draw(idx, p8),
            ObjType::Snowball => self.snowball_draw(idx, p8),
            ObjType::Checkpoint => self.checkpoint_draw(idx, p8),
            ObjType::Berry => self.berry_draw(idx, p8),
            ObjType::Crumble => self.crumble_draw(idx, p8),
            ObjType::GrapplePickup => self.grapple_pickup_draw(idx, p8),
            _ => {
                // default: draw sprite if valid
                if o.spr >= 0 {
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
    }

    // ── Spike init ──────────────────────────────────────────────────

    #[inline(never)]
    #[no_panic]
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

    #[inline(never)]
    #[no_panic]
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

    #[inline(never)]
    #[no_panic]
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

    #[inline(never)]
    #[no_panic]
    fn crumble_init(&mut self, idx: usize) {
        let o = &mut self.objects[idx];
        o.timer = 0;
        o.breaking = false;
        o.ox = o.x;
        o.oy = o.y;
    }

    #[inline(never)]
    #[no_panic]
    fn crumble_update(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let o = &mut self.objects[idx];
        if o.breaking {
            // Capped, not just incremented: if `can_respawn` keeps failing
            // (something parked on the tile), this branch re-runs every
            // frame forever — only the `> 90` comparison matters, so
            // holding at 91 is behavior-identical but keeps `timer` in
            // i16 range indefinitely instead of drifting off unbounded.
            if o.timer <= 90 {
                o.timer += 1;
            }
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

    /// Port of `crumble.draw`: always sprite 19 (`object.draw`, no
    /// alternate frames — this used to swap between 19/27/28, sprites
    /// that were never crumble frames at all in the first place; that
    /// mistake is what made "sprites 19/27/28 are patched from C1"
    /// look plausible, and the actual gfx-data fix then meant the swap
    /// showed whatever real, unrelated sprites live at 27/28). While
    /// breaking (`timer > 2`), a dithered dark overlay (`fillp` +
    /// `rectfill(_,_,_,_,1)` in the original) is drawn on top instead —
    /// `Pico8` has no `fillp`-aware fill, so this plots the same 4×4
    /// dither pattern directly with `pset`.
    #[inline(never)]
    #[no_panic]
    fn crumble_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        if o.spr < 0 {
            return;
        }
        p8.spr(
            o.spr as i32,
            o.x as i32,
            o.y as i32,
            1,
            1,
            o.flip_x,
            o.flip_y,
        );
        if o.timer > 2 {
            const PATTERN: u16 = 0b1010_0101_1010_0101;
            for row in 0..8i32 {
                for col in 0..8i32 {
                    let bit = 15 - ((row % 4) * 4 + (col % 4));
                    if (PATTERN >> bit) & 1 == 1 {
                        p8.pset(o.x as i32 + col, o.y as i32 + row, 1);
                    }
                }
            }
        }
    }

    // Springboard has no custom draw in the original (`object.lua`'s
    // `object.draw` — a plain single `spr` call — is all it ever used);
    // it falls through to `obj_draw`'s default-sprite-draw catch-all
    // above. A shadow effect was invented here that doesn't exist in the
    // original, on top of sprites 11/12 in `data/gfx.bin` being patched
    // in from Celeste 1's spring art (18/19) instead of Celeste 2's own —
    // both removed; `gfx.bin` now has the real sprites re-extracted from
    // `core.p8`'s own `__gfx__` section.

    // ── Checkpoint ──────────────────────────────────────────────────

    #[inline(never)]
    #[no_panic]
    fn checkpoint_init(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let cp_id = self.objects[idx].id as i32;
        if self.level_checkpoint == cp_id {
            let x = self.objects[idx].x;
            let y = self.objects[idx].y;
            self.create_object(ObjType::Player, x, y, p8);
        }
    }

    #[inline(never)]
    #[no_panic]
    fn checkpoint_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        if self.level_checkpoint == o.id as i32 {
            // Pole, then 7 rippling cloth columns (each a 1px-wide sspr
            // strip, offset by a per-column sine wave) — both `sspr` and
            // `time()` exist and work (see their own tests/impl), this
            // just never called them.
            p8.sspr(104, 0, 1, 8, o.x as i32, o.y as i32, 1, 8, false, false);
            p8.pal(2, 11);
            let time = self.time();
            for i in 1..=7 {
                let wave = p8_sin(-time * 2.0 + i as f32 * 0.25) * (i - 1) as f32 * 0.2;
                p8.sspr(
                    104 + i,
                    0,
                    1,
                    8,
                    o.x as i32 + i,
                    (o.y + wave) as i32,
                    1,
                    8,
                    false,
                    false,
                );
            }
            p8.pal_reset();
        } else {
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

    // ── Spawner ─────────────────────────────────────────────────────

    #[inline(never)]
    #[no_panic]
    fn spawner_init(&mut self, idx: usize, dir: i32) {
        let o = &mut self.objects[idx];
        o.timer = ((o.x as i32 / 8) % 32).max(0) as i16;
        o.dir = dir as i8;
        o.spr = -1;
    }

    #[inline(never)]
    #[no_panic]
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

    /// `hp` (bounces/hits before it's destroyed) defaults to 0 — with no
    /// init at all, every snowball spawned with 0 hp, so the very first
    /// hit (a wall, or the player bouncing on top — see
    /// `player_object_interactions`'s `hp -= 1; if hp <= 0 { destroyed
    /// }`) destroyed it immediately. This is the whole reason it looked
    /// like it "instantly disappeared" instead of surviving several hits.
    #[inline(never)]
    #[no_panic]
    fn snowball_init(&mut self, idx: usize) {
        self.objects[idx].hp = 6;
    }

    #[inline(never)]
    #[no_panic]
    fn snowball_update(&mut self, idx: usize, p8: &mut dyn Pico8) {
        if self.objects[idx].held {
            return;
        }
        // Only ever read via `<= 0` — floor instead of letting it drift
        // arbitrarily negative, so it fits in i8.
        self.objects[idx].thrown_timer = (self.objects[idx].thrown_timer - 1).max(-1);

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

        // apply movement — snowball has its own on_collide_x/on_collide_y
        // (bounce off walls, losing 1 hp per wall hit; bounce off floors/
        // fast falls too), not the generic move_x/move_y (which just
        // stop it dead on any collision — that's what made it look like
        // it never bounced off anything when thrown).
        if self.objects[idx].destroyed {
            return;
        }
        self.snowball_move_x(idx, p8);
        if self.objects[idx].destroyed {
            return;
        }
        self.snowball_move_y(idx, p8);

        // out of bounds
        if let Some(lev) = self.level()
            && self.objects[idx].y > lev.height as f32 * 8.0 + 24.0
        {
            self.objects[idx].destroyed = true;
        }
    }

    /// Port of `snowball.on_collide_x` (called from `object.move_x`'s
    /// collision path in the original). A corner-correct escape is tried
    /// first; failing that, a wall hit costs 1 hp (`hurt()`, destroying
    /// it at 0) and otherwise just reverses `speed_x` (dampened via the
    /// hp cost, not velocity — same 1:1 bounce speed as before the hit).
    #[no_panic]
    pub(crate) fn snowball_move_x(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let dx = self.objects[idx].speed_x;
        self.objects[idx].remainder_x += dx;
        let mx = p8_flr_i(self.objects[idx].remainder_x + 0.5);
        self.objects[idx].remainder_x -= mx as f32;

        let mxs = if mx > 0 { 1 } else { -1 };
        let mut remaining = mx;
        while remaining != 0 {
            if self.check_solid(idx, mxs as f32, 0.0) {
                let dir = sign(self.objects[idx].speed_x) as i32;
                if self.corner_correct(idx, dir, 0, 2, 1) {
                    return;
                }
                if self.snowball_hurt(idx, p8) {
                    return;
                }
                self.objects[idx].speed_x *= -1.0;
                self.objects[idx].remainder_x = 0.0;
                self.objects[idx].freeze = 1;
                self.psfx(17, p8);
                return;
            }
            self.objects[idx].x += mxs as f32;
            remaining -= mxs;
        }
    }

    /// Port of `snowball.on_collide_y`: a fast enough downward hit
    /// bounces (harder the faster it was falling); a slow hit or an
    /// upward hit (hitting a ceiling) just stops. Never costs hp — only
    /// wall hits do.
    #[no_panic]
    pub(crate) fn snowball_move_y(&mut self, idx: usize, p8: &mut dyn Pico8) {
        let dy = self.objects[idx].speed_y;
        self.objects[idx].remainder_y += dy;
        let my = p8_flr_i(self.objects[idx].remainder_y + 0.5);
        self.objects[idx].remainder_y -= my as f32;

        let mys = if my > 0 { 1 } else { -1 };
        let mut remaining = my;
        while remaining != 0 {
            if self.check_solid(idx, 0.0, mys as f32) {
                let speed_y = self.objects[idx].speed_y;
                if speed_y < 0.0 {
                    self.objects[idx].speed_y = 0.0;
                } else if speed_y >= 1.0 {
                    // PICO-8's `snowball.on_collide_y` really is a flat
                    // -1 (or -2 above 4), not scaled by impact speed —
                    // that part of the port is correct. In `f32`, that
                    // forms a mathematically exact, never-decaying loop:
                    // gravity re-accelerates back to +4 at a fixed rate,
                    // so it re-hits at exactly the same speed every time
                    // (confirmed by simulating it in plain float math —
                    // still hasn't settled after 300 frames). It settles
                    // fine on real hardware only because PICO-8 numbers
                    // are coarse 16.16 fixed-point, not `f32`/`f64`: its
                    // gravity constant 0.4 isn't exactly representable
                    // there (rounds to ~0.399994), and that tiny per-frame
                    // rounding error is enough to break the resonance
                    // (verified by re-simulating with actual 16.16
                    // fixed-point rounding: it settles within 0-1 hits).
                    // `f32` is *more* precise than the original engine,
                    // which is what breaks this specific formula. Rather
                    // than reproduce 16.16 fixed-point rounding just for
                    // this one spot, decaying the rebound by the impact
                    // speed (losing energy each hit, like a real bounce)
                    // reaches the same real-hardware end result — settled
                    // within 1-2 hits — by a different, simpler route.
                    let bounced = -speed_y * 0.6;
                    if bounced.abs() < 1.0 {
                        self.objects[idx].speed_y = 0.0;
                    } else {
                        self.objects[idx].speed_y = bounced;
                        self.psfx(17, p8);
                    }
                } else {
                    self.objects[idx].speed_y = 0.0;
                }
                self.objects[idx].remainder_y = 0.0;
                return;
            }
            self.objects[idx].y += mys as f32;
            remaining -= mys;
        }
    }

    /// Port of `snowball.hurt`: costs 1 hp, destroying it (with a sound)
    /// once depleted. Returns whether it was destroyed. `pub(crate)`
    /// since the player also calls this when bouncing on top of one —
    /// see `player_object_interactions`.
    #[no_panic]
    pub(crate) fn snowball_hurt(&mut self, idx: usize, p8: &mut dyn Pico8) -> bool {
        self.objects[idx].hp -= 1;
        if self.objects[idx].hp <= 0 {
            self.psfx(8, p8);
            self.objects[idx].destroyed = true;
            return true;
        }
        false
    }

    /// Port of `snowball.bounce_overlaps`: while the snowball is rolling
    /// (`speed_x != 0`), its own hitbox is temporarily widened (8px wide
    /// at x=0 -> 12px wide at x=-2) for this one check, making it easier
    /// to land a bounce on a moving snowball. The player-bounce check
    /// used to call the plain `overlaps` here, so a rolling snowball's
    /// generous bounce window never applied — you had to catch it as if
    /// it were standing still.
    #[no_panic]
    pub(crate) fn snowball_bounce_overlaps(
        &mut self,
        player_idx: usize,
        snowball_idx: usize,
    ) -> bool {
        if self.objects[snowball_idx].speed_x != 0.0 {
            let saved = self.objects[snowball_idx].hitbox;
            self.objects[snowball_idx].hitbox.w = 12;
            self.objects[snowball_idx].hitbox.x = -2;
            let ret = self.overlaps(player_idx, snowball_idx, 0.0, 0.0);
            self.objects[snowball_idx].hitbox = saved;
            ret
        } else {
            self.overlaps(player_idx, snowball_idx, 0.0, 0.0)
        }
    }

    #[inline(never)]
    #[no_panic]
    fn snowball_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        // shadow
        p8.pal(7, 1);
        p8.spr(o.spr as i32, o.x as i32, o.y as i32 + 1, 1, 1, false, false);
        p8.pal_reset();
        // main
        p8.spr(o.spr as i32, o.x as i32, o.y as i32, 1, 1, false, false);
    }

    // ── Springboard ─────────────────────────────────────────────────

    #[inline(never)]
    #[no_panic]
    fn springboard_update(&mut self, idx: usize, _p8: &mut dyn Pico8) {
        if self.objects[idx].held {
            return;
        }
        // See snowball_update — same floor, same reason.
        self.objects[idx].thrown_timer = (self.objects[idx].thrown_timer - 1).max(-1);

        // friction and gravity
        if self.check_solid(idx, 0.0, 1.0) {
            self.objects[idx].speed_x = appr(self.objects[idx].speed_x, 0.0, 1.0);
        } else {
            self.objects[idx].speed_x = appr(self.objects[idx].speed_x, 0.0, 0.2);
            self.objects[idx].speed_y = appr(self.objects[idx].speed_y, 4.0, 0.4);
        }

        // The generic `move_x`/`move_y` just zero the speed dead on a
        // collision (`object.lua`'s default) — springboard overrides
        // both (`on_collide_x`/`on_collide_y` in the original) to bounce
        // instead, which is the entire point of the object. Missing
        // that, a thrown/dropped springboard just stopped wherever it
        // hit something instead of springing off it.
        self.springboard_move_x(idx);
        self.springboard_move_y(idx);

        if let Some(lev) = self.level()
            && self.objects[idx].y > lev.height as f32 * 8.0 + 24.0
        {
            self.objects[idx].destroyed = true;
        }
    }

    /// Springboard's `on_collide_x`: bounces back (dampened), instead of
    /// `move_x`'s default of stopping dead.
    #[no_panic]
    fn springboard_move_x(&mut self, idx: usize) {
        let dx = self.objects[idx].speed_x;
        self.objects[idx].remainder_x += dx;
        let mx = p8_flr_i(self.objects[idx].remainder_x + 0.5);
        self.objects[idx].remainder_x -= mx as f32;

        let mxs = if mx > 0 { 1 } else { -1 };
        let mut remaining = mx;
        while remaining != 0 {
            if self.check_solid(idx, mxs as f32, 0.0) {
                self.objects[idx].speed_x *= -0.2;
                self.objects[idx].remainder_x = 0.0;
                self.objects[idx].freeze = 1;
                return;
            }
            self.objects[idx].x += mxs as f32;
            remaining -= mxs;
        }
    }

    /// Springboard's `on_collide_y`: bounces off a fast enough downward
    /// hit, otherwise just stops (upward hits always just stop) — instead
    /// of `move_y`'s default of stopping dead either way.
    #[no_panic]
    fn springboard_move_y(&mut self, idx: usize) {
        let dy = self.objects[idx].speed_y;
        self.objects[idx].remainder_y += dy;
        let my = p8_flr_i(self.objects[idx].remainder_y + 0.5);
        self.objects[idx].remainder_y -= my as f32;

        let mys = if my > 0 { 1 } else { -1 };
        let mut remaining = my;
        while remaining != 0 {
            if self.check_solid(idx, 0.0, mys as f32) {
                if self.objects[idx].speed_y < 0.0 {
                    self.objects[idx].speed_y = 0.0;
                } else if self.objects[idx].speed_y >= 2.0 {
                    self.objects[idx].speed_y *= -0.4;
                } else {
                    self.objects[idx].speed_y = 0.0;
                }
                self.objects[idx].remainder_y = 0.0;
                self.objects[idx].speed_x *= 0.5;
                return;
            }
            self.objects[idx].y += mys as f32;
            remaining -= mys;
        }
    }

    // ── Bridge ──────────────────────────────────────────────────────

    #[inline(never)]
    #[no_panic]
    fn bridge_update(&mut self, idx: usize) {
        if self.objects[idx].falling {
            self.objects[idx].y += 3.0;
        }
    }

    // ── Berry ───────────────────────────────────────────────────────

    #[inline(never)]
    #[no_panic]
    fn berry_update(&mut self, idx: usize, p8: &mut dyn Pico8) {
        if self.objects[idx].collected {
            self.objects[idx].timer += 1;
            if self.objects[idx].timer > 5 {
                self.objects[idx].y -= 0.2;
            }
            self.objects[idx].destroyed = self.objects[idx].timer > 30;
        } else if self.objects[idx].berry_player >= 0 {
            // Eases toward the player (not an instant grab/snap) — only
            // actually finalized (counted, and switching to the "1000"
            // score-popup draw) once the player lands, reaches the level
            // edge, or grabs a different berry first (superseding this
            // one). `player_object_interactions`'s touch just attaches it
            // here; this is what the original calls "collecting" it.
            let player_idx = self.objects[idx].berry_player as usize;
            let Some(&Object { x: px, y: py, .. }) = self.objects.get(player_idx) else {
                return;
            };
            self.objects[idx].x += (px - self.objects[idx].x) / 8.0;
            self.objects[idx].y += (py - 4.0 - self.objects[idx].y) / 8.0;
            // Only ever read via `> 0` — floor instead of letting it
            // drift arbitrarily negative (e.g. a very long follow phase
            // that never grounds/edges/supersedes), so it fits in i8.
            self.objects[idx].flash = (self.objects[idx].flash - 1).max(-1);

            let grounded = self.check_solid(player_idx, 0.0, 1.0) && self.player.state != 99;
            if grounded {
                self.objects[idx].ground += 1;
            } else {
                self.objects[idx].ground = 0;
            }

            let at_edge = self
                .level()
                .is_some_and(|lev| px > lev.width as f32 * 8.0 - 7.0);
            let superseded = self.player.last_berry != idx as i16;
            if self.objects[idx].ground > 3 || at_edge || superseded {
                self.psfx(8, p8);
                let berry_id = self.objects[idx].id as i32;
                self.mark_collected(berry_id);
                self.berry_count += 1;
                self.objects[idx].collected = true;
                self.objects[idx].timer = 0;
            }
        }
    }

    #[inline(never)]
    #[no_panic]
    fn berry_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        if o.timer < 5 {
            self.grapple_pickup_draw(idx, p8);
            if o.flash > 0 {
                // Original also draws an expanding ring (`circ`, outline
                // only, radius `flash*3`) around this — the `Pico8` trait
                // only has `circfill` (filled) so far, so just the solid
                // dot for now.
                p8.circfill(o.x as i32 + 4, o.y as i32 + 4, 5, 7);
            }
        } else {
            p8.print("1000", o.x as i32 - 4, o.y as i32 + 1, 8);
            let flash_color = if o.timer % 4 < 2 { 7 } else { 14 };
            p8.print("1000", o.x as i32 - 4, o.y as i32, flash_color);
        }
    }

    // ── Grapple Pickup ──────────────────────────────────────────────

    #[inline(never)]
    #[no_panic]
    fn grapple_pickup_draw(&self, idx: usize, p8: &mut dyn Pico8) {
        let o = &self.objects[idx];
        let bob = p8_sin(self.time()) * 2.0;
        p8.spr(
            o.spr as i32,
            o.x as i32,
            (o.y + bob) as i32,
            1,
            1,
            o.flip_x,
            o.flip_y,
        );
    }
}
