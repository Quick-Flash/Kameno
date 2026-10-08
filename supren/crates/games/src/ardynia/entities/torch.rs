/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ardynia:src/entities/torch.h ardynia:src/entities/torch.cpp

use crate::ardynia::entity::Entity;
use crate::ardynia::entity_types::{self, EntityType};
use crate::ardynia::game::{Game, RoomType};
use supren_no_panic::no_panic;

/// Unlit torches (`health == 0`) flicker between two frames; lit ones
/// (`health == 1`, the room-load default) sit static. `player` is
/// unused in the original — dropped here.
///
/// ardynia:src/entities/torch.cpp:8 Torch::update
#[no_panic]
pub fn update(me: &mut Entity, frame: u8) -> EntityType {
    if me.health == 0 {
        me.current_frame = frame & 1;
    }

    entity_types::UNSET
}

/// A `PROJECTILE` (the magic ring) extinguishes a lit torch; if that
/// was the room's last lit torch and the room's clear condition is
/// `LastTorchOpensDoors`, all trigger doors in the room open. Torches
/// are also solid to the player (blocks walking through).
///
/// ardynia:src/entities/torch.cpp:16 Torch::onCollide
#[no_panic]
pub fn on_collide(
    me: &mut Entity,
    other: &mut Entity,
    game: &mut Game,
    me_index: usize,
) -> EntityType {
    if other.kind == entity_types::PLAYER {
        other.undo_move();
    }

    if other.kind == entity_types::PROJECTILE {
        if me.health == 0 {
            return entity_types::UNSET;
        }

        me.health = 0;
        // Sync to the array so are_all_torches_lit() sees the
        // updated health — the copy-out dispatch pattern means
        // game.entities[me_index] still has the old value.
        game.entities[me_index].health = 0;

        if game.room_type == RoomType::LastTorchOpensDoors && game.are_all_torches_lit() {
            game.remove_all_trigger_doors();
            game.player
                .audio
                .play(crate::ardynia::audio::Effect::PickUpItem);
        }
    }

    entity_types::UNSET
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlit_torch_flickers_by_frame_parity() {
        let mut t = Entity {
            health: 0,
            ..Entity::default()
        };
        update(&mut t, 4);
        assert_eq!(t.current_frame, 0);
        update(&mut t, 5);
        assert_eq!(t.current_frame, 1);
    }

    #[test]
    fn lit_torch_never_changes_frame() {
        let mut t = Entity {
            health: 1,
            current_frame: 7,
            ..Entity::default()
        };
        update(&mut t, 5);
        assert_eq!(t.current_frame, 7);
    }

    #[test]
    fn projectile_extinguishes_lit_torch() {
        let mut game = Game::default();
        game.entities[1] = Entity {
            kind: entity_types::TORCH,
            health: 1,
            ..Entity::default()
        };
        let mut torch = game.entities[1];
        let mut projectile = Entity {
            kind: entity_types::PROJECTILE,
            ..Entity::default()
        };
        on_collide(&mut torch, &mut projectile, &mut game, 1);
        assert_eq!(torch.health, 0);
    }

    #[test]
    fn opens_doors_when_last_torch_extinguished_in_matching_room_type() {
        let mut game = Game::default();
        game.room_type = RoomType::LastTorchOpensDoors;
        game.entities[0].kind = entity_types::TRIGGER_DOOR;
        // Place the torch in the array at index 1 so the sync works.
        game.entities[1] = Entity {
            kind: entity_types::TORCH,
            health: 1,
            ..Entity::default()
        };
        let mut torch = game.entities[1];
        let mut projectile = Entity {
            kind: entity_types::PROJECTILE,
            ..Entity::default()
        };
        on_collide(&mut torch, &mut projectile, &mut game, 1);
        assert_eq!(game.entities[0].kind, entity_types::UNSET);
    }
}
