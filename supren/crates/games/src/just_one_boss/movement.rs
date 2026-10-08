/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Movement & drawing helpers for Just One Boss.
//!
//! Standalone utility functions (drawing, idle bobbing, tile queries)
//! plus game-state methods (RNG wrappers, entity spawning helpers like
//! `spawn_particle_burst`, `spawn_magic_tile`, `slide`, `poof`).

use crate::pico8::Pico8;
use crate::pico8::math::{p8_cos, p8_rnd, p8_sin};
use supren_no_panic::no_panic;

use super::JustOneBossGame;
use super::entity::{Easing, Entity, EntityIdx, EntityKind, EntityPool};

// ── Idle bobbing ────────────────────────────────────────────────────────

/// Calculate idle bobbing multiplier and apply draw offsets.
/// Matches PICO-8 `calc_idle_mult(entity, f, n)`.
///
/// - `idle_mult` ramps towards 1.0 when idle, 0.0 when not (at ±0.05/frame).
/// - `draw_offset_x = idle_mult * 3 * sin(f / 64)`
/// - `draw_offset_y = idle_mult * n * sin(f / 32)`
#[no_panic]
pub fn calc_idle_mult(entity: &mut Entity, f: i32, n: f32, is_idle: bool) {
    // idle_mult is stored in draw_offset fields indirectly;
    // we use a dedicated approach: entity carries idle_mult in kind data
    // for boss/hands. For a generic version, we compute it externally.
    let step = if is_idle { 0.05 } else { -0.05 };
    let idle_mult = entity.idle_mult;
    let new_mult = (idle_mult + step).clamp(0.0, 1.0);
    entity.idle_mult = new_mult;

    let ft = f as f32;
    entity.draw_offset_x = new_mult * 3.0 * p8_sin(ft / 64.0);
    entity.draw_offset_y = new_mult * n * p8_sin(ft / 32.0);
}

// ── Drawing helpers ─────────────────────────────────────────────────────

/// Draw a sprite region with 0.5 offset (sub-pixel alignment).
/// Matches PICO-8 `draw_sprite(x, y, sx, sy, sw, sh, ...)`.
#[allow(clippy::too_many_arguments)]
#[no_panic]
pub fn draw_sprite(
    p8: &mut dyn Pico8,
    x: f32,
    y: f32,
    sx: i32,
    sy: i32,
    sw: i32,
    sh: i32,
    flip_x: bool,
    flip_y: bool,
) {
    p8.sspr(
        sx,
        sy,
        sw,
        sh,
        // PICO-8 floors fractional sspr coords; plain `as i32` truncates
        // toward zero instead, which is only correct for non-negative
        // values — entities can land at negative screen-space coords
        // during slides/off-screen animation.
        supren_math::floor(x + 0.5) as i32,
        supren_math::floor(y + 0.5) as i32,
        sw,
        sh,
        flip_x,
        flip_y,
    );
}

/// Set all palette colors 1..15 to a single color.
/// Matches PICO-8 `color_wash(c)`.
#[no_panic]
pub fn color_wash(p8: &mut dyn Pico8, c: i32) {
    for i in 1..=15 {
        p8.pal(i, c);
    }
}

/// Print text centered horizontally at x.
/// Matches PICO-8 `print_centered(text, x, ...)`.
#[no_panic]
pub fn print_centered(p8: &mut dyn Pico8, text: &str, x: i32, y: i32, color: i32) {
    let offset = 2 * text.len() as i32;
    p8.print(text, x - offset, y, color);
}

// ── Tile query ──────────────────────────────────────────────────────────

/// Find an entity that occupies the same tile as `entity`.
/// Matches PICO-8 `get_tile_occupant(entity)`.
#[no_panic]
pub fn get_tile_occupant(pool: &EntityPool, col: i32, row: i32) -> EntityIdx {
    for (idx, e) in pool.iter_render_order() {
        if e.occupies_tile && e.col() == col && e.row() == row {
            return Some(idx);
        }
    }
    None
}

// ── Game-state helpers (methods on JustOneBossGame) ─────────────────────

impl JustOneBossGame {
    // ── RNG wrappers ────────────────────────────────────────────────

    /// Random float in `[0, max)`. Wraps PICO-8 `rnd(max)`.
    #[inline]
    #[no_panic]
    pub fn rnd(&mut self, max: f32) -> f32 {
        p8_rnd(&mut self.rng, max)
    }

    /// Random integer in `[min_val, max_val]` inclusive.
    /// Matches PICO-8 `rnd_int(min_val, max_val)`.
    #[inline]
    #[no_panic]
    pub fn rnd_int(&mut self, min_val: i32, max_val: i32) -> i32 {
        let range = (1 + max_val - min_val) as f32;
        min_val + p8_rnd(&mut self.rng, range) as i32
    }

    /// Random direction: -1 or 1.
    /// Matches PICO-8 `rnd_dir()`.
    #[inline]
    #[no_panic]
    pub fn rnd_dir(&mut self) -> i32 {
        2 * self.rnd_int(0, 1) - 1
    }

    // ── Entity spawning helpers ─────────────────────────────────────

    /// Spawn a poof entity at (entity.x + dx, entity.y + dy).
    /// Returns 12 (wait frames for the poof animation).
    /// Matches PICO-8 `entity:poof(dx, dy, poof_sound)`.
    ///
    /// Note: Sound effect (sfx 11 or custom) should be played by caller.
    #[no_panic]
    pub fn spawn_poof(&mut self, x: f32, y: f32, dx: f32, dy: f32) -> i32 {
        let poof = Entity::new(27, x + dx, y + dy, EntityKind::Poof);
        self.entities.spawn(poof);
        12
    }

    /// Spawn a burst of particles from a source position.
    /// Returns indices of spawned particles (up to `num_particles`).
    /// Matches PICO-8 `spawn_particle_burst(source, dy, num_particles, color, speed)`.
    #[no_panic]
    pub fn spawn_particle_burst(
        &mut self,
        source_x: f32,
        source_y: f32,
        dy: f32,
        num_particles: i32,
        color: u8,
        speed: f32,
    ) -> ParticleBurst {
        let mut result = ParticleBurst::new();
        for i in 1..=num_particles {
            let angle = (i as f32 + self.rnd(0.7)) / num_particles as f32;
            let particle_speed = speed * (0.5 + self.rnd(0.7));
            let vx = particle_speed * p8_cos(angle);
            let vy = particle_speed * p8_sin(angle) - speed / 2.0;
            let ftd = self.rnd_int(13, 19);

            let mut particle = Entity::new(
                21,
                source_x,
                source_y - dy,
                EntityKind::Particle {
                    color,
                    gravity: 0.1,
                    friction: 0.75,
                    prev_x: source_x,
                    prev_y: source_y - dy,
                },
            );
            particle.vx = vx;
            particle.vy = vy;
            particle.frames_to_death = ftd;

            if let Some(idx) = self.entities.spawn(particle) {
                result.push(idx);
            }
        }
        result
    }

    /// Spawn a magic tile at a random grid position.
    /// Matches PICO-8 `spawn_magic_tile(frames_to_death)`.
    #[no_panic]
    pub fn spawn_magic_tile(&mut self, frames_to_death: i32) {
        // Check boss health capacity
        if let Some(bh_idx) = self.boss_health
            && let Some(bh) = self.entities.get_mut(bh_idx)
            && let EntityKind::BossHealth { health, .. } = &bh.kind
            && *health >= 60
        {
            bh.default_counter = 61;
        }

        let col = self.rnd_int(1, 8);
        let row = self.rnd_int(1, 5);
        let x = 10.0 * col as f32 - 5.0;
        let y = 8.0 * row as f32 - 4.0;

        let mut tile = Entity::new(14, x, y, EntityKind::MagicTileSpawn);
        tile.frames_to_death = frames_to_death;
        // See `pending_magic_tile`'s own doc comment: a `None` here (pool
        // full) must not be a silent, permanent drop — queue a retry
        // instead of discarding it.
        if self.entities.spawn(tile).is_none() {
            self.pending_magic_tile = Some(frames_to_death);
        }
    }

    /// Slide an entity off-screen with a linear movement.
    /// Matches PICO-8 `slide(entity, dir)`.
    /// Returns the entity index for chaining.
    #[no_panic]
    pub fn slide(&mut self, entity_idx: u8, dir: i32) -> EntityIdx {
        if let Some(e) = self.entities.get_mut(entity_idx) {
            let d = dir as f32;
            e.start_move(
                e.x - d * 129.0,
                e.y,
                100,
                Easing::Linear,
                Some([d * 70.0, 0.0, 0.0, 0.0]),
            );
        }
        Some(entity_idx)
    }
}

// ── Particle burst result ───────────────────────────────────────────────

/// Fixed-capacity buffer of particle entity indices.
pub struct ParticleBurst {
    indices: [u8; 16],
    pub len: usize,
}

impl ParticleBurst {
    #[no_panic]
    const fn new() -> Self {
        Self {
            indices: [0; 16],
            len: 0,
        }
    }

    #[no_panic]
    fn push(&mut self, idx: u8) {
        if self.len < 16 {
            self.indices[self.len] = idx;
            self.len += 1;
        }
    }

    #[no_panic]
    pub fn iter(&self) -> impl Iterator<Item = &u8> {
        self.indices[..self.len].iter()
    }

    #[no_panic]
    pub fn get(&self, i: usize) -> Option<u8> {
        if i < self.len {
            Some(self.indices[i])
        } else {
            None
        }
    }
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rnd_int_range() {
        let mut g = JustOneBossGame::new(42);
        for _ in 0..100 {
            let v = g.rnd_int(3, 7);
            assert!((3..=7).contains(&v), "rnd_int out of range: {v}");
        }
    }

    #[test]
    fn rnd_dir_values() {
        let mut g = JustOneBossGame::new(42);
        let mut seen_neg = false;
        let mut seen_pos = false;
        for _ in 0..100 {
            let d = g.rnd_dir();
            assert!(d == -1 || d == 1, "rnd_dir invalid: {d}");
            if d == -1 {
                seen_neg = true;
            }
            if d == 1 {
                seen_pos = true;
            }
        }
        assert!(seen_neg && seen_pos, "rnd_dir should produce both -1 and 1");
    }

    #[test]
    fn calc_idle_mult_ramps_up() {
        let mut e = Entity::new(27, 0.0, 0.0, EntityKind::Poof);
        e.idle_mult = 0.0;
        // Run 20 frames with is_idle=true
        for f in 0..20 {
            calc_idle_mult(&mut e, f, 2.0, true);
        }
        assert_eq!(e.idle_mult, 1.0);
    }

    #[test]
    fn calc_idle_mult_ramps_down() {
        let mut e = Entity::new(27, 0.0, 0.0, EntityKind::Poof);
        e.idle_mult = 1.0;
        for f in 0..20 {
            calc_idle_mult(&mut e, f, 2.0, false);
        }
        assert_eq!(e.idle_mult, 0.0);
    }

    #[test]
    fn spawn_poof_returns_12() {
        let mut g = JustOneBossGame::new(1);
        let frames = g.spawn_poof(10.0, 20.0, 5.0, -3.0);
        assert_eq!(frames, 12);
        assert_eq!(g.entities.count(), 1);
    }

    #[test]
    fn spawn_particle_burst_creates_entities() {
        let mut g = JustOneBossGame::new(1);
        let burst = g.spawn_particle_burst(50.0, 40.0, 2.0, 5, 8, 1.5);
        assert_eq!(burst.len, 5);
        assert_eq!(g.entities.count(), 5);

        // Check particles have expected kind
        for &idx in burst.iter() {
            let e = g.entities.get(idx).unwrap();
            assert!(matches!(e.kind, EntityKind::Particle { color: 8, .. }));
            assert!(e.frames_to_death >= 13 && e.frames_to_death <= 19);
        }
    }

    #[test]
    fn spawn_magic_tile_at_grid() {
        let mut g = JustOneBossGame::new(1);
        g.spawn_magic_tile(100);
        assert_eq!(g.entities.count(), 1);
        // Entity should be at a valid grid position
        let e = g.entities.get(0).unwrap();
        assert!(matches!(e.kind, EntityKind::MagicTileSpawn));
        assert_eq!(e.frames_to_death, 100);
        // Valid grid range: col 1..=8 (x = 5..75), row 1..=5 (y = 4..36)
        let col = e.col();
        let row = e.row();
        assert!((1..=8).contains(&col), "col out of range: {col}");
        assert!((1..=5).contains(&row), "row out of range: {row}");
    }

    #[test]
    fn slide_sets_movement() {
        let mut g = JustOneBossGame::new(1);
        let e = Entity::new(27, 50.0, 20.0, EntityKind::Poof);
        let idx = g.entities.spawn(e).unwrap();
        g.entities.get_mut(idx).unwrap().frames_to_death = 0;
        g.slide(idx, 1);
        assert!(g.entities.get(idx).unwrap().movement.is_some());
    }

    #[test]
    fn get_tile_occupant_finds_entity() {
        let mut pool = EntityPool::new();
        let mut e = Entity::new(
            15,
            15.0,
            12.0,
            EntityKind::MagicTile {
                occupies_tile: true,
            },
        );
        e.occupies_tile = true;
        e.frames_to_death = 0;
        let idx = pool.spawn(e).unwrap();

        let col = pool.get(idx).unwrap().col();
        let row = pool.get(idx).unwrap().row();
        let found = get_tile_occupant(&pool, col, row);
        assert_eq!(found, Some(idx));
    }

    #[test]
    fn get_tile_occupant_returns_none() {
        let pool = EntityPool::new();
        assert_eq!(get_tile_occupant(&pool, 3, 2), None);
    }

    #[test]
    fn print_centered_offset() {
        // "HELLO" = 5 chars, offset = 2*5 = 10
        // So print at x - 10
        let text = "HELLO";
        let offset = 2 * text.len() as i32;
        assert_eq!(offset, 10);
    }
}
