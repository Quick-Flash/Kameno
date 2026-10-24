/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `cargo xtask gb-upload <file>...`: copies files (Game Boy ROMs, saves) to
//! the SD card's `/GB` folder. Switches the radio to USB mass-storage mode,
//! mounts the card with udisks, copies each file as new (never rewriting in
//! place), unmounts, and switches the radio back to normal mode. Linux only.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use supren_protocol::frame::{Frame, MAX_FRAME_SIZE, encode_frame};
use supren_protocol::messages::MessageType;

use crate::build::DynError;
use crate::device::find_supren_port;

/// Card partition as the radio's mass-storage device reports it.
const PARTITION_PREFIX: &str = "usb-Supren_SD_Card";
const MODE_TIMEOUT: Duration = Duration::from_secs(60);
/// Longest file name the Game Boy browser lists.
const NAME_MAX: usize = 100;

pub fn run(files: &[PathBuf]) -> Result<(), DynError> {
    if files.is_empty() {
        return Err("usage: cargo xtask gb-upload <file>...".into());
    }
    for file in files {
        let name = file_name(file)?;
        if name.len() > NAME_MAX {
            return Err(
                format!("{name}: names over {NAME_MAX} bytes are not listed; rename it").into(),
            );
        }
    }
    let partition = match find_partition() {
        Some(partition) => partition,
        None => {
            println!("switching the radio to mass-storage mode");
            send_request(MessageType::EnterMassStorageReq)?;
            wait_for(find_partition, "the card to appear")?
        }
    };
    let mount = mount_point(&partition)?;
    let folder = mount.join("GB");
    std::fs::create_dir_all(&folder)?;
    for file in files {
        let target = folder.join(file_name(file)?);
        if target.exists() {
            std::fs::remove_file(&target)?;
        }
        std::fs::copy(file, &target)?;
        std::fs::File::open(&target)?.sync_all()?;
        println!("copied {}", target.display());
    }
    let status = Command::new("udisksctl")
        .args(["unmount", "--no-user-interaction", "-b"])
        .arg(&partition)
        .status()?;
    if !status.success() {
        return Err("udisksctl unmount failed".into());
    }
    println!("switching the radio back to normal mode");
    send_request(MessageType::ExitMassStorageReq)?;
    Ok(())
}

fn file_name(file: &Path) -> Result<String, DynError> {
    Ok(file
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("{}: not a file name", file.display()))?
        .to_owned())
}

/// The card partition's device node, when the radio is in mass-storage mode.
fn find_partition() -> Option<PathBuf> {
    std::fs::read_dir("/dev/disk/by-id")
        .ok()?
        .find_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().into_string().ok()?;
            (name.starts_with(PARTITION_PREFIX) && name.ends_with("-part1"))
                .then(|| std::fs::canonicalize(entry.path()).ok())
                .flatten()
        })
}

/// Where `partition` is mounted, mounting it first if needed.
fn mount_point(partition: &Path) -> Result<PathBuf, DynError> {
    let mounted = || -> Option<PathBuf> {
        let output = Command::new("findmnt")
            .args(["-n", "-o", "TARGET"])
            .arg(partition)
            .output()
            .ok()?;
        let target = String::from_utf8(output.stdout).ok()?;
        let target = target.lines().next()?.trim();
        (!target.is_empty()).then(|| PathBuf::from(target))
    };
    if let Some(target) = mounted() {
        return Ok(target);
    }
    // Desktop automounters may race us; mount failures fall back to waiting.
    let _ = Command::new("udisksctl")
        .args(["mount", "--no-user-interaction", "-b"])
        .arg(partition)
        .output()?;
    wait_for(mounted, "the card to mount")
}

fn wait_for<T>(mut probe: impl FnMut() -> Option<T>, what: &str) -> Result<T, DynError> {
    let deadline = Instant::now() + MODE_TIMEOUT;
    while Instant::now() < deadline {
        if let Some(value) = probe() {
            return Ok(value);
        }
        thread::sleep(Duration::from_millis(250));
    }
    Err(format!("timed out waiting for {what}").into())
}

/// Sends an empty-payload request to the radio's serial port.
fn send_request(kind: MessageType) -> Result<(), DynError> {
    let port = wait_for(find_supren_port, "the radio's serial port")?;
    let mut frame = [0u8; MAX_FRAME_SIZE];
    let len = encode_frame(Frame::new(kind as u8, 0, &[]), &mut frame)
        .map_err(|_| "frame encoding failed")?;
    let mut port = serialport::new(port, 115_200)
        .timeout(Duration::from_millis(500))
        .open()?;
    port.write_all(&frame[..len])?;
    port.flush()?;
    // Closing the port at once can drop the request before the radio reads
    // it; wait for its reply (or the reset that follows it).
    let mut reply = [0u8; 64];
    let until = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < until {
        match port.read(&mut reply) {
            Ok(n) if n > 0 && reply[..n].contains(&0) => break,
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::TimedOut => {}
            Err(_) => break,
        }
    }
    Ok(())
}

