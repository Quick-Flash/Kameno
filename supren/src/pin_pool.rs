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

// ── Runtime pin-selection macros ─────────────────────────────────────────────
//
// These work with `PinPool` and the typed `Option<Peri<PIN_n>>` token pattern
// used in board `init_and_spawn`. They carry no Feather-specific knowledge and
// are reusable for any RP2350 board that does runtime peripheral selection.

/// Bind each listed pin as a typed `Option<Peri<PIN_n>>` local. Whichever
/// consumer claims it first gets it; everything still `Some` afterwards is
/// swept into the GPIO pool via [`reclaim_into_pool!`].
#[macro_export]
macro_rules! pin_options {
    ($p:ident, [ $($name:ident => $pin:ident),+ $(,)? ]) => {
        $( let mut $name = Some($p.$pin); )+
    };
}

/// Claim a plain-GPIO `Output` from the pool: try the configured pin, else the
/// default. Panics only if both are already taken (a self-conflicting config).
#[macro_export]
macro_rules! claim_output {
    ($pool:expr, $sel:expr, default $d:literal, $level:expr) => {
        Output::new(
            $pool
                .take($sel)
                .or_else(|| $pool.take($d))
                .expect("gpio pin pool exhausted (conflicting pin assignment)"),
            $level,
        )
    };
}

/// Claim a plain-GPIO `Input` from the pool. See [`claim_output!`] for the
/// fallback behaviour.
#[macro_export]
macro_rules! claim_input {
    ($pool:expr, $sel:expr, default $d:literal, $pull:expr) => {
        Input::new(
            $pool
                .take($sel)
                .or_else(|| $pool.take($d))
                .expect("gpio pin pool exhausted (conflicting pin assignment)"),
            $pull,
        )
    };
}

/// Select the WS2812 data pin from the typed `Option` tokens for an
/// already-built PIO common/state-machine/program.
#[macro_export]
macro_rules! ws2812_take_pin {
    ($variant:ident, $common:expr, $sm:expr, $dma:expr, $irq:expr, $prog:expr,
     $sel:expr, default $dopt:ident, [ $($lit:literal => $opt:ident),+ $(,)? ]) => {
        match $sel {
            $(
                $lit => match $opt.take() {
                    Some(__pin) => AnyWs2812::$variant(PioWs2812::new($common, $sm, $dma, $irq, __pin, $prog)),
                    None => AnyWs2812::$variant(PioWs2812::new($common, $sm, $dma, $irq,
                        $dopt.take().expect("neopixel default pin unavailable"), $prog)),
                },
            )+
            _ => AnyWs2812::$variant(PioWs2812::new($common, $sm, $dma, $irq,
                $dopt.take().expect("neopixel default pin unavailable"), $prog)),
        }
    };
}

/// Build the `AnyWs2812` for the selected PIO instance and data pin.
#[macro_export]
macro_rules! build_neopixel {
    ($p:ident, $irq:expr, $dma:ident, pio = $pio_sel:expr, data = $data_sel:expr,
     default $dopt:ident, [ $($lit:literal => $opt:ident),+ $(,)? ]) => {
        match $pio_sel {
            1 => {
                let Pio { mut common, sm0, .. } = Pio::new($p.PIO1, $irq);
                let program = PioWs2812Program::new(&mut common);
                $crate::ws2812_take_pin!(Pio1, &mut common, sm0, $p.$dma, $irq, &program,
                    $data_sel, default $dopt, [ $($lit => $opt),+ ])
            }
            2 => {
                let Pio { mut common, sm0, .. } = Pio::new($p.PIO2, $irq);
                let program = PioWs2812Program::new(&mut common);
                $crate::ws2812_take_pin!(Pio2, &mut common, sm0, $p.$dma, $irq, &program,
                    $data_sel, default $dopt, [ $($lit => $opt),+ ])
            }
            _ => {
                let Pio { mut common, sm0, .. } = Pio::new($p.PIO0, $irq);
                let program = PioWs2812Program::new(&mut common);
                $crate::ws2812_take_pin!(Pio0, &mut common, sm0, $p.$dma, $irq, &program,
                    $data_sel, default $dopt, [ $($lit => $opt),+ ])
            }
        }
    };
}

/// Constructs a `Pwm` output on the given slice/pin for channel `a` or `b`.
#[macro_export]
macro_rules! pwm_output {
    (a, $slice:expr, $pin:expr, $cfg:expr) => {
        Pwm::new_output_a($slice, $pin, $cfg)
    };
    (b, $slice:expr, $pin:expr, $cfg:expr) => {
        Pwm::new_output_b($slice, $pin, $cfg)
    };
}

/// Select the backlight PWM pin from the typed `Option` tokens. Each pin maps
/// to a fixed PWM slice + channel (`a`/`b`), so the arms carry all three. A pin
/// already taken by a bus (or an unknown value) falls back to the default,
/// exactly like [`ws2812_take_pin!`]. `$cfg` is consumed once (only one arm
/// runs).
#[macro_export]
macro_rules! build_backlight {
    ($p:ident, $sel:expr, $cfg:expr,
     default ($dslice:ident, $dopt:ident, $dch:ident),
     [ $($lit:literal => ($slice:ident, $opt:ident, $ch:ident)),+ $(,)? ]) => {
        match $sel {
            $(
                $lit => match $opt.take() {
                    Some(__pin) => $crate::pwm_output!($ch, $p.$slice, __pin, $cfg),
                    None => $crate::pwm_output!(
                        $dch, $p.$dslice,
                        $dopt.take().expect("backlight default pin unavailable"), $cfg),
                },
            )+
            _ => $crate::pwm_output!(
                $dch, $p.$dslice,
                $dopt.take().expect("backlight default pin unavailable"), $cfg),
        }
    };
}

/// Sweep any still-unclaimed typed pin token into the GPIO pool, erased to
/// `AnyPin`. Tokens a bus already took are `None` and silently skipped.
#[macro_export]
macro_rules! reclaim_into_pool {
    ($pool:expr, [ $($n:literal => $opt:ident),+ $(,)? ]) => {
        $( if let Some(__pin) = $opt.take() { $pool.insert($n, __pin.into()); } )+
    };
}
