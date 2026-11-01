/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `cargo xtask nes-play-device`: flashes the release probe build, opens the
//! NES entry with a ROM from the SD card's `/NES` over USB, and prints
//! `nes-play` RTT lines and errors.

use std::path::Path;
use std::time::{Duration, Instant};

use object::{Object, ObjectSection, ObjectSymbol, SymbolKind};

use crate::build::{DynError, build_probe_release_elf_quiet};
use crate::play_device::{run_on_device, short_name};

/// Logged when a NES ROM starts.
const PLAY_STARTED: &str = "nes-play start";

/// Plays ROM file `rom` from `/NES` for `seconds` after it starts, printing
/// the session's speed lines.
pub fn play(project_root: &Path, rom: &str, seconds: u64, dry_run: bool) -> Result<(), DynError> {
    // A/B measurements must run the saved image, even after source changes.
    let elf = match std::env::var_os("NES_PLAY_ELF") {
        Some(path) => path.into(),
        None => build_probe_release_elf_quiet(project_root)?,
    };
    if dry_run {
        println!("NES probe build: {}", elf.display());
        return Ok(());
    }
    let symbols = nes_symbols(&elf)?;
    let mut started = false;
    // The firmware consumes suffixes; marker matching uses plain file name.
    let (device_rom, profile) = strip_diagnostic_suffixes(rom);
    let marker = format!("{PLAY_STARTED} {device_rom} ");
    // NES_VERBOSE=1 prints every line until the ROM starts.
    let verbose = std::env::var_os("NES_VERBOSE").is_some();
    run_on_device(&elf, "NES", b"NES", rom.as_bytes(), &mut |line| {
        if (verbose && !started)
            || line.contains("nes-play list")
            || line.contains("nes-play autostart")
            || line.contains("nes-play open")
            || line.contains("nes-play phase")
        {
            println!("{line}");
        }
        // Lines before this ROM's start may be left over from an earlier run.
        if !started && line.contains(&marker) {
            started = true;
            println!("{}", line.trim_start_matches("INFO ").trim());
            return Some(Instant::now() + Duration::from_secs(seconds));
        }
        if let Some(sample) = line
            .split_once("nes-play sample ")
            .map(|(_, sample)| sample)
            .filter(|_| profile)
        {
            println!("sample {sample} {}", sample_site(&symbols, sample));
        } else if started && line.contains("nes-play") {
            println!("{}", line.trim_start_matches("INFO ").trim());
        }
        None
    })?;
    if started {
        Ok(())
    } else {
        Err("the ROM did not start".into())
    }
}

fn strip_diagnostic_suffixes(mut name: &str) -> (&str, bool) {
    let mut profile = false;
    loop {
        if let Some(plain) = name.strip_suffix("#input") {
            name = plain;
        } else if let Some(plain) = name.strip_suffix("#profile") {
            name = plain;
            profile = true;
        } else {
            return (name, profile);
        }
    }
}

#[derive(Clone, Debug)]
struct FunctionSymbol {
    section: String,
    start: u64,
    end: u64,
    name: String,
}

fn nes_symbols(elf: &Path) -> Result<Vec<FunctionSymbol>, DynError> {
    let data = std::fs::read(elf)?;
    let file = object::File::parse(&*data)?;
    let section = file
        .sections()
        .find(|section| section.name().is_ok_and(|name| name == ".nes_code"))
        .ok_or("ELF has no .nes_code section")?;
    let section_index = section.index();
    Ok(file
        .symbols()
        .filter(|symbol| {
            symbol.size() > 0
                && symbol.kind() == SymbolKind::Text
                && symbol.section_index() == Some(section_index)
        })
        .filter_map(|symbol| {
            let raw_name = symbol.name().ok()?.to_string();
            let name = addr2line::demangle(&raw_name, gimli::DW_LANG_Rust).unwrap_or(raw_name);
            let start = symbol.address() & !1;
            Some(FunctionSymbol {
                section: ".nes_code".into(),
                start,
                end: start + symbol.size(),
                name,
            })
        })
        .collect())
}

/// Function and offset for sample bucket center, among symbols owned by
/// .nes_code.
fn sample_function(symbols: &[FunctionSymbol], site: u64) -> Option<String> {
    symbols
        .iter()
        .filter(|symbol| {
            symbol.section == ".nes_code" && (symbol.start..symbol.end).contains(&site)
        })
        .min_by_key(|symbol| symbol.end - symbol.start)
        .map(|symbol| format!("{}+{:#x}", short_name(&symbol.name), site - symbol.start))
}

/// Function and offset for a sample line's 64-byte bucket (`<hex addr>
/// <tenths>`), sampled mid-bucket.
fn sample_site(symbols: &[FunctionSymbol], sample: &str) -> String {
    let Some(address) = sample
        .split_whitespace()
        .next()
        .and_then(|hex| u64::from_str_radix(hex, 16).ok())
    else {
        return String::new();
    };
    let site = address + 32;
    sample_function(symbols, site).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{FunctionSymbol, sample_function, strip_diagnostic_suffixes};

    #[test]
    fn same_vma_symbols_resolve_only_against_nes_section() {
        let symbols = [
            FunctionSymbol {
                section: ".gb_code".into(),
                start: 0x2000,
                end: 0x2040,
                name: "Gb::read_wram32".into(),
            },
            FunctionSymbol {
                section: ".nes_code".into(),
                start: 0x2000,
                end: 0x2080,
                name: "Nes::render_line".into(),
            },
        ];
        assert_eq!(
            sample_function(&symbols, 0x2010).as_deref(),
            Some("Nes::render_line+0x10")
        );
    }

    #[test]
    fn strips_profile_and_input_suffixes_in_both_orders() {
        assert_eq!(
            strip_diagnostic_suffixes("Punch-Out.nes"),
            ("Punch-Out.nes", false)
        );
        assert_eq!(
            strip_diagnostic_suffixes("Punch-Out.nes#input"),
            ("Punch-Out.nes", false)
        );
        assert_eq!(
            strip_diagnostic_suffixes("Punch-Out.nes#profile"),
            ("Punch-Out.nes", true)
        );
        assert_eq!(
            strip_diagnostic_suffixes("Punch-Out.nes#input#profile"),
            ("Punch-Out.nes", true)
        );
        assert_eq!(
            strip_diagnostic_suffixes("Punch-Out.nes#profile#input"),
            ("Punch-Out.nes", true)
        );
    }
}
