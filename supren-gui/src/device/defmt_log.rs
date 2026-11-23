/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! defmt log decoding against the newest firmware ELF in `target/`.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use defmt_decoder::{Locations, Table};

/// Log severity. Lines that carry none (`println!`) count as `Info`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Level {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl Level {
    pub const ALL: [Level; 5] = [
        Level::Trace,
        Level::Debug,
        Level::Info,
        Level::Warn,
        Level::Error,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Level::Trace => "Trace",
            Level::Debug => "Debug",
            Level::Info => "Info",
            Level::Warn => "Warn",
            Level::Error => "Error",
        }
    }

    fn from_str(s: &str) -> Self {
        match s {
            "trace" => Level::Trace,
            "debug" => Level::Debug,
            "warn" => Level::Warn,
            "error" => Level::Error,
            _ => Level::Info,
        }
    }
}

/// One decoded log line.
#[derive(Clone, Debug, PartialEq)]
pub struct LogLine {
    /// Arrival order; unique for the life of the app.
    pub id: u64,
    pub level: Level,
    /// Device timestamp as defmt formats it, or empty.
    pub time: String,
    /// Rust module path of the log statement, or empty.
    pub module: String,
    pub message: String,
}

/// Which ELF the logs are decoded with, for the Logs page footer.
#[derive(Clone, Debug, PartialEq)]
pub enum LogSource {
    /// Decoding with this ELF, built at this time.
    Elf { path: PathBuf, built: SystemTime },
    /// No usable ELF; log frames are dropped.
    Missing(String),
}

/// A loaded defmt table plus statement locations.
pub struct Defmt {
    pub table: Table,
    pub locations: Option<Locations>,
}

const FIRMWARE_TARGET: &str = "thumbv8m.main-none-eabihf";

/// Newest firmware ELF among the release and debug outputs.
fn newest_elf(project_root: &Path) -> Option<(PathBuf, SystemTime)> {
    ["release", "debug"]
        .iter()
        .map(|profile| {
            project_root
                .join("target")
                .join(FIRMWARE_TARGET)
                .join(profile)
                .join("supren")
        })
        .filter_map(|path| {
            let built = std::fs::metadata(&path).ok()?.modified().ok()?;
            Some((path, built))
        })
        .max_by_key(|(_, built)| *built)
}

/// Loads the table from the newest firmware ELF.
pub fn load(project_root: &Path) -> (Option<Defmt>, LogSource) {
    let Some((path, built)) = newest_elf(project_root) else {
        return (
            None,
            LogSource::Missing("No firmware ELF in target/. Build the firmware first.".into()),
        );
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            return (
                None,
                LogSource::Missing(format!("Cannot read ELF: {error}")),
            );
        }
    };
    match parse_table(&bytes) {
        Ok(table) => {
            let locations = table.get_locations(&bytes).ok();
            (
                Some(Defmt { table, locations }),
                LogSource::Elf { path, built },
            )
        }
        Err(message) => (None, LogSource::Missing(message)),
    }
}

/// Embassy (defmt 0.3) and the workspace (defmt 1.x) both emit a
/// `_defmt_version_` symbol; duplicates are renamed in `.strtab` before parsing.
fn parse_table(bytes: &[u8]) -> Result<Table, String> {
    use object::{Object, ObjectSymbol};

    let elf = object::File::parse(bytes).map_err(|e| format!("Cannot parse ELF: {e}"))?;
    let has_section = elf.section_by_name(".defmt").is_some();
    let versions = elf
        .symbols()
        .filter(|s| {
            s.name().is_ok_and(|n| {
                n.starts_with("_defmt_version_ = ") || n.starts_with("\"_defmt_version_ = ")
            })
        })
        .count();
    if versions == 0 {
        return Err(if has_section {
            "The ELF has no symbol table. Use strip = \"debuginfo\", not strip = true.".into()
        } else {
            "The firmware was built without defmt logs. Build with logs over USB.".into()
        });
    }
    let deduped;
    let source = if versions > 1 {
        deduped = dedup_version_symbols(bytes).unwrap_or_else(|| bytes.to_vec());
        &deduped[..]
    } else {
        bytes
    };
    match Table::parse_ignore_version(source) {
        Ok(Some(table)) => Ok(table),
        Ok(None) => Err("The firmware was built without defmt logs.".into()),
        Err(error) => Err(format!("defmt table error: {error}")),
    }
}

/// Renames every `_defmt_version_` string in `.strtab` after the first.
fn dedup_version_symbols(elf_bytes: &[u8]) -> Option<Vec<u8>> {
    use object::{Object, ObjectSection};

    let elf = object::File::parse(elf_bytes).ok()?;
    let (start, len) = elf.section_by_name(".strtab")?.file_range()?;
    let range = usize::try_from(start).ok()?..usize::try_from(start + len).ok()?;
    let mut out = elf_bytes.to_vec();
    for marker in [&b"_defmt_version_ = "[..], &b"\"_defmt_version_ = "[..]] {
        let mut found = false;
        let mut i = range.start;
        while i + marker.len() <= range.end {
            if out.get(i..i + marker.len()) == Some(marker) {
                if found {
                    out[i] = b'X';
                } else {
                    found = true;
                }
            }
            i += 1;
        }
    }
    Some(out)
}

/// Turns one decoded defmt frame into a line.
pub fn line(defmt: &Defmt, frame: &defmt_decoder::Frame<'_>, id: u64) -> LogLine {
    let module = defmt
        .locations
        .as_ref()
        .and_then(|locations| locations.get(&frame.index()))
        .map(|location| location.module.clone())
        .unwrap_or_default();
    LogLine {
        id,
        level: frame
            .level()
            .map_or(Level::Info, |level| Level::from_str(level.as_str())),
        time: frame
            .display_timestamp()
            .map(|t| t.to_string())
            .unwrap_or_default(),
        module,
        message: frame.display_message().to_string(),
    }
}
