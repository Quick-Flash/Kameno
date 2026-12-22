/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Watches the battery: Home shows its level, and a flat one turns the
//! frame off (the boot checks it again).

use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use embassy_time::Timer;
use log::warn;
use platform::board::{Display, FrameBuffer};

/// The last reading, 0 before the first.
static MV: AtomicU32 = AtomicU32::new(0);
const CHECK_MS: u32 = 10_000;
/// Under load: a cell this low is all but empty.
const OFF_MV: u32 = 3200;
/// Readings in a row (so a moment's load doesn't count).
const OFF_READINGS: u32 = 3;
const LOW_MV: u32 = 3450;

pub struct Watch {
    checked: u32,
    flat: u32,
}

impl Watch {
    pub fn new() -> Self {
        Self { checked: 0u32.wrapping_sub(CHECK_MS), flat: 0 }
    }

    /// Read the battery every [`CHECK_MS`], and power off when it is flat.
    /// Returns whether there is a new reading.
    pub async fn check(&mut self, now_ms: u32, display: &mut Display) -> bool {
        if now_ms.wrapping_sub(self.checked) < CHECK_MS {
            return false;
        }
        self.checked = now_ms;
        let mv = platform::battery::millivolts().unwrap_or(0);
        MV.store(mv, Relaxed);
        let flat = (platform::battery::ABSENT_MV..OFF_MV).contains(&mv)
            || option_env!("KAMENO_TEST_BATTERY_OFF").is_some();
        self.flat = if flat { self.flat + 1 } else { 0 };
        if self.flat >= OFF_READINGS {
            warn!("ui: battery flat at {} mV", mv);
            draw_off(&mut display.back_buffer());
            super::present(display).await;
            Timer::after_secs(4).await;
            platform::battery::power_off();
        }
        true
    }
}

fn draw_off(fb: &mut FrameBuffer<'_>) {
    use frame_ui::Rect;
    use frame_ui::fonts::{BODY, TITLE};
    use frame_ui::widgets::theme;
    let mut c = super::canvas(fb);
    c.fill(theme::BG_BOTTOM);
    c.text_centered(&TITLE, Rect::new(0, 220, 1024, 60), theme::DANGER, "Battery low");
    c.text_centered(&BODY, Rect::new(0, 300, 1024, 50), theme::MUTED, "Turning off. Kameno starts again once it is charged.");
}

/// The level for Home's subtitle, before the network; empty without a cell.
pub fn write_level(out: &mut crate::card::Summary) {
    use core::fmt::Write;
    let mv = MV.load(Relaxed);
    let _ = if mv < platform::battery::ABSENT_MV {
        Ok(())
    } else if mv < LOW_MV {
        write!(out, "Battery low ({}%): please charge   ", platform::battery::percent(mv))
    } else {
        write!(out, "Battery {}%   ", platform::battery::percent(mv))
    };
}
