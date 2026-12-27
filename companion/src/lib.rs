/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Kameno companion app. `core` holds the logic (host-tested); `ui` is the
//! zgui interface, and `android_main` the NativeActivity entry point.

pub mod core;
#[cfg(feature = "ui")]
pub mod ui;

/// NativeActivity entry point, invoked by android-activity.
#[cfg(all(feature = "ui", target_os = "android"))]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub fn android_main(android_app: zgui::app::AndroidApp) {
    // NativeActivity can re-enter before winit sees destruction; the event
    // loop is process-wide, so start a fresh process instead (as zgui's lab).
    static ENTERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if ENTERED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        std::process::exit(0);
    }
    ui::installer::init(&android_app);
    let _tokio = zgui_tokio::install().expect("Tokio runtime starts");
    ui::run(move |handler| zgui::app::run_android(android_app, handler));
}
