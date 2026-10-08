/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ardynia:src/entities/pot.h ardynia:src/entities/pot.cpp

use crate::ardynia::entity::Entity;
use crate::ardynia::entity_types::{self, EntityType};
use supren_no_panic::no_panic;

/// Blocks the player (bounces them back via `undo_move`); breaks on
/// sword/projectile/explosion, dropping its contained item (`health`,
/// set at room-load time from the map data's misc field) or a random
/// item if empty.
///
/// The original's declared `player` parameter is unused — dropped here.
///
/// ardynia:src/entities/pot.cpp:3 Pot::onCollide
#[no_panic]
pub fn on_collide(me: &mut Entity, other: &mut Entity) -> EntityType {
    if other.kind == entity_types::PLAYER {
        other.undo_move();
    }

    if other.kind == entity_types::SWORD
        || other.kind == entity_types::PROJECTILE
        || other.kind == entity_types::EXPLOSION
    {
        me.kind = entity_types::UNSET;

        if me.health > 0 {
            return me.health as EntityType;
        } else {
            return entity_types::ITEM_DROP;
        }
    }

    entity_types::UNSET
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_player_without_breaking() {
        let mut pot = Entity {
            kind: entity_types::POT,
            health: 0,
            ..Entity::default()
        };
        let mut player = Entity {
            kind: entity_types::PLAYER,
            x: 5,
            y: 5,
            prev_x: 1,
            prev_y: 1,
            ..Entity::default()
        };
        let result = on_collide(&mut pot, &mut player);
        assert_eq!(result, entity_types::UNSET);
        assert_ne!(pot.kind, entity_types::UNSET);
        assert_eq!(player.x, 1); // undone
        assert_eq!(player.y, 1);
    }

    #[test]
    fn breaks_and_drops_contained_item() {
        let mut pot = Entity {
            kind: entity_types::POT,
            health: entity_types::HEART as i8,
            ..Entity::default()
        };
        let mut sword = Entity {
            kind: entity_types::SWORD,
            ..Entity::default()
        };
        let result = on_collide(&mut pot, &mut sword);
        assert_eq!(result, entity_types::HEART);
        assert_eq!(pot.kind, entity_types::UNSET);
    }

    #[test]
    fn breaks_and_drops_random_item_when_empty() {
        let mut pot = Entity {
            kind: entity_types::POT,
            health: 0,
            ..Entity::default()
        };
        let mut projectile = Entity {
            kind: entity_types::PROJECTILE,
            ..Entity::default()
        };
        let result = on_collide(&mut pot, &mut projectile);
        assert_eq!(result, entity_types::ITEM_DROP);
        assert_eq!(pot.kind, entity_types::UNSET);
    }
}
