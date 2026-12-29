/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Host protocol link over USB-Serial-JTAG (the board's "USB" port, GPIO24
//! D- / GPIO25 D+). Async read and write.
//!
//! The FIFO is one register (`EP1`) for both directions. A read on one core
//! and a write on the other at the same moment ended in a store access fault
//! on `EP1` (seen while a WebUSB host streamed an upload), so every FIFO
//! access takes [`fifo`], and the halves poll the FIFO state on a timer
//! instead of esp-hal's interrupt futures (whose FIFO access would be
//! outside the lock). The controller drops output when
//! no host reads it, so a write that stalls for [`WRITE_TIMEOUT`] drops its
//! data and later writes are dropped at once until the host sends a byte
//! again.

use core::sync::atomic::{AtomicBool, Ordering};

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::mutex::Mutex;
use embassy_time::{Duration, Instant, Timer};
use esp_hal::Async;
use esp_hal::peripherals::{GPIO24, GPIO25, USB_DEVICE};
use esp_hal::usb::usb_serial_jtag::{Config, UsbSerialJtag, UsbSerialJtagRx, UsbSerialJtagTx};

/// How long one packet may wait for the host before the link counts as stalled.
const WRITE_TIMEOUT: Duration = Duration::from_millis(50);

/// esp-hal marks `Async` `!Send` (`PhantomData<*const ()>`); the halves only
/// touch the USB registers and an `AtomicWaker`, so any core may use them.
struct Half<T>(T);
// SAFETY: see above; each half is used through its mutex by one task at a time.
unsafe impl<T> Send for Half<T> {}

static RX: Mutex<CriticalSectionRawMutex, Option<Half<UsbSerialJtagRx<'static, Async>>>> = Mutex::new(None);
static TX: Mutex<CriticalSectionRawMutex, Option<Half<UsbSerialJtagTx<'static, Async>>>> = Mutex::new(None);
/// A write timed out and the host has not sent anything since.
static STALLED: AtomicBool = AtomicBool::new(false);
/// How often the halves check the FIFO while waiting.
const POLL: Duration = Duration::from_micros(250);

/// Run `f` with no other FIFO access on either core.
fn fifo<R>(f: impl FnOnce() -> R) -> R {
    critical_section::with(|_| f())
}

/// Take the peripheral and split it into the read and write halves.
pub(crate) fn install(usb: USB_DEVICE<'static>, dp: GPIO25<'static>, dm: GPIO24<'static>) {
    match UsbSerialJtag::new(usb, dp, dm, Config::default()) {
        Ok(jtag) => {
            let (rx, tx) = jtag.into_async().split();
            // Uncontended: nothing else runs yet.
            if let Ok(mut slot) = RX.try_lock() {
                *slot = Some(Half(rx));
            }
            if let Ok(mut slot) = TX.try_lock() {
                *slot = Some(Half(tx));
            }
        }
        Err(e) => log::warn!("usb: USB-Serial-JTAG init failed: {:?}", e),
    }
}

/// 0 if the link is up, nonzero if `install` failed.
pub fn cdc_init() -> i32 {
    match RX.try_lock() {
        Ok(slot) if slot.is_some() => 0,
        _ => -1,
    }
}

/// Wait for bytes from the host. Cancellation safe. Returns 0 only if `buf` is empty.
pub async fn read(buf: &mut [u8]) -> usize {
    if buf.is_empty() {
        return 0;
    }
    let mut guard = RX.lock().await;
    let Some(Half(rx)) = guard.as_mut() else { return core::future::pending().await };
    loop {
        let n = fifo(|| rx.read_buffered(buf).unwrap_or(0));
        if n > 0 {
            STALLED.store(false, Ordering::Relaxed);
            return n;
        }
        Timer::after(POLL).await;
    }
}

/// As [`read`], for a stream of megabytes: takes all that has arrived, and
/// while nothing has, yields to other tasks instead of sleeping (the FIFO
/// holds 64 bytes, which a sleep of [`POLL`] would limit to 256 KB/s).
pub async fn read_bulk(buf: &mut [u8]) -> usize {
    let mut guard = RX.lock().await;
    let Some(Half(rx)) = guard.as_mut() else { return core::future::pending().await };
    loop {
        let mut n = 0;
        while let Some(rest) = buf.get_mut(n..).filter(|rest| !rest.is_empty()) {
            match fifo(|| rx.read_buffered(rest).unwrap_or(0)) {
                0 => break,
                got => n += got,
            }
        }
        if n > 0 || buf.is_empty() {
            return n;
        }
        embassy_futures::yield_now().await;
    }
}

/// Send `data` to the host. Drops it if the host is not reading.
pub async fn write_all(mut data: &[u8]) {
    if STALLED.load(Ordering::Relaxed) {
        return;
    }
    let mut guard = TX.lock().await;
    let Some(Half(tx)) = guard.as_mut() else { return };
    let mut waiting_since = Instant::now();
    while !data.is_empty() {
        let n = fifo(|| if tx.write_ready() { tx.write(data).unwrap_or(0) } else { 0 });
        if n > 0 {
            data = data.get(n..).unwrap_or(&[]);
            waiting_since = Instant::now();
            continue;
        }
        if waiting_since.elapsed() > WRITE_TIMEOUT {
            STALLED.store(true, Ordering::Relaxed);
            return;
        }
        Timer::after(POLL).await;
    }
    // Send a partial packet without waiting for the host to take it.
    fifo(|| tx.try_flush());
}
