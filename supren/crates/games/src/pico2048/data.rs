/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Sprite data extracted from `2048.p8.png`.

use supren_no_panic::no_panic;
pub static GFX_DATA: &[u8; 8192] = include_bytes!("data/gfx.bin");
pub static SFX_DATA: &[u8; 4352] = include_bytes!("data/sfx.bin");
pub static MUSIC_DATA: &[u8; 256] = include_bytes!("data/music.bin");

#[inline]
#[no_panic]
pub fn gfx_pixel(x: usize, y: usize) -> u8 {
    let byte = GFX_DATA[y * 64 + x / 2];
    if x.is_multiple_of(2) {
        byte >> 4
    } else {
        byte & 0x0f
    }
}

/// Color returned by source `pget(x*tw+ofs,y*tw+ofs+5)` for merged tile.
#[no_panic]
pub fn ripple_color(value: u16) -> u8 {
    let (sx, sy) = match value {
        2 => (24, 32),
        4 => (48, 32),
        8 => (72, 32),
        16 => (96, 32),
        32 => (0, 64),
        64 => (24, 64),
        128 => (48, 64),
        256 => (72, 64),
        512 => (96, 64),
        1024 => (0, 96),
        2048 => (24, 96),
        4096 => (48, 96),
        _ => return 0,
    };
    gfx_pixel(sx, sy + 5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gfx_data_has_expected_size_and_range() {
        assert_eq!(GFX_DATA.len(), 8192);
        for y in 0..128 {
            for x in 0..128 {
                assert!(gfx_pixel(x, y) < 16);
            }
        }
    }

    #[test]
    fn title_sprite_regions_are_readable() {
        for x in [0, 24, 48, 72] {
            assert!(gfx_pixel(x, 32) < 16);
            assert!(gfx_pixel(x + 23, 55) < 16);
        }
    }
}
