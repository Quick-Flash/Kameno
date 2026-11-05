/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `cargo xtask no-panic`: enforce panic-safety policy and prove `#[no_panic]`.
//!
//! Policy: `panic-policy.toml` maps paths to checked/unchecked (longest match
//! wins). In checked paths every function needs `#[no_panic]` or
//! `#[panic_unproven(reason = "...")]` or `#[panic_boundary(reason = "...")]`;
//! source is parsed with `syn`.
//!
//! A panic boundary is not proven, but a direct call into its out-of-line
//! symbol does not make the caller fail (for calls into code outside the
//! policy that cannot be proven). The macro forces `#[inline(never)]`; an
//! inlined copy of a boundary in DWARF is an error. Indirect calls stay
//! unverified. Boundaries are listed in the report, and one that no
//! `#[no_panic]` function calls is flagged as unused.
//!
//! Proof: release firmware uses `panic = "immediate-abort"`, so every
//! reachable panic (panic!, unwrap/expect, bounds check, division by zero)
//! compiles to a trap instruction. Panic sites are:
//! - function-entry traps;
//! - traps reached by falling through. Thumb-2 predicates instructions, so a
//!   bounds check is often `it ls; popls {r7, pc}; trap`: only unpredicated
//!   returns and jumps stop fallthrough (see `ends_flow`);
//! - branches (including predicated calls) whose target is a trap;
//! - any trap in a function with a computed jump (`tbb`/`tbh`/`ldr pc`),
//!   whose targets are in data;
//! - calls into functions that may panic, and indirect calls (unverifiable).
//!
//! A `#[no_panic]` function fails when any site lies inside its DWARF address
//! ranges (every inlined copy and out-of-line body). DWARF is read in-process
//! (`dwarf.rs`); only `llvm-objdump` is external. Inline chains are used only
//! to explain sites. Arithmetic overflow is not a panic site: release builds
//! have overflow checks off, matching shipped behavior.
//!
//! Two configurations must both pass: shipping release (same features/env as
//! `build-release`, `panic-check` profile) and the `cargo xtask diagnostics`
//! build (RTT logging, task diagnostics; `panic-check-diagnostics` profile).
//! Both retain DWARF and disable function merging (`-Zmerge-functions`, set by the profile):
//! rustc folds functions with identical machine code and deletes the
//! duplicates' debug info, so a `#[no_panic]` function identical to a
//! panicking one would otherwise read as "not in firmware" instead of failing.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use object::{Object, ObjectSection, ObjectSymbol};
use syn::visit::Visit;

use crate::build::{DynError, build_panic_check_diagnostics_elf, build_panic_check_elf};

pub(crate) mod dwarf;
#[cfg(test)]
mod fixture_tests;

/// Firmware source roots scanned for policy. Host-only crates (proc macros,
/// tools) never reach firmware and are not scanned.
const SOURCE_ROOTS: &[&str] = &[
    "supren/src",
    "supren/crates/games/src",
    "supren/crates/supren-core/src",
    "supren/crates/task-runtime/src",
    "supren/crates/supren-math/src",
    "supren/crates/supren-protocol/src",
    "supren/crates/render-engine/src",
];
const POLICY_FILE: &str = "panic-policy.toml";
const TOP_OFFENDERS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Policy {
    NoPanic,
    Unproven,
    Boundary,
    Missing,
}

struct Function {
    /// Path relative to project root, `/`-separated.
    file: String,
    line: usize,
    name: String,
    /// Impl self type, or trait for default methods. None for free fns.
    owner: Option<String>,
    policy: Policy,
    checked: bool,
    /// The `reason = "..."` of a `#[panic_boundary]`.
    reason: Option<String>,
}

impl Function {
    /// `Owner::name (file.rs:line)`: unambiguous enough, short enough to list.
    fn short_label(&self) -> String {
        let file = self.file.rsplit('/').next().unwrap_or(&self.file);
        match &self.owner {
            Some(owner) => format!("{owner}::{} ({file}:{})", self.name, self.line),
            None => format!("{} ({file}:{})", self.name, self.line),
        }
    }

    fn label(&self) -> String {
        match &self.owner {
            Some(owner) => format!("{owner}::{} ({}:{})", self.name, self.file, self.line),
            None => format!("{} ({}:{})", self.name, self.file, self.line),
        }
    }
}

pub(crate) struct Frame {
    pub(crate) function: String,
    pub(crate) location: String,
}

const REQUIRED_TOOLS: &[&str] = &["llvm-objdump"];

/// Locate an LLVM tool: `PATH` first, then the active rustup sysroot
/// (`llvm-tools` component). Falls back to the bare name so spawn errors
/// stay meaningful.
fn find_tool(name: &str) -> Option<PathBuf> {
    let exe = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    if let Some(path) = std::env::var_os("PATH")
        && let Some(found) = std::env::split_paths(&path)
            .map(|dir| dir.join(&exe))
            .find(|candidate| candidate.is_file())
    {
        return Some(found);
    }
    let output = Command::new("rustc")
        .args(["--print", "sysroot"])
        .output()
        .ok()?;
    let sysroot = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
    fs::read_dir(sysroot.join("lib").join("rustlib"))
        .ok()?
        .flatten()
        .map(|entry| entry.path().join("bin").join(&exe))
        .find(|candidate| candidate.is_file())
}

fn tool(name: &str) -> PathBuf {
    find_tool(name).unwrap_or_else(|| PathBuf::from(name))
}

/// Fail before the multi-minute firmware builds if analysis tools are missing.
fn require_tools() -> Result<(), DynError> {
    let missing: Vec<&str> = REQUIRED_TOOLS
        .iter()
        .copied()
        .filter(|name| find_tool(name).is_none())
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!(
        "missing {}
  install with `rustup component add llvm-tools`, or put LLVM on PATH",
        missing.join(", ")
    )
    .into())
}

/// Flags after `cargo xtask no-panic`.
#[derive(Default)]
struct Options {
    /// Also list proven and absent functions, every failure location, full
    /// names and the per-build panic-site leaders.
    verbose: bool,
    /// List `#[panic_unproven]` functions that now look provable.
    upgrades: bool,
}

impl Options {
    fn from_args(args: &[String]) -> Result<Self, DynError> {
        let mut options = Self::default();
        for arg in args {
            match arg.as_str() {
                "-v" | "--verbose" => options.verbose = true,
                "--upgrades" => options.upgrades = true,
                other => {
                    return Err(format!(
                        "unknown no-panic option `{other}` (options: --verbose, --upgrades)"
                    )
                    .into());
                }
            }
        }
        Ok(options)
    }

    /// Options come from `cargo xtask no-panic [flags]`; any other entry
    /// point (menu, pre-commit) uses defaults.
    fn from_env() -> Result<Self, DynError> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        match args.split_first() {
            Some((command, flags)) if command == "no-panic" => Self::from_args(flags),
            _ => Ok(Self::default()),
        }
    }
}

type ElfBuild<'a> = Box<dyn Fn() -> Result<PathBuf, DynError> + 'a>;

pub fn no_panic(project_root: &Path) -> Result<(), DynError> {
    let options = Options::from_env()?;
    require_tools()?;
    let rules = load_policy(project_root)?;
    let scan = scan_sources(project_root, &rules)?;

    let missing: Vec<&Function> = scan
        .functions
        .iter()
        .filter(|function| function.checked && function.policy == Policy::Missing)
        .collect();
    for function in &missing {
        println!(
            "error: function `{}` has no panic policy\n  --> {}:{}",
            function
                .owner
                .as_ref()
                .map_or(function.name.clone(), |owner| format!(
                    "{owner}::{}",
                    function.name
                )),
            function.file,
            function.line
        );
    }
    for error in &scan.errors {
        println!("error: {error}");
    }
    if !missing.is_empty() {
        println!(
            "\nFiles in checked paths ({POLICY_FILE}) need one of these on every function:\n    \
             #[no_panic]\n    #[panic_unproven(reason = \"...\")]\n    \
             #[panic_boundary(reason = \"...\")]"
        );
    }
    if !missing.is_empty() || !scan.errors.is_empty() {
        return Err(format!(
            "{} function(s) without panic policy, {} policy error(s)",
            missing.len(),
            scan.errors.len()
        )
        .into());
    }

    let annotated: Vec<&Function> = scan
        .functions
        .iter()
        .filter(|function| function.policy != Policy::Missing)
        .collect();
    // Shipping build, plus exact `cargo xtask diagnostics` build (RTT
    // logging + task diagnostics). A function must pass both.
    let configs: [(&'static str, ElfBuild); 2] = [
        (
            "release (shipping)",
            Box::new(|| build_panic_check_elf(project_root, "board-feather-rp2350")),
        ),
        (
            "diagnostics (cargo xtask diagnostics)",
            Box::new(|| build_panic_check_diagnostics_elf(project_root)),
        ),
    ];
    let mut reports = Vec::new();
    for (name, build) in configs {
        let started = Instant::now();
        print!("building {name}... ");
        std::io::stdout().flush()?;
        let elf = build().inspect_err(|_| println!("failed"))?;
        println!("{}s", started.elapsed().as_secs());
        reports.push(check_config(name, &elf, &annotated, project_root)?);
    }

    // Unproven functions present and clean in every configuration.
    let upgradable: Vec<&Function> = annotated
        .iter()
        .enumerate()
        .filter(|(index, function)| {
            function.policy == Policy::Unproven && reports.iter().all(|report| report.clean[*index])
        })
        .map(|(_, function)| *function)
        .collect();

    println!();
    for report in &reports {
        report.print_summary(&options);
    }
    let failed = print_failures(&reports, &options);
    if !upgradable.is_empty() {
        if options.upgrades {
            println!(
                "\n#[panic_unproven] functions with no panic sites in any configuration \
                 (candidates for #[no_panic]):"
            );
            for function in &upgradable {
                println!("  ↑ {}", function.label());
            }
        } else {
            println!(
                "\n{} #[panic_unproven] function(s) look provable (--upgrades lists them)",
                upgradable.len()
            );
        }
    }

    print_boundaries(&scan.functions);

    let count = |policy| {
        scan.functions
            .iter()
            .filter(|function| function.policy == policy)
            .count()
    };
    let percent = |part: usize, whole: usize| part as f64 * 100.0 / whole.max(1) as f64;
    println!("\nPanic policy coverage:");
    println!(
        "  checked files     {:>5} / {} ({:.1}%)",
        scan.checked_files,
        scan.files,
        percent(scan.checked_files, scan.files)
    );
    println!(
        "  #[no_panic]       {:>5} / {} functions ({:.1}%)",
        count(Policy::NoPanic),
        scan.functions.len(),
        percent(count(Policy::NoPanic), scan.functions.len())
    );
    println!("  #[panic_unproven] {:>5}", count(Policy::Unproven));
    println!("  #[panic_boundary] {:>5}", count(Policy::Boundary));

    if failed != 0 {
        return Err(format!("{failed} #[no_panic] function(s) can panic").into());
    }
    Ok(())
}

/// Boundaries are trusted, not proven: list each with its reason.
fn print_boundaries(functions: &[Function]) {
    let boundaries: Vec<&Function> = functions
        .iter()
        .filter(|function| function.policy == Policy::Boundary)
        .collect();
    if boundaries.is_empty() {
        return;
    }
    println!("\nPanic boundaries (not proven; calls into them are trusted):");
    for function in boundaries {
        println!(
            "  {}  {}:{}\n      {}",
            function.short_label(),
            function.file,
            function.line,
            function.reason.as_deref().unwrap_or_default()
        );
    }
}

/// One source line that can panic, as seen from one `#[no_panic]` function.
struct SiteGroup {
    /// `file:line`, plus `(calls callee)` for calls into code that may panic.
    location: String,
    count: usize,
    /// Inline chain from the panic up to the marked function.
    chain: Vec<String>,
    /// Instruction addresses of the sites (the trap, call or branch into a
    /// trap), for `llvm-objdump` lookups.
    addresses: Vec<u64>,
}

struct FailedFunction {
    label: String,
    sites: Vec<SiteGroup>,
}

struct ConfigReport {
    name: &'static str,
    panic_sites: usize,
    calls: usize,
    /// Marked `#[no_panic]` functions with code and no panic sites.
    proven: Vec<String>,
    /// Marked `#[no_panic]` functions with no code in this firmware.
    absent: Vec<String>,
    failed: Vec<FailedFunction>,
    /// Most panic sites by compiled function.
    offenders: Vec<(String, usize)>,
    /// Per annotated function: compiled into this firmware with no panic sites.
    clean: Vec<bool>,
    /// `#[panic_boundary]` functions with an out-of-line body in this firmware.
    boundaries: Vec<String>,
    /// Boundaries in this firmware that no `#[no_panic]` function calls.
    unused_boundaries: Vec<String>,
}

fn check_config(
    name: &'static str,
    elf: &Path,
    annotated: &[&Function],
    project_root: &Path,
) -> Result<ConfigReport, DynError> {
    let debug = dwarf::DebugInfo::load(elf)?;
    let (ranges, inlined) = debug.code_ranges_with_inlined(annotated)?;

    // A boundary is found by the start of its out-of-line body: every range
    // that is not an inlined copy. The macro forbids inlining, so a copy is
    // an error.
    let mut boundary_symbols = HashSet::new();
    let mut inlined_boundaries = Vec::new();
    for function in annotated
        .iter()
        .filter(|function| function.policy == Policy::Boundary)
    {
        let key = (function.file.clone(), function.line);
        if inlined.contains_key(&key) {
            inlined_boundaries.push(function.label());
        }
        let copies = inlined.get(&key).map_or(&[][..], Vec::as_slice);
        for range in ranges.get(&key).into_iter().flatten() {
            if !copies.contains(range) {
                boundary_symbols.insert(range.0 & !1);
            }
        }
    }
    if !inlined_boundaries.is_empty() {
        return Err(format!(
            "{name}: #[panic_boundary] function(s) were inlined despite #[inline(never)], so \
             their panic sites lie inside callers: {}",
            inlined_boundaries.join(", ")
        )
        .into());
    }

    let sites = panic_sites(elf, &boundary_symbols)?;
    let chains = debug.inline_chains(&sites.all());
    let all_sites = sites.all();

    let mut report = ConfigReport {
        name,
        panic_sites: sites.direct.len(),
        calls: sites.calls.len(),
        proven: Vec::new(),
        absent: Vec::new(),
        failed: Vec::new(),
        offenders: Vec::new(),
        clean: Vec::with_capacity(annotated.len()),
        boundaries: Vec::new(),
        unused_boundaries: Vec::new(),
    };
    let no_panic_ranges: Vec<(u64, u64)> = annotated
        .iter()
        .filter(|function| function.policy == Policy::NoPanic)
        .filter_map(|function| ranges.get(&(function.file.clone(), function.line)))
        .flatten()
        .copied()
        .collect();
    for function in annotated {
        // Match by the function's own DWARF address ranges (every inlined
        // copy and out-of-line body), not by addr2line chains: line tables
        // can be missing or misattributed (RAM-resident code has none).
        let function_ranges = ranges.get(&(function.file.clone(), function.line));
        let in_firmware = function_ranges.is_some();
        let hits: Vec<(u64, &[Frame])> = all_sites
            .iter()
            .filter(|site| {
                function_ranges.is_some_and(|ranges| {
                    ranges
                        .iter()
                        .any(|(low, high)| (*low..*high).contains(*site))
                })
            })
            .map(|site| (*site, chains.get(site).map_or(&[][..], Vec::as_slice)))
            .collect();
        report.clean.push(hits.is_empty() && in_firmware);
        if function.policy == Policy::Boundary && in_firmware {
            report.boundaries.push(function.label());
            // Used if a trusted call to it lies inside a #[no_panic] function.
            let used = sites.boundary_calls.iter().any(|(call, callee)| {
                function_ranges.is_some_and(|own| own.iter().any(|(low, _)| low & !1 == *callee))
                    && no_panic_ranges
                        .iter()
                        .any(|(low, high)| (*low..*high).contains(call))
            });
            if !used {
                report.unused_boundaries.push(function.label());
            }
        }
        if function.policy != Policy::NoPanic {
            continue;
        }
        if !hits.is_empty() {
            report.failed.push(FailedFunction {
                label: function.short_label(),
                sites: group_sites(&hits, &sites.calls, function, project_root),
            });
        } else if in_firmware {
            report.proven.push(function.label());
        } else {
            report.absent.push(function.label());
        }
    }

    // No marked function found at all is the signature of broken DWARF
    // matching, not of a clean codebase: a silent pass would be a false one.
    if report.proven.is_empty() && report.failed.is_empty() && !report.absent.is_empty() {
        return Err(format!(
            "{name}: none of the {} #[no_panic] functions were found in the firmware's debug \
             info; refusing to report a pass",
            report.absent.len()
        )
        .into());
    }

    let mut offenders: HashMap<&str, usize> = HashMap::new();
    for chain in sites.direct.iter().filter_map(|site| chains.get(site)) {
        if let Some(outer) = chain.last() {
            *offenders.entry(outer.function.as_str()).or_default() += 1;
        }
    }
    report.offenders = offenders
        .into_iter()
        .map(|(function, count)| (function.to_string(), count))
        .collect();
    report
        .offenders
        .sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    report.offenders.truncate(TOP_OFFENDERS);
    Ok(report)
}

impl ConfigReport {
    fn print_summary(&self, options: &Options) {
        let mark = if self.failed.is_empty() { "✓" } else { "✗" };
        println!(
            "{mark} {}: {} proven, {} failing, {} not in firmware \
             (firmware-wide: {} panic sites, {} calls into code that may panic)",
            self.name,
            self.proven.len(),
            self.failed.len(),
            self.absent.len(),
            self.panic_sites,
            self.calls
        );
        for label in &self.unused_boundaries {
            println!(
                "    warning: unused #[panic_boundary] (no #[no_panic] function calls it): {label}"
            );
        }
        if !options.verbose {
            return;
        }
        for label in &self.proven {
            println!("    ✓ {label}");
        }
        for label in &self.absent {
            println!("    - {label}: no code (unused, or folded away when inlined)");
        }
        println!("    Most panic sites by compiled function:");
        for (function, count) in &self.offenders {
            println!("      {count:>5}  {}", display_name(function, options));
        }
    }
}

/// Source-line panics across all configurations and failing functions.
/// One bad line usually breaks every function that inlines it, so reporting
/// by line shows the thing to fix once.
#[derive(Default)]
struct RootCause {
    sites: usize,
    functions: BTreeSet<String>,
    configs: BTreeSet<&'static str>,
    /// Shortest chain seen: closest to the panic itself.
    chain: Vec<String>,
    /// Site addresses per build configuration.
    addresses: BTreeMap<&'static str, BTreeSet<u64>>,
}

const CAUSES_SHOWN: usize = 15;

/// Print failures grouped by source line; returns the number of distinct
/// failing functions.
fn print_failures(reports: &[ConfigReport], options: &Options) -> usize {
    let mut causes: BTreeMap<&str, RootCause> = BTreeMap::new();
    let mut failing: BTreeSet<&str> = BTreeSet::new();
    for report in reports {
        for function in &report.failed {
            failing.insert(&function.label);
            for site in &function.sites {
                let cause = causes.entry(&site.location).or_default();
                cause.sites = cause.sites.max(site.count);
                cause.functions.insert(function.label.clone());
                cause.configs.insert(report.name);
                cause
                    .addresses
                    .entry(report.name)
                    .or_default()
                    .extend(site.addresses.iter().copied());
                if cause.chain.is_empty() || site.chain.len() < cause.chain.len() {
                    cause.chain = site.chain.clone();
                }
            }
        }
    }
    if causes.is_empty() {
        return 0;
    }
    let mut causes: Vec<_> = causes.into_iter().collect();
    causes.sort_by(|a, b| {
        b.1.functions
            .len()
            .cmp(&a.1.functions.len())
            .then(a.0.cmp(b.0))
    });
    println!(
        "\n{} #[no_panic] function(s) can panic, from {} source location(s):",
        failing.len(),
        causes.len()
    );
    let shown = if options.verbose {
        causes.len()
    } else {
        CAUSES_SHOWN
    };
    for (location, cause) in causes.iter().take(shown) {
        let configs: Vec<&str> = cause
            .configs
            .iter()
            .map(|name| name.split(' ').next().unwrap_or(name))
            .collect();
        println!(
            "\n  {}  [{}; {}x]",
            display_location(location, options),
            configs.join(", "),
            cause.sites
        );
        let mut chain: Vec<String> = cause
            .chain
            .iter()
            .map(|name| display_name(name, options))
            .collect();
        // Elided generics make nested drop glue and similar frames identical.
        chain.dedup();
        println!("      {}", chain.join("  <-  "));
        if options.verbose {
            for (config, addresses) in &cause.addresses {
                let shown: Vec<String> = addresses
                    .iter()
                    .take(6)
                    .map(|a| format!("{:#x} [{}]", raw_address(*a), image_name(*a)))
                    .collect();
                let more = addresses.len().saturating_sub(shown.len());
                println!(
                    "      at ({}): {}{}",
                    config.split(' ').next().unwrap_or(config),
                    shown.join(", "),
                    if more > 0 {
                        format!(" +{more} more")
                    } else {
                        String::new()
                    }
                );
            }
        }
        println!(
            "      breaks: {}",
            cause
                .functions
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    if causes.len() > shown {
        println!(
            "\n  ... {} more source locations (--verbose shows all)",
            causes.len() - shown
        );
    }
    failing.len()
}

/// `file:line (calls callee)` with the callee shortened like any other name.
fn display_location(location: &str, options: &Options) -> String {
    match location.split_once(" (calls ") {
        Some((position, callee)) => {
            format!(
                "{position} (calls {}",
                display_name(callee.trim_end_matches(')'), options)
            ) + ")"
        }
        None => location.to_string(),
    }
}

/// Full name in verbose mode, else generic arguments elided.
fn display_name(name: &str, options: &Options) -> String {
    if options.verbose {
        name.to_string()
    } else {
        elide_generics(name)
    }
}

/// Collapse generic arguments so monomorphized names stay readable:
/// `drop_glue::<a::b<c>>` becomes `drop_glue::<…>`. A leading
/// `<Type as Trait>` qualifier keeps its first level, with nested generics
/// inside it collapsed.
fn elide_generics(name: &str) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    let mut leading = name.starts_with('<');
    for (index, c) in name.char_indices() {
        match c {
            '<' => {
                depth += 1;
                if depth == 1 {
                    out.push('<');
                    if !(leading && index == 0) {
                        out.push('…');
                    }
                } else if depth == 2 && leading && !out.ends_with('…') {
                    out.push('…');
                }
            }
            '>' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    out.push('>');
                    leading = false;
                }
            }
            _ if depth == 0 || (depth == 1 && leading) => out.push(c),
            _ => {}
        }
    }
    out
}

fn group_sites(
    hits: &[(u64, &[Frame])],
    calls: &BTreeMap<u64, String>,
    function: &Function,
    project_root: &Path,
) -> Vec<SiteGroup> {
    // Key each site by innermost frame in project source: the line that
    // calls unwrap/index/etc. One source panic often yields several branches
    // into same trap, so group by that line.
    let root = root_prefix(project_root);
    let mut by_location: BTreeMap<String, SiteGroup> = BTreeMap::new();
    for (address, chain) in hits {
        let location = match chain.iter().find(|frame| frame.location.starts_with(&root)) {
            Some(frame) => short_path(&frame.location, project_root),
            // No project line info (e.g. RAM-resident code): name the address.
            None => format!(
                "{:#x} [{}] in {} (no line info)",
                raw_address(*address),
                image_name(*address),
                chain.first().map_or("??", |frame| frame.function.as_str())
            ),
        };
        let location = match calls.get(address) {
            Some(call) => format!("{location} ({call})"),
            None => location,
        };
        // Chain from panic up to marked function; callers beyond add nothing.
        let end = chain
            .iter()
            .position(|frame| frame_is(frame, function))
            .map_or(chain.len(), |index| index + 1);
        let path: Vec<String> = chain[..end]
            .iter()
            .map(|frame| frame.function.clone())
            .collect();
        let group = by_location
            .entry(location.clone())
            .or_insert_with(|| SiteGroup {
                location,
                count: 0,
                chain: path,
                addresses: Vec::new(),
            });
        group.count += 1;
        group.addresses.push(*address);
    }
    by_location.into_values().collect()
}

/// Project root as a `/`-separated prefix matching DWARF paths.
fn root_prefix(project_root: &Path) -> String {
    let root = project_root.display().to_string().replace('\\', "/");
    format!("{}/", root.trim_start_matches("//?/"))
}

/// Project files relative to root; toolchain and registry files from crate.
fn short_path(location: &str, project_root: &Path) -> String {
    let root = root_prefix(project_root);
    if let Some(relative) = location.strip_prefix(&root) {
        return relative.to_string();
    }
    for marker in ["/rustlib/src/rust/library/", "/registry/src/"] {
        if let Some((_, rest)) = location.split_once(marker) {
            let rest = if marker == "/registry/src/" {
                rest.split_once('/')
                    .map_or(rest, |(_, crate_path)| crate_path)
            } else {
                rest
            };
            return rest.to_string();
        }
    }
    location.to_string()
}

/// Display only: trims a site's inline chain at the marked function.
/// Frame belongs to function: same file, a path segment named like it, and
/// for methods the owner type as a whole word in the path before that
/// segment (`<crate::io::ThreePositionSwitch>::decode`, `<Foo as Bar>::f`).
fn frame_is(frame: &Frame, function: &Function) -> bool {
    let file = frame.location.rsplit_once(':').map_or("", |(file, _)| file);
    if !file.ends_with(&function.file) {
        return false;
    }
    let segments: Vec<&str> = frame.function.split("::").collect();
    segments.iter().enumerate().any(|(index, segment)| {
        segment.split('<').next() == Some(function.name.as_str())
            && function
                .owner
                .as_ref()
                .is_none_or(|owner| contains_word(&segments[..index].join("::"), owner))
    })
}

fn contains_word(text: &str, word: &str) -> bool {
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(word).any(|(start, _)| {
        let before = text[..start].chars().next_back();
        let after = text[start + word.len()..].chars().next();
        !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
    })
}

/// (path, checked) entries from policy file, longest path first.
fn load_policy(project_root: &Path) -> Result<Vec<(String, bool)>, DynError> {
    let path = project_root.join(POLICY_FILE);
    let text = fs::read_to_string(&path).map_err(|error| format!("{POLICY_FILE}: {error}"))?;
    let mut rules = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parsed = line.split_once('=').and_then(|(key, value)| {
            let key = key.trim().strip_prefix('"')?.strip_suffix('"')?;
            let checked = match value.trim() {
                "\"checked\"" => true,
                "\"unchecked\"" => false,
                _ => return None,
            };
            Some((key.trim_end_matches('/').to_string(), checked))
        });
        let Some((key, checked)) = parsed else {
            return Err(format!(
                "{POLICY_FILE}:{}: expected `\"path\" = \"checked\"` or `\"unchecked\"`",
                index + 1
            )
            .into());
        };
        // Stale entries silently stop covering anything; reject them.
        if !project_root.join(&key).exists() {
            return Err(format!("{POLICY_FILE}:{}: `{key}` does not exist", index + 1).into());
        }
        rules.push((key, checked));
    }
    rules.sort_by_key(|(key, _)| std::cmp::Reverse(key.len()));
    Ok(rules)
}

fn is_checked(rules: &[(String, bool)], file: &str) -> Result<bool, DynError> {
    rules
        .iter()
        .find(|(key, _)| file == key || file.starts_with(&format!("{key}/")))
        .map(|(_, checked)| *checked)
        .ok_or_else(|| format!("{file}: no {POLICY_FILE} entry covers this file").into())
}

struct Scan {
    functions: Vec<Function>,
    errors: Vec<String>,
    files: usize,
    checked_files: usize,
}

fn scan_sources(project_root: &Path, rules: &[(String, bool)]) -> Result<Scan, DynError> {
    let mut files = Vec::new();
    for root in SOURCE_ROOTS {
        collect_rs_files(&project_root.join(root), &mut files)?;
    }
    let mut functions = Vec::new();
    let mut errors = Vec::new();
    let mut test_modules = HashSet::new();
    let mut checked_files = HashSet::new();
    for path in &files {
        let file = relative(path, project_root)?;
        let checked = is_checked(rules, &file)?;
        if checked {
            checked_files.insert(file.clone());
        }
        let syntax = syn::parse_file(&fs::read_to_string(path)?)
            .map_err(|error| format!("{file}: {error}"))?;
        let mut scanner = Scanner {
            file: &file,
            checked,
            module_dir: module_dir(path),
            project_root,
            functions: &mut functions,
            errors: &mut errors,
            test_modules: &mut test_modules,
            owners: Vec::new(),
        };
        scanner.visit_file(&syntax);
    }
    // Files declared as `#[cfg(test)] mod x;` never reach firmware.
    functions.retain(|function| !test_modules.contains(&function.file));
    let firmware_files = files
        .iter()
        .filter_map(|path| relative(path, project_root).ok())
        .filter(|file| !test_modules.contains(file))
        .collect::<Vec<_>>();
    Ok(Scan {
        functions,
        errors,
        files: firmware_files.len(),
        checked_files: firmware_files
            .iter()
            .filter(|file| checked_files.contains(*file))
            .count(),
    })
}

fn relative(path: &Path, project_root: &Path) -> Result<String, DynError> {
    Ok(path
        .strip_prefix(project_root)?
        .to_string_lossy()
        .replace('\\', "/"))
}

/// Directory holding child modules declared in this file.
fn module_dir(path: &Path) -> PathBuf {
    let parent = path.parent().unwrap_or(Path::new(""));
    match path.file_name().and_then(|name| name.to_str()) {
        Some("mod.rs" | "lib.rs" | "main.rs") => parent.to_path_buf(),
        _ => parent.join(path.file_stem().unwrap_or_default()),
    }
}

fn collect_rs_files(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), DynError> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_rs_files(&path, files)?;
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

struct Scanner<'a> {
    file: &'a str,
    checked: bool,
    module_dir: PathBuf,
    project_root: &'a Path,
    functions: &'a mut Vec<Function>,
    errors: &'a mut Vec<String>,
    test_modules: &'a mut HashSet<String>,
    /// Enclosing impl self type / trait name; None for unnamed self types.
    owners: Vec<Option<String>>,
}

impl Scanner<'_> {
    fn record(&mut self, attrs: &[syn::Attribute], sig: &syn::Signature, owner: Option<String>) {
        let has = |name: &str| {
            attrs.iter().any(|attr| {
                attr.path()
                    .segments
                    .last()
                    .is_some_and(|segment| segment.ident == name)
            })
        };
        let line = sig.ident.span().start().line;
        let markers = [
            (has("no_panic"), Policy::NoPanic),
            (has("panic_unproven"), Policy::Unproven),
            (has("panic_boundary"), Policy::Boundary),
        ];
        if markers.iter().filter(|(present, _)| *present).count() > 1 {
            self.errors.push(format!(
                "function `{}` has more than one of #[no_panic], #[panic_unproven] and \
                 #[panic_boundary]\n  --> {}:{line}",
                sig.ident, self.file
            ));
        }
        let policy = markers
            .iter()
            .find(|(present, _)| *present)
            .map_or(Policy::Missing, |(_, policy)| *policy);
        let reason = attrs
            .iter()
            .filter(|attr| {
                attr.path()
                    .segments
                    .last()
                    .is_some_and(|segment| segment.ident == "panic_boundary")
            })
            .find_map(
                |attr| match attr.parse_args::<syn::MetaNameValue>().ok()?.value {
                    syn::Expr::Lit(syn::ExprLit {
                        lit: syn::Lit::Str(reason),
                        ..
                    }) => Some(reason.value()),
                    _ => None,
                },
            );
        self.functions.push(Function {
            file: self.file.to_string(),
            line,
            name: sig.ident.to_string(),
            owner,
            policy,
            checked: self.checked,
            reason,
        });
    }
}

/// `#[test]` or `#[cfg(test)]`-gated (`cfg(not(test))` stays in firmware).
fn test_only(attrs: &[syn::Attribute]) -> bool {
    fn requires_test(meta: &syn::Meta) -> bool {
        match meta {
            syn::Meta::Path(path) => path.is_ident("test"),
            syn::Meta::List(list) if list.path.is_ident("all") || list.path.is_ident("any") => {
                use syn::parse::Parser;
                let Ok(children) =
                    syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated
                        .parse2(list.tokens.clone())
                else {
                    return false;
                };
                if list.path.is_ident("all") {
                    children.iter().any(requires_test)
                } else {
                    !children.is_empty() && children.iter().all(requires_test)
                }
            }
            _ => false,
        }
    }
    attrs.iter().any(|attr| {
        if attr.path().is_ident("test") {
            return true;
        }
        if !attr.path().is_ident("cfg") {
            return false;
        }
        let Ok(list) = attr.meta.require_list() else {
            return false;
        };
        syn::parse2::<syn::Meta>(list.tokens.clone()).is_ok_and(|meta| requires_test(&meta))
    })
}

impl<'ast> Visit<'ast> for Scanner<'_> {
    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        if test_only(&item.attrs) {
            if item.content.is_none() {
                let name = item.ident.to_string();
                for candidate in [
                    self.module_dir.join(format!("{name}.rs")),
                    self.module_dir.join(&name).join("mod.rs"),
                ] {
                    if let Ok(file) = relative(&candidate, self.project_root) {
                        self.test_modules.insert(file);
                    }
                }
            }
            return;
        }
        syn::visit::visit_item_mod(self, item);
    }

    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        if !test_only(&item.attrs) {
            let owner = match item.self_ty.as_ref() {
                syn::Type::Path(path) => path
                    .path
                    .segments
                    .last()
                    .map(|segment| segment.ident.to_string()),
                _ => None,
            };
            self.owners.push(owner);
            syn::visit::visit_item_impl(self, item);
            self.owners.pop();
        }
    }

    fn visit_item_trait(&mut self, item: &'ast syn::ItemTrait) {
        if !test_only(&item.attrs) {
            self.owners.push(Some(item.ident.to_string()));
            syn::visit::visit_item_trait(self, item);
            self.owners.pop();
        }
    }

    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        if !test_only(&item.attrs) {
            self.record(&item.attrs, &item.sig, None);
            syn::visit::visit_item_fn(self, item);
        }
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        if !test_only(&item.attrs) {
            let owner = self.owners.last().cloned().flatten();
            self.record(&item.attrs, &item.sig, owner);
            syn::visit::visit_impl_item_fn(self, item);
        }
    }

    fn visit_trait_item_fn(&mut self, item: &'ast syn::TraitItemFn) {
        // Declarations without a default body compile to nothing.
        if item.default.is_some() && !test_only(&item.attrs) {
            let owner = self.owners.last().cloned().flatten();
            self.record(&item.attrs, &item.sig, owner);
            syn::visit::visit_trait_item_fn(self, item);
        }
    }
}

struct Sites {
    /// Entry trap, or branch into / fallthrough to a trap.
    direct: Vec<u64>,
    /// Call to a function that may panic, or an unresolvable indirect call,
    /// labelled with callee. Covers panics in non-inlined callees.
    calls: BTreeMap<u64, String>,
    /// (call address, callee start) of direct calls into a panic boundary.
    /// They are not panic sites: the boundary is trusted.
    boundary_calls: Vec<(u64, u64)>,
}

impl Sites {
    fn all(&self) -> Vec<u64> {
        let mut all: Vec<u64> = self
            .direct
            .iter()
            .chain(self.calls.keys())
            .copied()
            .collect();
        all.sort_unstable();
        all.dedup();
        all
    }
}

fn panic_sites(elf: &Path, boundaries: &HashSet<u64>) -> Result<Sites, DynError> {
    let output = Command::new(tool("llvm-objdump"))
        .args(["-d", "--demangle", "--no-show-raw-insn"])
        .arg(elf)
        .output()
        .map_err(|error| format!("llvm-objdump: {error}"))?;
    if !output.status.success() {
        return Err("llvm-objdump failed".into());
    }
    let text = String::from_utf8_lossy(&output.stdout);

    let data = fs::read(elf).map_err(|error| format!("{}: {error}", elf.display()))?;
    let file = object::File::parse(&*data)?;
    let overlays: Vec<(u64, u64)> = file
        .sections()
        .filter_map(|section| {
            overlay_domain(section.name().ok()?)
                .is_some()
                .then_some((section.address(), section.address() + section.size()))
        })
        .collect();
    let mut thunk_symbols: HashMap<u64, u64> = HashMap::new();
    let symbols: Vec<_> = file
        .symbols()
        .filter_map(|symbol| {
            Some((
                symbol.name().ok()?.to_string(),
                symbol.address() & !1,
                symbol.section_index()?,
            ))
        })
        .collect();
    for (thunk, thunk_address, thunk_section) in symbols.iter().filter(|(name, _, _)| {
        name.starts_with("__Thumbv7ABSLongThunk_") || name == "__wrap___aeabi_memcpy"
    }) {
        let target_name = thunk
            .strip_prefix("__Thumbv7ABSLongThunk_")
            .or_else(|| thunk.strip_prefix("__wrap_"))
            .unwrap_or_default();
        let target = symbols.iter().find(|(name, _, _)| name == target_name);
        if let Some((_, address, section_index)) = target {
            let section = file.section_by_index(*section_index)?;
            let domain = overlay_domain(section.name()?).unwrap_or(0);
            let thunk_domain =
                overlay_domain(file.section_by_index(*thunk_section)?.name()?).unwrap_or(0);
            thunk_symbols.insert(
                tag_address(*thunk_address, thunk_domain),
                tag_address(*address, domain),
            );
        }
    }
    Ok(disassembly_sites_with_overlays(
        &text,
        &overlays,
        &thunk_symbols,
        boundaries,
    ))
}

// Overlay images share RAM VMAs. Keep image identity in the high word during
// analysis; strip it before showing an address to users.
fn tag_address(address: u64, domain: u64) -> u64 {
    (domain << 32) | (address & 0xffff_ffff)
}
fn raw_address(address: u64) -> u64 {
    address & 0xffff_ffff
}

fn image_name(address: u64) -> &'static str {
    OVERLAY_SECTIONS
        .iter()
        .zip(1..)
        .find(|(_, domain)| *domain == address >> 32)
        .map_or("common", |(name, _)| name)
}

/// Session RAM code images (`supren_games::ram_code`), which `memory.x`
/// links to the same RAM addresses.
pub(crate) const OVERLAY_SECTIONS: [&str; 4] =
    [".gb_code", ".nes_code", ".drone_code", ".pico8_code"];

/// The overlay domain (1-based) of section `name`, if it is an overlay image.
pub(crate) fn overlay_domain(name: &str) -> Option<u64> {
    OVERLAY_SECTIONS
        .iter()
        .zip(1..)
        .find(|(section, _)| **section == name)
        .map(|(_, domain)| domain)
}

#[cfg(test)]
fn disassembly_sites(text: &str) -> Sites {
    disassembly_sites_with_overlays(text, &[], &HashMap::new(), &HashSet::new())
}

fn disassembly_sites_with_overlays(
    text: &str,
    overlay_ranges: &[(u64, u64)],
    thunk_symbols: &HashMap<u64, u64>,
    boundaries: &HashSet<u64>,
) -> Sites {
    // Symbols as (start address, name); instructions as (address, mnemonic,
    // operands, symbol index). None separates symbols so fallthrough never
    // crosses one.
    let mut symbols: Vec<(u64, &str, u64)> = Vec::new();
    let mut instructions: Vec<Option<(u64, &str, &str, usize)>> = Vec::new();
    let mut domain = 0;
    for line in text.lines() {
        if let Some(section) = line.strip_prefix("Disassembly of section ") {
            let section = section.trim_end_matches(':');
            domain = overlay_domain(section).unwrap_or(0);
            continue;
        }
        if line.ends_with(">:") {
            if let Some((address, name)) = line.split_once(' ')
                && let Ok(address) = u64::from_str_radix(address, 16)
            {
                let name = name.strip_prefix('<').unwrap_or(name);
                let name = name.strip_suffix(">:").unwrap_or(name);
                symbols.push((tag_address(address, domain), name, domain));
            }
            instructions.push(None);
            continue;
        }
        let Some((address, rest)) = line.split_once(':') else {
            continue;
        };
        let Ok(address) = u64::from_str_radix(address.trim(), 16) else {
            continue;
        };
        let mut parts = rest.trim().splitn(2, char::is_whitespace);
        let mnemonic = parts.next().unwrap_or_default();
        if mnemonic.is_empty() || mnemonic.starts_with('.') || symbols.is_empty() {
            continue;
        }
        let operands = parts.next().unwrap_or_default();
        instructions.push(Some((
            tag_address(address, domain),
            mnemonic,
            operands,
            symbols.len() - 1,
        )));
    }
    let symbol_at: HashMap<u64, usize> = symbols
        .iter()
        .enumerate()
        .map(|(index, (address, _, _))| (*address, index))
        .collect();
    let mut common_at = HashMap::new();
    let mut overlays_at: HashMap<u64, Vec<usize>> = HashMap::new();
    for (index, (address, _, domain)) in symbols.iter().enumerate() {
        if *domain == 0 {
            common_at.insert(*address, index);
        } else {
            overlays_at
                .entry(raw_address(*address))
                .or_default()
                .push(index);
        }
    }

    let is_trap = |mnemonic: &str| mnemonic == "trap" || mnemonic.starts_with("udf");
    let traps: HashSet<u64> = instructions
        .iter()
        .flatten()
        .filter(|(_, mnemonic, _, _)| is_trap(mnemonic))
        .map(|(address, _, _, _)| *address)
        .collect();

    // Functions that jump through a table: branch targets are not visible, so
    // every trap inside them must be assumed reachable.
    let mut has_table_jump = vec![false; symbols.len()];
    for (_, mnemonic, operands, symbol) in instructions.iter().flatten() {
        if is_table_jump(mnemonic, operands) {
            has_table_jump[*symbol] = true;
        }
    }

    // Linker range-extension thunks (`movw`/`movt r12` then `bx r12`) have a
    // fixed target, so they are a plain tail call rather than an unknown
    // indirect one.
    let mut thunk_targets: HashMap<usize, u64> = HashMap::new();
    {
        let (mut low, mut high) = (HashMap::new(), HashMap::new());
        for (_, mnemonic, operands, symbol) in instructions.iter().flatten() {
            if !symbols[*symbol].1.starts_with("__Thumbv7ABSLongThunk_")
                && symbols[*symbol].1 != "__wrap___aeabi_memcpy"
            {
                continue;
            }
            let immediate = operands
                .trim()
                .strip_prefix("r12, #0x")
                .and_then(|hex| u64::from_str_radix(hex, 16).ok());
            match (base_mnemonic(mnemonic), immediate) {
                ("movw", Some(value)) => _ = low.insert(*symbol, value),
                ("movt", Some(value)) => _ = high.insert(*symbol, value),
                ("bx", _) if operands.trim() == "r12" => {
                    if let (Some(low), Some(high)) = (low.get(symbol), high.get(symbol)) {
                        thunk_targets.insert(*symbol, ((high << 16) | low) & !1);
                    }
                }
                _ => {}
            }
        }
    }

    // Branch (not call) instructions by target, for finding what reaches a trap.
    let mut branch_sources: BTreeMap<u64, Vec<(u64, usize)>> = BTreeMap::new();
    for (address, mnemonic, operands, symbol) in instructions.iter().flatten() {
        let base = base_mnemonic(mnemonic);
        if (is_mnemonic(base, "b") || matches!(base, "cbz" | "cbnz"))
            && let Some(target) = branch_target(mnemonic, operands)
                .map(|raw| tag_branch_target(raw, symbols[*symbol].2, overlay_ranges))
        {
            branch_sources
                .entry(target)
                .or_default()
                .push((*address, *symbol));
        }
    }

    let mut direct = Vec::new();
    let mut may_panic = vec![false; symbols.len()];
    // (call address, caller symbol, callee symbol or None for indirect)
    let mut edges: Vec<(u64, usize, Option<usize>)> = Vec::new();
    for (index, instruction) in instructions.iter().enumerate() {
        let Some((address, mnemonic, operands, symbol)) = *instruction else {
            continue;
        };
        if is_trap(mnemonic) {
            // Entry traps have no predecessor inside their function. Count
            // them directly, but leave unreachable alignment traps alone,
            // unless a table jump could be what reaches them.
            if address == symbols[symbol].0 || has_table_jump[symbol] {
                direct.push(address);
                may_panic[symbol] = true;
            }
            continue;
        }
        let target = branch_target(mnemonic, operands)
            .map(|raw| tag_branch_target(raw, symbols[symbol].2, overlay_ranges));
        if target.is_some_and(|target| traps.contains(&target)) {
            direct.push(address);
            may_panic[symbol] = true;
        } else if let Some(Some((_, next, _, _))) = instructions.get(index + 1)
            && is_trap(next)
            && !ends_flow(mnemonic, operands)
        {
            // Compilers merge identical trap blocks, so a trap is often a tail
            // shared by unrelated checks (here: `ldr; strd; trap` reached by a
            // branch from elsewhere). Blaming the instruction before the trap
            // would name whatever code happens to sit there. Find the block's
            // entry and blame the branches into it, which are the checks.
            let mut first = index;
            while first > 0
                && let Some((_, prev_mnemonic, prev_operands, _)) = instructions[first - 1]
                && !ends_flow(prev_mnemonic, prev_operands)
                && branch_target(prev_mnemonic, prev_operands).is_none()
                && !is_indirect_call(prev_mnemonic, prev_operands)
            {
                first -= 1;
            }
            // Conditional branches and returning calls end a basic block,
            // but their fallthrough path still reaches this trap. Walking
            // through them blames earlier, completed inlined functions.
            let entered_by_fallthrough = first == 0
                || instructions[first - 1]
                    .is_none_or(|(_, mnemonic, operands, _)| !ends_flow(mnemonic, operands));
            let block_start = instructions[first].map_or(address, |(start, ..)| start);
            let sources: Vec<(u64, usize)> = branch_sources
                .range(block_start..=address)
                .flat_map(|(_, sources)| sources.iter().copied())
                .collect();
            if entered_by_fallthrough || sources.is_empty() && has_table_jump[symbol] {
                direct.push(address);
                may_panic[symbol] = true;
            }
            // Shared tails can have both fallthrough and branching callers.
            // Record each path so inlined callers retain their own verdict.
            for (source, source_symbol) in sources {
                direct.push(source);
                may_panic[source_symbol] = true;
            }
        } else if let Some(callee) = target.and_then(|target| {
            resolve_target(
                target,
                operands,
                symbols[symbol].2,
                &symbol_at,
                &common_at,
                &overlays_at,
                &symbols,
            )
        }) {
            // bl, or tail call by branch into another symbol's entry.
            if callee != symbol {
                edges.push((address, symbol, Some(callee)));
            }
        } else if let Some(callee) = thunk_targets
            .get(&symbol)
            .filter(|_| operands.trim() == "r12")
            .and_then(|target| {
                let thunk = symbols[symbol].0;
                let explicit = thunk_symbols.get(&thunk).copied();
                explicit
                    .and_then(|target| {
                        symbol_at
                            .get(&target)
                            .copied()
                            .or_else(|| common_at.get(&raw_address(target)).copied())
                    })
                    .or_else(|| {
                        symbol_at
                            .get(&tag_address(*target, symbols[symbol].2))
                            .copied()
                    })
                    .or_else(|| common_at.get(target).copied())
            })
        {
            edges.push((address, symbol, Some(callee)));
        } else if is_indirect_call(mnemonic, operands) {
            edges.push((address, symbol, None));
        } else if is_call(mnemonic)
            && target.is_some_and(|target| {
                let raw = raw_address(target);
                overlays_at.contains_key(&raw)
                    || overlay_ranges
                        .iter()
                        .any(|(start, end)| (*start..*end).contains(&raw))
            })
        {
            // Direct call into a shared overlay VMA without a uniquely named
            // target is not safely resolvable. Treat as unknown call.
            edges.push((address, symbol, None));
        }
    }

    // Direct calls into a panic boundary's out-of-line symbol are trusted:
    // drop those edges. Indirect calls (callee None) stay in.
    let mut boundary_calls = Vec::new();
    edges.retain(|(address, _, callee)| {
        let target = callee.map(|callee| symbols[callee].0);
        match target {
            Some(target) if boundaries.contains(&target) => {
                boundary_calls.push((*address, target));
                false
            }
            _ => true,
        }
    });

    // Propagate through call graph until stable. Indirect callees are
    // unknown, so assume they may panic.
    let mut changed = true;
    while changed {
        changed = false;
        for (_, caller, callee) in &edges {
            if !may_panic[*caller] && callee.is_none_or(|callee| may_panic[callee]) {
                may_panic[*caller] = true;
                changed = true;
            }
        }
    }
    let calls = edges
        .iter()
        .filter(|(_, _, callee)| callee.is_none_or(|callee| may_panic[callee]))
        .map(|(address, _, callee)| {
            let label = callee.map_or("indirect call (unverified)".to_string(), |callee| {
                format!("calls {}", symbols[callee].1)
            });
            (*address, label)
        })
        .collect();
    direct.sort_unstable();
    direct.dedup();
    Sites {
        direct,
        calls,
        boundary_calls,
    }
}

fn is_call(mnemonic: &str) -> bool {
    is_mnemonic(base_mnemonic(mnemonic), "bl") || is_mnemonic(base_mnemonic(mnemonic), "blx")
}

fn tag_branch_target(raw: u64, caller_domain: u64, overlays: &[(u64, u64)]) -> u64 {
    let is_overlay = overlays
        .iter()
        .any(|(start, end)| (*start..*end).contains(&raw));
    tag_address(raw, if is_overlay { caller_domain } else { 0 })
}

fn resolve_target(
    target: u64,
    operands: &str,
    caller_domain: u64,
    symbol_at: &HashMap<u64, usize>,
    common_at: &HashMap<u64, usize>,
    overlays: &HashMap<u64, Vec<usize>>,
    symbols: &[(u64, &str, u64)],
) -> Option<usize> {
    if caller_domain != 0 {
        return symbol_at
            .get(&target)
            .copied()
            .or_else(|| common_at.get(&raw_address(target)).copied());
    }
    let Some(candidates) = overlays.get(&raw_address(target)) else {
        return common_at.get(&raw_address(target)).copied();
    };
    let explicit = operands.split_once('<')?.1.trim_end_matches('>');
    let explicit = explicit.split('+').next().unwrap_or(explicit);
    let mut matched = candidates
        .iter()
        .filter(|&&index| symbols[index].1 == explicit);
    let mut found = matched.next().copied();
    if matched.next().is_some() {
        return None;
    }
    if let Some(common) = common_at
        .get(&raw_address(target))
        .copied()
        .filter(|&index| symbols[index].1 == explicit)
    {
        if found.is_some() {
            return None;
        }
        found = Some(common);
    }
    found
}

const CONDITIONS: &[&str] = &[
    "eq", "ne", "cs", "hs", "cc", "lo", "mi", "pl", "vs", "vc", "hi", "ls", "ge", "lt", "gt", "le",
    "al",
];

/// Mnemonic without width suffix: `b.w` -> `b`.
fn base_mnemonic(mnemonic: &str) -> &str {
    mnemonic.trim_end_matches(".w").trim_end_matches(".n")
}

/// `base` is `stem`, optionally predicated (`b`, `bne`; `bl`, `bleq`).
/// Thumb-2 predicates nearly any instruction inside an `it` block, so
/// classifying by exact mnemonic alone misreads `popls` as an unconditional
/// return or `bleq` as not being a call.
fn is_mnemonic(base: &str, stem: &str) -> bool {
    base.strip_prefix(stem)
        .is_some_and(|rest| rest.is_empty() || CONDITIONS.contains(&rest))
}

/// Call or jump through a register: target unknown statically.
fn is_indirect_call(mnemonic: &str, operands: &str) -> bool {
    let base = base_mnemonic(mnemonic);
    is_mnemonic(base, "blx") || (is_mnemonic(base, "bx") && operands.trim() != "lr")
}

/// Computed jump: a table branch, or a write to `pc` other than a return.
/// Its targets are in data, so any trap in the function may be a target.
fn is_table_jump(mnemonic: &str, operands: &str) -> bool {
    let base = base_mnemonic(mnemonic);
    let writes_pc = operands.trim_start().starts_with("pc,");
    is_mnemonic(base, "tbb")
        || is_mnemonic(base, "tbh")
        // `ldr pc, [sp], #4` is how a lone `pop {pc}` is encoded: a return.
        || (["ldr", "mov", "add"].iter().any(|stem| is_mnemonic(base, stem))
            && writes_pc
            && !operands.contains("[sp]"))
}

fn branch_target(mnemonic: &str, operands: &str) -> Option<u64> {
    let base = base_mnemonic(mnemonic);
    let is_branch =
        is_mnemonic(base, "b") || is_mnemonic(base, "bl") || matches!(base, "cbz" | "cbnz");
    if !is_branch {
        return None;
    }
    let target = operands
        .split(|c: char| c.is_whitespace() || c == ',')
        .find_map(|token| token.strip_prefix("0x"))?;
    u64::from_str_radix(target, 16).ok()
}

/// Instruction never falls through to next address. Only the unpredicated
/// forms: `popls {r7, pc}` returns only when its condition holds.
fn ends_flow(mnemonic: &str, operands: &str) -> bool {
    let base = base_mnemonic(mnemonic);
    matches!(base, "b" | "bx")
        || (matches!(base, "pop" | "ldm" | "ldmia" | "ldmfd" | "ldmdb" | "ldmea")
            && operands.contains("pc"))
        || (matches!(base, "ldr" | "mov" | "add") && operands.trim_start().starts_with("pc,"))
}

type CodeRanges = HashMap<(String, usize), Vec<(u64, u64)>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feature_or_test_modules_remain_in_firmware_policy() {
        for (attrs, expected) in [
            (syn::parse_quote!(#[cfg(test)]), true),
            (
                syn::parse_quote!(#[cfg(all(feature = "diagnostics", test))]),
                true,
            ),
            (
                syn::parse_quote!(#[cfg(any(feature = "diagnostics", test))]),
                false,
            ),
            (
                syn::parse_quote!(#[cfg(any(target_os = "none", test))]),
                false,
            ),
            (syn::parse_quote!(#[cfg(not(test))]), false),
        ] {
            assert_eq!(test_only(&[attrs]), expected);
        }
    }

    #[test]
    fn generics_collapse_but_leading_qualifier_survives() {
        assert_eq!(
            elide_generics("core::ptr::drop_glue::<a::b<c>>"),
            "core::ptr::drop_glue::<…>"
        );
        assert_eq!(
            elide_generics("<embedded_fatfs::File<Slice<X>> as embedded_io_async::Read>::read"),
            "<embedded_fatfs::File… as embedded_io_async::Read>::read"
        );
        assert_eq!(elide_generics("plain::function"), "plain::function");
    }

    #[test]
    fn options_accept_known_flags_and_reject_others() {
        let args = |flags: &[&str]| flags.iter().map(|f| f.to_string()).collect::<Vec<_>>();
        let options = Options::from_args(&args(&["--verbose", "--upgrades"])).unwrap();
        assert!(options.verbose && options.upgrades);
        assert!(Options::from_args(&args(&["--bogus"])).is_err());
    }

    #[test]
    fn call_locations_elide_the_callee() {
        let options = Options::default();
        assert_eq!(
            display_location("a.rs:3 (calls f::<x<y>>)", &options),
            "a.rs:3 (calls f::<…>)"
        );
        assert_eq!(display_location("a.rs:3", &options), "a.rs:3");
    }

    #[test]
    fn entry_trap_is_reported_without_a_predecessor() {
        let sites = disassembly_sites("10000000 <always_panics>:\n10000000: trap\n");
        assert_eq!(sites.direct, [0x10000000]);
    }

    #[test]
    fn overlay_calls_resolve_by_image_and_explicit_target_name() {
        let sites = disassembly_sites(
            "Disassembly of section .gb_code:\n\
             1000 <gb_bad>:\n1000: trap\n\
             Disassembly of section .nes_code:\n\
             1000 <nes_clean>:\n1000: bx lr\n\
             Disassembly of section .text:\n\
             3000 <common_calls_gb>:\n3000: bl 0x1000 <gb_bad>\n\
             3004 <common_calls_nes>:\n3004: bl 0x1000 <nes_clean>\n",
        );
        assert_eq!(sites.direct, [tag_address(0x1000, 1)]);
        assert_eq!(
            sites.calls.get(&0x3000).map(String::as_str),
            Some("calls gb_bad")
        );
        assert!(!sites.calls.contains_key(&0x3004));
    }

    #[test]
    fn conditional_branch_in_overlay_is_not_unknown_call() {
        let sites = disassembly_sites_with_overlays(
            "Disassembly of section .nes_code:\n\
             2000 <clean>:\n2000: blt 0x2008 <clean+0x8>\n2002: bx lr\n2008: bx lr\n",
            &[(0x2000, 0x2010)],
            &HashMap::new(),
            &HashSet::new(),
        );
        assert!(sites.all().is_empty());
    }

    #[test]
    fn overlay_branch_to_common_trap_uses_common_domain() {
        let sites = disassembly_sites_with_overlays(
            "Disassembly of section .nes_code:\n\
             2000 <overlay>:\n2000: b 0x3000 <common_trap>\n\
             Disassembly of section .text:\n3000 <common_trap>:\n3000: trap\n",
            &[(0x2000, 0x2010)],
            &HashMap::new(),
            &HashSet::new(),
        );
        assert!(sites.direct.contains(&tag_address(0x2000, 2)));
        assert!(sites.direct.contains(&0x3000));
    }

    #[test]
    fn overlay_thunks_at_same_address_keep_separate_targets() {
        let text = "Disassembly of section .text:\n\
                    1000 <bad>:\n1000: trap\n\
                    1010 <good>:\n1010: bx lr\n\
                    Disassembly of section .gb_code:\n\
                    2000 <gb_call>:\n2000: bl 0x2010 <__Thumbv7ABSLongThunk_bad>\n2004: bx lr\n\
                    2010 <__Thumbv7ABSLongThunk_bad>:\n\
                    2010: movw r12, #0x1000\n2014: movt r12, #0x0\n2018: bx r12\n\
                    Disassembly of section .nes_code:\n\
                    2000 <nes_call>:\n2000: bl 0x2010 <__Thumbv7ABSLongThunk_good>\n2004: bx lr\n\
                    2010 <__Thumbv7ABSLongThunk_good>:\n\
                    2010: movw r12, #0x1010\n2014: movt r12, #0x0\n2018: bx r12\n";
        let targets = HashMap::from([
            (tag_address(0x2010, 1), 0x1000),
            (tag_address(0x2010, 2), 0x1010),
        ]);
        let sites =
            disassembly_sites_with_overlays(text, &[(0x2000, 0x2020)], &targets, &HashSet::new());
        assert!(sites.calls.contains_key(&tag_address(0x2000, 1)));
        assert!(!sites.calls.contains_key(&tag_address(0x2000, 2)));
        assert!(!sites.calls.contains_key(&tag_address(0x2018, 2)));
    }

    #[test]
    fn common_long_thunk_resolves_to_overlay_target() {
        let thunk = "Disassembly of section .text:\n\
                     1000 <__Thumbv7ABSLongThunk_nes_bad>:\n\
                     1000: movw r12, #0x2000\n1004: movt r12, #0x0\n1008: bx r12\n\
                     Disassembly of section .nes_code:\n2000 <nes_bad>:\n2000: trap\n";
        let mut targets = HashMap::new();
        targets.insert(0x1000, tag_address(0x2000, 2));
        let sites =
            disassembly_sites_with_overlays(thunk, &[(0x2000, 0x2010)], &targets, &HashSet::new());
        assert_eq!(sites.direct, [tag_address(0x2000, 2)]);
        assert_eq!(
            sites.calls.get(&0x1008).map(String::as_str),
            Some("calls nes_bad")
        );
    }

    fn scan_policies(source: &str) -> (Vec<Policy>, Vec<String>) {
        let file: syn::File = syn::parse_str(source).unwrap();
        let (mut functions, mut errors) = (Vec::new(), Vec::new());
        let mut test_modules = HashSet::new();
        let mut scanner = Scanner {
            file: "f.rs",
            checked: true,
            module_dir: PathBuf::new(),
            project_root: Path::new("."),
            functions: &mut functions,
            errors: &mut errors,
            test_modules: &mut test_modules,
            owners: Vec::new(),
        };
        scanner.visit_file(&file);
        (functions.iter().map(|f| f.policy).collect(), errors)
    }

    #[test]
    fn markers_are_exclusive_and_boundary_satisfies_the_rule() {
        let (policies, errors) = scan_policies(
            "#[no_panic] fn a() {}
             #[panic_unproven(reason = \"x\")] fn b() {}
             #[panic_boundary(reason = \"x\")] fn c() {}
             fn d() {}",
        );
        assert!(errors.is_empty());
        assert_eq!(
            policies,
            [
                Policy::NoPanic,
                Policy::Unproven,
                Policy::Boundary,
                Policy::Missing
            ]
        );
        for conflict in [
            "#[no_panic] #[panic_unproven(reason = \"x\")] fn f() {}",
            "#[no_panic] #[panic_boundary(reason = \"x\")] fn f() {}",
            "#[panic_unproven(reason = \"x\")] #[panic_boundary(reason = \"x\")] fn f() {}",
        ] {
            assert_eq!(scan_policies(conflict).1.len(), 1, "{conflict}");
        }
    }

    #[test]
    fn calls_into_a_boundary_are_trusted_but_indirect_calls_are_not() {
        let text = "10000000 <boundary>:\n10000000: nop\n10000002: nop\n10000004: udf #254\n\n\
                    10000008 <direct>:\n10000008: bl 0x10000000 <boundary>\n\n\
                    1000000c <indirect>:\n1000000c: blx r3\n\n\
                    10000010 <outer>:\n10000010: bl 0x10000008 <direct>\n";
        let none = disassembly_sites(text);
        assert!(none.calls.contains_key(&0x10000008));
        assert!(none.calls.contains_key(&0x10000010));
        let boundaries = HashSet::from([0x10000000]);
        let sites = disassembly_sites_with_overlays(text, &[], &HashMap::new(), &boundaries);
        assert!(!sites.calls.contains_key(&0x10000008));
        assert!(!sites.calls.contains_key(&0x10000010));
        assert_eq!(sites.boundary_calls, [(0x10000008, 0x10000000)]);
        assert_eq!(
            sites.calls.get(&0x1000000c).map(String::as_str),
            Some("indirect call (unverified)")
        );
    }

    #[test]
    fn entry_trap_propagates_to_callers() {
        let sites = disassembly_sites(
            "10000000 <always_panics>:\n10000000: udf #254\n\n\
             10000002 <caller>:\n10000002: bl 0x10000000 <always_panics>\n\n\
             10000006 <outer>:\n10000006: bl 0x10000002 <caller>\n",
        );
        assert_eq!(sites.direct, [0x10000000, 0x10000002]);
        // A branch straight to the trap is itself a direct site.
        assert_eq!(sites.calls.get(&0x10000006).unwrap(), "calls caller");
    }

    /// How the compiler really lowers a bounds check: a predicated return,
    /// then the trap it falls into when the condition fails.
    #[test]
    fn predicated_return_falls_through_into_trap() {
        let sites = disassembly_sites(
            "10000000 <index>:\n10000000: cmp r0, #0x7\n10000002: it ls\n\
             10000004: popls {r7, pc}\n10000006: trap\n",
        );
        assert_eq!(sites.direct, [0x10000004]);
    }

    #[test]
    fn unpredicated_return_before_trap_is_padding() {
        for ret in ["pop {r7, pc}", "bx lr", "ldm sp!, {r4, pc}"] {
            let sites =
                disassembly_sites(&format!("10000000 <f>:\n10000000: {ret}\n10000004: trap\n"));
            assert!(sites.all().is_empty(), "{ret}");
        }
    }

    #[test]
    fn predicated_returns_and_pc_loads_fall_through() {
        for predicated in ["bxls lr", "ldmls sp!, {r4, pc}", "ldrls pc, [sp], #4"] {
            let sites = disassembly_sites(&format!(
                "10000000 <f>:\n10000000: {predicated}\n10000004: trap\n"
            ));
            assert_eq!(sites.direct, [0x10000000], "{predicated}");
        }
    }

    #[test]
    fn predicated_call_to_panicking_function_is_a_panic_site() {
        let sites = disassembly_sites(
            "10000000 <panics>:\n10000000: trap\n\n\
             10000002 <caller>:\n10000002: bleq 0x10000000 <panics>\n10000006: bx lr\n",
        );
        // Calling a function whose entry is a trap is a branch into a trap.
        assert_eq!(sites.direct, [0x10000000, 0x10000002]);
    }

    #[test]
    fn predicated_indirect_calls_are_unverified() {
        for call in ["blxne r3", "bxeq r2", "blx r3", "bx r12"] {
            let sites = disassembly_sites(&format!(
                "10000000 <f>:\n10000000: {call}\n10000004: bx lr\n"
            ));
            assert_eq!(
                sites.calls.get(&0x10000000).map(String::as_str),
                Some("indirect call (unverified)"),
                "{call}"
            );
        }
    }

    #[test]
    fn long_thunks_are_calls_to_their_target() {
        let thunk = "10000000 <__Thumbv7ABSLongThunk_f>:
10000000: movw r12, #0x11
             10000004: movt r12, #0x2000
10000008: bx r12
";
        let sites = disassembly_sites(&format!(
            "{thunk}
20000010 <ok>:
20000010: bx lr
"
        ));
        assert!(sites.all().is_empty());
        let sites = disassembly_sites(&format!(
            "{thunk}
20000010 <bad>:
20000010: trap
"
        ));
        assert_eq!(sites.direct, [0x20000010]);
        assert_eq!(
            sites.calls.get(&0x10000008).map(String::as_str),
            Some("calls bad")
        );
    }

    #[test]
    fn resident_memcpy_wrapper_is_checked_against_its_actual_target() {
        let thunk = "10000000 <__wrap___aeabi_memcpy>:
10000000: movw r12, #0x11
10000004: movt r12, #0x2000
10000008: bx r12
";
        let sites = disassembly_sites(&format!("{thunk}20000010 <copy>:\n20000010: bx lr\n"));
        assert!(sites.all().is_empty());
        let sites = disassembly_sites(&format!("{thunk}20000010 <copy>:\n20000010: trap\n"));
        assert_eq!(sites.direct, [0x20000010]);
        assert_eq!(
            sites.calls.get(&0x10000008).map(String::as_str),
            Some("calls copy")
        );
        let sites = disassembly_sites("10000000 <__wrap___aeabi_memcpy>:\n10000000: bx r12\n");
        assert_eq!(
            sites.calls.get(&0x10000000).map(String::as_str),
            Some("indirect call (unverified)")
        );
    }

    #[test]
    fn shared_trap_tail_blames_the_branch_into_it_not_the_code_before_it() {
        // `f` checks a bound and branches to a tail that stores state and
        // traps (as merged trap blocks do); the store belongs to other code.
        let sites = disassembly_sites(
            "10000000 <f>:
10000000: cmp r0, #4
10000002: bhs 0x10000008 <f+0x8>
             10000006: bx lr
10000008: ldr r0, [sp]
1000000a: strd r1, r4, [r0]
             1000000e: trap
",
        );
        assert_eq!(sites.direct, [0x10000002]);
        // The same tail with no branch into it is unreachable, not a panic.
        let sites = disassembly_sites(
            "10000000 <g>:
10000000: bx lr
10000002: ldr r0, [sp]
             10000004: strd r1, r4, [r0]
10000008: trap
",
        );
        assert!(sites.all().is_empty());
    }

    #[test]
    fn safe_inlined_loop_exit_is_not_blamed_for_later_trap() {
        let sites = disassembly_sites(
            "10000000 <f>:\n\
             10000000: cmp r0, #31\n\
             10000002: bhs 0x10000008 <f+0x8>\n\
             10000004: adds r0, #1\n\
             10000006: b 0x10000000 <f>\n\
             10000008: mov r1, r0\n\
             1000000a: cbz r1, 0x10000010 <f+0x10>\n\
             1000000c: mov r0, #1\n\
             1000000e: trap\n\
             10000010: bx lr\n",
        );
        assert_eq!(sites.direct, [0x1000000c]);
    }

    #[test]
    fn shared_trap_tail_reports_branch_and_fallthrough_paths() {
        let sites = disassembly_sites(
            "10000000 <f>:\n\
             10000000: cmp r0, #31\n\
             10000002: bhs 0x10000008 <f+0x8>\n\
             10000004: cmp r1, #0\n\
             10000006: beq 0x1000000e <f+0xe>\n\
             10000008: str r0, [r2]\n\
             1000000a: trap\n\
             1000000e: bx lr\n",
        );
        assert_eq!(sites.direct, [0x10000002, 0x10000008]);
    }

    #[test]
    fn traps_in_functions_with_jump_tables_are_reachable() {
        let sites = disassembly_sites(
            "10000000 <dispatch>:\n10000000: tbb [pc, r0]\n10000004: .byte 0x02\n\
             10000006: bx lr\n10000008: trap\n",
        );
        assert_eq!(sites.direct, [0x10000008]);
        // The same trap without a jump table is only alignment padding.
        let sites = disassembly_sites("10000000 <f>:\n10000006: bx lr\n10000008: trap\n");
        assert!(sites.all().is_empty());
    }

    #[test]
    fn alignment_trap_after_return_is_not_reported() {
        let sites = disassembly_sites("10000000 <returns>:\n10000000: bx lr\n10000002: trap\n");
        assert!(sites.all().is_empty());
    }
}
