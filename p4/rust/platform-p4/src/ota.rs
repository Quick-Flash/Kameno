/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Flash layout around updates (`kameno-p4/partitions.csv`): the rescue app
//! (`kameno-rescue`) in the factory slot, Kameno in `ota_0`, and otadata
//! choosing between them. Blank otadata boots the rescue app; it installs a
//! staged update into `ota_0` and selects it.

use esp_bootloader_esp_idf::ota::Ota;
use esp_bootloader_esp_idf::partitions::{AppPartitionSubType, DataPartitionSubType, PartitionEntry, PartitionType};

use crate::storage::{find_partition, with_flash};

/// This chip's revision, major * 100 + minor (v3.0 = 300).
pub fn chip_revision() -> u16 {
    esp_hal::efuse::chip_revision().combined()
}

fn app(kind: AppPartitionSubType) -> Option<PartitionEntry> {
    find_partition(|e| e.partition_type() == PartitionType::App(kind))
}

/// The update slot, `ota_0`.
pub fn update_slot() -> Option<PartitionEntry> {
    app(AppPartitionSubType::Ota0)
}

/// Largest image the update slot holds; 0 means updates are refused (no
/// rescue app to install them: old partition layout).
pub fn update_capacity() -> u32 {
    match (app(AppPartitionSubType::Factory), update_slot()) {
        (Some(_), Some(slot)) => slot.len(),
        _ => 0,
    }
}

/// Read `buf.len()` bytes of `part` at `offset`.
pub fn read(part: &PartitionEntry, offset: u32, buf: &mut [u8]) -> bool {
    with_flash(|flash| part.as_flash_region(flash).ok()?.read(offset, buf).ok()).flatten().is_some()
}

/// Erase `part` from `from` to `to` (4 KiB sector multiples).
pub fn erase(part: &PartitionEntry, from: u32, to: u32) -> bool {
    with_flash(|flash| part.as_flash_region(flash).ok()?.erase(from, to).ok()).flatten().is_some()
}

/// Write `bytes` (a multiple of 4) into erased flash of `part` at `offset`.
pub fn write(part: &PartitionEntry, offset: u32, bytes: &[u8]) -> bool {
    with_flash(|flash| part.as_flash_region(flash).ok()?.write(offset, bytes).ok()).flatten().is_some()
}

/// Make otadata boot `kind` next: `Factory` (rescue) or `Ota0` (Kameno).
pub fn select(kind: AppPartitionSubType) -> bool {
    let Some(otadata) = find_partition(|e| e.partition_type() == PartitionType::Data(DataPartitionSubType::Ota)) else {
        return false;
    };
    with_flash(|flash| {
        Ota::new(otadata.as_auto_flash_region(flash), 1).ok()?.set_current_app_partition(kind).ok()
    })
    .flatten()
    .is_some()
}

/// Restart into the rescue app. Returns only if otadata cannot be changed.
pub fn restart_into_rescue() {
    if select(AppPartitionSubType::Factory) {
        reset();
    }
}

/// Send the logged text, let the UART FIFO (128 bytes, ~11 ms) empty, reset.
pub fn reset() -> ! {
    crate::logger::flush();
    esp_hal::delay::Delay::new().delay_millis(15);
    esp_hal::system::software_reset()
}

/// Read the running app's partition at `offset`.
pub fn read_running(offset: u32, buf: &mut [u8]) -> bool {
    let running = with_flash(|flash| {
        let mut table = [0u8; esp_bootloader_esp_idf::partitions::PARTITION_TABLE_MAX_LEN];
        esp_bootloader_esp_idf::partitions::read_partition_table(flash, &mut table).ok()?.booted_partition().ok().flatten()
    })
    .flatten();
    running.is_some_and(|part| read(&part, offset, buf))
}
