/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use matrix_gui::prelude::*;
use supren_games::{Color, GameId};

use crate::ui::display::{ACCENT_TITLE, BODY_FONT, DISPLAY_WIDTH, TOKYO_COMMENT};
use crate::ui::pages::game_decor;
use crate::ui::pages::game_theme::{
    DECOR_H, draw_block_word, draw_menu_button, draw_title_text, word_width,
};

matrix_gui::free_form_region!(RegionId, (HINT, 0, 302, 240, 14),);

/// Number of menu items, for the renderer's selection wrap. Celeste doesn't
/// use this page at all — see `ui/pages/celeste.rs::render_pause_overlay`
/// for its own PICO-8-styled pause screen.
pub const ITEM_COUNT: usize = 3;

const LOGO_WORD: &[u8] = b"PAUSED";
const LOGO_BLOCK: i32 = 8;
const LOGO_Y: i32 = 16;

const ITEMS: [(&str, Color); ITEM_COUNT] = [
    ("RESUME", Color::Green),
    ("RESTART", Color::Yellow),
    ("QUIT", Color::Red),
];

fn item_rect(i: usize) -> Rectangle {
    Rectangle::new(Point::new(20, 92 + i as i32 * 40), Size::new(200, 30))
}

/// What the player picked on the pause menu.
pub enum PauseAction {
    Resume,
    Restart,
    Quit,
}

/// In-game pause menu, in the active game's visual language: block-letter
/// "PAUSED", themed block-bar buttons, and that game's own decoration.
pub fn render<D>(
    ui: &mut Ui<'_, D, Rgb565>,
    game: GameId,
    selected: usize,
    activate: bool,
) -> Option<PauseAction>
where
    D: DrawTarget<Color = Rgb565>,
{
    // Header: block letters are Tetris's signature; other games get plain text.
    if game == GameId::Tetris {
        let logo_x = (DISPLAY_WIDTH - word_width(LOGO_WORD, LOGO_BLOCK)) / 2;
        draw_block_word(ui, LOGO_WORD, Point::new(logo_x, LOGO_Y), LOGO_BLOCK);
    } else {
        draw_title_text(ui, "PAUSED", 34, ACCENT_TITLE);
    }
    if game != GameId::Minesweeper {
        game_decor::draw(game, ui, Point::new(0, 296 - DECOR_H));
    }

    for (i, (label, color)) in ITEMS.iter().enumerate() {
        draw_menu_button(ui, item_rect(i), label, *color, i == selected);
    }

    if activate {
        return Some(match selected {
            0 => PauseAction::Resume,
            1 => PauseAction::Restart,
            _ => PauseAction::Quit,
        });
    }

    ui.lazy_draw(HINT.id(), |ui| {
        ui.add(
            Label::new(HINT, "back: resume   ^v: nav   ctr: select")
                .with_font(BODY_FONT)
                .with_color(TOKYO_COMMENT)
                .with_align(HorizontalAlign::Center),
        )
    });

    None
}
