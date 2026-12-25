/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

fn main() {
    // rwtext_hook.x (emulator code in RAM) is found from here.
    println!("cargo:rustc-link-search={}", std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    println!("cargo:rerun-if-changed=rwtext_hook.x");
    // linkall.x must be the last linker script.
    println!("cargo:rustc-link-arg=-Tlinkall.x");
    // Except this one, which changes symbols that it sets.
    println!("cargo:rerun-if-changed=mem.x");
    println!("cargo:rustc-link-arg=-Tmem.x");
}
