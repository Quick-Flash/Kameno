/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ardynia:src/entities/lock.h ardynia:src/entities/lock.cpp

use crate::ardynia::entity::Entity;
use crate::ardynia::entity_types::{self, EntityType};
use crate::ardynia::game::Game;
use crate::ardynia::state::ArdyniaSaveData;
use supren_no_panic::no_panic;

/// Consumes a key (or boss key) from the current dungeon's count and
/// removes itself. The original takes `Player&` for the third param (a
/// function-pointer type mismatch against the `Entity&`-typed dispatch
/// table it's actually called through — technically UB, works in
/// practice on AVR) but never reads it; dropped here.
///
/// ardynia:src/entities/lock.cpp:12 Lock::onCollide
#[no_panic]
pub fn on_collide(
    me: &mut Entity,
    other: &Entity,
    game: &mut Game,
    save: &mut ArdyniaSaveData,
) -> EntityType {
    if other.kind == entity_types::PLAYER {
        let dungeon = save.current_dungeon as usize;
        let keys = save.num_keys.get(dungeon).copied().unwrap_or(0);
        let boss_keys = save.boss_keys.get(dungeon).copied().unwrap_or(0);
        if me.kind == entity_types::LOCK && keys > 0 {
            if let Some(keys) = save.num_keys.get_mut(dungeon) {
                *keys -= 1;
            }
            trigger_lock(me, game, save);
        } else if me.kind == entity_types::BOSS_LOCK && boss_keys > 0 {
            trigger_lock(me, game, save);
        }
    }

    entity_types::UNSET
}

/// ardynia:src/entities/lock.cpp:6 triggerLock
#[no_panic]
fn trigger_lock(me: &mut Entity, game: &mut Game, save: &mut ArdyniaSaveData) {
    game.set_current_room_triggered(save);
    me.kind = entity_types::UNSET;
    game.player
        .audio
        .play(crate::ardynia::audio::Effect::PickUpItem);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_unlocks_and_consumes_a_key() {
        let mut game = Game::default();
        let mut save = ArdyniaSaveData::default();
        save.current_dungeon = 1;
        save.num_keys[1] = 2;
        let mut lock = Entity {
            kind: entity_types::LOCK,
            ..Entity::default()
        };
        let player = Entity {
            kind: entity_types::PLAYER,
            ..Entity::default()
        };
        on_collide(&mut lock, &player, &mut game, &mut save);
        assert_eq!(lock.kind, entity_types::UNSET);
        assert_eq!(save.num_keys[1], 1);
    }

    #[test]
    fn no_key_leaves_lock_in_place() {
        let mut game = Game::default();
        let mut save = ArdyniaSaveData::default();
        save.num_keys[0] = 0;
        let mut lock = Entity {
            kind: entity_types::LOCK,
            ..Entity::default()
        };
        let player = Entity {
            kind: entity_types::PLAYER,
            ..Entity::default()
        };
        on_collide(&mut lock, &player, &mut game, &mut save);
        assert_eq!(lock.kind, entity_types::LOCK);
    }

    #[test]
    fn boss_lock_needs_boss_key_not_regular_key() {
        let mut game = Game::default();
        let mut save = ArdyniaSaveData::default();
        save.num_keys[0] = 5; // plenty of regular keys, shouldn't matter
        save.boss_keys[0] = 1;
        let mut lock = Entity {
            kind: entity_types::BOSS_LOCK,
            ..Entity::default()
        };
        let player = Entity {
            kind: entity_types::PLAYER,
            ..Entity::default()
        };
        on_collide(&mut lock, &player, &mut game, &mut save);
        assert_eq!(lock.kind, entity_types::UNSET);
        assert_eq!(save.num_keys[0], 5); // untouched
    }
}
