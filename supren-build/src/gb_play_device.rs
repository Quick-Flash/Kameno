/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `cargo xtask gb-play-device`: flashes the release probe build (with the
//! games' `gb-diagnostics`; settings flash is not touched), opens the Game
//! Boy entry with a ROM from the SD card's `/GB` over the USB protocol, and
//! prints only the `gb-play` RTT lines and errors.

use std::path::Path;
use std::time::{Duration, Instant};

use object::{Object, ObjectSection, ObjectSymbol, SymbolKind};

use crate::build::{DynError, build_probe_release_elf_quiet};
use crate::no_panic::dwarf::DebugInfo;
use crate::play_device::{run_on_device, short_name};

/// Logged when a Game Boy ROM starts.
const PLAY_STARTED: &str = "gb-play start";

/// Plays ROM file `rom` from `/GB` for `seconds` after it starts, printing
/// the session's speed lines.
pub fn play(project_root: &Path, rom: &str, seconds: u64) -> Result<(), DynError> {
    // GB_PLAY_ELF runs a saved ELF (e.g. a diagnostics build) instead.
    let elf = match std::env::var_os("GB_PLAY_ELF") {
        Some(path) => path.into(),
        None => build_probe_release_elf_quiet(project_root)?,
    };
    let debug = DebugInfo::load(&elf)?;
    let symbols = gb_symbols(&elf)?;
    let mut started = false;
    // `<rom>#profile` also logs PC samples from 10 s in; `<rom>#input`
    // plays scripted buttons.
    let marker = format!(
        "{PLAY_STARTED} {} ",
        rom.trim_end_matches("#profile").trim_end_matches("#input")
    );
    // GB_VERBOSE=1 prints every line until the ROM starts.
    let verbose = std::env::var_os("GB_VERBOSE").is_some();
    // GB_SHOW_DIAG=1 also prints diagnostics-build `DIAG` lines once started.
    let show_diag = std::env::var_os("GB_SHOW_DIAG").is_some();
    run_on_device(&elf, "GB", b"Game Boy", rom.as_bytes(), &mut |line| {
        if (verbose && !started)
            || line.contains("gb-play list")
            || line.contains("gb-play autostart")
            || line.contains("gb-play open")
        {
            println!("{line}");
        }
        // Lines before this ROM's start may be left over from an earlier run.
        if !started && line.contains(&marker) {
            started = true;
            println!("{}", line.trim_start_matches("INFO ").trim());
            return Some(Instant::now() + Duration::from_secs(seconds));
        }
        if show_diag && started && line.contains("DIAG ") {
            println!("{line}");
        }
        if let Some(sample) = line.split_once("gb-play sample ").map(|(_, s)| s) {
            println!("sample {sample} {}", sample_site(&debug, &symbols, sample));
        } else if started && line.contains("gb-play") {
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

/// Functions in `.gb_code` as (start, end, demangled name). The session RAM
/// code images share addresses, so DWARF alone can name another image's code.
fn gb_symbols(elf: &Path) -> Result<Vec<(u64, u64, String)>, DynError> {
    let data = std::fs::read(elf)?;
    let file = object::File::parse(&*data)?;
    let section = file
        .sections()
        .find(|section| section.name().is_ok_and(|name| name == ".gb_code"))
        .ok_or("ELF has no .gb_code section")?
        .index();
    Ok(file
        .symbols()
        .filter(|symbol| {
            symbol.size() > 0
                && symbol.kind() == SymbolKind::Text
                && symbol.section_index() == Some(section)
        })
        .filter_map(|symbol| {
            let raw = symbol.name().ok()?.to_string();
            let name = addr2line::demangle(&raw, gimli::DW_LANG_Rust).unwrap_or(raw);
            let start = symbol.address() & !1;
            Some((start, start + symbol.size(), name))
        })
        .collect())
}

/// Innermost inlined function and source line, with its caller, for a sample
/// line's 64-byte bucket (`<hex addr> <tenths>`), sampled mid-bucket. When
/// DWARF names a function from another image at that address, falls back to
/// the `.gb_code` symbol and offset.
fn sample_site(debug: &DebugInfo, symbols: &[(u64, u64, String)], sample: &str) -> String {
    let Some(address) = sample
        .split_whitespace()
        .next()
        .and_then(|hex| u64::from_str_radix(hex, 16).ok())
    else {
        return String::new();
    };
    let site = address + 32;
    let owner = symbols
        .iter()
        .filter(|(start, end, _)| (*start..*end).contains(&site))
        .min_by_key(|(start, end, _)| end - start);
    let chains = debug.inline_chains(&[site]);
    let chain = chains.get(&site).filter(|chain| {
        // The last frame is the physical function at the address.
        chain.last().is_some_and(|outer| {
            owner.is_some_and(|(_, _, name)| short_name(name) == short_name(&outer.function))
        })
    });
    let Some(chain) = chain else {
        return owner.map_or_else(String::new, |(start, _, name)| {
            format!("{}+{:#x}", short_name(name), site - start)
        });
    };
    let mut parts = Vec::new();
    if let Some(inner) = chain.first() {
        let file = inner.location.rsplit('/').next().unwrap_or(&inner.location);
        parts.push(format!("{file} {}", short_name(&inner.function)));
    }
    if let Some(caller) = chain.get(1) {
        parts.push(format!("< {}", short_name(&caller.function)));
    }
    parts.join(" ")
}
