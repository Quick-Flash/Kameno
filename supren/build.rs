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
    let out = &PathBuf::from(env::var_os("OUT_DIR").unwrap());

    // Parse memory.x to extract memory regions
    let memory_x_content = fs::read_to_string("memory.x").unwrap();
    let (flash_size, storage_start, storage_size) =
        parse_memory_regions(&memory_x_content).unwrap();

    // Generate storage_config.rs with the parsed constants
    let config = format!(
        r#"// Auto-generated from memory.x by build.rs
pub const FLASH_SIZE: usize = {};
pub const STORAGE_START: u32 = {};
pub const STORAGE_SIZE: usize = {};
pub const STORAGE_END: u32 = {};
"#,
        flash_size,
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

fn parse_memory_regions(content: &str) -> Result<(usize, u32, usize), String> {
    let mut flash_size = None;
    let mut storage_start = None;
    let mut storage_size = None;

    for line in content.lines() {
        let line = line.trim();

        if line.contains("FLASH :")
            && line.contains("ORIGIN")
            && line.contains("LENGTH")
            && let Some(length_eq) = line.find("LENGTH =")
        {
            let after_length = &line[length_eq + 8..];
            let length_expr = after_length
                .split(',')
                .next()
                .unwrap_or(after_length)
                .trim();
            flash_size = Some(parse_size_expression(length_expr)? as usize);
        }

        if line.contains("PERSISTENT_FLASH :") && line.contains("ORIGIN") && line.contains("LENGTH")
        {
            if let Some(origin_eq) = line.find("ORIGIN =") {
                let after_origin = &line[origin_eq + 8..];
                let origin_expr = after_origin
                    .split(',')
                    .next()
                    .unwrap_or(after_origin)
                    .trim();
                storage_start = Some(parse_size_expression(origin_expr)?);
            }

            if let Some(length_eq) = line.find("LENGTH =") {
                let after_length = &line[length_eq + 8..];
                let length_expr = after_length
                    .split(',')
                    .next()
                    .unwrap_or(after_length)
                    .trim();
                storage_size = Some(parse_size_expression(length_expr)? as usize);
            }
        }
    }

    match (flash_size, storage_start, storage_size) {
        (Some(f), Some(s), Some(l)) => Ok((f, s, l)),
        _ => Err("Could not find required memory regions in memory.x".to_string()),
    }
}

fn parse_size_expression(expr: &str) -> Result<u32, String> {
    // Simple expression evaluator for memory.x format like "8192K - 256K" or "0x10000000 + 8192K - 16K"
    let expr = expr.trim();

    // Handle simple single value
    if !expr.contains('+') && !expr.contains('-') {
        return parse_size_token(expr).map(|v| v as u32);
    }

    // Split by + and - operators
    let mut result: u64 = 0;
    let mut current: u64 = 0;
    let mut op: char = '+';

    let mut i = 0;
    while i < expr.len() {
        let c = expr.chars().nth(i).unwrap();

        if c == '+' || c == '-' {
            // Apply previous operation
            match op {
                '+' => result += current,
                '-' => result -= current,
                _ => {}
            }
            op = c;
            current = 0;
        } else if c.is_ascii_digit() || c == 'x' || c == 'X' {
            // Start of a number, find the end
            let start = i;
            while i < expr.len() {
                let next_c = expr.chars().nth(i).unwrap();
                if next_c == '+' || next_c == '-' {
                    break;
                }
                i += 1;
            }
            let token = &expr[start..i];
            current = parse_size_token(token)?;
            continue; // i already advanced
        }
        i += 1;
    }

    // Apply last operation
    match op {
        '+' => result += current,
        '-' => result -= current,
        _ => {}
    }

    Ok(result as u32)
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
