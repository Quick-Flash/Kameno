/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fs;
use std::path::Path;

use supren_core::boot_config::ESTIMATED_BOOT_CONFIG_USAGE;
use supren_core::settings::{ESTIMATED_GAME_DATA_FLASH_USAGE, ESTIMATED_STORAGE_USAGE};

use crate::build::DynError;

#[derive(Debug)]
struct MemoryRegion {
    name: String,
    origin: u64,
    length: u64,
    used: u64,
}

#[derive(Debug, Clone)]
pub struct MemoryInfo {
    pub name: String,
    pub used: u64,
    pub total: u64,
}

pub fn read_memory_summary(project_root: &Path) -> Result<Vec<MemoryInfo>, DynError> {
    let memory_x = project_root.join("supren").join("memory.x");
    let memory_map = project_root.join("memory.map");
    if !memory_map.exists() || !memory_x.exists() {
        return Ok(vec![]);
    }
    let mut regions = parse_memory_x(&memory_x)?;
    parse_memory_map(&memory_map, &mut regions)?;
    Ok(regions
        .into_iter()
        .filter(|r| {
            matches!(
                r.name.as_str(),
                "FLASH" | "RAM" | "PERSISTENT_FLASH" | "BOOT_CONFIG"
            )
        })
        .map(|r| {
            let used = if r.name == "PERSISTENT_FLASH" {
                (ESTIMATED_STORAGE_USAGE + ESTIMATED_GAME_DATA_FLASH_USAGE) as u64
            } else if r.name == "BOOT_CONFIG" {
                ESTIMATED_BOOT_CONFIG_USAGE as u64
            } else {
                r.used
            };
            MemoryInfo {
                name: r.name,
                used,
                total: r.length,
            }
        })
        .collect())
}

pub fn analyze(project_root: &Path) -> Result<(), DynError> {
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

fn parse_memory_x(path: &Path) -> Result<Vec<MemoryRegion>, DynError> {
    let content = fs::read_to_string(path)?;
    let mut regions = Vec::new();

    for line in content.lines() {
        let line = line.trim();
        if line.contains("ORIGIN")
            && line.contains("LENGTH")
            && line.contains(':')
            && let Some(name_part) = line.split(':').next()
        {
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

    Ok(regions)
}

fn extract_hex_value(line: &str, key: &str) -> Result<u64, DynError> {
    if let Some(pos) = line.find(key) {
        let after_key = &line[pos + key.len()..];

        if let Some(eq_pos) = after_key.find('=') {
            let after_eq = &after_key[eq_pos + 1..];

            for token in after_eq.split(&[',', ' ', '\t'][..]) {
                let token = token.trim();
                if let Some(hex_str) = token.strip_prefix("0x") {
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
    if let Some(pos) = line.find(key) {
        let after_key = &line[pos + key.len()..];

        if let Some(eq_pos) = after_key.find('=') {
            let after_eq = &after_key[eq_pos + 1..];

            for token in after_eq.split(&[',', ' ', '\t'][..]) {
                let token = token.trim();
                if token.is_empty() {
                    continue;
                }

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
                    let hex_str: String = stripped
                        .chars()
                        .take_while(|c| c.is_ascii_hexdigit())
                        .collect();
                    if !hex_str.is_empty() {
                        return Ok(u64::from_str_radix(&hex_str, 16)?);
                    }
                } else if let Ok(num) = token.parse::<u64>() {
                    return Ok(num);
                }
            }
        }
    }
    Err(format!("Could not find size value for key: {}", key).into())
}

fn parse_memory_map(path: &Path, regions: &mut [MemoryRegion]) -> Result<(), DynError> {
    let content = fs::read_to_string(path)?;

    // LLD indents object files and symbols in the Out/In/Symbol columns,
    // after the addresses, not at the start of the line.
    let output_column = content
        .lines()
        .find(|line| line.trim_start().starts_with("VMA"))
        .and_then(|line| line.find("Out"))
        .ok_or("Linker map has no output-section column")?;

    for raw_line in content.lines() {
        if !raw_line
            .get(output_column..)
            .is_some_and(|section| section.starts_with('.'))
        {
            continue;
        }

        let line = raw_line.trim();

        if line.is_empty() || line.starts_with("VMA") {
            continue;
        }

        let parts: Vec<&str> = line.split_whitespace().collect();

        if parts.len() >= 5
            && parts[4].starts_with('.')
            && let (Ok(addr), Ok(load_addr), Ok(size)) = (
                parse_address(parts[0]),
                parse_address(parts[1]),
                parse_address(parts[2]),
            )
            && size > 0
        {
            for region in regions.iter_mut() {
                if addr >= region.origin && addr < region.origin + region.length {
                    if region.name == "RAM" {
                        // Core-0 stack starts beyond allocated section span.
                        // Alignment gaps cannot be reclaimed by that stack.
                        region.used = region.used.max(addr + size - region.origin);
                    } else if region.name != "FLASH" {
                        region.used += size;
                    }
                    break;
                }
            }

            // Count each output section's stored image in FLASH. This catches
            // initialized RAM data and both overlay images; VMA=LMA sections
            // are still counted only once because FLASH comes only from LMA.
            if let Some(flash) = regions.iter_mut().find(|region| {
                region.name == "FLASH"
                    && load_addr >= region.origin
                    && load_addr < region.origin + region.length
            }) {
                flash.used += size;
            }
        }
    }

    Ok(())
}

fn parse_address(s: &str) -> Result<u64, std::num::ParseIntError> {
    if let Some(hex) = s.strip_prefix("0x") {
        u64::from_str_radix(hex, 16)
    } else {
        if s.chars().all(|c| c.is_ascii_hexdigit()) {
            u64::from_str_radix(s, 16)
        } else {
            s.parse()
        }
    }
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.2} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}

fn print_memory_summary(memory_x_path: &Path, memory_map_path: &Path) -> Result<(), DynError> {
    let mut regions = parse_memory_x(memory_x_path)?;
    parse_memory_map(memory_map_path, &mut regions)?;

    println!("\nMemory region         Used Size  Region Size  %age Used");

    for region in &mut regions {
        if region.name == "PERSISTENT_FLASH" {
            region.used = (ESTIMATED_STORAGE_USAGE + ESTIMATED_GAME_DATA_FLASH_USAGE) as u64;
        } else if region.name == "BOOT_CONFIG" {
            region.used = ESTIMATED_BOOT_CONFIG_USAGE as u64;
        }

        let percentage = if region.length > 0 {
            (region.used as f64 / region.length as f64) * 100.0
        } else {
            0.0
        };

        let indicator = if matches!(region.name.as_str(), "PERSISTENT_FLASH" | "BOOT_CONFIG") {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_counts_output_sections_without_dot_prefixed_nested_symbols() {
        let path = std::env::temp_dir().join(format!("supren-map-{}.map", std::process::id()));
        std::fs::write(
            &path,
            concat!(
                "     VMA      LMA     Size Align Out     In      Symbol\n",
                "20000000 10000000      100     8 .data\n",
                "20000000 10000000      100     8         object:(.data)\n",
                "20000000 10000000      100     1                 .L_MergedGlobals\n",
                "20000100 20000100      200     8 .bss\n",
                "20000100 20000100      200     8         .bss.nested\n",
            ),
        )
        .unwrap();
        let mut regions = vec![MemoryRegion {
            name: "RAM".into(),
            origin: 0x20000000,
            length: 0x80000,
            used: 0,
        }];
        let result = parse_memory_map(&path, &mut regions);
        std::fs::remove_file(path).unwrap();
        result.unwrap();
        assert_eq!(regions[0].used, 0x300);
    }

    #[test]
    fn ram_usage_includes_alignment_gaps_before_and_between_sections() {
        let path = std::env::temp_dir().join(format!("supren-map-gaps-{}.map", std::process::id()));
        std::fs::write(
            &path,
            concat!(
                "     VMA      LMA     Size Align Out     In      Symbol\n",
                "20000100 10000000      100     8 .data\n",
                "20000800 20000800      100  2048 .bss\n",
            ),
        )
        .unwrap();
        let mut regions = vec![MemoryRegion {
            name: "RAM".into(),
            origin: 0x20000000,
            length: 0x80000,
            used: 0,
        }];
        let result = parse_memory_map(&path, &mut regions);
        std::fs::remove_file(path).unwrap();
        result.unwrap();
        assert_eq!(regions[0].used, 0x900);
    }

    #[test]
    fn reports_flash_load_images_and_ram_overlay_high_water_once() {
        let root = std::env::temp_dir().join(format!("supren-overlay-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let memory_x = root.join("memory.x");
        let memory_map = root.join("memory.map");
        std::fs::write(
            &memory_x,
            concat!(
                "MEMORY {\n",
                "    FLASH : ORIGIN = 0x10000000, LENGTH = 1M\n",
                "    RAM : ORIGIN = 0x20000000, LENGTH = 512K\n",
                "}\n",
            ),
        )
        .unwrap();
        std::fs::write(
            &memory_map,
            concat!(
                "     VMA      LMA     Size Align Out     In      Symbol\n",
                "10000000 10000000      100     8 .text\n",
                "20000000 10000100       80     8 .data\n",
                "20000100 20000100      200     8 .overlay_data\n",
                "20000100 10000180       80     8 .overlay_a\n",
                "20000100 10000200       90     8 .overlay_b\n",
            ),
        )
        .unwrap();

        let mut regions = parse_memory_x(&memory_x).unwrap();
        assert_eq!(
            regions
                .iter()
                .map(|region| region.name.as_str())
                .collect::<Vec<_>>(),
            ["FLASH", "RAM"]
        );
        parse_memory_map(&memory_map, &mut regions).unwrap();
        std::fs::remove_dir_all(root).unwrap();

        assert_eq!(regions[0].used, 0x290); // text + data + both overlay images
        assert_eq!(regions[1].used, 0x300); // physical RAM high-water mark
    }

    #[test]
    fn test_format_size() {
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(1024), "1.00 KB");
        assert_eq!(format_size(2048), "2.00 KB");
        assert_eq!(format_size(1024 * 1024), "1.00 MB");
        assert_eq!(format_size(5 * 1024 * 1024), "5.00 MB");
        // Fractional sizes -- the whole point of this format: small
        // build-size changes should stay visible instead of rounding
        // away to the same whole-unit string every time.
        assert_eq!(format_size((1.2 * 1024.0 * 1024.0) as u64), "1.20 MB");
        assert_eq!(format_size((1.05 * 1024.0 * 1024.0) as u64), "1.05 MB");
    }

    #[test]
    fn test_parse_address_hex_with_prefix() {
        assert_eq!(parse_address("0x400").unwrap(), 1024);
        assert_eq!(parse_address("0x100000").unwrap(), 1024 * 1024);
    }

    #[test]
    fn test_parse_address_hex_without_prefix() {
        // All hex digits are treated as hex even without 0x prefix
        assert_eq!(parse_address("400").unwrap(), 0x400); // 1024 decimal
        assert_eq!(parse_address("20000000").unwrap(), 0x20000000);
    }

    #[test]
    fn test_parse_address_mixed() {
        // Contains non-hex chars, so it's parsed as decimal
        assert_eq!(parse_address("1g00").is_err(), true); // 'g' is not hex
    }

    #[test]
    fn test_memory_region_default() {
        let region = MemoryRegion {
            name: "TEST".to_string(),
            origin: 0,
            length: 0,
            used: 0,
        };
        assert_eq!(region.name, "TEST");
        assert_eq!(region.origin, 0);
        assert_eq!(region.length, 0);
        assert_eq!(region.used, 0);
    }
}
