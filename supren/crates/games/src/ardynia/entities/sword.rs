/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ardynia:src/entities/sword.h ardynia:src/entities/sword.cpp

use crate::ardynia::entity::{Direction, Entity, MIRROR_HORIZONTAL, MIRROR_VERTICAL};
use crate::ardynia::entity_types::{self, EntityType};
use supren_no_panic::no_panic;

/// Pure "attached prop": snaps to one of 4 fixed offsets/frames around
/// the player based on facing direction, and self-destructs after
/// `duration` frames.
///
/// `y`-offset arithmetic uses `wrapping_sub`/`wrapping_add` — the
/// original's `int8_t` fields promote to `int` for `+`/`-` (never
/// trapping) then narrow back on assignment; Rust's checked `i8`
/// arithmetic would panic in debug builds on the same inputs near the
/// screen edges.
///
/// ardynia:src/entities/sword.cpp:4 Sword::update
#[no_panic]
pub fn update(me: &mut Entity, player: &Entity) -> EntityType {
    match player.dir {
        Direction::Left => {
            me.x = player.x - 18;
            me.y = player.y.wrapping_sub(4);
            me.current_frame = 0;
            me.mirror = 0;
        }
        Direction::Right => {
            me.x = player.x + 11;
            me.y = player.y.wrapping_sub(4);
            me.current_frame = 0;
            me.mirror = MIRROR_HORIZONTAL;
        }
        Direction::Up => {
            me.x = player.x - 5;
            me.y = player.y.wrapping_sub(22);
            me.current_frame = 1;
            me.mirror = MIRROR_VERTICAL;
        }
        Direction::Down => {
            me.x = player.x - 1;
            me.y = player.y.wrapping_add(6);
            me.current_frame = 1;
            me.mirror = 0;
        }
    }

    // Pre-decrement-then-compare, matching `--me->duration == 0` exactly
    // (a `u8` wrapping decrement, not a checked one).
    me.duration = me.duration.wrapping_sub(1);
    if me.duration == 0 {
        me.kind = entity_types::UNSET;
    }

    entity_types::UNSET
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_left_of_player_facing_left() {
        let mut sword = Entity {
            duration: 20,
            ..Entity::default()
        };
        let player = Entity {
            x: 50,
            y: 30,
            dir: Direction::Left,
            ..Entity::default()
        };
        update(&mut sword, &player);
        assert_eq!(sword.x, 32);
        assert_eq!(sword.y, 26);
        assert_eq!(sword.mirror, 0);
    }

    #[test]
    fn self_destructs_when_duration_reaches_zero() {
        let mut sword = Entity {
            duration: 1,
            ..Entity::default()
        };
        let player = Entity::default();
        update(&mut sword, &player);
        assert_eq!(sword.kind, entity_types::UNSET);
    }
}
