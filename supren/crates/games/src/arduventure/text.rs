/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Text system — dictionary lookup, sentence expansion, text box rendering.
//!
//! The original Arduventure stores text as a two-level dictionary:
//! - **LIBRARY**: flat length-prefixed words (glyph index sequences)
//! - **SENTENCES**: flat length-prefixed templates referencing word indices
//!
//! `fillWithSentence()` expands a sentence template into `textBox[]`,
//! replacing word indices with their glyph data. The sentinel `NEWLINE`
//! (254) is stored directly as a line-break marker.
//!
//! `drawTextBox()` renders `textBox[]` to the framebuffer using the 5×8
//! font, with optional rolling-text animation and B-button skip.

use super::TEXT_BOX_SIZE;
use super::data;
use super::draw::Framebuffer;
use supren_no_panic::no_panic;

/// Find the byte offset of word/sentence `index` in a length-prefixed array.
///
/// Each entry is: `[length, byte0, byte1, ...]`. Skips `index` entries to
/// find the start of the desired one.
#[no_panic]
fn find_begin(index: u8, data_array: &[u8]) -> usize {
    let mut i: usize = 0;
    let mut remaining = index;
    while remaining > 0 {
        let len = data_array.get(i).copied().unwrap_or(0) as usize;
        i += len + 1;
        remaining -= 1;
    }
    i
}

/// `LIBRARY[index]`, or 0 past its end.
#[no_panic]
fn library_byte(index: usize) -> u8 {
    data::LIBRARY.get(index).copied().unwrap_or(0)
}

/// Copy a word from LIBRARY into `text_box` starting at `start_point`.
///
/// If `start_point` is 0, the word length is stored in `text_box[0]` and
/// characters start at `text_box[1]`. Otherwise characters are placed
/// starting at `text_box[start_point]`. Returns the word's length in
/// characters, so callers building a line out of several words/numbers can
/// chain positions (`pos += fill_with_word(...)`) instead of hand-deriving
/// magic offsets — see `ArduventureGame::draw_player_stats`.
#[no_panic]
pub fn fill_with_word(text_box: &mut [u8; TEXT_BOX_SIZE], start_point: u8, word_index: u8) -> u8 {
    let start_word = find_begin(word_index, &data::LIBRARY);
    let size_word = library_byte(start_word) as usize;
    let dest_start = if start_point == 0 {
        1
    } else {
        start_point as usize
    };
    for i in 0..size_word {
        let dst = dest_start + i;
        if dst < TEXT_BOX_SIZE {
            text_box[dst] = library_byte(start_word + 1 + i);
        }
    }
    if start_point == 0 {
        text_box[0] = size_word as u8;
    }
    size_word as u8
}

/// Convert an integer to character glyphs and store in `text_box`.
///
/// Uses font glyphs 27–36 for digits '0'–'9'. The original does
/// `digit_char - 21` where digit_char is ASCII ('0'=48), giving 48-21=27.
/// Returns the number of characters written — see `fill_with_word`.
#[no_panic]
pub fn fill_with_number(text_box: &mut [u8; TEXT_BOX_SIZE], start_point: u8, number: i16) -> u8 {
    let dest_start = if start_point == 0 {
        1
    } else {
        start_point as usize
    };

    // Convert to decimal string manually (no_std compatible)
    let mut buf = [0u8; 6];
    let mut n = number;
    let negative = n < 0;
    if negative {
        n = -n;
    }
    let mut len = 0usize;

    if n == 0 {
        buf[0] = 27; // glyph for '0'
        len = 1;
    } else {
        // Fill buffer in reverse
        let mut tmp = [0u8; 6];
        let mut tmp_len = 0;
        while n > 0 {
            tmp[tmp_len] = 27 + (n % 10) as u8; // '0' glyph = 27
            n /= 10;
            tmp_len += 1;
        }
        if negative {
            buf[0] = 55; // '-' glyph
            len = 1;
        }
        for i in (0..tmp_len).rev() {
            buf[len] = tmp[i];
            len += 1;
        }
    }

    for (i, &b) in buf[..len].iter().enumerate() {
        let dst = dest_start + i;
        if dst < TEXT_BOX_SIZE {
            text_box[dst] = b;
        }
    }
    if start_point == 0 {
        text_box[0] = len as u8;
    }
    len as u8
}

/// Copy the player name into `text_box` at `start_point`.
///
/// `name` layout: `[length, char0, char1, char2, char3, char4]`.
/// Copies `name[0]` characters starting from `name[1]`.
#[no_panic]
pub fn fill_with_name(text_box: &mut [u8; TEXT_BOX_SIZE], start_point: u8, name: &[u8; 6]) {
    let name_len = name[0] as usize;
    let dest_start = if start_point == 0 {
        1
    } else {
        start_point as usize
    };
    for i in 0..name_len {
        let dst = dest_start + i;
        if dst < TEXT_BOX_SIZE && i + 1 < 6 {
            text_box[dst] = name[i + 1];
        }
    }
    if start_point == 0 {
        text_box[0] = name_len as u8;
    }
}

/// Expand a sentence template from SENTENCES into `text_box`.
///
/// Each sentence is a sequence of word indices. The sentinel `NEWLINE` (254)
/// inserts a line break directly. All other values are looked up in LIBRARY
/// and their character glyphs are appended.
///
/// Returns the new `prev_sentence` value for rolling-text tracking.
#[no_panic]
pub fn fill_with_sentence(
    text_box: &mut [u8; TEXT_BOX_SIZE],
    sentence_index: u8,
    roll: bool,
    text_roll_amount: &mut u8,
    prev_sentence: &mut u8,
) {
    if roll && *prev_sentence != sentence_index {
        *text_roll_amount = 0;
    }
    *prev_sentence = sentence_index;

    let start_sentence = find_begin(sentence_index, &data::SENTENCES);
    let size_sentence = data::SENTENCES.get(start_sentence).copied().unwrap_or(0) as usize;
    let mut total_chars: usize = 0;

    for i in 0..size_sentence {
        let raw = data::SENTENCES
            .get(start_sentence + 1 + i)
            .copied()
            .unwrap_or(0);
        if raw == data::NEWLINE {
            // 255 → line break sentinel
            if 1 + total_chars < TEXT_BOX_SIZE {
                text_box[1 + total_chars] = data::NEWLINE;
            }
            total_chars += 1;
        } else {
            // Map Phase 1 remapped constants (250-254) back to original
            // word indices, or pass through unchanged (0-249).
            let word_of_library = match raw {
                data::FIVESPACE => 134,     // 250 → word 134
                data::FOURSPACE => 230,     // 251 → word 230
                data::TRIPLESPACE => 160,   // 252 → word 160
                data::DOUBLESPACE => 162,   // 253 → word 162
                data::DOUBLENEWLINE => 161, // 254 → word 161
                other => other,
            };
            let start_word = find_begin(word_of_library, &data::LIBRARY);
            let size_word = library_byte(start_word) as usize;
            for k in 0..size_word {
                if 1 + total_chars < TEXT_BOX_SIZE {
                    text_box[1 + total_chars] = library_byte(start_word + 1 + k);
                }
                total_chars += 1;
            }
        }
    }
    text_box[0] = total_chars as u8;
}

/// Render `text_box` contents to the framebuffer at position `(x, y)`.
///
/// - `color`: `true` = white (self-masked), `false` = black (erase)
/// - If `roll_text` is true, only shows `text_roll_amount` characters with
///   incremental reveal. B-button press either completes the text or sets
///   `text_reset` to true (signaling the text has been fully shown).
///
/// Parameters for [`draw_text_box`].
pub struct DrawTextBoxParams {
    pub x: u8,
    pub y: u8,
    pub color: bool,
    pub roll_text: bool,
    pub text_roll_amount: u8,
    pub b_just_pressed: bool,
}

/// Result from [`draw_text_box`].
pub struct DrawTextBoxResult {
    pub text_roll_amount: u8,
    pub text_reset: bool,
    pub roll_text: bool,
}

/// Shared glyph-drawing loop: renders up to `limit` characters of
/// `text_box` (1-indexed past the length byte, matching `text_box[0]`'s
/// role as the sentence length). Used by both `draw_text_box` (which
/// computes `limit` itself, possibly advancing roll state first) and
/// `draw_text_box_at` (which takes an already-known roll amount and does
/// no state mutation at all — see its doc comment for why that matters).
#[no_panic]
fn draw_chars(
    fb: &mut Framebuffer,
    text_box: &[u8; TEXT_BOX_SIZE],
    x: u8,
    y: u8,
    color: bool,
    limit: usize,
) {
    let mut x_offset: u8 = 0;
    let mut y_offset: u8 = 0;

    for &ch in text_box.iter().take(limit).skip(1) {
        if ch == data::NEWLINE {
            y_offset += 6;
            x_offset = 0;
        } else {
            let draw_x = x as i16 + x_offset as i16;
            let draw_y = y as i16 + y_offset as i16;
            fb.draw_font_glyph(draw_x, draw_y, &data::FONT, ch, color);
            x_offset += 6;
        }
    }
}

/// Render `text_box` contents to the framebuffer.
#[no_panic]
pub fn draw_text_box(
    fb: &mut Framebuffer,
    text_box: &[u8; TEXT_BOX_SIZE],
    params: &DrawTextBoxParams,
) -> DrawTextBoxResult {
    let mut roll_amount = params.text_roll_amount;
    let mut text_reset = true;
    let roll = params.roll_text;

    if roll {
        text_reset = false;
        if params.b_just_pressed {
            if roll_amount < text_box[0] {
                roll_amount = text_box[0];
            } else {
                text_reset = true;
            }
        } else if roll_amount < text_box[0] {
            roll_amount += 1;
        }
    }

    let limit = if roll {
        roll_amount as usize + 1
    } else {
        text_box[0] as usize + 1
    };

    draw_chars(fb, text_box, params.x, params.y, params.color, limit);

    DrawTextBoxResult {
        text_roll_amount: roll_amount,
        text_reset,
        roll_text: roll,
    }
}

/// State-only counterpart to `draw_text_box`'s rolling logic: advances the
/// roll counter and computes `text_reset`, without touching the
/// framebuffer. First press (while still rolling) skips to the end;
/// second press (once fully revealed) signals the caller may close the
/// box. Pairs with `draw_text_box_at`.
///
/// Exists so callers whose `draw()` can be render-gated (see
/// `ArduventureGame::visual_dirty_key`) can advance this exactly once per
/// real tick from their *update* path, instead of from draw() — draw()
/// mutating this was safe only when it ran unconditionally every tick;
/// under gating it can run zero or more times for a given tick, which
/// used to desync the reveal and silently break the "press B to close"
/// check (see the caller in `ArduventureGame::state_game_playing`).
#[no_panic]
pub fn advance_text_roll(
    text_box: &[u8; TEXT_BOX_SIZE],
    roll_amount: u8,
    b_just_pressed: bool,
) -> (u8, bool) {
    let mut roll_amount = roll_amount;
    let mut text_reset = false;
    if b_just_pressed {
        if roll_amount < text_box[0] {
            roll_amount = text_box[0];
        } else {
            text_reset = true;
        }
    } else if roll_amount < text_box[0] {
        roll_amount += 1;
    }
    (roll_amount, text_reset)
}

/// Pure render of an already-computed roll amount (see `advance_text_roll`)
/// — draws up to `roll_amount` characters without advancing anything, so
/// it's safe to call any number of times per tick under render gating.
#[no_panic]
pub fn draw_text_box_at(
    fb: &mut Framebuffer,
    text_box: &[u8; TEXT_BOX_SIZE],
    x: u8,
    y: u8,
    color: bool,
    roll_amount: u8,
) {
    draw_chars(fb, text_box, x, y, color, roll_amount as usize + 1);
}

/// Draw a filled rectangle using the 5×8 "full block" font glyph (index 56).
/// Matches the original `drawRectangle()` which tiles glyph 56 across the area.
#[no_panic]
pub fn draw_rectangle(
    fb: &mut Framebuffer,
    start_x: u8,
    start_y: u8,
    end_x: u8,
    end_y: u8,
    color: bool,
) {
    let mut rx = start_x;
    let mut ry = start_y;
    while ry < end_y {
        fb.draw_font_glyph(rx as i16, ry as i16, &data::FONT, 56, color);
        rx += 5;
        if rx > end_x.saturating_sub(5) {
            ry += 8;
            rx = start_x;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_find_begin_first() {
        // First entry starts at offset 0
        assert_eq!(find_begin(0, &data::LIBRARY), 0);
    }

    #[test]
    fn test_find_begin_second() {
        // First LIBRARY entry: [1, 0] (length=1, space)
        // Second entry starts at offset 2
        assert_eq!(find_begin(1, &data::LIBRARY), 2);
    }

    #[test]
    fn test_find_begin_sentence_0() {
        assert_eq!(find_begin(0, &data::SENTENCES), 0);
    }

    #[test]
    fn test_fill_with_word_0() {
        let mut tb = [0u8; TEXT_BOX_SIZE];
        fill_with_word(&mut tb, 0, 0);
        // Word 0 is [1, 0] → length 1, character SPACE(0)
        assert_eq!(tb[0], 1); // length
        assert_eq!(tb[1], 0); // SPACE glyph
    }

    #[test]
    fn test_fill_with_word_continue() {
        let mut tb = [0u8; TEXT_BOX_SIZE];
        fill_with_word(&mut tb, 0, 1);
        // Word 1 is "CONTINUE" = [8, 3, 15, 14, 20, 9, 14, 21, 5]
        assert_eq!(tb[0], 8); // length
        assert_eq!(tb[1], 3); // C
        assert_eq!(tb[2], 15); // O
    }

    #[test]
    fn test_fill_with_word_at_offset() {
        let mut tb = [0u8; TEXT_BOX_SIZE];
        fill_with_word(&mut tb, 5, 1);
        // Should not modify tb[0]
        assert_eq!(tb[0], 0);
        assert_eq!(tb[5], 3); // C at offset 5
    }

    #[test]
    fn test_fill_with_number_zero() {
        let mut tb = [0u8; TEXT_BOX_SIZE];
        fill_with_number(&mut tb, 0, 0);
        assert_eq!(tb[0], 1); // length
        assert_eq!(tb[1], 27); // glyph for '0'
    }

    #[test]
    fn test_fill_with_number_42() {
        let mut tb = [0u8; TEXT_BOX_SIZE];
        fill_with_number(&mut tb, 0, 42);
        assert_eq!(tb[0], 2); // 2 digits
        assert_eq!(tb[1], 31); // glyph for '4' (27+4)
        assert_eq!(tb[2], 29); // glyph for '2' (27+2)
    }

    #[test]
    fn test_fill_with_number_at_offset() {
        let mut tb = [0u8; TEXT_BOX_SIZE];
        fill_with_number(&mut tb, 10, 5);
        assert_eq!(tb[0], 0); // unchanged
        assert_eq!(tb[10], 32); // glyph for '5' (27+5)
    }

    #[test]
    fn test_fill_with_sentence_0() {
        let mut tb = [0u8; TEXT_BOX_SIZE];
        let mut roll_amount = 0u8;
        let mut prev = 255u8;
        fill_with_sentence(&mut tb, 0, false, &mut roll_amount, &mut prev);
        // Sentence 0 should produce non-empty text
        assert!(tb[0] > 0, "sentence 0 should have characters");
        assert_eq!(prev, 0);
    }

    #[test]
    fn test_fill_with_sentence_roll_resets() {
        let mut tb = [0u8; TEXT_BOX_SIZE];
        let mut roll_amount = 50u8;
        let mut prev = 255u8;
        fill_with_sentence(&mut tb, 5, true, &mut roll_amount, &mut prev);
        // When rolling with new sentence, roll_amount should reset to 0
        assert_eq!(roll_amount, 0);
    }

    #[test]
    fn test_draw_text_box_no_panic() {
        let mut fb = Framebuffer::new();
        let mut tb = [0u8; TEXT_BOX_SIZE];
        let mut roll_amount = 0u8;
        let mut prev = 255u8;
        fill_with_sentence(&mut tb, 0, false, &mut roll_amount, &mut prev);
        let _ = draw_text_box(
            &mut fb,
            &tb,
            &DrawTextBoxParams {
                x: 10,
                y: 10,
                color: true,
                roll_text: false,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
    }

    #[test]
    fn test_draw_text_box_rolling() {
        let mut fb = Framebuffer::new();
        let mut tb = [0u8; TEXT_BOX_SIZE];
        let mut roll_amount = 0u8;
        let mut prev = 255u8;
        fill_with_sentence(&mut tb, 2, false, &mut roll_amount, &mut prev);
        let total = tb[0];

        // Roll through one character at a time
        let r = draw_text_box(
            &mut fb,
            &tb,
            &DrawTextBoxParams {
                x: 0,
                y: 0,
                color: true,
                roll_text: true,
                text_roll_amount: 0,
                b_just_pressed: false,
            },
        );
        assert_eq!(r.text_roll_amount, 1);
        assert!(!r.text_reset);

        // B-press with roll < total → jump to end
        let r2 = draw_text_box(
            &mut fb,
            &tb,
            &DrawTextBoxParams {
                x: 0,
                y: 0,
                color: true,
                roll_text: true,
                text_roll_amount: 1,
                b_just_pressed: true,
            },
        );
        assert_eq!(r2.text_roll_amount, total);
        assert!(!r2.text_reset);

        // B-press with roll == total → text_reset
        let r3 = draw_text_box(
            &mut fb,
            &tb,
            &DrawTextBoxParams {
                x: 0,
                y: 0,
                color: true,
                roll_text: true,
                text_roll_amount: total,
                b_just_pressed: true,
            },
        );
        assert!(r3.text_reset);
    }

    #[test]
    fn test_draw_rectangle_no_panic() {
        let mut fb = Framebuffer::new();
        draw_rectangle(&mut fb, 0, 48, 130, 64, false);
        draw_rectangle(&mut fb, 0, 0, 130, 8, true);
    }

    #[test]
    fn test_fill_with_name() {
        let mut tb = [0u8; TEXT_BOX_SIZE];
        let name = [3u8, 8, 5, 18, 15, 0]; // "HERO" (H=8, E=5, R=18, O=15), length=3?
        // Actually name[0] = length, name[1..] = characters
        // With name = [3, 8, 5, 18, 15, 0], length=3, chars are H, E, R
        fill_with_name(&mut tb, 10, &name);
        assert_eq!(tb[10], 8); // H
        assert_eq!(tb[11], 5); // E
        assert_eq!(tb[12], 18); // R
    }
}
