/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `Projectile` — verbatim port of `balmung.lua`'s `Projectile()` base
//! constructor (balmung.lua:382-461). Kept as its own type + list
//! (mirroring the source's separate `projectiles` table, balmung.lua:537),
//! not folded into `Mob`/`mobs` — see the port plan's Architecture
//! Mapping for why.
//!
//! **Scope note** (same as `mob.rs`): only `Projectile()`'s own base
//! fields are here. The boss-specific projectile constructors seen
//! elsewhere in the source (`Blast`, `LineBlast`/`LineBlast2`,
//! `RisingArrow`/`FallingArrow`, ...) aren't read/ported yet — their
//! kinds and any extra fields they need land in phase 5b alongside the
//! bosses that spawn them.
//!
//! **`projectile_update`/`projectile_draw`** (balmung.lua:390-458,
//! phase 7) are the base `Projectile.Update`/`.Draw` every kind shares
//! (movement, wall collision, life countdown, player-hit resolution) —
//! ported alongside the game-state-machine phase since that's the
//! first point anything actually drives a `projectiles` list frame by
//! frame. `OnPlayerHit`'s own `HitEffect`/`sfx` spawn isn't done inside
//! `projectile_update` itself (it has no `Effect`-spawning capability
//! of its own, matching every other `*_update` in this project) — the
//! caller spawns one when `ProjectileHitEvent::blocked` is `false`.

use super::data;
use super::mob::Mob;
use super::tic80::Tic80;
use super::util;
use supren_no_panic::no_panic;

/// Which behavior a `Projectile` has. Only the plain player/enemy shot
/// (`Projectile`/`FireAtPoint`/`FireAtPlayer`, balmung.lua:382-474) and
/// `Blast` (balmung.lua:1516-1526, `Sentinel`'s line-attack impact) are
/// ported so far — see the module doc's scope note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectileKind {
    Basic,
    /// Constructor/draw logic lives in `enemies.rs` (the only current
    /// spawner), not here.
    Blast,
}

/// balmung.lua:382-461 `Projectile(x,y,dx,dy)`.
pub struct Projectile {
    pub kind: ProjectileKind,
    pub x: f32,
    pub y: f32,
    pub dx: f32,
    pub dy: f32,
    pub w: u8,
    pub h: u8,
    pub life: i32,
    /// balmung.lua:384 `s.dir=atan(dx,dy)` — computed once at spawn,
    /// used only for `Draw`'s `spr45c` rotation, not re-derived per
    /// frame even as `dx`/`dy` might change (they don't, for the base
    /// projectile — a straight shot).
    pub dir: u8,
    pub sprite: i32,
    pub collide_walls: bool,
    pub can_block: bool,
    pub damage: i32,
    /// Starts `true`: a projectile that spawns already overlapping a
    /// solid tile (or the wall it was fired *from*) doesn't die on
    /// contact until it's had a chance to clear that tile at least
    /// once (`s.phantom=false` the first update that finds it clear —
    /// balmung.lua:396-405).
    pub phantom: bool,
}

impl Projectile {
    /// balmung.lua:382-389 — `dir` is computed the same way the source's
    /// own constructor does it (`s.dir=atan(dx,dy)`, line 384), not left
    /// to the caller.
    #[no_panic]
    pub fn new(x: f32, y: f32, dx: f32, dy: f32) -> Self {
        Self {
            kind: ProjectileKind::Basic,
            x,
            y,
            dx,
            dy,
            w: 8,
            h: 8,
            life: 1000,
            dir: util::atan(dx, dy),
            sprite: 288,
            collide_walls: true,
            can_block: true,
            damage: 10,
            phantom: true,
        }
    }
}

/// balmung.lua:377-380 `ProjectileDir(type,x,y,dir,sp)` — narrowed to
/// just the one constructor it's ever actually called with
/// (`Projectile`, balmung.lua:1376); the generic `type` parameter isn't
/// needed. The source's `dir=(dir+64)%8` is a no-op for any `dir`
/// already in 0-7 (64 is a multiple of 8), so it's dropped here too —
/// same reasoning as `util::add_angles`'s dropped dead branch.
#[no_panic]
pub fn projectile_dir(x: f32, y: f32, dir: u8, sp: f32) -> Projectile {
    let d = dir as usize % 8;
    Projectile::new(x, y, sp * util::COS[d], sp * util::SIN[d])
}

/// balmung.lua:463-470 `FireAtPoint`.
#[no_panic]
pub fn fire_at_point(x: f32, y: f32, tx: f32, ty: f32, sp: f32) -> Projectile {
    let dx = tx - x;
    let dy = ty - y;
    let d = util::sqrt(dx * dx + dy * dy).max(1.0);
    Projectile::new(x, y, dx / d * sp, dy / d * sp)
}

/// balmung.lua:472-474 `FireAtPlayer`.
#[no_panic]
pub fn fire_at_player(x: f32, y: f32, player_x: f32, player_y: f32, sp: f32) -> Projectile {
    fire_at_point(x, y, player_x, player_y, sp)
}

/// A `Projectile` hitting the player wants the caller to spawn a
/// `HitEffect` (`blocked: false` only — a blocked hit has its own
/// sound but no visual hit-flash in the source) and apply
/// `global_hitpause`/`ShakeCamera`. See the module doc comment for why
/// this doesn't spawn the effect itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct ProjectileHitEvent {
    pub blocked: bool,
    /// `0` if this is a blocked hit (source never shakes the camera
    /// for a block, only a real hit — balmung.lua:434).
    pub camera_shake: i32,
    pub global_hitpause: i32,
}

/// balmung.lua:390-449 `Projectile.Update`. `cutscene_active` mirrors
/// the source's `cutscene>0` early-out on the player-hit check (a
/// cutscene-mode invincibility window) — movement/wall-collision/life
/// countdown still run regardless.
#[no_panic]
pub fn projectile_update(
    p: &mut Projectile,
    tic: &impl Tic80,
    player: &mut Mob,
    cutscene_active: bool,
) -> Option<ProjectileHitEvent> {
    p.x += p.dx;
    p.y += p.dy;
    if p.life > 0 {
        p.life -= 1;
    }
    let tile = tic.mget(
        supren_math::floor(p.x / 8.0) as i32,
        supren_math::floor(p.y / 8.0) as i32,
    ) as u8;
    if p.collide_walls && ((data::is_solid(tile) && !data::is_water(tile)) || data::is_climb(tile))
    {
        if !p.phantom {
            p.life = 0;
        }
    } else {
        p.phantom = false;
    }

    if player.health <= 0 || cutscene_active || player.invuln > 0 {
        return None;
    }
    let l1 = p.x - p.w as f32 / 2.0;
    let l2 = player.x - 4.0;
    let u1 = p.y - p.h as f32 / 2.0;
    let u2 = player.y - 6.0;
    if !(p.life != 0
        && l1 < l2 + 8.0
        && l1 + p.w as f32 > l2
        && u1 < u2 + 8.0
        && u1 + p.h as f32 > u2)
    {
        return None;
    }

    let blocking = p.can_block
        && player.block
        && util::COS[player.dir as usize & 7] * util::COS[p.dir as usize & 7]
            + util::SIN[player.dir as usize & 7] * util::SIN[p.dir as usize & 7]
            < 0.0;
    p.life = 1;
    if blocking {
        player.stamina -= (p.damage / 2) as f32;
        if player.stamina < 0.0 {
            player.stun = p.damage * 5;
        }
        Some(ProjectileHitEvent {
            blocked: true,
            camera_shake: 0,
            global_hitpause: 3,
        })
    } else {
        if player.block {
            player.health -= p.damage / 2;
            player.stamina -= (p.damage / 4) as f32;
        } else {
            player.health -= p.damage;
        }
        player.invuln = 10;
        let global_hitpause = if player.health <= 0 { 30 } else { 8 };
        Some(ProjectileHitEvent {
            blocked: false,
            camera_shake: 20,
            global_hitpause,
        })
    }
}

/// balmung.lua:455-457 `Projectile.Draw`.
#[no_panic]
pub fn projectile_draw(p: &Projectile, tic: &mut impl Tic80, cam: &super::camera::Camera) {
    cam.spr45c(tic, p.sprite, p.x - 4.0, p.y - 4.0, 0, 1, 0, p.dir, 1, 1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_matches_lua_defaults() {
        let p = Projectile::new(10.0, 20.0, 1.0, 0.0);
        assert_eq!(p.w, 8);
        assert_eq!(p.h, 8);
        assert_eq!(p.life, 1000);
        assert_eq!(p.sprite, 288);
        assert!(p.collide_walls);
        assert!(p.can_block);
        assert_eq!(p.damage, 10);
        assert!(p.phantom);
        assert_eq!(p.dir, 0); // due east
    }

    #[test]
    fn projectile_dir_uses_direction_table() {
        let p = projectile_dir(0.0, 0.0, 2, 4.0); // dir 2 = south (COS=0,SIN=1)
        assert_eq!(p.dx, 0.0);
        assert_eq!(p.dy, 4.0);
    }

    #[test]
    fn fire_at_point_normalizes_toward_target() {
        let p = fire_at_point(0.0, 0.0, 10.0, 0.0, 2.0);
        assert_eq!(p.dx, 2.0);
        assert_eq!(p.dy, 0.0);
    }

    #[test]
    fn fire_at_player_matches_fire_at_point() {
        let p = fire_at_player(0.0, 0.0, 0.0, 10.0, 3.0);
        assert_eq!(p.dx, 0.0);
        assert_eq!(p.dy, 3.0);
    }

    use crate::balmung::mob::MobKind;
    use crate::balmung::renderer::{Tic80Screen, Tic80State};

    #[test]
    fn projectile_update_moves_and_counts_down_life() {
        let mut state = Tic80State::new();
        {
            let mut w = Tic80Screen::state_only(&mut state);
            for y in 0..10 {
                for x in 0..10 {
                    w.mset(x, y, 0);
                }
            }
        }
        let tic = Tic80Screen::state_only(&mut state);
        let mut p = Projectile::new(10.0, 10.0, 2.0, 0.0);
        p.life = 5;
        let mut player = Mob::new(MobKind::Player, 1000.0, 1000.0);
        let ev = projectile_update(&mut p, &tic, &mut player, false);
        assert!(ev.is_none(), "far from player, should not hit");
        assert_eq!(p.x, 12.0);
        assert_eq!(p.life, 4);
    }

    #[test]
    fn projectile_update_hits_player_and_damages() {
        let mut state = Tic80State::new();
        {
            let mut w = Tic80Screen::state_only(&mut state);
            for y in 0..10 {
                for x in 0..10 {
                    w.mset(x, y, 0);
                }
            }
        }
        let tic = Tic80Screen::state_only(&mut state);
        let mut p = Projectile::new(50.0, 50.0, 0.0, 0.0);
        p.damage = 10;
        let mut player = Mob::new(MobKind::Player, 50.0, 50.0);
        player.health = 50;
        player.block = false;
        let ev = projectile_update(&mut p, &tic, &mut player, false).unwrap();
        assert!(!ev.blocked);
        assert_eq!(player.health, 40);
        assert_eq!(player.invuln, 10);
        assert_eq!(p.life, 1);
    }

    #[test]
    fn projectile_update_blocked_drains_stamina_not_health() {
        let mut state = Tic80State::new();
        {
            let mut w = Tic80Screen::state_only(&mut state);
            for y in 0..10 {
                for x in 0..10 {
                    w.mset(x, y, 0);
                }
            }
        }
        let tic = Tic80Screen::state_only(&mut state);
        // Projectile flying west (dir 4); player facing east (dir 0,
        // i.e. toward the incoming shot) and blocking, so the two
        // direction vectors are opposite (dot product negative).
        let mut p = Projectile::new(50.0, 50.0, -1.0, 0.0);
        p.damage = 10;
        let mut player = Mob::new(MobKind::Player, 50.0, 50.0);
        player.health = 50;
        player.stamina = 20.0;
        player.block = true;
        player.dir = 0;
        let ev = projectile_update(&mut p, &tic, &mut player, false).unwrap();
        assert!(ev.blocked);
        assert_eq!(player.health, 50, "a blocked hit must not damage health");
        assert_eq!(player.stamina, 15.0);
    }

    #[test]
    fn projectile_update_no_hit_during_cutscene() {
        let mut state = Tic80State::new();
        let tic = Tic80Screen::state_only(&mut state);
        let mut p = Projectile::new(50.0, 50.0, 0.0, 0.0);
        let mut player = Mob::new(MobKind::Player, 50.0, 50.0);
        player.health = 50;
        let ev = projectile_update(&mut p, &tic, &mut player, true);
        assert!(ev.is_none());
    }
}
