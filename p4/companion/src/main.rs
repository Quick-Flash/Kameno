/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The companion on a computer. Android starts in `android_main` instead.

#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    #[cfg(not(target_os = "android"))]
    kameno_companion::ui::run(|handler| zgui::app::desktop()(handler));
}
