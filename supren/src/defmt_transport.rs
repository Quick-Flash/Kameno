/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![cfg(feature = "defmt-over-usb")]

use core::ptr::addr_of_mut;
use core::sync::atomic::{AtomicBool, Ordering};

use defmt::Encoder;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;

pub static LOG_CHANNEL: Channel<CriticalSectionRawMutex, heapless::Vec<u8, 256>, 16> =
    Channel::new();

static LOGGER_TAKEN: AtomicBool = AtomicBool::new(false);

// Safety: only accessed while LOGGER_TAKEN is held (acts as a mutex).
static mut ENCODER: Encoder = Encoder::new();
static mut FRAME_BUF: heapless::Vec<u8, 256> = heapless::Vec::new();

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
        // SAFETY: LOGGER_TAKEN held — exclusive access to ENCODER and FRAME_BUF.
        unsafe {
            (*addr_of_mut!(FRAME_BUF)).clear();
            (*addr_of_mut!(ENCODER)).start_frame(|bytes| {
                let _ = (*addr_of_mut!(FRAME_BUF)).extend_from_slice(bytes);
            });
        }
    }

    unsafe fn flush() {}

    unsafe fn release() {
        // SAFETY: called after acquire(), LOGGER_TAKEN is held.
        unsafe {
            (*addr_of_mut!(ENCODER)).end_frame(|bytes| {
                let _ = (*addr_of_mut!(FRAME_BUF)).extend_from_slice(bytes);
            });
            let buf = &*addr_of_mut!(FRAME_BUF);
            if !buf.is_empty()
                && let Ok(vec) = heapless::Vec::from_slice(buf)
            {
                let _ = LOG_CHANNEL.try_send(vec);
            }
            (*addr_of_mut!(FRAME_BUF)).clear();
        }
        LOGGER_TAKEN.store(false, Ordering::Release);
    }

    unsafe fn write(bytes: &[u8]) {
        // SAFETY: called between acquire() and release(), LOGGER_TAKEN is held.
        unsafe {
            (*addr_of_mut!(ENCODER)).write(bytes, |encoded| {
                let _ = (*addr_of_mut!(FRAME_BUF)).extend_from_slice(encoded);
            });
        }
    }
}
