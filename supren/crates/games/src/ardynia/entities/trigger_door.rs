/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ardynia:src/entities/triggerDoor.h ardynia:src/entities/triggerDoor.cpp

use crate::ardynia::entity::Entity;
use crate::ardynia::entity_types::{self, EntityType};
use crate::ardynia::sprites::{HORIZONTAL_TRIGGER_DOOR_TILES, VERTICAL_TRIGGER_DOOR_TILES};
use supren_no_panic::no_panic;

/// If the door just spawned on top of the player (`health == 0` means
/// "not yet physically present"), waits for the player to step off
/// before actually materializing (picks vertical/horizontal tiles by
/// its own width) — avoids trapping the player inside a wall the
/// instant a room's puzzle locks it shut. Plays door-crash SFX when it materializes.
///
/// ardynia:src/entities/triggerDoor.cpp:5 TriggerDoor::update
#[no_panic]
pub fn update(
    me: &mut Entity,
    player: &Entity,
    audio: &mut crate::ardynia::audio::Audio,
) -> EntityType {
    if me.health == 0 && !player.overlaps(me) {
        me.tiles = Some(if me.width == 8 {
            &VERTICAL_TRIGGER_DOOR_TILES
        } else {
            &HORIZONTAL_TRIGGER_DOOR_TILES
        });
        me.health = 1;
        audio.play(crate::ardynia::audio::Effect::DoorCrash);
    }

    entity_types::UNSET
}

/// Blocks the player while solid (`health != 0`).
///
/// ardynia:src/entities/triggerDoor.cpp:17 TriggerDoor::onCollide
#[no_panic]
pub fn on_collide(me: &Entity, other: &mut Entity) -> EntityType {
    if other.kind == entity_types::PLAYER && me.health != 0 {
        other.undo_move();
    }

    entity_types::UNSET
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_dormant_while_player_overlaps() {
        let mut door = Entity {
            kind: entity_types::TRIGGER_DOOR,
            x: 0,
            y: 0,
            width: 16,
            height: 8,
            health: 0,
            ..Entity::default()
        };
        let player = Entity {
            x: 0,
            y: 0,
            width: 8,
            height: 8,
            ..Entity::default()
        };
        update(
            &mut door,
            &player,
            &mut crate::ardynia::audio::Audio::default(),
        );
        assert_eq!(door.health, 0);
        assert!(door.tiles.is_none());
    }

    #[test]
    fn materializes_once_player_steps_away() {
        let mut door = Entity {
            kind: entity_types::TRIGGER_DOOR,
            x: 0,
            y: 0,
            width: 16,
            height: 8,
            health: 0,
            ..Entity::default()
        };
        let player = Entity {
            x: 100,
            y: 100,
            width: 8,
            height: 8,
            ..Entity::default()
        };
        update(
            &mut door,
            &player,
            &mut crate::ardynia::audio::Audio::default(),
        );
        assert_eq!(door.health, 1);
        assert_eq!(door.tiles, Some(&HORIZONTAL_TRIGGER_DOOR_TILES[..]));
    }

    #[test]
    fn vertical_door_picks_vertical_tiles() {
        let mut door = Entity {
            width: 8,
            height: 16,
            health: 0,
            ..Entity::default()
        };
        let player = Entity {
            x: 100,
            ..Entity::default()
        };
        update(
            &mut door,
            &player,
            &mut crate::ardynia::audio::Audio::default(),
        );
        assert_eq!(door.tiles, Some(&VERTICAL_TRIGGER_DOOR_TILES[..]));
    }

    #[test]
    fn solid_door_blocks_player() {
        let door = Entity {
            health: 1,
            ..Entity::default()
        };
        let mut player = Entity {
            kind: entity_types::PLAYER,
            x: 5,
            prev_x: 1,
            ..Entity::default()
        };
        on_collide(&door, &mut player);
        assert_eq!(player.x, 1);
    }

    #[test]
    fn dormant_door_does_not_block() {
        let door = Entity {
            health: 0,
            ..Entity::default()
        };
        let mut player = Entity {
            kind: entity_types::PLAYER,
            x: 5,
            prev_x: 1,
            ..Entity::default()
        };
        on_collide(&door, &mut player);
        assert_eq!(player.x, 5);
    }
}
