/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ardynia:src/entities/explosion.h ardynia:src/entities/explosion.cpp

use crate::ardynia::entity::Entity;
use crate::ardynia::entity_types::{self, EntityType};
use supren_no_panic::no_panic;

/// Grows its hitbox once at `duration == 20`, flickers frame/mirror by
/// `frame % 4` (cheap animation, reusing `tookDamageCount` as a
/// per-frame scratch value rather than its usual invuln-timer meaning),
/// self-destructs at `duration == 0`.
///
/// The original's declared signature takes an `Entity* player` it never
/// reads — dropped here, not just unused.
///
/// ardynia:src/entities/explosion.cpp:3 Explosion::update
#[no_panic]
pub fn update(me: &mut Entity, frame: u8) -> EntityType {
    if me.duration == 20 {
        me.height += 5;
    }

    // Cheap way to get flicker.
    me.took_damage_count = frame;
    me.current_frame = 0;

    if me.duration > 0 {
        me.duration -= 1;
        me.mirror = frame % 4;
    } else {
        me.kind = entity_types::UNSET;
    }

    entity_types::UNSET
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grows_hitbox_once_at_duration_20() {
        let mut e = Entity {
            duration: 20,
            height: 16,
            ..Entity::default()
        };
        update(&mut e, 0);
        assert_eq!(e.height, 21);
        assert_eq!(e.duration, 19);

        // Doesn't grow again on later frames.
        update(&mut e, 1);
        assert_eq!(e.height, 21);
    }

    #[test]
    fn self_destructs_at_zero_duration() {
        let mut e = Entity {
            kind: entity_types::EXPLOSION,
            duration: 1,
            ..Entity::default()
        };
        update(&mut e, 0);
        assert_eq!(e.duration, 0);
        assert_ne!(e.kind, entity_types::UNSET);

        update(&mut e, 0);
        assert_eq!(e.kind, entity_types::UNSET);
    }
}
