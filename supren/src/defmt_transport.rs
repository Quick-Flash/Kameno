/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![cfg(feature = "defmt-over-usb")]

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;

// Channel to send raw defmt frames to USB task
// Each entry is a slice of bytes containing one complete defmt frame
pub static LOG_CHANNEL: Channel<CriticalSectionRawMutex, heapless::Vec<u8, 256>, 16> =
    Channel::new();

#[defmt::global_logger]
struct UsbLogger;

unsafe impl defmt::Logger for UsbLogger {
    fn acquire() {
        // Called before write() - could be used for synchronization
    }

    unsafe fn flush() {
        // No buffering, nothing to flush
    }

    unsafe fn release() {
        // Called after write() - could be used for synchronization
    }

    unsafe fn write(bytes: &[u8]) {
        // Send raw defmt frame to USB task
        if let Ok(vec) = heapless::Vec::from_slice(bytes) {
            let _ = LOG_CHANNEL.try_send(vec);
        }
    }
}

defmt::timestamp!("{=u64:us}", { embassy_time::Instant::now().as_micros() });
