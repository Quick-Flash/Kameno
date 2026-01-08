/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fs;
use std::path::{Path, PathBuf};

use crate::DynError;

const MPL_HEADER: &str = r#"/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */"#;

pub fn check_licenses() -> Result<(), DynError> {
    let root = workspace_root();
    let mut failures = Vec::new();

    visit_rs_files(&root, &mut |path| {
        let contents = match fs::read_to_string(path) {
            Ok(c) => c,
            Err(e) => {
                failures.push(format!(
                    "{} (could not read file: {})",
                    path.strip_prefix(&root).unwrap_or(path).display(),
                    e
                ));
                return;
            }
        };

        // Normalize line endings to \n for comparison
        let normalized = contents.replace("\r\n", "\n");

        if !normalized.starts_with(MPL_HEADER) {
            failures.push(
                path.strip_prefix(&root)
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

    println!("✅ All relevant files contain the exact MPL-2.0 license header");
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
            Some("target") | Some(".git") | Some(".cargo") | Some("out") | Some("build")
        )
    })
}

fn workspace_root() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));

    loop {
        let manifest = dir.join("Cargo.toml");
        if let Ok(contents) = fs::read_to_string(&manifest)
            && contents.contains("[workspace]")
        {
            return dir;
        }

        if !dir.pop() {
            panic!("could not find workspace root");
        }
    }
}
