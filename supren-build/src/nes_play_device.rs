/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `cargo xtask nes-play-device`: flashes the release probe build, opens the
//! NES entry with a ROM from the SD card's `/NES` over USB, and prints
//! `nes-play` RTT lines and errors.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use object::{Object, ObjectSection, ObjectSymbol, SymbolKind};
use supren_protocol::body::{StartGameBody, encode_body};
use supren_protocol::frame::{
    CobsDecoder, Frame, MAX_FRAME_SIZE, MAX_PAYLOAD_SIZE, decode_frame, encode_frame,
};
use supren_protocol::messages::MessageType;

use crate::build::{DynError, build_probe_release_elf_quiet};
use crate::device::find_supren_port;

/// Logged when a NES ROM starts.
const PLAY_STARTED: &str = "nes-play start";
/// Flashing a fully changed image takes ~3.5 minutes.
const FLASH_TIMEOUT: Duration = Duration::from_secs(600);
/// Interval between `StartGame` attempts until the device accepts one.
const RETRY: Duration = Duration::from_secs(2);

/// Starts game `game` (its display name, e.g. "Balmung") for `seconds`
/// after the device boots, printing the display's `PERF` lines: frame rate
/// and the display task's CPU time per frame, for comparing games' costs.
pub fn play_game(project_root: &Path, game: &str, seconds: u64) -> Result<(), DynError> {
    let elf = match std::env::var_os("NES_PLAY_ELF") {
        Some(path) => path.into(),
        None => build_probe_release_elf_quiet(project_root)?,
    };
    let name: &'static [u8] = Box::leak(game.as_bytes().to_vec().into_boxed_slice());
    let mut started = false;
    run_on_device(&elf, name, b"", &mut |line| {
        if line.contains("PERF display") {
            println!("{}", line.trim_start_matches("INFO ").trim());
        }
        if !started {
            started = true;
            return Some(Instant::now() + Duration::from_secs(seconds));
        }
        None
    })
}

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
    run_on_device(&elf, b"NES", rom.as_bytes(), &mut |line| {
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

/// Flashes and runs `elf`, opens `game` with `arg` over USB, and feeds each
/// RTT line to `on_line` until the deadline it last returned (initially the
/// flash timeout) passes. Errors and panics are always printed.
fn run_on_device(
    elf: &Path,
    game: &'static [u8],
    arg: &[u8],
    on_line: &mut dyn FnMut(&str) -> Option<Instant>,
) -> Result<(), DynError> {
    // Flashes over SWD (~3.5 minutes for a changed image). NES_FLASH=uf2
    // copies a UF2 through the USB bootloader instead, then attaches; the
    // radio's 1200-baud bootloader entry did not come up on 2026-10-23.
    let over_swd = !std::env::var("NES_FLASH").is_ok_and(|v| v == "uf2");
    if !over_swd {
        flash_uf2(elf)?;
    }
    let mut command = Command::new("probe-rs");
    if over_swd {
        command.args([
            "run",
            "--speed",
            "10000",
            "--disable-double-buffering",
            "--preverify",
            "--disable-progressbars",
        ]);
    } else {
        command.arg("attach");
    }
    let mut probe = command
        .args(["--chip", "RP235x", "--log-format", "{L} {s}"])
        .arg(elf)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = probe.stdout.take().ok_or("probe-rs stdout")?;
    let mut stderr = probe.stderr.take().ok_or("probe-rs stderr")?;
    let errors = thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });

    // The firmware running before the flash would accept the request too,
    // so sending starts with the new firmware's first log line.
    let booted = Arc::new(AtomicBool::new(false));
    let accepted = Arc::new(AtomicBool::new(false));
    let sender = {
        let (booted, accepted) = (booted.clone(), accepted.clone());
        let arg = arg.to_vec();
        thread::spawn(move || {
            while !booted.load(Ordering::Relaxed) && !accepted.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(100));
            }
            send_start_until_accepted(game, &arg, &accepted)
        })
    };

    // Lines arrive on a thread so the deadline is checked even when the
    // device goes quiet.
    let (lines_tx, lines_rx) = std::sync::mpsc::channel::<String>();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if lines_tx.send(line).is_err() {
                break;
            }
        }
    });
    let mut deadline = Instant::now() + FLASH_TIMEOUT;
    let mut reached = false;
    while let Some(wait) = deadline.checked_duration_since(Instant::now()) {
        match lines_rx.recv_timeout(wait) {
            Ok(line) => {
                booted.store(true, Ordering::Relaxed);
                if line.starts_with("ERROR") || line.contains("panicked") {
                    println!("{line}");
                }
                if let Some(new_deadline) = on_line(&line) {
                    deadline = new_deadline;
                    reached = true;
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    accepted.store(true, Ordering::Relaxed);
    let _ = probe.kill();
    let _ = probe.wait();
    let _ = sender.join();
    if !reached {
        let errors = errors.join().unwrap_or_default();
        let tail: Vec<&str> = errors.lines().rev().take(15).collect();
        for line in tail.into_iter().rev() {
            eprintln!("{line}");
        }
    }
    Ok(())
}

/// Copies `elf` as a UF2 to the radio's USB bootloader, unless the radio
/// already runs this image (recorded next to the ELF).
fn flash_uf2(elf: &Path) -> Result<(), DynError> {
    let uf2 = elf.with_extension("uf2");
    let status = Command::new("elf2uf2-rs")
        .args(["convert", "-f", "rp2xxx-absolute"])
        .arg(elf)
        .arg(&uf2)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if !status.success() {
        return Err("elf2uf2-rs failed".into());
    }
    let image = std::fs::read(&uf2)?;
    let stamp = elf.with_extension("flashed");
    let digest = format!("{:016x}", fnv1a(&image));
    if std::fs::read_to_string(&stamp).is_ok_and(|s| s == digest) && find_supren_port().is_some() {
        return Ok(());
    }
    let start = Instant::now();
    if !crate::device::is_bootsel_mode() {
        crate::device::try_usb_bootloader()?;
    }
    let deadline = Instant::now() + Duration::from_secs(30);
    let mount = loop {
        if let Ok(mount) = crate::device::find_rp2350_mount() {
            break mount;
        }
        if Instant::now() > deadline {
            return Err("the USB bootloader did not appear".into());
        }
        thread::sleep(Duration::from_millis(250));
    };
    std::fs::write(mount.join("supren.uf2"), &image)?;
    std::fs::write(&stamp, digest)?;
    // The radio restarts into the new image; wait for its serial port.
    let deadline = Instant::now() + Duration::from_secs(60);
    while find_supren_port().is_none() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(250));
    }
    println!("flashed in {} s", start.elapsed().as_secs());
    Ok(())
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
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

/// `a::b::<impl X<H>>::c` → `b::c`: generics dropped, last two path segments.
fn short_name(name: &str) -> String {
    let mut plain = String::new();
    let mut depth = 0u32;
    for c in name.chars() {
        match c {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            _ if depth == 0 => plain.push(c),
            _ => {}
        }
    }
    let segments: Vec<&str> = plain.split("::").filter(|s| !s.is_empty()).collect();
    segments[segments.len().saturating_sub(2)..].join("::")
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

/// Sends `StartGame` every `RETRY` until the device accepts it.
fn send_start_until_accepted(game: &[u8], arg: &[u8], accepted: &AtomicBool) {
    let mut payload = [0u8; MAX_PAYLOAD_SIZE];
    let mut frame = [0u8; MAX_FRAME_SIZE];
    let Some(n) = encode_body(&StartGameBody { name: game, arg }, &mut payload) else {
        return;
    };
    let Ok(len) = encode_frame(
        Frame::new(MessageType::StartGameReq as u8, 0, &payload[..n]),
        &mut frame,
    ) else {
        return;
    };
    let deadline = Instant::now() + FLASH_TIMEOUT;
    let verbose = std::env::var_os("NES_VERBOSE").is_some();
    while !accepted.load(Ordering::Relaxed) && Instant::now() < deadline {
        let attempt = find_supren_port()
            .ok_or("no port".to_string())
            .and_then(|name| {
                let mut port = serialport::new(&name, 115_200)
                    .timeout(Duration::from_millis(200))
                    .open()
                    .map_err(|e| format!("{name}: {e}"))?;
                port.write_all(&frame[..len])
                    .map_err(|e| format!("{name}: write {e}"))?;
                if start_accepted(&mut *port) {
                    Ok(())
                } else {
                    Err(format!("{name}: not accepted"))
                }
            });
        match attempt {
            Ok(()) => {
                accepted.store(true, Ordering::Relaxed);
                return;
            }
            Err(error) if verbose => eprintln!("start: {error}"),
            Err(_) => {}
        }
        thread::sleep(RETRY);
    }
}

/// Reads frames for up to a second; true on a `StartGameResp` with status 0.
fn start_accepted(port: &mut dyn serialport::SerialPort) -> bool {
    let mut decoder = CobsDecoder::new();
    let until = Instant::now() + Duration::from_secs(1);
    let mut byte = [0u8; 1];
    while Instant::now() < until {
        if port.read(&mut byte).unwrap_or(0) == 0 {
            continue;
        }
        if decoder.feed(byte[0]).is_none() {
            continue;
        }
        let response = decode_frame(decoder.buffer_mut())
            .ok()
            .filter(|frame| frame.msg_type == MessageType::StartGameResp as u8)
            .map(|frame| frame.payload.first() == Some(&0));
        decoder.clear();
        if let Some(ok) = response {
            return ok;
        }
    }
    false
}
