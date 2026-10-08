/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ardynia:src/entities/boomerang.h ardynia:src/entities/boomerang.cpp

use crate::ardynia::entity::{Direction, Entity};
use crate::ardynia::entity_types::{self, EntityType};
use crate::ardynia::game::{Game, RoomType};
use crate::ardynia::player::Player;
use crate::ardynia::state::ArdyniaSaveData;
use supren_no_panic::no_panic;

const V: i16 = 3;

/// Flies out from the player facing whichever way they were last
/// facing, then homes back once its flight `duration` runs out —
/// self-destructing once it's within 3px of the player again.
///
/// ardynia:src/entities/boomerang.cpp:10 Boomerang::update
#[no_panic]
pub fn update(me: &mut Entity, player: &Entity, frame: u8, game: &mut Game) -> EntityType {
    let px = player.x;
    let py = player.y as i16;

    // Initial duration? Then "spawn".
    if me.duration == 20 {
        me.dir = player.dir;
        me.x = player.x;
        me.y = player.y.wrapping_sub(6);
        game.player
            .audio
            .play(crate::ardynia::audio::Effect::Boomerang);

        if game.room_type == RoomType::ThreeSwitchesOneBoomerang {
            game.set_all_switches(0);
        }
    }

    let mut nx = me.x;
    let mut ny = me.y as i16;

    if me.duration > 0 {
        me.duration -= 1;

        match me.dir {
            Direction::Left => nx -= V,
            Direction::Right => nx += V,
            Direction::Up => ny -= V,
            Direction::Down => ny += V,
        }
    } else if (px - me.x).abs() < 3 && (py - me.y as i16).abs() < 3 {
        me.kind = entity_types::UNSET;
    } else {
        if me.x > px {
            nx -= V;
        } else if me.x < px {
            nx += V;
        }
        if (me.y as i16) > py {
            ny -= V;
        } else if (me.y as i16) < py {
            ny += V;
        }
    }

    me.x = nx;
    me.y = ny as i8;

    me.rotate_via_mirror(frame);

    entity_types::UNSET
}

/// Picks up items in flight (delegating to `Player::on_collide`, same
/// as touching them directly with the player would), or starts
/// returning home on hitting an enemy.
///
/// `me_slot` indexes `game.player.entities[]` (0 = sword, 1 = the
/// equipped throwable item) rather than taking `me: &mut Entity`
/// directly — boomerangs live there, not in `game.entities[]` (see
/// `player.rs`'s module doc), and `Player::on_collide` needs `game`
/// mutably for the pickup delegation anyway.
///
/// ardynia:src/entities/boomerang.cpp:72 Boomerang::onCollide
#[no_panic]
pub fn on_collide(
    game: &mut Game,
    me_slot: usize,
    other_index: usize,
    save: &mut ArdyniaSaveData,
) -> EntityType {
    let other_type = game.entities[other_index].kind;

    // Hit something the player can collect? Collect it and keep going.
    if (entity_types::BOMB..=entity_types::KEY).contains(&other_type)
        && other_type != entity_types::CHEST
    {
        return Player::on_collide(game, other_index, save);
    }

    // Hit an enemy? Then begin returning to the player.
    if (entity_types::BLOB..=entity_types::NEMESIS).contains(&other_type) {
        game.player.entities[me_slot].duration = 0;
    }

    entity_types::UNSET
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawns_at_player_facing_their_direction() {
        let mut me = Entity {
            duration: 20,
            ..Entity::default()
        };
        let player = Entity {
            x: 40,
            y: 30,
            dir: Direction::Up,
            ..Entity::default()
        };
        let mut game = Game::default();
        update(&mut me, &player, 0, &mut game);
        assert_eq!(me.dir, Direction::Up);
        assert_eq!(me.x, 40);
        // Spawns at player.y - 6 (24), then the same frame's `duration
        // > 0` flight step immediately moves it another `V` (3) further
        // up, since `duration` (still 20) isn't reset by spawning.
        assert_eq!(me.y, 24 - V as i8);
    }

    #[test]
    fn self_destructs_once_back_near_the_player() {
        let mut me = Entity {
            duration: 0,
            x: 41,
            y: 31,
            ..Entity::default()
        };
        let player = Entity {
            x: 40,
            y: 30,
            ..Entity::default()
        };
        let mut game = Game::default();
        update(&mut me, &player, 0, &mut game);
        assert_eq!(me.kind, entity_types::UNSET);
    }

    #[test]
    fn hitting_an_enemy_starts_the_return_flight() {
        let mut game = Game::default();
        let mut save = ArdyniaSaveData::default();
        game.entities[0].kind = entity_types::BLOB;
        game.player.entities[1].duration = 20;

        on_collide(&mut game, 1, 0, &mut save);
        assert_eq!(game.player.entities[1].duration, 0);
    }

    #[test]
    fn picking_up_a_heart_delegates_to_player() {
        let mut game = Game::default();
        let mut save = ArdyniaSaveData::default();
        save.total_health = 3;
        game.player.entity.health = 1;
        game.entities[0].kind = entity_types::HEART;

        on_collide(&mut game, 1, 0, &mut save);
        assert_eq!(game.player.entity.health, 2);
        assert_eq!(game.entities[0].kind, entity_types::UNSET);
    }
}
