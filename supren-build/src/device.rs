/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fs;
use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::build::DynError;

pub const USB_VID: u16 = 0x16c0;
pub const USB_PID: u16 = 0x27dd;
const BOOTLOADER_TIMEOUT_MS: u64 = 100;
/// The ESP32-P4 port enumerates with Espressif's TinyUSB VID/PID, which any
/// TinyUSB device may use, so its product string must also say Kameno.
pub const P4_USB_VID: u16 = 0x303a;
pub const P4_USB_PID: u16 = 0x4001;
/// Espressif USB-Serial-JTAG (the Waveshare 7B's protocol port).
pub const P4_JTAG_PID: u16 = 0x1001;
const P4_USB_PRODUCT: &str = "Kameno";

fn is_rp2350_device(path: &Path) -> bool {
    let info_file = path.join("INFO_UF2.TXT");
    if info_file.exists()
        && let Ok(content) = fs::read_to_string(&info_file)
    {
        return content.contains("RP2350");
    }
    false
}

pub fn find_rp2350_mount() -> Result<PathBuf, DynError> {
    #[cfg(target_os = "windows")]
    {
        for letter in b'A'..=b'Z' {
            let drive = format!("{}:\\", letter as char);
            let path = PathBuf::from(&drive);

            if path.exists() && is_rp2350_device(&path) {
                return Ok(path);
            }
        }
        Err("Could not find RP2350 device. Make sure it's in BOOTSEL mode.".into())
    }

    #[cfg(target_os = "macos")]
    {
        let volumes = PathBuf::from("/Volumes");
        if let Ok(entries) = fs::read_dir(volumes) {
            for entry in entries.flatten() {
                let path = entry.path();
                if is_rp2350_device(&path) {
                    return Ok(path);
                }
            }
        }
        Err("Could not find RP2350 device. Make sure it's in BOOTSEL mode.".into())
    }

    #[cfg(target_os = "linux")]
    {
        Command::new("udisksctl")
            .arg("mount")
            .arg("-b")
            .arg("/dev/disk/by-label/RP2350")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;

        let mounts = fs::read_to_string("/proc/self/mounts")?;

        for line in mounts.lines() {
            let parts: Vec<_> = line.split_whitespace().collect();
            if parts.len() < 2 {
                continue;
            }

            let mount_point = PathBuf::from(parts[1]);
            if is_rp2350_device(&mount_point) {
                return Ok(mount_point);
            }
        }

        Err("Could not find RP2350 device. Make sure it's mounted and in BOOTSEL mode.".into())
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        Err("Unsupported operating system for auto-deploy".into())
    }
}

pub fn is_bootsel_mode() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::path::Path::new("/dev/disk/by-label/RP2350").exists()
    }
    #[cfg(not(target_os = "linux"))]
    {
        find_rp2350_mount().is_ok()
    }
}

pub fn find_supren_port() -> Option<String> {
    let ports = serialport::available_ports().ok()?;
    ports.into_iter().find_map(|p| match &p.port_type {
        serialport::SerialPortType::UsbPort(info) if info.vid == USB_VID && info.pid == USB_PID => {
            Some(p.port_name)
        }
        _ => None,
    })
}

/// The protocol port of an ESP32-P4 Supren device: USB-Serial-JTAG (Waveshare
/// 7B, VID 303A PID 1001) or USB CDC (CrowPanel).
///
/// On Windows `product` is the port's friendly name, not the USB product
/// string, so only VID/PID can be matched there; the caller's `Hello`
/// handshake rejects other TinyUSB devices.
pub fn find_supren_p4_port() -> Option<String> {
    let ports = serialport::available_ports().ok()?;
    ports.into_iter().find_map(|p| match &p.port_type {
        serialport::SerialPortType::UsbPort(info) if info.vid == P4_USB_VID && info.pid == P4_JTAG_PID => {
            Some(p.port_name)
        }
        serialport::SerialPortType::UsbPort(info)
            if info.vid == P4_USB_VID
                && info.pid == P4_USB_PID
                && (cfg!(windows)
                    || info
                        .product
                        .as_deref()
                        .is_some_and(|name| name.contains(P4_USB_PRODUCT))) =>
        {
            Some(p.port_name)
        }
        _ => None,
    })
}

pub fn try_usb_bootloader() -> Result<(), DynError> {
    let ports = serialport::available_ports()?;

    for port_info in &ports {
        let is_candidate = match &port_info.port_type {
            serialport::SerialPortType::UsbPort(info) => info.vid == USB_VID && info.pid == USB_PID,
            _ => port_info.port_name.contains("ACM") || port_info.port_name.contains("USB"),
        };

        if !is_candidate {
            continue;
        }

        println!(
            "\n🔌 Found device at {}, triggering bootloader...",
            port_info.port_name
        );

        if serialport::new(&port_info.port_name, 1200)
            .timeout(Duration::from_millis(BOOTLOADER_TIMEOUT_MS))
            .open()
            .is_ok()
        {
            println!("✓ 1200-baud trigger sent.");
            return Ok(());
        }
    }

    Err("No Supren device found on USB serial ports".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_usb_vid_constant() {
        assert_eq!(USB_VID, 0x16c0);
    }

    #[test]
    fn test_usb_pid_constant() {
        assert_eq!(USB_PID, 0x27dd);
    }

    #[test]
    fn test_bootloader_timeout_constant() {
        assert_eq!(BOOTLOADER_TIMEOUT_MS, 100);
    }

    #[test]
    fn test_is_rp2350_device_nonexistent_path() {
        let path = PathBuf::from("/nonexistent/path/that/doesnt/exist");
        assert!(!is_rp2350_device(&path));
    }
}
