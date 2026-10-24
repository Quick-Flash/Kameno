/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::{path::Path, process::Command};

use supren_build::DynError;

pub fn run(root: &Path, task: &str) -> Result<(), DynError> {
    let mut command = Command::new("python3");
    if task == "gb-public-coverage" {
        command.arg(root.join("tools/emulators/gb-public-coverage.py"));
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
