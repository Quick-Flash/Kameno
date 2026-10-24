/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `cargo xtask unused-deps`: fail when a declared dependency is used by no build.
//!
//! Cargo's own lint (`unused dependency`) is exact for one invocation, but no
//! single invocation is the whole truth here: a dependency used only by ARM
//! code looks unused to a host build, one used only by tests looks unused
//! without `--all-targets`, and `--all-features` cannot span the workspace
//! (mutually exclusive features). So the check runs each way the code is
//! really built and reports a dependency only if EVERY build that compiles its
//! package finds it unused:
//!
//! - each host member: `cargo check -p <member> --all-targets --all-features`
//! - the firmware and every member it uses, once per firmware feature set
//!   (the same two clippy checks), selecting every member with `-p` because
//!   cargo only lints packages named on the command line.
//!
//! That build-based check has a blind spot: rustc counts a dependency as used
//! whenever its crate was loaded for any reason, including as a dependency of
//! another dependency. A declared `serde` is invisible while `postcard` (which
//! needs `serde`) is also declared, and `libm` is invisible in any crate that
//! reaches `supren-core`. So a second, text-based check covers it: a dependency
//! whose library name appears nowhere in its package's Rust sources is unused
//! however else it gets loaded. A mention in a comment or string counts as a
//! use (this check can miss, but it cannot flag a dependency that is used by
//! name). A dependency is reported if either check says it is unused.
//!
//! Vendored upstream crates (`vendor/`) are not checked. A dependency that
//! exists only to turn on a feature (never named in code) looks unused to
//! rustc; list it in the member's manifest:
//!
//! ```toml
//! [package.metadata.unused-dependencies]
//! ignore = ["critical-section"] # enables the `std` feature for host tests
//! ```

use std::collections::HashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::build::{DynError, TARGET_TRIPLE};

const FIRMWARE_PACKAGE: &str = "supren";
const EMBEDDED_FEATURES: &[&str] = &[
    "board-feather-rp2350,defmt-rtt-transport,diagnostics",
    "board-feather-rp2350,defmt-over-usb,diagnostics",
];
const ROOT_MANIFEST: &str = "Cargo.toml";

struct Member {
    name: String,
    /// Relative to the project root, `/`-separated.
    manifest: String,
    dir: PathBuf,
    ignore: BTreeSet<String>,
    dependencies: Vec<Dependency>,
}

struct Dependency {
    /// Name as declared (the package name), used in reports and the ignore list.
    declared: String,
    /// Identifier source code uses for it: the rename, else its library name.
    ident: String,
}

/// One cargo invocation: which manifests it lints, and what it reported.
struct Run {
    covers: BTreeSet<String>,
    reported: BTreeSet<(String, String)>,
}

pub fn unused_dependencies(project_root: &Path) -> Result<(), DynError> {
    let members = members(project_root)?;
    let mut runs = Vec::new();

    for member in members.iter().filter(|m| m.name != FIRMWARE_PACKAGE) {
        runs.push(run(
            project_root,
            format!("{} (host)", member.name),
            &[
                "check",
                "-p",
                &member.name,
                "--all-targets",
                "--all-features",
            ],
            [member.manifest.clone()].into(),
        )?);
    }
    for features in EMBEDDED_FEATURES {
        let used = firmware_members(project_root, features)?;
        let selected: Vec<&Member> = members
            .iter()
            .filter(|m| m.name == FIRMWARE_PACKAGE || used.contains(&m.name))
            .collect();
        let mut args = vec!["check"];
        for member in &selected {
            args.extend(["-p", &member.name]);
        }
        // Libraries plus the firmware binary only: a member may also ship a
        // host-only binary (supren-gb's `gb_reference` needs `std`), and
        // every firmware member is otherwise a library.
        args.extend([
            "--lib",
            "--bin",
            FIRMWARE_PACKAGE,
            "--target",
            TARGET_TRIPLE,
            "--no-default-features",
            "--features",
            features,
        ]);
        runs.push(run(
            project_root,
            format!("firmware ({features})"),
            &args,
            selected.iter().map(|m| m.manifest.clone()).collect(),
        )?);
    }

    let ignore: BTreeMap<String, BTreeSet<String>> = members
        .iter()
        .map(|m| (m.manifest.clone(), m.ignore.clone()))
        .collect();
    let mut findings: BTreeSet<(String, String)> =
        unused_in_every_build(&runs, &ignore).into_iter().collect();
    for member in &members {
        findings.extend(never_mentioned(member)?);
    }
    if findings.is_empty() {
        println!(
            "✓ no unused dependencies ({} members, {} builds)",
            members.len(),
            runs.len()
        );
        return Ok(());
    }
    for (manifest, dependency) in &findings {
        println!("error: unused dependency `{dependency}`\n  --> {manifest}");
    }
    println!(
        "\nRemove it. If it is needed only to enable a feature (never named in code), list it in \
         the manifest:\n    [package.metadata.unused-dependencies]\n    ignore = [\"name\"]"
    );
    Err(format!("{} unused dependency(ies)", findings.len()).into())
}

/// Dependencies reported unused by every run that lints their package, plus
/// unused workspace-level entries (reported by any run).
fn unused_in_every_build(
    runs: &[Run],
    ignore: &BTreeMap<String, BTreeSet<String>>,
) -> Vec<(String, String)> {
    let candidates: BTreeSet<&(String, String)> =
        runs.iter().flat_map(|run| run.reported.iter()).collect();
    candidates
        .into_iter()
        .filter(|(manifest, dependency)| {
            if manifest == ROOT_MANIFEST {
                return true;
            }
            if ignore
                .get(manifest)
                .is_some_and(|ignored| ignored.contains(dependency))
            {
                return false;
            }
            let covering: Vec<&Run> = runs
                .iter()
                .filter(|run| run.covers.contains(manifest))
                .collect();
            !covering.is_empty()
                && covering.iter().all(|run| {
                    run.reported
                        .contains(&(manifest.clone(), dependency.clone()))
                })
        })
        .cloned()
        .collect()
}

fn run(
    project_root: &Path,
    label: String,
    args: &[&str],
    covers: BTreeSet<String>,
) -> Result<Run, DynError> {
    println!("checking {label}");
    let output = Command::new("cargo")
        .args(args)
        .current_dir(project_root)
        .output()?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        eprintln!("{stderr}");
        return Err(format!("`cargo {}` failed", args.join(" ")).into());
    }
    Ok(Run {
        covers,
        reported: parse_unused(&stderr),
    })
}

/// `(manifest, dependency)` for each `unused dependency` / `unused workspace
/// dependency` lint in cargo's output:
///
/// ```text
/// warning: unused dependency `memoffset`
///   --> supren\crates\supren-protocol\Cargo.toml:12:1
/// ```
fn parse_unused(stderr: &str) -> BTreeSet<(String, String)> {
    let mut found = BTreeSet::new();
    let mut lines = stderr.lines();
    while let Some(line) = lines.next() {
        let Some(rest) = line
            .strip_prefix("warning: unused dependency `")
            .or_else(|| line.strip_prefix("warning: unused workspace dependency `"))
        else {
            continue;
        };
        let dependency = rest.trim_end_matches('`').to_string();
        for next in lines.by_ref() {
            if let Some(location) = next.trim_start().strip_prefix("--> ") {
                let path = location.rsplitn(3, ':').last().unwrap_or(location);
                found.insert((path.replace('\\', "/"), dependency));
                break;
            }
        }
    }
    found
}

/// Workspace members outside `vendor/`, from `cargo metadata`.
fn members(project_root: &Path) -> Result<Vec<Member>, DynError> {
    // Not `--no-deps`: dependencies' library names can differ from their
    // package names (`utf-8` is `utf8`), and source code uses the library name.
    let output = Command::new("cargo")
        .args(["metadata", "--format-version", "1"])
        .current_dir(project_root)
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    let packages = metadata["packages"].as_array().ok_or("no packages")?;
    let mut library_names: HashMap<&str, &str> = HashMap::new();
    for package in packages {
        let library = package["targets"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|target| {
                target["kind"].as_array().into_iter().flatten().any(|kind| {
                    matches!(kind.as_str(), Some("lib" | "rlib" | "dylib" | "proc-macro"))
                })
            });
        if let (Some(name), Some(library)) = (package["name"].as_str(), library) {
            library_names.insert(name, library["name"].as_str().unwrap_or(name));
        }
    }
    let workspace: BTreeSet<&str> = metadata["workspace_members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|id| id.as_str())
        .collect();
    let root = project_root.display().to_string().replace('\\', "/");
    let mut members = Vec::new();
    for package in packages {
        if !package["id"]
            .as_str()
            .is_some_and(|id| workspace.contains(id))
        {
            continue;
        }
        let manifest_path = package["manifest_path"]
            .as_str()
            .ok_or("package without manifest_path")?
            .replace('\\', "/");
        let manifest = manifest_path
            .strip_prefix(&format!("{root}/"))
            .unwrap_or(&manifest_path)
            .to_string();
        if manifest.starts_with("vendor/") {
            continue;
        }
        let ignore = package["metadata"]["unused-dependencies"]["ignore"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|name| name.as_str().map(str::to_string))
            .collect();
        let mut dependencies: Vec<Dependency> = Vec::new();
        for dependency in package["dependencies"].as_array().into_iter().flatten() {
            let Some(declared) = dependency["name"].as_str() else {
                continue;
            };
            if dependencies.iter().any(|known| known.declared == declared) {
                continue;
            }
            let ident = match dependency["rename"].as_str() {
                Some(rename) => rename.replace('-', "_"),
                None => library_names
                    .get(declared)
                    .map_or_else(|| declared.replace('-', "_"), |name| name.to_string()),
            };
            dependencies.push(Dependency {
                declared: declared.to_string(),
                ident,
            });
        }
        members.push(Member {
            name: package["name"]
                .as_str()
                .ok_or("package without name")?
                .to_string(),
            dir: Path::new(&manifest_path)
                .parent()
                .ok_or("manifest without directory")?
                .to_path_buf(),
            manifest,
            ignore,
            dependencies,
        });
    }
    Ok(members)
}

/// `(manifest, dependency)` for each declared dependency whose identifier
/// appears nowhere in the package's own Rust sources.
fn never_mentioned(member: &Member) -> Result<Vec<(String, String)>, DynError> {
    let mut sources = String::new();
    read_rust_sources(&member.dir, &member.dir, &mut sources)?;
    Ok(member
        .dependencies
        .iter()
        .filter(|dependency| !member.ignore.contains(&dependency.declared))
        .filter(|dependency| !mentions(&sources, &dependency.ident))
        .map(|dependency| (member.manifest.clone(), dependency.declared.clone()))
        .collect())
}

/// Concatenate every `.rs` file under `dir`, except build output and nested
/// packages (a directory with its own `Cargo.toml` is another crate).
fn read_rust_sources(root: &Path, dir: &Path, out: &mut String) -> Result<(), DynError> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            let nested = path != root && path.join("Cargo.toml").exists();
            if !nested && path.file_name().is_none_or(|name| name != "target") {
                read_rust_sources(root, &path, out)?;
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push_str(&fs::read_to_string(&path)?);
            out.push('\n');
        }
    }
    Ok(())
}

/// `ident` appears in `text` as a whole identifier.
fn mentions(text: &str, ident: &str) -> bool {
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(ident).any(|(start, _)| {
        !text[..start].chars().next_back().is_some_and(is_ident)
            && !text[start + ident.len()..]
                .chars()
                .next()
                .is_some_and(is_ident)
    })
}

/// Names of workspace packages in the firmware's dependency graph.
fn firmware_members(project_root: &Path, features: &str) -> Result<BTreeSet<String>, DynError> {
    let output = Command::new("cargo")
        .args([
            "tree",
            "-p",
            FIRMWARE_PACKAGE,
            "--target",
            TARGET_TRIPLE,
            "--no-default-features",
            "--features",
            features,
            "-e",
            "normal,build",
            "--prefix",
            "none",
        ])
        .current_dir(project_root)
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "cargo tree failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let root = project_root.display().to_string().replace('\\', "/");
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| line.replace('\\', "/").contains(&format!("({root}")))
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_string)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(_label: &str, covers: &[&str], reported: &[(&str, &str)]) -> Run {
        Run {
            covers: covers.iter().map(|m| m.to_string()).collect(),
            reported: reported
                .iter()
                .map(|(m, d)| (m.to_string(), d.to_string()))
                .collect(),
        }
    }

    fn findings(runs: &[Run]) -> Vec<(String, String)> {
        unused_in_every_build(runs, &BTreeMap::new())
    }

    #[test]
    fn parses_cargos_lint_output_on_windows_and_unix_paths() {
        let text = "warning: unused dependency `memoffset`\n  --> supren\\crates\\supren-protocol\\Cargo.toml:12:1\n   |\n12 | memoffset = \"0.9\"\n\nwarning: unused dependency `paste`\n --> supren/crates/p/Cargo.toml:13:1\n\nwarning: unused workspace dependency `old`\n  --> Cargo.toml:63:1\n\nwarning: unused variable: `x`\n --> src/lib.rs:1:1\n";
        let found = parse_unused(text);
        assert_eq!(
            found.into_iter().collect::<Vec<_>>(),
            [
                ("Cargo.toml".to_string(), "old".to_string()),
                (
                    "supren/crates/p/Cargo.toml".to_string(),
                    "paste".to_string()
                ),
                (
                    "supren/crates/supren-protocol/Cargo.toml".to_string(),
                    "memoffset".to_string()
                ),
            ]
        );
    }

    #[test]
    fn dependency_unused_everywhere_is_reported() {
        let both = [("a/Cargo.toml", "dead")];
        let runs = [
            run("host", &["a/Cargo.toml"], &both),
            run("firmware", &["a/Cargo.toml"], &both),
        ];
        assert_eq!(
            findings(&runs),
            [("a/Cargo.toml".to_string(), "dead".to_string())]
        );
    }

    #[test]
    fn dependency_used_by_any_covering_build_is_kept() {
        // Used only by ARM code: the host build reports it, the firmware does not.
        let runs = [
            run("host", &["a/Cargo.toml"], &[("a/Cargo.toml", "defmt")]),
            run("firmware", &["a/Cargo.toml"], &[]),
        ];
        assert!(findings(&runs).is_empty());
        // Used only by tests: the firmware build reports it, the host does not.
        let runs = [
            run("host", &["a/Cargo.toml"], &[]),
            run("firmware", &["a/Cargo.toml"], &[("a/Cargo.toml", "mock")]),
        ];
        assert!(findings(&runs).is_empty());
    }

    #[test]
    fn builds_that_do_not_cover_a_package_do_not_vote() {
        // `b` is not part of the firmware, so only its host build decides.
        let runs = [
            run("host b", &["b/Cargo.toml"], &[("b/Cargo.toml", "dead")]),
            run("firmware", &["a/Cargo.toml"], &[]),
        ];
        assert_eq!(findings(&runs).len(), 1);
    }

    #[test]
    fn a_dependency_no_build_covers_is_never_reported() {
        let runs = [run("host", &["a/Cargo.toml"], &[("z/Cargo.toml", "dead")])];
        assert!(findings(&runs).is_empty());
    }

    #[test]
    fn ignore_list_silences_feature_only_dependencies() {
        let reported = [("a/Cargo.toml", "critical-section")];
        let runs = [run("host", &["a/Cargo.toml"], &reported)];
        let ignore = BTreeMap::from([(
            "a/Cargo.toml".to_string(),
            BTreeSet::from(["critical-section".to_string()]),
        )]);
        assert!(unused_in_every_build(&runs, &ignore).is_empty());
        assert_eq!(findings(&runs).len(), 1);
    }

    #[test]
    fn unused_workspace_dependencies_are_always_reported() {
        let runs = [run("host", &["a/Cargo.toml"], &[("Cargo.toml", "old")])];
        assert_eq!(findings(&runs).len(), 1);
    }

    #[test]
    fn identifiers_match_whole_words_only() {
        let source = "use serde_json::Value; let x = heapless::Vec::new(); // libm-like";
        assert!(mentions(source, "serde_json"));
        assert!(mentions(source, "heapless"));
        assert!(!mentions(source, "serde"), "prefix of serde_json");
        assert!(!mentions(source, "json"), "suffix of serde_json");
        assert!(
            !mentions(source, "vec"),
            "case differs and is inside a path"
        );
        assert!(mentions("postcard::to_slice(&x)", "postcard"));
        assert!(mentions("#[derive(serde::Serialize)]", "serde"));
    }

    /// A throwaway package directory: `files` are (relative path, contents).
    fn package_dir(files: &[(&str, &str)]) -> PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "unused_deps_test_{}_{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        for (path, contents) in files {
            let path = dir.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, contents).unwrap();
        }
        dir
    }

    fn member(dir: PathBuf, dependencies: &[(&str, &str)], ignore: &[&str]) -> Member {
        Member {
            name: "pkg".to_string(),
            manifest: "pkg/Cargo.toml".to_string(),
            dir,
            ignore: ignore.iter().map(|name| name.to_string()).collect(),
            dependencies: dependencies
                .iter()
                .map(|(declared, ident)| Dependency {
                    declared: declared.to_string(),
                    ident: ident.to_string(),
                })
                .collect(),
        }
    }

    fn names(found: Vec<(String, String)>) -> Vec<String> {
        found
            .into_iter()
            .map(|(_, dependency)| dependency)
            .collect()
    }

    #[test]
    fn a_dependency_named_nowhere_in_the_sources_is_reported() {
        let dir = package_dir(&[
            (
                "src/lib.rs",
                "use heapless::Vec;
",
            ),
            (
                "tests/it.rs",
                "fn t() { postcard::to_slice(); }
",
            ),
            (
                "build.rs",
                "fn main() { cc::Build::new(); }
",
            ),
        ]);
        let pkg = member(
            dir,
            &[
                ("heapless", "heapless"),
                ("postcard", "postcard"),
                ("cc", "cc"),
                ("libm", "libm"),
                // Declared as `utf-8`, but source says `utf8`.
                ("utf-8", "utf8"),
            ],
            &[],
        );
        // Tests and build.rs count; `libm` and `utf8` are never named.
        assert_eq!(names(never_mentioned(&pkg).unwrap()), ["libm", "utf-8"]);
    }

    #[test]
    fn the_ignore_list_and_nested_packages_are_respected() {
        let dir = package_dir(&[
            (
                "src/lib.rs",
                "// nothing here
",
            ),
            // A nested package's sources belong to that package, not this one.
            (
                "fixtures/inner/Cargo.toml",
                "[package]
",
            ),
            (
                "fixtures/inner/src/main.rs",
                "use heapless::Vec;
",
            ),
            // Build output is never a source of truth.
            (
                "target/debug/gen.rs",
                "use libm::floor;
",
            ),
        ]);
        let pkg = member(
            dir,
            &[("heapless", "heapless"), ("libm", "libm"), ("rtt", "rtt")],
            &["rtt"],
        );
        assert_eq!(names(never_mentioned(&pkg).unwrap()), ["heapless", "libm"]);
    }
}
