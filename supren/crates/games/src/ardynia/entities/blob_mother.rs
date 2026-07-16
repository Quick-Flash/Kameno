/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ardynia:src/entities/blobMother.h ardynia:src/entities/blobMother.cpp

use crate::ardynia::entity::{Direction, Entity, HEIGHT, MIRROR_HORIZONTAL, WIDTH};
use crate::ardynia::entity_types::{self, EntityType};
use crate::ardynia::rng::random_range;
use crate::rng::XorShift64;

/// Bounces diagonally around the top portion of the room, spawning a
/// `Blob` roughly every 50 frames. `duration` doubles as a "moving
/// up/down" flag here (not a real countdown) — the original
/// `static_cast<Direction>`s it directly, so this port reuses
/// `Direction::Up`/`Direction::Down`'s raw discriminants (2/3) the
/// same way.
///
/// ardynia:src/entities/blobMother.cpp:4 BlobMother::update
pub fn update(me: &mut Entity, player: &Entity, frame: u8, rng: &mut XorShift64) -> EntityType {
    if frame % 2 == 1 || frame % 3 == 2 {
        return entity_types::UNSET;
    }

    if me.duration == 10 {
        me.dir = if frame & 1 == 1 {
            Direction::Right
        } else {
            Direction::Left
        };
        me.duration = Direction::Up as u8;
    }

    let mut nx = me.x;
    let mut ny = me.y as i16;

    if me.dir == Direction::Left {
        nx -= 1;
    } else {
        nx += 1;
    }

    if me.duration == Direction::Up as u8 {
        ny -= 1;
    } else {
        ny += 1;
    }

    me.move_to(nx, ny as i8, false);

    let mut should_undo = false;

    if !(0..HEIGHT - 14).contains(&ny) {
        should_undo = true;
        // Flip Up<->Down (2<->3): `5 - duration`.
        me.duration = 5 - me.duration;
    }

    if !(0..WIDTH - 30).contains(&nx) {
        should_undo = true;
        // Flip Left<->Right (0<->1): `1 - dir`.
        me.dir = if (me.dir as u8) == 0 {
            Direction::Right
        } else {
            Direction::Left
        };
    }

    me.mirror = if me.x < player.x {
        MIRROR_HORIZONTAL
    } else {
        0
    };

    if should_undo {
        me.undo_move();
    }

    if random_range(rng, 0, 50) == 0 {
        entity_types::BLOB
    } else {
        entity_types::UNSET
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_frame_picks_initial_direction_and_vertical_mode() {
        let mut e = Entity {
            duration: 10,
            x: 10,
            y: 10,
            ..Entity::default()
        };
        let player = Entity::default();
        let mut rng = XorShift64::new(3);
        update(&mut e, &player, 0, &mut rng);
        assert_eq!(e.dir, Direction::Left);
        assert_eq!(e.duration, Direction::Up as u8);
    }

    #[test]
    fn bounces_off_bottom_of_its_roaming_band() {
        let mut e = Entity {
            duration: Direction::Down as u8,
            dir: Direction::Right,
            x: 10,
            y: (HEIGHT - 15) as i8,
            ..Entity::default()
        };
        let player = Entity::default();
        let mut rng = XorShift64::new(3);
        let prev_y = e.y;
        update(&mut e, &player, 0, &mut rng);
        // Flips Down(3) -> Up(2) and undoes the move that crossed the
        // band.
        assert_eq!(e.duration, Direction::Up as u8);
        assert_eq!(e.y, prev_y);
    }
}
