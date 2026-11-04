/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-env-changed=SUPREN_TELEMETRY_CORES");
    println!("cargo:rerun-if-changed=build.rs");
    let cores = match env::var("SUPREN_TELEMETRY_CORES") {
        Ok(value) => value,
        Err(env::VarError::NotPresent) => "2".into(),
        Err(error) => return Err(error.into()),
    };
    if !matches!(cores.as_str(), "2" | "4") {
        return Err("SUPREN_TELEMETRY_CORES must be 2 or 4".into());
    }
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").ok_or("missing OUT_DIR")?).join("telemetry_cores.rs"),
        cores,
    )?;
    Ok(())
}
