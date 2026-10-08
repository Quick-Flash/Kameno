/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Shared `onCollide` for Blob/Bat/Skeleton/Snake/BlobMother — take
//! damage from an explosion or a damage-dealing hit, bounce back and
//! die past 0 health, or get stunned by the boomerang.
//!
//! ardynia:src/entities/commonEnemy.h ardynia:src/entities/commonEnemy.cpp

use crate::ardynia::entity::Entity;
use crate::ardynia::entity_types::{self, EntityType};
use crate::ardynia::game::Game;
use crate::ardynia::state::ArdyniaSaveData;
use supren_no_panic::no_panic;

/// ardynia:src/entities/commonEnemy.cpp:4 CommonEnemy::onCollide
#[no_panic]
pub fn on_collide(
    me: &mut Entity,
    other: &Entity,
    player: &Entity,
    game: &Game,
    save: &mut ArdyniaSaveData,
) -> EntityType {
    if (other.kind == entity_types::EXPLOSION
        || (me.kind != entity_types::BLOB_MOTHER && other.damage > 0))
        && me.took_damage_count == 0
    {
        me.health = me.health.wrapping_sub(other.damage);

        if me.health <= 0 {
            if me.kind == entity_types::BLOB_MOTHER {
                game.set_current_room_triggered(save);
            }

            me.kind = entity_types::UNSET;
            return entity_types::ITEM_DROP;
        } else {
            me.bounce_back(other, player);
            me.took_damage_count = 20;
        }
    } else if other.kind == entity_types::BOOMERANG {
        me.stun_count = 100;
    }

    entity_types::UNSET
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dies_and_drops_item_when_health_runs_out() {
        let game = Game::default();
        let mut save = ArdyniaSaveData::default();
        let mut me = Entity {
            kind: entity_types::BLOB,
            health: 1,
            ..Entity::default()
        };
        let other = Entity {
            damage: 1,
            ..Entity::default()
        };
        let player = Entity::default();

        let result = on_collide(&mut me, &other, &player, &game, &mut save);
        assert_eq!(result, entity_types::ITEM_DROP);
        assert_eq!(me.kind, entity_types::UNSET);
    }

    #[test]
    fn survives_and_bounces_back_when_health_remains() {
        let game = Game::default();
        let mut save = ArdyniaSaveData::default();
        let mut me = Entity {
            kind: entity_types::BLOB,
            health: 5,
            width: 8,
            height: 8,
            ..Entity::default()
        };
        let other = Entity {
            damage: 1,
            width: 8,
            height: 8,
            ..Entity::default()
        };
        let player = Entity::default();

        let result = on_collide(&mut me, &other, &player, &game, &mut save);
        assert_eq!(result, entity_types::UNSET);
        assert_eq!(me.health, 4);
        assert_eq!(me.took_damage_count, 20);
        assert_ne!(me.kind, entity_types::UNSET);
    }

    #[test]
    fn boomerang_stuns_without_damage() {
        let game = Game::default();
        let mut save = ArdyniaSaveData::default();
        let mut me = Entity {
            kind: entity_types::BAT,
            health: 5,
            ..Entity::default()
        };
        let other = Entity {
            kind: entity_types::BOOMERANG,
            damage: 0,
            ..Entity::default()
        };
        let player = Entity::default();

        on_collide(&mut me, &other, &player, &game, &mut save);
        assert_eq!(me.stun_count, 100);
        assert_eq!(me.health, 5);
    }

    #[test]
    fn blob_mother_ignores_plain_damage_but_not_explosions() {
        let game = Game::default();
        let mut save = ArdyniaSaveData::default();
        let mut me = Entity {
            kind: entity_types::BLOB_MOTHER,
            health: 5,
            ..Entity::default()
        };
        // Plain damage (e.g. touching the player) doesn't hurt BlobMother.
        let touch = Entity {
            damage: 1,
            ..Entity::default()
        };
        let player = Entity::default();
        on_collide(&mut me, &touch, &player, &game, &mut save);
        assert_eq!(me.health, 5);

        // An explosion does (explosions always carry damage=1, set from
        // their template at spawn time — not the default-constructed
        // zero this test would otherwise leave it at).
        let boom = Entity {
            kind: entity_types::EXPLOSION,
            damage: 1,
            ..Entity::default()
        };
        on_collide(&mut me, &boom, &player, &game, &mut save);
        assert_eq!(me.health, 4);
    }
}
