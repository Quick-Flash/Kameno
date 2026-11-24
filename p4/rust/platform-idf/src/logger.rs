/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `log` backend on the ESP-IDF console (UART0 through the CH341 bridge).
//! Each record is formatted into a stack buffer and written in one call, so
//! lines from the two cores do not interleave mid-line.

use core::fmt::Write;

use crate::ffi;

/// Longest formatted record; longer ones are truncated.
const LINE: usize = 256;

struct Line {
    buf: [u8; LINE],
    len: usize,
}

impl Write for Line {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let room = LINE - self.len;
        let take = s.len().min(room);
        if let (Some(dst), Some(src)) = (
            self.buf.get_mut(self.len..self.len + take),
            s.as_bytes().get(..take),
        ) {
            dst.copy_from_slice(src);
            self.len += take;
        }
        Ok(())
    }
}

struct IdfLogger;

static LOGGER: IdfLogger = IdfLogger;

impl log::Log for IdfLogger {
    fn enabled(&self, _metadata: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        let mut line = Line { buf: [0; LINE], len: 0 };
        let _ = write!(line, "{}: {}", record.target(), record.args());
        let level = match record.level() {
            log::Level::Error => 1,
            log::Level::Warn => 2,
            log::Level::Info => 3,
            log::Level::Debug => 4,
            log::Level::Trace => 5,
        };
        // SAFETY: pointer and length describe the initialized prefix.
        unsafe { ffi::supren_log_write(level, line.buf.as_ptr(), line.len) };
    }

    fn flush(&self) {}
}

/// Install the logger. Call once, before any logging.
pub fn init(level: log::LevelFilter) {
    let _ = log::set_logger(&LOGGER);
    log::set_max_level(level);
}

/// Format into a stack line (used by the panic handler).
pub(crate) fn format(args: core::fmt::Arguments<'_>, out: impl FnOnce(&[u8])) {
    let mut line = Line { buf: [0; LINE], len: 0 };
    let _ = line.write_fmt(args);
    out(line.buf.get(..line.len).unwrap_or(&[]));
}
