/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The wall clock: set from a network time server once the frame is on a
//! network with internet, then kept by the system timer.

use core::cell::Cell;
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_time::{Duration, Timer};
use frame_ui::clock::{Corner, NoTime, Time, ZONES};
use frame_ui::screens::wifi::Link;
use log::{info, warn};

const SERVER: &str = "pool.ntp.org";
/// The timer drifts about a second a day at worst.
const AGAIN: Duration = Duration::from_secs(12 * 60 * 60);
const RETRY: Duration = Duration::from_secs(60);

/// Unix time at boot, once known.
static BOOT: Mutex<CriticalSectionRawMutex, Cell<Option<i64>>> = Mutex::new(Cell::new(None));

/// The time server has not answered.
static FAILED: AtomicBool = AtomicBool::new(false);

const _: () = assert!(ZONES.len() == 8, "the range of clock_zone in board_settings");

fn uptime() -> i64 {
    (platform::now_us() / 1_000_000) as i64
}

/// Take the time a phone told, unless a time server did.
pub fn set_if_unknown(unix: i64) {
    BOOT.lock(|b| {
        if b.get().is_none() {
            info!("clock: set by a phone to {} (Unix time)", unix);
            b.set(Some(unix - uptime()));
        }
    });
}

/// The local time to show over the photos, or why there is none: `None`
/// when that is off.
pub fn on_photos() -> Option<Corner> {
    let (on, zone) = crate::settings::storage::read_cached(|c| (c.clock_settings.clock_on_photos, c.clock_settings.clock_zone));
    if on != 1 {
        return None;
    }
    let Some(boot) = BOOT.lock(|b| b.get()) else {
        return crate::network::wifi::link(|link| match link {
            Link::Starting | Link::Joining(_) => Some(NoTime::Joining),
            Link::Own { .. } | Link::Broken => Some(NoTime::NoWifi),
            Link::Connected { .. } => FAILED.load(Relaxed).then_some(NoTime::NoAnswer),
        })
        .map(Corner::NoTime);
    };
    Some(Corner::Time(Time::local(boot + uptime(), usize::from(zone))))
}

/// Keep the clock set. Start once there is a network.
#[embassy_executor::task]
pub async fn keep_set() {
    // SAFETY: the future holds only plain data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    loop {
        let wait = match platform::net::network_time(SERVER).await {
            Ok(unix) => {
                BOOT.lock(|b| b.set(Some(unix - uptime())));
                info!("clock: set to {} (Unix time)", unix);
                FAILED.store(false, Relaxed);
                AGAIN
            }
            Err(e) => {
                if !FAILED.swap(true, Relaxed) {
                    warn!("clock: no answer from {} ({:?}); trying again each minute", SERVER, e);
                }
                RETRY
            }
        };
        Timer::after(wait).await;
    }
}
