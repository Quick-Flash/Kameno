/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! End-to-end tests of the panic detector against real compiler output.
//!
//! `tests/fixtures/panic_fixture` is built like the firmware (`build-std`,
//! `panic = "immediate-abort"`, release codegen). Its probes are named for
//! what must happen: `fail_*` can panic and must be reported, `ok_*` cannot
//! and must be proven. These tests run the same analysis `cargo xtask
//! no-panic` runs and compare it to that naming, so a regression in any
//! layer (disassembly classification, DWARF matching, grouping) shows up here.
//!
//! The checked-in ELF is analyzed on every test run. The rebuild test
//! (ignored by default, run by `cargo xtask pre-commit`) recompiles the
//! fixture with the current toolchain, which catches a compiler update
//! lowering panics in a shape the detector doesn't recognize.

use super::*;
use crate::build::{PANIC_FIXTURE_ELF, build_panic_fixture};

const SOURCE: &str = include_str!("../../tests/fixtures/panic_fixture/src/main.rs");
// cargo runs inside the fixture crate, so DWARF records the path relative to it.
const SOURCE_PATH: &str = "src/main.rs";

struct Probe {
    name: String,
    line: usize,
    must_fail: bool,
    boundary: bool,
}

/// Probes declared in the fixture source, by name prefix.
fn probes() -> Vec<Probe> {
    SOURCE
        .lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let declaration = line.trim_start().strip_prefix("fn ")?;
            let name: String = declaration
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            let boundary = name.starts_with("boundary_");
            let must_fail = if name.starts_with("fail_") {
                true
            } else if name.starts_with("ok_") || boundary {
                false
            } else {
                return None;
            };
            Some(Probe {
                name,
                line: index + 1,
                must_fail,
                boundary,
            })
        })
        .collect()
}

fn project_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("supren-build lives in the workspace root")
        .to_path_buf()
}

fn checked_in_elf() -> PathBuf {
    project_root().join(PANIC_FIXTURE_ELF)
}

/// Names (without the ` (file:line)` suffix) of a report's labels.
fn names(labels: impl IntoIterator<Item = String>) -> BTreeSet<String> {
    labels
        .into_iter()
        .map(|label| label.split(' ').next().unwrap_or_default().to_string())
        .collect()
}

fn analyze(elf: &Path) -> ConfigReport {
    require_tools().expect("llvm-objdump is required to run these tests");
    let functions: Vec<Function> = probes()
        .into_iter()
        .map(|probe| Function {
            reason: probe.boundary.then(|| "fixture".to_string()),
            file: SOURCE_PATH.to_string(),
            line: probe.line,
            name: probe.name,
            owner: None,
            policy: if probe.boundary {
                Policy::Boundary
            } else {
                Policy::NoPanic
            },
            checked: true,
        })
        .collect();
    let marked: Vec<&Function> = functions.iter().collect();
    check_config("fixture", elf, &marked, &project_root()).expect("analysis runs")
}

/// Every probe got the verdict its name demands, and none went missing.
fn assert_expected_verdicts(report: &ConfigReport) {
    let probes = probes();
    assert!(
        probes.len() >= 25,
        "fixture lost probes: only {} declared",
        probes.len()
    );
    let expected_fail: BTreeSet<String> = probes
        .iter()
        .filter(|probe| probe.must_fail)
        .map(|probe| probe.name.clone())
        .collect();
    let expected_ok: BTreeSet<String> = probes
        .iter()
        .filter(|probe| !probe.must_fail && !probe.boundary)
        .map(|probe| probe.name.clone())
        .collect();
    let failed = names(report.failed.iter().map(|f| f.label.clone()));
    let proven = names(report.proven.iter().cloned());
    let absent = names(report.absent.iter().cloned());

    assert!(
        absent.is_empty(),
        "probes missing from the ELF (stale fixture: run `cargo xtask regen-panic-fixture`; or \
         merged, folded or discarded by the compiler): {absent:?}"
    );
    let missed: Vec<_> = expected_fail.difference(&failed).collect();
    assert!(
        missed.is_empty(),
        "FALSE PASS: functions that can panic were not reported: {missed:?}"
    );
    let false_alarms: Vec<_> = failed.difference(&expected_fail).collect();
    assert!(
        false_alarms.is_empty(),
        "FALSE ALARM: panic-free functions were reported: {false_alarms:?}"
    );
    assert_eq!(
        proven, expected_ok,
        "proven set differs from the ok_* probes"
    );
    // The boundary really panics, yet it is only listed, never proven, and
    // its caller is proven (checked above) and uses it.
    let boundaries = names(report.boundaries.iter().cloned());
    assert_eq!(
        boundaries,
        BTreeSet::from(["boundary_card_io".to_string()]),
        "boundary probes not listed as boundaries"
    );
    assert!(
        report.unused_boundaries.is_empty(),
        "boundary reported unused: {:?}",
        report.unused_boundaries
    );
}

#[test]
fn detector_reports_every_panic_and_proves_every_safe_function() {
    assert_expected_verdicts(&analyze(&checked_in_elf()));
}

/// Recompiles the fixture, so it needs `build-std` (~1 minute). Run by
/// `cargo xtask pre-commit`; locally: `cargo test -p supren-build -- --ignored`.
#[test]
#[ignore = "rebuilds the fixture with build-std; run by `cargo xtask pre-commit`"]
fn freshly_built_fixture_gets_the_same_verdicts() {
    let elf = build_panic_fixture(&project_root()).expect("fixture builds");
    assert_expected_verdicts(&analyze(&elf));
}

fn disassembly(elf: &Path) -> String {
    let output = Command::new(tool("llvm-objdump"))
        .args(["-d", "--demangle", "--no-show-raw-insn"])
        .arg(elf)
        .output()
        .expect("llvm-objdump runs");
    assert!(output.status.success());
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The verdict tests are only meaningful if the compiler still emits the
/// shapes that once fooled the detector. If a toolchain update stops doing
/// so, this fails and the fixture needs a probe that reproduces the shape.
#[test]
fn fixture_still_contains_the_shapes_that_once_fooled_the_detector() {
    let text = disassembly(&checked_in_elf());
    let lines: Vec<&str> = text.lines().collect();
    let mnemonic = |line: &str| {
        line.split_whitespace()
            .nth(1)
            .unwrap_or_default()
            .to_string()
    };

    // A predicated return immediately followed by a trap (bounds checks).
    let predicated_return_before_trap = lines.windows(2).any(|pair| {
        let first = mnemonic(pair[0]);
        let predicated = first.starts_with("pop") && first != "pop" && first != "pop.w";
        predicated && matches!(mnemonic(pair[1]).as_str(), "trap" | "udf")
    });
    assert!(
        predicated_return_before_trap,
        "no `popCC {{.., pc}}` before a trap"
    );

    // A computed jump (match lowered to a jump table).
    assert!(
        lines.iter().any(|line| {
            let m = mnemonic(line);
            m.starts_with("tbb") || m.starts_with("tbh")
        }),
        "no tbb/tbh jump table"
    );

    // A function with a jump table and no trap and no panic: `ok_jump_table`
    // must be one, or the false-alarm side of the table rule is untested.
    let in_ok_jump_table: Vec<&str> = lines
        .iter()
        .copied()
        .skip_while(|line| !line.contains("<panic_fixture::ok_jump_table>:"))
        .skip(1)
        .take_while(|line| !line.ends_with(">:"))
        .collect();
    assert!(
        in_ok_jump_table.iter().any(|line| {
            let m = mnemonic(line);
            m.starts_with("tbb") || m.starts_with("tbh")
        }),
        "ok_jump_table is not compiled with a jump table"
    );
}
