/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `print` and P8SCII, the control codes in PICO-8's text: colors, cursor
//! moves, big and outlined letters, letters drawn inside the string, and
//! the cart's own font. Sound (`\a`) and pauses are skipped.

use crate::machine::{FONT, Machine};

/// The cart's font: eight bytes a character, the first 128 its attributes.
const CUSTOM_FONT: u32 = 0x5600;
/// Attributes every `print` starts with.
const DEFAULTS: u32 = 0x5f58;

/// Eight rows, the low bit on the left.
type Glyph = [u8; 8];

struct Outline {
    color: u8,
    /// Which of the eight neighbors, in reading order from the low bit.
    neighbors: u8,
    interior: bool,
}

struct Style {
    color: u8,
    background: u8,
    solid: bool,
    invert: bool,
    border: bool,
    wide: bool,
    tall: bool,
    stripey: bool,
    underline: bool,
    custom: bool,
    width: i32,
    /// Of characters 128 and up.
    width_high: i32,
    height: i32,
    tab: i32,
    outline: Option<Outline>,
}

/// Where `print` left off, in world coordinates.
pub struct Printed {
    /// The right edge of the text.
    pub right: i32,
    /// Where the next `print` without a position goes.
    pub cursor: (i32, i32),
}

/// A parameter digit: hexadecimal that goes on after `f`.
fn digit(c: u8) -> i32 {
    match c {
        b'0'..=b'9' => i32::from(c - b'0'),
        b'a'..=b'z' => i32::from(c - b'a') + 10,
        _ => 0,
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn next(&mut self) -> Option<u8> {
        let (&first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(first)
    }

    fn parameter(&mut self) -> i32 {
        self.next().map_or(0, digit)
    }

    /// `count` hexadecimal digits.
    fn hex(&mut self, count: usize) -> u32 {
        (0..count).fold(0, |value, _| value << 4 | (self.parameter() as u32 & 15))
    }

    fn take(&mut self, count: usize) -> &'a [u8] {
        let (taken, rest) = self.0.split_at(count.min(self.0.len()));
        self.0 = rest;
        taken
    }
}

impl Machine {
    fn default_style(&self, color: u8) -> Style {
        let nibbles = |offset| {
            let byte = self.peek(DEFAULTS + offset);
            (i32::from(byte & 15), i32::from(byte >> 4))
        };
        let flags = self.peek(DEFAULTS);
        let flag = |bit: u8| flags & 1 != 0 && flags & bit != 0;
        let or = |value: i32, default: i32| if value != 0 { value } else { default };
        let (width, height) = nibbles(1);
        let (width_high, tab) = nibbles(2);
        let mut style = Style {
            color,
            background: 0,
            solid: flag(0x10),
            invert: flag(0x20),
            border: flags & 1 == 0 || flag(2),
            wide: flag(4),
            tall: flag(8),
            stripey: flag(0x40),
            underline: false,
            custom: false,
            width: or(width, 4),
            width_high: or(width_high, 8),
            height: or(height, 6),
            tab: or(tab * 4, 16),
            outline: None,
        };
        if flag(0x80) {
            self.use_custom_font(&mut style);
        }
        style
    }

    fn use_custom_font(&self, style: &mut Style) {
        style.custom = true;
        style.width = i32::from(self.peek(CUSTOM_FONT));
        style.width_high = i32::from(self.peek(CUSTOM_FONT + 1));
        style.height = i32::from(self.peek(CUSTOM_FONT + 2));
    }

    /// A character's rows, its width, and how far to move it.
    fn glyph(&self, c: u8, style: &Style) -> (Glyph, i32, (i32, i32)) {
        let mut width = if c >= 128 { style.width_high } else { style.width };
        if !style.custom {
            let start = usize::from(c / 16) * 128 + usize::from(c % 16);
            let row = |row: usize| if row < 5 { FONT.get(start + row * 16).copied().unwrap_or(0).reverse_bits() } else { 0 };
            return (core::array::from_fn(row), width, (0, 0));
        }
        let mut shift = (i32::from(self.peek(CUSTOM_FONT + 3) as i8), i32::from(self.peek(CUSTOM_FONT + 4) as i8));
        if self.peek(CUSTOM_FONT + 5) & 1 != 0 && c >= 16 {
            let pair = self.peek(CUSTOM_FONT + 8 + u32::from(c - 16) / 2);
            let adjust = if c & 1 == 0 { pair & 15 } else { pair >> 4 };
            width += [0, 1, 2, 3, -4, -3, -2, -1][usize::from(adjust & 7)];
            shift.1 -= i32::from(adjust >> 3);
        }
        let rows = core::array::from_fn(|row| self.peek(CUSTOM_FONT + u32::from(c) * 8 + row as u32));
        (rows, width, shift)
    }

    /// Draw one character with its cell's top left at a world position;
    /// `width` and `height` are the cell's, before scaling.
    fn draw_glyph(&mut self, glyph: &Glyph, (x, y): (i32, i32), (width, height): (i32, i32), style: &Style) {
        let (cx, cy) = self.camera();
        let (x, y) = (x - cx, y - cy);
        let (sx, sy) = (1 + i32::from(style.wide), 1 + i32::from(style.tall));
        let lit = |column: i32, row: i32| {
            (0..8 * sx).contains(&column) && (0..8 * sy).contains(&row) && glyph[(row / sy) as usize] >> (column / sx) & 1 != 0
        };
        let color = self.draw_color(style.color);
        if let Some(outline) = &style.outline {
            let around = self.draw_color(outline.color);
            for row in 0..8 * sy {
                for column in (0..8 * sx).filter(|&column| lit(column, row)) {
                    // The eight neighbors in reading order, the middle left out.
                    for bit in (0..8).filter(|bit| outline.neighbors >> bit & 1 != 0) {
                        let cell = bit + i32::from(bit >= 4);
                        self.plot(x + column + cell % 3 - 1, y + row + cell / 3 - 1, around);
                    }
                }
            }
            if !outline.interior {
                return;
            }
        }
        let skipped = |column: i32, row: i32| {
            style.stripey && (style.wide && column & 1 != 0 || style.tall && row & 1 != 0)
        };
        let filled = style.solid || style.invert;
        if !filled && !style.wide && !style.tall && !style.underline {
            // Plain text: only the lit pixels.
            for (row, &bits) in (0..).zip(glyph) {
                let mut bits = bits;
                while bits != 0 {
                    self.plot(x + bits.trailing_zeros() as i32, y + row, color);
                    bits &= bits - 1;
                }
            }
            return;
        }
        let background = self.draw_color(style.background);
        // A filled cell has its padding at the left and top.
        let from = if filled && style.border { -1 } else { 0 };
        let (columns, rows) = if filled { (width * sx + from, height * sy + from) } else { (8 * sx, 8 * sy) };
        for row in from..rows {
            for column in from..columns {
                if lit(column, row) != style.invert {
                    if !skipped(column, row) {
                        self.plot(x + column, y + row, color);
                    }
                } else if style.solid {
                    self.plot(x + column, y + row, background);
                }
            }
        }
        if style.underline {
            for column in -1..width * sx - 1 {
                self.plot(x + column, y + height * sy - 1, color);
            }
        }
    }

    /// Draw text at a world position.
    pub fn print(&mut self, text: &[u8], x: i32, y: i32, color: u8) -> Printed {
        let mut style = self.default_style(color);
        let mut home = (x, y);
        let (mut px, mut py) = (x, y);
        let mut right = x;
        let mut line_height = 0;
        let mut wrap = None;
        let mut repeat = 1;
        // Of the last character, to decorate.
        let mut last = (x, y);
        let mut text = Reader(text);
        while let Some(c) = text.next() {
            let (glyph, width, height, shift) = match c {
                0 => return Printed { right, cursor: (px, py) },
                1 => {
                    repeat = text.parameter();
                    continue;
                }
                2 => {
                    style.background = text.parameter() as u8;
                    style.solid = true;
                    continue;
                }
                3 => {
                    px += text.parameter() - 16;
                    continue;
                }
                4 => {
                    py += text.parameter() - 16;
                    continue;
                }
                5 => {
                    px += text.parameter() - 16;
                    py += text.parameter() - 16;
                    continue;
                }
                6 => {
                    let Some(command) = text.next() else { break };
                    let (command, on) = if command == b'-' { (text.next().unwrap_or(0), false) } else { (command, true) };
                    match command {
                        b'w' => style.wide = on,
                        b't' => style.tall = on,
                        b'=' => style.stripey = on,
                        b'p' => (style.wide, style.tall, style.stripey) = (on, on, on),
                        b'i' => style.invert = on,
                        b'b' => style.border = on,
                        b'#' => style.solid = on,
                        b'u' => style.underline = on,
                        b'c' => {
                            self.cls(text.parameter() as u8);
                            (px, py) = self.camera();
                            home = (px, py);
                        }
                        b'd' => _ = text.parameter(),
                        b'g' => (px, py) = home,
                        b'h' => home = (px, py),
                        b'j' => {
                            let (cx, cy) = self.camera();
                            px = cx + text.parameter() * 4;
                            py = cy + text.parameter() * 4;
                        }
                        b'r' => wrap = Some(self.camera().0 + text.parameter() * 4),
                        b's' => style.tab = text.parameter(),
                        b'x' => {
                            style.width = text.parameter();
                            style.width_high = style.width + 4;
                        }
                        b'y' => style.height = text.parameter(),
                        b'o' => {
                            let color = text.next().unwrap_or(0);
                            let neighbors = text.hex(2) as u8;
                            style.outline = on.then(|| Outline {
                                color: if matches!(color, b'$' | b'!') { style.color } else { digit(color) as u8 },
                                neighbors,
                                interior: color != b'!',
                            });
                        }
                        b'@' | b'!' => {
                            let address = text.hex(4);
                            let count = if command == b'@' { text.hex(4) as usize } else { usize::MAX };
                            for (i, &value) in text.take(count).iter().enumerate() {
                                self.poke(address.wrapping_add(i as u32), value);
                            }
                        }
                        b'.' | b',' | b':' | b';' => {
                            let mut glyph = [0; 8];
                            if matches!(command, b'.' | b',') {
                                let rows = text.take(8);
                                glyph[..rows.len()].copy_from_slice(rows);
                            } else {
                                glyph.fill_with(|| text.hex(2) as u8);
                            }
                            let border = style.border;
                            style.border &= matches!(command, b',' | b';');
                            self.draw_glyph(&glyph, (px, py), (8, 8), &style);
                            style.border = border;
                            last = (px, py);
                            px += 8 << i32::from(style.wide);
                            right = right.max(px);
                            line_height = line_height.max(8 << i32::from(style.tall));
                        }
                        _ => {}
                    }
                    continue;
                }
                7 => {
                    // The notes end at the first character that is not one.
                    while matches!(text.0.first(), Some(b'a'..=b'g' | b'0'..=b'9' | b'.' | b'#' | b'-' | b's' | b'l' | b'i' | b'v' | b'x')) {
                        text.next();
                    }
                    continue;
                }
                8 => {
                    px -= style.width << i32::from(style.wide);
                    continue;
                }
                b'\t' => {
                    let tab = style.tab.max(1);
                    px = home.0 + ((px - home.0).div_euclid(tab) + 1) * tab;
                    continue;
                }
                b'\n' => {
                    px = home.0;
                    py += line_height.max(style.height << i32::from(style.tall));
                    line_height = 0;
                    continue;
                }
                11 => {
                    let offset = text.parameter();
                    let Some(mark) = text.next() else { break };
                    let (glyph, width, shift) = self.glyph(mark, &style);
                    let at = (last.0 + offset % 4 - 2 + shift.0, last.1 + offset / 4 - 8 + shift.1);
                    self.draw_glyph(&glyph, at, (width, style.height), &style);
                    continue;
                }
                12 => {
                    style.color = text.parameter() as u8;
                    self.set_pen(style.color);
                    continue;
                }
                b'\r' => {
                    px = home.0;
                    continue;
                }
                14 => {
                    self.use_custom_font(&mut style);
                    continue;
                }
                15 => {
                    let plain = self.default_style(0);
                    (style.custom, style.width, style.width_high, style.height) = (false, 4, 8, plain.height);
                    continue;
                }
                c => {
                    let (glyph, width, shift) = self.glyph(c, &style);
                    (glyph, width, style.height, shift)
                }
            };
            for _ in 0..core::mem::replace(&mut repeat, 1) {
                let advance = width << i32::from(style.wide);
                if wrap.is_some_and(|wrap| px + advance > wrap) && px > home.0 {
                    px = home.0;
                    py += line_height.max(height << i32::from(style.tall));
                }
                self.draw_glyph(&glyph, (px + shift.0, py + shift.1), (width, height), &style);
                last = (px, py);
                px += advance;
                right = right.max(px);
                line_height = line_height.max(height << i32::from(style.tall));
            }
        }
        Printed { right, cursor: (home.0, py + line_height.max(style.height << i32::from(style.tall))) }
    }

    /// Print at the cursor and move it down a line, scrolling the screen
    /// up when the text reaches the bottom.
    pub fn print_cursor(&mut self, text: &[u8], color: u8) -> i32 {
        let (x, mut y) = self.cursor();
        if y > 122 && self.peek(0x5f36) & 0x40 == 0 {
            let screen = self.screen() as u32;
            self.memcpy(screen, screen + 6 * 64, 122 * 64);
            self.memset(screen + 122 * 64, 0, 6 * 64);
            y = 116;
        }
        let (cx, cy) = self.camera();
        let printed = self.print(text, x + cx, y + cy, color);
        self.set_cursor(printed.cursor.0 - cx, printed.cursor.1 - cy);
        printed.right
    }

    fn draw_color(&self, color: u8) -> u8 {
        self.peek(0x5f00 + u32::from(color & 15)) & 15
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cart;

    fn machine() -> Machine {
        Machine::new(&Cart::empty())
    }

    #[test]
    fn control_codes_color_move_and_repeat() {
        let mut m = machine();
        // Blue background, red text, three letters moved right by one.
        let printed = m.print(b"\x02c\x0c8\x03h\x013l", 10, 10, 7);
        assert_eq!((m.pget(11, 10), m.pget(12, 10), m.pget(10, 9)), (8, 12, 12));
        assert_eq!((m.pget(19, 10), printed.right, printed.cursor), (8, 23, (10, 16)));
    }

    #[test]
    fn sizes_outlines_and_letters_in_the_string() {
        let mut m = machine();
        let printed = m.print(b"\x06w\x06tl", 0, 0, 7);
        assert_eq!((m.pget(0, 0), m.pget(1, 1), m.pget(2, 0)), (7, 7, 0));
        assert_eq!((printed.right, printed.cursor), (8, (0, 12)));
        m.print(b"\x06o8ff\x06:0100000000000000", 20, 20, 7);
        assert_eq!((m.pget(20, 20), m.pget(19, 19), m.pget(21, 21), m.pget(22, 20)), (7, 8, 8, 0));
        m.print(b"\x06o!10\x06:0100000000000000", 40, 20, 7);
        assert_eq!((m.pget(40, 20), m.pget(41, 20)), (0, 7));
    }

    #[test]
    fn the_carts_font_and_ended_text() {
        let mut m = machine();
        m.poke(CUSTOM_FONT, 5);
        m.poke(CUSTOM_FONT + 2, 9);
        m.poke(CUSTOM_FONT + u32::from(b'a') * 8, 0x10);
        let printed = m.print(b"\x0ea\0a", 0, 0, 7);
        assert_eq!((m.pget(4, 0), m.pget(0, 0), m.pget(9, 0)), (7, 0, 0));
        assert_eq!((printed.right, printed.cursor), (5, (5, 0)));
    }
}
