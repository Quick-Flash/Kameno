/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::time::Duration;

use crate::build::DynError;
use crate::device::{find_rp2350_mount, try_usb_bootloader};

const DEPLOY_RESET_DELAY_MS: u64 = 1500;
const DEVICE_SEARCH_TIMEOUT_SECS: u64 = 30;
const DEVICE_SEARCH_INTERVAL_MS: u64 = 500;

pub fn deploy(project_root: &Path) -> Result<(), DynError> {
    let uf2_file = project_root.join("supren.uf2");

    if !uf2_file.exists() {
        return Err("supren.uf2 not found. Run 'cargo xtask build-debug' or 'cargo xtask build-release' first.".into());
    }

    println!("\n🔍 Searching for RP2350 device...");
    println!("   Will attempt to trigger bootloader if device is found via USB serial");
    println!("   Or you can put it in BOOTSEL mode manually:");
    println!("   (Hold BOOTSEL button while connecting USB");
    println!("   Or hold RESET and BOOTSEL buttons letting go of RESET first)");

    let timeout = Duration::from_secs(DEVICE_SEARCH_TIMEOUT_SECS);
    let start = std::time::Instant::now();
    let check_interval = Duration::from_millis(DEVICE_SEARCH_INTERVAL_MS);
    let mut bootloader_triggered = false;

    let mount_point = loop {
        if let Ok(path) = find_rp2350_mount() {
            break path;
        }

        if !bootloader_triggered && try_usb_bootloader().is_ok() {
            bootloader_triggered = true;
            println!("   Waiting for device to enter bootloader mode...");
            std::thread::sleep(Duration::from_millis(DEPLOY_RESET_DELAY_MS));
            continue;
        }

        if start.elapsed() >= timeout {
            return Err("Timeout: Could not find RP2350 device after 30 seconds.\nMake sure the device is in BOOTSEL mode.".into());
        }

        if start.elapsed().as_millis() % 1000 < 500 {
            print!(".");
            io::stdout().flush().ok();
        }
        std::thread::sleep(check_interval);
    };

    println!("\n✓ Found RP2350 at: {}", mount_point.display());

    let dest = mount_point.join("supren.uf2");
    println!("▶ Copying {} to {}", uf2_file.display(), dest.display());

    fs::copy(&uf2_file, &dest)?;

    println!("✓ Deploy completed successfully!");
    println!("  The device should automatically reset and run the new firmware.");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deploy_reset_delay_constant() {
        assert_eq!(DEPLOY_RESET_DELAY_MS, 1500);
    }

    #[test]
    fn test_device_search_timeout_constant() {
        assert_eq!(DEVICE_SEARCH_TIMEOUT_SECS, 30);
    }

    #[test]
    fn test_device_search_interval_constant() {
        assert_eq!(DEVICE_SEARCH_INTERVAL_MS, 500);
    }
}
