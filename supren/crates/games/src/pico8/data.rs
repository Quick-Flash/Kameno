/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! PICO-8 *system* data — the fixed built-in font every cart's `print()`
//! uses, and the standard/secondary 16-color palettes. Not any one game's
//! own cart assets (sprite sheet, tilemap, save format) — those stay in
//! each game's own `data.rs`.

// ── Raw binary data (embedded at compile time) ─────────────────────────

/// PICO-8's built-in font bitmap — 128×85 pixels, 1-bit packed (MSB =
/// leftmost pixel). 16 characters per row, each 8×8 px. Indexed by ASCII
/// value. This is the fixed *system* font every cart's `print()` uses —
/// not any one game's own asset — extracted from the ccleste source
/// assets (font.bmp) since that's where this port first needed it.
use supren_no_panic::no_panic;
pub static FONT_DATA: &[u8; 1360] = include_bytes!("data/font.bin");

pub const FONT_W: usize = 128;
pub const FONT_H: usize = 85;
pub const FONT_ROW_BYTES: usize = FONT_W / 8; // 16

// ── PICO-8 palette (RGB444) ────────────────────────────────────────────

/// PICO-8 16-color palette in RGB444 format. Index matches PICO-8 color
/// number. Computed from the canonical PICO-8 palette RGB888 values.
///
/// ```text
///  0: #000000  black        8: #FF004D  red
///  1: #1D2B53  dark_blue    9: #FFA300  orange
///  2: #7E2553  dark_purple 10: #FFEC27  yellow
///  3: #008751  dark_green  11: #00E436  green
///  4: #AB5236  brown       12: #29ADFF  blue
///  5: #5F574F  dark_grey   13: #83769C  lavender
///  6: #C2C3C7  light_grey  14: #FF77A8  pink
///  7: #FFF1E8  white       15: #FFCCAA  peach
/// ```
pub const PALETTE_RGB444: supren_render::Palette16 = supren_render::Palette16::new([
    0x000, // 0  black       (0, 0, 0)
    0x125, // 1  dark_blue   (29, 43, 83)
    0x725, // 2  dark_purple (126, 37, 83)
    0x085, // 3  dark_green  (0, 135, 81)
    0xa53, // 4  brown       (171, 82, 54)
    0x554, // 5  dark_grey   (95, 87, 79)
    0xccc, // 6  light_grey  (194, 195, 199)
    0xffe, // 7  white       (255, 241, 232)
    0xf04, // 8  red         (255, 0, 77)
    0xfa0, // 9  orange      (255, 163, 0)
    0xfe2, // 10 yellow      (255, 236, 39)
    0x0e3, // 11 green       (0, 228, 54)
    0x2af, // 12 blue        (41, 173, 255)
    0x879, // 13 lavender    (131, 118, 156)
    0xf7a, // 14 pink        (255, 119, 168)
    0xfca, // 15 peach       (255, 204, 170)
]);

/// PICO-8's built-in *secondary/hidden* palette (system palette indices
/// 128-143, accessed via `pal(c0, c1+128, 1)` — the *screen*-palette
/// remap mode, which applies to the whole already-drawn frame rather
/// than remapping at draw time). Used by games for whole-screen dimming
/// effects (e.g. PicoZelda's dungeon `darken()`) without needing 16
/// separate `poke()` calls. Not simple uniform darkening — PICO-8's
/// actual secondary palette is a hand-designed alternate 16-color set,
/// so some entries shift hue as well as brightness. Cross-checked
/// against two independently-sourced references (lospec.com's
/// "PICO-8 Secret Palette" and a Wikimedia Commons palette chart) that
/// agree on all 16 values, since this isn't derivable or documented in
/// PICO-8's own official manual.
pub const PALETTE_RGB444_DARK: supren_render::Palette16 = supren_render::Palette16::new([
    0x211, // 0  (41, 24, 20)    darker black/brown
    0x113, // 1  (17, 29, 53)    darker dark_blue
    0x423, // 2  (66, 33, 54)    darker dark_purple
    0x155, // 3  (18, 83, 89)    darker dark_green (teal-shifted)
    0x722, // 4  (116, 47, 41)   darker brown
    0x433, // 5  (73, 51, 59)    darker dark_grey
    0xa87, // 6  (162, 136, 121) darker light_grey
    0xfe7, // 7  (243, 239, 125) darker white (yellow-shifted)
    0xb15, // 8  (190, 18, 80)   darker red
    0xf62, // 9  (255, 108, 36)  darker orange
    0xae2, // 10 (168, 231, 46)  darker yellow (green-shifted)
    0x0b4, // 11 (0, 181, 67)    darker green
    0x05b, // 12 (6, 90, 181)    darker blue
    0x746, // 13 (117, 70, 101)  darker lavender
    0xf65, // 14 (255, 110, 89)  darker pink
    0xf98, // 15 (255, 157, 129) darker peach
]);

// ── Pixel accessor ─────────────────────────────────────────────────────

/// Read a single pixel from the font bitmap. Returns `true` if the pixel
/// is foreground (should be drawn). `x` must be in 0..128, `y` in 0..85.
#[inline]
#[no_panic]
pub fn font_pixel(x: usize, y: usize) -> bool {
    let byte = FONT_DATA[y * FONT_ROW_BYTES + x / 8];
    (byte >> (7 - (x & 7))) & 1 != 0
}

/// Read one glyph row as a destination bit mask. Bit `x` represents glyph
/// column `x`, matching `font_pixel` without repeating eight bit tests.
#[inline]
#[no_panic]
pub fn font_row(ch: u8, row: usize) -> u8 {
    let font_y = (ch / 16) as usize * 8 + row;
    if font_y >= FONT_H {
        return 0;
    }
    let byte = FONT_DATA[font_y * FONT_ROW_BYTES + (ch as usize % 16)];
    byte.reverse_bits()
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_data_size() {
        assert_eq!(FONT_DATA.len(), 1360);
    }

    #[test]
    fn palette_rgb444_black_and_white() {
        assert_eq!(PALETTE_RGB444.get(0), 0x000); // black
        // White should have high bits set
        assert!(PALETTE_RGB444.get(7) > 0xF00);
    }
}
