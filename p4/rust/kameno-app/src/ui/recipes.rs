/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Recipes, step by step, and their timers.

use frame_ui::screens::recipes::{self, Action, Target};
use frame_ui::touch::Event;
use platform::board::Display;

use super::{Input, Mode};
use crate::recipes::Cook;

#[derive(Default)]
pub struct Screen {
    /// In PSRAM (~50 KiB): the recipes and the one open.
    cook: Option<&'static mut Cook>,
    press: Option<Target>,
    /// Read the card's list again.
    pub stale: bool,
    /// The half second last drawn, while a timer runs.
    tick: u32,
    rang: bool,
}

impl Screen {
    fn cook(&mut self) -> &mut Cook {
        self.cook.get_or_insert_with(crate::recipes::new)
    }

    pub fn reset(&mut self) {
        self.press = None;
    }

    /// Beep while a timer has run out. True when it just did and the screen
    /// is `idle`: the recipe is then to be shown.
    pub fn timers(&mut self, now_ms: u32, idle: bool) -> bool {
        let Some(cook) = self.cook.as_deref_mut() else { return false };
        crate::music::alarm(cook.book.sounding(now_ms));
        let ringing = cook.book.ringing(now_ms);
        let show = ringing && !self.rang && idle;
        if show {
            cook.book.show_recipe();
        }
        self.rang = ringing;
        show
    }

    /// [`Mode::Photo`] means the open recipe's pictures.
    pub async fn touch(&mut self, input: &Input, dirty: &mut bool) -> Option<Mode> {
        let ((x0, y0), (dx, dy)) = (input.start, input.delta);
        let press = match input.event {
            Event::Tap | Event::Drag => self.press.take(),
            _ => None,
        };
        let cook = self.cook();
        match input.event {
            Event::Down => {
                let (x, y) = input.at();
                self.press = recipes::target(&cook.book, x, y);
                *dirty = true;
            }
            Event::Drag => {
                cook.book.drag(x0, y0, dx, dy);
                *dirty = true;
            }
            Event::DragEnd => {
                cook.book.drag_end(x0, y0, dx, dy, input.now_ms);
                *dirty = true;
            }
            Event::Tap => {
                let target = press?;
                *dirty = true;
                match cook.book.tap(target, input.now_ms) {
                    Action::Home => return Some(Mode::Home),
                    Action::Load(i) => crate::recipes::load(cook, i).await,
                    Action::Save => crate::recipes::save(cook).await,
                    Action::Delete => crate::recipes::delete(cook).await,
                    Action::Pictures => {
                        crate::photo::show_recipe(cook.book.cooking());
                        return Some(Mode::Photo);
                    }
                    Action::None => {}
                }
            }
            Event::None => {}
        }
        None
    }

    pub async fn frame(&mut self, display: &mut Display, now_ms: u32, dirty: &mut bool) {
        if core::mem::take(&mut self.stale) {
            crate::recipes::refresh(self.cook()).await;
            *dirty = true;
        }
        let press = self.press;
        let cook = self.cook();
        // A running timer ticks each second; a rung one flashes.
        let tick = if cook.book.ticking() { now_ms / 500 } else { 0 };
        if core::mem::take(dirty) || tick != self.tick {
            recipes::draw(&mut super::canvas(&mut display.back_buffer()), &self.cook().book, now_ms, press);
            self.tick = tick;
            super::present(display).await;
        } else {
            super::tick().await;
        }
    }
}
