/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Cryomancer PICO-8 cart data extracted from `cryomancer.p8.png`.

use supren_no_panic::no_panic;
pub static GFX_DATA: &[u8; 8192] = include_bytes!("data/gfx.bin");
pub static MAP_DATA: &[u8; 8192] = include_bytes!("data/map.bin");
pub static SPRITE_FLAGS: &[u8; 256] = include_bytes!("data/sprite_flags.bin");
pub static MUSIC_DATA: &[u8; 256] = include_bytes!("data/music.bin");
pub static SFX_DATA: &[u8; 4352] = include_bytes!("data/sfx.bin");

pub const MAP_W: usize = 128;
pub const MAP_H: usize = 64;

#[inline]
#[no_panic]
pub fn mget(x: i32, y: i32) -> u8 {
    if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
        return 0;
    }
    MAP_DATA[y as usize * MAP_W + x as usize]
}

#[inline]
#[no_panic]
pub fn fget(tile: u8, flag: u8) -> bool {
    flag < 8 && SPRITE_FLAGS[tile as usize] & (1 << flag) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cart_sections_have_expected_sizes() {
        assert_eq!(GFX_DATA.len(), 8192);
        assert_eq!(MAP_DATA.len(), 8192);
        assert_eq!(SPRITE_FLAGS.len(), 256);
        assert_eq!(MUSIC_DATA.len(), 256);
        assert_eq!(SFX_DATA.len(), 4352);
    }

    #[test]
    fn level_31_data_exists_in_extended_map_rows() {
        let level = super::super::LEVELS[30];
        let mut non_empty = 0;
        for y in level.map_y..level.map_y + level.height {
            for x in level.map_x..level.map_x + level.width {
                non_empty += u16::from(mget(x.into(), y.into()) != 0);
            }
        }
        assert!(non_empty > 0);
    }
}
