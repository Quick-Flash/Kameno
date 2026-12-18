/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

fn main() {
    // esp-hal includes rwtext_hook.x (ESP_HAL_CONFIG_USE_RWTEXT_LD_HOOK in
    // .cargo/config.toml); it lives with kameno-p4.
    println!("cargo:rustc-link-search={}/../kameno-p4", std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    println!("cargo:rustc-link-arg=-Tlinkall.x");
}
