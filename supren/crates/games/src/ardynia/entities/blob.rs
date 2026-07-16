/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ardynia:src/entities/blob.h ardynia:src/entities/blob.cpp

use crate::ardynia::entity::Entity;
use crate::ardynia::entity_types::{self, EntityType};
use crate::ardynia::rng::random_range;
use crate::rng::XorShift64;

/// Rests most frames; roughly 1-in-61 frames, hops one step towards the
/// player and holds the "hop" sprite frame for 10 frames.
///
/// ardynia:src/entities/blob.cpp:5 Blob::update
pub fn update(me: &mut Entity, player: &Entity, frame: u8, rng: &mut XorShift64) -> EntityType {
    if frame as i32 == random_range(rng, 0, 61) {
        me.move_towards_other_entity(player, 1);
        me.current_frame = 1;
        me.duration = 10;
    }

    if me.duration > 0 {
        me.duration -= 1;
        if me.duration == 0 {
            me.current_frame = 0;
        }
    }

    entity_types::UNSET
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hop_holds_frame_for_ten_ticks_then_rests() {
        let mut e = Entity {
            duration: 10,
            current_frame: 1,
            ..Entity::default()
        };
        let player = Entity::default();
        let mut rng = XorShift64::new(1);
        for _ in 0..9 {
            update(&mut e, &player, 99, &mut rng);
        }
        assert_eq!(e.duration, 1);
        assert_eq!(e.current_frame, 1);
        update(&mut e, &player, 99, &mut rng);
        assert_eq!(e.duration, 0);
        assert_eq!(e.current_frame, 0);
    }
}
