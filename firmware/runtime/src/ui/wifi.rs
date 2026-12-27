/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The Wi-Fi screen: the network, or how to join one.

use core::fmt::Write;
use core::sync::atomic::Ordering::Relaxed;

use frame_ui::screens::wifi as screen;
use frame_ui::touch::Event;
use platform::board::Display;

use super::{Input, Mode};
use crate::storage::card::Summary;
use crate::network::wifi::{AP_ADDRESS, AP_PASSWORD, AP_SSID};

#[derive(Default)]
pub struct Screen {
    pressed: bool,
    /// The link's count last drawn.
    seen: u32,
}

impl Screen {
    pub fn touch(&mut self, input: &Input, dirty: &mut bool) -> Option<Mode> {
        let (x, y) = input.at();
        match input.event {
            Event::Down => self.pressed = screen::back(x, y),
            Event::Tap if core::mem::take(&mut self.pressed) => return Some(Mode::Home),
            Event::DragEnd => self.pressed = false,
            _ => return None,
        }
        *dirty = true;
        None
    }

    pub async fn frame(&mut self, display: &mut Display, dirty: &mut bool) {
        let changed = crate::network::wifi::CHANGED.load(Relaxed);
        if !core::mem::take(dirty) && changed == self.seen {
            return super::touch_or_tick().await;
        }
        self.seen = changed;
        let mut page = Summary::new();
        let _ = write!(page, "http://{AP_ADDRESS}");
        crate::network::wifi::link(|link| {
            screen::draw(&mut super::canvas(&mut display.back_buffer()), link, (AP_SSID, AP_PASSWORD, page.as_str()), self.pressed);
        });
        super::present(display).await;
    }
}
