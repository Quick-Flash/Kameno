/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ardynia:src/entities/chest.h ardynia:src/entities/chest.cpp

use crate::ardynia::entity::Entity;
use crate::ardynia::entity_types::{self, EntityType};
use supren_no_panic::no_panic;

/// Pops open 20 frames after being triggered (`duration` counts down
/// from 20 to 0 elsewhere — this fires exactly once, the frame it hits
/// 20), nudging position to align above the player if still overlapping
/// it at that moment.
///
/// ardynia:src/entities/chest.cpp:3 Chest::update
#[no_panic]
pub fn update(me: &mut Entity, player: &Entity) -> EntityType {
    if me.duration == 20 {
        me.duration = 0;

        if me.overlaps(player) {
            me.x = player.x;
            me.y = (player.y as i16 - me.height as i16 - 1) as i8;
        }
    }

    entity_types::UNSET
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repositions_above_overlapping_player_once() {
        let mut chest = Entity {
            kind: entity_types::CHEST,
            x: 10,
            y: 10,
            width: 14,
            height: 8,
            duration: 20,
            ..Entity::default()
        };
        let player = Entity {
            x: 12,
            y: 12,
            width: 8,
            height: 8,
            ..Entity::default()
        };
        update(&mut chest, &player);
        assert_eq!(chest.duration, 0);
        assert_eq!(chest.x, 12);
        assert_eq!(chest.y, 3); // 12 - 8 - 1

        // Second call (duration no longer 20): no-op.
        chest.x = 99;
        update(&mut chest, &player);
        assert_eq!(chest.x, 99);
    }

    #[test]
    fn leaves_position_when_not_overlapping() {
        let mut chest = Entity {
            x: 10,
            y: 10,
            width: 14,
            height: 8,
            duration: 20,
            ..Entity::default()
        };
        let player = Entity {
            x: 100,
            y: 100,
            width: 8,
            height: 8,
            ..Entity::default()
        };
        update(&mut chest, &player);
        assert_eq!(chest.x, 10);
        assert_eq!(chest.y, 10);
    }
}
