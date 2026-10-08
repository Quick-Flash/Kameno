/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ardynia:src/entities/secretWall.h ardynia:src/entities/secretWall.cpp

use crate::ardynia::entity::Entity;
use crate::ardynia::entity_types::{self, EntityType};
use crate::ardynia::game::Game;
use crate::ardynia::map::TileDef;
use crate::ardynia::state::ArdyniaSaveData;
use supren_no_panic::no_panic;

/// Only reacts to an explosion: goes invisible (`health = 0`, `tiles =
/// None`) and permanently clears the underlying tile to `Blank`,
/// staying `SecretWall`-kinded (not `UNSET`) but with nothing left to
/// render or collide against in practice.
///
/// ardynia:src/entities/secretWall.cpp:7 SecretWall::onCollide
#[no_panic]
pub fn on_collide(
    me: &mut Entity,
    other: &Entity,
    game: &mut Game,
    save: &mut ArdyniaSaveData,
) -> EntityType {
    if other.kind == entity_types::EXPLOSION {
        me.health = 0;
        me.tiles = None;

        game.set_current_room_triggered(save);
        let offset = game.tile_room.current_room_offset;
        game.tile_room
            .set_tile_at(me.x as u8, me.y as u8, offset, TileDef::Blank);
    }

    entity_types::UNSET
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explosion_blows_it_open() {
        let mut game = Game::default();
        let mut save = ArdyniaSaveData::default();
        let mut wall = Entity {
            kind: entity_types::SECRET_WALL,
            x: 16,
            y: 16,
            tiles: Some(&[0u8; 4]),
            health: 1,
            ..Entity::default()
        };
        let explosion = Entity {
            kind: entity_types::EXPLOSION,
            ..Entity::default()
        };

        on_collide(&mut wall, &explosion, &mut game, &mut save);
        assert_eq!(wall.health, 0);
        assert!(wall.tiles.is_none());
        assert_eq!(game.tile_room.get_tile_at(16, 16), TileDef::Blank);
    }

    #[test]
    fn ignores_non_explosion_collisions() {
        let mut game = Game::default();
        let mut save = ArdyniaSaveData::default();
        let mut wall = Entity {
            kind: entity_types::SECRET_WALL,
            health: 1,
            tiles: Some(&[0u8; 4]),
            ..Entity::default()
        };
        let player = Entity {
            kind: entity_types::PLAYER,
            ..Entity::default()
        };
        on_collide(&mut wall, &player, &mut game, &mut save);
        assert_eq!(wall.health, 1);
        assert!(wall.tiles.is_some());
    }
}
