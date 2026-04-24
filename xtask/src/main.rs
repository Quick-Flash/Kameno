/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

mod license_checker;
use license_checker::check_licenses;

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use postcard::experimental::max_size::MaxSize;
use supren_core::settings::{GlobalSettings, NUM_PROFILES, Profile};

pub type DynError = Box<dyn std::error::Error>;

fn main() {
    if let Err(e) = try_main() {
        eprintln!("{}", e);
        std::process::exit(1);
    }
}

fn run_task<F>(label: &str, task: F) -> Result<(), DynError>
where
    F: FnOnce() -> Result<(), DynError>,
{
    println!("▶ Running: {}", label);
    let result = task();
    if result.is_ok() {
        println!("✓ {} completed successfully\n", label);
    }
    result
}

fn try_main() -> Result<(), DynError> {
    let task = env::args().nth(1);
    match task.as_deref() {
        Some("build-debug") => run_task("cargo xtask build-debug", || {
            build(false)?;
            analyze()?;
            Ok(())
        }),

        Some("build-release") => run_task("cargo xtask build-release", || {
            build(true)?;
            analyze()?;
            Ok(())
        }),

        Some("build-debug-deploy") => run_task("cargo xtask build-debug-deploy", || {
            build(false)?;
            analyze()?;
            deploy()?;
            Ok(())
        }),

        Some("build-release-deploy") => run_task("cargo xtask build-release-deploy", || {
            build(true)?;
            analyze()?;
            deploy()?;
            Ok(())
        }),

        Some("clean") => run_task("cargo xtask clean", || {
            clean()?;
            Ok(())
        }),

        Some("clean-build-debug") => run_task("cargo xtask clean-build-debug", || {
            clean()?;
            build(false)?;
            analyze()?;
            Ok(())
        }),

        Some("clean-build-release") => run_task("cargo xtask clean-build-release", || {
            clean()?;
            build(true)?;
            analyze()?;
            Ok(())
        }),

        Some("clean-build-debug-deploy") => {
            run_task("cargo xtask clean-build-debug-deploy", || {
                clean()?;
                build(false)?;
                analyze()?;
                deploy()?;
                Ok(())
            })
        }

        Some("clean-build-release-deploy") => {
            run_task("cargo xtask clean-build-release-deploy", || {
                clean()?;
                build(true)?;
                analyze()?;
                deploy()?;
                Ok(())
            })
        }

        Some("deploy") => run_task("cargo xtask deploy", || {
            deploy()?;
            Ok(())
        }),

        Some("clippy") => run_task("cargo xtask clippy", || {
            clippy()?;
            Ok(())
        }),

        Some("test") => run_task("cargo xtask test", || {
            test()?;
            Ok(())
        }),

        Some("check-licenses") => run_task("cargo xtask check-licenses", || {
            check_licenses()?;
            Ok(())
        }),

        Some("pre-commit") => run_task("cargo xtask pre-commit", || {
            // quick checks first
            fmt()?;
            clippy()?;
            test()?;

            // build debug
            clean()?;
            build(false)?;
            analyze()?;

            // build release
            build(true)?;
            analyze()?;

            // check licenses are correctly applied to each file
            check_licenses()?;
            Ok(())
        }),

        _ => Ok(interactive_menu()?),
    }?;

    Ok(())
}

struct MenuItem {
    label: &'static str,
    handler: fn() -> Result<(), DynError>,
}

fn build_debug() -> Result<(), DynError> {
    build(false)?;
    analyze()?;
    Ok(())
}

fn build_release() -> Result<(), DynError> {
    build(true)?;
    analyze()?;
    Ok(())
}

fn build_debug_deploy() -> Result<(), DynError> {
    build(false)?;
    analyze()?;
    deploy()?;
    Ok(())
}

fn build_release_deploy() -> Result<(), DynError> {
    build(true)?;
    analyze()?;
    deploy()?;
    Ok(())
}

fn clean_build_debug() -> Result<(), DynError> {
    clean()?;
    build(false)?;
    analyze()?;
    Ok(())
}

fn clean_build_release() -> Result<(), DynError> {
    clean()?;
    build(true)?;
    analyze()?;
    Ok(())
}

fn clean_build_debug_deploy() -> Result<(), DynError> {
    clean()?;
    build(false)?;
    analyze()?;
    deploy()?;
    Ok(())
}

fn clean_build_release_deploy() -> Result<(), DynError> {
    clean()?;
    build(true)?;
    analyze()?;
    deploy()?;
    Ok(())
}

fn pre_commit() -> Result<(), DynError> {
    // quick checks first
    fmt()?;
    clippy()?;
    test()?;

    // build debug
    clean()?;
    build(false)?;
    analyze()?;

    // build release
    build(true)?;
    analyze()?;

    // check licenses are correctly applied to each file
    check_licenses()?;
    Ok(())
}

const MENU_ITEMS: &[MenuItem] = &[
    MenuItem {
        label: "Build (debug)",
        handler: build_debug,
    },
    MenuItem {
        label: "Build (release)",
        handler: build_release,
    },
    MenuItem {
        label: "Build + Deploy (debug)",
        handler: build_debug_deploy,
    },
    MenuItem {
        label: "Build + Deploy (release)",
        handler: build_release_deploy,
    },
    MenuItem {
        label: "Deploy only",
        handler: deploy,
    },
    MenuItem {
        label: "Clean",
        handler: clean,
    },
    MenuItem {
        label: "Clean + Build (debug)",
        handler: clean_build_debug,
    },
    MenuItem {
        label: "Clean + Build (release)",
        handler: clean_build_release,
    },
    MenuItem {
        label: "Clean + Build + Deploy (debug)",
        handler: clean_build_debug_deploy,
    },
    MenuItem {
        label: "Clean + Build + Deploy (release)",
        handler: clean_build_release_deploy,
    },
    MenuItem {
        label: "Clippy",
        handler: clippy,
    },
    MenuItem {
        label: "Test",
        handler: test,
    },
    MenuItem {
        label: "Check Licenses",
        handler: check_licenses,
    },
    MenuItem {
        label: "Pre-Commit",
        handler: pre_commit,
    },
];

fn interactive_menu() -> Result<(), DynError> {
    println!("\n┌─────────────────────────────────────┐");
    println!("│         Supren Build Menu           │");
    println!("└─────────────────────────────────────┘");
    println!();

    for (i, item) in MENU_ITEMS.iter().enumerate() {
        println!("  {:2}) {}", i + 1, item.label);
    }

    println!();
    print!("Select option [1-{}]: ", MENU_ITEMS.len());
    io::stdout().flush()?;

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let choice = input.trim();

    println!();

    match choice.parse::<usize>() {
        Ok(index) if index >= 1 && index <= MENU_ITEMS.len() => {
            let item = &MENU_ITEMS[index - 1];
            let task_name = format!(
                "cargo xtask {}",
                item.label.to_lowercase().replace(' ', "-")
            );
            run_task(&task_name, || (item.handler)())?;
        }
        _ => {
            eprintln!("Invalid option. Please select 1-{}.", MENU_ITEMS.len());
            std::process::exit(1);
        }
    }

    Ok(())
}

fn project_root() -> PathBuf {
    Path::new(&env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(1)
        .unwrap()
        .to_path_buf()
}

/// Run a command, print what it's doing, and return an error if it fails.
fn run_command<I, S>(
    program: &str,
    args: I,
    working_dir: &Path,
    env_vars: &[(&str, &str)],
) -> Result<(), DynError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr> + std::fmt::Debug,
{
    // Build full command as a string for pretty printing
    let args_vec: Vec<String> = args
        .into_iter()
        .map(|a| a.as_ref().to_string_lossy().into_owned())
        .collect();

    // Print environment variables if set
    if !env_vars.is_empty() {
        let env_str: Vec<String> = env_vars
            .iter()
            .map(|(k, v)| format!("{}={}", k, v))
            .collect();
        println!("▶ Environment: {}", env_str.join(" "));
    }
    println!("▶ Running: {} {}", program, args_vec.join(" "));

    let mut cmd = Command::new(program);
    cmd.current_dir(working_dir)
        .args(&args_vec)
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());

    for (key, value) in env_vars {
        cmd.env(key, value);
    }

    let status = cmd.status()?;

    if !status.success() {
        return Err(format!("Command `{}` failed with status {:?}", program, status).into());
    }

    Ok(())
}

fn build(release: bool) -> Result<(), DynError> {
    let root = project_root();

    // Build args
    let mut build_args = vec![
        "build".to_string(),
        "-Z".to_string(),
        "build-std=core".to_string(),
        "-p".to_string(),
        "supren".to_string(),
        "--target".to_string(),
        "thumbv8m.main-none-eabihf".to_string(),
    ];
    if release {
        build_args.push("--release".to_string());
    }

    // Run cargo build
    run_command("cargo", build_args, &root, &[])?;
    println!("✓ Build completed successfully");

    // Determine build output path
    let elf_path = root
        .join("target")
        .join("thumbv8m.main-none-eabihf")
        .join(if release { "release" } else { "debug" })
        .join("supren");

    let uf2_output = root.join("supren.uf2");

    // Run elf2uf2-rs uf2 conversion
    run_command(
        "elf2uf2-rs",
        [
            "convert",
            "-f",
            "rp2xxx-absolute",
            elf_path.to_str().unwrap(),
            uf2_output.to_str().unwrap(),
        ],
        &root,
        &[],
    )?;
    println!("✓ elf2uf2-rs UF2 conversion completed successfully");

    Ok(())
}

fn find_rp2350_mount() -> Result<PathBuf, DynError> {
    #[cfg(target_os = "windows")]
    {
        // On Windows, check common drive letters
        for letter in b'A'..=b'Z' {
            let drive = format!("{}:\\", letter as char);
            let path = PathBuf::from(&drive);

            // Check if drive exists and has INFO_UF2.TXT (typical for RP2040/RP2350 in bootloader mode)
            if path.exists() {
                let info_file = path.join("INFO_UF2.TXT");
                if info_file.exists() {
                    // Read the file to check if it's an RP2350
                    if let Ok(content) = fs::read_to_string(&info_file)
                        && content.contains("RP2350")
                    {
                        return Ok(path);
                    }
                }
            }
        }
        Err("Could not find RP2350 device. Make sure it's in BOOTSEL mode.".into())
    }

    #[cfg(target_os = "macos")]
    {
        // On macOS, devices are mounted in /Volumes
        let volumes = PathBuf::from("/Volumes");
        if let Ok(entries) = fs::read_dir(volumes) {
            for entry in entries.flatten() {
                let path = entry.path();
                let info_file = path.join("INFO_UF2.TXT");

                if info_file.exists() {
                    if let Ok(content) = fs::read_to_string(&info_file)
                        && content.contains("RP2350")
                    {
                        return Ok(path);
                    }
                }
            }
        }
        Err("Could not find RP2350 device. Make sure it's in BOOTSEL mode.".into())
    }

    #[cfg(target_os = "linux")]
    {
        // attempt to force a mount first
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
            let info_file = mount_point.join("INFO_UF2.TXT");

            if info_file.exists() {
                let content = fs::read_to_string(&info_file)?;
                if content.contains("RP2350") {
                    return Ok(mount_point);
                }
            }
        }

        Err("Could not find RP2350 device. Make sure it's mounted and in BOOTSEL mode.".into())
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        Err("Unsupported operating system for auto-deploy".into())
    }
}

/// Attempts to trigger bootloader mode via USB serial command
fn try_usb_bootloader() -> Result<(), DynError> {
    println!("🔌 Attempting to trigger bootloader via USB...");
    
    // Try to find Supren device on available serial ports
    let ports = serialport::available_ports()?;
    
    for port_info in ports {
        // Look for common USB serial identifiers
        // The VID/PID we set was 0x16c0/0x27dd
        let is_candidate = match &port_info.port_type {
            serialport::SerialPortType::UsbPort(info) => {
                info.vid == 0x16c0 && info.pid == 0x27dd
            }
            _ => {
                // On some systems, USB serial shows up without detailed info
                // Try any port that looks like it could be our device
                port_info.port_name.contains("ACM") || 
                port_info.port_name.contains("USB")
            }
        };
        
        if !is_candidate {
            continue;
        }
        
        println!("   Found potential device at: {}", port_info.port_name);
        
        // Try to open and send command
        if let Ok(mut port) = serialport::new(&port_info.port_name, 115200)
            .timeout(Duration::from_millis(1000))
            .open()
        {
            println!("   Sending BOOTLOADER command...");
            
            // Send the bootloader command
            if port.write_all(b"BOOTLOADER\n").is_ok() {
                // Wait a moment for response and device reset
                std::thread::sleep(Duration::from_millis(500));
                println!("✓ Bootloader command sent successfully!");
                return Ok(());
            }
        }
    }
    
    Err("No Supren device found on USB serial ports".into())
}

fn deploy() -> Result<(), DynError> {
    let root = project_root();
    let uf2_file = root.join("supren.uf2");

    if !uf2_file.exists() {
        return Err("supren.uf2 not found. Run 'cargo xtask build-debug' or 'cargo xtask build-release' first.".into());
    }

    // First, try to trigger bootloader via USB serial
    match try_usb_bootloader() {
        Ok(_) => {
            println!("   Device should be entering bootloader mode...");
            // Give it a moment to reset
            std::thread::sleep(Duration::from_millis(50));
        }
        Err(e) => {
            println!("⚠ USB bootloader trigger failed: {}", e);
            println!("   Falling back to manual BOOTSEL mode...");
        }
    }

    println!("\n🔍 Searching for RP2350 device...");
    println!("   If device didn't auto-reset, put it in BOOTSEL mode:");
    println!("   (Hold BOOTSEL button while connecting USB");
    println!("   Or hold RESET and BOOTSEL buttons letting go of RESET first)");

    let timeout = std::time::Duration::from_secs(30);
    let start = std::time::Instant::now();
    let check_interval = std::time::Duration::from_millis(500);

    let mount_point = loop {
        match find_rp2350_mount() {
            Ok(path) => break path,
            Err(_) => {
                if start.elapsed() >= timeout {
                    return Err("Timeout: Could not find RP2350 device after 30 seconds.\nMake sure the device is in BOOTSEL mode.".into());
                }
                // Show a dot every second to indicate we're still searching
                if start.elapsed().as_millis() % 1000 < 500 {
                    print!(".");
                    use std::io::{self, Write};
                    io::stdout().flush().ok();
                }
                std::thread::sleep(check_interval);
            }
        }
    };

    println!("\n✓ Found RP2350 at: {}", mount_point.display());

    let dest = mount_point.join("supren.uf2");
    println!("▶ Copying {} to {}", uf2_file.display(), dest.display());

    fs::copy(&uf2_file, &dest)?;

    println!("✓ Deploy completed successfully!");
    println!("  The device should automatically reset and run the new firmware.");

    Ok(())
}

fn clean() -> Result<(), DynError> {
    let root = project_root();

    println!("🧹 Cleaning build artifacts...");

    // Remove target folder
    let release_directory = root.join("target").join("thumbv8m.main-none-eabihf");
    if release_directory.exists() {
        fs::remove_dir_all(&release_directory)?;
        println!("✓ Removed target directory");
    } else {
        println!("  (target directory not found, skipping)");
    }

    // Remove .uf2 file
    let uf2_file = root.join("supren.uf2");
    if uf2_file.exists() {
        fs::remove_file(&uf2_file)?;
        println!("✓ Removed supren.uf2");
    } else {
        println!("  (supren.uf2 not found, skipping)");
    }

    // Remove .map file
    let map_file = root.join("memory.map");
    if map_file.exists() {
        fs::remove_file(&map_file)?;
        println!("✓ Removed memory.map");
    } else {
        println!("  (memory.map not found, skipping)");
    }

    println!("✓ Clean completed successfully!");

    Ok(())
}

fn clippy() -> Result<(), DynError> {
    let deny_warnings = &[("RUSTFLAGS", "-D warnings")];

    println!("🧹 Running Clippy on supren (embedded)...");
    run_command(
        "cargo",
        [
            "clippy",
            "-p",
            "supren",
            "--target",
            "thumbv8m.main-none-eabihf",
            "--all-features",
            "--no-deps",
            "--",
            "-D",
            "warnings",
        ],
        &project_root(),
        deny_warnings,
    )?;

    println!("🧹 Running Clippy on xtask (host)...");
    run_command(
        "cargo",
        [
            "clippy",
            "-p",
            "xtask",
            "--all-features",
            "--no-deps",
            "--",
            "-D",
            "warnings",
        ],
        &project_root(),
        deny_warnings,
    )?;
    Ok(())
}

fn test() -> Result<(), DynError> {
    println!("▶ Running tests on supren-core...");
    run_command("cargo", ["test", "-p", "supren-core"], &project_root(), &[])?;
    Ok(())
}

fn fmt() -> Result<(), DynError> {
    println!("▶ Running cargo fmt...");
    run_command("cargo", ["fmt"], &project_root(), &[])?;
    Ok(())
}

fn analyze() -> Result<(), DynError> {
    let project_root = project_root();
    let memory_x = project_root.join("supren").join("memory.x");
    let memory_map = project_root.join("memory.map");

    if !memory_map.exists() {
        return Err("memory.map not found. Run 'cargo xtask build-debug' or 'cargo xtask build-release' first.".into());
    }

    if !memory_x.exists() {
        return Err("memory.x not found in supren/ directory.".into());
    }

    print_memory_summary(&memory_x, &memory_map)?;
    Ok(())
}

// Memory analysis code below

#[derive(Debug)]
struct MemoryRegion {
    name: String,
    origin: u64,
    length: u64,
    used: u64,
}

fn parse_memory_x(path: &Path) -> Result<Vec<MemoryRegion>, DynError> {
    let content = fs::read_to_string(path)?;
    let mut regions = Vec::new();

    for line in content.lines() {
        let line = line.trim();
        // Look for lines like: FLASH : ORIGIN = 0x10000000, LENGTH = 8192K
        if line.contains("ORIGIN") && line.contains("LENGTH") && line.contains(':') {
            // Extract name (everything before the colon, removing attributes in parens)
            if let Some(name_part) = line.split(':').next() {
                let name = name_part
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_string();

                if name.is_empty() {
                    continue;
                }

                match (
                    extract_hex_value(line, "ORIGIN"),
                    extract_size_value(line, "LENGTH"),
                ) {
                    (Ok(origin), Ok(length)) => {
                        regions.push(MemoryRegion {
                            name,
                            origin,
                            length,
                            used: 0,
                        });
                    }
                    (Err(e), _) => {
                        eprintln!("Warning: Failed to parse ORIGIN for {}: {}", name, e);
                    }
                    (_, Err(e)) => {
                        eprintln!("Warning: Failed to parse LENGTH for {}: {}", name, e);
                    }
                }
            }
        }
    }

    Ok(regions)
}

fn extract_hex_value(line: &str, key: &str) -> Result<u64, DynError> {
    // Find the key in the line
    if let Some(pos) = line.find(key) {
        let after_key = &line[pos + key.len()..];

        // Look for the hex value after '='
        if let Some(eq_pos) = after_key.find('=') {
            let after_eq = &after_key[eq_pos + 1..];

            // Find the hex number (0x...)
            for token in after_eq.split(&[',', ' ', '\t'][..]) {
                let token = token.trim();
                if let Some(hex_str) = token.strip_prefix("0x") {
                    // Take only hex digits
                    let hex_clean: String = hex_str
                        .chars()
                        .take_while(|c| c.is_ascii_hexdigit())
                        .collect();

                    if !hex_clean.is_empty() {
                        return Ok(u64::from_str_radix(&hex_clean, 16)?);
                    }
                }
            }
        }
    }
    Err(format!("Could not find hex value for key: {}", key).into())
}

fn extract_size_value(line: &str, key: &str) -> Result<u64, DynError> {
    // Find the key in the line
    if let Some(pos) = line.find(key) {
        let after_key = &line[pos + key.len()..];

        // Look for the value after '='
        if let Some(eq_pos) = after_key.find('=') {
            let after_eq = &after_key[eq_pos + 1..];

            // Parse the size value
            for token in after_eq.split(&[',', ' ', '\t'][..]) {
                let token = token.trim();
                if token.is_empty() {
                    continue;
                }

                // Handle suffixes like K, M
                if let Some(num_str) = token.strip_suffix('K').or_else(|| token.strip_suffix('k')) {
                    if let Ok(num) = num_str.parse::<u64>() {
                        return Ok(num * 1024);
                    }
                } else if let Some(num_str) =
                    token.strip_suffix('M').or_else(|| token.strip_suffix('m'))
                {
                    if let Ok(num) = num_str.parse::<u64>() {
                        return Ok(num * 1024 * 1024);
                    }
                } else if let Some(stripped) = token.strip_prefix("0x") {
                    // Hex value
                    let hex_str: String = stripped
                        .chars()
                        .take_while(|c| c.is_ascii_hexdigit())
                        .collect();
                    if !hex_str.is_empty() {
                        return Ok(u64::from_str_radix(&hex_str, 16)?);
                    }
                } else if let Ok(num) = token.parse::<u64>() {
                    // Plain decimal number
                    return Ok(num);
                }
            }
        }
    }
    Err(format!("Could not find size value for key: {}", key).into())
}

fn parse_memory_map(path: &Path, regions: &mut [MemoryRegion]) -> Result<(), DynError> {
    let content = fs::read_to_string(path)?;

    // Parse rust-lld format: VMA      LMA     Size Align Out     In      Symbol
    for line in content.lines() {
        let line = line.trim();

        // Skip header and empty lines
        if line.is_empty() || line.starts_with("VMA") {
            continue;
        }

        // Split by whitespace
        let parts: Vec<&str> = line.split_whitespace().collect();

        // We need at least VMA, LMA, and Size (first 3 columns)
        if parts.len() >= 3 {
            // Try to parse VMA (address) and Size
            if let (Ok(addr), Ok(size)) = (parse_address(parts[0]), parse_address(parts[2])) {
                // Only count non-zero sizes
                if size > 0 {
                    // Find which region this address belongs to
                    for region in regions.iter_mut() {
                        if addr >= region.origin && addr < region.origin + region.length {
                            region.used += size;
                            break;
                        }
                    }
                }
            }
        }
    }

    Ok(())
}

fn parse_address(s: &str) -> Result<u64, std::num::ParseIntError> {
    if let Some(hex) = s.strip_prefix("0x") {
        u64::from_str_radix(hex, 16)
    } else {
        // Try parsing as hex first (map files often omit 0x prefix)
        if s.chars().all(|c| c.is_ascii_hexdigit()) {
            u64::from_str_radix(s, 16)
        } else {
            s.parse()
        }
    }
}

fn estimate_persistent_flash_usage() -> u64 {
    // Sequential-storage map format overhead per item:
    // - Item header: key (2 bytes) + data length (2 bytes) = 4 bytes
    // - CRC: 4 bytes
    // - Padding to 4-byte alignment
    const ITEM_OVERHEAD: u64 = 8; // Header + CRC
    const ALIGNMENT: u64 = 4;

    // Calculate aligned size for each item
    fn aligned_size(data_size: u64) -> u64 {
        let total = data_size + ITEM_OVERHEAD;
        total.div_ceil(ALIGNMENT) * ALIGNMENT
    }

    let global_settings_size = aligned_size(GlobalSettings::POSTCARD_MAX_SIZE as u64);
    let single_profile_size = aligned_size(Profile::POSTCARD_MAX_SIZE as u64);

    global_settings_size + (single_profile_size * NUM_PROFILES as u64)
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{} MB", bytes / (1024 * 1024))
    } else if bytes >= 1024 {
        format!("{} KB", bytes / 1024)
    } else {
        format!("{} B", bytes)
    }
}

fn print_memory_summary(memory_x_path: &Path, memory_map_path: &Path) -> Result<(), DynError> {
    let mut regions = parse_memory_x(memory_x_path)?;
    parse_memory_map(memory_map_path, &mut regions)?;

    println!("\nMemory region         Used Size  Region Size  %age Used");

    for region in &mut regions {
        // Special handling for estimating PERSISTENT_FLASH
        if region.name == "PERSISTENT_FLASH" {
            let estimated_usage = estimate_persistent_flash_usage();
            region.used = estimated_usage;
        }

        let percentage = if region.length > 0 {
            (region.used as f64 / region.length as f64) * 100.0
        } else {
            0.0
        };

        let indicator = if region.name == "PERSISTENT_FLASH" {
            " (estimated)"
        } else {
            ""
        };

        println!(
            "{:>18}: {:>11}  {:>11}  {:>8.2}%{}",
            region.name,
            format_size(region.used),
            format_size(region.length),
            percentage,
            indicator
        );
    }

    Ok(())
}
