/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Recipes: browsing them, cooking one step by step, and its timers.

use frame_ui::screens::recipes::{self, Action, Target};
use frame_ui::touch::Event;
use platform::board::Display;

use super::groups::Of;
use super::{Input, Mode};
use crate::storage::files::TrackName;
use crate::recipes::Cook;

#[derive(Default)]
pub struct Screen {
    /// In PSRAM (~70 KiB): the recipes, the one looked at and the one cooked.
    cook: Option<&'static mut Cook>,
    press: Option<Target>,
    /// Read the card's list again.
    pub stale: bool,
    /// Then show those with this tag.
    tag: Option<TrackName>,
    /// The half second last drawn, while a timer runs.
    tick: u32,
    rang: bool,
}

impl Screen {
    pub fn cook(&mut self) -> &mut Cook {
        self.cook.get_or_insert_with(crate::recipes::new)
    }

    /// Show the recipes with this tag once they are listed again.
    pub fn show_tagged(&mut self, tag: TrackName) {
        self.tag = Some(tag);
    }

    /// No recipe is open or being written.
    pub fn browsing(&self) -> bool {
        self.cook.as_ref().is_none_or(|cook| cook.book.browsing())
    }

    /// Another screen comes up, or this one does.
    pub fn reset(&mut self) {
        self.press = None;
        if let Some(cook) = self.cook.as_deref_mut() {
            crate::recipes::release(cook);
        }
    }

    /// Beep while a timer has run out. True when it just did and the screen
    /// is `idle` (or recipes are browsed): the recipe is then to be shown.
    pub fn timers(&mut self, now_ms: u32, idle: bool) -> bool {
        let Some(cook) = self.cook.as_deref_mut() else { return false };
        crate::media::music::alarm(cook.book.sounding(now_ms));
        let ringing = cook.book.ringing(now_ms);
        let show = ringing && !self.rang && (idle || cook.book.browsing());
        if show {
            self.press = None;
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
                *dirty = true;
                if let Action::Load(i) = cook.book.drag_end(x0, y0, dx, dy, input.now_ms) {
                    crate::recipes::load(cook, i).await;
                }
            }
            Event::Tap => {
                let target = press?;
                *dirty = true;
                match cook.book.tap(target, input.now_ms) {
                    Action::Home => return Some(Mode::Home),
                    Action::Load(i) => crate::recipes::load(cook, i).await,
                    Action::Save => crate::recipes::save(cook).await,
                    Action::Delete => crate::recipes::delete(cook).await,
                    Action::Tags => return Some(Mode::Groups(Of::Recipes)),
                    Action::Pictures => {
                        crate::media::photo::show_recipe(cook.book.viewed());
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
            if let Some(tag) = self.tag.take() {
                self.cook().book.show_tagged(tag.as_str());
            }
            *dirty = true;
        }
        let press = self.press;
        let cook = self.cook();
        // A running timer ticks each second; a rung one flashes.
        let tick = if cook.book.ticking() { now_ms / 500 } else { 0 };
        if core::mem::take(dirty) || tick != self.tick {
            let cook = self.cook();
            let pictures = crate::recipes::pictures(cook);
            recipes::draw(&mut super::canvas(&mut display.back_buffer()), &cook.book, &pictures, now_ms, press);
            self.tick = tick;
            super::present(display).await;
        } else if crate::recipes::load_picture(self.cook()).await {
            // One at a time: each shows as it comes, and touches get in.
            *dirty = true;
        } else {
            super::tick().await;
        }
    }
}
