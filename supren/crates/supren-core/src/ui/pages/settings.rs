/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write as _;

use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};
use heapless::String;
use matrix_gui::prelude::*;

use crate::ui::display::{ACCENT_TITLE, BODY_FONT, TITLE_FONT, TOKYO_COMMENT};
use crate::ui::menu::MenuState;
use crate::ui::widgets::two_line_button::TwoLineButton;

matrix_gui::free_form_region!(
    RegionId,
    (TITLE, 0, 4, 240, 28),
    (BTN_GLOBAL, 20, 44, 200, 28),
    (BTN_PROFILE, 20, 80, 200, 42),
    (BTN_HARDWARE, 20, 130, 200, 28),
    (BTN_BACK, 20, 166, 200, 28),
    (HINT, 0, 302, 240, 14),
);

pub fn render<'a, D>(
    ui: &mut Ui<'a, D, Rgb565>,
    focus_state: &'a mut FocusState<8>,
    active_profile_idx: u8,
    active_profile_name: &str,
) -> Option<MenuState>
where
    D: DrawTarget<Color = Rgb565>,
{
    ui.lazy_draw(TITLE.id(), |ui| {
        ui.add(
            Label::new(TITLE, "SETTINGS")
                .with_font(TITLE_FONT)
                .with_align(HorizontalAlign::Center)
                .with_color(ACCENT_TITLE),
        )
    });

    ui.set_focus_state(focus_state);

    if ui
        .add(Button::new(BTN_GLOBAL, "Global Settings"))
        .is_clicked()
    {
        return Some(MenuState::SettingsGroup(0));
    }
    let mut profile_label: String<32> = String::new();
    let _ = write!(profile_label, "Profile Settings #{}", active_profile_idx);
    if ui
        .add(TwoLineButton::new(
            BTN_PROFILE,
            &profile_label,
            active_profile_name,
        ))
        .is_clicked()
    {
        return Some(MenuState::SettingsGroup(1));
    }
    if ui.add(Button::new(BTN_HARDWARE, "Hardware")).is_clicked() {
        return Some(MenuState::SettingsGroup(3));
    }
    if ui.add(Button::new(BTN_BACK, "Back")).is_clicked() {
        return Some(MenuState::Menu);
    }

    ui.lazy_draw(HINT.id(), |ui| {
        ui.add(
            Label::new(HINT, "< back   ctr: select   hold>: profile")
                .with_font(BODY_FONT)
                .with_color(TOKYO_COMMENT)
                .with_align(HorizontalAlign::Center),
        )
    });

    None
}
