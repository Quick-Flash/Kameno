/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The final boss — a multi-phase FSM (hold/pursue/attack/teleport)
//! with a detached `Entity` sword sub-entity it spawns and animates
//! itself, outside the normal room `entities[]` array (same as the
//! original's file-scope `static Entity Nemesis::sword`).
//!
//! `mode`/`sword` are taken as separate `&mut` parameters rather than
//! `&mut Game` (which owns them, see `game::Game`'s `nemesis_mode`/
//! `nemesis_sword` fields) — the dispatcher (`super::super::dispatch`)
//! needs `me` to be `&mut game.entities[i]` for the boss's own room
//! slot, and a `&mut Game` parameter here would alias that; three
//! disjoint field borrows from the caller's side don't.
//!
//! ardynia:src/entities/nemesis.h ardynia:src/entities/nemesis.cpp

use crate::ardynia::entity::{Direction, Entity, MIRROR_HORIZONTAL};
use crate::ardynia::entity_types::{self, EntityType};
use crate::ardynia::game::Game;
use crate::rng::XorShift64;
use supren_no_panic::no_panic;

/// ardynia:src/entities/nemesis.h:9 NemesisMode — same variant order as
/// the original (`Hold`, the default/initial state, is deliberately
/// last, matching its discriminant there).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum NemesisMode {
    Pursue = 0,
    StartAttack = 1,
    Attacking = 2,
    Teleport = 3,
    #[default]
    Hold = 4,
}

/// A minimal, local application of the generic `Entity::update`
/// dispatch wrapper (ardynia:src/entity.cpp:130) — the original calls
/// `sword.update(*me, frame)`, i.e. runs the *generic* per-entity
/// update (which checks `type == UNSET`/`stunCount` before invoking
/// the type-specific `updatePtr`) on its own detached sword entity,
/// passing the Nemesis itself as the sword's "player" reference so the
/// sword tracks the boss instead of the real player. The full
/// match-based dispatch this generalizes to lands with the rest of
/// port phase 5; this is just the one call site that needs it early.
#[no_panic]
fn dispatch_sword_update(sword: &mut Entity, nemesis: &Entity) {
    if sword.kind == entity_types::UNSET {
        return;
    }
    if sword.stun_count > 0 {
        sword.stun_count -= 1;
        return;
    }
    super::sword::update(sword, nemesis);
}

/// ardynia:src/entities/nemesis.cpp:7 Nemesis::update
#[no_panic]
pub fn update(
    me: &mut Entity,
    player: &Entity,
    frame: u8,
    mode: &mut NemesisMode,
    sword: &mut Entity,
    rng: &mut XorShift64,
) -> EntityType {
    dispatch_sword_update(sword, me);

    if *mode == NemesisMode::Attacking && sword.kind == entity_types::UNSET {
        *mode = NemesisMode::Hold;
        me.duration = 30;
    }

    match *mode {
        NemesisMode::Hold => {
            me.duration = me.duration.wrapping_sub(1);
            if me.duration == 0 {
                *mode = NemesisMode::Teleport;
            }
        }
        NemesisMode::Pursue => {
            if frame % 3 == 1 {
                me.move_towards_other_entity(player, 1);
            }
            if (me.x - player.x).abs() < 24 && (me.y as i16 - player.y as i16).abs() < 24 {
                *mode = NemesisMode::StartAttack;
            }
        }
        NemesisMode::StartAttack => {
            Game::load_entity(sword, entity_types::SWORD);
            *mode = NemesisMode::Attacking;
        }
        NemesisMode::Teleport => {
            let nx = rng.range(0, 101) as i16;
            let ny = rng.range(0, 51) as i8;
            me.move_to(nx, ny, false);
            me.stun_count = rng.range(20, 61) as u8;
            me.took_damage_count = me.stun_count;
            *mode = NemesisMode::Pursue;
        }
        // The original's `switch` has no `case Attacking:` — it falls
        // through doing nothing extra beyond the Attacking-check above.
        NemesisMode::Attacking => {}
    }

    let attacking = sword.kind == entity_types::SWORD;

    me.mirror = 0;
    if me.stun_count != 0 || *mode == NemesisMode::Hold {
        me.current_frame = 7;
    } else {
        match me.dir {
            Direction::Left => me.current_frame = if attacking { 4 } else { 0 },
            Direction::Right => {
                me.current_frame = if attacking { 4 } else { 0 };
                me.mirror = MIRROR_HORIZONTAL;
            }
            Direction::Up => me.current_frame = if attacking { 5 } else { 2 },
            Direction::Down => me.current_frame = if attacking { 6 } else { 3 },
        }
    }

    entity_types::UNSET
}

/// ardynia:src/entities/nemesis.cpp:70 Nemesis::onCollide
#[no_panic]
pub fn on_collide(
    me: &mut Entity,
    other: &Entity,
    player: &Entity,
    mode: &mut NemesisMode,
    sword: &mut Entity,
) -> EntityType {
    if other.kind == entity_types::PROJECTILE {
        me.duration = 100;
        *mode = NemesisMode::Hold;
    }

    if other.kind == entity_types::SWORD && *mode == NemesisMode::Hold && me.took_damage_count == 0
    {
        me.health = me.health.wrapping_sub(1);
        me.took_damage_count = 100;
        let other_copy = *other;
        me.bounce_back(&other_copy, player);

        if me.health == 0 {
            me.kind = entity_types::UNSET;
            sword.kind = entity_types::UNSET;
        }
    }

    entity_types::UNSET
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hold_counts_down_then_teleports() {
        let mut me = Entity {
            duration: 1,
            ..Entity::default()
        };
        let player = Entity::default();
        let mut mode = NemesisMode::Hold;
        let mut sword = Entity::default();
        let mut rng = XorShift64::new(5);
        update(&mut me, &player, 0, &mut mode, &mut sword, &mut rng);
        assert_eq!(me.duration, 0);
        assert_eq!(mode, NemesisMode::Teleport);
    }

    #[test]
    fn teleport_relocates_and_stuns_then_pursues() {
        let mut me = Entity::default();
        let player = Entity::default();
        let mut mode = NemesisMode::Teleport;
        let mut sword = Entity::default();
        let mut rng = XorShift64::new(9);
        update(&mut me, &player, 0, &mut mode, &mut sword, &mut rng);
        assert_eq!(mode, NemesisMode::Pursue);
        assert!((0..101).contains(&me.x));
        assert!((20..61).contains(&(me.stun_count as i32)));
        assert_eq!(me.took_damage_count, me.stun_count);
    }

    #[test]
    fn pursue_starts_attack_once_close_to_player() {
        let mut me = Entity {
            x: 50,
            y: 30,
            ..Entity::default()
        };
        let player = Entity {
            x: 55,
            y: 32,
            ..Entity::default()
        };
        let mut mode = NemesisMode::Pursue;
        let mut sword = Entity::default();
        let mut rng = XorShift64::new(1);
        update(&mut me, &player, 0, &mut mode, &mut sword, &mut rng);
        assert_eq!(mode, NemesisMode::StartAttack);
    }

    #[test]
    fn sword_hit_while_held_damages_and_bounces() {
        let mut me = Entity {
            kind: entity_types::NEMESIS,
            health: 15,
            took_damage_count: 0,
            ..Entity::default()
        };
        let other = Entity {
            kind: entity_types::SWORD,
            ..Entity::default()
        };
        let player = Entity::default();
        let mut mode = NemesisMode::Hold;
        let mut sword = Entity::default();

        on_collide(&mut me, &other, &player, &mut mode, &mut sword);
        assert_eq!(me.health, 14);
        assert_eq!(me.took_damage_count, 100);
        assert_ne!(me.kind, entity_types::UNSET);
    }

    #[test]
    fn dies_at_zero_health_and_clears_its_sword() {
        let mut me = Entity {
            health: 1,
            took_damage_count: 0,
            ..Entity::default()
        };
        let other = Entity {
            kind: entity_types::SWORD,
            ..Entity::default()
        };
        let player = Entity::default();
        let mut mode = NemesisMode::Hold;
        let mut sword = Entity {
            kind: entity_types::SWORD,
            ..Entity::default()
        };

        on_collide(&mut me, &other, &player, &mut mode, &mut sword);
        assert_eq!(me.health, 0);
        assert_eq!(me.kind, entity_types::UNSET);
        assert_eq!(sword.kind, entity_types::UNSET);
    }

    #[test]
    fn projectile_hit_interrupts_attack_and_forces_hold() {
        let mut me = Entity::default();
        let other = Entity {
            kind: entity_types::PROJECTILE,
            ..Entity::default()
        };
        let player = Entity::default();
        let mut mode = NemesisMode::Attacking;
        let mut sword = Entity::default();

        on_collide(&mut me, &other, &player, &mut mode, &mut sword);
        assert_eq!(me.duration, 100);
        assert_eq!(mode, NemesisMode::Hold);
    }
}
