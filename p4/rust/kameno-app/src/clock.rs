/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The wall clock: set from a network time server once the frame is on a
//! network with internet, then kept by the system timer.

use core::cell::Cell;

use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_time::{Duration, Timer};
use frame_ui::clock::{Time, ZONES};
use log::{info, warn};

const SERVER: &str = "pool.ntp.org";
/// The timer drifts about a second a day at worst.
const AGAIN: Duration = Duration::from_secs(12 * 60 * 60);
const RETRY: Duration = Duration::from_secs(60);

/// Unix time at boot, once known.
static BOOT: Mutex<CriticalSectionRawMutex, Cell<Option<i64>>> = Mutex::new(Cell::new(None));

const _: () = assert!(ZONES.len() == 8, "the range of clock_zone in board_settings");

fn uptime() -> i64 {
    (platform::now_us() / 1_000_000) as i64
}

/// The local time to show over the photos: `None` when that is off, or the
/// time is not known.
pub fn on_photos() -> Option<Time> {
    let boot = BOOT.lock(|b| b.get())?;
    let (on, zone) = crate::tasks::storage::read_cached(|c| (c.clock_settings.clock_on_photos, c.clock_settings.clock_zone));
    (on == 1).then(|| Time::local(boot + uptime(), usize::from(zone)))
}

/// Keep the clock set. Start once there is a network.
#[embassy_executor::task]
pub async fn keep_set() {
    // SAFETY: the future holds only plain data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    let mut failed = false;
    loop {
        let wait = match platform::net::network_time(SERVER).await {
            Ok(unix) => {
                BOOT.lock(|b| b.set(Some(unix - uptime())));
                info!("clock: set to {} (Unix time)", unix);
                failed = false;
                AGAIN
            }
            Err(e) => {
                if !failed {
                    warn!("clock: no answer from {} ({:?}); trying again each minute", SERVER, e);
                }
                failed = true;
                RETRY
            }
        };
        Timer::after(wait).await;
    }
}
