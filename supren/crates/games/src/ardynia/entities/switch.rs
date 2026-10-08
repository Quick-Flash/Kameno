/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ardynia:src/entities/switch.h ardynia:src/entities/switch.cpp

use crate::ardynia::entity::MIRROR_HORIZONTAL;
use crate::ardynia::entity_types::{self, EntityType};
use crate::ardynia::game::{Game, RoomType};
use supren_no_panic::no_panic;

/// A sword/boomerang/projectile hit flips the switch to "pressed"
/// (reusing `mirror` as a boolean flag, matching `Game::setAllSwitches`/
/// `areAllSwitchesTriggered`). In a `ThreeSwitchesOneBoomerang` room, a
/// boomerang hit that completes all three spawns the reward chest;
/// otherwise any trigger opens doors + emerges bridges immediately.
///
/// Takes `me_index` (a slot in `game.entities[]`) rather than
/// `me: &mut Entity` like the other entity modules — unlike them, this
/// one needs to re-scan the *entire* entity array for
/// `are_all_switches_triggered()` immediately after flipping itself, so
/// its own mutation has to land in the same array the scan reads. In
/// the original this falls out for free (`me` is already a pointer
/// into `Game::entities[]`); Rust needs the index to express the same
/// single-array aliasing safely.
///
/// ardynia:src/entities/switch.cpp:8 Switch::onCollide
#[no_panic]
pub fn on_collide(game: &mut Game, me_index: usize, other_kind: EntityType) -> EntityType {
    if game.entities[me_index].mirror == MIRROR_HORIZONTAL {
        return entity_types::UNSET;
    }

    if other_kind == entity_types::BOOMERANG
        || other_kind == entity_types::SWORD
        || other_kind == entity_types::PROJECTILE
    {
        game.entities[me_index].mirror = MIRROR_HORIZONTAL;
        game.player
            .audio
            .play(crate::ardynia::audio::Effect::MetalCling);

        if other_kind == entity_types::BOOMERANG
            && game.room_type == RoomType::ThreeSwitchesOneBoomerang
        {
            if game.are_all_switches_triggered() {
                game.spawn_chest(entity_types::KEY);
                game.room_type = RoomType::Normal;
            }
        } else {
            game.remove_all_trigger_doors();
            game.emerge_all_bridges(None);
        }
    }

    entity_types::UNSET
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn already_triggered_switch_ignores_further_hits() {
        let mut game = Game::default();
        game.entities[0].kind = entity_types::SWITCH;
        game.entities[0].mirror = MIRROR_HORIZONTAL;
        on_collide(&mut game, 0, entity_types::SWORD);
        assert_eq!(game.entities[0].mirror, MIRROR_HORIZONTAL);
    }

    #[test]
    fn sword_hit_triggers_and_opens_doors() {
        let mut game = Game::default();
        game.entities[0].kind = entity_types::SWITCH;
        game.entities[0].mirror = 0;
        game.entities[1].kind = entity_types::TRIGGER_DOOR;
        on_collide(&mut game, 0, entity_types::SWORD);
        assert_eq!(game.entities[0].mirror, MIRROR_HORIZONTAL);
        assert_eq!(game.entities[1].kind, entity_types::UNSET);
    }

    #[test]
    fn three_switches_puzzle_spawns_chest_only_when_all_triggered() {
        let mut game = Game::default();
        game.room_type = RoomType::ThreeSwitchesOneBoomerang;
        game.entities[0].kind = entity_types::SWITCH;
        game.entities[0].mirror = MIRROR_HORIZONTAL; // already triggered
        game.entities[1].kind = entity_types::SWITCH;
        game.entities[1].mirror = 0; // this is the one being hit

        on_collide(&mut game, 1, entity_types::BOOMERANG);

        assert_eq!(game.entities[1].mirror, MIRROR_HORIZONTAL);
        assert_eq!(game.room_type, RoomType::Normal);
        assert_eq!(game.count_entities(entity_types::CHEST), 1);
    }

    #[test]
    fn three_switches_puzzle_does_not_spawn_chest_while_incomplete() {
        let mut game = Game::default();
        game.room_type = RoomType::ThreeSwitchesOneBoomerang;
        game.entities[0].kind = entity_types::SWITCH;
        game.entities[0].mirror = 0; // still untriggered
        game.entities[1].kind = entity_types::SWITCH;
        game.entities[1].mirror = 0;

        on_collide(&mut game, 1, entity_types::BOOMERANG);

        assert_eq!(game.room_type, RoomType::ThreeSwitchesOneBoomerang);
        assert_eq!(game.count_entities(entity_types::CHEST), 0);
    }
}
