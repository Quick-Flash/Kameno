/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The flash layout around updates (`firmware/partitions.csv`): Supren runs
//! from `ota_0`; the rescue app (`factory`) installs a staged update from SD.
//! IDF's partition and OTA functions are called directly.

use core::ffi::{c_char, c_void};

/// `esp_partition_t`, up to the fields read here.
#[repr(C)]
struct Partition {
    flash_chip: *const c_void,
    kind: u32,
    subtype: u32,
    address: u32,
    size: u32,
}

const ESP_PARTITION_TYPE_APP: u32 = 0;
const ESP_PARTITION_SUBTYPE_APP_FACTORY: u32 = 0x00;
const ESP_PARTITION_SUBTYPE_APP_OTA_0: u32 = 0x10;

unsafe extern "C" {
    fn esp_partition_find_first(kind: u32, subtype: u32, label: *const c_char) -> *const Partition;
    fn esp_partition_read(partition: *const Partition, offset: usize, dst: *mut c_void, size: usize) -> i32;
    fn esp_ota_get_running_partition() -> *const Partition;
    fn esp_ota_set_boot_partition(partition: *const Partition) -> i32;
    fn esp_restart() -> !;
    fn efuse_hal_chip_revision() -> u32;
}

fn app_partition(subtype: u32) -> Option<&'static Partition> {
    // SAFETY: partition records live as long as the program.
    unsafe { esp_partition_find_first(ESP_PARTITION_TYPE_APP, subtype, core::ptr::null()).as_ref() }
}

/// This chip's revision, major * 100 + minor (v1.3 = 103).
pub fn chip_revision() -> u16 {
    // SAFETY: reads eFuse, no side effects.
    unsafe { efuse_hal_chip_revision() as u16 }
}

/// Largest Supren image the `ota_0` slot holds; 0 on the old layout without
/// a rescue app (updates are then refused).
pub fn update_capacity() -> u32 {
    match (app_partition(ESP_PARTITION_SUBTYPE_APP_FACTORY), app_partition(ESP_PARTITION_SUBTYPE_APP_OTA_0)) {
        (Some(_), Some(slot)) => slot.size,
        _ => 0,
    }
}

/// Restart into the rescue app, which installs the staged update. Returns
/// only if there is no rescue app or IDF refused to select it.
pub fn restart_into_rescue() {
    if let Some(rescue) = app_partition(ESP_PARTITION_SUBTYPE_APP_FACTORY) {
        // SAFETY: valid partition record. Selecting `factory` clears
        // otadata, so the bootloader starts the rescue app.
        if unsafe { esp_ota_set_boot_partition(rescue) } == 0 {
            // SAFETY: plain reset.
            unsafe { esp_restart() }
        }
    }
}

/// Read the running app's partition at `offset` (for the update self-test,
/// which stages the running image).
pub fn read_running(offset: u32, buf: &mut [u8]) -> bool {
    // SAFETY: the running partition record lives as long as the program;
    // `buf` is writable for its length and IDF bounds-checks the read.
    unsafe {
        let running = esp_ota_get_running_partition();
        !running.is_null() && esp_partition_read(running, offset as usize, buf.as_mut_ptr().cast(), buf.len()) == 0
    }
}
