/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ardynia:src/entities/bomb.h ardynia:src/entities/bomb.cpp

use crate::ardynia::entity::Entity;
use crate::ardynia::entity_types::{self, EntityType};
use supren_no_panic::no_panic;

/// `health` doubles as "is dormant": `0` means an inert item drop,
/// `1` means an active bomb counting down to explode. Flickers via
/// `tookDamageCount` for the last second, then turns into an
/// `Explosion` at zero duration.
///
/// The original's declared signature takes an unused `Entity& player`
/// and `uint8_t frame` — both dropped here, not just unused.
///
/// ardynia:src/entities/bomb.cpp:4 Bomb::update
#[no_panic]
pub fn update(me: &mut Entity, audio: &mut crate::ardynia::audio::Audio) -> EntityType {
    if me.health == 0 {
        return entity_types::UNSET;
    }

    if me.duration > 0 {
        me.duration -= 1;

        if me.duration == 59 {
            me.took_damage_count = 60;
        }

        entity_types::UNSET
    } else {
        audio.play(crate::ardynia::audio::Effect::Boomerang);
        entity_types::EXPLOSION
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dormant_bomb_does_nothing() {
        let mut e = Entity {
            health: 0,
            duration: 10,
            ..Entity::default()
        };
        assert_eq!(
            update(&mut e, &mut crate::ardynia::audio::Audio::default()),
            entity_types::UNSET
        );
        assert_eq!(e.duration, 10);
    }

    #[test]
    fn active_bomb_counts_down_then_explodes() {
        let mut e = Entity {
            health: 1,
            duration: 60,
            ..Entity::default()
        };
        update(&mut e, &mut crate::ardynia::audio::Audio::default());
        assert_eq!(e.duration, 59);
        assert_eq!(e.took_damage_count, 60);

        for _ in 0..59 {
            update(&mut e, &mut crate::ardynia::audio::Audio::default());
        }
        assert_eq!(e.duration, 0);
        assert_eq!(
            update(&mut e, &mut crate::ardynia::audio::Audio::default()),
            entity_types::EXPLOSION
        );
    }
}
