/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Putting the frame to sleep: a last chance to stay awake, then what is
//! unfinished is finished, and everything goes off until a tap.

use embassy_time::{Duration, Instant, Timer, with_timeout};
use platform::board::Display;

use super::CONTACTS;

const WARNING: Duration = Duration::from_secs(4);

/// Returns only if the screen or a controller is touched before the frame sleeps.
pub async fn run(display: &mut Display) {
    let game = crate::games::running_system().is_some();
    frame_ui::screens::sleep::draw(&mut super::canvas(&mut display.back_buffer()), game);
    super::present(display).await;
    let start = Instant::now();
    // The finger that asked for this lifts first.
    let mut lifted = false;
    while start.elapsed() < WARNING || !lifted {
        let touched = CONTACTS.lock(|c| c.get().1 > 0) || crate::games::controller::held();
        if touched && lifted {
            return;
        }
        lifted |= !touched;
        Timer::after_millis(16).await;
    }
    // It saves first.
    let _ = with_timeout(Duration::from_secs(10), crate::games::stop()).await;
    let _files = crate::storage::files::hold().await;
    platform::battery::sleep()
}
