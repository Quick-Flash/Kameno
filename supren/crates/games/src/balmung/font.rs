/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! TIC-80's built-in system font — used by `Tic80::print` (balmung.lua
//! never defines a custom font, so every `print()` call renders in
//! this one). Unlike the map/sprites/palette (which live in the
//! game's own `.tic` cart, phase 2), the font is part of the TIC-80
//! *console* itself and isn't stored in any cart's chunks — so it
//! couldn't be extracted the same way.
//!
//! **Extraction method**: ran the real `tic80` v1.1.2837 Linux binary
//! (a local install, headless under `Xvfb`) with a minimal hand-built
//! `.tic` cart (just a CODE chunk) that called `print()` for every
//! printable ASCII code point, then screenshotted the running window
//! (`import -window root`) and located each glyph's pixel bounding box
//! programmatically. Cross-checked by rendering the extracted data
//! back into a PNG and comparing visually against the original
//! screenshot — an exact match. Only codes 32-126 (95 printable ASCII)
//! were extracted; balmung.lua never prints anything outside that
//! range (verified by grepping every `print(...)` call site).
//!
//! **Two sizes**: `small_font=false` (`FONT_NORMAL`, up to 5px wide)
//! and `small_font=true` (`FONT_SMALL`, up to 3px wide), matching
//! `print`'s own `small_font` parameter — both 6px tall (needed for
//! descenders on `g,j,p,q,y,,,;`).
//!
//! **Bitmaps are left-trimmed**: bit 0 of each row is the glyph's own
//! *first* ink column, not column 0 of TIC-80's internal character
//! cell (e.g. `i` has blank padding built into its native cell that's
//! been cropped out here). `FONT_NORMAL_WIDTH`/`FONT_SMALL_WIDTH` give
//! each trimmed glyph's ink width; **proportional advance = width + 1**
//! for every non-space glyph — empirically confirmed by measuring
//! pixel gaps between consecutive characters in multiple test strings
//! (narrow `i`, wide `W`, and plain `A`/`B` all matched this rule
//! exactly). Space (`width=0`) doesn't fit that formula (0+1 would be
//! far too narrow) — its advance was measured directly instead
//! (`SPACE_ADVANCE_NORMAL`/`SPACE_ADVANCE_SMALL`).
//!
//! **`fixed=true` is never actually used** by any `print()` call in
//! balmung.lua (verified by grep) — every call site passes `false` or
//! omits the parameter (defaulting to `false`). So `fixed`-mode's own
//! constant-width advance (6 normal / 4 small, also measured directly)
//! is implemented for API completeness but never exercised by real
//! gameplay.

/// Glyph bitmap height in pixels — tall enough for descenders
/// (`g,j,p,q,y`) and the comma/semicolon tail.
use supren_no_panic::no_panic;
pub const FONT_H: usize = 6;
pub const FONT_FIRST: u8 = 32;
pub const FONT_LAST: u8 = 126;

/// balmung.lua never calls `print` with `fixed=true`, but the constant
/// TIC-80 uses for it was measured directly (a lone `A`/`B` pair at
/// `fixed=true` landed `B` 6px after `A`'s start; same for the small
/// font at 4px) — kept for completeness.
pub const FIXED_ADVANCE_NORMAL: i32 = 6;
pub const FIXED_ADVANCE_SMALL: i32 = 4;

/// Measured directly (a `"A B"` string's second glyph's start position
/// minus the first) since space's trimmed width is 0 and the
/// `width+1` rule that holds for every other glyph doesn't apply to
/// it.
pub const SPACE_ADVANCE_NORMAL: i32 = 4;
pub const SPACE_ADVANCE_SMALL: i32 = 2;

pub const FONT_NORMAL: [[u8; FONT_H]; 95] = [
    [0, 0, 0, 0, 0, 0],       // 32 ' '
    [3, 3, 3, 0, 3, 0],       // 33 '!'
    [5, 5, 0, 0, 0, 0],       // 34 '"'
    [10, 31, 10, 31, 10, 0],  // 35 '#'
    [30, 5, 14, 20, 15, 0],   // 36 '$'
    [17, 8, 4, 2, 17, 0],     // 37 '%'
    [2, 5, 22, 9, 22, 0],     // 38 '&'
    [2, 1, 0, 0, 0, 0],       // 39 '\''
    [2, 1, 1, 1, 2, 0],       // 40 '('
    [1, 2, 2, 2, 1, 0],       // 41 ')'
    [4, 21, 14, 21, 4, 0],    // 42 '*'
    [0, 2, 7, 2, 0, 0],       // 43 '+'
    [0, 0, 0, 3, 2, 1],       // 44 ','
    [0, 0, 7, 0, 0, 0],       // 45 '-'
    [0, 0, 0, 3, 3, 0],       // 46 '.'
    [16, 8, 4, 2, 1, 0],      // 47 '/'
    [14, 27, 23, 19, 14, 0],  // 48 '0'
    [6, 7, 6, 6, 15, 0],      // 49 '1'
    [15, 24, 14, 3, 31, 0],   // 50 '2'
    [31, 24, 12, 25, 14, 0],  // 51 '3'
    [12, 14, 11, 31, 8, 0],   // 52 '4'
    [31, 3, 15, 24, 15, 0],   // 53 '5'
    [14, 3, 15, 19, 14, 0],   // 54 '6'
    [31, 24, 12, 6, 3, 0],    // 55 '7'
    [14, 19, 14, 19, 14, 0],  // 56 '8'
    [14, 19, 30, 16, 14, 0],  // 57 '9'
    [3, 3, 0, 3, 3, 0],       // 58 ':'
    [3, 3, 0, 3, 2, 1],       // 59 ';'
    [4, 2, 1, 2, 4, 0],       // 60 '<'
    [0, 7, 0, 7, 0, 0],       // 61 '='
    [1, 2, 4, 2, 1, 0],       // 62 '>'
    [15, 12, 6, 0, 6, 0],     // 63 '?'
    [14, 21, 29, 1, 14, 0],   // 64 '@'
    [14, 19, 19, 31, 19, 0],  // 65 'A'
    [15, 19, 15, 19, 15, 0],  // 66 'B'
    [14, 19, 3, 19, 14, 0],   // 67 'C'
    [15, 19, 19, 19, 15, 0],  // 68 'D'
    [31, 3, 15, 3, 31, 0],    // 69 'E'
    [31, 3, 15, 3, 3, 0],     // 70 'F'
    [30, 3, 27, 19, 30, 0],   // 71 'G'
    [19, 19, 31, 19, 19, 0],  // 72 'H'
    [15, 6, 6, 6, 15, 0],     // 73 'I'
    [31, 24, 24, 27, 14, 0],  // 74 'J'
    [19, 11, 7, 11, 19, 0],   // 75 'K'
    [3, 3, 3, 3, 31, 0],      // 76 'L'
    [27, 31, 31, 21, 17, 0],  // 77 'M'
    [19, 23, 31, 27, 19, 0],  // 78 'N'
    [14, 19, 19, 19, 14, 0],  // 79 'O'
    [15, 19, 19, 15, 3, 0],   // 80 'P'
    [14, 19, 19, 19, 14, 16], // 81 'Q'
    [15, 19, 19, 15, 19, 0],  // 82 'R'
    [30, 7, 14, 28, 15, 0],   // 83 'S'
    [15, 6, 6, 6, 6, 0],      // 84 'T'
    [19, 19, 19, 19, 14, 0],  // 85 'U'
    [19, 19, 19, 14, 4, 0],   // 86 'V'
    [17, 21, 31, 31, 27, 0],  // 87 'W'
    [19, 19, 14, 19, 19, 0],  // 88 'X'
    [11, 11, 15, 6, 6, 0],    // 89 'Y'
    [31, 12, 6, 3, 31, 0],    // 90 'Z'
    [3, 1, 1, 1, 3, 0],       // 91 '['
    [1, 2, 4, 8, 16, 0],      // 92 '\\'
    [3, 2, 2, 2, 3, 0],       // 93 ']'
    [4, 10, 17, 0, 0, 0],     // 94 '^'
    [0, 0, 0, 0, 15, 0],      // 95 '_'
    [1, 2, 0, 0, 0, 0],       // 96 '`'
    [0, 30, 25, 25, 30, 0],   // 97 'a'
    [3, 15, 19, 19, 15, 0],   // 98 'b'
    [0, 30, 7, 7, 30, 0],     // 99 'c'
    [24, 30, 25, 25, 30, 0],  // 100 'd'
    [0, 14, 27, 7, 14, 0],    // 101 'e'
    [28, 6, 31, 6, 6, 0],     // 102 'f'
    [0, 14, 25, 31, 24, 14],  // 103 'g'
    [3, 15, 19, 19, 19, 0],   // 104 'h'
    [3, 0, 3, 3, 3, 0],       // 105 'i'
    [24, 0, 24, 24, 25, 14],  // 106 'j'
    [3, 19, 15, 19, 19, 0],   // 107 'k'
    [3, 3, 3, 3, 14, 0],      // 108 'l'
    [0, 11, 31, 21, 21, 0],   // 109 'm'
    [0, 15, 19, 19, 19, 0],   // 110 'n'
    [0, 14, 19, 19, 14, 0],   // 111 'o'
    [0, 15, 19, 19, 15, 3],   // 112 'p'
    [0, 30, 25, 25, 30, 24],  // 113 'q'
    [0, 15, 19, 3, 3, 0],     // 114 'r'
    [0, 30, 7, 28, 15, 0],    // 115 's'
    [6, 31, 6, 6, 28, 0],     // 116 't'
    [0, 19, 19, 19, 14, 0],   // 117 'u'
    [0, 19, 19, 14, 4, 0],    // 118 'v'
    [0, 17, 21, 31, 27, 0],   // 119 'w'
    [0, 27, 14, 14, 27, 0],   // 120 'x'
    [0, 25, 25, 30, 24, 14],  // 121 'y'
    [0, 31, 12, 6, 31, 0],    // 122 'z'
    [6, 2, 3, 2, 6, 0],       // 123 '{'
    [1, 1, 1, 1, 1, 0],       // 124 '|'
    [3, 2, 6, 2, 3, 0],       // 125 '}'
    [0, 10, 5, 0, 0, 0],      // 126 '~'
];

#[rustfmt::skip]
pub const FONT_NORMAL_WIDTH: [u8; 95] = [
    0, 2, 3, 5, 5, 5, 5, 2, 2, 2, 5, 3, 2, 3, 2, 5,
    5, 4, 5, 5, 5, 5, 5, 5, 5, 5, 2, 2, 3, 3, 3, 4,
    5, 5, 5, 5, 5, 5, 5, 5, 5, 4, 5, 5, 5, 5, 5, 5,
    5, 5, 5, 5, 4, 5, 5, 5, 5, 4, 5, 2, 5, 2, 5, 4,
    2, 5, 5, 5, 5, 5, 5, 5, 5, 2, 5, 5, 4, 5, 5, 5,
    5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 3, 1, 3, 4,
];

pub const FONT_SMALL: [[u8; FONT_H]; 95] = [
    [0, 0, 0, 0, 0, 0], // 32 ' '
    [1, 1, 1, 0, 1, 0], // 33 '!'
    [5, 5, 0, 0, 0, 0], // 34 '"'
    [5, 7, 5, 7, 5, 0], // 35 '#'
    [6, 3, 6, 3, 2, 0], // 36 '$'
    [1, 4, 2, 1, 4, 0], // 37 '%'
    [3, 3, 7, 5, 6, 0], // 38 '&'
    [1, 1, 0, 0, 0, 0], // 39 '\''
    [2, 1, 1, 1, 2, 0], // 40 '('
    [1, 2, 2, 2, 1, 0], // 41 ')'
    [0, 5, 2, 5, 0, 0], // 42 '*'
    [0, 2, 7, 2, 0, 0], // 43 '+'
    [0, 0, 0, 0, 2, 1], // 44 ','
    [0, 0, 7, 0, 0, 0], // 45 '-'
    [0, 0, 0, 0, 1, 0], // 46 '.'
    [0, 4, 2, 1, 0, 0], // 47 '/'
    [6, 5, 5, 5, 3, 0], // 48 '0'
    [2, 3, 2, 2, 7, 0], // 49 '1'
    [3, 4, 2, 1, 7, 0], // 50 '2'
    [3, 4, 2, 4, 3, 0], // 51 '3'
    [5, 5, 7, 4, 4, 0], // 52 '4'
    [7, 1, 3, 4, 3, 0], // 53 '5'
    [6, 1, 7, 5, 7, 0], // 54 '6'
    [7, 4, 2, 1, 1, 0], // 55 '7'
    [7, 5, 7, 5, 7, 0], // 56 '8'
    [7, 5, 7, 4, 4, 0], // 57 '9'
    [0, 1, 0, 1, 0, 0], // 58 ':'
    [0, 2, 0, 2, 1, 0], // 59 ';'
    [4, 2, 1, 2, 4, 0], // 60 '<'
    [0, 7, 0, 7, 0, 0], // 61 '='
    [1, 2, 4, 2, 1, 0], // 62 '>'
    [7, 4, 2, 0, 2, 0], // 63 '?'
    [6, 5, 7, 1, 6, 0], // 64 '@'
    [2, 5, 7, 5, 5, 0], // 65 'A'
    [3, 5, 3, 5, 3, 0], // 66 'B'
    [6, 1, 1, 1, 6, 0], // 67 'C'
    [3, 5, 5, 5, 3, 0], // 68 'D'
    [7, 1, 3, 1, 7, 0], // 69 'E'
    [7, 1, 3, 1, 1, 0], // 70 'F'
    [6, 1, 5, 5, 6, 0], // 71 'G'
    [5, 5, 7, 5, 5, 0], // 72 'H'
    [7, 2, 2, 2, 7, 0], // 73 'I'
    [7, 4, 4, 5, 2, 0], // 74 'J'
    [5, 5, 3, 5, 5, 0], // 75 'K'
    [1, 1, 1, 1, 7, 0], // 76 'L'
    [7, 7, 5, 5, 5, 0], // 77 'M'
    [3, 5, 5, 5, 5, 0], // 78 'N'
    [2, 5, 5, 5, 2, 0], // 79 'O'
    [3, 5, 3, 1, 1, 0], // 80 'P'
    [2, 5, 5, 7, 6, 0], // 81 'Q'
    [3, 5, 7, 3, 5, 0], // 82 'R'
    [6, 1, 2, 4, 3, 0], // 83 'S'
    [7, 2, 2, 2, 2, 0], // 84 'T'
    [5, 5, 5, 5, 6, 0], // 85 'U'
    [5, 5, 5, 5, 2, 0], // 86 'V'
    [5, 5, 5, 7, 7, 0], // 87 'W'
    [5, 5, 2, 5, 5, 0], // 88 'X'
    [5, 5, 2, 2, 2, 0], // 89 'Y'
    [7, 4, 2, 1, 7, 0], // 90 'Z'
    [3, 1, 1, 1, 3, 0], // 91 '['
    [0, 1, 2, 4, 0, 0], // 92 '\\'
    [3, 2, 2, 2, 3, 0], // 93 ']'
    [2, 5, 0, 0, 0, 0], // 94 '^'
    [0, 0, 0, 0, 7, 0], // 95 '_'
    [1, 2, 0, 0, 0, 0], // 96 '`'
    [0, 3, 6, 5, 7, 0], // 97 'a'
    [1, 3, 5, 5, 3, 0], // 98 'b'
    [0, 6, 1, 1, 6, 0], // 99 'c'
    [4, 6, 5, 5, 6, 0], // 100 'd'
    [0, 6, 5, 3, 6, 0], // 101 'e'
    [4, 2, 7, 2, 2, 0], // 102 'f'
    [0, 6, 5, 7, 4, 2], // 103 'g'
    [1, 3, 5, 5, 5, 0], // 104 'h'
    [1, 0, 1, 1, 1, 0], // 105 'i'
    [4, 0, 4, 4, 5, 2], // 106 'j'
    [1, 5, 3, 3, 5, 0], // 107 'k'
    [3, 2, 2, 2, 7, 0], // 108 'l'
    [0, 7, 7, 5, 5, 0], // 109 'm'
    [0, 3, 5, 5, 5, 0], // 110 'n'
    [0, 2, 5, 5, 2, 0], // 111 'o'
    [0, 3, 5, 5, 3, 1], // 112 'p'
    [0, 6, 5, 5, 6, 4], // 113 'q'
    [0, 5, 3, 1, 1, 0], // 114 'r'
    [0, 6, 3, 4, 3, 0], // 115 's'
    [2, 7, 2, 2, 4, 0], // 116 't'
    [0, 5, 5, 5, 6, 0], // 117 'u'
    [0, 5, 5, 5, 2, 0], // 118 'v'
    [0, 5, 5, 7, 7, 0], // 119 'w'
    [0, 5, 2, 5, 5, 0], // 120 'x'
    [0, 5, 5, 6, 4, 2], // 121 'y'
    [0, 7, 6, 1, 7, 0], // 122 'z'
    [6, 2, 3, 2, 6, 0], // 123 '{'
    [1, 1, 0, 1, 1, 0], // 124 '|'
    [3, 2, 6, 2, 3, 0], // 125 '}'
    [0, 6, 3, 0, 0, 0], // 126 '~'
];

#[rustfmt::skip]
pub const FONT_SMALL_WIDTH: [u8; 95] = [
    0, 1, 3, 3, 3, 3, 3, 1, 2, 2, 3, 3, 2, 3, 1, 3,
    3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 1, 2, 3, 3, 3, 3,
    3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
    3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 2, 3, 2, 3, 3,
    2, 3, 3, 3, 3, 3, 3, 3, 3, 1, 3, 3, 3, 3, 3, 3,
    3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 1, 3, 3,
];

/// Glyph bitmap + trimmed ink width for `code`, or `None` for
/// non-printable codes (caller should skip advancing/drawing).
#[no_panic]
pub fn glyph(code: u8, small_font: bool) -> Option<(&'static [u8; FONT_H], u8)> {
    if !(FONT_FIRST..=FONT_LAST).contains(&code) {
        return None;
    }
    let i = (code - FONT_FIRST) as usize;
    Some(if small_font {
        (&FONT_SMALL[i], FONT_SMALL_WIDTH[i])
    } else {
        (&FONT_NORMAL[i], FONT_NORMAL_WIDTH[i])
    })
}

/// How far `print`'s cursor advances after drawing `code` — see the
/// module doc for the `width+1` rule and why space/`fixed` are special
/// cases.
#[no_panic]
pub fn advance(code: u8, small_font: bool, fixed: bool) -> i32 {
    if fixed {
        return if small_font {
            FIXED_ADVANCE_SMALL
        } else {
            FIXED_ADVANCE_NORMAL
        };
    }
    if code == b' ' {
        return if small_font {
            SPACE_ADVANCE_SMALL
        } else {
            SPACE_ADVANCE_NORMAL
        };
    }
    match glyph(code, small_font) {
        Some((_, width)) => width as i32 + 1,
        None => {
            if small_font {
                SPACE_ADVANCE_SMALL
            } else {
                SPACE_ADVANCE_NORMAL
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyph_a_matches_extracted_bitmap() {
        let (rows, width) = glyph(b'A', false).unwrap();
        assert_eq!(width, 5);
        assert_eq!(*rows, [14, 19, 19, 31, 19, 0]);
    }

    #[test]
    fn space_has_zero_width_but_nonzero_advance() {
        let (_, width) = glyph(b' ', false).unwrap();
        assert_eq!(width, 0);
        assert_eq!(advance(b' ', false, false), SPACE_ADVANCE_NORMAL);
        assert_eq!(advance(b' ', true, false), SPACE_ADVANCE_SMALL);
    }

    #[test]
    fn advance_matches_measured_width_plus_one() {
        // Directly measured against the real tic80 binary: 'A'/'W' both
        // advance 6 (their trimmed ink width 5, +1), 'i' advances 3
        // (trimmed width 2, +1).
        assert_eq!(advance(b'A', false, false), 6);
        assert_eq!(advance(b'W', false, false), 6);
        assert_eq!(advance(b'i', false, false), 3);
    }

    #[test]
    fn out_of_range_code_has_no_glyph() {
        assert!(glyph(0, false).is_none());
        assert!(glyph(200, false).is_none());
    }

    #[test]
    fn every_printable_glyph_width_is_within_cell_bounds() {
        for code in FONT_FIRST..=FONT_LAST {
            let (_, w) = glyph(code, false).unwrap();
            assert!(w <= 5, "code {code} normal width {w} exceeds 5");
            let (_, ws) = glyph(code, true).unwrap();
            assert!(ws <= 3, "code {code} small width {ws} exceeds 3");
        }
    }
}
