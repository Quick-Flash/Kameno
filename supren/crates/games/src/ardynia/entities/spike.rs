/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ardynia:src/entities/spike.h ardynia:src/entities/spike.cpp

use crate::ardynia::entity::{Entity, HEIGHT};
use crate::ardynia::entity_types::{self, EntityType};
use supren_no_panic::no_panic;

/// `health` reused as a 3-state mode flag (file-scope `enum SpikeMode`
/// in the original, not a real health value — spikes have `health: 0`
/// in their template and are never damaged).
const IDLE: i8 = 0;
const PURSUE: i8 = 1;
const RETREAT: i8 = 2;

const PURSUE_VELOCITY: i8 = 2;
const RETREAT_VELOCITY: i8 = 1;

/// A wall-mounted spike that pokes out and retreats when the player
/// walks in front of it. `duration == 11` (the template's spawn value)
/// resets it to `Idle`, matching every other "just-spawned" marker in
/// this codebase (Snake uses the same convention).
///
/// ardynia:src/entities/spike.cpp:13 Spike::update
#[no_panic]
pub fn update(me: &mut Entity, player: &Entity, frame: u8) -> EntityType {
    if frame.is_multiple_of(2) {
        return entity_types::UNSET;
    }

    if me.duration == 11 {
        me.duration = 0;
        me.health = IDLE;
        me.vy = 0;
    }

    match me.health {
        IDLE => {
            if player.x >= me.x && player.x <= me.x + 8 {
                me.health = PURSUE;
                me.vy = if (me.y as i16) < HEIGHT / 2 {
                    PURSUE_VELOCITY
                } else {
                    -PURSUE_VELOCITY
                };
            }
        }
        PURSUE => {
            if (me.y as i16) >= HEIGHT - 8 || me.y <= 0 {
                me.health = RETREAT;
                me.vy = if me.vy > 0 {
                    -RETREAT_VELOCITY
                } else {
                    RETREAT_VELOCITY
                };
            }
        }
        _ => {
            // RETREAT
            if me.y <= 0 || (me.y as i16) >= HEIGHT - 8 {
                me.health = IDLE;
                me.vy = 0;
            }
        }
    }

    me.y = me.y.wrapping_add(me.vy);

    entity_types::UNSET
}

/// Bounces the player (or another spike, on the RETREAT swap) back
/// out — only while actively poking out (`Pursue`).
///
/// ardynia:src/entities/spike.cpp:58 Spike::onCollide
#[no_panic]
pub fn on_collide(
    me: &mut Entity,
    other: &Entity,
    audio: &mut crate::ardynia::audio::Audio,
) -> EntityType {
    if me.health != PURSUE {
        return entity_types::UNSET;
    }

    if other.kind == entity_types::PLAYER || other.kind == entity_types::SPIKE {
        me.health = RETREAT;
        me.vy = if me.vy > 0 {
            -RETREAT_VELOCITY
        } else {
            RETREAT_VELOCITY
        };
        if other.kind == entity_types::SPIKE {
            audio.play(crate::ardynia::audio::Effect::MetalCling);
        }
    }

    entity_types::UNSET
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_spike_pursues_when_player_lines_up() {
        let mut spike = Entity {
            x: 10,
            y: 5,
            health: IDLE,
            duration: 0,
            ..Entity::default()
        };
        let player = Entity {
            x: 14,
            ..Entity::default()
        };
        update(&mut spike, &player, 1);
        assert_eq!(spike.health, PURSUE);
        assert_eq!(spike.vy, PURSUE_VELOCITY);
    }

    #[test]
    fn even_frames_are_skipped() {
        let mut spike = Entity {
            health: IDLE,
            ..Entity::default()
        };
        let player = Entity {
            x: 0,
            ..Entity::default()
        };
        update(&mut spike, &player, 2);
        assert_eq!(spike.health, IDLE);
    }

    #[test]
    fn pursuing_spike_retreats_at_screen_edge() {
        let mut spike = Entity {
            health: PURSUE,
            vy: PURSUE_VELOCITY,
            y: (HEIGHT - 8) as i8,
            ..Entity::default()
        };
        let player = Entity::default();
        update(&mut spike, &player, 1);
        assert_eq!(spike.health, RETREAT);
        assert_eq!(spike.vy, -RETREAT_VELOCITY);
    }

    #[test]
    fn on_collide_only_bounces_while_pursuing() {
        let mut spike = Entity {
            health: IDLE,
            ..Entity::default()
        };
        let other = Entity {
            kind: entity_types::PLAYER,
            ..Entity::default()
        };
        on_collide(
            &mut spike,
            &other,
            &mut crate::ardynia::audio::Audio::default(),
        );
        assert_eq!(spike.health, IDLE);

        spike.health = PURSUE;
        spike.vy = PURSUE_VELOCITY;
        on_collide(
            &mut spike,
            &other,
            &mut crate::ardynia::audio::Audio::default(),
        );
        assert_eq!(spike.health, RETREAT);
        assert_eq!(spike.vy, -RETREAT_VELOCITY);
    }
}
