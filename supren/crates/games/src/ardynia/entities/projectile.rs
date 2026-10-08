/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ardynia:src/entities/projectile.h ardynia:src/entities/projectile.cpp

use crate::ardynia::entity::Entity;
use crate::ardynia::entity_types::{self, EntityType};
use supren_no_panic::no_panic;

const PROJECTILE_VELOCITY: i8 = 2;

/// `(offset_x, offset_y, vx, vy)` per facing direction, indexed by
/// `Direction as usize` (Left/Right/Up/Down = 0/1/2/3, matching the
/// original's row order). ardynia:src/entities/projectile.cpp:6 spawnData
const SPAWN_DATA: [(i8, i8, i8, i8); 4] = [
    (-18, -4, -PROJECTILE_VELOCITY, 0),
    (11, -4, PROJECTILE_VELOCITY, 0),
    (-5, -20, 0, -PROJECTILE_VELOCITY),
    (-1, 6, 0, PROJECTILE_VELOCITY),
];

/// Fired from a magic ring shot: spawns offset from the player facing
/// their current direction, flies straight, flickers every frame via
/// `tookDamageCount`, and fizzles out at zero duration.
///
/// ardynia:src/entities/projectile.cpp:17 Projectile::update
#[no_panic]
pub fn update(
    me: &mut Entity,
    player: &Entity,
    frame: u8,
    audio: &mut crate::ardynia::audio::Audio,
) -> EntityType {
    if me.duration == 20 {
        let (ox, oy, vx, vy) = SPAWN_DATA[player.dir as usize];
        me.x = player.x + ox as i16;
        me.y = (player.y as i16 + oy as i16) as i8;
        me.vx = vx;
        me.vy = vy;
        audio.play(crate::ardynia::audio::Effect::Boomerang);
    }

    me.duration = me.duration.wrapping_sub(1);
    me.x += me.vx as i16;
    me.y = me.y.wrapping_add(me.vy);

    // Cheap way to accomplish flicker.
    me.took_damage_count = frame;

    if me.duration == 0 {
        me.kind = entity_types::UNSET;
    }

    entity_types::UNSET
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ardynia::entity::Direction;

    #[test]
    fn spawns_offset_from_player_facing_right() {
        let mut e = Entity {
            duration: 20,
            ..Entity::default()
        };
        let player = Entity {
            x: 50,
            y: 30,
            dir: Direction::Right,
            ..Entity::default()
        };
        update(
            &mut e,
            &player,
            0,
            &mut crate::ardynia::audio::Audio::default(),
        );
        assert_eq!(e.x, 50 + 11 + PROJECTILE_VELOCITY as i16);
        assert_eq!(e.y, 30 - 4);
        assert_eq!(e.vx, PROJECTILE_VELOCITY);
    }

    #[test]
    fn fizzles_out_at_zero_duration() {
        let mut e = Entity {
            kind: entity_types::PROJECTILE,
            duration: 1,
            ..Entity::default()
        };
        let player = Entity::default();
        update(
            &mut e,
            &player,
            0,
            &mut crate::ardynia::audio::Audio::default(),
        );
        assert_eq!(e.duration, 0);
        assert_eq!(e.kind, entity_types::UNSET);
    }
}
