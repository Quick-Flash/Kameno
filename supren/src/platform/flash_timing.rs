/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Flash (QMI window 0) read setup for the W25Q64JV-IQ.
//!
//! The bootrom leaves a generic Quad I/O (`EBh`) read that re-sends the
//! command byte on every burst, at `clkdiv` 3 / `rxdelay` 2. This switches
//! to continuous-read mode, longer bursts and, optionally, a faster clock.
//! For a faster clock, every `rxdelay` is tried; one passes if the first
//! `CHECK_BYTES` of flash read back identically. The middle of the widest
//! passing run is kept (margin on both sides). If none pass, the bootrom's
//! clock stays, with the protocol changes. The vendored embassy-rp restores this setup
//! after every flash write (see its SUPREN_PATCHES.md). `DIAG flash` in
//! diagnostics builds reads back what is live.

use core::sync::atomic::{AtomicU8, Ordering};

use embassy_rp::flash::{XipReadConfig, try_xip_read_config};

/// Skip the `EBh` command byte after the first read: mode bits `0xA0`
/// keep the flash in continuous-read mode between bursts.
const CONTINUOUS_READ: bool = true;
const MODE_CONTINUOUS: u32 = 0xA0;
/// Chip-select hold after a burst, in 64-cycle units (0-3). Longer lets
/// sequential cache refills continue the same burst.
const COOLDOWN: u32 = 3;
/// Burst break boundary: 0 = none (NOR reads need no page breaks).
const PAGEBREAK: u32 = 0;
/// Flash SCK = clk_sys / CLKDIV; `None` keeps the bootrom's. The part is
/// rated 133 MHz: 2 at 276 MHz is 138 MHz, a slight overclock.
const CLKDIV: Option<u32> = Some(2);
/// Flash compared before/after applying; covers the start of the firmware.
const CHECK_BYTES: usize = 64 * 1024;

const TIMING_COOLDOWN_PAGEBREAK: u32 = 0xF << 28;
const TIMING_RXDELAY_CLKDIV: u32 = 0x7FF;
const RFMT_PREFIX_LEN_8: u32 = 1 << 12;
const RFMT_SUFFIX_LEN: u32 = 0b11 << 14;
const RFMT_SUFFIX_LEN_8: u32 = 0b10 << 14;

/// Outcome of `apply`, for `DIAG flash`.
pub const NOT_APPLIED: u8 = 0;
pub const KEPT: u8 = 1;
pub const REVERTED: u8 = 2;
pub static STATUS: AtomicU8 = AtomicU8::new(NOT_APPLIED);
/// Bit `n` set = `rxdelay` `n` read back correctly at `CLKDIV`.
pub static RXDELAY_PASSES: AtomicU8 = AtomicU8::new(0);

/// Call once on core 0 after clock init, before core 1 starts.
pub fn apply() {
    let mut cfg = XipReadConfig::current();
    cfg.timing = (cfg.timing & !TIMING_COOLDOWN_PAGEBREAK) | COOLDOWN << 30 | PAGEBREAK << 28;
    // Continuous mode needs the 8-bit mode suffix the bootrom's EBh setup
    // already sends; otherwise leave the read format alone.
    if CONTINUOUS_READ && cfg.rfmt & RFMT_SUFFIX_LEN == RFMT_SUFFIX_LEN_8 {
        cfg.rcmd = (cfg.rcmd & 0xff) | MODE_CONTINUOUS << 8;
        cfg.rfmt &= !RFMT_PREFIX_LEN_8;
    }
    // Only fails when called from core 1.
    if !try_xip_read_config(cfg, CHECK_BYTES).unwrap_or(false) {
        STATUS.store(REVERTED, Ordering::Relaxed);
        return;
    }
    STATUS.store(KEPT, Ordering::Relaxed);

    let Some(clkdiv) = CLKDIV else { return };
    let with_rxdelay = |rxdelay: u32| (cfg.timing & !TIMING_RXDELAY_CLKDIV) | rxdelay << 8 | clkdiv;
    let mut passes = 0u8;
    for rxdelay in 1..=7 {
        let trial = XipReadConfig {
            timing: with_rxdelay(rxdelay),
            ..cfg
        };
        if try_xip_read_config(trial, CHECK_BYTES).unwrap_or(false) {
            passes |= 1 << rxdelay;
        }
    }
    RXDELAY_PASSES.store(passes, Ordering::Relaxed);
    let chosen = match widest_run_middle(passes) {
        Some(rxdelay) => XipReadConfig {
            timing: with_rxdelay(rxdelay),
            ..cfg
        },
        None => cfg,
    };
    let _ = try_xip_read_config(chosen, CHECK_BYTES);
}

/// Middle bit of the longest run of set bits in `mask`.
fn widest_run_middle(mask: u8) -> Option<u32> {
    let (mut best_start, mut best_len) = (0, 0);
    let mut start = 0;
    for bit in 0..=8 {
        if bit < 8 && mask & (1 << bit) != 0 {
            continue;
        }
        if bit - start > best_len {
            (best_start, best_len) = (start, bit - start);
        }
        start = bit + 1;
    }
    (best_len > 0).then_some(best_start + best_len / 2)
}
