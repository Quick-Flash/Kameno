/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Reproducible linked-memory comparisons; never connects to a device.

use crate::{DynError, build::TARGET_TRIPLE};
use object::read::elf::ProgramHeader;
use object::{Object, ObjectSection, ObjectSymbol};
use std::{
    fs::{self, File},
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

#[derive(Clone, Copy)]
struct Case {
    name: &'static str,
    cores: &'static str,
    notify: &'static str,
    finish: &'static str,
    startup: &'static str,
    trace: &'static str,
    storage: &'static str,
    signals: &'static str,
}

const REFERENCE: Case = Case {
    name: "reference",
    cores: "2",
    notify: "broadcast",
    finish: "direct",
    startup: "stack",
    trace: "generic",
    storage: "image",
    signals: "generic",
};
const DEFAULT: Case = Case {
    name: "default-queues",
    notify: "generic",
    finish: "live",
    startup: "static",
    ..REFERENCE
};
const CASES: [Case; 6] = [
    REFERENCE,
    Case {
        name: "zero-storage",
        storage: "zero",
        ..REFERENCE
    },
    Case {
        name: "trace-context",
        trace: "context",
        ..REFERENCE
    },
    Case {
        name: "fixed-signals",
        signals: "fixed",
        ..REFERENCE
    },
    Case {
        name: "combined",
        trace: "context",
        storage: "zero",
        signals: "fixed",
        ..REFERENCE
    },
    Case {
        name: "zero-fixed",
        storage: "zero",
        signals: "fixed",
        ..REFERENCE
    },
];

struct Measurement {
    ram: u64,
    data: u64,
    bss: u64,
    boot: u64,
    flash: u64,
    task_image: u64,
    task_zero: u64,
}

fn measure(bytes: &[u8]) -> Result<Measurement, DynError> {
    let elf = object::File::parse(bytes)?;
    let ram = elf
        .sections()
        .filter(|section| {
            section.size() > 0 && (0x2000_0000..0x2008_0000).contains(&section.address())
        })
        .map(|section| section.address() + section.size() - 0x2000_0000)
        .max()
        .ok_or("ELF has no main RAM sections")?;
    let boot = elf
        .symbols()
        .find(|symbol| {
            symbol
                .name()
                .is_ok_and(|name| name.contains("4boot7STORAGE"))
        })
        .ok_or("ELF has no boot storage symbol; retain the symbol table")?
        .size();
    let object::File::Elf32(firmware) = &elf else {
        return Err("comparison expects a 32-bit firmware ELF".into());
    };
    let flash = firmware
        .elf_program_headers()
        .iter()
        .filter(|segment| {
            segment.p_type(firmware.endian()) == object::elf::PT_LOAD
                // Classify the physical XIP address space, independently of
                // the board's fitted flash capacity configured by memory.x.
                && (0x1000_0000..0x2000_0000).contains(&segment.p_paddr(firmware.endian()))
        })
        .map(|segment| u64::from(segment.p_filesz(firmware.endian())))
        .sum();
    let data = elf.section_by_name(".data").ok_or("missing .data")?;
    let bss = elf.section_by_name(".bss").ok_or("missing .bss")?;
    let mut task_image = 0;
    let mut task_zero = 0;
    for symbol in elf.symbols().filter(|symbol| {
        symbol
            .name()
            .is_ok_and(|name| name.contains("13task_manifest5tasks") && name.ends_with("7STORAGE"))
    }) {
        if (data.address()..data.address() + data.size()).contains(&symbol.address()) {
            task_image += symbol.size();
        }
        if (bss.address()..bss.address() + bss.size()).contains(&symbol.address()) {
            task_zero += symbol.size();
        }
    }
    Ok(Measurement {
        ram,
        data: data.size(),
        bss: bss.size(),
        boot,
        flash,
        task_image,
        task_zero,
    })
}

fn build_case(root: &Path, directory: &Path, case: Case, scheduler: &str) -> Result<(), DynError> {
    fs::create_dir_all(directory)?;
    let log = File::create(directory.join("build.log"))?;
    let status = Command::new(std::env::current_exe()?)
        .arg("build-release")
        .current_dir(root)
        .env("SUPREN_STATIC_SCHEDULER", scheduler)
        .env("SUPREN_TELEMETRY_CORES", case.cores)
        .env("SUPREN_STATIC_NOTIFY", case.notify)
        .env("SUPREN_STATIC_FINISH", case.finish)
        .env("SUPREN_BOOT_STORAGE", case.startup)
        .env("SUPREN_STATIC_TRACE", case.trace)
        .env("SUPREN_TASK_STORAGE", case.storage)
        .env("SUPREN_STATIC_SIGNALS", case.signals)
        .env("SUPREN_DEFMT_TRANSPORT", "")
        .env("SUPREN_DIAGNOSTICS", "0")
        // Symbols change no allocated bytes, and permit exact storage inspection.
        .env("CARGO_PROFILE_RELEASE_STRIP", "debuginfo")
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log))
        .status()?;
    if !status.success() {
        return Err(format!(
            "{} failed; see {}",
            case.name,
            directory.join("build.log").display()
        )
        .into());
    }
    let bytes = fs::read(
        root.join("target")
            .join(TARGET_TRIPLE)
            .join("release/supren"),
    )?;
    let same_archived_elf =
        fs::read(directory.join("supren.elf")).is_ok_and(|previous| previous == bytes);
    fs::copy(root.join("supren.uf2"), directory.join("supren.uf2"))?;
    let archived_map = directory.join("memory.map");
    let root_map = root.join("memory.map");
    if same_archived_elf && archived_map.exists() && map_matches_elf(&archived_map, &bytes)? {
        // Cached Cargo output can leave a peer configuration's root map. Reuse
        // only a map already paired with this byte-identical archived ELF.
        fs::copy(archived_map, root_map)?;
    } else if root_map.exists() && map_matches_elf(&root_map, &bytes)? {
        fs::copy(root.join("memory.map"), archived_map)?;
    } else if archived_map.exists() {
        // Only this command's generated map, in its fixed target directory.
        fs::remove_file(archived_map)?;
    }
    fs::write(directory.join("supren.elf"), &bytes)?;
    Ok(())
}

/// Compare trace context, zero storage, and fixed-recipient signal experiments.
/// Saves all images and restores a default queue image even after a failed case.
pub fn compare(root: &Path) -> Result<(), DynError> {
    let args: Vec<_> = std::env::args().skip(2).collect();
    let (cases, report_name) = select_cases(&args)?;
    let output = root.join("target/scheduler-comparison-next");
    fs::create_dir_all(&output)?;
    let measured = run_cases(root, &output, &cases, &report_name);
    println!("Restoring the default two-core queue build...");
    let restored = build_case(root, &output.join("default-queues"), DEFAULT, "0");
    // Attempt restoration before propagating either error.
    match (measured, restored) {
        (Err(error), Err(restore)) => {
            return Err(format!("{error}; default restoration also failed: {restore}").into());
        }
        (Err(error), _) | (_, Err(error)) => return Err(error),
        _ => {}
    }
    println!("Reports and images: {}", output.display());
    Ok(())
}

fn select_cases(args: &[String]) -> Result<(Vec<Case>, String), DynError> {
    match args {
        [] => Ok((CASES.to_vec(), "results".into())),
        [flag, name] if flag == "--only" => {
            let case = CASES
                .into_iter()
                .find(|case| case.name == name)
                .ok_or("unknown scheduler comparison case")?;
            let cases = if case.name == REFERENCE.name {
                vec![REFERENCE]
            } else {
                vec![REFERENCE, case]
            };
            Ok((cases, format!("results-{name}")))
        }
        _ => Err("usage: cargo xtask scheduler-compare [--only <case>]".into()),
    }
}

fn run_cases(
    root: &Path,
    output: &Path,
    cases: &[Case],
    report_name: &str,
) -> Result<(), DynError> {
    let mut csv = File::create(output.join(format!("{report_name}.csv")))?;
    writeln!(
        csv,
        "configuration,trace,storage,signals,main_ram_bytes,flash_load_bytes,data_bytes,bss_bytes,boot_permanent_bytes,task_image_bytes,task_bss_bytes,ram_saved_bytes,flash_saved_bytes"
    )?;
    let mut report = String::from(
        "# Static scheduler follow-up comparison\n\nAll cases use two-core telemetry, broadcast worker notification, direct completion, and stack startup, with the same release profile and no defmt transport or diagnostics. RAM includes alignment gaps; flash counts PT_LOAD file bytes whose physical address is in flash. These figures do not measure peak stack or CPU time.\n\n| Configuration | Main RAM bytes | Flash load bytes | Task initialized bytes | Task BSS bytes | RAM saved | Flash saved |\n| --- | ---: | ---: | ---: | ---: | ---: | ---: |\n",
    );
    let mut baseline = None;
    let report_path = output.join(format!("{report_name}.md"));
    fs::write(&report_path, &report)?;
    for &case in cases {
        println!(
            "Building {} (trace={}, storage={}, signals={})...",
            case.name, case.trace, case.storage, case.signals
        );
        let directory = output.join(case.name);
        build_case(root, &directory, case, "1")?;
        let bytes = fs::read(directory.join("supren.elf"))?;
        let measured = measure(&bytes)?;
        // Cargo can reuse a cached ELF while leaving the shared linker map from
        // another configuration. Measure the ELF, and archive the map only if
        // every allocated section in it agrees with that ELF.
        let baseline = *baseline.get_or_insert((measured.ram, measured.flash));
        let saved = i128::from(baseline.0) - i128::from(measured.ram);
        let flash_saved = i128::from(baseline.1) - i128::from(measured.flash);
        writeln!(
            csv,
            "{},{},{},{},{},{},{},{},{},{},{},{},{}",
            case.name,
            case.trace,
            case.storage,
            case.signals,
            measured.ram,
            measured.flash,
            measured.data,
            measured.bss,
            measured.boot,
            measured.task_image,
            measured.task_zero,
            saved,
            flash_saved
        )?;
        csv.flush()?;
        report.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} |\n",
            case.name,
            measured.ram,
            measured.flash,
            measured.task_image,
            measured.task_zero,
            saved,
            flash_saved
        ));
        fs::write(&report_path, &report)?;
        println!(
            "  RAM: {} bytes ({saved} saved); flash load: {} bytes ({flash_saved} saved); task image/BSS: {}/{} bytes",
            measured.ram, measured.flash, measured.task_image, measured.task_zero
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filtered_comparison_keeps_reference_and_cannot_select_paths() {
        let (cases, report) = select_cases(&["--only".into(), "zero-fixed".into()]).unwrap();
        assert_eq!(
            cases.iter().map(|case| case.name).collect::<Vec<_>>(),
            ["reference", "zero-fixed"]
        );
        assert_eq!(report, "results-zero-fixed");
        assert!(select_cases(&["--only".into(), "../outside".into()]).is_err());
        assert!(select_cases(&["--only".into()]).is_err());
        assert_eq!(select_cases(&[]).unwrap().0.len(), CASES.len());
    }
}

fn map_matches_elf(path: &Path, bytes: &[u8]) -> Result<bool, DynError> {
    let elf = object::File::parse(bytes)?;
    let map = fs::read_to_string(path)?;
    let Some(column) = map
        .lines()
        .find(|line| line.trim_start().starts_with("VMA"))
        .and_then(|line| line.find("Out"))
    else {
        return Ok(false);
    };
    let mut count = 0;
    for line in map
        .lines()
        .filter(|line| line.get(column..).is_some_and(|name| name.starts_with('.')))
    {
        let fields: Vec<_> = line.split_whitespace().collect();
        let [address, _, size, _, name, ..] = fields.as_slice() else {
            continue;
        };
        let address = u64::from_str_radix(address, 16)?;
        let size = u64::from_str_radix(size, 16)?;
        if size == 0 || !(0x1000_0000..0x2008_2000).contains(&address) {
            continue;
        }
        if !elf
            .section_by_name(name)
            .is_some_and(|section| section.address() == address && section.size() == size)
        {
            return Ok(false);
        }
        count += 1;
    }
    Ok(count > 0)
}
