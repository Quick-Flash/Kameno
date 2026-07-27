/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use matrix_gui::prelude::*;

use supren_games::GameId;

use crate::ui::display::{ACCENT_TITLE, BODY_FONT, TITLE_FONT, TOKYO_COMMENT};

// 16 rows (15 games + Back) need tighter spacing to fit above HINT
// (17px rows instead of 18px — one more than fits at the old spacing
// within DISPLAY_HEIGHT=320).
matrix_gui::free_form_region!(
    RegionId,
    (TITLE, 0, 2, 240, 24),
    (BTN_TETRIS, 20, 28, 200, 17),
    (BTN_SNAKE, 20, 45, 200, 17),
    (BTN_2048, 20, 62, 200, 17),
    (BTN_WORM, 20, 79, 200, 17),
    (BTN_BLOCKDUDE, 20, 96, 200, 17),
    (BTN_CELESTE, 20, 113, 200, 17),
    (BTN_CELESTE2, 20, 130, 200, 17),
    (BTN_MINESWEEPER, 20, 147, 200, 17),
    (BTN_ARDUVENTURE, 20, 164, 200, 17),
    (BTN_ARDYNIA, 20, 181, 200, 17),
    (BTN_BALMUNG, 20, 198, 200, 17),
    (BTN_JOB, 20, 215, 200, 17),
    (BTN_PICOZELDA, 20, 232, 200, 17),
    (BTN_BLOODMOON, 20, 249, 200, 17),
    (BTN_FISSURE_BLADE, 20, 266, 200, 17),
    (BTN_BACK, 20, 283, 200, 14),
    (HINT, 0, 300, 240, 20),
);

/// What the user picked on the games list.
pub enum Dest {
    Game(GameId),
    Back,
}

/// Games list. Returns the destination when the user activates a button, or
/// `None` if nothing was selected this frame.
pub fn render<'a, D>(
    ui: &mut Ui<'a, D, Rgb565>,
    focus_state: &'a mut FocusState<16>,
) -> Option<Dest>
where
    D: DrawTarget<Color = Rgb565>,
{
    ui.lazy_draw(TITLE.id(), |ui| {
        ui.add(
            Label::new(TITLE, "GAMES")
                .with_font(TITLE_FONT)
                .with_align(HorizontalAlign::Center)
                .with_color(ACCENT_TITLE),
        )
    });

    ui.set_focus_state(focus_state);

    if ui.add(Button::new(BTN_TETRIS, "Tetris")).is_clicked() {
        return Some(Dest::Game(GameId::Tetris));
    }
    if ui.add(Button::new(BTN_SNAKE, "Snake")).is_clicked() {
        return Some(Dest::Game(GameId::Snake));
    }
    if ui.add(Button::new(BTN_2048, "2048")).is_clicked() {
        return Some(Dest::Game(GameId::Game2048));
    }
    if ui.add(Button::new(BTN_WORM, "Uncle Worm")).is_clicked() {
        return Some(Dest::Game(GameId::UncleWorm));
    }
    if ui
        .add(Button::new(BTN_BLOCKDUDE, "Block Dude"))
        .is_clicked()
    {
        return Some(Dest::Game(GameId::BlockDude));
    }
    if ui.add(Button::new(BTN_CELESTE, "Celeste")).is_clicked() {
        return Some(Dest::Game(GameId::Celeste));
    }
    if ui.add(Button::new(BTN_CELESTE2, "Celeste 2")).is_clicked() {
        return Some(Dest::Game(GameId::Celeste2));
    }
    if ui
        .add(Button::new(BTN_MINESWEEPER, "Minesweeper"))
        .is_clicked()
    {
        return Some(Dest::Game(GameId::Minesweeper));
    }
    if ui
        .add(Button::new(BTN_ARDUVENTURE, "Arduventure"))
        .is_clicked()
    {
        return Some(Dest::Game(GameId::Arduventure));
    }
    if ui.add(Button::new(BTN_ARDYNIA, "Ardynia")).is_clicked() {
        return Some(Dest::Game(GameId::Ardynia));
    }
    if ui.add(Button::new(BTN_BALMUNG, "Balmung")).is_clicked() {
        return Some(Dest::Game(GameId::Balmung));
    }
    if ui.add(Button::new(BTN_JOB, "Just One Boss")).is_clicked() {
        return Some(Dest::Game(GameId::JustOneBoss));
    }
    if ui.add(Button::new(BTN_PICOZELDA, "PicoZelda")).is_clicked() {
        return Some(Dest::Game(GameId::PicoZelda));
    }
    if ui
        .add(Button::new(BTN_BLOODMOON, "Blood Moon"))
        .is_clicked()
    {
        return Some(Dest::Game(GameId::BloodMoon));
    }
    if ui
        .add(Button::new(BTN_FISSURE_BLADE, "Fissure Blade"))
        .is_clicked()
    {
        return Some(Dest::Game(GameId::FissureBlade));
    }
    if ui.add(Button::new(BTN_BACK, "Back")).is_clicked() {
        return Some(Dest::Back);
    }

    ui.lazy_draw(HINT.id(), |ui| {
        ui.add(
            Label::new(HINT, "back   ^v: nav   ctr: select")
                .with_font(BODY_FONT)
                .with_color(TOKYO_COMMENT)
                .with_align(HorizontalAlign::Center),
        )
    });

    None
}
