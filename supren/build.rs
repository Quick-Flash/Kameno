/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! This build script copies the `memory.x` file and generates storage
//! configuration constants from it.

use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::{env, fs};

fn main() {
    if env::var_os("CARGO_FEATURE_DIAGNOSTICS").is_some() {
        let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap())
            .parent()
            .unwrap()
            .to_owned();
        let git = |args: &[&str]| -> Option<String> {
            let output = std::process::Command::new("git")
                .arg("-c")
                .arg(format!(
                    "safe.directory={}",
                    root.to_string_lossy().replace('\\', "/")
                ))
                .args(args)
                .current_dir(&root)
                .output()
                .ok()?;
            output
                .status
                .success()
                .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        };
        println!(
            "cargo:rustc-env=SUPREN_BUILD_REV={}",
            git(&["rev-parse", "--short=12", "HEAD"]).unwrap_or_else(|| "unknown".into())
        );
        let dirty = git(&["status", "--porcelain"])
            .map(|s| if s.is_empty() { "false" } else { "true" })
            .unwrap_or("unknown");
        println!("cargo:rustc-env=SUPREN_BUILD_DIRTY={dirty}");
        println!(
            "cargo:rustc-env=SUPREN_BUILD_PROFILE={}",
            env::var("PROFILE").unwrap_or_default()
        );
        println!(
            "cargo:rustc-env=SUPREN_BUILD_OPT={}",
            env::var("OPT_LEVEL").unwrap_or_default()
        );
    }

    let out = &PathBuf::from(env::var_os("OUT_DIR").unwrap());

    // Parse memory.x to extract memory regions
    let memory_x_content = fs::read_to_string("memory.x").unwrap();
    let (flash_size, boot_config_size, storage_start, storage_size) =
        parse_memory_regions(&memory_x_content).unwrap();

    let boot_config_offset = (flash_size - boot_config_size - storage_size) as u32;

    // Generate storage_config.rs with the parsed constants
    let config = format!(
        r#"// Auto-generated from memory.x by build.rs
#[allow(dead_code)] pub const FLASH_BASE: u32 = 0x10000000;
#[allow(dead_code)] pub const FLASH_SIZE: usize = {};
#[allow(dead_code)] pub const BOOT_CONFIG_OFFSET: u32 = {};
#[allow(dead_code)] pub const BOOT_CONFIG_SIZE: usize = {};
#[allow(dead_code)] pub const STORAGE_START: u32 = {};
#[allow(dead_code)] pub const STORAGE_SIZE: usize = {};
#[allow(dead_code)] pub const STORAGE_END: u32 = {};
"#,
        flash_size,
        boot_config_offset,
        boot_config_size,
        storage_start,
        storage_size,
        storage_start + storage_size as u32
    );

    File::create(out.join("storage_config.rs"))
        .unwrap()
        .write_all(config.as_bytes())
        .unwrap();

    // Put `memory.x` in our output directory and ensure it's
    // on the linker search path.
    File::create(out.join("memory.x"))
        .unwrap()
        .write_all(include_bytes!("memory.x"))
        .unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    // Emulator code output sections overlay `.gb_session` (see memory.x).
    println!("cargo:rustc-link-arg-bins=--no-check-sections");
    // Overlay callers must share resident memcpy entry, never overlay-local thunk.
    println!("cargo:rustc-link-arg-bins=--wrap=__aeabi_memcpy");

    // By default, Cargo will re-run a build script whenever
    // any file in the project changes. By specifying `memory.x`
    // here, we ensure the build script is only re-run when
    // `memory.x` is changed.
    println!("cargo:rerun-if-changed=memory.x");

    // Touch a dummy file that always triggers a relink
    let dummy = out.join("force_relink");
    fs::write(&dummy, format!("{:?}", std::time::SystemTime::now())).unwrap();
    println!("cargo:rerun-if-changed={}", dummy.display());
}

fn parse_memory_regions(content: &str) -> Result<(usize, usize, u32, usize), String> {
    // Parse configuration from comment block at top of memory.x
    // Format:
    // /*
    //  * Memory configuration for build.rs parsing:
    //  * FLASH_SIZE = 8192K
    //  * BOOT_CONFIG_SIZE = 4K
    //  * STORAGE_SIZE = 16K
    //  */
    let mut flash_size = None;
    let mut boot_config_size = None;
    let mut storage_size = None;

    for line in content.lines() {
        let line = line.trim();

        // Parse FLASH_SIZE = value (in comments)
        if line.contains("FLASH_SIZE")
            && line.contains('=')
            && let Some(eq) = line.find('=')
        {
            let value = line[eq + 1..].trim();
            eprintln!(
                "Found FLASH_SIZE line: '{}', extracted value: '{}'",
                line, value
            );
            flash_size = Some(parse_size_token(value)? as usize);
        }

        // Parse BOOT_CONFIG_SIZE = value (in comments)
        if line.contains("BOOT_CONFIG_SIZE")
            && line.contains('=')
            && let Some(eq) = line.find('=')
        {
            let value = line[eq + 1..].trim();
            boot_config_size = Some(parse_size_token(value)? as usize);
        }

        // Parse STORAGE_SIZE = value (in comments)
        if line.contains("STORAGE_SIZE")
            && line.contains('=')
            && let Some(eq) = line.find('=')
        {
            let value = line[eq + 1..].trim();
            eprintln!(
                "Found STORAGE_SIZE line: '{}', extracted value: '{}'",
                line, value
            );
            storage_size = Some(parse_size_token(value)? as usize);
        }
    }

    if let (Some(f), Some(b), Some(s)) = (flash_size, boot_config_size, storage_size) {
        let storage_start = (f - s) as u32;
        return Ok((f, b, storage_start, s));
    }

    Err("Could not find FLASH_SIZE, BOOT_CONFIG_SIZE, or STORAGE_SIZE in memory.x".to_string())
}

fn parse_size_token(token: &str) -> Result<u64, String> {
    let token = token.trim();

    // Handle hex (e.g., 0x10000000)
    if let Some(hex) = token.strip_prefix("0x") {
        return u64::from_str_radix(hex, 16).map_err(|e| format!("Invalid hex '{}': {}", token, e));
    }

    // Handle decimal with K suffix (e.g., 8192K)
    if let Some(k) = token.strip_suffix('K').or_else(|| token.strip_suffix('k')) {
        return k
            .parse::<u64>()
            .map_err(|e| format!("Invalid number '{}': {}", token, e))
            .map(|v| v * 1024);
    }

    // Handle decimal with M suffix (e.g., 8M)
    if let Some(m) = token.strip_suffix('M').or_else(|| token.strip_suffix('m')) {
        return m
            .parse::<u64>()
            .map_err(|e| format!("Invalid number '{}': {}", token, e))
            .map(|v| v * 1024 * 1024);
    }

    // Plain decimal
    token
        .parse::<u64>()
        .map_err(|e| format!("Invalid number '{}': {}", token, e))
}
