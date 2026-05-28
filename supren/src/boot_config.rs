/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::sync::atomic::{AtomicBool, Ordering};

use embassy_rp::clocks::CoreVoltage;
use embassy_rp::flash::{Async, Flash};
use embassy_rp::peripherals::FLASH;
use supren_core::OverclockPreset;

include!(concat!(env!("OUT_DIR"), "/storage_config.rs"));

const BOOT_CONFIG_MAGIC: u32 = 0x53555052; // "SUPR"
const BOOT_CONFIG_VERSION: u16 = 1;
const FLASH_PAGE_SIZE: usize = 4096;

// A/B slots for redundancy — both fit within the single 4K boot config page.
const OFFSET_A: u32 = BOOT_CONFIG_OFFSET;
const OFFSET_B: u32 = BOOT_CONFIG_OFFSET + core::mem::size_of::<BootConfig>() as u32;

const _: () = {
    assert!(
        core::mem::size_of::<BootConfig>() * 2 <= BOOT_CONFIG_SIZE,
        "Dual BootConfig (A+B) exceeds BOOT_CONFIG_SIZE"
    );
};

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

impl BootConfig {
    fn from_preset(preset: OverclockPreset) -> Self {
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

    pub fn core_voltage_enum(&self) -> CoreVoltage {
        core_voltage_from_index(self.core_voltage)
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

fn core_voltage_from_index(idx: u8) -> CoreVoltage {
    match idx {
        0 => CoreVoltage::V0_55,
        1 => CoreVoltage::V0_60,
        2 => CoreVoltage::V0_65,
        3 => CoreVoltage::V0_70,
        4 => CoreVoltage::V0_75,
        5 => CoreVoltage::V0_80,
        6 => CoreVoltage::V0_85,
        7 => CoreVoltage::V0_90,
        8 => CoreVoltage::V0_95,
        9 => CoreVoltage::V1_00,
        10 => CoreVoltage::V1_05,
        11 => CoreVoltage::V1_10,
        12 => CoreVoltage::V1_15,
        13 => CoreVoltage::V1_20,
        14 => CoreVoltage::V1_25,
        15 => CoreVoltage::V1_30,
        _ => CoreVoltage::V1_10,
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

static BOOT_CONFIG_VALID: AtomicBool = AtomicBool::new(false);

fn read_boot_config_raw() -> BootConfig {
    let base = embassy_rp::flash::FLASH_BASE as usize;
    let config_a =
        unsafe { core::ptr::read_volatile((base + OFFSET_A as usize) as *const BootConfig) };
    if config_a.is_valid() {
        return config_a;
    }
    let config_b =
        unsafe { core::ptr::read_volatile((base + OFFSET_B as usize) as *const BootConfig) };
    if config_b.is_valid() {
        return config_b;
    }
    BootConfig::from_preset(OverclockPreset::Mhz200)
}

/// Read boot config before embassy init. Call once at the start of main().
pub fn read_boot_config() -> BootConfig {
    let cfg = read_boot_config_raw();
    BOOT_CONFIG_VALID.store(cfg.is_valid(), Ordering::Relaxed);
    cfg
}

pub async fn write_boot_config_for_preset(
    flash: &mut Flash<'static, FLASH, Async, { FLASH_SIZE }>,
    preset: OverclockPreset,
) -> Result<(), embassy_rp::flash::Error> {
    use embedded_storage_async::nor_flash::NorFlash;

    let config = BootConfig::from_preset(preset);
    let cfg_size = core::mem::size_of::<BootConfig>();

    // Both slots must land in a single flash.write() call — blocking_write pads
    // any sub-page write to the enclosing 256-byte page. Writing to two offsets
    // within the same 256-byte page via separate calls programs that page twice
    // without an intervening erase, which is undefined behavior on NOR flash
    // (chip can hang with WIP bit stuck). A single 48-byte write covers both
    // slots in one page program.
    let mut buf = [0xFFu8; core::mem::size_of::<BootConfig>() * 2];
    unsafe {
        core::ptr::copy_nonoverlapping(
            &config as *const BootConfig as *const u8,
            buf.as_mut_ptr(),
            cfg_size,
        );
        core::ptr::copy_nonoverlapping(
            &config as *const BootConfig as *const u8,
            buf.as_mut_ptr().add(cfg_size),
            cfg_size,
        );
    }

    flash
        .erase(
            BOOT_CONFIG_OFFSET,
            BOOT_CONFIG_OFFSET + FLASH_PAGE_SIZE as u32,
        )
        .await?;
    // Single write: A at offset 0, B at offset cfg_size — one 256-byte page program.
    flash.write(OFFSET_A, &buf).await?;
    BOOT_CONFIG_VALID.store(true, Ordering::Relaxed);
    Ok(())
}

/// Called after any Set/SetMultiple: syncs boot config region if preset changed.
pub async fn sync_boot_config_if_needed() {
    let preset = crate::boards::get_cached_global_settings().overclock_preset;
    let current = read_boot_config_raw();
    if current.matches_preset(preset) {
        return;
    }
    crate::tasks::storage::write_boot_config(preset).await;
}
