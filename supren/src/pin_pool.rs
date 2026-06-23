/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Runtime GPIO pin allocator.
//!
//! `embassy_rp::gpio::{Input, Output}` accept a type-erased [`AnyPin`], and every
//! RP2350 GPIO can be muxed to SIO (plain in/out), so *any* pin is a valid plain-GPIO
//! pin — unlike bus/function pins, whose silicon mux limits them to specific pins.
//!
//! That lets us assign plain-GPIO lines (display cs/dc/reset, MCP23017 inta/intb,
//! DFPlayer busy, …) to any pin at runtime without `unsafe`: move the real `Peri`
//! tokens for the board's free pins into the pool once (each named exactly once, so
//! the borrow checker is satisfied), then [`PinPool::take`] hands one out by its
//! runtime pin number. The pool replaces the move-once compile-time disjointness with
//! a runtime single-use check (`take` yields `None` if the pin was already claimed),
//! which is what lets several lines share one pool of candidate pins — something six
//! separate `match` statements can't do, since each would have to name the same pin.
//!
//! Bus/function pins are deliberately *not* pooled: their constructors require the
//! per-instance pin traits (`ClkPin<SPI0>`, …), which both prove the pin can route to
//! that function and select the correct `funcsel`. Erasing them to `AnyPin` would
//! discard that check and risk a silent mis-mux, so those stay on type-checked menus.

use embassy_rp::Peri;
use embassy_rp::gpio::AnyPin;

/// RP2350A exposes GPIO0..=GPIO29.
const PIN_COUNT: usize = 30;

/// A boot-time pool of type-erased GPIO pins, indexed by pin number.
pub struct PinPool {
    pins: [Option<Peri<'static, AnyPin>>; PIN_COUNT],
}

impl PinPool {
    /// An empty pool. Populate it with [`PinPool::insert`] (or the `pin_pool!` macro).
    pub const fn new() -> Self {
        Self {
            pins: [const { None }; PIN_COUNT],
        }
    }

    /// Place a pin token into the pool at its own GPIO number. Out-of-range numbers
    /// are ignored.
    pub fn insert(&mut self, n: usize, pin: Peri<'static, AnyPin>) {
        if let Some(slot) = self.pins.get_mut(n) {
            *slot = Some(pin);
        }
    }

    /// Take the pin numbered `n`, if it is in the pool and not already claimed.
    /// Returns `None` for an unknown/out-of-range number or a double-claim.
    pub fn take(&mut self, n: u8) -> Option<Peri<'static, AnyPin>> {
        self.pins.get_mut(n as usize).and_then(Option::take)
    }
}

impl Default for PinPool {
    fn default() -> Self {
        Self::new()
    }
}
