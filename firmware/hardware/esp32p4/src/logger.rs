/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `log` backend on UART0 (GPIO37 TX, GPIO38 RX, 115200 8N1, the board's
//! CH343 bridge). Each record is formatted as `I (1234) target: message`,
//! with the time in milliseconds since boot, into a buffer in one go so the
//! two cores' lines do not interleave.
//!
//! The UART sends ~11.5 bytes a millisecond: printing a line as it is
//! logged would stall the logging core for many milliseconds (an emulator
//! misses frames and audio). Lines wait in the buffer instead and go out as
//! the transmit FIFO has room: right away when logged, then from [`drain`].
//! A full buffer makes the logger wait for the UART, so nothing is lost.

use core::cell::RefCell;
use core::fmt::Write;

use critical_section::Mutex;
use esp_hal::peripherals::UART0;
use log::{Level, LevelFilter, Log, Metadata, Record};

/// Buffered output bytes (a power of two).
const BUFFER: usize = 4096;
/// The UART transmit FIFO's size.
const TX_FIFO: u32 = 128;

struct Buffer {
    bytes: [u8; BUFFER],
    /// Bytes written and sent so far; their difference is the backlog.
    written: usize,
    sent: usize,
}

impl Buffer {
    /// Move waiting bytes into the transmit FIFO while it has room.
    fn send(&mut self) {
        let uart = UART0::regs();
        let mut room = TX_FIFO.saturating_sub(u32::from(uart.status().read().txfifo_cnt().bits()));
        while room > 0 && self.sent != self.written {
            let byte = self.bytes[self.sent % BUFFER];
            // SAFETY: any byte value is valid for the FIFO register.
            uart.fifo().write(|w| unsafe { w.rxfifo_rd_byte().bits(byte) });
            self.sent = self.sent.wrapping_add(1);
            room -= 1;
        }
    }

    /// Send everything, waiting for the UART.
    fn flush(&mut self) {
        while self.sent != self.written {
            self.send();
        }
    }
}

impl Write for Buffer {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        for &byte in text.as_bytes() {
            while self.written.wrapping_sub(self.sent) == BUFFER {
                self.send();
            }
            self.bytes[self.written % BUFFER] = byte;
            self.written = self.written.wrapping_add(1);
        }
        Ok(())
    }
}

#[unsafe(link_section = ".bss.psram")]
static OUTPUT: Mutex<RefCell<Buffer>> = Mutex::new(RefCell::new(Buffer { bytes: [0; BUFFER], written: 0, sent: 0 }));

struct P4Logger;

static LOGGER: P4Logger = P4Logger;

impl Log for P4Logger {
    fn enabled(&self, _metadata: &Metadata) -> bool {
        true
    }

    fn log(&self, record: &Record) {
        let level = match record.level() {
            Level::Error => 'E',
            Level::Warn => 'W',
            Level::Info => 'I',
            Level::Debug => 'D',
            Level::Trace => 'V',
        };
        let now_ms = crate::now_us() / 1000;
        critical_section::with(|cs| {
            let mut output = OUTPUT.borrow_ref_mut(cs);
            let _ = writeln!(output, "{} ({}) {}: {}", level, now_ms, record.target(), record.args());
            output.send();
        });
    }

    fn flush(&self) {
        flush();
    }
}

/// Install the logger. Call once, before any logging.
pub fn init(level: LevelFilter) {
    let _ = log::set_logger(&LOGGER);
    log::set_max_level(level);
}

/// Send all logged text now, waiting for the UART (before a panic report;
/// skipped if the panic came from inside the logger).
pub fn flush() {
    critical_section::with(|cs| {
        if let Ok(mut output) = OUTPUT.borrow(cs).try_borrow_mut() {
            output.flush();
        }
    });
}

/// Keep sending logged text as the UART takes it.
#[embassy_executor::task]
pub async fn drain() {
    loop {
        critical_section::with(|cs| OUTPUT.borrow_ref_mut(cs).send());
        // About 57 bytes go out in 5 ms, under the FIFO's 128.
        embassy_time::Timer::after_millis(5).await;
    }
}
