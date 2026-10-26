/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::{path::Path, process::Command};

use supren_build::DynError;

pub fn run(root: &Path, task: &str) -> Result<(), DynError> {
    if task == "nes-build-reference" {
        let status = Command::new("cargo")
            .args([
                "build",
                "-p",
                "supren-nes",
                "--bin",
                "nes_reference",
                "--release",
            ])
            // Host std cannot use the firmware's immediate-abort profile.
            .env("CARGO_PROFILE_RELEASE_PANIC", "abort")
            .current_dir(root)
            .status()?;
        if !status.success() {
            return Err(format!("{task} failed ({status})").into());
        }
        return Ok(());
    }
    if task == "nes-m33-bench" {
        let python = if cfg!(windows) {
            root.join("target/emulators/unicorn-venv/Scripts/python.exe")
        } else {
            root.join("target/emulators/unicorn-venv/bin/python")
        };
        if !python.exists() {
            return Err(format!(
                "Unicorn venv missing at {}; create it and install unicorn==2.1.2 capstone==5.0.3",
                python.display()
            )
            .into());
        }
        let status = Command::new(python)
            .arg(root.join("tools/emulators/nes-m33-bench.py"))
            .args(std::env::args_os().skip(2))
            .current_dir(root)
            .status()?;
        if !status.success() {
            return Err(format!("{task} failed ({status})").into());
        }
        return Ok(());
    }

    let mut command = Command::new("python3");
    let corrected = std::env::args_os().any(|arg| arg == "--corrected");
    if task == "gb-public-coverage" {
        command.arg(root.join("tools/emulators/gb-public-coverage.py"));
    } else if corrected {
        // Patched NES reference (check, sanitize, translate, accept);
        // check.py and the frozen path stay unchanged.
        command
            .arg(root.join("tools/emulators/nes-regressions/nes-corrected.py"))
            .arg(task);
    } else {
        command.arg(root.join("tools/emulators/check.py")).arg(task);
    }
    let status = command
        .args(std::env::args_os().skip(2))
        .current_dir(root)
        .status()?;
    if !status.success() {
        return Err(format!("{task} failed ({status})").into());
    }
    Ok(())
}
