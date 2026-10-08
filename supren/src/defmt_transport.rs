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
// Nested frames are discarded until matching releases unwind this depth.
// Accessed only while the outer logger critical section is held.
static mut REENTRANT_DROP_DEPTH: u32 = 0;

#[defmt::global_logger]
struct UsbLogger;

unsafe impl defmt::Logger for UsbLogger {
    fn acquire() {
        // SAFETY: every acquired token is released exactly once: nested tokens
        // immediately below, outer token in `release()`. This serializes access
        // to the shared encoder across cores and prevents local interrupt logs
        // from deadlocking on a lock held by interrupted code.
        let restore = unsafe { critical_section::acquire() };

        if TAKEN.load(Ordering::Relaxed) {
            // This is a nested critical section on the owning core. Record
            // nested frames as discarded, then restore the outer lock state;
            // their write/release calls need no shared logger state.
            unsafe {
                REENTRANT_DROP_DEPTH = REENTRANT_DROP_DEPTH.saturating_add(1);
                DROPPED_FRAMES.store(
                    DROPPED_FRAMES.load(Ordering::Relaxed).wrapping_add(1),
                    Ordering::Relaxed,
                );
                critical_section::release(restore);
            }
            return;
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

    unsafe fn flush() {
        // Nested frames have already been discarded in `write`.
    }

    unsafe fn release() {
        // Nested acquire restored its critical-section token immediately, so
        // matching release only unwinds the discard depth.
        unsafe {
            if REENTRANT_DROP_DEPTH != 0 {
                REENTRANT_DROP_DEPTH -= 1;
                return;
            }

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
        // SAFETY: outer frames hold the logger critical section. Nested frames
        // are discarded without touching shared encoder state.
        unsafe {
            if REENTRANT_DROP_DEPTH != 0 {
                return;
            }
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
