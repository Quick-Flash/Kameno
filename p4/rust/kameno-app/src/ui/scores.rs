/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The board-game score keeper.

use frame_ui::screens::scores::{self, Game, Target};
use frame_ui::touch::Event;
use platform::board::Display;

use super::{Input, Mode};

#[derive(Default)]
pub struct Screen {
    /// In PSRAM: ~1 KiB, kept out of the render task's future.
    game: Option<&'static mut Game>,
    press: Option<Target>,
    /// The first round the table showed when the finger went down.
    anchor: u8,
    /// The second last drawn: the turn clock ticks.
    second: u32,
}

impl Screen {
    fn game(&mut self) -> &mut Game {
        self.game.get_or_insert_with(|| alloc::boxed::Box::leak(alloc::boxed::Box::new(Game::new())))
    }

    pub fn reset(&mut self) {
        self.press = None;
    }

    pub fn touch(&mut self, input: &Input, dirty: &mut bool) -> Option<Mode> {
        match input.event {
            Event::Down => {
                let (x, y) = input.at();
                self.press = scores::target(self.game(), x, y);
                self.anchor = self.game().first_shown();
                *dirty = true;
            }
            Event::Drag => {
                *dirty |= self.press.take().is_some();
                let anchor = self.anchor;
                *dirty |= self.game().drag(anchor, input.start, input.delta.1);
            }
            Event::Tap => {
                let target = self.press.take()?;
                *dirty = true;
                return self.game().tap(target, input.now_ms).then_some(Mode::Home);
            }
            Event::DragEnd | Event::None => {}
        }
        None
    }

    pub async fn frame(&mut self, display: &mut Display, now_ms: u32, dirty: &mut bool) {
        let second = now_ms / 1000;
        if core::mem::take(dirty) || second != self.second {
            self.second = second;
            let press = self.press;
            scores::draw(&mut super::canvas(&mut display.back_buffer()), self.game(), now_ms, press);
            super::present(display).await;
        } else {
            super::tick().await;
        }
    }
}
