/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ardynia:src/entities/snake.h ardynia:src/entities/snake.cpp

use crate::ardynia::entity::{self, Entity, MIRROR_HORIZONTAL};
use crate::ardynia::entity_types::{self, EntityType};
use crate::ardynia::map::{TileDef, TileRoom};
use supren_no_panic::no_panic;

/// `duration` reused as a 2-state mode flag (file-scope `enum
/// SnakeMode` in the original): `Leisure` ambles back and forth until
/// the player lines up in front of it, then `Pursue` charges straight
/// at them until it hits a wall/water/screen edge.
const LEISURE: u8 = 0;
const PURSUE: u8 = 1;

const LEISURE_VELOCITY: i8 = 1;
const PURSUE_VELOCITY: i8 = 3;

/// `mirror` per facing `Direction` (Left/Right/Up/Down = 0/1/2/3) — only
/// flips horizontally, matching the sprite only being drawn facing
/// left/right. ardynia:src/entities/snake.cpp:11 SnakeMirrors
const SNAKE_MIRRORS: [u8; 4] = [MIRROR_HORIZONTAL, 0, 0, 0];

/// ardynia:src/entities/snake.cpp:21 Snake::update
#[no_panic]
pub fn update(me: &mut Entity, player: &Entity, frame: u8, tile_room: &TileRoom) -> EntityType {
    if !frame.is_multiple_of(4) {
        return entity_types::UNSET;
    }

    if me.duration == 11 {
        me.vx = LEISURE_VELOCITY;
        me.duration = LEISURE;
    }

    if me.duration == LEISURE && me.vx != 0 && player.x > me.x && player.x < me.x + 13 {
        me.duration = PURSUE;
        me.vx = 0;
        me.vy = if me.y > player.y {
            -PURSUE_VELOCITY
        } else {
            PURSUE_VELOCITY
        };
    }

    let off_screen = entity::util::is_off_screen(me.x, me.y, 8);
    let hit_wall = if off_screen {
        false
    } else {
        let current_tile = tile_room.get_tile_at(me.x as u8, me.y as u8);
        current_tile == TileDef::Stone || current_tile == TileDef::Water
    };
    if off_screen || hit_wall {
        me.undo_move();

        if me.duration == LEISURE {
            me.vx = me.vx.wrapping_neg();
            me.vy = me.vy.wrapping_neg();
        } else {
            // `!vx`/`!vy` in the original — C's *logical* not on an int,
            // not bitwise: since exactly one of vx/vy is ever nonzero
            // while pursuing, this reliably swaps which axis is moving
            // (nonzero -> 0, zero -> 1) rather than negating.
            me.vx = (me.vx == 0) as i8;
            me.vy = (me.vy == 0) as i8;
            me.duration = LEISURE;
        }
    }

    me.move_to(
        me.x + me.vx as i16,
        (me.y as i16 + me.vy as i16) as i8,
        false,
    );

    me.mirror = SNAKE_MIRRORS[me.dir as usize];
    // The sprite has only 2 frames; the original's `(frame - 1) / 30`
    // produces indices 0–8 as frame wraps 0–255, reading garbage PROGMEM
    // on AVR (visual glitch) but panicking on bounds-checked Rust.
    // `& 1` keeps the 2-frame toggle the author intended.
    me.current_frame = (frame.wrapping_sub(1) / 30) & 1;

    entity_types::UNSET
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room() -> TileRoom {
        TileRoom::default()
    }

    #[test]
    fn leisure_snake_starts_moving_on_spawn() {
        let mut e = Entity {
            duration: 11,
            ..Entity::default()
        };
        let player = Entity::default();
        update(&mut e, &player, 4, &room());
        assert_eq!(e.vx, LEISURE_VELOCITY);
        assert_eq!(e.duration, LEISURE);
    }

    #[test]
    fn leisure_snake_pursues_when_player_lines_up_horizontally() {
        let mut e = Entity {
            x: 10,
            y: 20,
            vx: LEISURE_VELOCITY,
            duration: LEISURE,
            ..Entity::default()
        };
        let player = Entity {
            x: 15,
            y: 30,
            ..Entity::default()
        };
        update(&mut e, &player, 4, &room());
        assert_eq!(e.duration, PURSUE);
        assert_eq!(e.vx, 0);
        assert_eq!(e.vy, PURSUE_VELOCITY);
    }

    #[test]
    fn skips_non_multiple_of_4_frames() {
        let mut e = Entity {
            duration: 11,
            ..Entity::default()
        };
        let player = Entity::default();
        update(&mut e, &player, 1, &room());
        assert_eq!(e.duration, 11);
    }
}
