/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Particle and trail pools — port of `engine/particlesystem.lua`.
//!
//! `num_particles_in_pool = 300`, `num_trails_in_pool = 50`.
//! Both pools use the same `get_from_pool` scan (first inactive slot,
//! falling back to the last slot when every slot is active — the source
//! silently reuses the last entry rather than returning `nil`).

use super::entity;
use crate::pico8::Pico8;
use crate::pico8::math::{Pico8Rng, p8_cos, p8_rnd, p8_sin};
use supren_no_panic::no_panic;

pub const PARTICLE_POOL_SIZE: usize = 300;
pub const TRAIL_POOL_SIZE: usize = 50;

// ── Particle ─────────────────────────────────────────────────────────

/// `create_particle()` — `{x,y,vx,vy,df,r,rf,c,lt,active}`.
#[derive(Clone, Copy, Debug)]
struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    /// Drag factor: velocity is multiplied by this each frame.
    df: f32,
    /// Current radius.
    r: f32,
    /// Radius factor: radius is multiplied by this each frame.
    rf: f32,
    /// PICO-8 color index.
    c: u8,
    /// Remaining lifetime in frames.
    lt: i32,
    active: bool,
}

impl Default for Particle {
    #[no_panic]
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            df: 1.0,
            r: 0.0,
            rf: 0.0,
            c: 0,
            lt: 0,
            active: false,
        }
    }
}

pub struct ParticlePool {
    pool: [Particle; PARTICLE_POOL_SIZE],
}

impl ParticlePool {
    /// # Safety
    /// `destination` must be valid for writes and aligned, and hold no live
    /// value. Every field is written before this returns.
    #[no_panic]
    pub unsafe fn init(destination: *mut Self) {
        unsafe {
            for i in 0..PARTICLE_POOL_SIZE {
                core::ptr::addr_of_mut!((*destination).pool[i]).write(Particle::default());
            }
        }
    }

    #[no_panic]
    pub fn new() -> Self {
        Self {
            pool: [Particle::default(); PARTICLE_POOL_SIZE],
        }
    }

    #[no_panic]
    pub fn reset(&mut self) {
        for particle in &mut self.pool {
            *particle = Particle::default();
        }
    }

    /// `particle_pool:get_from_pool()` — first inactive slot; falls back
    /// to the last slot if every slot is in use.
    #[no_panic]
    fn get_slot(&mut self) -> &mut Particle {
        let idx = self
            .pool
            .iter()
            .position(|p| !p.active)
            .unwrap_or(PARTICLE_POOL_SIZE - 1)
            .min(PARTICLE_POOL_SIZE - 1);
        &mut self.pool[idx]
    }

    /// `update_particles()`.
    #[no_panic]
    pub fn update(&mut self) {
        for p in &mut self.pool {
            if p.active {
                p.vx *= p.df;
                p.vy *= p.df;
                p.r *= p.rf;
                p.x += p.vx;
                p.y += p.vy;
                p.lt -= 1;
                if p.lt <= 0 {
                    p.active = false;
                }
            }
        }
    }

    /// `draw_particles()` — `circfill(x, y, r, c)` for each active
    /// particle; coordinates are world-space, camera shake is applied
    /// the same way `draw_entity` does (subtract offset).
    #[no_panic]
    pub fn draw(&self, screen: &mut impl Pico8, cam_x: f32, cam_y: f32) {
        for p in &self.pool {
            if p.active {
                screen.circfill(
                    supren_math::round(p.x - cam_x) as i32,
                    supren_math::round(p.y - cam_y) as i32,
                    supren_math::round(p.r) as i32,
                    p.c as i32,
                );
            }
        }
    }

    /// `standard_particle_burst(x, y, c)` —
    /// `particle_burst(x, y, "10,7,12,0.7,3,0.9,8,25", c)`.
    #[no_panic]
    pub fn burst(&mut self, rng: &mut Pico8Rng, x: f32, y: f32, c: u8) {
        self.burst_ex(rng, x, y, 10, 7.0, 12.0, 0.7, 3.0, 0.9, c, 25);
    }

    /// `particle_burst(x, y, args, c2)`.
    #[allow(clippy::too_many_arguments)]
    #[no_panic]
    pub fn burst_ex(
        &mut self,
        rng: &mut Pico8Rng,
        x: f32,
        y: f32,
        num: u8,
        minspd: f32,
        maxspd: f32,
        df: f32,
        r: f32,
        rf: f32,
        c: u8,
        lt: i32,
    ) {
        for _ in 0..num {
            let radius = minspd + p8_rnd(rng, maxspd - minspd);
            let angle = p8_rnd(rng, 1.0);
            let vx = radius * p8_cos(angle);
            let vy = radius * p8_sin(angle);
            let p = self.get_slot();
            *p = Particle {
                x,
                y,
                vx,
                vy,
                df,
                r,
                rf,
                c,
                lt,
                active: true,
            };
        }
    }

    /// `particle_charge(x, y, num, cr, spd, r, rf, c, lt)` — particles
    /// spawned in a ring at radius `[cr/2, cr]` around `(x, y)`,
    /// velocity aimed inward at `spd`.
    #[allow(clippy::too_many_arguments)]
    #[no_panic]
    pub fn charge_ex(
        &mut self,
        rng: &mut Pico8Rng,
        x: f32,
        y: f32,
        num: u8,
        cr: f32,
        spd: f32,
        r: f32,
        rf: f32,
        c: u8,
        lt: i32,
    ) {
        for _ in 0..num {
            let radius = p8_rnd(rng, cr / 2.0) + cr / 2.0;
            let angle = p8_rnd(rng, 1.0);
            let dx = radius * p8_cos(angle);
            let dy = radius * p8_sin(angle);
            let (vx, vy) = entity::clamp_vec_to_length(-dx, -dy, spd);
            let p = self.get_slot();
            *p = Particle {
                x: x + dx,
                y: y + dy,
                vx,
                vy,
                df: 1.0,
                r,
                rf,
                c,
                lt,
                active: true,
            };
        }
    }

    /// `standard_particle_charge(x, y, c)` —
    /// `particle_charge(x, y, 10, 16, 2, 3, 0.8, c, 10)`.
    #[no_panic]
    pub fn charge(&mut self, rng: &mut Pico8Rng, x: f32, y: f32, c: u8) {
        self.charge_ex(rng, x, y, 10, 16.0, 2.0, 3.0, 0.8, c, 10);
    }
}

impl Default for ParticlePool {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

// ── Trail ─────────────────────────────────────────────────────────────

/// `create_trail()` — copies a sprite's appearance and fades by lifetime.
/// Drawn at `(x-4, y-4)` (centered, same as `trail:draw`'s `spr(...,-4,-4)`).
#[derive(Clone, Copy, Debug, Default)]
struct Trail {
    x: f32,
    y: f32,
    spr: i32,
    flip: bool,
    /// Remaining frames — decremented each tick; deactivated when `lt < 0`
    /// (matches `new_gameobject`'s own `update_lt`: `lt < 0` not `<= 0`).
    lt: f32,
    active: bool,
}

pub struct TrailPool {
    pool: [Trail; TRAIL_POOL_SIZE],
}

impl TrailPool {
    /// # Safety
    /// `destination` must be valid for writes and aligned, and hold no live
    /// value. Every field is written before this returns.
    #[no_panic]
    pub unsafe fn init(destination: *mut Self) {
        unsafe {
            for i in 0..TRAIL_POOL_SIZE {
                core::ptr::addr_of_mut!((*destination).pool[i]).write(Trail::default());
            }
        }
    }

    #[no_panic]
    pub fn new() -> Self {
        Self {
            pool: [Trail::default(); TRAIL_POOL_SIZE],
        }
    }

    #[no_panic]
    pub fn reset(&mut self) {
        for trail in &mut self.pool {
            *trail = Trail::default();
        }
    }

    #[no_panic]
    fn get_slot(&mut self) -> &mut Trail {
        let mut idx = TRAIL_POOL_SIZE - 1;
        for (i, t) in self.pool.iter().enumerate() {
            if !t.active {
                idx = i;
                break;
            }
        }
        &mut self.pool[idx]
    }

    /// `update_lt()` for each trail — mirrors `new_gameobject`'s
    /// `if gm.lt then gm.lt = gm.lt - 1; if gm.lt < 0 then gm.active = false`.
    #[no_panic]
    pub fn update(&mut self) {
        for t in &mut self.pool {
            if t.active {
                t.lt -= 1.0;
                if t.lt < 0.0 {
                    t.active = false;
                }
            }
        }
    }

    /// `trail:draw()` — `spr(trail.spr, trail.x-4, trail.y-4, 1, 1, trail.flip, false)`.
    #[no_panic]
    pub fn draw(&self, screen: &mut impl Pico8, cam_x: f32, cam_y: f32) {
        for t in &self.pool {
            if t.active {
                let sx = crate::pico8::math::p8_flr_i(t.x - cam_x);
                let sy = crate::pico8::math::p8_flr_i(t.y - cam_y);
                screen.spr(t.spr, sx - 4, sy - 4, 1, 1, t.flip, false);
            }
        }
    }

    /// `trail:spawn(obj, x, y, lt)`.
    #[no_panic]
    fn spawn(&mut self, spr: i32, flip: bool, x: f32, y: f32, lt: f32) {
        let t = self.get_slot();
        *t = Trail {
            x,
            y,
            spr,
            flip,
            lt,
            active: true,
        };
    }

    /// `trail_from_to(obj, x1, y1, x2, y2, num, lt)` — `lt` defaults to `10`
    /// when omitted; trails are placed at evenly-spaced positions between
    /// `(x1,y1)` and `(x2,y2)` with lifetimes proportional to their position.
    #[allow(clippy::too_many_arguments)]
    #[no_panic]
    pub fn from_to(
        &mut self,
        spr: i32,
        flip: bool,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        num: u8,
        lt: i32,
    ) {
        let n = num as f32;
        for k in 1..=num {
            let kf = k as f32;
            let x = x1 + kf / n * (x2 - x1);
            let y = y1 + kf / n * (y2 - y1);
            let trail_lt = lt as f32 * (0.5 + kf / n);
            self.spawn(spr, flip, x, y, trail_lt);
        }
    }

    /// `trail_on_interval(gm, 0, lt)` — interval=0 spawns every frame;
    /// used for the sword entity's per-frame trail points. Caller passes
    /// the 6 pre-computed arm positions from `tick_sword`.
    #[no_panic]
    pub fn sword_trail(&mut self, spr: i32, flip: bool, positions: [(f32, f32); 6], lt: i32) {
        for (x, y) in positions {
            self.spawn(spr, flip, x, y, lt as f32);
        }
    }
}

impl Default for TrailPool {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pico8::math::Pico8Rng;

    fn rng() -> Pico8Rng {
        Pico8Rng { lo: 1, hi: 1 }
    }

    #[test]
    fn burst_activates_particles() {
        let mut pool = ParticlePool::new();
        let mut r = rng();
        pool.burst(&mut r, 64.0, 64.0, 8);
        let active = pool.pool.iter().filter(|p| p.active).count();
        assert_eq!(active, 10, "standard_particle_burst spawns 10 particles");
    }

    #[test]
    fn charge_activates_particles_aimed_inward() {
        let mut pool = ParticlePool::new();
        let mut r = rng();
        pool.charge(&mut r, 64.0, 64.0, 8);
        let active = pool.pool.iter().filter(|p| p.active).count();
        assert_eq!(active, 10, "standard_particle_charge spawns 10 particles");
        // Every charged particle should start outside the center and move inward.
        for p in pool.pool.iter().filter(|p| p.active) {
            let dot = (64.0 - p.x) * p.vx + (64.0 - p.y) * p.vy;
            assert!(dot >= 0.0, "charge particle must move toward center");
        }
    }

    #[test]
    fn update_ages_and_deactivates() {
        let mut pool = ParticlePool::new();
        let mut r = rng();
        pool.burst_ex(&mut r, 64.0, 64.0, 1, 0.0, 0.0, 1.0, 1.0, 1.0, 8, 3);
        pool.update(); // lt 3→2
        assert!(pool.pool[0].active);
        pool.update(); // lt 2→1
        assert!(pool.pool[0].active);
        pool.update(); // lt 1→0 → deactivate
        assert!(
            !pool.pool[0].active,
            "particle must deactivate when lt reaches 0"
        );
    }

    #[test]
    fn get_slot_falls_back_to_last_when_all_active() {
        let mut pool = ParticlePool::new();
        // Fill every slot.
        for p in &mut pool.pool {
            p.active = true;
            p.lt = 99;
        }
        // Marking last slot with a sentinel x to verify the fallback.
        pool.pool[PARTICLE_POOL_SIZE - 1].x = 999.0;
        let slot = pool.get_slot();
        assert_eq!(slot.x, 999.0, "fallback must be the last slot");
    }

    #[test]
    fn trail_from_to_spawns_correct_count() {
        let mut pool = TrailPool::new();
        pool.from_to(1, false, 0.0, 0.0, 64.0, 64.0, 8, 10);
        let active = pool.pool.iter().filter(|t| t.active).count();
        assert_eq!(active, 8);
    }

    #[test]
    fn trail_update_deactivates_expired() {
        let mut pool = TrailPool::new();
        pool.pool[0] = Trail {
            lt: 0.0,
            active: true,
            ..Trail::default()
        };
        pool.update(); // lt 0→-1 → active = false
        assert!(!pool.pool[0].active);
    }
}
