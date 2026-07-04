/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use matrix_gui::prelude::*;
use supren_games::tetris::Color;

use crate::ui::display::{BODY_FONT, DISPLAY_WIDTH, TOKYO_COMMENT};
use crate::ui::menu::MenuState;
use crate::ui::pages::tetris_theme::{
    STACK_H, draw_block_word, draw_menu_button, draw_stack, word_width,
};

matrix_gui::free_form_region!(RegionId, (HINT, 0, 302, 240, 14),);

/// Number of menu items, for the renderer's selection wrap.
pub const ITEM_COUNT: usize = 3;

const LOGO_WORD: &[u8] = b"TETRIS";
const LOGO_BLOCK: i32 = 8;
const LOGO_Y: i32 = 16;

const ITEMS: [(&str, Color); ITEM_COUNT] = [
    ("START GAME", Color::Green),
    ("HIGH SCORES", Color::Purple),
    ("BACK", Color::Blue),
];

fn item_rect(i: usize) -> Rectangle {
    Rectangle::new(Point::new(20, 92 + i as i32 * 40), Size::new(200, 30))
}

/// Tetris start menu — the game's own front page, spelled out in its own
/// blocks with themed block-bar buttons and a locked-piece stack.
/// `selected` is the renderer-tracked item; `activate` consumes a center
/// press and returns the selected destination.
pub fn render<D>(ui: &mut Ui<'_, D, Rgb565>, selected: usize, activate: bool) -> Option<MenuState>
where
    D: DrawTarget<Color = Rgb565>,
{
    // Decorations and buttons are raw primitives (no widget state): this page
    // only renders on entry repaints and selection changes, so unconditional
    // redraws are cheap and always correct.
    let logo_x = (DISPLAY_WIDTH - word_width(LOGO_WORD, LOGO_BLOCK)) / 2;
    draw_block_word(ui, LOGO_WORD, Point::new(logo_x, LOGO_Y), LOGO_BLOCK);
    draw_stack(ui, Point::new(0, 296 - STACK_H));

    for (i, (label, color)) in ITEMS.iter().enumerate() {
        draw_menu_button(ui, item_rect(i), label, *color, i == selected);
    }

    if activate {
        return Some(match selected {
            0 => MenuState::Tetris,
            1 => MenuState::HighScores,
            _ => MenuState::Games,
        });
    }

    ui.lazy_draw(HINT.id(), |ui| {
        ui.add(
            Label::new(HINT, "< back   ^v: nav   ctr: select")
                .with_font(BODY_FONT)
                .with_color(TOKYO_COMMENT)
                .with_align(HorizontalAlign::Center),
        )
    });

    None
}
