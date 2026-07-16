/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Font + canned UI strings — verbatim port of `src/strings.h`.
//!
//! `FONT_TILES` packs two 4×8 glyphs per "frame": `[width, height]`
//! header, then 4 bytes per glyph pair (nibble-packed columns), covering
//! space, A-Y, and '!' — 27 characters, no lowercase/digits/punctuation
//! beyond '!'. `FONT_TILES_UPPER_MASK`/`FONT_TILES_LOWER_MASK` isolate
//! the upper/lower nibble of each byte to pick one glyph out of a pair.
//! Strings are arrays of character codes (not ASCII): `code >> 1` selects
//! the glyph pair (frame), `code & 1` selects upper (0) vs lower (1)
//! glyph within it. Terminated by `0xFF`. See `renderer.rs`'s
//! `drawString` port (later phase) for the decode.
//!
//! ardynia:src/strings.h

// ardynia:src/strings.h:4 font_tiles
pub const FONT_TILES: [u8; 2 + 52] = [
    // width, height
    4, 8, // ' ' and 'A'
    0xf, 0xaf, 0xaf, 0xf, // 'B' and 'C'
    0x0, 0x64, 0x64, 0x61, // 'D' and 'E'
    0x0, 0x46, 0x46, 0x69, // 'F' and 'G'
    0x0, 0x6a, 0x6a, 0x2e, // 'H' and 'I'
    0x60, 0xb, 0x6b, 0xf0, // 'K' and 'L'
    0x0, 0x7d, 0x7a, 0x76, // 'M' and 'N'
    0x0, 0xde, 0xbc, 0x0, // 'O' and 'P'
    0x0, 0xa6, 0xa6, 0x80, // 'Q' and 'R'
    0x0, 0xa6, 0x22, 0x80, // 'S' and 'T'
    0xe4, 0x4, 0xe2, 0xe2, // 'U' and 'V'
    0x80, 0x77, 0x77, 0x80, // 'W' and 'X'
    0x60, 0x97, 0x93, 0x60, // 'Y' and '!'
    0xd8, 0xb3, 0xdb, 0xe8,
];

// ardynia:src/strings.h:35 font_tiles_upper_mask
pub const FONT_TILES_UPPER_MASK: [u8; 4] = [0x0f, 0x0f, 0x0f, 0x0f];

// ardynia:src/strings.h:39 font_tiles_lower_mask
pub const FONT_TILES_LOWER_MASK: [u8; 4] = [0xf0, 0xf0, 0xf0, 0xf0];

// "NEW GAME" — ardynia:src/strings.h:45 newGame_string
pub const NEW_GAME_STRING: [u8; 9] = [13, 5, 22, 0, 7, 1, 12, 5, 0xFF];

// "CONTINUE" — ardynia:src/strings.h:51 continue_string
pub const CONTINUE_STRING: [u8; 9] = [3, 14, 13, 19, 9, 13, 20, 5, 0xFF];

// "DELETE SAVE" — ardynia:src/strings.h:57 deleteSave_string
pub const DELETE_SAVE_STRING: [u8; 12] = [4, 5, 11, 5, 19, 5, 0, 18, 1, 21, 5, 0xFF];

// "SFX!" — ardynia:src/strings.h:63 sfxOn_string
pub const SFX_ON_STRING: [u8; 5] = [18, 6, 23, 25, 0xFF];

// "SFX" — ardynia:src/strings.h:69 sfxOff_string
pub const SFX_OFF_STRING: [u8; 4] = [18, 6, 23, 0xFF];

// "GAME OVER" — ardynia:src/strings.h:75 gameOver_string
pub const GAME_OVER_STRING: [u8; 10] = [7, 1, 12, 5, 0, 14, 21, 5, 17, 0xFF];

// "QUIT" — ardynia:src/strings.h:81 quitFromGameOver_string
pub const QUIT_FROM_GAME_OVER_STRING: [u8; 5] = [16, 20, 9, 19, 0xFF];

// "EQUIP" — ardynia:src/strings.h:87 equip_string
pub const EQUIP_STRING: [u8; 6] = [5, 16, 20, 9, 15, 0xFF];

// "MAP" — ardynia:src/strings.h:93 map_string
pub const MAP_STRING: [u8; 4] = [12, 1, 15, 0xFF];

// "CONGRATS" — ardynia:src/strings.h:99 congrats_string
pub const CONGRATS_STRING: [u8; 9] = [3, 14, 13, 7, 17, 1, 19, 18, 0xFF];

// "YOU GOT THE SWORD" — ardynia:src/strings.h:105 gotSword_string
pub const GOT_SWORD_STRING: [u8; 18] = [
    24, 14, 20, 0, 7, 14, 19, 0, 19, 8, 5, 0, 18, 22, 14, 17, 4, 0xFF,
];

// "YOU GOT A HEART" — ardynia:src/strings.h:111 gotHeartContainer_string
pub const GOT_HEART_CONTAINER_STRING: [u8; 16] =
    [24, 14, 20, 0, 7, 14, 19, 0, 1, 0, 8, 5, 1, 17, 19, 0xFF];

// "YOU GOT THE BOOMERANG" — ardynia:src/strings.h:117 gotBoomerang_string
pub const GOT_BOOMERANG_STRING: [u8; 22] = [
    24, 14, 20, 0, 7, 14, 19, 0, 19, 8, 5, 0, 2, 14, 14, 12, 5, 17, 1, 13, 7, 0xFF,
];

// "YOU GOT THE BOMBS" — ardynia:src/strings.h:123 gotBombs_string
pub const GOT_BOMBS_STRING: [u8; 18] = [
    24, 14, 20, 0, 7, 14, 19, 0, 19, 8, 5, 0, 2, 14, 12, 2, 18, 0xFF,
];

// "YOU GOT THE MAGIC RING" — ardynia:src/strings.h:129 gotRing_string
pub const GOT_RING_STRING: [u8; 23] = [
    24, 14, 20, 0, 7, 14, 19, 0, 19, 8, 5, 0, 12, 1, 7, 9, 3, 0, 17, 9, 13, 7, 0xFF,
];

// "YOU GOT A KEY" — ardynia:src/strings.h:135 gotKey_string
pub const GOT_KEY_STRING: [u8; 14] = [24, 14, 20, 0, 7, 14, 19, 0, 1, 0, 10, 5, 24, 0xFF];

// "YOU GOT THE BOSS KEY" — ardynia:src/strings.h:141 gotBossKey_string
pub const GOT_BOSS_KEY_STRING: [u8; 21] = [
    24, 14, 20, 0, 7, 14, 19, 0, 19, 8, 5, 0, 2, 14, 18, 18, 0, 10, 5, 24, 0xFF,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_strings_are_0xff_terminated() {
        for s in [
            &NEW_GAME_STRING[..],
            &CONTINUE_STRING[..],
            &DELETE_SAVE_STRING[..],
            &SFX_ON_STRING[..],
            &SFX_OFF_STRING[..],
            &GAME_OVER_STRING[..],
            &QUIT_FROM_GAME_OVER_STRING[..],
            &EQUIP_STRING[..],
            &MAP_STRING[..],
            &CONGRATS_STRING[..],
            &GOT_SWORD_STRING[..],
            &GOT_HEART_CONTAINER_STRING[..],
            &GOT_BOOMERANG_STRING[..],
            &GOT_BOMBS_STRING[..],
            &GOT_RING_STRING[..],
            &GOT_KEY_STRING[..],
            &GOT_BOSS_KEY_STRING[..],
        ] {
            assert_eq!(*s.last().unwrap(), 0xFF);
        }
    }

    #[test]
    fn font_tiles_header_matches_glyph_size() {
        assert_eq!(FONT_TILES[0], 4);
        assert_eq!(FONT_TILES[1], 8);
    }
}
