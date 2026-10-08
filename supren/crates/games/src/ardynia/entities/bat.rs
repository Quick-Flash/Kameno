/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ardynia:src/entities/bat.h ardynia:src/entities/bat.cpp

use crate::ardynia::entity::{Entity, HEIGHT, MirrorMode, WIDTH, util};
use crate::ardynia::entity_types::{self, EntityType};
use crate::ardynia::game::Game;
use crate::ardynia::state::ArdyniaSaveData;
use crate::rng::XorShift64;
use supren_no_panic::no_panic;

/// Bats fly all over the screen: pick a random direction and go that
/// way for a while, then pick another. `GiantBat` (the boss) reuses
/// this same update — it just never rests (kept off the top edge by
/// the `y >= 18` clause) — "messy code but great byte savings" per the
/// original's own comment.
///
/// ardynia:src/entities/bat.cpp:15 Bat::update
#[no_panic]
pub fn update(me: &mut Entity, player: &Entity, frame: u8, rng: &mut XorShift64) -> EntityType {
    if me.duration == 0
        || util::is_off_screen(me.x, me.y, 8)
        || (me.kind == entity_types::GIANT_BAT && me.y >= 18)
    {
        me.vx = rng.range(-1, 2) as i8;
        me.vy = rng.range(-1, 2) as i8;

        // Did both end up zero? That means the bat will rest, don't
        // want that.
        if me.vx == 0 && me.vy == 0 {
            me.vy = 1;
        }

        me.stay_inside(1, (WIDTH - 17) as u8, 1, (HEIGHT - 1) as u8);

        // Cheap way to get a little randomness.
        me.duration = 30 + frame;
    } else if frame.is_multiple_of(5) {
        me.duration -= 1;
        me.move_to(me.x + me.vx as i16, me.y.wrapping_add(me.vy), false);
        me.current_frame = 1 - me.current_frame;
    }

    me.mirror = (player.x < me.x) as MirrorMode;

    if me.kind == entity_types::GIANT_BAT && frame == 1 {
        entity_types::BAT
    } else {
        entity_types::UNSET
    }
}

/// ardynia:src/entities/bat.cpp:49 Bat::onCollide
#[no_panic]
pub fn on_collide(
    me: &mut Entity,
    other: &mut Entity,
    player: &Entity,
    game: &mut Game,
    save: &mut ArdyniaSaveData,
) -> EntityType {
    if other.damage > 0 || other.kind == entity_types::BOOMERANG {
        if other.kind == entity_types::BOOMERANG {
            other.duration = 0;
        }

        // The magic ring does two damage, but bats only have one
        // health, and the player doesn't have the magic ring at the
        // giant bat boss fight — so hardcoding to one saves the bytes.
        me.health -= 1;

        if me.health == 0 {
            if me.kind == entity_types::GIANT_BAT {
                game.emerge_all_bridges(None);
                game.set_current_room_triggered(save);
            }

            me.kind = entity_types::UNSET;
            return entity_types::ITEM_DROP;
        } else {
            let other_copy = *other;
            me.bounce_back(&other_copy, player);
            me.took_damage_count = 20;
        }
    }

    entity_types::UNSET
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn giant_bat_never_rests_near_top_edge() {
        let mut e = Entity {
            kind: entity_types::GIANT_BAT,
            y: 10,
            duration: 5,
            ..Entity::default()
        };
        let player = Entity::default();
        let mut rng = XorShift64::new(1);
        // frame=1 avoids both the `frame % 5 == 0` movement tick and
        // (at y=10 < 18) the giant-bat-specific re-pick clause, so
        // `duration` should pass through this frame untouched.
        update(&mut e, &player, 1, &mut rng);
        assert_eq!(e.duration, 5);
    }

    #[test]
    fn dies_and_drops_item_at_zero_health() {
        let mut game = Game::default();
        let mut save = ArdyniaSaveData::default();
        let mut me = Entity {
            kind: entity_types::BAT,
            health: 1,
            ..Entity::default()
        };
        let mut other = Entity {
            damage: 1,
            ..Entity::default()
        };
        let player = Entity::default();
        let result = on_collide(&mut me, &mut other, &player, &mut game, &mut save);
        assert_eq!(result, entity_types::ITEM_DROP);
        assert_eq!(me.kind, entity_types::UNSET);
    }

    #[test]
    fn boomerang_hit_zeroes_its_duration() {
        let mut game = Game::default();
        let mut save = ArdyniaSaveData::default();
        let mut me = Entity {
            kind: entity_types::BAT,
            health: 5,
            ..Entity::default()
        };
        let mut other = Entity {
            kind: entity_types::BOOMERANG,
            duration: 20,
            ..Entity::default()
        };
        let player = Entity::default();
        on_collide(&mut me, &mut other, &player, &mut game, &mut save);
        assert_eq!(other.duration, 0);
        assert_eq!(me.health, 4);
    }
}
