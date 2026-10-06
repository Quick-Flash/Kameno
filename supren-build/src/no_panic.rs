/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `cargo xtask no-panic`: enforce panic-safety policy and prove `#[no_panic]`.
//!
//! Policy: `panic-policy.toml` maps paths to checked/unchecked (longest match
//! wins). In checked paths every function needs `#[no_panic]` or
//! `#[panic_unproven(reason = "...")]`; source is parsed with `syn`.
//!
//! Proof: release firmware uses `panic = "immediate-abort"`, so every
//! reachable panic (panic!, unwrap/expect, bounds check, division by zero)
//! compiles to a trap instruction. Panic sites are function-entry traps,
//! fallthrough to traps, branches whose target is a trap, plus calls into
//! functions that may panic. A `#[no_panic]` function fails when any site
//! lies inside its DWARF address ranges (every inlined copy and out-of-line
//! body); `llvm-addr2line -i` chains are used only to explain sites.
//!
//! Two configurations must both pass: shipping release (same features/env
//! as `build-release`, built in `panic-check` profile to retain DWARF) and
//! the exact `cargo xtask diagnostics` build (probe-release, RTT logging,
//! task diagnostics).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use syn::visit::Visit;

use crate::build::{DynError, build_panic_check_elf, build_probe_elf};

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
const SITES_SHOWN_PER_FUNCTION: usize = 10;
const TOP_OFFENDERS: usize = 10;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Policy {
    NoPanic,
    Unproven,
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
}

impl Function {
    fn label(&self) -> String {
        match &self.owner {
            Some(owner) => format!("{owner}::{} ({}:{})", self.name, self.file, self.line),
            None => format!("{} ({}:{})", self.name, self.file, self.line),
        }
    }
}

struct Frame {
    function: String,
    location: String,
}

pub fn no_panic(project_root: &Path) -> Result<(), DynError> {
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
             #[no_panic]\n    #[panic_unproven(reason = \"...\")]"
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
    // logging + task diagnostics). A function must pass both. Build both
    // first so cargo output does not interleave with reports.
    let configs = [
        (
            "release (shipping)",
            build_panic_check_elf(project_root, "board-feather-rp2350")?,
        ),
        (
            "diagnostics (cargo xtask diagnostics)",
            build_probe_elf(project_root, true, true)?,
        ),
    ];
    let mut failed = 0;
    // Unproven functions present and clean in every configuration.
    let mut upgradable = vec![true; annotated.len()];
    for (index, (name, elf)) in configs.iter().enumerate() {
        let report = check_config(name, elf, &annotated, project_root, index == 0)?;
        failed += report.failed;
        for (upgrade, clean) in upgradable.iter_mut().zip(report.clean) {
            *upgrade &= clean;
        }
    }
    let upgradable: Vec<&&Function> = annotated
        .iter()
        .zip(&upgradable)
        .filter(|(function, clean)| **clean && function.policy == Policy::Unproven)
        .map(|(function, _)| function)
        .collect();
    if !upgradable.is_empty() {
        println!(
            "\n#[panic_unproven] functions with no panic sites in any configuration \
             (candidates for #[no_panic]):"
        );
        for function in upgradable {
            println!(
                "  ↑ {} ({}:{})",
                function.name, function.file, function.line
            );
        }
    }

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

    if failed != 0 {
        return Err(format!("{failed} #[no_panic] failure(s) across configurations").into());
    }
    Ok(())
}

struct ConfigReport {
    failed: usize,
    /// Per annotated function: compiled into this firmware with no panic sites.
    clean: Vec<bool>,
}

fn check_config(
    name: &str,
    elf: &Path,
    annotated: &[&Function],
    project_root: &Path,
    show_offenders: bool,
) -> Result<ConfigReport, DynError> {
    let sites = panic_sites(elf)?;
    let chains = inline_chains(elf, &sites.all())?;
    let ranges = code_ranges(elf, annotated)?;
    let all_sites = sites.all();

    println!(
        "\n== {name}: {} panic sites, {} calls into code that may panic",
        sites.direct.len(),
        sites.calls.len()
    );
    let mut failed = 0;
    let mut clean = Vec::with_capacity(annotated.len());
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
        clean.push(hits.is_empty() && in_firmware);
        if function.policy != Policy::NoPanic {
            continue;
        }
        let label = function.label();
        if !hits.is_empty() {
            failed += 1;
            println!("  ✗ {label}: {} panic sites", hits.len());
            print_sites(&hits, &sites.calls, function, project_root);
        } else if in_firmware {
            println!("  ✓ {label}");
        } else {
            println!("  - {label}: no code in firmware (unused, or folded away when inlined)");
        }
    }

    if show_offenders {
        let mut offenders: HashMap<&str, usize> = HashMap::new();
        for chain in sites.direct.iter().filter_map(|site| chains.get(site)) {
            if let Some(outer) = chain.last() {
                *offenders.entry(outer.function.as_str()).or_default() += 1;
            }
        }
        let mut offenders: Vec<_> = offenders.into_iter().collect();
        offenders.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        println!("  Most panic sites by compiled function:");
        for (function, count) in offenders.iter().take(TOP_OFFENDERS) {
            println!("    {count:>5}  {function}");
        }
    }
    Ok(ConfigReport { failed, clean })
}

fn print_sites(
    hits: &[(u64, &[Frame])],
    calls: &BTreeMap<u64, String>,
    function: &Function,
    project_root: &Path,
) {
    // Key each site by innermost frame in project source: the line that
    // calls unwrap/index/etc. One source panic often yields several branches
    // into same trap, so group by that line.
    let root = format!("{}/", project_root.display());
    let mut by_location: BTreeMap<String, (usize, &[Frame])> = BTreeMap::new();
    for (address, chain) in hits {
        let location = match chain.iter().find(|frame| frame.location.starts_with(&root)) {
            Some(frame) => short_path(&frame.location, project_root),
            // No project line info (e.g. RAM-resident code): name the address.
            None => format!(
                "{address:#x} in {} (no line info)",
                chain.first().map_or("??", |frame| frame.function.as_str())
            ),
        };
        let call = calls.get(address).map(String::as_str);
        let key = match call {
            Some(call) => format!("{location}  ({call})"),
            None => location,
        };
        by_location.entry(key).or_insert((0, chain)).0 += 1;
    }
    for (location, (count, chain)) in by_location.iter().take(SITES_SHOWN_PER_FUNCTION) {
        // Chain from panic up to marked function; callers beyond add nothing.
        let end = chain
            .iter()
            .position(|frame| frame_is(frame, function))
            .map_or(chain.len(), |index| index + 1);
        let path: Vec<&str> = chain[..end]
            .iter()
            .map(|frame| frame.function.as_str())
            .collect();
        println!("      {count:>3}x {location}");
        println!("           {}", path.join("  <-  "));
    }
    if by_location.len() > SITES_SHOWN_PER_FUNCTION {
        println!(
            "      ... {} more locations",
            by_location.len() - SITES_SHOWN_PER_FUNCTION
        );
    }
}

/// Project files relative to root; toolchain and registry files from crate.
fn short_path(location: &str, project_root: &Path) -> String {
    let root = format!("{}/", project_root.display());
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
        let policy = match (has("no_panic"), has("panic_unproven")) {
            (true, true) => {
                self.errors.push(format!(
                    "function `{}` has both #[no_panic] and #[panic_unproven]\n  --> {}:{line}",
                    sig.ident, self.file
                ));
                Policy::NoPanic
            }
            (true, false) => Policy::NoPanic,
            (false, true) => Policy::Unproven,
            (false, false) => Policy::Missing,
        };
        self.functions.push(Function {
            file: self.file.to_string(),
            line,
            name: sig.ident.to_string(),
            owner,
            policy,
            checked: self.checked,
        });
    }
}

/// `#[test]` or `#[cfg(test)]`-gated (`cfg(not(test))` stays in firmware).
fn test_only(attrs: &[syn::Attribute]) -> bool {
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
        let tokens = list.tokens.to_string();
        let words: Vec<&str> = tokens
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .collect();
        words.contains(&"test") && !words.contains(&"not")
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

fn panic_sites(elf: &Path) -> Result<Sites, DynError> {
    let output = Command::new("llvm-objdump")
        .args(["-d", "--demangle", "--no-show-raw-insn"])
        .arg(elf)
        .output()
        .map_err(|error| format!("llvm-objdump: {error}"))?;
    if !output.status.success() {
        return Err("llvm-objdump failed".into());
    }
    let text = String::from_utf8_lossy(&output.stdout);

    Ok(disassembly_sites(&text))
}

fn disassembly_sites(text: &str) -> Sites {
    // Symbols as (start address, name); instructions as (address, mnemonic,
    // operands, symbol index). None separates symbols so fallthrough never
    // crosses one.
    let mut symbols: Vec<(u64, &str)> = Vec::new();
    let mut instructions: Vec<Option<(u64, &str, &str, usize)>> = Vec::new();
    for line in text.lines() {
        if line.ends_with(">:") {
            if let Some((address, name)) = line.split_once(' ')
                && let Ok(address) = u64::from_str_radix(address, 16)
            {
                let name = name.strip_prefix('<').unwrap_or(name);
                let name = name.strip_suffix(">:").unwrap_or(name);
                symbols.push((address, name));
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
        instructions.push(Some((address, mnemonic, operands, symbols.len() - 1)));
    }
    let symbol_at: HashMap<u64, usize> = symbols
        .iter()
        .enumerate()
        .map(|(index, (address, _))| (*address, index))
        .collect();

    let is_trap = |mnemonic: &str| mnemonic == "trap" || mnemonic.starts_with("udf");
    let traps: HashSet<u64> = instructions
        .iter()
        .flatten()
        .filter(|(_, mnemonic, _, _)| is_trap(mnemonic))
        .map(|(address, _, _, _)| *address)
        .collect();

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
            // them directly, but leave unreachable alignment traps alone.
            if address == symbols[symbol].0 {
                direct.push(address);
                may_panic[symbol] = true;
            }
            continue;
        }
        let target = branch_target(mnemonic, operands);
        if target.is_some_and(|target| traps.contains(&target)) {
            direct.push(address);
            may_panic[symbol] = true;
        } else if let Some(Some((_, next, _, _))) = instructions.get(index + 1)
            && is_trap(next)
            && !ends_flow(mnemonic, operands)
        {
            direct.push(address);
            may_panic[symbol] = true;
        } else if let Some(callee) = target.and_then(|target| symbol_at.get(&target)) {
            // bl, or tail call by branch into another symbol's entry.
            if *callee != symbol {
                edges.push((address, symbol, Some(*callee)));
            }
        } else if is_indirect_call(mnemonic, operands) {
            edges.push((address, symbol, None));
        }
    }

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
    Sites { direct, calls }
}

/// Call or jump through a register: target unknown statically.
fn is_indirect_call(mnemonic: &str, operands: &str) -> bool {
    let base = mnemonic.trim_end_matches(".w").trim_end_matches(".n");
    base == "blx" || (base == "bx" && operands.trim() != "lr")
}

fn branch_target(mnemonic: &str, operands: &str) -> Option<u64> {
    const CONDITIONS: &[&str] = &[
        "eq", "ne", "cs", "hs", "cc", "lo", "mi", "pl", "vs", "vc", "hi", "ls", "ge", "lt", "gt",
        "le", "al",
    ];
    let base = mnemonic.trim_end_matches(".w").trim_end_matches(".n");
    let is_branch = matches!(base, "b" | "bl" | "cbz" | "cbnz")
        || base
            .strip_prefix('b')
            .is_some_and(|condition| CONDITIONS.contains(&condition));
    if !is_branch {
        return None;
    }
    let target = operands
        .split(|c: char| c.is_whitespace() || c == ',')
        .find_map(|token| token.strip_prefix("0x"))?;
    u64::from_str_radix(target, 16).ok()
}

/// Instruction never falls through to next address.
fn ends_flow(mnemonic: &str, operands: &str) -> bool {
    let base = mnemonic.trim_end_matches(".w").trim_end_matches(".n");
    matches!(base, "b" | "bx")
        || (base.starts_with("pop") || base.starts_with("ldm")) && operands.contains("pc")
        || operands.starts_with("pc,")
}

fn inline_chains(elf: &Path, sites: &[u64]) -> Result<BTreeMap<u64, Vec<Frame>>, DynError> {
    let mut child = Command::new("llvm-addr2line")
        .args(["-a", "-f", "-C", "-i", "-e"])
        .arg(elf)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("llvm-addr2line: {error}"))?;
    let input: String = sites.iter().map(|site| format!("{site:#x}\n")).collect();
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let output = child.wait_with_output()?;
    writer.join().map_err(|_| "addr2line writer panicked")??;
    if !output.status.success() {
        return Err("llvm-addr2line failed".into());
    }

    let text = String::from_utf8_lossy(&output.stdout);
    let mut chains = BTreeMap::new();
    let mut current: Option<(u64, Vec<Frame>)> = None;
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if let Some(hex) = line.strip_prefix("0x") {
            if let Some((address, chain)) = current.take() {
                chains.insert(address, chain);
            }
            current = Some((u64::from_str_radix(hex, 16)?, Vec::new()));
        } else if let Some((_, chain)) = current.as_mut() {
            chain.push(Frame {
                function: line.to_string(),
                location: lines.next().unwrap_or("??:0").to_string(),
            });
        }
    }
    if let Some((address, chain)) = current {
        chains.insert(address, chain);
    }
    Ok(chains)
}

/// First `"..."` value of attribute `key` in a dwarfdump DIE.
fn quoted<'a>(die: &[&'a str], key: &str) -> Option<&'a str> {
    die.iter()
        .find(|line| line.trim_start().starts_with(key))
        .and_then(|line| line.split('"').nth(1))
}

type CodeRanges = HashMap<(String, usize), Vec<(u64, u64)>>;

/// Machine-code address ranges of each marked function, keyed by
/// (file, line). A function's declaration DIE carries its linkage name, file
/// and line; its code is every DIE with an address range (out-of-line body or
/// inlined copy) that refers back to that linkage name. Absent key means no
/// code: a bare declaration or abstract DIE can outlive code LLVM deleted.
fn code_ranges(elf: &Path, marked: &[&Function]) -> Result<CodeRanges, DynError> {
    if marked.is_empty() {
        return Ok(CodeRanges::new());
    }
    let names: HashSet<&str> = marked
        .iter()
        .map(|function| function.name.as_str())
        .collect();
    let mut command = Command::new("llvm-dwarfdump");
    for name in &names {
        command.arg(format!("--name={name}"));
    }
    let output = command
        .arg(elf)
        .output()
        .map_err(|error| format!("llvm-dwarfdump: {error}"))?;
    code_ranges_from_output(output, marked)
}

fn code_ranges_from_output(
    output: std::process::Output,
    marked: &[&Function],
) -> Result<CodeRanges, DynError> {
    if !output.status.success() {
        return Err(format!(
            "llvm-dwarfdump failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    let mut result = CodeRanges::new();
    let text = String::from_utf8_lossy(&output.stdout);

    // Split into DIEs: each starts with an offset at column 0.
    let mut dies: Vec<Vec<&str>> = Vec::new();
    for line in text.lines() {
        if line.starts_with("0x") {
            dies.push(Vec::new());
        }
        if let Some(die) = dies.last_mut() {
            die.push(line);
        }
    }
    let mut declared: HashMap<&str, (&str, usize)> = HashMap::new();
    let mut code: HashMap<&str, Vec<(u64, u64)>> = HashMap::new();
    for die in &dies {
        if let (Some(linkage), Some(file), Some(line)) = (
            quoted(die, "DW_AT_linkage_name"),
            quoted(die, "DW_AT_decl_file"),
            attribute_value(die, "DW_AT_decl_line").and_then(|value| value.parse().ok()),
        ) {
            declared.insert(linkage, (file, line));
        }
        let ranges = die_ranges(die);
        if ranges.is_empty() {
            continue;
        }
        if let Some(linkage) = quoted(die, "DW_AT_abstract_origin")
            .or_else(|| quoted(die, "DW_AT_specification"))
            .or_else(|| quoted(die, "DW_AT_linkage_name"))
        {
            code.entry(linkage).or_default().extend(ranges);
        }
    }
    for (linkage, ranges) in code {
        let Some((file, line)) = declared.get(linkage) else {
            continue;
        };
        for function in marked {
            if function.line == *line && file.ends_with(&function.file) {
                result
                    .entry((function.file.clone(), function.line))
                    .or_default()
                    .extend(&ranges);
            }
        }
    }
    Ok(result)
}

/// Text inside `(...)` of attribute `key` in a dwarfdump DIE.
fn attribute_value<'a>(die: &[&'a str], key: &str) -> Option<&'a str> {
    die.iter()
        .find(|line| line.trim_start().starts_with(key))
        .and_then(|line| line.split(['(', ')']).nth(1))
        .map(str::trim)
}

/// Address ranges of a DIE: `DW_AT_low_pc`/`DW_AT_high_pc` (high may be an
/// offset) or `DW_AT_ranges` list entries `[low, high)`.
fn die_ranges(die: &[&str]) -> Vec<(u64, u64)> {
    let hex = |text: &str| u64::from_str_radix(text.trim().trim_start_matches("0x"), 16).ok();
    let mut ranges = Vec::new();
    if let (Some(low), Some(high)) = (
        attribute_value(die, "DW_AT_low_pc").and_then(hex),
        attribute_value(die, "DW_AT_high_pc").and_then(hex),
    ) {
        ranges.push((low, if high < low { low + high } else { high }));
    }
    for line in die {
        if let Some((_, rest)) = line.split_once('[')
            && let Some((low, rest)) = rest.split_once(',')
            && let Some((high, _)) = rest.split_once(')')
            && let (Some(low), Some(high)) = (hex(low), hex(high))
        {
            ranges.push((low, high));
        }
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_trap_is_reported_without_a_predecessor() {
        let sites = disassembly_sites("10000000 <always_panics>:\n10000000: trap\n");
        assert_eq!(sites.direct, [0x10000000]);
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

    #[test]
    fn alignment_trap_after_return_is_not_reported() {
        let sites = disassembly_sites("10000000 <returns>:\n10000000: bx lr\n10000002: trap\n");
        assert!(sites.all().is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn failed_dwarfdump_is_an_error_even_with_empty_stdout() {
        use std::os::unix::process::ExitStatusExt;

        let output = std::process::Output {
            status: std::process::ExitStatus::from_raw(1 << 8),
            stdout: Vec::new(),
            stderr: b"cannot read ELF".to_vec(),
        };
        let error = code_ranges_from_output(output, &[])
            .unwrap_err()
            .to_string();
        assert!(error.contains("llvm-dwarfdump failed"));
        assert!(error.contains("cannot read ELF"));
    }
}
