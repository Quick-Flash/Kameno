/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fs;
use std::path::Path;

use crate::build::DynError;

const MPL_HEADER: &str = r#"/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */"#;

pub fn check_licenses(project_root: &Path) -> Result<(), DynError> {
    let mut failures = Vec::new();

    visit_rs_files(project_root, &mut |path| {
        let contents = match fs::read_to_string(path) {
            Ok(c) => c,
            Err(e) => {
                failures.push(format!(
                    "{} (could not read file: {})",
                    path.strip_prefix(project_root).unwrap_or(path).display(),
                    e
                ));
                return;
            }
        };

        // Normalize line endings to \n for comparison
        let normalized = contents.replace("\r\n", "\n");

        if !normalized.starts_with(MPL_HEADER) {
            failures.push(
                path.strip_prefix(project_root)
                    .unwrap_or(path)
                    .display()
                    .to_string(),
            );
        }
    });

    if !failures.is_empty() {
        eprintln!("❌ Files missing the exact MPL-2.0 license header:");
        for f in failures {
            eprintln!("  - {}", f);
        }

        return Err("license header check failed".into());
    }

    println!("✓ All relevant files contain the exact MPL-2.0 license header");
    Ok(())
}

fn visit_rs_files(dir: &Path, f: &mut impl FnMut(&Path)) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let path = entry.path();

        if should_skip(&path) {
            continue;
        }

        if path.is_dir() {
            visit_rs_files(&path, f);
        } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            f(&path);
        }
    }
}

fn should_skip(path: &Path) -> bool {
    path.components().any(|c| {
        matches!(
            c.as_os_str().to_str(),
            Some("target")
                | Some(".git")
                | Some(".cargo")
                | Some("out")
                | Some("build")
                // Third-party crates keep their upstream licenses.
                | Some("vendor")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_should_skip_target_dir() {
        assert!(should_skip(&PathBuf::from("project/target/debug")));
        assert!(should_skip(&PathBuf::from("target/release")));
    }

    #[test]
    fn test_should_skip_git_dir() {
        assert!(should_skip(&PathBuf::from("project/.git/objects")));
        assert!(should_skip(&PathBuf::from(".git")));
    }

    #[test]
    fn test_should_skip_cargo_dir() {
        assert!(should_skip(&PathBuf::from(".cargo/registry")));
    }

    #[test]
    fn test_should_skip_build_dir() {
        assert!(should_skip(&PathBuf::from("target/debug/build/foo")));
        assert!(should_skip(&PathBuf::from("out/artifacts")));
    }

    #[test]
    fn test_should_skip_vendored_crates() {
        assert!(should_skip(&PathBuf::from(
            "vendor/embassy-rp/src/flash.rs"
        )));
    }

    #[test]
    fn test_should_not_skip_normal_paths() {
        assert!(!should_skip(&PathBuf::from("src/main.rs")));
        assert!(!should_skip(&PathBuf::from("project/crates/foo/lib.rs")));
        assert!(!should_skip(&PathBuf::from("tests/integration.rs")));
    }

    #[test]
    fn test_mpl_header_constant() {
        // Verify the MPL header is properly formatted
        assert!(MPL_HEADER.contains("Mozilla Public"));
        assert!(MPL_HEADER.contains("License, v. 2.0"));
        assert!(MPL_HEADER.starts_with("/*"));
        assert!(MPL_HEADER.ends_with("*/"));
    }
}
