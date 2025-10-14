use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

type DynError = Box<dyn std::error::Error>;

fn main() {
    if let Err(e) = try_main() {
        eprintln!("{}", e);
        std::process::exit(1);
    }
}

fn try_main() -> Result<(), DynError> {
    let task = env::args().nth(1);
    match task.as_deref() {
        Some("build-debug") => {
            build(false)?;
        },
        Some("build-release") => {
            build(true)?;
        },
        _ => print_help(),
    }

    analyze()?;

    Ok(())
}

fn print_help() {
    eprintln!(
        r#"Tasks:
  build           Build the firmware
  analyze         Analyze memory usage from existing build
  build-analyze   Build and then analyze memory
"#
    )
}

fn project_root() -> PathBuf {
    Path::new(&env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(1)
        .unwrap()
        .to_path_buf()
}

/// Run a command, print what it's doing, and return an error if it fails.
fn run_command<I, S>(program: &str, args: I, working_dir: &Path) -> Result<(), DynError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr> + std::fmt::Debug,
{
    // Build full command as a string for pretty printing
    let args_vec: Vec<String> = args
        .into_iter()
        .map(|a| a.as_ref().to_string_lossy().into_owned())
        .collect();

    println!(
        "\n▶ Running: {} {}",
        program,
        args_vec.join(" ")
    );

    let status = Command::new(program)
        .current_dir(working_dir)
        .args(&args_vec)
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()?;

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
        "-p".to_string(),
        "supren".to_string(),
        "--target".to_string(),
        "thumbv8m.main-none-eabihf".to_string(),
    ];
    if release {
        build_args.push("--release".to_string());
    }

    // Run cargo build
    run_command("cargo", build_args, &root)?;
    println!("✓ Build completed successfully");

    // Determine build output path
    let elf_path = root
        .join("target")
        .join("thumbv8m.main-none-eabihf")
        .join(if release { "release" } else { "debug" })
        .join("supren");

    let uf2_output = root.join("supren.uf2");

    // Run picotool uf2 conversion
    run_command(
        "picotool",
        [
            "uf2",
            "convert",
            elf_path.to_str().unwrap(),
            "-t",
            "elf",
            uf2_output.to_str().unwrap(),
        ],
        &root,
    )?;
    println!("✓ Picotool UF2 conversion completed successfully");

    Ok(())
}

fn analyze() -> Result<(), DynError> {
    let project_root = project_root();
    let memory_x = project_root.join("supren").join("memory.x");
    let memory_map = project_root.join("memory.map");

    if !memory_map.exists() {
        return Err("memory.map not found. Run 'cargo xtask build' first.".into());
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
                    .trim()
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_string();

                if name.is_empty() {
                    continue;
                }

                match (extract_hex_value(line, "ORIGIN"), extract_size_value(line, "LENGTH")) {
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
                    let hex_clean: String = hex_str.chars()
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
                } else if let Some(num_str) = token.strip_suffix('M').or_else(|| token.strip_suffix('m')) {
                    if let Ok(num) = num_str.parse::<u64>() {
                        return Ok(num * 1024 * 1024);
                    }
                } else if token.starts_with("0x") {
                    // Hex value
                    let hex_str: String = token[2..].chars()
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

fn parse_memory_map(path: &Path, regions: &mut Vec<MemoryRegion>) -> Result<(), DynError> {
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
            if let (Ok(addr), Ok(size)) = (
                parse_address(parts[0]),
                parse_address(parts[2])
            ) {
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

    for region in &regions {
        let percentage = if region.length > 0 {
            (region.used as f64 / region.length as f64) * 100.0
        } else {
            0.0
        };

        println!(
            "{:>18}: {:>11}  {:>11}  {:>8.2}%",
            region.name,
            format_size(region.used),
            format_size(region.length),
            percentage
        );
    }

    Ok(())
}