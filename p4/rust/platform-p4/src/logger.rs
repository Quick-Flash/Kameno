/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `log` backend on USB-Serial-JTAG (`esp-println`). Each record is
//! formatted as `I (1234) target: message`, with the time in milliseconds
//! since boot, and printed in one call so the two cores' lines do not
//! interleave.

use log::{Level, LevelFilter, Log, Metadata, Record};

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
        esp_println::println!(
            "{} ({}) {}: {}",
            level,
            crate::now_us() / 1000,
            record.target(),
            record.args()
        );
    }

    fn flush(&self) {}
}

/// Install the logger at `Info`. Call once, before any logging.
pub fn init() {
    let _ = log::set_logger(&LOGGER);
    log::set_max_level(LevelFilter::Info);
}
