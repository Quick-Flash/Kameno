/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ardynia:src/entities/skeleton.h ardynia:src/entities/skeleton.cpp

use crate::ardynia::entity::{Entity, HEIGHT, WIDTH, util};
use crate::ardynia::entity_types::{self, EntityType};
use crate::ardynia::state::ArdyniaSaveData;
use crate::rng::XorShift64;
use supren_no_panic::no_panic;

const SKELETON_VEL_COUNT: i32 = 5;

/// Base `(vx, vy)` per roll, scaled by `factor` (current dungeon + 1)
/// below.
///
/// The original reads this table from a `PROGMEM int8_t[]` using
/// `pgm_read_word` (a **2-byte** read) at a **1-byte** stride
/// (`skeleton_vels + roll * 2`) — a latent bug that reads two
/// overlapping/misaligned bytes as one 16-bit value instead of one
/// clean byte. Simulating that byte-for-byte and then letting the
/// result narrow back into `int8_t vx`/`vy` (as this port's fidelity
/// rules would normally require) turns out to reproduce exactly this
/// table's intended values for every roll *except* `roll == 4`'s `vy`,
/// which reads one element past the end of the 10-element array —
/// undefined content dependent on whatever the AVR linker happened to
/// place next in flash, not something derivable from the source and
/// not reproducible on a different target (this Cortex-M33 build) even
/// in principle. `0` is used there as the one defensible fallback (see
/// the port's memory notes for the full derivation).
///
/// ardynia:src/entities/skeleton.cpp:8 skeleton_vels
const SKELETON_VEL_TABLE: [(i8, i8); SKELETON_VEL_COUNT as usize] =
    [(0, 0), (0, 1), (0, -1), (1, 0), (-1, 0)];

/// ardynia:src/entities/skeleton.cpp:16 Skeleton::update
#[no_panic]
pub fn update(
    me: &mut Entity,
    _player: &Entity,
    frame: u8,
    save: &ArdyniaSaveData,
    rng: &mut XorShift64,
) -> EntityType {
    // Have the current dungeon influence how difficult they are to
    // deal with.
    let factor = save.current_dungeon as i16 + 1;

    if frame as i16 % (30 / factor.max(1)).max(1) == 0 {
        me.mirror = 1 - me.mirror;
    }

    if !frame.is_multiple_of(5) {
        return entity_types::UNSET;
    }

    if me.duration == 0 {
        me.duration = (16 / factor) as u8;
        let roll = rng.range(0, SKELETON_VEL_COUNT) as usize;
        let (base_vx, base_vy) = SKELETON_VEL_TABLE[roll];
        me.vx = (base_vx as i16 * factor) as i8;
        me.vy = (base_vy as i16 * factor) as i8;
    }

    me.duration -= 1;

    let nx = util::clamp(
        (me.x + me.vx as i16) as i8,
        2,
        (WIDTH - 16 - 2 - me.width as i16) as i8,
    ) as i16;
    let ny = util::clamp(
        (me.y as i16 + me.vy as i16) as i8,
        2,
        (HEIGHT - 2 - me.height as i16) as i8,
    ) as i8;
    me.move_to(nx, ny, false);

    entity_types::UNSET
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factor_scales_with_current_dungeon() {
        let mut e = Entity {
            x: 20,
            y: 20,
            width: 16,
            height: 16,
            duration: 0,
            ..Entity::default()
        };
        let player = Entity::default();
        let mut save = ArdyniaSaveData::default();
        save.current_dungeon = 2; // factor = 3
        let mut rng = XorShift64::new(7);
        update(&mut e, &player, 5, &save, &mut rng);
        // Set to `16 / factor` (5) then decremented once, unconditionally,
        // the same frame — matching `me->duration -= 1;` running right
        // after the reset check in the original.
        assert_eq!(e.duration, 16 / 3 - 1);
        // vx/vy must each be a multiple of factor (3), matching the
        // lookup table's base values times factor.
        assert_eq!(e.vx % 3, 0);
        assert_eq!(e.vy % 3, 0);
    }

    #[test]
    fn non_multiple_of_5_frames_are_skipped() {
        let mut e = Entity {
            duration: 4,
            ..Entity::default()
        };
        let player = Entity::default();
        let save = ArdyniaSaveData::default();
        let mut rng = XorShift64::new(7);
        update(&mut e, &player, 3, &save, &mut rng);
        assert_eq!(e.duration, 4);
    }
}
