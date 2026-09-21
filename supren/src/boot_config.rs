/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::sync::atomic::{AtomicBool, Ordering};

use embassy_rp::clocks::CoreVoltage;
use embassy_rp::flash::{Async, Flash};
use embassy_rp::peripherals::FLASH;
use supren_core::OverclockPreset;
use supren_core::boot_config::{BootConfig, BootMode};

include!(concat!(env!("OUT_DIR"), "/storage_config.rs"));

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

pub fn core_voltage_enum(cfg: &BootConfig) -> CoreVoltage {
    core_voltage_from_index(cfg.core_voltage_index())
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

// Both slots must land in a single flash.write() call — blocking_write pads
// any sub-page write to the enclosing 256-byte page. Writing to two offsets
// within the same 256-byte page via separate calls programs that page twice
// without an intervening erase, which is undefined behavior on NOR flash
// (chip can hang with WIP bit stuck). A single 48-byte write covers both
// slots in one page program.
async fn write_slots(
    flash: &mut Flash<'static, FLASH, Async, { FLASH_SIZE }>,
    config: BootConfig,
) -> Result<(), embassy_rp::flash::Error> {
    use embedded_storage_async::nor_flash::NorFlash;

    let cfg_size = core::mem::size_of::<BootConfig>();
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

/// Read-modify-write off the currently-committed config so this never
/// clobbers a boot-mode flag set by an unrelated request.
pub async fn write_boot_config_for_preset(
    flash: &mut Flash<'static, FLASH, Async, { FLASH_SIZE }>,
    preset: OverclockPreset,
) -> Result<(), embassy_rp::flash::Error> {
    let config = read_boot_config_raw().with_preset(preset);
    write_slots(flash, config).await
}

/// Read-modify-write off the currently-committed config so this never
/// clobbers the overclock preset set by an unrelated request.
pub async fn write_boot_mode(
    flash: &mut Flash<'static, FLASH, Async, { FLASH_SIZE }>,
    mode: BootMode,
) -> Result<(), embassy_rp::flash::Error> {
    let config = read_boot_config_raw().with_boot_mode(mode);
    write_slots(flash, config).await
}

/// Called after any Set/SetMultiple: syncs boot config region if preset changed.
pub async fn sync_boot_config_if_needed() {
    let preset = crate::board_settings::get_cached_global_settings().overclock_preset;
    let current = read_boot_config_raw();
    if current.matches_preset(preset) {
        return;
    }
    crate::tasks::storage::write_boot_config(preset).await;
}
