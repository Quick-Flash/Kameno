/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Settings shared by every Kameno screen, whatever its board. Boards add
//! their own with `extend_registry!` (`base = frame_settings`),
//! as the RP2350 radio does on `kameno_core::settings`. The radio's stick,
//! trim, channel-map, overclock and profile settings have no meaning here.

#![no_std]

// The registry lives at the crate root: the code `extend_registry!`
// generates names its items as `$crate::...`.
use kameno_settings_macros::define_settings;

/// Stored-layout version: a mismatch erases the settings region on boot.
/// Appending a field needs no bump; reordering, removing or retyping does.
/// Starts at 100 so a board that ran the radio registry (version 4) resets.
pub const VERSION: u16 = 100;

define_settings! {
    pub struct GlobalSettings {
        #[readonly]
        version: u16 = VERSION,
        /// Speaker volume, percent.
        volume: u8 = 25 in 0..=100,
        /// Screen brightness, percent.
        backlight: u8 = 80 in 5..=100,
    }

    registry {
        global_settings: GlobalSettings,
    }
}
