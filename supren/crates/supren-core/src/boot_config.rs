/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

const BOOT_CONFIG_MAGIC: u32 = 0x53555052; // "SUPR"
const BOOT_CONFIG_VERSION: u16 = 1;

#[repr(C, align(4))]
#[derive(Debug, Clone, Copy)]
pub struct BootConfig {
    magic: u32,
    version: u16,
    cpu_freq_mhz: u16,
    core_voltage: u8,
    _reserved: [u8; 11],
    checksum: u32,
}

/// Flash bytes consumed by the boot config region: two BootConfig slots (A + B).
pub const ESTIMATED_BOOT_CONFIG_USAGE: usize = core::mem::size_of::<BootConfig>() * 2;

impl BootConfig {
    pub fn from_preset(preset: OverclockPreset) -> Self {
        let mut cfg = Self {
            magic: BOOT_CONFIG_MAGIC,
            version: BOOT_CONFIG_VERSION,
            cpu_freq_mhz: preset.freq_mhz(),
            core_voltage: preset.voltage_index(),
            _reserved: [0u8; 11],
            checksum: 0,
        };
        cfg.checksum = cfg.calculate_checksum();
        cfg
    }

    pub fn is_valid(&self) -> bool {
        self.magic == BOOT_CONFIG_MAGIC
            && self.version == BOOT_CONFIG_VERSION
            && self.checksum == self.calculate_checksum()
    }

    pub fn matches_preset(&self, preset: OverclockPreset) -> bool {
        self.is_valid()
            && self.cpu_freq_mhz == preset.freq_mhz()
            && self.core_voltage == preset.voltage_index()
    }

    pub fn cpu_freq_hz(&self) -> u32 {
        self.cpu_freq_mhz as u32 * 1_000_000
    }

    pub fn core_voltage_index(&self) -> u8 {
        self.core_voltage
    }

    fn calculate_checksum(&self) -> u32 {
        let bytes = unsafe {
            core::slice::from_raw_parts(
                self as *const Self as *const u8,
                core::mem::size_of::<Self>() - 4,
            )
        };
        crc32(bytes)
    }
}

fn crc32(data: &[u8]) -> u32 {
    const POLY: u32 = 0xEDB88320;
    let mut crc = 0xFFFFFFFFu32;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ POLY
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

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
