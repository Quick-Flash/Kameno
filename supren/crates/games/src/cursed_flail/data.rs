/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Cursed Flail cart data extracted from `cursed_flail.p8.png`.
//!
//! Gfx keeps raw PNG-cart low-nibble-left packing; the renderer converts it
//! through `Pico8Screen::with_raw_cart_gfx`. Map rows 0..31 and 32..63 are
//! combined because the cart uses both shared map storage ranges. Keep map
//! data mutable at runtime because the source uses `mset`.

use supren_no_panic::no_panic;
pub static GFX_DATA: &[u8; 8192] = include_bytes!("data/gfx.bin");
pub static MAP_ROM: &[u8; 8192] = include_bytes!("data/map.bin");
pub static SPRITE_FLAGS: &[u8; 256] = include_bytes!("data/sprite_flags.bin");
pub static SFX_DATA: &[u8; 4352] = include_bytes!("data/sfx.bin");
pub static MUSIC_DATA: &[u8; 256] = include_bytes!("data/music.bin");

pub const MAP_W: usize = 128;
pub const MAP_H: usize = 64;

#[derive(Clone)]
pub struct MapRam {
    cells: [u8; MAP_W * MAP_H],
}

impl MapRam {
    #[no_panic]
    pub fn from_rom() -> Self {
        Self { cells: *MAP_ROM }
    }

    #[no_panic]
    pub fn reset(&mut self) {
        self.cells.copy_from_slice(MAP_ROM);
    }

    #[no_panic]
    pub fn get(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
            return 0;
        }
        self.cells[y as usize * MAP_W + x as usize]
    }

    #[no_panic]
    pub fn set(&mut self, x: i32, y: i32, value: u8) {
        if x >= 0 && y >= 0 && x < MAP_W as i32 && y < MAP_H as i32 {
            self.cells[y as usize * MAP_W + x as usize] = value;
        }
    }

    #[no_panic]
    pub fn flags(tile: u8) -> u8 {
        SPRITE_FLAGS[tile as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_ram_reset_restores_mutated_tile() {
        let mut map = MapRam::from_rom();
        let original = map.get(0, 0);
        map.set(0, 0, original.wrapping_add(1));
        map.reset();
        assert_eq!(map.get(0, 0), original);
    }

    #[test]
    fn cart_assets_have_pico8_sizes() {
        assert_eq!(GFX_DATA.len(), 8192);
        assert_eq!(MAP_ROM.len(), 8192);
        assert_eq!(SPRITE_FLAGS.len(), 256);
    }
}
