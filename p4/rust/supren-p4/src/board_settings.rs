/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The settings registry: the frame base (`frame_settings`: volume and
//! backlight) extended with this device's own, through the same
//! `extend_registry!` the RP2350 board uses on `supren_core::settings`. It generates the protocol descriptors and dispatch, the storage
//! glue (`crate::tasks::storage`) and the combined `AppCache`.

use supren_settings_macros::extend_registry;

extend_registry! {
    base = frame_settings,
    pub struct HardwareSettings {
        /// Seconds per photo in the slideshow.
        slide_seconds: u16 = 8 in 2..=3600,
        /// Show the photo viewer at boot (1) or the status screen (0).
        start_in_photos: u8 = 1 in 0..=1,
        /// GBA picture between the on-screen controls (1) or full height
        /// under them (0).
        gba_fit: u8 = 0 in 0..=1,
    }
    registry {
        hardware_settings: HardwareSettings,
    }
}
