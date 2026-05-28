/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![cfg(feature = "defmt-over-usb")]

use core::sync::atomic::{AtomicBool, Ordering};

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;

pub static LOG_CHANNEL: Channel<CriticalSectionRawMutex, heapless::Vec<u8, 256>, 16> =
    Channel::new();

// Spinlock guarding the logger across both cores.
// acquire() does a single CAS when uncontended; spins (YIELD hint) only if two
// cores somehow log simultaneously, which completes in nanoseconds.
static LOGGER_TAKEN: AtomicBool = AtomicBool::new(false);

#[defmt::global_logger]
struct UsbLogger;

unsafe impl defmt::Logger for UsbLogger {
    fn acquire() {
        while LOGGER_TAKEN
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            core::hint::spin_loop();
        }
    }

    unsafe fn flush() {}

    unsafe fn release() {
        LOGGER_TAKEN.store(false, Ordering::Release);
    }

    unsafe fn write(bytes: &[u8]) {
        if let Ok(vec) = heapless::Vec::from_slice(bytes) {
            let _ = LOG_CHANNEL.try_send(vec);
        }
    }
}
