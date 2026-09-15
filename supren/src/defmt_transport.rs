/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![cfg(feature = "defmt-over-usb")]

use core::ptr::addr_of_mut;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use defmt::Encoder;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;

pub static LOG_CHANNEL: Channel<CriticalSectionRawMutex, heapless::Vec<u8, 256>, 16> =
    Channel::new();

static DROPPED_FRAMES: AtomicU32 = AtomicU32::new(0);
#[cfg(feature = "diagnostics")]
pub fn dropped_frames() -> u32 {
    DROPPED_FRAMES.load(Ordering::Relaxed)
}
// Updated only under the existing logger critical section.
static mut FRAME_OVERFLOW: bool = false;
static TAKEN: AtomicBool = AtomicBool::new(false);

// Safety: only accessed while a critical section is held (acts as a mutex
// across cores and interrupts).
static mut CS_RESTORE: critical_section::RestoreState = critical_section::RestoreState::invalid();
static mut ENCODER: Encoder = Encoder::new();
static mut FRAME_BUF: heapless::Vec<u8, 256> = heapless::Vec::new();

#[defmt::global_logger]
struct UsbLogger;

unsafe impl defmt::Logger for UsbLogger {
    fn acquire() {
        // SAFETY: paired with the corresponding `critical_section::release()`
        // in `release()` below. This disables interrupts (and takes a
        // hardware spinlock across cores), which is required: without it, an
        // interrupt handler that itself logs (e.g. the UART break-error
        // handler) could preempt this critical section, fail the old
        // CAS-based lock, and busy-spin forever — the holder it's waiting on
        // can never resume to release the lock, deadlocking the core.
        let restore = unsafe { critical_section::acquire() };

        if TAKEN.load(Ordering::Relaxed) {
            panic!("defmt logger taken reentrantly");
        }
        TAKEN.store(true, Ordering::Relaxed);

        // SAFETY: critical section held — exclusive access to the statics below.
        unsafe {
            *addr_of_mut!(CS_RESTORE) = restore;
            (*addr_of_mut!(FRAME_BUF)).clear();
            *addr_of_mut!(FRAME_OVERFLOW) = false;
            (*addr_of_mut!(ENCODER)).start_frame(|bytes| {
                if (*addr_of_mut!(FRAME_BUF)).extend_from_slice(bytes).is_err() {
                    *addr_of_mut!(FRAME_OVERFLOW) = true;
                }
            });
        }
    }

    unsafe fn flush() {}

    unsafe fn release() {
        // SAFETY: called after acquire(), critical section is held.
        unsafe {
            (*addr_of_mut!(ENCODER)).end_frame(|bytes| {
                if (*addr_of_mut!(FRAME_BUF)).extend_from_slice(bytes).is_err() {
                    *addr_of_mut!(FRAME_OVERFLOW) = true;
                }
            });
            let buf = &*addr_of_mut!(FRAME_BUF);
            let dropped = *addr_of_mut!(FRAME_OVERFLOW)
                || (!buf.is_empty() && LOG_CHANNEL.try_send(buf.clone()).is_err());
            if dropped {
                // Logger already serializes writers; avoid atomic RMW.
                DROPPED_FRAMES.store(
                    DROPPED_FRAMES.load(Ordering::Relaxed).wrapping_add(1),
                    Ordering::Relaxed,
                );
            }
            (*addr_of_mut!(FRAME_BUF)).clear();

            TAKEN.store(false, Ordering::Relaxed);
            let restore = *addr_of_mut!(CS_RESTORE);
            critical_section::release(restore);
        }
    }

    unsafe fn write(bytes: &[u8]) {
        // SAFETY: called between acquire() and release(), critical section is held.
        unsafe {
            (*addr_of_mut!(ENCODER)).write(bytes, |encoded| {
                if (*addr_of_mut!(FRAME_BUF))
                    .extend_from_slice(encoded)
                    .is_err()
                {
                    *addr_of_mut!(FRAME_OVERFLOW) = true;
                }
            });
        }
    }
}
