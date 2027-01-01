/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Tuning the controller's sticks, from the settings or a game's menu.

use frame_ui::screens::sticks::{self, Model, Target};
use frame_ui::touch::Event;
use hid_gamepad::map::{Pad, Sticks};
use platform::board::Display;

use super::Input;
use crate::games::controller;

#[derive(Default)]
pub struct Screen {
    pressed: Option<Target>,
}

impl Screen {
    /// Returns whether to stay. A slider is saved when the finger lifts.
    pub async fn update(&mut self, input: &Input, pad: Pad, dirty: &mut bool) -> bool {
        let (x, y) = input.at();
        if input.event == Event::Down {
            self.pressed = sticks::target(x, y);
            *dirty = true;
        }
        let Some(target) = self.pressed else { return true };
        let before = controller::sticks(pad);
        if input.held() {
            let now = sticks::slide(target, x, before);
            if now != before {
                controller::set_sticks(pad, now);
                *dirty = true;
            }
            return true;
        }
        self.pressed = None;
        *dirty = true;
        match target {
            Target::Back => return false,
            Target::On => controller::set_sticks(pad, Sticks { on: !before.on, ..before }),
            Target::Dead | Target::Start => {}
        }
        controller::save_sticks().await;
        true
    }

    pub async fn frame(&self, display: &mut Display, pad: Pad, axes: [i16; 4]) {
        let model = Model { sticks: controller::sticks(pad), axes, back_pressed: self.pressed == Some(Target::Back) };
        sticks::draw(&mut super::canvas(&mut display.back_buffer()), &model);
        super::present(display).await;
    }
}
