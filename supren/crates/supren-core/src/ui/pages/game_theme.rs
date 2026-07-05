/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The shared arcade block kit — used by *every* game (and its menus) so they
//! read as one coherent system: the beveled block, the palette, block-letter
//! word rendering, menu-bar widgets, and time formatting. Game-specific
//! decoration (Tetris's locked-piece stack, Snake's block-snake) lives in
//! each game's own `*_theme` module, not here.

use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyle, PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use matrix_gui::prelude::*;
use supren_games::Color;

/// (light, base, dark) shades per palette color — saturated, well-separated
/// hues with strong highlight/shadow contrast so block bevels (and therefore
/// cell edges) stay readable on the dark theme.
pub(crate) fn cell_shades(c: Color) -> (Rgb565, Rgb565, Rgb565) {
    match c {
        Color::Cyan => (rgb565!(0x8FF4FF), rgb565!(0x00C2E0), rgb565!(0x006074)),
        Color::Yellow => (rgb565!(0xFFF39B), rgb565!(0xF2D116), rgb565!(0x7A6900)),
        Color::Purple => (rgb565!(0xE0A8FF), rgb565!(0xB042E8), rgb565!(0x521C70)),
        Color::Orange => (rgb565!(0xFFCC8F), rgb565!(0xF28C1B), rgb565!(0x7A4400)),
        Color::Blue => (rgb565!(0x9FB8FF), rgb565!(0x2E5BE8), rgb565!(0x102670)),
        Color::Green => (rgb565!(0xB0F5A0), rgb565!(0x3EDB2E), rgb565!(0x156B0E)),
        Color::Red => (rgb565!(0xFF9F9F), rgb565!(0xE82E2E), rgb565!(0x700F0F)),
    }
}

/// The palette in a fixed cycle order — indexable so games can pick a stable
/// per-slot accent (`palette_color`) or rotate hues.
pub(crate) const COLOR_CYCLE: [Color; 7] = [
    Color::Cyan,
    Color::Yellow,
    Color::Purple,
    Color::Orange,
    Color::Blue,
    Color::Green,
    Color::Red,
];

pub(crate) fn fill(color: Rgb565) -> PrimitiveStyle<Rgb565> {
    PrimitiveStyleBuilder::new().fill_color(color).build()
}

/// Draws one beveled block: base fill, light top/left edge, dark
/// bottom/right edge — the classic 3D tetromino look.
pub(crate) fn draw_block<D>(ui: &mut Ui<'_, D, Rgb565>, top_left: Point, size: u32, color: Color)
where
    D: DrawTarget<Color = Rgb565>,
{
    let (light, base, dark) = cell_shades(color);
    let s = size;
    ui.draw(&Rectangle::new(top_left, Size::new(s, s)).into_styled(fill(base)))
        .ok();
    // Highlight: top row + left column.
    ui.draw(&Rectangle::new(top_left, Size::new(s, 1)).into_styled(fill(light)))
        .ok();
    ui.draw(&Rectangle::new(top_left, Size::new(1, s)).into_styled(fill(light)))
        .ok();
    // Shadow: bottom row + right column.
    ui.draw(
        &Rectangle::new(top_left + Point::new(0, s as i32 - 1), Size::new(s, 1))
            .into_styled(fill(dark)),
    )
    .ok();
    ui.draw(
        &Rectangle::new(top_left + Point::new(s as i32 - 1, 0), Size::new(1, s))
            .into_styled(fill(dark)),
    )
    .ok();
}

/// 3×5 block-letter glyphs (row bitmasks, MSB = left column) for the words
/// the game's screens spell out: TETRIS, PAUSED, GAME OVER. Exposed so a game
/// can render the same letterforms in its own cell style (e.g. Snake's
/// rounded green cells).
pub(crate) fn glyph(c: u8) -> [u8; 5] {
    match c {
        b'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        b'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
        b'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        b'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        b'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        b'G' => [0b011, 0b100, 0b101, 0b101, 0b011],
        b'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        b'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        b'K' => [0b101, 0b110, 0b100, 0b110, 0b101],
        b'M' => [0b101, 0b111, 0b101, 0b101, 0b101],
        b'N' => [0b110, 0b101, 0b101, 0b101, 0b101],
        b'O' => [0b010, 0b101, 0b101, 0b101, 0b010],
        b'P' => [0b110, 0b101, 0b110, 0b100, 0b100],
        b'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        b'S' => [0b011, 0b100, 0b010, 0b001, 0b110],
        b'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        b'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
        b'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
        _ => [0; 5],
    }
}

/// Formats a sprint time as `m:ss.d` into `out` (e.g. `1:23.4`).
pub(crate) fn fmt_time(ms: u32, out: &mut heapless::String<16>) {
    use core::fmt::Write;
    let total_ds = ms / 100;
    let minutes = total_ds / 600;
    let seconds = (total_ds / 10) % 60;
    let tenths = total_ds % 10;
    let _ = write!(out, "{minutes}:{seconds:02}.{tenths}");
}

/// A stable palette color for an index — cycles through the palette so each
/// slot (score rank, level, etc.) gets its own accent.
pub(crate) fn palette_color(i: u32) -> Color {
    COLOR_CYCLE[i as usize % COLOR_CYCLE.len()]
}

/// A plain (non-block-letter) centered title, `TITLE_FONT` in `color`, with
/// its baseline at `baseline_y`. The block-letter word rendering is Tetris's
/// signature; other games use this for their headers.
pub(crate) fn draw_title_text<D>(
    ui: &mut Ui<'_, D, Rgb565>,
    text: &str,
    baseline_y: i32,
    color: Rgb565,
) where
    D: DrawTarget<Color = Rgb565>,
{
    use embedded_graphics::text::{Alignment, Text};
    use multi_mono_font::MultiMonoTextStyle;

    use crate::ui::display::{DISPLAY_WIDTH, TITLE_FONT};

    ui.draw(&Text::with_alignment(
        text,
        Point::new(DISPLAY_WIDTH / 2, baseline_y),
        MultiMonoTextStyle::new(TITLE_FONT, color),
        Alignment::Center,
    ))
    .ok();
}

/// Width in pixels of a block-letter word (letters are 3 columns + 1 gap).
pub(crate) fn word_width(word: &[u8], block: i32) -> i32 {
    (word.len() as i32 * 4 - 1) * block
}

/// Spells `word` in beveled block letters, one piece color per letter.
pub(crate) fn draw_block_word<D>(ui: &mut Ui<'_, D, Rgb565>, word: &[u8], origin: Point, block: i32)
where
    D: DrawTarget<Color = Rgb565>,
{
    for (li, &ch) in word.iter().enumerate() {
        let color = COLOR_CYCLE[li % COLOR_CYCLE.len()];
        let rows = glyph(ch);
        let letter_x = origin.x + li as i32 * 4 * block;
        for (ry, row) in rows.iter().enumerate() {
            for cx in 0..3 {
                if row & (0b100 >> cx) != 0 {
                    let p = Point::new(letter_x + cx * block, origin.y + ry as i32 * block);
                    draw_block(ui, p, (block - 1) as u32, color);
                }
            }
        }
    }
}

/// Draws one themed menu button: a beveled tetromino-style bar. The focused
/// button fills solid in its piece color with dark text; unfocused buttons
/// are dark panels with the color's shadow shade as a border.
pub(crate) fn draw_menu_button<D>(
    ui: &mut Ui<'_, D, Rgb565>,
    rect: Rectangle,
    label: &str,
    color: Color,
    focused: bool,
) where
    D: DrawTarget<Color = Rgb565>,
{
    use embedded_graphics::text::{Alignment, Text};
    use multi_mono_font::MultiMonoTextStyle;

    use crate::ui::display::{TITLE_FONT, TOKYO_BG, TOKYO_FG};

    let (light, base, dark) = cell_shades(color);
    let w = rect.size.width;
    let h = rect.size.height;
    if focused {
        // Solid beveled bar, like one giant locked block.
        ui.draw(&rect.into_styled(fill(base))).ok();
        ui.draw(&Rectangle::new(rect.top_left, Size::new(w, 2)).into_styled(fill(light)))
            .ok();
        ui.draw(&Rectangle::new(rect.top_left, Size::new(2, h)).into_styled(fill(light)))
            .ok();
        ui.draw(
            &Rectangle::new(rect.top_left + Point::new(0, h as i32 - 2), Size::new(w, 2))
                .into_styled(fill(dark)),
        )
        .ok();
        ui.draw(
            &Rectangle::new(rect.top_left + Point::new(w as i32 - 2, 0), Size::new(2, h))
                .into_styled(fill(dark)),
        )
        .ok();
    } else {
        ui.draw(&rect.into_styled(fill(TOKYO_BG))).ok();
        ui.draw(
            &rect.into_styled(
                PrimitiveStyleBuilder::new()
                    .stroke_color(dark)
                    .stroke_width(1)
                    .build(),
            ),
        )
        .ok();
    }
    let text_color = if focused { TOKYO_BG } else { TOKYO_FG };
    let center_x = rect.top_left.x + rect.size.width as i32 / 2;
    let baseline_y = rect.top_left.y + (rect.size.height as i32 + 14) / 2;
    ui.draw(&Text::with_alignment(
        label,
        Point::new(center_x, baseline_y),
        MultiMonoTextStyle::new(TITLE_FONT, text_color),
        Alignment::Center,
    ))
    .ok();
}

/// A themed adjustable-option row: same bar visuals as `draw_menu_button`,
/// but with the label left-aligned and the current value right-aligned.
pub(crate) fn draw_option_row<D>(
    ui: &mut Ui<'_, D, Rgb565>,
    rect: Rectangle,
    label: &str,
    value: &str,
    color: Color,
    focused: bool,
) where
    D: DrawTarget<Color = Rgb565>,
{
    use embedded_graphics::text::{Alignment, Text};
    use multi_mono_font::MultiMonoTextStyle;

    use crate::ui::display::{TITLE_FONT, TOKYO_BG, TOKYO_FG};

    let (light, base, dark) = cell_shades(color);
    let w = rect.size.width;
    let h = rect.size.height;
    if focused {
        ui.draw(&rect.into_styled(fill(base))).ok();
        ui.draw(&Rectangle::new(rect.top_left, Size::new(w, 2)).into_styled(fill(light)))
            .ok();
        ui.draw(&Rectangle::new(rect.top_left, Size::new(2, h)).into_styled(fill(light)))
            .ok();
        ui.draw(
            &Rectangle::new(rect.top_left + Point::new(0, h as i32 - 2), Size::new(w, 2))
                .into_styled(fill(dark)),
        )
        .ok();
        ui.draw(
            &Rectangle::new(rect.top_left + Point::new(w as i32 - 2, 0), Size::new(2, h))
                .into_styled(fill(dark)),
        )
        .ok();
    } else {
        ui.draw(&rect.into_styled(fill(TOKYO_BG))).ok();
        ui.draw(
            &rect.into_styled(
                PrimitiveStyleBuilder::new()
                    .stroke_color(dark)
                    .stroke_width(1)
                    .build(),
            ),
        )
        .ok();
    }
    let text_color = if focused { TOKYO_BG } else { TOKYO_FG };
    let baseline_y = rect.top_left.y + (rect.size.height as i32 + 14) / 2;
    let style = MultiMonoTextStyle::new(TITLE_FONT, text_color);
    ui.draw(&Text::with_alignment(
        label,
        Point::new(rect.top_left.x + 10, baseline_y),
        style,
        Alignment::Left,
    ))
    .ok();
    ui.draw(&Text::with_alignment(
        value,
        Point::new(rect.top_left.x + rect.size.width as i32 - 10, baseline_y),
        style,
        Alignment::Right,
    ))
    .ok();
}

/// Height reserved along the bottom of a menu for a game's decorative motif,
/// so every game's menu lays its buttons out identically regardless of which
/// decoration it draws there.
pub(crate) const DECOR_BLOCK: i32 = 10;
pub(crate) const DECOR_H: i32 = 3 * DECOR_BLOCK;
