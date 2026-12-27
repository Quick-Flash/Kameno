/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The status screen, redrawn every second.

use core::fmt::Write;
use core::sync::atomic::Ordering::Relaxed;

use frame_ui::screens::status;
use frame_ui::touch::Event;
use platform::board::{Display, FrameBuffer};

use super::{Input, Mode};
use crate::storage::card::Summary;

#[derive(Default)]
pub struct Screen {
    drawn_at: Option<u64>,
}

impl Screen {
    pub fn touch(&mut self, input: &Input) -> Option<Mode> {
        if input.event != Event::Down {
            return None;
        }
        let (x, y) = input.at();
        Some(match status::hit(x, y)? {
            status::Action::Settings => Mode::Settings,
            status::Action::Photos => Mode::Photo,
        })
    }

    pub async fn frame(&mut self, display: &mut Display) {
        let now = platform::now_us();
        if self.drawn_at.is_none_or(|last| now.wrapping_sub(last) >= 1_000_000) {
            draw(&mut display.back_buffer());
            if super::present(display).await {
                self.drawn_at = Some(now);
            }
        }
        super::touch_or_tick().await;
    }
}

fn draw(fb: &mut FrameBuffer<'_>) {
    let mut panel = Summary::new();
    let rate = crate::PANEL_CENTI_HZ.load(Relaxed);
    if rate == 0 {
        panel.set(format_args!("Measuring"));
    } else {
        panel.set(format_args!("{}.{:02} Hz", rate / 100, rate % 100));
    }
    let loads = crate::network::protocol::CPU_LOAD_X10.each_ref().map(|load| {
        let mut line = Summary::new();
        let load = load.load(Relaxed);
        let _ = write!(line, "{}.{}%", load / 10, load % 10);
        line
    });
    let sd = crate::storage::card::SUMMARY.lock(|s| *s.borrow());
    let wifi = crate::network::wifi::STATUS.lock(|s| *s.borrow());
    let photo = crate::media::photo::CAPTION.lock(|s| *s.borrow());
    status::draw(
        &mut super::canvas(fb),
        &status::Model {
            panel_rate: panel.as_str(),
            core_load: loads.each_ref().map(Summary::as_str),
            sd: sd.as_str(),
            wifi: wifi.as_str(),
            photo: photo.as_str(),
        },
    );
}
