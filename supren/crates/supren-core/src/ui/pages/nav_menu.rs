/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use matrix_gui::prelude::*;

use crate::ui::display::{ACCENT_TITLE, BODY_FONT, TITLE_FONT, TOKYO_COMMENT};
use crate::ui::menu::MenuState;

matrix_gui::free_form_region!(
    RegionId,
    (TITLE, 0, 4, 240, 28),
    (BTN_MAIN, 20, 44, 200, 28),
    (BTN_CALIBRATION, 20, 80, 200, 28),
    (BTN_SETTINGS, 20, 116, 200, 28),
    (BTN_GAMES, 20, 152, 200, 28),
    (BTN_ABOUT, 20, 188, 200, 28),
    (BTN_BACK, 20, 224, 200, 28),
    (HINT, 0, 302, 240, 14),
);

/// Full-page navigation menu. Returns the `MenuState` to navigate to when the
/// user activates a button, or `None` if nothing was selected this frame.
/// `back_page` is passed in by the renderer so the "Back" button returns to
/// wherever the menu was opened from.
pub fn render<'a, D>(
    ui: &mut Ui<'a, D, Rgb565>,
    focus_state: &'a mut FocusState<8>,
    back_page: MenuState,
) -> Option<MenuState>
where
    D: DrawTarget<Color = Rgb565>,
{
    ui.lazy_draw(TITLE.id(), |ui| {
        ui.add(
            Label::new(TITLE, "MENU")
                .with_font(TITLE_FONT)
                .with_align(HorizontalAlign::Center)
                .with_color(ACCENT_TITLE),
        )
    });

    ui.set_focus_state(focus_state);

    if ui.add(Button::new(BTN_MAIN, "Main Menu")).is_clicked() {
        return Some(MenuState::MainMenu);
    }
    if ui
        .add(Button::new(BTN_CALIBRATION, "Calibration"))
        .is_clicked()
    {
        return Some(MenuState::Calibration);
    }
    if ui.add(Button::new(BTN_SETTINGS, "Settings")).is_clicked() {
        return Some(MenuState::Settings);
    }
    if ui.add(Button::new(BTN_GAMES, "Games")).is_clicked() {
        return Some(MenuState::Games);
    }
    if ui.add(Button::new(BTN_ABOUT, "About")).is_clicked() {
        return Some(MenuState::About);
    }
    if ui.add(Button::new(BTN_BACK, "Back")).is_clicked() {
        return Some(back_page);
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
