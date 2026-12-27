/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `embassy-time` driver on SYSTIMER (`now_us()`, 1 MHz ticks). Timers use
//! the executor's integrated queue; SYSTIMER alarm 0 fires the earliest
//! deadline. The interrupt binds to the core that calls `init`.

use core::cell::RefCell;
use core::task::Waker;

use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_time_driver::Driver;
use embassy_time_queue_utils::Queue;
use esp_hal::interrupt::{InterruptHandler, Priority};
use esp_hal::time::Duration;
use esp_hal::timer::Timer;
use esp_hal::timer::systimer::Alarm;

struct P4TimeDriver {
    queue: Mutex<CriticalSectionRawMutex, RefCell<Queue>>,
    alarm: Mutex<CriticalSectionRawMutex, RefCell<Option<Alarm<'static>>>>,
}

embassy_time_driver::time_driver_impl!(static DRIVER: P4TimeDriver = P4TimeDriver {
    queue: Mutex::new(RefCell::new(Queue::new())),
    alarm: Mutex::new(RefCell::new(None)),
});

impl P4TimeDriver {
    /// Arm the alarm for `at`. Returns `false` if `at` already passed, so
    /// the caller must process the queue again.
    #[esp_hal::ram]
    fn set_alarm(&self, at: u64) -> bool {
        if at == u64::MAX {
            self.alarm.lock(|alarm| {
                if let Some(alarm) = alarm.borrow().as_ref() {
                    alarm.enable_interrupt(false);
                }
            });
            return true;
        }
        let now = self.now();
        if at <= now {
            return false;
        }
        // Stay far below the comparator's 52-bit range; the handler re-arms.
        let delta = (at - now).min(1 << 40);
        self.alarm.lock(|alarm| {
            if let Some(alarm) = alarm.borrow().as_ref() {
                alarm.enable_auto_reload(false);
                let _ = alarm.load_value(Duration::from_micros(delta));
                alarm.clear_interrupt();
                alarm.enable_interrupt(true);
                alarm.start();
            }
        });
        true
    }

    /// Wake everything due and re-arm for the next deadline.
    #[esp_hal::ram]
    fn service(&self, queue: &mut Queue) {
        let mut next = queue.next_expiration(self.now());
        while !self.set_alarm(next) {
            next = queue.next_expiration(self.now());
        }
    }
}

impl Driver for P4TimeDriver {
    #[esp_hal::ram]
    fn now(&self) -> u64 {
        crate::now_us()
    }

    #[esp_hal::ram]
    fn schedule_wake(&self, at: u64, waker: &Waker) {
        self.queue.lock(|queue| {
            let mut queue = queue.borrow_mut();
            if queue.schedule_wake(at, waker) {
                self.service(&mut queue);
            }
        });
    }
}

#[esp_hal::ram]
extern "C" fn alarm_fired() {
    DRIVER.alarm.lock(|alarm| {
        if let Some(alarm) = alarm.borrow().as_ref() {
            alarm.clear_interrupt();
        }
    });
    DRIVER.queue.lock(|queue| DRIVER.service(&mut queue.borrow_mut()));
}

/// Take the alarm and bind its interrupt to the calling core. Call once,
/// before any timer is used.
pub fn init(alarm: Alarm<'static>) {
    alarm.set_interrupt_handler(InterruptHandler::new(alarm_fired, Priority::Priority1));
    DRIVER.alarm.lock(|slot| *slot.borrow_mut() = Some(alarm));
}
