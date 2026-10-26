/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::{env, path::PathBuf};

fn main() {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rustc-link-search={}", manifest.display());
    println!(
        "cargo:rustc-link-arg=-T{}",
        manifest.join("memory.x").display()
    );
    println!("cargo:rerun-if-changed=memory.x");
}
