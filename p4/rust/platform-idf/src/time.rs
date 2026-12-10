/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `embassy-time` driver on `esp_timer` (64-bit microseconds since boot, so
//! 1 MHz ticks, embassy-time's default rate). Timers use the executor's
//! integrated queue; one `esp_timer` one-shot fires the earliest deadline.
//! Its callback runs in the ESP timer task so it can use flash-backed code.

use core::cell::RefCell;
use core::task::Waker;

use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_time_driver::Driver;
use embassy_time_queue_utils::Queue;

use crate::ffi;

struct IdfTimeDriver {
    queue: Mutex<CriticalSectionRawMutex, RefCell<Queue>>,
}

embassy_time_driver::time_driver_impl!(static DRIVER: IdfTimeDriver = IdfTimeDriver {
    queue: Mutex::new(RefCell::new(Queue::new())),
});

impl IdfTimeDriver {
    /// Arm the alarm for `at`. Returns `false` if `at` already passed, so
    /// the caller must process the queue again.
    fn set_alarm(&self, at: u64) -> bool {
        if at == u64::MAX {
            // SAFETY: `u64::MAX` cancels; callable from any context.
            unsafe { ffi::supren_alarm_set(u64::MAX) };
            return true;
        }
        if at <= self.now() {
            return false;
        }
        // SAFETY: callable from any context.
        unsafe { ffi::supren_alarm_set(at) };
        true
    }

    /// Wake everything due and re-arm for the next deadline.
    fn service(&self, queue: &mut Queue) {
        let mut next = queue.next_expiration(self.now());
        while !self.set_alarm(next) {
            next = queue.next_expiration(self.now());
        }
    }
}

impl Driver for IdfTimeDriver {
    fn now(&self) -> u64 {
        crate::now_us()
    }

    fn schedule_wake(&self, at: u64, waker: &Waker) {
        self.queue.lock(|queue| {
            let mut queue = queue.borrow_mut();
            if queue.schedule_wake(at, waker) {
                self.service(&mut queue);
            }
        });
    }
}

/// Alarm callback from the ESP timer task.
#[unsafe(no_mangle)]
extern "C" fn supren_alarm_fired() {
    DRIVER.queue.lock(|queue| DRIVER.service(&mut queue.borrow_mut()));
}
