/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Setting up the game controller (from the settings).

use frame_ui::screens::controller::{self, Model, Target};
use frame_ui::screens::sticks;
use frame_ui::touch::Event;
use hid_gamepad::map::{self, ButtonMap, Pad};
use hid_gamepad::{Directions, GamepadState};
use platform::board::Display;
use platform::gamepad::{Port, port};

use super::Input;
use crate::storage::card::Summary;

pub struct Screen {
    pressed: Option<Target>,
    /// The control waiting for its button, and whether the rest follow.
    choosing: Option<(usize, bool)>,
    /// As last looked at; a button counts when it goes down after this.
    port: Port,
    /// Since when B is held, which goes back.
    back_ms: Option<u32>,
    /// Tuning the sticks, and what the finger is on.
    sticks: Option<Option<sticks::Target>>,
}

/// How long that takes: a press only shows which button it is.
const BACK_MS: u32 = 1000;

impl Screen {
    pub fn new() -> Self {
        Self { pressed: None, choosing: None, port: port(), back_ms: None, sticks: None }
    }

    /// Returns whether to stay.
    pub async fn update(&mut self, input: &Input, dirty: &mut bool) -> bool {
        let before = core::mem::replace(&mut self.port, port());
        *dirty |= before != self.port;
        let Port::Pad(pad, state) = self.port else {
            self.choosing = None;
            self.sticks = None;
            return self.touch(input, None, dirty).await;
        };
        if self.sticks.is_some() {
            self.tune(input, pad, dirty).await;
            return true;
        }
        if let (Some((control, _)), Port::Pad(old, was)) = (self.choosing, before)
            && old == pad
            && let Some(button) = chosen(control, was, state)
        {
            let mut map = crate::games::controller::map(pad);
            if map.get(control) != button {
                map.set(control, button);
                crate::games::controller::save_map(pad, map).await;
            }
            self.next();
        }
        let back = self.choosing.is_none() && state.controls(&crate::games::controller::map(pad)) & 1 << map::B != 0;
        self.back_ms = back.then(|| self.back_ms.unwrap_or(input.now_ms));
        if self.back_ms.is_some_and(|since| input.now_ms.wrapping_sub(since) > BACK_MS) {
            *dirty = true;
            return false;
        }
        self.touch(input, Some(pad), dirty).await
    }

    /// Touches while tuning the sticks; a slider is saved when the finger lifts.
    async fn tune(&mut self, input: &Input, pad: Pad, dirty: &mut bool) {
        use crate::games::controller::{save_sticks, set_sticks, sticks};
        let Some(pressed) = &mut self.sticks else { return };
        let (x, y) = input.at();
        if input.event == Event::Down {
            *pressed = sticks::target(x, y);
            *dirty = true;
        }
        let Some(target) = *pressed else { return };
        let before = sticks(pad);
        if input.held() {
            let now = sticks::slide(target, x, before);
            if now != before {
                set_sticks(pad, now);
                *dirty = true;
            }
            return;
        }
        *pressed = None;
        *dirty = true;
        match target {
            sticks::Target::Back => {
                self.sticks = None;
                return;
            }
            sticks::Target::On => set_sticks(pad, hid_gamepad::map::Sticks { on: !before.on, ..before }),
            _ => {}
        }
        save_sticks().await;
    }

    /// Go on to the next control, if setting up all of them.
    fn next(&mut self) {
        self.choosing = self
            .choosing
            .filter(|&(_, all)| all)
            .and_then(|(control, all)| Some((controller::after(control)?, all)));
    }

    async fn touch(&mut self, input: &Input, pad: Option<Pad>, dirty: &mut bool) -> bool {
        if input.event != Event::Down {
            if !input.held() {
                *dirty |= self.pressed.take().is_some();
            }
            return true;
        }
        let (x, y) = input.at();
        self.pressed = controller::target(pad.is_some(), x, y);
        *dirty = true;
        match self.pressed {
            Some(Target::Back) => return false,
            Some(Target::Control(control)) => self.choosing = Some((control, false)),
            Some(Target::All) if self.choosing.is_some() => self.choosing = None,
            Some(Target::All) => self.choosing = Some((controller::BUTTONS[0], true)),
            Some(Target::Defaults) if self.choosing.is_some() => self.next(),
            Some(Target::Defaults) => {
                if let Some(pad) = pad {
                    crate::games::controller::save_map(pad, ButtonMap::default_for(pad)).await;
                }
            }
            Some(Target::Sticks) => {
                (self.pressed, self.choosing, self.back_ms) = (None, None, None);
                self.sticks = Some(None);
            }
            None => {}
        }
        true
    }

    pub async fn frame(&self, display: &mut Display) {
        if let (Some(pressed), Port::Pad(pad, state)) = (self.sticks, self.port) {
            let model = sticks::Model {
                sticks: crate::games::controller::sticks(pad),
                axes: state.axes,
                back_pressed: pressed == Some(sticks::Target::Back),
            };
            sticks::draw(&mut super::canvas(&mut display.back_buffer()), &model);
            super::present(display).await;
            return;
        }
        let mut status = Summary::new();
        let mut held = 0;
        let pad = match self.port {
            Port::Pad(pad, state) => {
                let map = crate::games::controller::map(pad);
                held = state.controls(&map);
                status.set(format_args!("{}, saved as you change it", pad.name()));
                Some((pad, map))
            }
            Port::Unknown { vendor, product } => {
                status.set(format_args!("What is plugged in is no controller the frame knows ({vendor:04x}:{product:04x})"));
                None
            }
            Port::Empty => {
                status.set(format_args!("None plugged in"));
                None
            }
        };
        let model = Model { pad, status: status.as_str(), held, choosing: self.choosing.map(|(control, _)| control), pressed: self.pressed };
        controller::draw(&mut super::canvas(&mut display.back_buffer()), &model);
        super::present(display).await;
    }
}

/// The button that just went down for `control`. For a direction, 0 when
/// the D-pad or stick was used, which steer anyway.
fn chosen(control: usize, was: GamepadState, now: GamepadState) -> Option<u8> {
    let new = now.buttons & !was.buttons;
    if new != 0 {
        return Some(new.trailing_zeros() as u8 + 1);
    }
    let steered = now.directions() != Directions::default() && was.directions() == Directions::default();
    (steered && controller::steers(control)).then_some(0)
}
