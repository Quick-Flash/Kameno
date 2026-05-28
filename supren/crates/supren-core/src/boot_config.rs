/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/// Overclock preset: a named (freq, voltage) pair guaranteed to be safe.
/// Stored as a single u8 in settings. Maps to a BootConfig at firmware boot.
#[derive(
    Copy,
    Clone,
    Debug,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    postcard::experimental::max_size::MaxSize,
    supren_protocol::Protocol,
)]
#[repr(u8)]
pub enum OverclockPreset {
    Mhz150 = 0, // 150 MHz, V1_10 — stock RP2350 speed
    Mhz200 = 1, // 200 MHz, V1_15 — mild overclock
    Mhz250 = 2, // 250 MHz, V1_15 — moderate overclock
    Mhz275 = 3, // 275 MHz, V1_20 — aggressive overclock
}

impl OverclockPreset {
    pub const fn freq_mhz(self) -> u16 {
        match self {
            Self::Mhz150 => 150,
            Self::Mhz200 => 200,
            Self::Mhz250 => 250,
            Self::Mhz275 => 275,
        }
    }

    /// Index into the embassy-rp CoreVoltage enum (V0_55=0 .. V1_30=15).
    pub const fn voltage_index(self) -> u8 {
        match self {
            Self::Mhz150 => 11, // V1_10
            Self::Mhz200 => 12, // V1_15
            Self::Mhz250 => 12, // V1_15
            Self::Mhz275 => 13, // V1_20
        }
    }
}
