/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Actor and particle pools from the cart's three Lua arrays.

use crate::pico8::math::{p8_cos, p8_sin};
use crate::vec_ext::remove_at;
use supren_no_panic::no_panic;

use super::data::MapRam;
use super::game::CursedFlailGame;

pub const MAX_ACTORS: usize = 32;
pub const MAX_PARTICLES: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActorKind {
    Bullet,
    Enemy,
    Boss,
}

#[derive(Clone, Copy)]
pub struct Actor {
    pub kind: ActorKind,
    pub ox: f32,
    pub oy: f32,
    pub x: f32,
    pub y: f32,
    pub dx: f32,
    pub dy: f32,
    pub t: i32,
    pub hits: i32,
    pub inv: bool,
    pub path: usize,
}

#[derive(Clone, Copy)]
pub enum ParticleKind {
    Curse {
        origin_x: f32,
        origin_y: f32,
        angle: f32,
    },
    Shard {
        sx: i32,
        sy: i32,
        dx: f32,
        dy: f32,
    },
    Puff,
}

#[derive(Clone, Copy)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub t: i32,
    pub radius: f32,
    pub kind: ParticleKind,
}

#[no_panic]
pub fn spawn_room_actors(game: &mut CursedFlailGame) {
    game.actors.clear();
    game.has_enemies = false;
    for mx in game.room.mx..=game.room.mx + game.room.mw {
        for my in game.room.my..=game.room.my + game.room.mh {
            if game.map.get(mx, my) == 247 {
                let x = 8.0 * mx as f32 + 4.0 - 8.0 * game.room.mx as f32;
                let y = 8.0 * my as f32 + 4.0 - 8.0 * game.room.my as f32;
                spawn_enemy(game, x, y);
                game.map.set(mx, my, 10);
                game.has_enemies = true;
            }
        }
    }
    if game.room.id == 7 {
        let path = [(96.0, 144.0), (56.0, 40.0), (136.0, 40.0), (96.0, 144.0)];
        let (x, y) = path[0];
        let _ = game.actors.push(Actor {
            kind: ActorKind::Boss,
            ox: x,
            oy: y,
            x,
            y,
            dx: 0.0,
            dy: 0.0,
            t: 0,
            hits: 0,
            inv: false,
            path: 0,
        });
        game.has_enemies = true;
        game.boss_start = true;
    }
}

#[no_panic]
pub fn spawn_enemy(game: &mut CursedFlailGame, x: f32, y: f32) {
    let _ = game.actors.push(Actor {
        kind: ActorKind::Enemy,
        ox: x,
        oy: y,
        x,
        y,
        dx: 0.0,
        dy: 0.0,
        t: 0,
        hits: 0,
        inv: false,
        path: 0,
    });
}

#[no_panic]
pub fn spawn_bullet(game: &mut CursedFlailGame, x: f32, y: f32, speed: f32, angle_offset: f32) {
    let angle =
        crate::pico8::math::p8_atan2(game.player.x - x, game.player.y - 2.0 - y) + angle_offset;
    let _ = game.actors.push(Actor {
        kind: ActorKind::Bullet,
        ox: x,
        oy: y,
        x,
        y,
        dx: speed * p8_cos(angle),
        dy: speed * p8_sin(angle),
        t: 0,
        hits: 0,
        inv: false,
        path: 0,
    });
}

#[no_panic]
pub fn spawn_curse(game: &mut CursedFlailGame, x: f32, y: f32, angle: f32) {
    let _ = game.parts.push(Particle {
        x,
        y,
        t: 0,
        radius: 0.0,
        kind: ParticleKind::Curse {
            origin_x: x,
            origin_y: y,
            angle,
        },
    });
}

#[no_panic]
pub fn spawn_shard(game: &mut CursedFlailGame, x: f32, y: f32, sprite: i32) {
    for i in 0..4 {
        let angle = (i * 2 + 1) as f32 / 16.0;
        let _ = game.overparts.push(Particle {
            x: x + 2.5 * p8_cos(angle),
            y: y - 2.5 * p8_sin(angle) - 1.0,
            t: 0,
            radius: 0.0,
            kind: ParticleKind::Shard {
                sx: 8 * (sprite % 16) + 4 * game.rng.random(2) as i32,
                sy: 8 * (sprite / 16) + 4 * game.rng.random(2) as i32,
                dx: 0.6 * p8_cos(angle),
                dy: 1.8 * p8_sin(angle),
            },
        });
    }
}

#[no_panic]
pub fn spawn_puff(game: &mut CursedFlailGame, x: f32, y: f32) {
    let _ = game.parts.push(Particle {
        x,
        y,
        t: 0,
        radius: 1.0,
        kind: ParticleKind::Puff,
    });
}

#[no_panic]
pub fn break_blocks(game: &mut CursedFlailGame) {
    for xx in (-9..=7).step_by(4) {
        for yy in (-9..=7).step_by(4) {
            let frx = (game.flail.x as i32 + xx).div_euclid(8);
            let fry = (game.flail.y as i32 + yy).div_euclid(8);
            let mx = game.room.mx + frx;
            let my = game.room.my + fry;
            let tile = game.map.get(mx, my);
            if MapRam::flags(tile) & (1 << 1) != 0 {
                spawn_shard(
                    game,
                    8.0 * frx as f32 + 4.0,
                    8.0 * fry as f32 - 4.0,
                    if tile == 57 { 8 } else { 24 },
                );
                game.map.set(mx, my, 43);
                game.shake += 2.0;
                game.pending_sfx = Some(7 + game.rng.random(3) as u8);
            } else if MapRam::flags(tile) & (1 << 2) != 0 {
                toggle_switch(game);
            }
        }
    }
}

#[no_panic]
pub fn toggle_switch(game: &mut CursedFlailGame) {
    game.pending_sfx = Some(16);
    if game.switch_wait > 0 {
        return;
    }
    game.switch_wait = 15;
    for mx in game.room.mx..=game.room.mx + game.room.mw {
        for my in game.room.my..=game.room.my + game.room.mh {
            let tile = game.map.get(mx, my);
            let next = match tile {
                196 | 212 | 198 => Some(tile + 1),
                197 | 213 | 199 => Some(tile - 1),
                _ => None,
            };
            if let Some(next) = next {
                game.map.set(mx, my, next);
            }
        }
    }
}

#[no_panic]
pub fn unlock_blocks(game: &mut CursedFlailGame) {
    game.shake += 8.0;
    for mx in game.room.mx..=game.room.mx + game.room.mw {
        for my in game.room.my..=game.room.my + game.room.mh {
            if game.map.get(mx, my) == 211 {
                spawn_shard(
                    game,
                    8.0 * mx as f32 + 4.0 - 8.0 * game.room.mx as f32,
                    8.0 * my as f32 - 4.0 - 8.0 * game.room.my as f32,
                    231,
                );
                game.map.set(mx, my, 43);
            }
        }
    }
}

#[no_panic]
pub fn update_particles(game: &mut CursedFlailGame) {
    for i in (0..game.parts.len()).rev() {
        let Some(&p) = game.parts.get(i) else {
            continue;
        };
        let mut p = p;
        p.t += 1;
        match p.kind {
            ParticleKind::Curse {
                origin_x,
                origin_y,
                angle,
            } => {
                if p.t > 20 {
                    remove_at(&mut game.parts, i);
                    continue;
                }
                let a = angle + p.t as f32 / 120.0;
                p.radius = -5.0 * p8_sin(p.t as f32 / 40.0);
                p.x = origin_x + p8_cos(a) * p.t as f32;
                p.y = origin_y + p8_sin(a) * p.t as f32;
            }
            ParticleKind::Puff => {
                if p.t > 2 {
                    remove_at(&mut game.parts, i);
                    continue;
                }
            }
            ParticleKind::Shard { .. } => {}
        }
        if let Some(slot) = game.parts.get_mut(i) {
            *slot = p;
        }
    }
    for i in (0..game.overparts.len()).rev() {
        let Some(&p) = game.overparts.get(i) else {
            continue;
        };
        let mut p = p;
        p.t += 1;
        if p.t > 10 {
            remove_at(&mut game.overparts, i);
            continue;
        }
        if let ParticleKind::Shard { sx, sy, dx, dy } = p.kind {
            p.x += dx;
            p.y += dy;
            p.kind = ParticleKind::Shard {
                sx,
                sy,
                dx,
                dy: dy + 0.5,
            };
        }
        if let Some(slot) = game.overparts.get_mut(i) {
            *slot = p;
        }
    }
}

#[no_panic]
pub fn update_actors(game: &mut CursedFlailGame) {
    for i in (0..game.actors.len()).rev() {
        let Some(&actor) = game.actors.get(i) else {
            continue;
        };
        let mut actor = actor;
        let remove = match actor.kind {
            ActorKind::Bullet => update_bullet(game, &mut actor),
            ActorKind::Enemy => update_enemy(game, &mut actor),
            ActorKind::Boss => update_boss(game, &mut actor),
        };
        if remove {
            remove_at(&mut game.actors, i);
        } else if let Some(slot) = game.actors.get_mut(i) {
            *slot = actor;
        }
    }
}

#[no_panic]
fn update_bullet(game: &mut CursedFlailGame, actor: &mut Actor) -> bool {
    if game.actors.len() <= 1
        || actor.x < -4.0
        || actor.y < -4.0
        || actor.x > game.room.mw as f32 * 8.0 + 4.0
        || actor.y > game.room.mh as f32 * 8.0 + 4.0
    {
        return true;
    }
    if game.player.jump <= 0.0
        && CursedFlailGame::distance(game.player.x, game.player.y - 2.0, actor.x, actor.y) < 3.0
    {
        game.respawn(true, 2);
        game.shake += 12.0;
        return true;
    }
    actor.x += actor.dx;
    actor.y += actor.dy;
    actor.t += 1;
    false
}

#[no_panic]
fn update_enemy(game: &mut CursedFlailGame, actor: &mut Actor) -> bool {
    if CursedFlailGame::distance(game.flail.x, game.flail.y, actor.x, actor.y - 2.0) < 9.0 {
        spawn_shard(game, actor.x, actor.y - 12.0, 231);
        return true;
    }
    if !game.respawning
        && game.player.x.max(actor.x - 4.0) == game.player.x.min(actor.x + 4.0)
        && game.player.y.max(actor.y - 2.0) == game.player.y.min(actor.y + 6.0)
    {
        game.respawn(true, 2);
        game.shake += 12.0;
    }
    actor.t += 1;
    if actor.t >= 90 {
        spawn_bullet(game, actor.x, actor.y, 1.0, 0.0);
        actor.t = 0;
    }
    actor.x = actor.ox + 2.5 * p8_cos(actor.t as f32 / 45.0);
    actor.y = actor.oy + 2.5 * p8_sin(actor.t as f32 / 45.0);
    false
}

#[no_panic]
fn update_boss(game: &mut CursedFlailGame, actor: &mut Actor) -> bool {
    if !actor.inv
        && CursedFlailGame::distance(game.flail.x, game.flail.y, actor.x, actor.y - 6.0) < 11.0
    {
        actor.hits += 1;
        actor.inv = true;
        if actor.hits >= 4 {
            spawn_shard(game, actor.x, actor.y - 12.0, 231);
            spawn_shard(game, actor.x - 4.0, actor.y - 16.0, 231);
            spawn_shard(game, actor.x + 4.0, actor.y - 16.0, 231);
            spawn_shard(game, actor.x, actor.y - 20.0, 231);
            return true;
        }
    }
    if !game.respawning
        && game.player.x.max(actor.x - 6.0) == game.player.x.min(actor.x + 6.0)
        && game.player.y.max(actor.y - 4.0) == game.player.y.min(actor.y + 8.0)
    {
        game.respawn(true, 2);
        game.shake += 12.0;
    }
    actor.t += 1;
    if actor.t >= 60 {
        spawn_bullet(game, actor.x, actor.y, 1.0, 0.0);
        actor.t = 0;
    }
    let path = [(96.0, 144.0), (56.0, 40.0), (136.0, 40.0), (96.0, 144.0)];
    let (px, py) = path[(actor.hits as usize).min(3)];
    actor.ox += (px - actor.ox) / 32.0;
    actor.oy += (py - actor.oy) / 32.0;
    if CursedFlailGame::distance(actor.ox, actor.oy, px, py) < 4.0 {
        actor.inv = false;
    }
    actor.x = actor.ox + 2.5 * p8_cos(actor.t as f32 / 45.0);
    actor.y = actor.oy + 2.5 * p8_sin(actor.t as f32 / 45.0);
    false
}
